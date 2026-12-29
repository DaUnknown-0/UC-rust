//! Effects out of small pictures: the particle systems of Unity do not run in this game. Everything lies on layer 11, the ship's camera shows no other.
//! ```ignore
//! // a burst that ends by itself, `t` runs from 0 to 1
//! fx::burst(Burst { name: "Poof", at: p.xy(), life: 0.6, count: 14, sprite: |i| if i % 3 == 0 { fx::streak() } else { fx::dot() }, ..Burst::NONE }, |parts, t, seed| {
//!     for (i, p) in parts.iter().enumerate() { p.at(v3(..)); p.scale(0.2); p.tint(GOLD.alpha(1.0 - t)); }
//! });
//! ```
//! What lasts longer keeps its own `Parts` and moves them in an `every_frame!`.
use crate::prelude::*;
use common::ui::Kept;

static SPRITES: Kept = Kept::new();
fn soft(key: i32, size: f32, alpha: impl Fn(f32) -> f32) -> Sprite {
    SPRITES.or(key, || { let c = size / 2.0; made(size as i32, size as i32, size, |x, y| alpha((x - c).hypot(y - c) / (c + 0.5))) })
}
/// Opacity per pixel (its middle, y down), `ppu` pixels are one unit of the world.
pub fn made(w: i32, h: i32, ppu: f32, alpha: impl Fn(f32, f32) -> f32) -> Sprite {
    let t = common::ui::paint(w, h, alpha);
    Sprite::Create_Texture2D_Rect_Vector2_Single(t, Rect::new(0.0, 0.0, w as f32, h as f32), v2(0.5, 0.5), ppu)
}
/// One unit wide, soft to the edge.
pub fn dot() -> Sprite { soft(0, 24.0, |d| (1.0 - d).max(0.0).powi(2)) }
/// Small bright core.
pub fn spark() -> Sprite { soft(1, 16.0, |d| (1.0 - d).max(0.0).powi(4)) }
pub fn ring() -> Sprite { soft(2, 32.0, |d| { let k = (d - 0.78) / 0.22; (1.0 - k * k).max(0.0).powi(2) }) }
/// Four units wide, one high: bright line that fades to its ends.
pub fn streak() -> Sprite { SPRITES.or(3, || made(48, 12, 12.0, |x, y| { let (fx, fy) = (1.0 - (x - 24.0).abs() / 24.0, 1.0 - (y - 6.0).abs() / 6.0); (fx * fx * fy * fy * 1.6).min(1.0) })) }
/// An uneven puff.
pub fn smoke() -> Sprite {
    SPRITES.or(4, || made(32, 32, 32.0, |x, y| {
        let (x, y) = (x - 0.5, y - 0.5);
        let d = (1.0 - (x - 15.5).hypot(y - 15.5) / 16.5).max(0.0);
        let (gx, gy, fx, fy) = ((x / 8.0) as i32, (y / 8.0) as i32, x / 8.0 % 1.0, y / 8.0 % 1.0);
        let line = |y| lerp(value(gx, y), value(gx + 1, y), fx);
        d * d * (0.55 + 0.55 * lerp(line(gy), line(gy + 1), fy))
    }))
}
fn value(x: i32, y: i32) -> f32 {
    let n = x.wrapping_mul(374_761_393).wrapping_add(y.wrapping_mul(668_265_263));
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0x7fff_ffff) as f32 / i32::MAX as f32
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }
/// Moves `x` towards `to` by at most `step`.
pub fn towards(x: f32, to: f32, step: f32) -> f32 { if (to - x).abs() <= step { to } else { x + step * (to - x).signum() } }
/// A number from 0 to 1 that belongs to `n`: the same particle flies the same way in every frame.
pub fn hash(n: i32) -> f32 { let n = n.wrapping_mul(2_654_435_761u32 as i32); ((n ^ (n >> 13)) & 0xFFFF) as f32 / 65535.0 }

