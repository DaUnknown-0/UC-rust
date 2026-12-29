//! The relics on the map, on every client. Who may not see them has them at alpha 0.
use super::{COLLECTOR, S, SENSE, SENSE_RANGE};
use uc_base::prelude::*;

const CRYSTAL: Color = Color::rgb(1.0, 0.84, 0.32);
const GLOW: Color = Color::rgb(1.0, 0.94, 0.63);
static PICTURE: Icon = Icon::new(asset!("collector_relic.png"), 200.0);
struct Relic { id: u8, pos: Vector2, root: Gc<GameObject>, glow: fx::Part, body: fx::Part, sparks: Vec<fx::Part>, alpha: f32 }
static RELICS: MainCell<RefCell<Vec<Relic>>> = MainCell::new(RefCell::new(Vec::new()));

pub fn add(id: u8, pos: Vector2) {
    let root = fx::root("CollectorRelic", pos, pos.y / 1000.0);
    stream::hide(root);
    let (glow, body, sparks) = (fx::Part::new(root, "glow", fx::dot()), fx::Part::new(root, "relic", PICTURE.get()), fx::parts(root, 3, |_| fx::dot()));
    glow.scale(0.8);
    for p in &sparks { p.scale(0.12); }
    for p in [&glow, &body].into_iter().chain(&sparks) { p.show(false); }
    RELICS.borrow_mut().push(Relic { id, pos, root: Gc::new(root), glow, body, sparks, alpha: 0.0 });
    rlog!("[Collector] relic {id} at {:.1}/{:.1} in {:?}.", pos.x, pos.y, places::room_at(pos));
}
fn destroy(r: &Relic) { if r.root.alive() { UObject::Destroy(*r.root); } }
pub fn clear() { for r in RELICS.take() { destroy(&r); } }
/// It is gone, this is where it was.
pub fn take(id: u8) -> Option<Vector2> {
    let r = { let mut l = RELICS.borrow_mut(); let i = l.iter().position(|r| r.id == id)?; l.remove(i) };
    destroy(&r);
    burst(r.pos, false);
    Some(r.pos)
}
pub fn there(id: u8) -> bool { RELICS.borrow().iter().any(|r| r.id == id) }
pub fn places() -> Vec<Vector2> { RELICS.borrow().iter().map(|r| r.pos).collect() }
pub fn nearest(from: Vector2) -> Option<(u8, Vector2)> { RELICS.borrow().iter().min_by(|a, b| (a.pos - from).magnitude().total_cmp(&(b.pos - from).magnitude())).map(|r| (r.id, r.pos)) }

/// How well this player sees them, and from how far away.
fn sight() -> (f32, Option<f32>) {
    let Some(me) = now::me().filter(|m| now::data(*m).is_some()) else { return (0.0, None) };
    if COLLECTOR.mine() { (1.0, None) } else if now::i_am_dead() { (0.85, None) } else if SENSE.bool() && role::is_impostor(me) { (0.30, Some(SENSE_RANGE.num())) } else { (0.0, None) }
}
il2::every_frame! { TICK @8; while { !RELICS.borrow().is_empty() } {
    let ((most, range), t, step) = (sight(), engine::time(), engine::delta_time() / 0.35);
    let mut relics = RELICS.borrow_mut();
    if most <= 0.0 && relics.iter().all(|r| r.alpha <= 0.0) { return; }
    stay();
    let (me, takes) = (now::me().map(|m| m.GetTruePosition()), S.takes.get().map(|t| t.id));
    for r in relics.iter_mut().filter(|r| r.root.alive()) {
        let want = match (range, me) { (None, _) => most, (Some(range), Some(me)) => most * (1.0 - (me - r.pos).magnitude() / range).max(0.0), _ => 0.0 };
        let hidden = r.alpha <= 0.0;
        r.alpha = fx::towards(r.alpha, want, step);
        if (r.alpha <= 0.0) != hidden { for p in [&r.glow, &r.body].into_iter().chain(&r.sparks) { p.show(hidden); } }
        if r.alpha <= 0.0 { continue; }
        let (n, a) = (r.id as f32, r.alpha);
        let bob = (t * 1.6 + n * 1.3).sin() * 0.06;
        r.body.at(v3(0.0, 0.12 + bob, 0.0));
        r.body.scale(if takes == Some(r.id) { 1.0 + 0.15 * (t * 12.0).sin() } else { 1.0 });
        r.body.tint(Color::WHITE.alpha(a));
        r.glow.at(v3(0.0, 0.10 + bob * 0.6, 0.01));
        r.glow.tint(GLOW.alpha(a * (0.28 + 0.12 * (t * 3.0 + n).sin())));
        for (s, p) in r.sparks.iter().enumerate() {
            let s = s as f32;
            let (at, far) = (t * (1.2 + s * 0.4) + s * 2.1 + n, 0.30 + 0.05 * (t * 2.0 + s).sin());
            p.at(v3(at.cos() * far, 0.15 + bob + at.sin() * far * 0.5, -0.01));
            p.tint(Color::WHITE.alpha(a * (0.4 + 0.6 * (t * 6.0 + s * 2.0).sin().abs())));
        }
    }
} }
/// One was picked up, or (`arrives`) a new one comes: seen by everybody.
pub fn burst(at: Vector2, arrives: bool) {
    let seed = (at.x * 13.0 + at.y * 7.0) as i32;
    fx::burst(fx::Burst { name: "RelicBurst", at, z: -1.2, life: 0.9, count: 12, private: true, ..fx::Burst::NONE }, move |parts, t, _| for (i, p) in parts.iter().enumerate() {
        let (u, ease) = (((seed + i as i32 * 37) % 100) as f32 / 100.0, 1.0 - (1.0 - t) * (1.0 - t));
        let a = u * std::f32::consts::TAU;
        let (far, alpha, up) = if arrives { (fx::lerp(0.7 + 0.5 * u, 0.05, ease), (1.0 - (t - 0.35).abs() * 2.0).clamp(0.0, 1.0), (1.0 - ease) * 0.3) } else { (0.1 + ease * (0.6 + 0.5 * u), (1.0 - t) * 0.9, ease * 0.3) };
        p.at(v3(a.cos() * far, a.sin() * far + up, 0.0));
        p.scale((0.10 + 0.08 * u) * (1.0 - t * 0.5));
        p.tint(if i % 2 == 0 { CRYSTAL } else { Color::WHITE }.alpha(alpha));
    });
}
