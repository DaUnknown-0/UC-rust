//! Hats without an update of the mod: a list (hats.json) and pictures in the asset repository, folder `extra`. Checked at the start, when a lobby
//! is joined and when the author types /loadhats. A new hat is in the wardrobe at once, changed pictures are exchanged while they are worn.
//! What was found the last time is there from the start, also without the internet.
use crate::hats::{folder as tor_folder, picture};
use uc_base::prelude::*;
use uc_base::version::Version;
use il2::host::Dir;
use il2::task;
use kit::Json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tor::{CustomHat, CustomHatManager};

const MODULE: u8 = 245;
const COMMAND: &str = "/loadhats";
const LIST: &str = "hats.json";
const SOURCE: &str = "https://raw.githubusercontent.com/DaUnknown-0/UnknownsCollection-Assets/main/extra/";
/// In front of our files in the folder of The Other Roles.
const PREFIX: &str = "UCX_";
const MOST_HATS: usize = 128;
const MOST_BYTES: i64 = 8 << 20;
/// The pictures of a hat, "main" is a must.
const PARTS: [&str; 5] = ["main", "back", "climb", "flip", "backflip"];
const MAIN: usize = 0;
const BACK: usize = 1;

#[derive(Clone, PartialEq, Debug)]
struct Picture { file: String, sha: String, size: u64 }
#[derive(Clone, PartialEq, Debug)]
struct Entry { key: String, name: String, author: Option<String>, parts: [Option<Picture>; 5], behind: bool, bounce: bool, adaptive: bool }
impl Entry { fn pictures(&self) -> impl Iterator<Item = &Picture> { self.parts.iter().flatten() } }

struct State { loading: Cell<bool>, last: Cell<f32>, applied: RefCell<String>, known: RefCell<BTreeMap<String, Entry>>, on_disk: RefCell<BTreeSet<String>> }
static S: MainCell<State> = MainCell::new(State { loading: Cell::new(false), last: Cell::new(-999.0), applied: RefCell::new(String::new()), known: RefCell::new(BTreeMap::new()), on_disk: RefCell::new(BTreeSet::new()) });

/// Files of ours in the folder of The Other Roles.
pub fn files_on_disk() -> Vec<String> { S.on_disk.borrow().iter().cloned().collect() }
fn folder() -> PathBuf { host::path(Dir::BepInEx).join("uc-assets").join("extra") }

// ---------------------------------------------------------------------------------------------- the list

fn only(s: &str, f: impl Fn(u8) -> bool) -> bool { s.bytes().all(f) }
fn low(b: u8) -> bool { b.is_ascii_lowercase() || b.is_ascii_digit() }
/// None: not for this version. An error names what is wrong, then the hat is left out.
fn read(e: &Json, version: &Version) -> Result<Option<Entry>, String> {
    let key = e["key"].text().unwrap_or("");
    if !(2..=24).contains(&key.len()) || !key.starts_with(|c: char| c.is_ascii_lowercase()) || !only(key, low) { return Err(format!("bad key '{key}'")); }
    if let Some(min) = e["minVersion"].text() { if Version::parse(min).is_none_or(|m| *version < m) { info!("[UC/OnlineHats] {key} needs Unknown's Collection {min} or newer, skipped"); return Ok(None); } }
    let name = e["name"].text().filter(|n| (3..=40).contains(&n.encode_utf16().count()) && !n.contains('<') && !n.chars().any(char::is_control)).ok_or_else(|| format!("{key}: bad name"))?;
    let mut parts = [const { None }; 5];
    for (i, part) in PARTS.iter().enumerate() {
        let f = &e["files"][*part];
        if !matches!(f, Json::Map(_)) { continue; }
        let bad = |what: &str| format!("{key}: bad {what} for {part}");
        let file = f["file"].text().filter(|f| f.strip_prefix("extra_").and_then(|f| f.strip_suffix(".png")).is_some_and(|f| (1..=60).contains(&f.len()) && only(f, |b| low(b) || b == b'_'))).ok_or_else(|| bad("file name"))?;
        let sha = f["sha256"].text().map(str::to_ascii_lowercase).filter(|s| s.len() == 64 && only(s, |b| b.is_ascii_hexdigit())).ok_or_else(|| bad("sha256"))?;
        let size = f["size"].int();
        if !(8..=MOST_BYTES).contains(&size) { return Err(bad("size")); }
        parts[i] = Some(Picture { file: file.into(), sha, size: size as u64 });
    }
    if parts[MAIN].is_none() { return Err(format!("{key}: no main picture")); }
    let author = e["author"].text().filter(|a| a.encode_utf16().count() <= 40 && !a.contains('<')).map(Into::into);
    Ok(Some(Entry { key: key.into(), name: name.into(), author, parts, behind: e["behind"].bool(), bounce: e["bounce"].bool(), adaptive: e["adaptive"].bool() }))
}
fn parse(text: &str, version: &Version) -> Result<Vec<Entry>, String> {
    let j = Json::parse(text).map_err(|e| format!("online hat list unreadable: {e}"))?;
    if j["format"].int() != 1 { return Err(format!("list format {} is not supported by this version", j["format"].int())); }
    let mut l: Vec<Entry> = Vec::new();
    for e in j["hats"].list() {
        if l.len() >= MOST_HATS { warning!("[UC/OnlineHats] more than {MOST_HATS} online hats, the rest is skipped"); break; }
        match read(e, version) {
            Ok(Some(e)) if l.iter().any(|o| o.key == e.key || o.name == e.name) => warning!("[UC/OnlineHats] {}: key or name listed twice, skipped", e.key),
            Ok(Some(e)) => l.push(e),
            Ok(None) => {}
            Err(e) => warning!("[UC/OnlineHats] entry skipped: {e}"),
        }
    }
    Ok(l)
}

