//! For our other mods as long as they are C#: they find the classes of the C# version in our loader (`loader/mods/UnknownsCollection`: Facades.cs,
//! Roles.cs, Vorbis.cs) and this file stands behind them. It fills `UnknownsCollection.Native`, writes who has a role into the fields of its class,
//! and calls the methods that others patch with Harmony at the moment the C# version did, to go on with what they give back.
//!
//! Rare questions come as a word with arguments. A package answers for what it has:
//! ```ignore
//! uc_base::answers! { "scrub" => |a| yes(send_scrub(arg(a, 0))); }        // in C#: Native.Yes("scrub", pid)
//! uc_base::mirror!("Scout|abilityActive", on => bool);                    // a field others read
//! ```
use crate::prelude::*;
use std::str::FromStr;
use common::collection::{self, Guest, Team};
use tor::{Dict_u8_i32, List_RoleInfo, RoleInfo};

type Answer = fn(&[&str]) -> String;
static ANSWERS: MainCell<RefCell<Vec<(&'static str, Answer)>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn answer(word: &'static str, f: Answer) { ANSWERS.borrow_mut().push((word, f)) }
#[macro_export]
macro_rules! answers { ($($word:literal => $f:expr;)*) => { il2::on_load! { $($crate::facade::answer($word, $f);)* } }; }
/// Writes a static field or property of one of the C# classes. Nothing happens in a unit test.
#[macro_export]
macro_rules! mirror { ($field:literal, $v:expr => $t:ty) => { if il2::host::api().is_some() { if let Err(e) = guard(|| il2::thunk!(concat!("sset|UnknownsCollection.", $field) => (), $v => $t)) { error!("{}: {e}", $field); } } }; }

/// With The Other Roles in Rust no mod in C# runs, and what speaks of its types in our loader cannot be used.
fn shells() -> bool { host::api().is_some() && !il2::own::active() }

/// The argument in this place, 0, false or "" when it makes no sense.
pub fn arg<T: FromStr + Default>(a: &[&str], i: usize) -> T { a.get(i).and_then(|x| x.parse().ok()).unwrap_or_default() }
pub fn flag(a: &[&str], i: usize) -> bool { a.get(i) == Some(&"1") }
/// "1,2,3"
pub fn list<T: FromStr>(a: &[&str], i: usize) -> Vec<T> { a.get(i).map_or(Vec::new(), |l| l.split(',').filter_map(|x| x.parse().ok()).collect()) }
pub fn yes(b: bool) -> String { if b { "1".into() } else { String::new() } }
fn done(_: ()) -> String { String::new() }

pub(crate) fn call(question: &str) -> String {
    let a: Vec<&str> = question.split('\t').collect();
    let find = |word: &str| ANSWERS.borrow().iter().find(|x| x.0 == word).map(|x| x.1);
    if a[0] == "clean" {
        // most roles clean up by themselves when they change hands
        if let Some(f) = find(&format!("clean.{}", a.get(1).unwrap_or(&""))) { return f(&a[2..]); }
        return done(a.get(1).and_then(|k| role::by_key(k)).map_or((), |r| (r.def.residue)()));
    }
    match find(a[0]) { Some(f) => f(&a[1..]), None => { warning!("another mod asks for \"{}\", which nobody here knows.", a[0]); String::new() } }
}
answers! {
    "give" => |a| {
        let (Some(r), id) = (a.first().and_then(|k| role::by_key(k)), arg(a, 1)) else { return String::new() };
        let more: Vec<u8> = (2..a.len()).map(|i| arg(a, i)).collect();
        done(if more.is_empty() || id == NOBODY { r.give(id) } else { r.give_with(id, &more) })
    };
    "module" => |a| done({ OTHERS.set(true); rpc::register(arg(a, 0), foreign) });
    "warn" => |a| done(warning!("{}", a.join(" ")));
    "claimed" => |a| yes(picks::claimed(arg(a, 0)));
    "claim" => |a| done(if arg::<u8>(a, 0) != NOBODY { picks::claim(arg(a, 0), flag(a, 1)) });
    "reveal" => |_| done(reveal::play());
    "players" => |_| picks::lobby_size().to_string();
    "expect" => |a| done(tasks::expect(arg(a, 0), list(a, 1)));
    "crash" => |_| ports::force_crash();
    "defuse" => |a| ports::force_defuse(arg(a, 0));
}
pub(crate) fn about(question: i32, p: PlayerControl) -> bool {
    p.alive() && match question { 0 => net::alive(p), 1 => picks::lover(p), 2 => picks::plain_crewmate(p), 3 => modifier(p), 4 => ports::disguised(p), _ => false }
}
pub(crate) fn picture(name: &str) -> Sprite {
    static WHITE: Icon = Icon::new(asset!("overlay_white.png"), 100.0);
    match name { "dot" => fx::dot(), "white" => WHITE.get(), _ => Sprite::NULL }
}

