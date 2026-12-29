//! Texts in the player's language. Tables: one flat JSON map per language, packed with gzip; missing keys come from English.
//! Single texts can be replaced in `BepInEx/config/UTSLocalization/<code>.json`.
//!
//! TOR - Forgotten Fixes chooses the language for all mods and says it in the AppDomain ("UTS.Loc.ActiveCode", "UTS.Loc.Epoch"). Every
//! other mod follows it, and without Forgotten Fixes the language of the game:
//! ```ignore
//! common::texts! { "/res/loc/" }                                       // fn packed(code)
//! loc::source(Source { packed, keys: "uc.", tag: "UCLoc" });           // first line of load()
//! loc::follow();
//! ```
use game::*;
use il2::host::{self, Dir};
use il2::prelude::*;
use std::fmt::Display;
use tor::CustomOption;

/// The languages of the game, in its order, and those only our mods know.
pub const GAME: [&str; 16] = ["en", "latam", "brazilian", "portuguese", "korean", "russian", "dutch", "filipino", "french", "german", "italian", "japanese", "spanish", "schinese", "tchinese", "irish"];
pub const EXTRA: [&str; 10] = ["tr", "pl", "cs", "hu", "ro", "sv", "fi", "uk", "id", "vi"];
pub fn known(code: &str) -> bool { GAME.contains(&code) || EXTRA.contains(&code) }