pub const LAYER: i32 = 11;
/// An empty object in the world. `z` smaller is in front, -1.5 lies above players and map.
pub fn root(name: &str, at: Vector2, z: f32) -> GameObject {
    let go = GameObject::named(name);
    go.set_layer(LAYER);
    go.transform().set_position(at.xy0().with_z(z));
    go
}
/// One picture of an effect. All places are relative to its parent.
pub struct Part { pub r: Gc<SpriteRenderer>, t: Gc<Transform> }
impl Part {
    pub fn new(parent: GameObject, name: &str, sprite: Sprite) -> Part {
        let go = GameObject::named(name);
        go.set_layer(LAYER);
        if parent.alive() { go.transform().SetParent_Transform_Boolean(parent.transform(), false); }
        let r = go.add::<SpriteRenderer>();
        r.set_sprite(sprite);
        Part { r: Gc::new(r), t: Gc::new(go.transform()) }
    }
    pub fn there(&self) -> bool { self.r.get().alive() }
    pub fn at(&self, p: Vector3) { if self.there() { self.t.get().set_localPosition(p) } }
    pub fn scale(&self, s: f32) { self.stretch(s, s) }
    pub fn stretch(&self, x: f32, y: f32) { if self.there() { self.t.get().set_localScale(v3(x, y, 1.0)) } }
    pub fn turn(&self, degrees: f32) { if self.there() { self.t.get().set_localRotation(Quaternion::euler_z(degrees)) } }
    pub fn tint(&self, c: Color) { if self.there() { self.r.get().set_color(c) } }
    pub fn show(&self, on: bool) { if self.there() { self.r.get().set_enabled(on) } }
    pub fn additive(self) -> Part { additive(self.r.get()); self }
}
pub fn parts(parent: GameObject, count: usize, sprite: impl Fn(usize) -> Sprite) -> Vec<Part> { (0..count).map(|i| Part::new(parent, "p", sprite(i))).collect() }

static GLOW: MainCell<Held<Material>> = MainCell::new(Held::new(Material::NULL));
static NO_GLOW: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Light instead of paint, for electric things. One material for all: the colour comes from the renderer.
pub fn additive(r: SpriteRenderer) {
    if !GLOW.get().alive() && !NO_GLOW.get() {
        let s = Shader::Find("Legacy Shaders/Particles/Additive");
        if !s.alive() { return NO_GLOW.set(true); }
        let m = Material::new(s);
        keep(m);
        GLOW.set(m);
    }
    if GLOW.get().alive() && r.alive() { r.set_sharedMaterial(GLOW.get()); }
}

