//! Who gets which role when the intro is over. The host rolls them in an order that changes every time, so no role is served first.
use crate::prelude::*;
use tor::*;

static CLAIMED: MainCell<RefCell<Vec<u8>>> = MainCell::new(RefCell::new(Vec::new()));
/// No flash for a pick in the Role Draft: it would switch off the black screen behind it, and the player chose the role himself.
static SILENT: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
pub fn claimed(id: u8) -> bool { CLAIMED.borrow().contains(&id) }
/// For a role with several holders: each one after the first.
pub fn claim(id: u8, own_reveal: bool) {
    CLAIMED.borrow_mut().push(id);
    show(id, own_reveal);
}
/// Somebody got `r`. A modifier leaves its player free for a role, except the Gambler, as in C#.
pub(crate) fn got(r: &Role, id: u8) {
    if r.def.side != Side::Modifier || r.def.key == "gambler" { CLAIMED.borrow_mut().push(id); }
    show(id, r.def.own_reveal);
}
fn show(id: u8, own_reveal: bool) {
    if !own_reveal && !SILENT.get() && now::me().is_some_and(|m| m.PlayerId() == id) { reveal::play(); }
}
pub(crate) fn silently(f: impl FnOnce()) { SILENT.set(true); let r = guard(std::panic::AssertUnwindSafe(f)); SILENT.set(false); if let Err(e) = r { error!("[Draft] {e}"); } }

/// Alive, without a role of The Other Roles or of this mod.
fn plain(p: PlayerControl, impostor: bool) -> bool {
    net::alive(p) && role::is_impostor(p) == impostor && !claimed(p.PlayerId())
        && role::main_of(p).is_some_and(|r| r.roleId() == if impostor { RoleId::Impostor } else { RoleId::Crewmate })
}
pub fn plain_crewmate(p: PlayerControl) -> bool { plain(p, false) }
pub fn plain_impostor(p: PlayerControl) -> bool { plain(p, true) }
fn is(a: PlayerControl, b: PlayerControl) -> bool { a.alive() && a.same(b) }
pub fn lover(p: PlayerControl) -> bool { is(Lovers::lover1(), p) || is(Lovers::lover2(), p) }
pub fn lobby_size() -> usize { now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).count() }

/// One modifier per player, as in The Other Roles. Bait, Bloody and VIP are asked directly, a living player does not find them in his own list.
pub fn has_modifier(p: PlayerControl) -> bool {
    if !p.alive() { return false; }
    let lists = [Bait::bait(), Bloody::bloody(), Vip::vip(), AntiTeleport::antiTeleport(), Sunglasses::sunglasses(), Invert::invert(), Chameleon::chameleon()];
    if lists.iter().any(|l| !l.is_null() && l.to_vec().into_iter().any(|x| is(x, p))) { return true; }
    if [Lovers::lover1(), Lovers::lover2(), Tiebreaker::tiebreaker(), Mini::mini(), Armored::armored(), Shifter::shifter()].into_iter().any(|x| is(x, p)) { return true; }
    if role::all().iter().any(|r| r.def.side == Side::Modifier && r.is(p)) { return true; }
    // the additional ones of Forgotten Fixes stand only in the list; other mods show things of their own there with numbers beyond
    RoleInfo::getRoleInfoForPlayer(p, true).to_vec().iter().any(|i| !i.is_null() && i.isModifier() && (RoleId::Lover..=RoleId::Shifter).contains(&i.roleId()))
}

fn neutral_slot_free() -> bool {
    let most = CustomOptionHolder::neutralRolesCountMax().getSelection();
    let n = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected()) && RoleInfo::getRoleInfoForPlayer(*p, false).to_vec().iter().any(|r| !r.is_null() && r.isNeutral())).count();
    (n as i32) < most
}
fn pick(r: &'static Role) {
    if r.active() || r.rate.sel() <= 0 || (lobby_size() as f32) < r.min.num() { return; }
    if r.def.side == Side::Neutral && !neutral_slot_free() { return rlog!("[{}] the neutral roles are at their maximum, not rolled.", r.name()); }
    if round::random(10) as i32 >= r.rate.sel() { return; }
    if !(r.def.gate)(false) { return rlog!("[{}] not handed out: its conditions are not met.", r.name()); }
    if let Some(own) = r.def.pick { return own(); }
    let fits = |p: PlayerControl| match r.def.side { Side::Impostor => plain_impostor(p), Side::Crew | Side::Neutral => plain_crewmate(p), Side::Modifier => net::alive(p) && !facade::has_modifier(p) };
    let l: Vec<_> = now::players().into_iter().filter(|p| fits(*p) && (r.def.candidate)(*p)).collect();
    if let Some(p) = round::choose(&l) { r.give(p.PlayerId()); }
}
// First the roles, then those that look at what the others are, then the modifiers: they skip whoever has a role that does not fit.
patch! { INTRO_OVER = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LOW { facade::run_picks(); } }
pub(crate) fn run() {
    if !now::am_host() || !everyone_has_mod() { return; }
    let mut all = role::all();
    // the draft hands out roles only, modifiers are rolled after it as always
    if draft::on() { all.retain(|r| r.def.side == Side::Modifier); }
    for i in (1..all.len()).rev() { all.swap(i, round::random(i + 1)); }
    all.sort_by_key(|r| if r.def.side == Side::Modifier { 2 } else { r.def.late as u8 });
    for r in all { if let Err(e) = guard(|| pick(r)) { error!("[{}] pick failed: {e}", r.def.key); } }
}
on_load! { round::on_reset("Picks", || CLAIMED.borrow_mut().clear()); }