// ---- messages of other mods on our channel

static OTHERS: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Another mod works with this one: it has a module on our channel.
pub fn others() -> bool { OTHERS.get() }
fn foreign(r: MessageReader, sender: PlayerControl) { thunk!("call|UnknownsCollection.UCRpc|Receive" => (), common::rpc::module() => u8, r => MessageReader, sender => PlayerControl) }

// ---- who has what

/// After every change. The Judges stand in a list.
pub(crate) fn seat(r: &Role) {
    if host::api().is_none() { return; }
    let told = guard(|| match r.def.holds.filter(|_| r.def.key == "judge") {
        Some(_) if !shells() => {}
        Some(f) => { let ids = now::players().into_iter().map(|p| p.PlayerId()).filter(|i| f(*i)).map(|i| i.to_string()).collect::<Vec<_>>().join(","); thunk!("call|UnknownsCollection.Native|Judges" => (), Str::new(&ids) => Str) }
        None => thunk!("call|UnknownsCollection.Native|Seat" => (), Str::new(r.def.key) => Str, r.holder().unwrap_or(PlayerControl::NULL) => PlayerControl),
    });
    if let Err(e) = told { error!("[{}] the other mods do not know who has it: {e}", r.def.key); }
}

// ---- methods that others patch

// A mod in this DLL stands in `collection::guests()`, one in C# has hung itself into the classes of our loader.

/// Some role is on, ours or one of a mod that builds on this one.
pub(crate) fn needed() -> bool { role::any_enabled() || collection::needed_by_others() || others() && thunk!("call|UnknownsCollection.TeslaVersionHandshake|AnyUCRoleEnabled" => bool) }
pub(crate) fn draft_runs() -> bool {
    if collection::no_roles() { return false; }
    if !shells() { return tor::CustomOptionHolder::isDraftMode().some().is_some_and(|o| o.getBool()); }
    thunk!("call|UnknownsCollection.UCRoleDraft|DraftWillRun" => bool)
}
/// Hands out the roles, unless a mod with a game mode of its own says no.
pub(crate) fn run_picks() { if collection::no_roles() { return; } if shells() { thunk!("call|UnknownsCollection.UCPromotion|RunPicks" => ()) } else { picks::run() } }
pub(crate) fn has_modifier(p: PlayerControl) -> bool { if shells() { thunk!("call|UnknownsCollection.UCPromotion|HasAnyModifier" => bool, p => PlayerControl) } else { modifier(p) } }
/// As far as this DLL knows.
fn modifier(p: PlayerControl) -> bool { picks::has_modifier(p) || guests(|g| g.team() == Team::Modifier && g.holder().is_some_and(|h| h.same(p))).next().is_some() }
fn guests(which: impl Fn(&dyn Guest) -> bool) -> impl Iterator<Item = &'static dyn Guest> { collection::guests().into_iter().filter(move |g| which(*g)) }

