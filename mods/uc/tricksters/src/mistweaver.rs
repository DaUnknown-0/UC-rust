//! The Mistweaver (Impostor): leaves a bank of fog where he stands. A crewmate inside sees only a part as far, Impostors see through it.
use uc_base::prelude::*;
use common::ui::Kept;

pub static MISTWEAVER: Role = Role::new(Def { key: "mistweaver", module: 249, draft: 243, on_set: |_, _| clear(), on_reset: || { clear(); BLEND.set(0.0); }, on_message: receive, ..Def::IMPOSTOR });
const TINT: Color = Color::rgb(0.80, 0.83, 0.90);
static COOLDOWN: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static RADIUS: Opt = Opt::new();
static SIGHT: Opt = Opt::new();
static MUFFLES: Opt = Opt::new();
static PICTURES: Kept = Kept::new();
static BUTTON: Button = Button::new(Spec {
    click: || if let Some(me) = now::me() { let at = me.GetTruePosition(); MISTWEAVER.send(FOG, |w| { w.Write_Single(at.x); w.Write_Single(at.y); }); weave(at); BUTTON.restart(); },
    shown: || MISTWEAVER.mine_alive(), usable: || buttons::i_can_move() && !now::meeting_or_exile(), fallback: || PICTURES.or(1, icon), at: Grid::upperRowLeft, key: KeyCode::F, text: "uc.ui.mistweaver.button",
    cooldown: || COOLDOWN.num(), ..Spec::NONE
});
const FOG: u8 = 1;
struct Fog { at: Vector2, radius: f32, born: f32, until: f32, go: Gc<GameObject>, puffs: Vec<Puff> }
struct Puff { part: fx::Part, from: Vector2, phase: f32 }
static FOGS: MainCell<RefCell<Vec<Fog>>> = MainCell::new(RefCell::new(Vec::new()));
/// How far the local player is inside, 0 to 1. It follows within half a second.
static BLEND: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
uc_base::provide! { fog_muffles = |at| !FOGS.borrow().is_empty() && MUFFLES.bool() && covered(at); }

pub fn create_options() {
    MISTWEAVER.options(2266, 6.0);
    let k = Kind::Impostor;
    COOLDOWN.number(2268, k, "Fog Cooldown", 25.0, 10.0, 60.0, 2.5, MISTWEAVER.below());
    SECONDS.number(2269, k, "Fog Duration", 15.0, 5.0, 30.0, 2.5, MISTWEAVER.below());
    RADIUS.number(2270, k, "Fog Radius", 2.5, 1.5, 4.0, 0.25, MISTWEAVER.below());
    SIGHT.number(2271, k, "Crew Vision In Fog (%)", 25.0, 10.0, 60.0, 5.0, MISTWEAVER.below());
    MUFFLES.on_off(2272, k, "Fog Muffles Bells", true, MISTWEAVER.below());
    BUTTON.open();
    vision::add(|| BLEND.get() > 0.0, vision::Stage::Dimmed(|p, _| if now::mine(p) { fx::lerp(1.0, (SIGHT.num() / 100.0).clamp(0.05, 1.0), BLEND.get()) } else { 1.0 }));
}
fn receive(_: u8, r: MessageReader, sender: PlayerControl) {
    let at = v2(r.ReadSingle(), r.ReadSingle());
    if net::require_owner_or_host(sender, MISTWEAVER.holder().unwrap_or(PlayerControl::NULL), "Mistweaver.Fog") { weave(at); }
}
fn covered(at: Vector2) -> bool { let t = engine::time(); FOGS.borrow().iter().any(|f| t < f.until && (f.at - at).magnitude() <= f.radius) }
fn clear() { for f in FOGS.take() { if f.go.alive() { UObject::Destroy(*f.go); } } }
fn weave(at: Vector2) {
    if !MISTWEAVER.active() || now::meeting_or_exile() { return; }
    let (go, radius, t, seed) = (fx::root("UCMistFog", at, -0.9), RADIUS.num(), engine::time(), (at.x * 97.0) as i32 ^ (at.y * 131.0) as i32);
    let puffs = fx::parts(go, 11, |_| PICTURES.or(0, puff)).into_iter().enumerate().map(|(i, part)| {
        let a = fx::hash(seed + i as i32) * std::f32::consts::TAU;
        let (far, size) = match i { 0 => (0.0, 1.5), 1..5 => (0.35, 1.15), _ => (0.68, 0.85) };
        part.scale(size * radius);
        Puff { part, from: v2(a.cos(), a.sin()) * (far * radius), phase: fx::hash(seed + 7 * i as i32 + 3) * 10.0 }
    }).collect();
    FOGS.borrow_mut().push(Fog { at, radius, born: t, until: t + SECONDS.num(), go: Gc::new(go), puffs });
}
il2::every_frame! { DRIFT @4; while { BLEND.get() > 0.0 || !FOGS.borrow().is_empty() } {
    stay();
    let inside = now::me().is_some_and(|m| net::alive(m) && !role::is_impostor(m) && covered(m.GetTruePosition()));
    BLEND.set(fx::towards(BLEND.get(), inside as i32 as f32, engine::delta_time() * 2.0));
    if now::meeting() { return clear(); }
    let t = engine::time();
    FOGS.borrow_mut().retain(|f| { let there = t < f.until; if !there && f.go.alive() { UObject::Destroy(*f.go); } there });
    for f in FOGS.borrow().iter() {
        let fade = ((t - f.born) / 0.8).clamp(0.0, 1.0) * ((f.until - t) / 1.5).clamp(0.0, 1.0);
        for (i, p) in f.puffs.iter().enumerate() {
            let drift = v2((t * 0.35 + p.phase).sin(), (t * 0.29 + p.phase * 1.3).cos()) * (0.18 * f.radius);
            p.part.at((p.from + drift).xy0().with_z(-0.001 * i as f32));
            p.part.turn(t * if i % 2 == 0 { 6.0 } else { -5.0 } + p.phase * 30.0);
            p.part.tint(TINT.alpha(if i < 5 { 0.5 } else { 0.75 } * fade));
        }
    }
} }

