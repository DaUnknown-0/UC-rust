//! What a kill scene is played with: figures, props and particles on a red band over the darkened game. Units of the HUD camera (3 is the upper
//! edge), `t` runs from 0 to 1 over the length of a scene.
use uc_base::prelude::*;
use uc_base::{asset, fx};
use std::f32::consts::{PI, TAU};

macro_rules! pics { ($($name:ident = $file:literal, $ppu:literal;)*) => { $(pub static $name: Icon = Icon::new(asset!($file), $ppu);)* }; }
pics! {
    BODY = "overlay_crew_body.png", 100.0; VISOR = "overlay_crew_visor.png", 100.0; WHITE = "overlay_white.png", 100.0; BOLT_A = "overlay_bolt_a.png", 100.0; BOLT_B = "overlay_bolt_b.png", 100.0;
    CONSOLE = "overlay_console.png", 100.0; VIAL = "overlay_vial.png", 100.0; SHADOW = "overlay_shadow.png", 100.0; BOMB = "overlay_bomb.png", 100.0; BURST = "overlay_burst.png", 100.0;
    WOLF = "overlay_wolfhead.png", 200.0; CLAW = "overlay_claw.png", 100.0; BLOOD = "werewolf_bloodring.png", 200.0; SILVER = "overlay_silverbolt.png", 100.0; PELICAN = "overlay_pelican.png", 100.0;
    REVOLVER = "overlay_revolver.png", 100.0; STAR = "overlay_star.png", 100.0; MUZZLE = "overlay_muzzle.png", 100.0; FANGS = "overlay_fangs.png", 100.0; SIGIL = "overlay_sigil.png", 100.0;
    HAT = "overlay_hat.png", 100.0; KATANA = "overlay_katana.png", 100.0; RETICLE = "overlay_reticle.png", 100.0; MASK = "overlay_mask.png", 100.0; CARD = "overlay_rolecard.png", 100.0;
    WANTED = "overlay_wanted.png", 100.0; COIN = "overlay_coin.png", 100.0;
}

// ---------------------------------------------------------------------------------------------- time

/// How far `t` is on the way from `a` to `b`: straight, slow at the end, slow at the start, slow at both.
pub fn seg(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }
pub fn out(t: f32, a: f32, b: f32) -> f32 { let s = seg(t, a, b); 1.0 - (1.0 - s) * (1.0 - s) }
pub fn into(t: f32, a: f32, b: f32) -> f32 { let s = seg(t, a, b); s * s }
pub fn soft(t: f32, a: f32, b: f32) -> f32 { let s = seg(t, a, b); s * s * (3.0 - 2.0 * s) }
/// Falls and shakes when it lands.
pub fn drop(t: f32, a: f32, b: f32) -> f32 {
    let s = seg(t, a, b);
    if s < 0.6 { return (s / 0.6).powi(2); }
    let u = (s - 0.6) / 0.4;
    1.0 + (u * TAU).sin() * 0.08 * (1.0 - u)
}
/// Up and down once while `t` goes from `a` to `b`.
pub fn arc(t: f32, a: f32, b: f32) -> f32 { (seg(t, a, b) * PI).sin() }
pub fn fade(from: f32, speed: f32, since: f32) -> f32 { (from - speed * since).max(0.0) }
pub fn pingpong(x: f32) -> f32 { let r = x.rem_euclid(2.0); 1.0 - (r - 1.0).abs() }
/// On and off, so many times a second.
pub fn flicker(hz: f32) -> bool { (engine::time() * hz) as i32 % 2 == 0 }

// ---------------------------------------------------------------------------------------------- pictures

