//! Roles that change hands in the middle of a round. The Other Roles moves only its own; the host sends after it what happens to ours, with the
//! message every role already has, so all clients end up the same.
//!   Thief      takes the role of an Impostor he kills or guesses
//!   Shifter    swaps crew roles
//!   Sidekick, Eraser   the player loses his roles (modifiers stay, as in The Other Roles)
use crate::prelude::*;
use tor::*;
use tor::{TheOtherRoles_Deputy as Deputy, TheOtherRoles_Detective as Detective, TheOtherRoles_Engineer as Engineer, TheOtherRoles_Lighter as Lighter, TheOtherRoles_Mayor as Mayor, TheOtherRoles_Portalmaker as Portalmaker, TheOtherRoles_Sheriff as Sheriff};

/// Why a player lost his role. For other mods with roles of their own (Unknown's Halloween).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cause { Sidekick, Eraser, Mixer, Shifter }
type Lost = fn(u8, Cause);
static LOST: MainCell<RefCell<Vec<Lost>>> = MainCell::new(RefCell::new(Vec::new()));
/// Host only: this player just lost his role.
pub fn on_lost(f: Lost) { LOST.borrow_mut().push(f) }
pub fn raise(player: u8, cause: Cause) { let l = LOST.borrow().clone(); for f in l { if let Err(e) = guard(|| f(player, cause)) { error!("[RoleLoss] a listener failed: {e}"); } } common::collection::tell_lost(player, &format!("{cause:?}")); }

