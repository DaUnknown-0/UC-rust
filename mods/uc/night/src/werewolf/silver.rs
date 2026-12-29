//! Silver: the bullet of the Sheriff wounds the beast the first time, the second one kills; the bolt of the Hunter always does. The host decides
//! whether a bullet kills, everybody else waits for his word. Traps wound the beast as well.
use super::*;
use tor::{RPCProcedure, TheOtherRoles_Sheriff as Sheriff, Trap};

/// `pass`: the shot that comes now was decided. `waits`: shooter, animation, since when.
struct State { pass: Cell<bool>, waits: Cell<Option<(u8, u8, f32)>> }
static W: MainCell<State> = MainCell::new(State { pass: Cell::new(false), waits: Cell::new(None) });
pub fn reset() { W.waits.set(None); show_over(); CARCASS.set(false); }
fn sheriff(id: u8) -> bool { Sheriff::sheriff().live().is_some_and(|s| s.PlayerId() == id) }
fn wounds() -> bool { SILVER.sel() == 0 }

/// This client waits for the host before the shot counts.
pub fn held(by: u8, target: u8) -> bool {
    WEREWOLF.active() && !W.pass.get() && by != target && target == WEREWOLF.id() && sheriff(by) && !hunter::HUNTER.held_by(by) && wounds() && !now::am_host()
}
patch_tor! { SHOT = RPCProcedure::M_uncheckedMurderPlayer, (by: u8, target: u8, shown: u8); while { WEREWOLF.active() } prefix {
    if target != WEREWOLF.id() || by == target { return Run; }
    if hunter::HUNTER.held_by(by) {
        if is_wolf() { if let Some(w) = WEREWOLF.holder() { show_death(w.GetTruePosition()); } }
        return Run;
    }
    if !sheriff(by) || !wounds() || W.pass.get() { return Run; }
    if !now::am_host() { let since = W.waits.get().map_or_else(engine::time, |w| w.2); W.waits.set(Some((by, shown, since))); return Skip; }
    let kills = !is_wolf() || hits().get() >= 1;
    tell_verdict(by, kills, shown);
    if kills { return Run; }
    hits().set(hits().get() + 1);
    wound();
    Skip
} }
pub fn verdict(by: u8, kills: bool, shown: u8) {
    W.waits.set(None);
    let Some(w) = WEREWOLF.holder() else { return };
    if kills {
        if now::dead(w) { return; }
        W.pass.set(true);
        let r = guard(|| RPCProcedure::uncheckedMurderPlayer(by, WEREWOLF.id(), shown));
        W.pass.set(false);
        if let Err(e) = r { error!("[Werewolf] the shot: {e}"); }
        return;
    }
    if now::dead(w) { stand_up(w); }
    hits().set(hits().get() + 1);
    wound();
}
/// This client had already let him die.
fn stand_up(w: PlayerControl) {
    let id = w.PlayerId();
    w.Revive();
    RoleManager::Instance().SetRole(w, RoleTypes::Impostor);
    if now::mine(w) { w.RpcSetRole(RoleTypes::Impostor, true); }
    places::remove_body(id);
    tasks::recount();
    ports::forget_death(id);
}
// The word of the host did not come: The Other Roles would have killed him.
il2::every_frame! { WAITS @8; while { W.waits.get().is_some() } {
    let Some((by, shown, since)) = W.waits.get() else { return };
    if engine::time() - since < if WEREWOLF.mine() { 10.0 } else { 4.0 } { return; }
    W.waits.set(None);
    if WEREWOLF.living().is_none() { return; }
    warning!("[Werewolf] no word from the host about the silver, the shot counts.");
    verdict(by, true, shown);
} }

// ---- traps, told by the Werewolf himself

fn trap(player: u8, counts: bool) { if counts && is_wolf() && player == WEREWOLF.id() && WEREWOLF.mine_alive() && SILVER.sel() != 2 { tell_wound(); } }
pub fn saboteur_trap(player: u8) { trap(player, SABOTEUR.bool()) }
patch_tor! { TRAPPER_TRAP = Trap::M_triggerTrap, (player: u8, trap_id: u8); while { is_wolf() } postfix { trap(player, TRAPPER.bool()); } }
patch_tor! { HANDCUFFS = RPCProcedure::M_deputyUsedHandcuffs, (target: u8); while { S.phase.get() != Phase::Human } postfix { if target == WEREWOLF.id() && WEREWOLF.mine() { S.cuffed.set(true); end_by_cuffs(); } } }

// ---- he dies of the bolt: 24 pictures, the last one stays as his body

const FPS: f32 = 12.0;
static DEATH: Frames = Frames::stored(&art::ART, "anim.werewolf_death_f", 24, 400.0);
struct Show { go: Gc<GameObject>, part: fx::Part, at: Vector2, from: f32, hit: bool }
static SHOW: MainCell<RefCell<Option<Show>>> = MainCell::new(RefCell::new(None));
/// The show was there in this round: his body looks like its last picture.
static CARCASS: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
pub fn dying() -> bool { SHOW.borrow().is_some() }
pub fn carcass() -> Option<Sprite> { if CARCASS.get() { DEATH.get(23).live() } else { None } }
/// Unpacks the pictures before they are needed.
pub fn warm() { DEATH.get(0); }
fn show_over() { if let Some(go) = SHOW.take().and_then(|s| s.go.live()) { UObject::Destroy(go); } }
pub fn show_death(at: Vector2) {
    let Some(first) = DEATH.get(0).live() else { return SILVER_HIT.play_at(at, 0.8) };
    show_over();
    let go = fx::root("WerewolfSilverDeath", at, -1.1);
    let part = fx::Part::new(go, "beast", first);
    *SHOW.borrow_mut() = Some(Show { go: Gc::new(go), part, at, from: engine::time(), hit: false });
}
il2::every_frame! { DIES @2; while { dying() } {
    stay();
    let mut show = SHOW.borrow_mut();
    let Some(s) = show.as_mut() else { return };
    let Some(go) = s.go.live() else { *show = None; return };
    let t = engine::time() - s.from;
    if t >= 3.0 / FPS && !std::mem::replace(&mut s.hit, true) { SILVER_HIT.play_at(s.at, 0.8); }
    let k = (t / 0.35).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    s.part.scale(fx::lerp(1.0, 1.68, k));
    go.transform().set_position(v3(s.at.x, s.at.y + 0.484 * k, -1.1));
    let i = (t * FPS) as usize;
    if i < DEATH.count() { if s.part.there() { s.part.r.get().set_sprite(DEATH.get(i)); } return; }
    CARCASS.set(true);
    UObject::Destroy(go);
    *show = None;
} }