// ---------------------------------------------------------------------------------------------- files, on any thread

fn right(data: &[u8], p: &Picture) -> bool { data.len() as u64 == p.size && kit::hex(&kit::sha256(data)) == p.sha }
fn here(at: &Path, p: &Picture) -> bool { std::fs::metadata(at.join(&p.file)).is_ok_and(|m| m.len() == p.size) && std::fs::read(at.join(&p.file)).is_ok_and(|d| right(&d, p)) }
fn save(at: &Path, name: &str, data: &[u8]) -> std::io::Result<()> { let part = at.join(format!("{name}.part")); std::fs::write(&part, data)?; std::fs::rename(part, at.join(name)) }
fn get(url: &str) -> Result<Vec<u8>, String> {
    let r = kit::http::Request { url, agent: &format!("UnknownsCollection/{}", uc_base::VERSION.name()), silence: 20, ..Default::default() }.send()?;
    if r.ok() { Ok(r.body) } else { Err(format!("HTTP {}", r.status)) }
}
/// The list, and the pictures of it that are missing.
fn fetch(at: &Path, applied: &str, version: &Version) -> Option<String> {
    let minute = kit::Clock::utc().seconds() / 60;
    let text = match get(&format!("{SOURCE}{LIST}?t={minute}")) {
        Ok(b) => String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string(),
        Err(e) if e == "HTTP 404" => { info!("[UC/OnlineHats] no online hat list in the asset repository (404)"); return None; }
        Err(e) => { warning!("[UC/OnlineHats] online hat list not loaded ({e}), keeping the last one"); return None; }
    };
    if text == applied { return None; }
    let list = parse(&text, version).map_err(|e| warning!("[UC/OnlineHats] {e}")).ok()?;
    for p in list.iter().flat_map(|e| e.pictures()).filter(|p| !here(at, p)) {
        let r = get(&format!("{SOURCE}{}", p.file)).and_then(|d| if right(&d, p) { save(at, &p.file, &d).map_err(|e| e.to_string()) } else { Err("wrong size or checksum".into()) });
        if let Err(e) = r { warning!("[UC/OnlineHats] {}: {e}", p.file); }
    }
    let _ = save(at, LIST, text.as_bytes());
    Some(text)
}

// ---------------------------------------------------------------------------------------------- into the wardrobe

