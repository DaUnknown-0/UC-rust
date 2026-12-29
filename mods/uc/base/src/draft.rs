//! Our roles in the Role Draft of The Other Roles. For the time of the intro they lie in its list of roles under numbers of their own; when a
//! player takes one, `setRole` is called with that number on every client.
use crate::prelude::*;
use tor::{Helpers, RPCProcedure, RoleInfo, RoleManagerSelectRolesPatch, RoleManagerSelectRolesPatch_RoleAssignmentData};

/// The list as The Other Roles made it, before any mod added something.
static ORIGINAL: MainCell<RefCell<Vec<RoleInfo>>> = MainCell::new(RefCell::new(Vec::new()));
/// Taken in this draft: number of the role, player. The draft itself may offer a role twice when an error cuts its own note short.
static TAKEN: MainCell<RefCell<Vec<(u8, u8)>>> = MainCell::new(RefCell::new(Vec::new()));
static INTRO: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

/// The draft hands out the roles in this lobby, not the dice.
pub fn on() -> bool { facade::draft_runs() }
fn offered(r: &Role) -> bool { on() && everyone_has_mod() && r.rate.sel() > 0 && picks::lobby_size() as f32 >= r.min.num() && guard(|| (r.def.gate)(true)).unwrap_or(false) }
fn drafted() -> impl Iterator<Item = &'static Role> { role::all().into_iter().filter(|r| r.def.draft != 0) }

pub(crate) fn remember_list() { let mut o = ORIGINAL.borrow_mut(); if o.is_empty() { *o = RoleInfo::allRoleInfos().to_vec(); } }
on_load! { remember_list(); round::on_reset("Draft", over); }
fn over() {
    INTRO.set(false);
    TAKEN.borrow_mut().clear();
    let all = RoleInfo::allRoleInfos();
    for r in drafted() { all.remove(r.draft_info()); }
    facade::draft_over();
}
// Before the team screen builds the list. Later nothing may be added or removed: The Other Roles walks through it.
patch! { BEGINS = IntroCutscene::M_ShowTeam, (this: IntroCutscene, team: List<PlayerControl>, seconds: f32) -> (result: Obj); prefix {
    INTRO.set(true);
    TAKEN.borrow_mut().clear();
    if on() {
        let all = RoleInfo::allRoleInfos();
        // what a meeting put in there for the Guesser and nobody took out again must not be offered
        let keep = ORIGINAL.borrow();
        for r in all.to_vec() { if !r.is_null() && !keep.iter().any(|k| k.same(&r)) { all.remove(&r); } }
        for r in drafted() { if offered(r) { all.add(r.draft_info()); } }
        facade::draft_offer();
    }
    Run
} }
patch! { ENDS = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @FIRST { over(); } }
// The draft asks for the chances here, once for every role on its list.
patch_tor! { CHANCES = RoleManagerSelectRolesPatch::M_getRoleAssignmentData, () -> (result: RoleManagerSelectRolesPatch_RoleAssignmentData); postfix {
    if result.is_null() || !on() { return; }
    let (imp, crew) = (result.impSettings(), result.crewSettings());
    for r in drafted() {
        let d = if r.def.side == Side::Impostor { &imp } else { &crew };
        if d.is_null() { continue; }
        // 0 keeps it out of the choice, no entry at all would let it in
        let taken = TAKEN.borrow().iter().any(|t| t.0 == r.def.draft);
        if taken { d.set(&r.def.draft, &0); } else if offered(r) { d.set(&r.def.draft, &r.rate.sel()); } else { d.remove(&r.def.draft); }
    }
    facade::draft_rates(&imp, &crew);
} }
patch_tor! { TAKES = RPCProcedure::M_setRole, (number: u8, player: u8); prefix @HIGH {
    let Some(r) = drafted().find(|r| r.def.draft == number) else {
        let mut theirs = false;
        if on() { picks::silently(|| theirs = facade::draft_take(number, player)); }
        return if theirs { Skip } else { Run };
    };
    let first = TAKEN.borrow().iter().find(|t| t.0 == number).map(|t| t.1);
    match first {
        Some(p) if p != player => warning!("[Draft] {} was already taken by player {p}, player {player} does not get it as well.", r.name()),
        _ => { TAKEN.borrow_mut().push((number, player)); picks::silently(|| r.set(player, &[])); }
    }
    Skip
} }
// The end of a flash switches off the black picture that the draft lies on, whoever wanted the flash.
patch_tor! { NO_FLASH = Helpers::M_showFlash, (color: Color, seconds: f32, message: Str); prefix { if INTRO.get() && on() { Skip } else { Run } } }