/// One picture. One that is not there takes every order and does nothing.
pub struct Pic { r: Gc<SpriteRenderer>, t: Gc<Transform>, color: Cell<Color> }
impl Pic {
    pub fn none() -> Pic { Pic { r: Gc::default(), t: Gc::default(), color: Cell::new(Color::WHITE) } }
    fn new(parent: Transform, layer: i32, sprite: Sprite, x: f32, y: f32, order: i32, color: Color) -> Pic {
        let go = GameObject::named("p");
        go.set_layer(layer);
        go.transform().SetParent_Transform_Boolean(parent, false);
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(sprite);
        r.set_color(color);
        r.set_sortingOrder(order);
        let p = Pic { r: Gc::new(r), t: Gc::new(go.transform()), color: Cell::new(color) };
        p.at(x, y);
        p
    }
    pub fn there(&self) -> bool { self.r.alive() }
    pub fn at(&self, x: f32, y: f32) { if self.there() { self.t.set_localPosition(v3(x, y, 0.0)); } }
    pub fn scale(&self, s: f32) { self.stretch(s, s) }
    pub fn stretch(&self, x: f32, y: f32) { if self.there() { self.t.set_localScale(v3(x, y, 1.0)); } }
    pub fn turn(&self, degrees: f32) { if self.there() { self.t.set_localRotation(Quaternion::euler_z(degrees)); } }
    pub fn tint(&self, c: Color) { if self.color.replace(c) != c && self.there() { self.r.set_color(c); } }
    /// The colour stays.
    pub fn alpha(&self, a: f32) { self.tint(self.color.get().alpha(a)) }
    pub fn seen(&self) -> f32 { self.color.get().a }
    pub fn flip(self) -> Pic { if self.there() { self.r.set_flipX(true); } self }
    /// Light instead of paint.
    pub fn glow(self) -> Pic { if self.there() { fx::additive(*self.r); } self }
}
/// A crewmate in the colour of a player.
pub struct Fig { root: Pic, pub body: Pic, pub visor: Pic, pub color: Color }
/// Where the figures stand.
pub const FLOOR: f32 = -0.35;
impl Fig {
    pub fn none() -> Fig { Fig { root: Pic::none(), body: Pic::none(), visor: Pic::none(), color: Color::WHITE } }
    pub fn at(&self, x: f32, y: f32) { self.root.at(x, y) }
    pub fn turn(&self, degrees: f32) { self.root.turn(degrees) }
    pub fn scale(&self, s: f32) { self.root.scale(s) }
    pub fn alpha(&self, a: f32) { self.body.alpha(a); self.visor.alpha(a); }
    pub fn tint(&self, c: Color, a: f32) { self.body.tint(c.alpha(a)); self.visor.alpha(a); }
    /// Its own colour, `much` of the way to another.
    pub fn toward(&self, c: Color, much: f32, a: f32) { self.tint(self.color.lerp(c, much), a) }
    /// `f` 0: stands at `x`, 1: lies `dx` beside it, turned by so many degrees.
    pub fn fall(&self, f: f32, x: f32, dx: f32, degrees: f32) { self.turn(degrees * f); self.at(x + dx * f, FLOOR - 0.55 * f); }
}

// ---------------------------------------------------------------------------------------------- the stage

pub struct Stage {
    pub seconds: f32, pub killer: Fig, pub victim: Fig, pub third: Fig, pub a: Pic, pub b: Pic, pub c: Pic, pub bits: Vec<Pic>,
    pub dim: Pic, pub flash: Pic, band: Pic, root: Gc<GameObject>, layer: i32, shake: Cell<f32>, sounds: Cell<u8>, dice: Cell<i32>,
}
const DIM: f32 = 0.82;
const BAND: Color = Color::rgb(0.588, 0.055, 0.078);
const BAND_HIT: Color = Color::rgb(0.925, 0.235, 0.204);
impl Drop for Stage { fn drop(&mut self) { if self.root.alive() { UObject::Destroy(*self.root); } } }
impl Stage {
    pub fn new(hud: HudManager) -> Stage {
        let layer = hud.gameObject().layer();
        let root = GameObject::named("UCKillOverlay");
        root.set_layer(layer);
        root.transform().SetParent_Transform_Boolean(hud.transform(), false);
        root.transform().set_localPosition(v3(0.0, 0.0, -500.0));
        let white = |order, color: Color| Pic::new(root.transform(), layer, WHITE.get(), 0.0, 0.0, order, color.alpha(0.0));
        let (dim, band, flash) = (white(0, Color::rgb(0.0, 0.0, 0.0)), white(1, BAND), white(90, Color::WHITE));
        dim.scale(400.0);
        flash.scale(400.0);
        let high = WHITE.get().live().map_or(0.04, |s| (s.bounds().extents.y * 2.0).max(0.0001));
        band.stretch(400.0, 5.2 / high);
        band.turn(6.8);
        Stage {
            seconds: 1.5, killer: Fig::none(), victim: Fig::none(), third: Fig::none(), a: Pic::none(), b: Pic::none(), c: Pic::none(), bits: Vec::new(),
            dim, flash, band, root: Gc::new(root), layer, shake: Cell::new(0.0), sounds: Cell::new(0), dice: Cell::new(engine::frame_count()),
        }
    }
    pub fn alive(&self) -> bool { self.root.alive() }
    pub fn pic(&self, sprite: Sprite, x: f32, y: f32, order: i32, scale: f32) -> Pic { let p = Pic::new(self.root.transform(), self.layer, sprite, x, y, order, Color::WHITE); p.scale(scale); p }
    /// Not seen until it is given an alpha.
    pub fn hidden(&self, sprite: Sprite, x: f32, y: f32, order: i32, scale: f32) -> Pic { let p = self.pic(sprite, x, y, order, scale); p.alpha(0.0); p }
    pub fn fig(&self, color: i32, left: bool, x: f32, y: f32, order: i32) -> Fig {
        let color: Color = usize::try_from(color).ok().and_then(|c| Palette::PlayerColors().slice().get(c).copied()).map_or(Color::rgb(1.0, 0.0, 0.0), Color::from);
        let root = self.pic(Sprite::NULL, x, y, order, 1.0);
        let part = |i: &'static Icon, x, y, order, color| { let p = Pic::new(*root.t, self.layer, i.get(), x, y, order, color); if left { p.flip() } else { p } };
        Fig { body: part(&BODY, 0.0, 0.0, order, color), visor: part(&VISOR, if left { -0.40 } else { 0.40 }, 0.54, order + 1, Color::WHITE), root, color }
    }
    pub fn particles(&mut self, n: usize, sprite: Sprite, color: Color, order: i32, glow: bool) {
        self.bits = (0..n).map(|_| { let p = self.hidden(sprite, 0.0, 0.0, order, 1.0); p.tint(color.alpha(0.0)); if glow { p.glow() } else { p } }).collect();
    }

