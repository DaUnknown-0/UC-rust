//! The Beacon (Crewmate): the lights never fail for him, and crewmates near him who can see him share his sight.
//!
//! What shows it, shows it only to the one who has it: the crewmate gets a glow at the edges of the screen, the Beacon a line on his HUD.
//! Never anything where the Beacon stands, that would give him away to the Impostors.
use uc_base::prelude::*;
use uc_base::vision::{self, Stage};

pub static BEACON: Role = Role::new(Def {
    key: "beacon", module: 204, color: GOLD, draft: 213, guess: Guess::When(|| !HIDDEN.bool()),
    on_reset: || { NEUTRAL.borrow_mut().clear(); SHARING.set(false); ALPHA.set(0.0); GLOW.set(0.0); BADGE.hide(); },
    ..Def::CREW
});
const GOLD: Color = Color::rgb(1.0, 0.92, 0.35);
static RADIUS: Opt = Opt::new();
static HIDDEN: Opt = Opt::new();
static CHIME: Cue = Cue::new("beacon_share", asset!("beacon_share.ogg"));
static GLOW: fx::Vignette = fx::Vignette::new("Beacon", GOLD);
static BADGE: fx::Badge = fx::Badge::new("BeaconStatusBadge", v3(0.0, 2.9, -50.0), 1.8);
/// Neutral roles have the base role of a crewmate as well. The question costs, the answer holds for half a second.
static NEUTRAL: MainCell<RefCell<BTreeMap<u8, (f32, bool)>>> = MainCell::new(RefCell::new(BTreeMap::new()));
static SHARING: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static ALPHA: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));

pub fn create_options() {
    BEACON.options(1540, 6.0);
    RADIUS.number(1542, Kind::Crewmate, "Beacon Share Radius", 15.0, 5.0, 30.0, 1.0, BEACON.below());
    HIDDEN.on_off(1543, Kind::Crewmate, "Beacon Not Guessable", false, BEACON.below());
    vision::add(|| BEACON.active(), Stage::Full(sees_all));
}

fn is_neutral(p: PlayerControl) -> bool {
    let (id, now) = (p.PlayerId(), engine::time());
    if let Some((at, answer)) = NEUTRAL.borrow().get(&id) { if now - at <= 0.5 { return *answer; } }
    let answer = role::main_of(p).is_some_and(|i| i.isNeutral());
    NEUTRAL.borrow_mut().insert(id, (now, answer));
    answer
}
fn sees_beacon(p: PlayerControl) -> bool {
    let Some(b) = BEACON.holder() else { return false };
    let (from, to) = (p.GetTruePosition(), b.GetTruePosition());
    let way = to - from;
    let far = way.magnitude();
    far <= RADIUS.num() && (far < 0.05 || !PhysicsHelpers::AnyNonTriggersBetween(from, way.normalized(), far, Constants::ShipAndObjectsMask()))
}
/// A crewmate other than the Beacon himself who gets his light right now.
fn shares(p: PlayerControl, d: NetworkedPlayerInfo) -> bool { !d.IsDead() && !d.Disconnected() && !role::is_impostor(p) && !is_neutral(p) && sees_beacon(p) }
fn sees_all(p: PlayerControl, d: NetworkedPlayerInfo) -> bool { BEACON.living().is_some() && (BEACON.is(p) || shares(p, d)) }

/// Only while the lights are out: with light the share adds nothing, and the glow would point at the Beacon.
fn glow() {
    let out = sabotage::lights_out();
    let i_share = out && !BEACON.mine() && BEACON.living().is_some() && now::me().zip(now::my_data()).is_some_and(|(p, d)| shares(p, d));
    if i_share && !SHARING.replace(i_share) { CHIME.play(0.6); }
    SHARING.set(i_share);
    let alpha = fx::towards(ALPHA.get(), i_share as i32 as f32, engine::delta_time() * if i_share { 6.0 } else { 1.8 });
    ALPHA.set(alpha);
    let time = engine::time();
    GLOW.set(alpha * 0.35 * if i_share { 0.85 + 0.15 * (time * 2.2).sin() } else { 1.0 });
    if out && BEACON.mine() { BADGE.show(&tr("uc.ui.beacon.status_badge"), GOLD.alpha(0.7 + 0.3 * (time * 3.0).sin())); } else { BADGE.hide(); }
}
il2::every_frame! { LIGHT @8; while { BEACON.active() } { glow(); if ALPHA.get() > 0.0 || sabotage::lights_out() { stay(); } } }
