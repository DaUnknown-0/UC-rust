//! What his deeds look like: bursts at doors and players, the glow around him that only he sees, his hand on the reactor, and a ring around the hexed.
use super::*;
use std::f32::consts::TAU;

const CYAN: Color = Color::rgb(0.47, 0.92, 1.0);
const PALE: Color = Color::rgb(0.94, 0.97, 1.0);
fn color(mode: u8) -> Color { match mode { BLIND => Color::rgb(0.30, 0.10, 0.46), SIGHT => Color::rgb(0.78, 0.96, 1.0), _ => CYAN } }
fn flicker(i: usize, speed: f32) -> f32 { (engine::time() * speed + i as f32 * 2.3).sin().abs() }
fn around(a: f32, r: f32) -> Vector3 { v3(a.cos() * r, a.sin() * r, 0.0) }
fn is_streak(i: usize) -> bool { i % 3 == 0 }
fn dots(i: usize) -> Sprite { if is_streak(i) { fx::streak() } else { fx::dot() } }
/// One particle: its picture, number, two numbers of its own from 0 to 1, its angle and the time from 0 to 1.
struct P<'a> { p: &'a fx::Part, i: usize, u: f32, v: f32, a: f32, t: f32 }
fn burst(at: Vector2, life: f32, count: usize, sprite: fn(usize) -> Sprite, follow: Option<Transform>, f: impl Fn(P) + 'static) {
    fx::burst(fx::Burst { name: "PoltergeistFx", at, life, count, sprite, follow, ..fx::Burst::NONE }, move |parts, t, seed| for (i, p) in parts.iter().enumerate() {
        let (u, v) = (fx::hash(seed + i as i32), fx::hash(seed + i as i32 * 7 + 3));
        f(P { p, i, u, v, a: u * TAU, t });
    });
}
fn out(t: f32) -> f32 { 1.0 - (1.0 - t) * (1.0 - t) }

pub(super) fn door(at: Vector2) {
    burst(at, 1.1, 18, dots, None, |P { p, i, v, a, t, .. }| if is_streak(i) {
        p.at(around(a, 0.25 + t * 1.1));
        p.turn(a.to_degrees());
        p.stretch(0.65, 0.10);
        p.tint(CYAN.alpha((1.0 - (t - 0.25).abs() * 6.0).clamp(0.0, 1.0) * 0.9));
    } else {
        p.at(around(a + t * (2.5 + v * 2.0), fx::lerp(1.4 * (0.5 + v), 0.08, out(t))));
        p.scale((0.24 + 0.12 * v) * (1.0 - t * 0.5));
        p.tint(VIOLET.lerp(CYAN, v).alpha((1.0 - t) * (0.55 + 0.45 * flicker(i, 11.0))));
    });
}
pub(super) fn hex(target: PlayerControl) {
    burst(target.GetTruePosition(), 1.2, 14, dots, Some(target.transform()), |P { p, i, u, v, a, t }| {
        let (r, s) = (0.45 * (1.0 - t * 0.35), a + t * (5.0 + v * 3.0));
        p.at(v3(s.cos() * r, t * (0.9 + 0.5 * v) - 0.3 + s.sin() * r * 0.35, 0.0));
        p.tint(CYAN.lerp(PALE, u).alpha((1.0 - t) * (0.6 + 0.4 * flicker(i, 14.0))));
        if is_streak(i) { p.stretch(0.30 * (1.0 - t), 0.07); p.turn(u * 360.0 + t * 90.0); } else { p.scale((0.16 + 0.10 * v) * (1.0 - t * t)); }
    });
}
pub(super) fn hex_over(at: Vector2, mode: u8) {
    let tint = color(mode).lerp(PALE, 0.3);
    burst(at, 0.5, 10, dots, None, move |P { p, i, v, a, t, .. }| {
        p.at(around(a, 0.08 + t * (0.42 + 0.22 * v)));
        if is_streak(i) { p.turn(a.to_degrees()); p.stretch(0.28 * (1.0 - t), 0.06); } else { p.scale((0.16 + 0.08 * v) * (1.0 - t * 0.5)); }
        p.tint(tint.alpha((1.0 - t) * (0.75 + 0.25 * flicker(i, 12.0))));
    });
}
pub(super) fn poof(at: Vector2) {
    burst(at, 0.95, 20, dots, None, |P { p, i, v, a, t, .. }| {
        let e = out(t);
        p.at(around(a, 0.15 + e * (0.7 + 0.5 * v)) + v3(0.0, e * 0.55, 0.0));
        p.scale((0.30 + 0.22 * v) * (0.6 + t * 0.8));
        p.tint(if is_streak(i) { PALE.alpha((1.0 - t * 4.0).clamp(0.0, 1.0)) } else { PALE.lerp(CYAN, v * 0.5).alpha((1.0 - e) * 0.85) });
    });
}
/// Somebody struck the image: light breaks out of it.
pub(super) fn reveal(at: Vector2) {
    burst(at, 0.85, 24, |i| if is_streak(i) { fx::streak() } else { fx::spark() }, None, |P { p, i, v, a, t, .. }| {
        let e = out(t);
        if is_streak(i) {
            p.at(around(a, 0.05 + e * 1.35));
            p.turn(a.to_degrees());
            p.stretch(0.55 * (1.0 - t * 0.4), 0.09);
            p.tint(PALE.alpha((1.0 - t) * 0.95));
        } else {
            if t == 0.0 { fx::additive(p.r.get()); }
            p.at(around(a + v * 0.5, 0.05 + e * (0.85 + 0.4 * v)));
            p.scale((0.20 + 0.14 * v) * (1.0 - t * 0.3));
            p.tint(VIOLET.lerp(PALE, (1.0 - t * 5.0).clamp(0.0, 1.0)).alpha((1.0 - t) * (0.7 + 0.3 * flicker(i, 16.0))));
        }
    });
}

