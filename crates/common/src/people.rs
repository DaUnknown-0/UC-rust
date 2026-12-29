//! Who a player is across rounds, lobbies, renames and restarts: one key for every memory about a player.
//! "puid:<id>" (the account), else the friend code, else "name:<name>".
//!
//! Entries from before the account ids are keyed by friend code. When a player with an account id is seen, his old key is
//! renamed in every registered store, once per game start.
use super::now;
use game::*;
use il2::prelude::*;
use std::collections::HashSet;

fn part(p: PlayerControl, f: fn(NetworkedPlayerInfo) -> Str) -> String { now::data(p).map(|d| f(d).to_string()).unwrap_or_default() }
fn puid(p: PlayerControl) -> String { part(p, |d| d.Puid()) }
pub fn friend_code(p: PlayerControl) -> String { part(p, |d| d.FriendCode()) }
pub fn name(p: PlayerControl) -> String { part(p, |d| d.PlayerName()) }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeyKind { None, Puid, FriendCode, Name }
pub fn kind(p: PlayerControl) -> KeyKind { if !puid(p).is_empty() { KeyKind::Puid } else if !friend_code(p).is_empty() { KeyKind::FriendCode } else if !name(p).is_empty() { KeyKind::Name } else { KeyKind::None } }
/// The key of a player, empty when nothing is known yet.
pub fn key(p: PlayerControl) -> String {
    let id = puid(p);
    if !id.is_empty() { return format!("puid:{}", no_control(&id)); }
    let code = friend_code(p);
    if !code.is_empty() { return no_control(&code); }
    let n = name(p);
    if n.is_empty() { n } else { format!("name:{}", no_control(&n)) }
}
/// Control characters would break the files, in which a line is one entry.
pub fn no_control(s: &str) -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect() }

type Rename = fn(old: &str, new: &str) -> bool;
static STORES: MainCell<RefCell<Vec<(&'static str, Rename)>>> = MainCell::new(RefCell::new(Vec::new()));
static DONE: MainCell<RefCell<Option<HashSet<String>>>> = MainCell::new(RefCell::new(None));
static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
/// `rename` moves the entries of the old key to the new one (merging when both exist) and says whether there were any.
pub fn register_store(name: &'static str, rename: Rename) { STORES.borrow_mut().push((name, rename)) }
fn first_time(s: String) -> bool { DONE.borrow_mut().get_or_insert_default().insert(s) }
/// Call before reading a store. Does its work at most every two seconds, `force` at once.
pub fn migrate(force: bool) {
    let t = engine::real_time();
    if !force && t < NEXT.get() { return; }
    NEXT.set(t + 2.0);
    for p in now::players() {
        if !now::data(p).is_some_and(|d| !d.Disconnected()) { continue; }
        let (kind, key) = (kind(p), key(p));
        if key.is_empty() { continue; }
        let code = friend_code(p);
        if first_time(key.clone()) {
            info!("[PlayerIdentity] {}: {}, friend code {}.", name(p), match kind { KeyKind::Puid => "PUID", KeyKind::FriendCode => "friend code (no PUID)", _ => "name only" }, if code.is_empty() { "empty" } else { "present" });
        }
        if kind != KeyKind::Puid || code.is_empty() || !first_time(format!("{code}\n{key}")) { continue; }
        for (store, rename) in STORES.borrow().iter() {
            if rename(&code, &key) { info!("[PlayerIdentity] {store}: entries of {} now stored under {} ({}).", short(&code), short(&key), name(p)); }
        }
    }
}
fn short(key: &str) -> String {
    if let Some(id) = key.strip_prefix("puid:") { return if id.len() > 6 { format!("puid:{}...", id.chars().take(6).collect::<String>()) } else { key.into() }; }
    if key.starts_with("name:") { key.into() } else { "friend code".into() }
}

/// SHA-256 of the account ids of the author of the mod.
const AUTHOR: [&str; 1] = ["d10f0e308524211c45d93ec3300efca28e35488ea35598196c67b1ababb7fc19"];
static AUTHOR_CHECK: MainCell<RefCell<Option<std::collections::HashMap<String, bool>>>> = MainCell::new(RefCell::new(None));
/// The player is the author of the mod. Only his account may start his fun commands.
pub fn is_author(p: PlayerControl) -> bool { is_author_id(&puid(p)) }
pub fn is_author_id(puid: &str) -> bool {
    if puid.is_empty() { return false; }
    let mut c = AUTHOR_CHECK.borrow_mut();
    let c = c.get_or_insert_default();
    if let Some(k) = c.get(puid) { return *k; }
    if c.len() > 512 { c.clear(); }
    let yes = AUTHOR.contains(&kit::hex(&kit::sha256(puid.as_bytes())).as_str());
    c.insert(puid.into(), yes);
    yes
}