/// One puff, a unit wide: soft uneven edge with a darker rim.
fn puff() -> Sprite {
    const RIM: Color = Color::rgb(0.42, 0.45, 0.55);
    fx::painted(128, 128.0, |x, v| {
        let y = v - 0.5;
        let (d, a) = (x.hypot(y) * 2.0, y.atan2(x));
        let band = 0.86 + 0.07 * (a * 5.0 + 0.7).sin() + 0.04 * (a * 9.0 + 2.1).sin() - d;
        if band <= 0.0 { return Color::CLEAR; }
        let (gx, gy) = ((x + 0.5) * 8.0, v * 8.0);
        let (ix, iy, s) = (gx as i32, gy as i32, |f: f32| f * f * (3.0 - 2.0 * f));
        let line = |y| fx::lerp(fx::hash(ix + 9 * y), fx::hash(ix + 1 + 9 * y), s(gx.fract()));
        let noise = fx::lerp(line(iy), line(iy + 1), s(gy.fract()));
        let light = 0.9 + 0.2 * y + 0.08 * (noise - 0.5);
        let mut c = Color::rgb(light, light, light).alpha(0.62 + 0.1 * noise);
        if band < 0.07 { c = RIM.alpha(0.85).lerp(c, (band - 0.035) / 0.035); }
        c.alpha(c.a * (band / 0.012).min(1.0))
    })
}
/// Two red eyes behind a cloud.
fn icon() -> Sprite {
    const LOBES: [(f32, f32, f32); 4] = [(-0.17, -0.05, 0.17), (0.02, 0.05, 0.22), (0.2, -0.06, 0.16), (0.0, -0.13, 0.2)];
    fx::painted(128, 115.0, |x, v| {
        let y = v - 0.5;
        let eye = |at: f32| (x - at).hypot(2.0 * (y - 0.02));
        let eyes = eye(-0.08).min(eye(0.08));
        let cloud = LOBES.iter().map(|(cx, cy, r)| (x - cx).hypot(y - cy) - r).fold(9.0, f32::min);
        if cloud < 0.0 && v > 0.23 {
            let s = (0.75 + y * 0.9).clamp(0.0, 1.0);
            let c = if cloud > -0.018 { Color::rgb(0.25, 0.27, 0.33) } else { Color::rgb(0.62 * s + 0.2, 0.67 * s + 0.2, 0.74 * s + 0.2) };
            return c.lerp(Color::rgb(1.0, 0.25, 0.2), if eyes < 0.05 { 0.35 } else { 0.0 });
        }
        if eyes < 0.035 { return Color::rgb(1.0, 0.2, 0.18); }
        let edge = 0.48 - x.hypot(y);
        if edge > 0.0 { Color::rgb(0.10, 0.09, 0.12).alpha(0.85 * (edge * 40.0).min(1.0)) } else { Color::CLEAR }
    })
}
il2::on_test! { "fog" => |_| format!("{} banks, inside {:.2}", FOGS.borrow().len(), BLEND.get()); }