/// Taken in this draft: number, player.
static DRAFTED: MainCell<RefCell<Vec<(u8, u8)>>> = MainCell::new(RefCell::new(Vec::new()));
/// Entries of other mods in the Role Draft: put into the list of The Other Roles, taken out again, their chances, taken by a player (false: not one of those).
pub(crate) fn draft_offer() {
    DRAFTED.borrow_mut().clear();
    for g in guests(|g| g.draft() != 0 && g.chance() > 0) { RoleInfo::allRoleInfos().add(&g.draft_info()); }
    if shells() { thunk!("call|UnknownsCollection.UCRoleDraft|Offer" => ()) }
}
pub(crate) fn draft_over() {
    DRAFTED.borrow_mut().clear();
    for g in guests(|g| g.draft() != 0) { RoleInfo::allRoleInfos().remove(&g.draft_info()); }
    if shells() { thunk!("call|UnknownsCollection.UCRoleDraft|RemoveAll" => ()) }
}
pub(crate) fn draft_rates(impostors: &Dict_u8_i32, crew: &Dict_u8_i32) {
    for g in guests(|g| g.draft() != 0) {
        let to = if g.team() == Team::Impostor { impostors } else { crew };
        if to.is_null() { continue; }
        let chance = g.chance();
        if DRAFTED.borrow().iter().any(|d| d.0 == g.draft()) { to.set(&g.draft(), &0); } else if chance > 0 { to.set(&g.draft(), &chance); } else { to.remove(&g.draft()); }
    }
    if shells() { thunk!("call|UnknownsCollection.UCRoleDraft|Rates" => (), impostors => &Dict_u8_i32, crew => &Dict_u8_i32) }
}
pub(crate) fn draft_take(number: u8, player: u8) -> bool {
    let Some(g) = guests(|g| g.draft() == number && number != 0).next() else { return shells() && thunk!("call|UnknownsCollection.UCRoleDraft|Take" => bool, number => u8, player => u8) };
    let first = DRAFTED.borrow().iter().find(|d| d.0 == number).map(|d| d.1);
    match first {
        Some(p) if p != player => warning!("[Draft] {} was already taken by player {p}, player {player} does not get it as well.", g.key()),
        _ => { DRAFTED.borrow_mut().push((number, player)); g.take(player); }
    }
    true
}

/// Entries of other mods for the grid of the Guesser. The same order for everybody who has the same mods.
pub(crate) fn grid_entries() -> Vec<RoleInfo> {
    let mut l: Vec<RoleInfo> = guests(|g| g.team() != Team::Modifier).map(|g| g.info()).collect();
    if others() { l.extend(thunk!("call|UnknownsCollection.UCGuesser|Foreign" => List_RoleInfo).to_vec()); }
    l
}
/// They put theirs into the list of The Other Roles, or take them out.
pub(crate) fn grid_sync(add: bool) {
    let all = RoleInfo::allRoleInfos();
    for g in guests(|g| g.team() != Team::Modifier) {
        let e = g.info();
        let after = if g.team() == Team::Impostor { RoleInfo::impostor() } else { RoleInfo::crewmate() };
        if !(add && g.guess()) { while all.remove(&e) {} } else if !all.contains(&e) { all.insert(all.to_vec().iter().position(|r| r.same(&after)).map_or(all.len(), |i| i + 1), &e); }
    }
    if others() { if let Err(e) = guard(|| thunk!("call|UnknownsCollection.UCGuesser|Sync" => (), add => bool)) { error!("[Guesser] entries of other mods: {e}"); } }
}

// ---- in every frame, when a round is over

fn ticking() -> bool { unsafe { *(il2::addr!("addr|UnknownsCollection.UCFx|ticking") as *const i32) > 0 } }
patch! { TICKS = HudManager::M_Update, (this: HudManager); while { ticking() } postfix { thunk!("call|UnknownsCollection.UCFx|RunTicks" => ()); } }

// ---- sounds, also on threads that are not ours

#[repr(C)]
struct Ogg { open: unsafe extern "C" fn(*const u8, i32, *mut i64) -> *mut kit::sound::Reader, read: unsafe extern "C" fn(*mut kit::sound::Reader, *mut f32, i32) -> i32, close: unsafe extern "C" fn(*mut kit::sound::Reader) }
static OGG: Ogg = Ogg { open: ogg_open, read: ogg_read, close: ogg_close };
fn safe<R>(or: R, f: impl FnOnce() -> R) -> R { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(or) }
unsafe extern "C" fn ogg_open(data: *const u8, len: i32, head: *mut i64) -> *mut kit::sound::Reader {
    safe(std::ptr::null_mut(), || {
        if data.is_null() || len <= 0 { return std::ptr::null_mut(); }
        let Ok(r) = kit::sound::Reader::new(std::slice::from_raw_parts(data, len as usize).to_vec()) else { return std::ptr::null_mut() };
        for (i, n) in [r.channels as i64, r.rate as i64, r.total as i64].into_iter().enumerate() { *head.add(i) = n; }
        Box::into_raw(Box::new(r))
    })
}
unsafe extern "C" fn ogg_read(r: *mut kit::sound::Reader, to: *mut f32, n: i32) -> i32 { safe(0, || if n <= 0 { 0 } else { (*r).read(std::slice::from_raw_parts_mut(to, n as usize)) as i32 }) }
unsafe extern "C" fn ogg_close(r: *mut kit::sound::Reader) { safe((), || drop(Box::from_raw(r))) }