pub fn start() {
    let at = folder();
    if let Err(e) = std::fs::create_dir_all(&at) { warning!("[UC/OnlineHats] folder: {e}"); }
    rpc::register(MODULE, |r, sender| if r.ReadByte() == 0 && is_owner(sender) { refresh(true, "the author reloaded the hats"); });
    if let Ok(t) = std::fs::read_to_string(at.join(LIST)) { apply(t.trim_start_matches('\u{feff}').into(), false); }
    load(true);
}
fn refresh(forced: bool, why: &str) {
    // a wish of the author does not wait for the last check, only for one that is running
    if S.loading.get() || !forced && engine::real_time() - S.last.get() < 60.0 { return; }
    info!("[UC/OnlineHats] checking the online hat list again ({why})");
    load(false);
}
fn load(at_start: bool) {
    S.loading.set(true);
    S.last.set(engine::real_time());
    let applied = S.applied.borrow().clone();
    let at = folder();
    task::spawn(async move {
        let r = kit::work(move || fetch(&at, &applied, &uc_base::VERSION)).await;
        S.loading.set(false);
        if let Ok(Some(text)) = r { apply(text, at_start); }
    });
}
fn apply(text: String, tidy: bool) {
    let list = match parse(&text, &uc_base::VERSION) { Ok(l) => l, Err(e) => return warning!("[UC/OnlineHats] {e}") };
    *S.applied.borrow_mut() = text;
    let at = folder();
    let mut new = Vec::new();
    for e in &list {
        if !e.pictures().all(|p| here(&at, p)) { info!("[UC/OnlineHats] {}: pictures not here yet", e.key); continue; }
        if let Err(x) = e.pictures().try_for_each(|p| copy(&at, p)) { warning!("[UC/OnlineHats] {}: {x}", e.key); continue; }
        let old = S.known.borrow().get(&e.key).cloned();
        let Some(old) = old else {
            if register(e) { new.push(e.name.clone()); }
            S.known.borrow_mut().insert(e.key.clone(), e.clone());
            continue;
        };
        if old.name != e.name { info!("[UC/OnlineHats] {} renamed to '{}': takes effect after a restart", e.key, e.name); }
        if old.parts != e.parts { exchange(e, &old.name, &at); S.known.borrow_mut().insert(e.key.clone(), Entry { name: old.name, ..e.clone() }); }
    }
    if tidy {
        let keep: BTreeSet<&str> = list.iter().flat_map(|e| e.pictures()).map(|p| &p.file[..]).chain([LIST]).collect();
        for f in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().to_ascii_lowercase();
            if !keep.contains(&n[..]) && f.path().is_file() && std::fs::remove_file(f.path()).is_ok() { info!("[UC/OnlineHats] removed {n} (no longer listed)"); }
        }
    }
    if new.is_empty() { return; }
    // The Other Roles looks at its list of new hats once; this makes it look again
    if tor::HatManagerPatches::isLoaded() { tor::HatManagerPatches::set_isLoaded(false); }
    info!("[UC/OnlineHats] in the hat shop: {}", new.join(", "));
}
fn copy(at: &Path, p: &Picture) -> std::io::Result<()> {
    let name = format!("{PREFIX}{}", p.file);
    let to = tor_folder().join(&name);
    S.on_disk.borrow_mut().insert(name);
    if std::fs::metadata(&to).is_ok_and(|m| m.len() == p.size) { return Ok(()); }
    std::fs::create_dir_all(tor_folder())?;
    std::fs::copy(at.join(&p.file), to).map(|_| ())
}
fn register(e: &Entry) -> bool {
    let list = CustomHatManager::UnregisteredHats();
    if CustomHatManager::ViewDataCache().has(&Str::new(&e.name)) || list.to_vec().iter().any(|h| h.Name().is(&e.name)) { warning!("[UC/OnlineHats] a hat named '{}' already exists, the online one is skipped", e.name); return false; }
    let file = |i: usize| e.parts[i].as_ref().map_or(Str::NULL, |p| Str::new(&format!("{PREFIX}{}", p.file)));
    let h = CustomHat::new();
    h.set_Name(&e.name[..]);
    h.set_Author(e.author.as_deref().unwrap_or(common::REPO_OWNER));
    h.set_Package(uc_base::NAME);
    h.set_Resource(file(MAIN));
    h.set_BackResource(file(BACK));
    h.set_ClimbResource(file(2));
    h.set_FlipResource(file(3));
    h.set_BackFlipResource(file(4));
    h.set_Adaptive(e.adaptive);
    h.set_Bounce(e.bounce);
    h.set_Behind(e.behind || e.parts[BACK].is_some());
    list.add(&h);
    true
}
/// Other pictures for a hat that is in the wardrobe already, also on the heads.
fn exchange(e: &Entry, name: &str, at: &Path) {
    let key = Str::new(name);
    let Some(v) = CustomHatManager::ViewDataCache().get(&key).and_then(|v| v.live()) else { return info!("[UC/OnlineHats] {}: not built by The Other Roles yet, the new pictures load with it", e.key) };
    let part = |i: usize| e.parts[i].as_ref().and_then(|p| std::fs::read(at.join(&p.file)).ok()).and_then(|b| picture(&b, false).live());
    if let Some(s) = part(MAIN) {
        v.set_MainImage(s);
        v.set_FloorImage(s);
        if let Some(s) = part(BACK) { v.set_BackImage(s); }
        if let Some(s) = part(2) { v.set_ClimbImage(s); v.set_LeftClimbImage(s); }
    }
    if let Some(x) = CustomHatManager::ExtensionCache().get(&key) {
        if let Some(s) = part(3) { x.set_FlipImage(s); }
        if let Some(s) = part(4) { x.set_BackFlipImage(s); }
    }
    info!("[UC/OnlineHats] {}: pictures updated live", e.key);
}
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { refresh(false, "lobby joined"); } }

