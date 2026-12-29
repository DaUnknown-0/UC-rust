//! The names of our mods at the ping counter: one loaded mod shows its line, two or more fold into a clickable "Unknown's Collective
//! (N)", which opens to the full list. The click also shows or hides the shared credit line. Every one of the C# mods carries the same
//! code (UnknownsCollective.cs), so the state lies in the AppDomain, and whoever comes first in a frame writes the block.
//!
//! `on_load! { collective::show("com.tormod.x", || Some(line)); }`, asked once a second. `None`: this mod has nothing to say right now.
use game::*;
use il2::api;
use il2::host::{self, Thunk};
use il2::meta::{field_offset, ClassRef, Field};
use il2::prelude::*;

type Line = fn() -> Option<String>;
static OWN: MainCell<RefCell<Vec<(&'static str, Line)>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn show(guid: &'static str, line: Line) { OWN.borrow_mut().push((guid, line)) }

const MEMBERS: &str = "TORMods.CollectiveMembers";
const MEMBERS_VERSION: &str = "TORMods.CollectiveVersion";
const EXPANDED: &str = "TORMods.CollectiveExpanded";
const CREDIT: &str = "TORMods.DaUnknownCreditVisible";
/// Real time of the last click, so that only one of the mods takes it.
const LAST_TOGGLE: &str = "TORMods.CollectiveLastToggle";
const DICT: &str = "System.Collections.Generic.Dictionary{string,string}";

/// The last text that came in and what became of it. The game writes the same text every frame, so most frames end here.
struct Memo { before: Gc<Str>, after: Gc<Str>, until: f32, lines: Lines }
/// What the block is made of. Asked for once a second.
struct Lines { members: Vec<String>, expanded: bool, credit: bool }
static MEMO: MainCell<RefCell<Option<Memo>>> = MainCell::new(RefCell::new(None));