    /// Particle `i` lives from `from.0 + i * from.1` to `to.0 + i * to.1`. `f` gets its number and how far it is, and gives place, size and alpha.
    pub fn fly(&self, t: f32, from: (f32, f32), to: (f32, f32), f: impl Fn(usize, f32) -> ([f32; 2], f32, f32)) {
        for (i, p) in self.bits.iter().enumerate() {
            let k = seg(t, from.0 + i as f32 * from.1, to.0 + i as f32 * to.1);
            if k <= 0.0 || k >= 1.0 { p.alpha(0.0); continue; }
            let ([x, y], size, alpha) = f(i, k);
            p.at(x, y);
            p.scale(size);
            p.alpha(alpha);
        }
    }
    /// The direction of particle `i` when all fly apart.
    pub fn away(&self, i: usize, turned: f32) -> (f32, f32) { let a = i as f32 * TAU / self.bits.len() as f32 + turned; (a.cos(), a.sin()) }
    pub fn jitter(&self, amount: f32) -> f32 { self.dice.set(self.dice.get().wrapping_add(1)); (fx::hash(self.dice.get()) * 2.0 - 1.0) * amount }
    /// Shakes the picture for a moment and lights up the band.
    pub fn hit(&self, t: f32, at: f32, long: f32, amount: f32) { if (at..at + long).contains(&t) { self.shake(amount * (1.0 - (t - at) / long)); } }
    pub fn shake(&self, amount: f32) { self.shake.set(self.shake.get().max(amount)) }
    /// Once per scene, `n` counts up.
    pub fn sound(&self, n: u8, play: impl FnOnce()) { if self.sounds.get() < n { self.sounds.set(n); play(); } }

    /// A frame of the scene: what all have in common around `play`, which gets `t` and the alpha of the last moments.
    pub fn frame(&self, t: f32, play: impl FnOnce(&Stage, f32, f32)) {
        let exit = 1.0 - soft(t, 0.88, 1.0);
        let dim = DIM * soft(t, 0.0, 0.12) * exit;
        self.dim.alpha(dim);
        self.shake.set(0.0);
        play(self, t, exit);
        let s = self.shake.get();
        self.band.tint(BAND.lerp(BAND_HIT, (s * 7.0).min(1.0)).alpha(dim / DIM));
        if self.alive() { self.root.transform().set_localPosition(v3(self.jitter(s), self.jitter(s), -500.0)); }
    }
}
/// A sound of The Other Roles by its name.
pub fn tor_sound(name: &str) { tor::SoundEffectsManager::play(name, 0.8, false, false); }
pub fn tor_picture(name: &str, ppu: f32) -> Sprite { tor::Helpers::loadSpriteFromResources(&format!("TheOtherRoles.Resources.{name}.png")[..], ppu, true) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        assert_eq!((seg(0.0, 0.2, 0.4), seg(1.0, 0.2, 0.4), out(0.5, 0.0, 1.0), into(0.5, 0.0, 1.0), soft(0.5, 0.0, 1.0)), (0.0, 1.0, 0.75, 0.25, 0.5));
        assert_eq!((pingpong(0.25), pingpong(1.0), pingpong(1.75), pingpong(2.0)), (0.25, 1.0, 0.25, 0.0));
        assert!((drop(0.6, 0.0, 1.0) - 1.0).abs() < 1e-6 && (drop(1.0, 0.0, 1.0) - 1.0).abs() < 1e-6);
    }
}