// ---------------------------------------------------------------------------------------------- the command

/// The author, by his account or his friend code.
fn is_owner(p: PlayerControl) -> bool {
    const CODE: &str = "cf2eab42fba217e7af4237f7a3bcd35402f2790602e07d92c6344096701480c6";
    if !p.alive() { return false; }
    let code = people::friend_code(p);
    people::is_author(p) || !code.is_empty() && kit::hex(&kit::sha256(code.as_bytes())) == CODE
}
patch! { SAID = ChatController::M_SendChat, (this: ChatController); prefix @FIRST {
    let Some(field) = this.freeChatField().live() else { return Run };
    let text = field.Text();
    if text.is_null() || !text.to_string().trim().eq_ignore_ascii_case(COMMAND) { return Run; }
    field.Clear();
    if let Some(q) = this.quickChatMenu().live() { q.Clear(); }
    let Some(me) = now::me() else { return Skip };
    let say = |t: &str| this.AddChat(me, &format!("Unknown's Collection: {t}")[..], true);
    if !is_owner(me) { say("this command is only for the mod author."); return Skip; }
    refresh(true, COMMAND);
    let online = now::client().is_some_and(|c| c.AmConnected());
    if online { rpc::send(MODULE, |w| w.Write_Byte(0)); }
    say(if online { "the hat list is being reloaded for everyone in the lobby." } else { "the hat list is being reloaded." });
    Skip
} }
il2::on_test! { "onlinehats" => |a| {
    if a.first() == Some(&"load") { refresh(true, "test"); }
    let known: Vec<String> = S.known.borrow().values().map(|e| format!("{}={}", e.key, e.name)).collect();
    format!("loading {} known {} on disk {}", S.loading.get(), known.join(","), S.on_disk.borrow().len())
}; }

#[cfg(test)]
mod tests {
    use super::*;
    const V: Version = Version([1, 7, 0, 0]);
    fn list(hats: &str) -> String { format!(r#"{{"format":1,"hats":[{hats}]}}"#) }
    fn one(key: &str, name: &str, file: &str, size: i64, more: &str) -> String { format!(r#"{{"key":"{key}","name":"{name}","files":{{"main":{{"file":"{file}","sha256":"{}","size":{size}}}}}{more}}}"#, "aB".repeat(32)) }
    #[test]
    fn a_good_list() {
        let l = parse(&list(&one("santa", "Santa Hat", "extra_santa_1.png", 900, r#","bounce":true,"author":"<b>x""#)), &V).unwrap();
        assert_eq!((l.len(), &l[0].name[..], l[0].bounce, l[0].behind, &l[0].author), (1, "Santa Hat", true, false, &None));
        assert_eq!(l[0].parts[MAIN], Some(Picture { file: "extra_santa_1.png".into(), sha: "ab".repeat(32), size: 900 }));
    }
    #[test]
    fn bad_entries_are_left_out() {
        for bad in [one("Santa", "Santa", "extra_a.png", 900, ""), one("santa", "<b>Santa", "extra_a.png", 900, ""), one("santa", "Santa", "../extra_a.png", 900, ""), one("santa", "Santa", "extra_a/b.png", 900, ""),
            one("santa", "Santa", "extra_a.png", 7, ""), one("santa", "Santa", "extra_a.png", MOST_BYTES + 1, ""), one("santa", "Santa", "extra_a.png", 900, r#","minVersion":"1.8.0""#), r#"{"key":"santa","name":"Santa","files":{}}"#.into()] {
            assert_eq!(parse(&list(&bad), &V), Ok(vec![]), "{bad}");
        }
        let twice = [one("santa", "Santa", "extra_a.png", 900, ""), one("santa", "Other", "extra_b.png", 900, "")].join(",");
        assert_eq!(parse(&list(&twice), &V).unwrap().len(), 1);
        assert!(parse(r#"{"format":2}"#, &V).is_err() && parse("x", &V).is_err());
    }
}
