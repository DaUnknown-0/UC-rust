//! How fast somebody walks. The factors of all roles multiply each other and are laid on the movement in every physics step, so there is
//! nothing to restore: a role that ends simply answers 1.
//! `speed::add(|| SCOUT.active() && RUNS.get(), |p| if SCOUT.is(p) { FASTER.num() } else { 1.0 });`
use crate::prelude::*;

type Factor = fn(PlayerControl) -> f32;
static ALL: MainCell<RefCell<Vec<(fn() -> bool, Factor)>>> = MainCell::new(RefCell::new(Vec::new()));
/// `on` is asked first, for everybody and in every step: keep it to a flag. Not asked for the dead, and for the own player not while he cannot move.
pub fn add(on: fn() -> bool, factor: Factor) { ALL.borrow_mut().push((on, factor)) }

fn any() -> bool { ALL.borrow().iter().any(|(on, _)| on()) }
fn scale(p: PlayerControl, body: Rigidbody2D) {
    if !p.alive() || !body.alive() || now::data(p).is_none_or(|d| d.IsDead()) || now::mine(p) && !p.CanMove() { return; }
    let on: Vec<Factor> = ALL.borrow().iter().filter(|(on, _)| on()).map(|(_, f)| *f).collect();
    let k: f32 = on.iter().map(|f| f(p)).product();
    if (k - 1.0).abs() >= 1e-4 { body.set_velocity(body.velocity() * k); }
}
patch! { OWN = PlayerPhysics::M_FixedUpdate, (this: PlayerPhysics); postfix { if any() && now::mine(this) { scale(this.myPlayer(), this.body()); } } }
patch! { OTHERS = CustomNetworkTransform::M_FixedUpdate, (this: CustomNetworkTransform); postfix { if any() && !now::mine(this) { scale(this.myPlayer(), this.body()); } } }
