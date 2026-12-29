//! His night: everybody walks with a torch, the Hunter with a better one. The Lighter keeps his own light. And what the beast must not do.
use super::{dark, is_wolf, LIMITS, TORCH, WEREWOLF};
use crate::hunter;
use tor::TheOtherRoles_Lighter as Lighter;
use uc_base::prelude::*;
use uc_base::vision::{self, Stage};

const FACTORS: [f32; 16] = [0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 2.0];
/// None: without an end.
fn factor() -> Option<f32> { FACTORS.get(TORCH.sel().max(0) as usize).copied() }
fn torch(s: ShipStatus) -> f32 { factor().map_or_else(|| s.MaxLightRadius() * 10.0, |f| vision::full(s) * f) }
common::for_others! { torch = torch; }
fn is_lighter(id: u8) -> bool { Lighter::lighter().live().is_some_and(|l| l.PlayerId() == id) }

pub fn open() { vision::add(dark, Stage::Regime(night)); }
fn night(so_far: f32, plain: f32, s: ShipStatus, d: NetworkedPlayerInfo) -> f32 {
    let id = d.PlayerId();
    if id == WEREWOLF.id() { return (s.MaxLightRadius() * GameOptionsManager::Instance().currentNormalGameOptions().ImpostorLightMod()).max(torch(s)); }
    if is_lighter(id) { return plain; }
    if d.Role().live().is_some_and(|r| r.IsImpostor()) { return so_far; }
    if hunter::HUNTER.held_by(id) && factor().is_some() { torch(s) * hunter::torch() } else { torch(s) }
}

/// The cone of light is ours, not one of the game (Fungle, hide and seek).
static OURS: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
const WIDTH: f32 = 0.3;
fn wanted() -> bool {
    let Some(m) = now::me().filter(|_| dark()) else { return false };
    now::data(m).is_some_and(|d| !d.IsDead() && !d.Disconnected()) && !WEREWOLF.is(m) && !is_lighter(m.PlayerId()) && !role::is_impostor(m)
}
patch! { TORCH_ON = PlayerControl::M_IsFlashlightEnabled, (this: PlayerControl) -> (result: bool); while { dark() } postfix { if !result && now::mine(this) && wanted() { result = true; } } }
patch! { LIGHT = PlayerControl::M_AdjustLighting, (this: PlayerControl); while { OURS.get() || dark() } postfix {
    if !this.alive() || !now::mine(this) { return; }
    let want = wanted();
    if want || OURS.get() { set(this, want); }
} }
fn set(p: PlayerControl, on: bool) {
    let (Some(l), Some(t)) = (p.lightSource().live(), p.TargetFlashlight().live()) else { return };
    OURS.set(on);
    p.SetFlashlightInputMethod();
    l.SetupLightingForGameplay(on, (WIDTH * if hunter::HUNTER.is(p) { hunter::torch() } else { 1.0 }).clamp(0.1, 1.0), t.transform());
}
il2::every_frame! { CONE @2; while { OURS.get() || dark() } { if wanted() != OURS.get() { if let Some(m) = now::me() { m.AdjustLighting(); } } } }
pub fn cone_off() { if OURS.replace(false) { if let Some(m) = now::me() { set(m, false); } } }
patch! { PANEL = SwitchMinigame::M_Begin, (this: SwitchMinigame, task: PlayerTask); while { dark() } postfix { if this.alive() { this.Close(); } } }

// ---- the beast has no hands

patch! { NO_VENT = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { is_wolf() && LIMITS.bool() } postfix {
    if !who.alive() || who.PlayerId() != WEREWOLF.id() { return; }
    distance = f32::MAX;
    unsafe { *can = false; *could = false; }
} }
patch! { NO_SABOTAGE = SabotageButton::M_Refresh, (this: SabotageButton); while { is_wolf() && WEREWOLF.mine() && LIMITS.bool() } postfix { if this.alive() { this.SetDisabled(); } } }
patch! { NO_REPORT = ReportButton::M_DoClick, (this: ReportButton); while { is_wolf() && WEREWOLF.mine() && LIMITS.bool() } prefix { Skip } }