/// The role (no modifier) of ours that this player has.
pub fn role_of(id: u8) -> Option<&'static Role> { role::all().into_iter().find(|r| r.def.side != Side::Modifier && r.held_by(id)) }
pub fn movable(r: &Role) -> bool { !matches!(r.def.transfer, Transfer::OnlyTaken) }
/// Host: `to` has the role from now on. First cleans up what the old holder left behind.
pub fn hand_over(r: &'static Role, from: u8, to: u8) { clean(r); if let Transfer::Own(f) = r.def.transfer { f(from, to) } else { r.give(to) } }
fn clean(r: &'static Role) { if let Err(e) = guard(r.def.residue) { warning!("[{}] cleaning up: {e}", r.def.key); } }
/// Host: takes every role of ours away from the player. The names, for the log.
pub fn take_all(id: u8) -> Vec<String> {
    role::all().into_iter().filter(|r| r.def.side != Side::Modifier && r.held_by(id)).filter_map(|r| match guard(|| hand_over(r, id, NOBODY)) { Ok(()) => Some(r.name()), Err(e) => { error!("[RoleLoss] {}: {e}", r.def.key); None } }).collect()
}
fn lose(id: u8, cause: Cause) {
    let names = take_all(id);
    if !names.is_empty() { rlog!("[RoleLoss] player {id} lost {} ({cause:?}).", names.join(", ")); }
    raise(id, cause);
    tasks::recount(); // the tasks of a neutral did not count for the crew, now they do
}
patch_tor! { SIDEKICK = RPCProcedure::M_jackalCreatesSidekick, (target: u8); postfix {
    // the fake one keeps his role, and a protected one was not recruited
    if now::am_host() && Sidekick::sidekick().alive() && Sidekick::sidekick().PlayerId() == target { lose(target, Cause::Sidekick); }
} }
patch_tor! { ERASED = RPCProcedure::M_erasePlayerRoles, (player: u8, keep_modifier: bool); postfix @LAST {
    // only the Eraser, at the start of the exile. Others who call this look after our roles themselves.
    if !now::am_host() || !now::meeting_or_exile() || !Eraser::futureErased().to_vec().iter().any(|p| p.alive() && p.PlayerId() == player) { return; }
    if now::player(player).is_some_and(|p| Helpers::canBeErased(p)) { lose(player, Cause::Eraser); }
} }
patch_tor! { STOLEN = RPCProcedure::M_thiefStealsRole, (victim: u8); state (thief: Option<u8>);
    prefix { thief = Thief::thief().live().map(|t| t.PlayerId()); Run }
    postfix {
        let Some(t) = thief.filter(|_| now::am_host() && everyone_has_mod()).and_then(now::player).filter(|t| net::alive(*t)) else { return };
        let Some(r) = role_of(victim).filter(|r| r.def.side == Side::Impostor && movable(r)) else { return };
        hand_over(r, victim, t.PlayerId());
        rlog!("[Thief] {} stole {} from player {victim}.", people::name(t), r.name());
    }
}

/// The crew roles that Shifter.shiftRole of The Other Roles swaps by itself.
fn has_tor_crew_role(p: PlayerControl) -> bool {
    [Mayor::mayor(), Portalmaker::portalmaker(), Engineer::engineer(), Sheriff::sheriff(), Deputy::deputy(), Lighter::lighter(), Detective::detective(), TimeMaster::timeMaster(), Medic::medic(), Swapper::swapper(),
        Seer::seer(), Hacker::hacker(), Tracker::tracker(), Snitch::snitch(), Spy::spy(), SecurityGuard::securityGuard(), Guesser::niceGuesser(), Medium::medium(), Pursuer::pursuer(), Trapper::trapper()].into_iter().any(|x| x.same(p))
}
/// `tor`: the target has a role that The Other Roles swaps.
#[derive(Clone, Copy)]
struct Swap { shifter: u8, target: u8, tor: bool, mine: Option<&'static Role>, theirs: Option<&'static Role> }
fn before(target: u8) -> Option<Swap> {
    let (s, t) = (Shifter::shifter().live()?, now::player(target)?);
    if !now::am_host() || !everyone_has_mod() || t.same(s) || role::is_impostor(t) || Helpers::isNeutral(t) { return None; }
    let (mine, theirs, tor) = (role_of(s.PlayerId()), role_of(target), has_tor_crew_role(t));
    if [mine, theirs].into_iter().flatten().any(|r| r.def.side != Side::Crew || !movable(r)) { return None; }
    // somebody without a role gives nothing and gets nothing, the same as in The Other Roles
    if theirs.is_none() && (mine.is_none() || !tor) { return None; }
    Some(Swap { shifter: s.PlayerId(), target, tor, mine, theirs })
}
patch_tor! { SHIFTED = RPCProcedure::M_shifterShift, (target: u8); state (swap: Option<Swap>);
    prefix { swap = before(target); Run }
    postfix {
        let Some(s) = swap else { return };
        if !s.tor { give_tor_role(s.shifter, s.target); }
        for r in [s.theirs, s.mine].into_iter().flatten() { clean(r); }
        if let Some(r) = s.theirs { r.give(s.shifter); }
        if let Some(r) = s.mine { r.give(s.target); }
        if s.theirs.is_some() { raise(s.target, Cause::Shifter); }
        tasks::recount();
        let name = |r: Option<&'static Role>| r.map_or("no role of this mod".into(), |r| r.name());
        rlog!("[Shifter] player {} ({}) swapped with player {} ({}).", s.shifter, name(s.mine), s.target, name(s.theirs));
    }
}

// 235 and 236 were its number and the one of the Hunter in C#, but on this channel Unknown's Halloween uses them.
const MODULE: u8 = 252;
/// Host: what `from` has of The Other Roles goes to `to`, on every client.
pub fn give_tor_role(from: u8, to: u8) {
    rpc::send(MODULE, |w| { w.Write_Byte(from); w.Write_Byte(to); });
    apply(from, to);
}
fn apply(from: u8, to: u8) { if let (Some(f), Some(t)) = (now::player(from), now::player(to)) { Shifter::shiftRole(t, f, false); } }
on_load! { rpc::register(MODULE, |r, sender| { let (from, to) = (r.ReadByte(), r.ReadByte()); if net::require_host(sender, "GiveTorRole") { apply(from, to); } }); }