/// `private`: only the local player sees it, so not in the stream window. `follow`: it moves along with this one.
pub struct Burst { pub name: &'static str, pub at: Vector2, pub z: f32, pub life: f32, pub count: usize, pub sprite: fn(usize) -> Sprite, pub additive: bool, pub private: bool, pub follow: Option<Transform> }
impl Burst { pub const NONE: Burst = Burst { name: "Burst", at: Vector2::ZERO, z: -1.5, life: 0.6, count: 12, sprite: |_| dot(), additive: false, private: false, follow: None }; }
type Move = Box<dyn Fn(&[Part], f32, i32)>;
struct Running { root: Gc<GameObject>, parts: Vec<Part>, from: f32, life: f32, seed: i32, animate: Move, follow: Gc<Transform> }
static RUNNING: MainCell<RefCell<Vec<Running>>> = MainCell::new(RefCell::new(Vec::new()));
/// `animate(parts, t, seed)`: once per frame while t goes from 0 to 1, then everything is gone.
pub fn burst(b: Burst, animate: impl Fn(&[Part], f32, i32) + 'static) {
    let go = root(b.name, b.at, b.z);
    if b.private { stream::hide(go); }
    let parts = parts(go, b.count, b.sprite);
    if b.additive { for p in &parts { additive(p.r.get()); } }
    let seed = Random::Range_Int32_Int32(0, 10000);
    animate(&parts, 0.0, seed);
    RUNNING.borrow_mut().push(Running { root: Gc::new(go), parts, from: engine::time(), life: b.life.max(0.01), seed, animate: Box::new(animate), follow: Gc::new(b.follow.unwrap_or(Transform::NULL)) });
    TICK.wake();
}
every_frame! { TICK @4; {
    if RUNNING.borrow().is_empty() { return; }
    stay();
    let now = engine::time();
    RUNNING.borrow_mut().retain(|r| {
        let (go, t) = (r.root.get(), (now - r.from) / r.life);
        if !go.alive() { return false; }
        if t >= 1.0 { UObject::Destroy(go); return false; }
        if let Some(f) = r.follow.get().live() { let p = f.position(); go.transform().set_position(p.with_z(go.transform().position().z)); }
        if let Err(e) = guard(std::panic::AssertUnwindSafe(|| (r.animate)(&r.parts, t, r.seed))) { warning!("[Fx] {}: {e}", go.name()); UObject::Destroy(go); return false; }
        true
    });
} }
on_load! { round::on_clear("Fx", || for r in std::mem::take(&mut *RUNNING.borrow_mut()) { if let Some(go) = r.root.get().live() { UObject::Destroy(go); } }); }

/// A dusty puff in this colour: somebody vanishes or appears.
pub fn poof(at: Vector2, tint: Color) {
    burst(Burst { name: "CrewPoofFx", at, life: 0.9, count: 16, sprite: |i| if i % 3 == 0 { streak() } else { smoke() }, ..Burst::NONE }, move |parts, t, seed| {
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        for (i, p) in parts.iter().enumerate() {
            let (u, v) = (hash(seed + i as i32), hash(seed + i as i32 * 7 + 3));
            let (a, r) = (u * std::f32::consts::TAU, 0.15 + ease * (0.7 + 0.5 * v));
            p.at(v3(a.cos() * r, a.sin() * r + ease * 0.55, 0.0));
            p.scale((0.30 + 0.22 * v) * (0.6 + t * 0.8));
            // every third one is the short bright core
            p.tint(if i % 3 == 0 { Color::WHITE.alpha(1.0 - t * 4.0) } else { Color::WHITE.lerp(tint, 0.35 + v * 0.35).alpha((1.0 - ease) * 0.85) });
        }
    });
}

// ---- on the screen of the local player only

/// Colour that comes in from the edges of the screen: `static GLOW: Vignette = Vignette::new("Beacon", COLOR);`, then `GLOW.set(0.3)`, 0 hides it.
pub struct Vignette { name: &'static str, color: Color, image: MainCell<Held<RawImage>>, shown: MainCell<Cell<f32>> }
static EDGES: MainCell<Held<Texture2D>> = MainCell::new(Held::new(Texture2D::NULL));
impl Vignette {
    pub const fn new(name: &'static str, color: Color) -> Vignette { Vignette { name, color, image: MainCell::new(Held::new(RawImage::NULL)), shown: MainCell::new(Cell::new(0.0)) } }
    pub fn set(&self, alpha: f32) { self.set_color(self.color.alpha(alpha)) }
    pub fn set_color(&self, c: Color) {
        let alpha = c.a.clamp(0.0, 1.0);
        if alpha <= 0.001 {
            if self.shown.replace(0.0) > 0.0 { if let Some(i) = self.image.get().live() { i.canvas().gameObject().SetActive(false); } }
            return;
        }
        let i = self.image.get().live().unwrap_or_else(|| self.build());
        if self.shown.replace(alpha) <= 0.0 { i.canvas().gameObject().SetActive(true); }
        i.set_color(c.alpha(alpha));
    }
    fn build(&self) -> RawImage {
        if !EDGES.get().alive() { EDGES.set(common::ui::paint(64, 64, |x, y| (((x - 32.0).hypot(y - 32.0) / 32.5 - 0.35) / 0.65).max(0.0).powi(2))); }
        let go = GameObject::named(&format!("{}Vignette", self.name));
        // above the world and the HUD, below the flashes of The Other Roles (999)
        let c = go.add::<Canvas>();
        c.set_renderMode(RenderMode::ScreenSpaceOverlay);
        c.set_sortingOrder(400);
        if let Some(h) = now::hud() { go.transform().SetParent_Transform_Boolean(h.transform(), false); }
        stream::hide(go);
        let i = common::ui::child(go, "Edges").add::<RawImage>();
        common::ui::stretch(i.gameObject());
        i.set_texture(EDGES.get());
        i.set_raycastTarget(false);
        self.image.set(i);
        i
    }
}
/// One line of text on the HUD. `static BADGE: Badge = Badge::new("BeaconBadge", v3(0.0, 2.9, -50.0), 1.8);`, then `BADGE.show(&text, color)` or `BADGE.hide()`.
pub struct Badge { name: &'static str, at: Vector3, size: f32, open: bool, label: MainCell<Held<TextMeshPro>>, shown: MainCell<Cell<bool>>, text: MainCell<RefCell<String>> }
impl Badge {
    pub const fn new(name: &'static str, at: Vector3, size: f32) -> Badge { Badge { name, at, size, open: false, label: MainCell::new(Held::new(TextMeshPro::NULL)), shown: MainCell::new(Cell::new(false)), text: MainCell::new(RefCell::new(String::new())) } }
    /// Everybody may read it, the viewers of a stream as well.
    pub const fn for_all(mut self) -> Badge { self.open = true; self }
    pub fn label(&self) -> TextMeshPro { self.label.get() }
    pub fn shown(&self) -> bool { self.shown.get() }
    pub fn hide(&self) { if self.shown.replace(false) { if let Some(l) = self.label.get().live() { l.gameObject().SetActive(false); } } }
    pub fn show(&self, text: &str, color: Color) {
        let l = match self.label.get().live() { Some(l) => l, None => { let Some(l) = self.build() else { return }; l } };
        if !self.shown.replace(true) { l.gameObject().SetActive(true); }
        if *self.text.borrow() != text { *self.text.borrow_mut() = text.into(); l.set_text(text); }
        l.set_color(color);
    }
    fn build(&self) -> Option<TextMeshPro> {
        let hud = now::hud()?;
        let go = GameObject::named(self.name);
        go.set_layer(hud.gameObject().layer());
        go.transform().SetParent_Transform_Boolean(hud.transform(), false);
        go.transform().set_localPosition(self.at);
        let l = go.add::<TextMeshPro>();
        l.set_fontSize(self.size);
        l.set_alignment(TextAlignmentOptions::Center);
        l.set_enableWordWrapping(false);
        if !self.open { stream::hide(go); }
        self.label.set(l);
        self.shown.set(false);
        self.text.borrow_mut().clear();
        go.SetActive(false);
        Some(l)
    }
}

/// A line in the look of the name of the room, `y` from the middle of the screen (the room itself stands at -1.75).
pub struct Note { name: &'static str, y: f32, size: f32, label: MainCell<Held<TextMeshPro>>, until: MainCell<Cell<f32>> }
impl Note {
    pub const fn new(name: &'static str, y: f32, size: f32) -> Note { Note { name, y, size, label: MainCell::new(Held::new(TextMeshPro::NULL)), until: MainCell::new(Cell::new(0.0)) } }
    /// Until `hide`. Call it only when something has changed.
    pub fn show(&self, text: &str, color: Color) {
        let Some(l) = self.label.get().live().or_else(|| self.build()) else { return };
        if !l.text().is(text) { l.set_text(text); }
        l.set_color(color);
        l.gameObject().SetActive(true);
    }
    pub fn hide(&self) { if let Some(l) = self.label.get().live() { l.gameObject().SetActive(false); } }
    pub fn label(&self) -> Option<TextMeshPro> { self.label.get().live() }
    pub fn shown(&self) -> bool { self.label().is_some_and(|l| engine::active_self(l.gameObject())) }
    /// For some seconds. `tick()` has to run while it is there.
    pub fn say(&self, text: &str, color: Color, seconds: f32) { self.show(text, color); self.until.set(engine::time() + seconds); }
    /// Fades the line out. False: it is gone.
    pub fn tick(&self) -> bool {
        let left = self.until.get() - engine::time();
        let Some(l) = self.label.get().live().filter(|_| self.until.get() > 0.0) else { return false };
        if left <= 0.0 || now::meeting() { self.until.set(0.0); self.hide(); return false; }
        l.set_color(l.color().alpha((left / 0.6).min(1.0)));
        true
    }
    fn build(&self) -> Option<TextMeshPro> {
        let hud = now::hud()?;
        let l = game::instantiate(hud.roomTracker().live()?.text().live()?, hud.transform());
        l.gameObject().set_name(self.name);
        stream::hide(l.gameObject());
        for c in [l.gameObject().get::<RoomTracker>().up(), l.gameObject().get::<AspectPosition>().up()] { let c: UObject = c; if c.alive() { UObject::DestroyImmediate(c); } }
        l.transform().set_localPosition(v3(0.0, self.y, -10.0));
        l.transform().set_localScale(Vector3::ONE);
        l.set_enableAutoSizing(false);
        l.set_fontSize(self.size);
        l.rectTransform().set_sizeDelta(v2(14.0, 1.0));
        l.set_enableVertexGradient(false);
        l.set_alignment(TextAlignmentOptions::Center);
        l.set_enableWordWrapping(false);
        l.set_outlineWidth(0.2);
        l.set_outlineColor(Color32::from(Color::BLACK));
        self.label.set(l);
        Some(l)
    }
}
/// An arrow at the edge of the screen (Arrow of The Other Roles). `point` in every frame while it is wanted.
pub struct Pointer { arrow: MainCell<RefCell<Option<tor::Arrow>>> }
impl Pointer {
    pub const fn new() -> Pointer { Pointer { arrow: MainCell::new(RefCell::new(None)) } }
    pub fn point(&self, at: Vector2, color: Color) {
        let mut a = self.arrow.borrow_mut();
        if a.as_ref().is_none_or(|a| !a.arrow().alive()) { let new = tor::Arrow::new(color); stream::hide(new.arrow()); *a = Some(new); }
        let Some(a) = a.as_ref() else { return };
        if !a.arrow().activeSelf() { a.arrow().SetActive(true); }
        let b = a.arrow().get::<ArrowBehaviour>();
        b.set_target(at.xy0());
        b.Update();
    }
    pub fn hide(&self) { if let Some(a) = self.arrow.borrow().as_ref() { if a.arrow().alive() { a.arrow().SetActive(false); } } }
    pub fn remove(&self) { if let Some(a) = self.arrow.borrow_mut().take() { if a.arrow().alive() { UObject::Destroy(a.arrow()); } } }
}
/// A picture in code. `color(u, v)`: u from -0.5 on the left to 0.5, v from 0 below to 1.
pub fn painted(size: i32, pixels_per_unit: f32, color: impl Fn(f32, f32) -> Color) -> Sprite {
    let n = size as f32;
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(common::ui::paint_colors(size, size, |x, y| color(x / n - 0.5, 1.0 - y / n)), Rect::new(0.0, 0.0, n, n), v2(0.5, 0.5), pixels_per_unit);
    game::keep(s);
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers() {
        assert!((0..500).all(|i| (0.0..=1.0).contains(&super::hash(i)) && (0.0..=1.0).contains(&super::value(i, 3 * i))));
        assert_eq!((super::towards(0.0, 1.0, 0.25), super::towards(0.9, 1.0, 0.25), super::towards(1.0, 0.0, 0.25)), (0.25, 1.0, 0.75));
    }
}
