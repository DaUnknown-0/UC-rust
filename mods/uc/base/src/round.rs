//! A round begins and ends. The Other Roles calls `resetVariables` when the roles are dealt; a round can also end without one, so joining a
//! lobby cleans up as well, otherwise player numbers of the last lobby would mean strangers in the next.
use crate::prelude::*;
use tor::RPCProcedure;

static RESET: MainCell<RefCell<Vec<(&'static str, fn())>>> = MainCell::new(RefCell::new(Vec::new()));
static CLEAR: MainCell<RefCell<Vec<(&'static str, fn())>>> = MainCell::new(RefCell::new(Vec::new()));
/// `f` when a round is dealt and when a lobby is joined: everything a feature keeps about players.
pub fn on_reset(name: &'static str, f: fn()) { RESET.borrow_mut().push((name, f)) }
/// Like `on_reset`, and also when the game ends: things that stand in the world or sound.
pub fn on_clear(name: &'static str, f: fn()) { CLEAR.borrow_mut().push((name, f)) }
fn run(l: &MainCell<RefCell<Vec<(&'static str, fn())>>>) {
    let all = l.borrow().clone();
    for (name, f) in all { if let Err(e) = guard(f) { error!("[{name}] round reset failed: {e}"); } }
}
fn reset() { run(&CLEAR); role::reset(); run(&RESET); }
patch_tor! { DEALT = RPCProcedure::M_resetVariables, (); postfix { reset(); } }
patch! { JOINED = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { reset(); } }
patch! { ENDED = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { run(&CLEAR); } }

/// A number from 0 to n-1.
pub fn random(n: usize) -> usize { if n == 0 { 0 } else { Random::Range_Int32_Int32(0, n as i32) as usize } }
pub fn choose<T: Copy>(from: &[T]) -> Option<T> { from.get(random(from.len())).copied() }

type Exiled = fn(Option<PlayerControl>);
static EXILE: MainCell<RefCell<Vec<(&'static str, Exiled)>>> = MainCell::new(RefCell::new(Vec::new()));
/// `f` when the picture of the exile is over and everybody can walk again, with the player who was thrown out.
pub fn after_exile(name: &'static str, f: Exiled) { EXILE.borrow_mut().push((name, f)) }
fn exile_over(p: PlayerControl) { let l = EXILE.borrow().clone(); for (name, f) in l { if let Err(e) = guard(|| f(p.live())) { error!("[{name}] after the exile: {e}"); } } }
fn thrown_out(c: ExileController) -> PlayerControl { let i = c.initData(); if i.is_null() { PlayerControl::NULL } else { i.networkedPlayer().live().map_or(PlayerControl::NULL, |d| d.Object()) } }
patch! { WRAP_UP = ExileController::M_WrapUp, (this: ExileController); postfix { exile_over(thrown_out(this)); } }
patch! { WRAP_UP_AIRSHIP = AirshipExileController::M_WrapUpAndSpawn, (this: AirshipExileController) -> (r: Obj); postfix { let p = Gc::new(thrown_out(this.up())); now::after_airship(this, "UC", move || exile_over(*p)); } }
