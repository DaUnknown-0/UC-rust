//! How far somebody sees. One postfix for all roles, in fixed stages, so that no order of loading decides:
//! `Wider` multiplies (Giant), `Full` lifts to the sight of a crewmate with light (Scout, Beacon, night vision hex), `Dimmed` multiplies after
//! that (blind hex, fog: a light nearby must not undo them), `Regime` has the last word (the night of the Werewolf). Chance runs after us.
use crate::prelude::*;

/// Who is looked at, always connected to a player object, and the map.
pub type Look = fn(PlayerControl, NetworkedPlayerInfo) -> f32;
#[derive(Clone, Copy)]
pub enum Stage {
    /// Factor, 1 for nothing.
    Wider(Look),
    Full(fn(PlayerControl, NetworkedPlayerInfo) -> bool),
    Dimmed(Look),
    /// (radius so far, the same without `Full`, ship, player) to the new radius.
    Regime(fn(f32, f32, ShipStatus, NetworkedPlayerInfo) -> f32),
}
static STAGES: MainCell<RefCell<Vec<(fn() -> bool, Stage)>>> = MainCell::new(RefCell::new(Vec::new()));
/// `on`: asked first, for everybody and every frame. Keep it to a flag.
pub fn add(on: fn() -> bool, stage: Stage) { STAGES.borrow_mut().push((on, stage)); }
/// The radius of a crewmate with full light.
pub fn full(ship: ShipStatus) -> f32 { ship.MaxLightRadius() * GameOptionsManager::Instance().currentNormalGameOptions().CrewLightMod() }

patch! { SIGHT = ShipStatus::M_CalculateLightRadius, (this: ShipStatus, player: NetworkedPlayerInfo) -> (result: f32); postfix {
    if !player.alive() || !this.alive() { return; }
    let on: Vec<Stage> = STAGES.borrow().iter().filter(|(on, _)| on()).map(|(_, s)| *s).collect();
    if on.is_empty() { return; }
    let Some(p) = player.Object().live().or_else(|| now::player(player.PlayerId())) else { return };
    let factor = |of: fn(&Stage) -> Option<Look>| on.iter().filter_map(of).map(|f| f(p, player)).product::<f32>();
    result *= factor(|s| if let Stage::Wider(f) = s { Some(*f) } else { None });
    let mut plain = result;
    if on.iter().any(|s| matches!(s, Stage::Full(f) if f(p, player))) { result = result.max(full(this)); }
    let dimmed = factor(|s| if let Stage::Dimmed(f) = s { Some(*f) } else { None });
    result *= dimmed;
    plain *= dimmed;
    for s in &on { if let Stage::Regime(f) = s { result = f(result, plain, this, player); } }
} }