// Low: after TOR's own part.
patch! { VERSION_LINE = PingTracker::M_Update, (this: PingTracker); when { !OWN.borrow().is_empty() } postfix @LOW { if let Some(t) = this.text().live() { line(t); } } }
fn line(t: TextMeshPro) {
    let now = t.text();
    if now.is_empty() { return; }
    let click = Input::GetMouseButtonDown(0);
    let time = engine::real_time();
    if let Some(m) = &*MEMO.borrow() {
        if !click && time < m.until {
            let after = m.after.get();
            if now.units() == after.units() { return; }
            if now.units() == m.before.get().units() { put(t, after); return; }
        }
    }
    // The ping changes all the time, the lines of the mods hardly ever. After a click another mod may still turn the switches.
    let old = MEMO.take().filter(|m| !click && time < m.until);
    let (lines, until) = match old { Some(m) => (m.lines, m.until), None => {
        let members = contribute();
        (Lines { members, expanded: host::data(EXPANDED).as_bool(), credit: host::data(CREDIT).as_bool() }, time + if click { 0.05 } else { 1.0 })
    } };
    if lines.members.is_empty() { return; }
    let before = now.to_string();
    let keep = |after: Str, lines: Lines, until: f32| *MEMO.borrow_mut() = Some(Memo { before: Gc::new(now), after: Gc::new(after), until, lines });
    // Another mod was faster this frame, and has taken the click.
    if before.contains("unknownsCollective") { keep(now, lines, until); return; }
    let mut lines = lines;
    if click {
        if let Err(e) = guard(|| clicked(t)) { warning!("[Collective] click: {e}"); }
        (lines.expanded, lines.credit) = (host::data(EXPANDED).as_bool(), host::data(CREDIT).as_bool());
    }
    let after = Str::new(&compose(&before, &lines.members, lines.expanded, lines.credit));
    put(t, after);
    keep(after, lines, until);
}
/// The game and The Other Roles have just written the label, so it is marked as changed already: only the text goes in.
static CHANGED: Field = Field::new(&C_TMP_Text, "m_havePropertiesChanged\0");
fn put(t: TextMeshPro, text: Str) { if il2::obj::read::<u8>(t.0, CHANGED.offset(), "TMP_Text.m_havePropertiesChanged") != 0 { t.set_m_text(text); } else { t.set_text(text); } }
/// Hands our lines in (or takes them out) and returns those of all mods.
fn contribute() -> Vec<String> {
    static ALL: Thunk = Thunk::new("all|System.Collections.Generic.Dictionary{string,string}");
    let mut d = host::data(MEMBERS);
    if !d.is(DICT) { d = thunk!("new|System.Collections.Generic.Dictionary{string,string}|" => Managed); host::set_data(MEMBERS, &d); }
    let read = || tor::copy(&ALL, &d).into_iter().map(|[k, v]| (Str(k as _), Str(v as _)));
    let mut changed = false;
    for (guid, own) in OWN.borrow().iter() {
        let there = read().find(|(k, _)| k.is(guid)).map(|(_, v)| v);
        changed |= match own() {
            Some(line) if !there.is_some_and(|v| v.is(&line)) => { thunk!("call|System.Collections.Generic.Dictionary{string,string}|set_Item" => (), &d => &Managed, Str::new(guid) => Str, Str::new(&line) => Str); true }
            None if there.is_some() => thunk!("call|System.Collections.Generic.Dictionary{string,string}|Remove|string" => bool, &d => &Managed, Str::new(guid) => Str),
            _ => false,
        };
    }
    // The version tells the C# copies that a line has changed.
    if changed { host::set_data(MEMBERS_VERSION, &Managed::int(host::data(MEMBERS_VERSION).as_int().unwrap_or(0) + 1)); }
    read().map(|(_, v)| tor::text(v)).collect()
}
/// The block goes below the first line, the credit below the line with TOR's authors.
fn compose(text: &str, members: &[String], expanded: bool, credit: bool) -> String {
    const NAME: &str = "<link=\"unknownsCollectiveToggle\"><color=#B892FF>Unknown's Collective</color>";
    // ">" and "v" instead of arrows: the font of the HUD only has ASCII
    let block = match members {
        [one] => format!("<link=\"unknownsCollectiveSole\">{one}</link>"),
        _ if !expanded => format!("{NAME} ({}) ></link>", members.len()),
        _ => { let mut l = members.to_vec(); l.sort(); format!("{NAME} v</link>\n{}", l.join("\n")) }
    };
    let mut out = match text.split_once('\n') { Some((a, b)) => format!("{a}\n{block}\n{b}"), None => format!("{text}\n{block}") };
    if credit && !out.contains("DaUnknown") {
        let end = out.find("Bavari").and_then(|a| out[a..].find('\n').map(|n| a + n)).unwrap_or(out.len());
        out.insert_str(end, "\n<size=70%>Modded by <color=#FCCE03FF>DaUnknown</color></size>");
    }
    out
}
fn clicked(t: TextMeshPro) {
    let cam = match t.canvas().live() {
        Some(c) if c.renderMode() == RenderMode::ScreenSpaceOverlay => Camera::NULL,
        Some(c) if c.worldCamera().alive() => c.worldCamera(),
        _ => Camera(engine::main_camera().0),
    };
    let link = TMP_TextUtilities::FindIntersectingLink(t, Input::mousePosition(), cam);
    if link < 0 { return; }
    static INFO: ClassRef = ClassRef::new("Unity.TextMeshPro.dll\0", "TMPro\0", "TMP_LinkInfo\0");
    let links = t.textInfo().linkInfo();
    let (Some(chars), Some(len)) = (item::<Arr<u16>>(links, &INFO, link, "linkID\0"), item::<i32>(links, &INFO, link, "linkIdLength\0")) else { return };
    if chars.is_null() { return; }
    let id: String = char::decode_utf16(chars.iter().take(len as usize)).flatten().collect();
    let all = id == "unknownsCollectiveToggle";
    if !all && id != "unknownsCollectiveSole" || engine::real_time() - host::data(LAST_TOGGLE).as_float().unwrap_or(-999.0) < 0.5 { return; }
    host::set_data(LAST_TOGGLE, &Managed::float(engine::real_time()));
    let flip = |key: &str| host::set_data(key, &Managed::bool(!host::data(key).as_bool()));
    flip(CREDIT);
    if all { flip(EXPANDED); }
}
/// A field of an element in an array of structs that the bindings do not have.
pub fn item<T: Copy>(array: Obj, class: &'static ClassRef, i: i32, field: &str) -> Option<T> {
    const HEAD: usize = 8; // of an object: class and monitor. An array adds bounds and length.
    if array.is_null() { return None; }
    unsafe {
        let p = array.0 as *const u8;
        if i < 0 || i as usize >= *(p.add(12) as *const usize) { return None; }
        let size = api::class_instance_size(class.get()) as usize - HEAD;
        Some((p.add(16 + i as usize * size + field_offset(class.get(), field) - HEAD) as *const T).read_unaligned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn block() {
        let m = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(compose("TOR v4\nby Bavari and more\nPing: 3", &m(&["A v1"]), true, false), "TOR v4\n<link=\"unknownsCollectiveSole\">A v1</link>\nby Bavari and more\nPing: 3");
        assert_eq!(compose("Ping", &m(&["B", "A"]), false, false), "Ping\n<link=\"unknownsCollectiveToggle\"><color=#B892FF>Unknown's Collective</color> (2) ></link>");
        let open = compose("TOR\nby Bavari\nPing", &m(&["B", "A"]), true, true);
        assert_eq!(open, "TOR\n<link=\"unknownsCollectiveToggle\"><color=#B892FF>Unknown's Collective</color> v</link>\nA\nB\nby Bavari\n<size=70%>Modded by <color=#FCCE03FF>DaUnknown</color></size>\nPing");
        assert!(compose("x DaUnknown", &m(&["A"]), false, true).ends_with("A</link>") && compose("x", &m(&["A"]), false, true).ends_with("DaUnknown</color></size>"));
    }
}