// ---- what stays

struct Lasting { root: Gc<GameObject>, parts: Vec<fx::Part> }
impl Lasting {
    fn new(name: &str, z: f32, count: usize, private: bool, sprite: impl Fn(usize) -> Sprite) -> Lasting {
        let go = fx::root(name, Vector2::ZERO, z);
        if private { stream::hide(go); }
        Lasting { root: Gc::new(go), parts: fx::parts(go, count, sprite) }
    }
    fn show(&self, at: Option<Vector2>) -> bool {
        let Some(go) = self.root.get().live() else { return false };
        if go.activeSelf() != at.is_some() { go.SetActive(at.is_some()); }
        if let Some(at) = at { let z = go.transform().position().z; go.transform().set_position(v3(at.x, at.y, z)); }
        at.is_some()
    }
}
impl Drop for Lasting { fn drop(&mut self) { if let Some(go) = self.root.get().live() { UObject::Destroy(go); } } }
/// `fades`: the hand was taken away, since when.
struct All { aura: Option<Lasting>, hand: Option<Lasting>, at: Option<Vector2>, last: Vector2, fades: Option<f32>, rings: BTreeMap<u8, Lasting> }
static A: MainCell<RefCell<All>> = MainCell::new(RefCell::new(All { aura: None, hand: None, at: None, last: Vector2::ZERO, fades: None, rings: BTreeMap::new() }));
static EDGE: fx::Vignette = fx::Vignette::new("PoltergeistHexVignette", VIOLET);
pub(super) fn clear() { let mut a = A.borrow_mut(); (a.aura, a.hand, a.at, a.fades) = (None, None, None, None); a.rings.clear(); EDGE.set(0.0); }
pub(super) fn channel(at: Option<Vector2>) {
    let mut a = A.borrow_mut();
    if let Some(p) = at { a.last = p; a.fades = None; } else if a.at.is_some() { a.fades = Some(engine::time()); }
    a.at = at;
}
// Keeps moving in every frame while there is something to see.
il2::every_frame! { GLOWS; while { POLTERGEIST.active() && (POLTERGEIST.mine() || S.hand.get() || cursed() || A.borrow().fades.is_some() || !A.borrow().rings.is_empty()) } { draw(); } }
pub(super) fn tick() { if !POLTERGEIST.active() { clear(); } }
fn draw() {
    let (t, me, meeting) = (engine::time(), now::me(), now::meeting());
    let mut all = A.borrow_mut();
    let all = &mut *all;
    // the ghost himself
    let at = me.filter(|_| POLTERGEIST.mine() && now::i_am_dead() && !meeting).map(|m| m.GetTruePosition());
    if at.is_some() && !all.aura.as_ref().is_some_and(|a| a.root.get().alive()) { all.aura = Some(Lasting::new("PoltergeistAura", -1.2, 7, true, |_| fx::dot())); }
    if let Some(a) = all.aura.as_ref().filter(|a| a.show(at)) {
        for (i, p) in a.parts.iter().enumerate() {
            let n = i as f32;
            let (w, r) = (t * (0.8 + n * 0.13) + n * 0.9, 0.42 + 0.10 * (t * 1.7 + n * 2.1).sin());
            p.at(v3(w.cos() * r, w.sin() * r * 0.75 + 0.05, 0.0));
            p.scale(0.14 + 0.05 * (t * 2.3 + n).sin());
            p.tint(VIOLET.alpha(0.22 + 0.10 * flicker(i, 5.0)));
        }
    }
    // his hand
    let left = all.fades.map_or(1.0, |f| 1.0 - (t - f) / 0.3);
    if left <= 0.0 { all.fades = None; }
    let at = if all.at.is_some() || left > 0.0 && all.fades.is_some() { Some(all.last) } else { None };
    if at.is_some() && !all.hand.as_ref().is_some_and(|a| a.root.get().alive()) { all.hand = Some(Lasting::new("PoltergeistChannel", -1.5, 9, POLTERGEIST.mine(), |_| fx::dot())); }
    if let Some(h) = all.hand.as_ref().filter(|h| h.show(at)) {
        let r = 0.34 * (0.85 + 0.15 * (t * 5.0).sin());
        for (i, p) in h.parts.iter().enumerate() {
            p.at(around(t * 2.2 + i as f32 * TAU / h.parts.len() as f32, r));
            p.scale(0.16);
            p.tint(CYAN.alpha((0.55 + 0.30 * flicker(i, 9.0)) * left.min(1.0)));
        }
    }
    // the hexed: he sees it himself, and the dead do
    let hexes = S.hexes.borrow();
    all.rings.retain(|id, _| hexes.contains_key(id));
    let ghost = now::i_am_dead();
    for (id, (mode, _)) in hexes.iter() {
        let target = now::player(*id).filter(|p| net::alive(*p) && (ghost || now::mine(*p)));
        if target.is_some() && !all.rings.get(id).is_some_and(|r| r.root.get().alive()) {
            all.rings.insert(*id, Lasting::new("PoltergeistHexIndicator", -1.3, 4, true, |i| if i == 0 { fx::ring() } else { fx::dot() }));
        }
        let Some(r) = all.rings.get(id).filter(|r| r.show(target.map(|p| p.GetTruePosition()))) else { continue };
        let tint = color(*mode);
        for (i, p) in r.parts.iter().enumerate() {
            if i == 0 { p.scale(0.62 * (0.85 + 0.15 * (t * 2.4).sin())); p.tint(tint.alpha(0.30 + 0.08 * (t * 2.4).sin())); continue; }
            let w = t * 1.1 + i as f32 * TAU / (r.parts.len() - 1) as f32;
            p.at(v3(w.cos() * 0.50, w.sin() * 0.50 * 0.7 + 0.05, 0.0));
            p.scale(0.14);
            p.tint(tint.alpha(0.28 + 0.12 * flicker(i, 4.0)));
        }
    }
    let mine = me.filter(|_| !ghost).and_then(|m| hexes.get(&m.PlayerId())).is_some_and(|h| h.0 != SPEED);
    EDGE.set(if mine { fx::lerp(0.18, 0.30, 0.5 + 0.5 * (t * 1.6).sin()) } else { 0.0 });
}