// ---- the start

macro_rules! give { ($field:literal, $f:expr) => { thunk!(concat!("sset|UnknownsCollection.Native|", $field) => (), &$f => &Managed) }; }
on_load! {
    give!("Call", net_fn!("System.Func{string,string}", |q: Str| -> Str { Str::new(&call(&q.to_string())) }));
    give!("About", net_fn!("System.Func{int,PlayerControl,bool}", |question: i32, p: PlayerControl| -> bool { about(question, p) }));
    give!("Everyone", net_fn!("System.Func{bool}", | | -> bool { everyone_has_mod() }));
    give!("Enabled", net_fn!("System.Func{bool}", | | -> bool { role::any_enabled() || collection::needed_by_others() }));
    give!("Picks", net_fn!("action", | | { picks::run() }));
    give!("Subtract", net_fn!("System.Action{GameData,NetworkedPlayerInfo}", |g: GameData, d: NetworkedPlayerInfo| { tasks::subtract(g, d) }));
    give!("Picture", net_fn!("System.Func{string,UnityEngine.Sprite}", |name: Str| -> Sprite { picture(&name.to_string()) }));
    give!("Torch", net_fn!("System.Func{ShipStatus,float}", |s: ShipStatus| -> f32 { common::collection::torch(s) }));
    thunk!("sset|UnknownsCollection.Native|Ogg" => (), std::ptr::addr_of!(OGG) as usize => usize);
    round::on_clear("UCFx", || thunk!("call|UnknownsCollection.UCFx|RunResets" => ()));
    moves::on_lost(|id, cause| thunk!("call|UnknownsCollection.Native|Lost" => (), id => u8, cause as i32 => i32));
    loc::on_language(language);
}
fn language() { mirror!("UCLocalization|ActiveCode", Str::new(&loc::code()) => Str); }
/// A button was made. Others know only one of them, by the name of its field.
pub(crate) fn button(text: &str, b: &tor::CustomButton) { if shells() && text == "uc.ui.saboteur.button_search" { mirror!("Saboteur|searchButton", b => &tor::CustomButton); } }
pub(crate) fn options_done() {
    language();
    if !shells() { return; }
    let ids = common::opt::of(host::plugin()).iter().map(|o| o.id().to_string()).collect::<Vec<_>>().join(",");
    if let Err(e) = guard(|| thunk!("call|UnknownsCollection.Native|Options" => (), Str::new(&ids) => Str)) { error!("the other mods do not know our options: {e}"); }
    if let Some(o) = common::opt::by_id(1556) { mirror!("Werewolf|FormDuration", o.opt() => &tor::CustomOption); }
}

il2::on_test! {
    // facade [player]: what the patches of other mods change, as our own code hears it
    "facade" => |a| {
        let p = a.first().and_then(|i| i.parse().ok()).and_then(now::player).or_else(now::me);
        format!("others {} needed {} draft {} modifier {:?} grid [{}] ticking {}", others(), needed(), draft_runs(), p.map(has_modifier), grid_entries().iter().map(|e| e.name().to_string()).collect::<Vec<_>>().join(", "), ticking())
    };
    // offer [number player]: what they add to the Role Draft; then this player takes that number
    "offer" => |a| {
        let all = RoleInfo::allRoleInfos();
        let before = all.to_vec();
        draft_offer();
        let new = all.to_vec().iter().filter(|r| !before.iter().any(|b| b.same(r))).map(|r| format!("{} {}", r.roleId().0, r.name())).collect::<Vec<_>>().join(", ");
        let took = if let [n, p] = a { draft_take(n.parse().unwrap_or(0), p.parse().unwrap_or(NOBODY)).to_string() } else { "-".into() };
        draft_over();
        format!("[{new}] took {took} left {}", all.len() - before.len())
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arguments() {
        let a = ["7", "1", "3,4,5", "1.5", ""];
        assert_eq!((arg::<u8>(&a, 0), flag(&a, 1), list::<u32>(&a, 2), arg::<f32>(&a, 3), arg::<u8>(&a, 9)), (7, true, vec![3, 4, 5], 1.5, 0));
        assert!(list::<u8>(&a, 4).is_empty() && !flag(&a, 0));
    }
}