/// `fn packed(code) -> &'static [u8]` for the files `<folder><code>.gz` of the crate.
#[macro_export]
macro_rules! texts {
    ($dir:literal) => { $crate::texts! { @ $dir "en" "latam" "brazilian" "portuguese" "korean" "russian" "dutch" "filipino" "french" "german" "italian" "japanese" "spanish" "schinese" "tchinese" "irish" "tr" "pl" "cs" "hu" "ro" "sv" "fi" "uk" "id" "vi" } };
    (@ $dir:literal $($code:literal)*) => { fn packed(code: &str) -> &'static [u8] { match code { $($code => include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), $dir, $code, ".gz")),)* _ => &[] } } };
}
/// `keys`: how all keys of the mod begin, the file of the player has those of every mod ("": take all).
#[derive(Clone, Copy)]
pub struct Source { pub packed: fn(&str) -> &'static [u8], pub keys: &'static str, pub tag: &'static str }
/// The texts of one more mod.
pub fn source(from: Source) {
    let mut s = S.borrow_mut();
    let active = if s.code.is_empty() || s.code == "en" { Table::default() } else { Table::load(from, &s.code) };
    s.mods.push(Texts { from, english: Table::load(from, "en"), active });
    s.epoch += 1;
}

/// One text block and a sorted index into it.
#[derive(Default)]
struct Table { text: String, index: Vec<[u32; 3]> }
impl Table {
    fn load(from: Source, code: &str) -> Table {
        let mut t = Table::default();
        match kit::zip::gunzip((from.packed)(code)) { Ok(d) if !d.is_empty() => t.add(&String::from_utf8_lossy(&d), code, ""), Ok(_) => {} Err(e) => warning!("[{}] embedded table {code} failed: {e}", from.tag) }
        if let Ok(own) = std::fs::read_to_string(override_dir().join(format!("{code}.json"))) { t.add(&own, code, from.keys); }
        // the newest entry of a key wins: sort is stable, the last one of equal keys stays
        let text = std::mem::take(&mut t.text);
        let key = |e: &[u32; 3]| &text[e[0] as usize..e[1] as usize];
        t.index.reverse();
        t.index.sort_by(|a, b| key(a).cmp(key(b)));
        t.index.dedup_by(|a, b| key(a) == key(b));
        t.index.shrink_to_fit();
        t.text = text;
        t
    }
    fn add(&mut self, json: &str, code: &str, only: &str) {
        match kit::Json::parse(json.trim_start_matches('\u{feff}')) {
            Ok(j) => for (k, v) in j.map() { if let Some(v) = v.text().filter(|_| k.starts_with(only)) { let a = self.text.len() as u32; self.text += k; let b = self.text.len() as u32; self.text += v; self.index.push([a, b, self.text.len() as u32]); } },
            Err(e) => warning!("[Loc] table {code} failed: {e}"),
        }
    }
    fn get(&self, key: &str) -> Option<&str> {
        let i = self.index.binary_search_by(|e| self.text[e[0] as usize..e[1] as usize].cmp(key)).ok()?;
        let e = self.index[i];
        if e[1] == e[2] { None } else { Some(&self.text[e[1] as usize..e[2] as usize]) }
    }
}
struct Texts { from: Source, english: Table, active: Table }
struct State { mods: Vec<Texts>, vanilla: Table, code: String, epoch: i32, titles: Vec<(CustomOption, &'static str)>, values: Vec<(CustomOption, &'static [&'static str], tor::Array_Managed, usize)>, applied: Vec<fn()> }
static S: MainCell<RefCell<State>> = MainCell::new(RefCell::new(State { mods: Vec::new(), vanilla: Table { text: String::new(), index: Vec::new() }, code: String::new(), epoch: 0, titles: Vec::new(), values: Vec::new(), applied: Vec::new() }));
fn with<R>(f: impl FnOnce(&mut State) -> R) -> R { f(&mut S.borrow_mut()) }
impl State {
    fn find<'a>(&'a self, key: &str, look: impl Fn(&'a Texts) -> Option<&'a str>) -> Option<&'a str> { self.mods.iter().filter(|m| key.starts_with(m.from.keys)).find_map(look) }
    fn english(&self) -> bool { self.code.is_empty() || self.code == "en" }
}

/// The text of a key: this language, else English, else the key itself.
pub fn tr(key: &str) -> String { tr_or(key).unwrap_or_else(|| key.into()) }
/// None when neither this language nor English knows the key.
pub fn tr_or(key: &str) -> Option<String> { with(|s| s.find(key, |m| m.active.get(key).or_else(|| m.english.get(key))).map(str::to_string)) }
/// With values for {0}, {1}, ...: `trf("uts.x", &[&name, &count])`
pub fn trf(key: &str, args: &[&dyn Display]) -> String { fill(&tr(key), args) }
/// string.Format without format codes ("{0:0.0}": format the number yourself and hand over the text).
pub fn fill(t: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(t.len() + 16);
    let mut rest = t;
    while let Some(i) = rest.find(['{', '}']) {
        out += &rest[..i];
        let tail = &rest[i..];
        if tail.starts_with("{{") || tail.starts_with("}}") { out += &tail[..1]; rest = &tail[2..]; continue; }
        let end = tail.find('}').unwrap_or(0);
        match tail.get(1..end).and_then(|n| n.split([':', ',']).next()).and_then(|n| n.parse::<usize>().ok()).and_then(|n| args.get(n)) { Some(a) => { out += &a.to_string(); rest = &tail[end + 1..]; } None => { out += &tail[..1]; rest = &tail[1..]; } }
    }
    out + rest
}
/// Does the table of the active language itself have the key?
pub fn active_has(key: &str) -> bool { with(|s| s.find(key, |m| m.active.get(key).or_else(|| m.english.get(key).filter(|_| s.english()))).is_some()) }
/// Text of the game in one of the extra languages.
pub fn vanilla(string_name: &str) -> Option<String> { with(|s| s.vanilla.get(string_name).map(str::to_string)) }
pub fn code() -> String { with(|s| s.code.clone()) }
/// A language the game itself does not have is active.
pub fn extra() -> bool { EXTRA_ON.get() }
static EXTRA_ON: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Counts up with every (re)applied language: keep built texts together with it.
pub fn epoch() -> i32 { with(|s| s.epoch) }
/// All English texts whose key starts with `prefix`.
pub fn english(prefix: &str) -> Vec<(String, String)> { with(|s| s.mods.iter().flat_map(|m| m.english.index.iter().map(|e| (&m.english.text[e[0] as usize..e[1] as usize], &m.english.text[e[1] as usize..e[2] as usize]))).filter(|(k, _)| k.starts_with(prefix)).map(|(k, v)| (k.into(), v.into())).collect()) }
/// Runs after every change of the language.
pub fn on_language(f: fn()) { with(|s| s.applied.push(f)) }

pub fn bind_title(o: &CustomOption, key: &'static str) { title(o, key); with(|s| s.titles.push((o.clone(), key))); }
fn title(o: &CustomOption, key: &str) { if let Some(t) = tr_or(key) { let now = o.name().to_string(); o.set_name(if now.starts_with("- ") { format!("- {t}") } else { t }); } }
/// `keys`: one key whose text is a "|" list, or one key per value ("=text" stands for itself).
pub fn bind_values(o: &CustomOption, keys: &'static [&'static str]) {
    let original = o.selections();
    let n = original.len();
    values(o, keys, &original, n);
    with(|s| s.values.push((o.clone(), keys, original, n)));
}
fn values(o: &CustomOption, keys: &[&str], original: &tor::Array_Managed, n: usize) {
    let all = if keys.len() == 1 { tr_or(keys[0]) } else { keys.iter().map(|k| match k.strip_prefix('=') { Some(own) => Some(own.into()), None => tr_or(k) }).collect::<Option<Vec<_>>>().map(|v| v.join("|")) };
    // a list of the wrong length: the English originals, like a missing one
    match all { Some(t) if t.split('|').count() == n => o.set_selections(&objects(&t)), _ => o.set_selections(original) }
}
/// All options the mod that is loading has created, by their English text: the title is looked for among the keys that begin with `titles`,
/// each value among those that begin with `values`. Call it once, after the last option.
pub fn bind_by_text(titles: &str, values: &str) {
    let keys = |prefix: &str| { let mut m = std::collections::HashMap::new(); for (k, v) in english(prefix) { m.entry(v).or_insert(k); } m };
    let (titles, texts) = (keys(titles), keys(values));
    let keep = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
    for o in super::opt::of(host::plugin()) {
        let o = o.opt();
        let name = o.name().to_string();
        if let Some(k) = titles.get(name.strip_prefix("- ").unwrap_or(&name)) { bind_title(o, keep(k)); }
        // lists of numbers stay as they are
        let list: Option<Vec<String>> = o.selections().to_vec().iter().map(|v| v.as_text()).collect();
        let Some(list) = list.filter(|l| l.iter().any(|v| texts.contains_key(v))) else { continue };
        let list: Vec<&'static str> = list.iter().map(|v| texts.get(v).map_or_else(|| keep(&format!("={v}")), |k| keep(k))).collect();
        bind_values(o, Box::leak(list.into_boxed_slice()));
    }
}
/// Texts out of a "|" list as object[].
pub fn objects(list: &str) -> tor::Array_Managed { tor::Array_Managed::texts(&list.split('|').collect::<Vec<_>>()) }


/// The language of the game itself.
pub fn game_language() -> &'static str {
    // the settings may not be there yet
    let lang = guard(|| DataManager::Settings().Language().CurrentLanguage().0).unwrap_or(0);
    GAME.get(lang as usize).unwrap_or(&"en")
}
/// Loads the tables of a language, nothing else changes. `vanilla`: also the texts of the game itself, for a language it does not have.
pub fn load(code: &str, vanilla: bool) {
    let extra = EXTRA.contains(&code);
    EXTRA_ON.set(extra);
    with(|s| {
        for m in &mut s.mods { m.active = if code == "en" { Table::default() } else { Table::load(m.from, code) }; }
        s.vanilla = match s.mods.first() { Some(m) if extra && vanilla => Table::load(m.from, &format!("vanilla.{code}")), _ => Table::default() };
        s.code = code.into();
        s.epoch += 1;
    })
}
/// Titles and values of the options in the language that is loaded.
pub fn rebind() {
    let (titles, lists) = with(|s| (s.titles.clone(), s.values.iter().map(|(o, k, a, n)| (o.clone(), *k, tor::Array_Managed(a.0.clone()), *n)).collect::<Vec<_>>()));
    for (o, key) in titles { let _ = guard(|| title(&o, key)); }
    for (o, keys, a, n) in lists { let _ = guard(|| values(&o, keys, &a, n)); }
}
/// Tells everybody who asked with `on_language`.
pub fn announce(reason: &str) {
    let (applied, code, n) = with(|s| (s.applied.clone(), s.code.clone(), s.mods.iter().map(|m| if s.english() { m.english.index.len() } else { m.active.index.len() }).sum::<usize>()));
    let tag = with(|s| s.mods.first().map_or("Loc", |m| m.from.tag));
    for f in applied { if let Err(e) = guard(f) { warning!("[{tag}] {e}"); } }
    info!("[{tag}] language \"{code}\" applied ({n} keys, {reason})");
}
pub fn override_dir() -> std::path::PathBuf {
    let d = host::path(Dir::Config).join("UTSLocalization");
    let _ = std::fs::create_dir_all(&d);
    d
}

// ---- a mod that follows Forgotten Fixes

static FOLLOWED: MainCell<Cell<Option<i32>>> = MainCell::new(Cell::new(None));
static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
/// Loads the texts, and again whenever the language changes. Nothing to do when Forgotten Fixes is in this DLL and has started: it does both.
pub fn follow() { if !MASTER.get() { apply("initial load") } }
static MASTER: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Forgotten Fixes is here and chooses the language for all.
pub fn lead() { MASTER.set(true) }
fn chosen() -> (&'static str, i32) {
    let own = host::data("UTS.Loc.ActiveCode").as_text().and_then(|c| GAME.iter().chain(&EXTRA).find(|k| **k == c).copied());
    (own.unwrap_or_else(game_language), host::data("UTS.Loc.Epoch").as_int().unwrap_or(-1))
}
fn apply(reason: &str) {
    let (code, epoch) = chosen();
    FOLLOWED.set(Some(epoch));
    load(code, false);
    rebind();
    announce(reason);
}
fn look() {
    if MASTER.get() { return; }
    let (code, epoch) = chosen();
    if with(|s| s.code != code) { apply("language change") } else if FOLLOWED.get() != Some(epoch) { apply("epoch change") }
}
every_frame! { FOLLOW @16; when { FOLLOWED.get().is_some() } { let t = engine::unscaled_time(); if t >= NEXT.get() && super::now::hud().is_some() { NEXT.set(t + 0.5); look(); } } }
patch! { FOLLOW_MENU = MainMenuManager::M_Start, (this: MainMenuManager); when { FOLLOWED.get().is_some() } postfix { look(); } }

/// A text in a language of the caller's choice. That table stays loaded.
pub fn tr_in(code: &str, key: &str) -> String {
    static OTHERS: MainCell<RefCell<Vec<(&'static str, String, Table)>>> = MainCell::new(RefCell::new(Vec::new()));
    if !known(code) || with(|s| s.code == code) { return tr(key); }
    let mods = with(|s| s.mods.iter().map(|m| m.from).filter(|f| key.starts_with(f.keys)).collect::<Vec<_>>());
    let mut o = OTHERS.borrow_mut();
    for from in mods {
        if !o.iter().any(|t| t.0 == from.tag && t.1 == code) { o.push((from.tag, code.into(), Table::load(from, code))); }
        if let Some(t) = o.iter().find(|t| t.0 == from.tag && t.1 == code).and_then(|t| t.2.get(key)) { return t.into(); }
    }
    with(|s| s.find(key, |m| m.english.get(key)).map(String::from)).unwrap_or_else(|| key.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn format() {
        assert_eq!(fill("{0} of {1}{{x}}", &[&3, &"b"]), "3 of b{x}");
        assert_eq!(fill("no {5} { end", &[&3]), "no {5} { end");
    }
    #[test]
    fn table() {
        let mut t = Table::default();
        t.add("{\"b\":\"1\",\"a\":\"\\u00e4\\n\",\"c\":\"\"}", "x", "");
        t.add("{\"uts.x\":\"1\",\"d\":\"2\"}", "x", "d");
        t.index.sort_by_key(|e| t.text[e[0] as usize..e[1] as usize].to_string());
        assert_eq!((t.get("a"), t.get("b"), t.get("c"), t.get("d"), t.get("uts.x")), (Some("ä\n"), Some("1"), None, Some("2"), None));
    }
}
