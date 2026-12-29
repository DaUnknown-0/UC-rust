//! A window on the HUD out of rectangles and lines, for small games of skill. Gone when the `Board` is dropped.
//! ```ignore
//! let b = Board::open("ManiacDefuse", -80.0, 7.4)?;
//! let bar = b.rect(v3(0.0, 0.0, 0.0), v2(4.0, 0.5), Color::BLACK, 1);      // a Part: at, stretch, tint, show
//! let title = b.line(v3(0.0, 1.5, -0.1), 2.4, TextAlignmentOptions::Center);
//! title.say("..", Color::WHITE);
//! let mouse = b.fit();                                                     // in every frame
//! ```
use crate::prelude::*;
use common::ui::Kept;

/// `width`: how wide it is, for `fit`. The HUD is six units high.
pub struct Board { go: Gc<GameObject>, layer: i32, sorting: i32, width: f32 }
impl Drop for Board { fn drop(&mut self) { if let Some(go) = self.go.live() { UObject::Destroy(go); } } }
/// Lies above everything of the game on this layer.
const ORDER: i32 = 600;
const LINES: i32 = ORDER + 50;
impl Board {
    pub fn open(name: &str, z: f32, width: f32) -> Option<Board> {
        let hud = now::hud()?;
        let go = GameObject::named(name);
        go.set_layer(hud.gameObject().layer());
        go.transform().SetParent_Transform_Boolean(hud.transform(), false);
        go.transform().set_localPosition(v3(0.0, 0.0, z));
        // the meeting draws its cards on another sorting layer
        let sorting = MeetingHud::Instance().live().and_then(|m| m.gameObject().all_in_children::<SpriteRenderer>(true).iter().find(|r| r.alive())).map_or(0, |r| r.sortingLayerID());
        stream::hide(go);
        Some(Board { go: Gc::new(go), layer: go.layer(), sorting, width })
    }
    pub fn there(&self) -> bool { self.go.alive() }
    pub fn root(&self) -> GameObject { *self.go }
    /// `order`: higher ones lie above lower ones.
    pub fn rect(&self, at: Vector3, size: Vector2, color: Color, order: i32) -> fx::Part { self.picture(at, size, color, order, sharp()) }
    /// With round corners.
    pub fn soft(&self, at: Vector3, size: Vector2, color: Color, order: i32) -> fx::Part { self.picture(at, size, color, order, soft()) }
    fn picture(&self, at: Vector3, size: Vector2, color: Color, order: i32, s: Sprite) -> fx::Part {
        let p = fx::Part::new(*self.go, "rect", s);
        p.r.gameObject().set_layer(self.layer);
        p.r.set_sortingLayerID(self.sorting);
        p.r.set_sortingOrder(ORDER + order);
        p.at(at);
        p.stretch(size.x, size.y);
        p.tint(color);
        p
    }
    pub fn frame(&self, at: Vector3, size: Vector2, thin: f32, color: Color, order: i32) {
        for s in [-0.5, 0.5] { self.rect(at + v3(0.0, s * size.y, 0.0), v2(size.x, thin), color, order); self.rect(at + v3(s * size.x, 0.0, 0.0), v2(thin, size.y), color, order); }
    }
    pub fn line(&self, at: Vector3, size: f32, align: TextAlignmentOptions) -> Line {
        let Some(l) = now::hud().and_then(|h| h.KillButton().live()).and_then(|k| k.cooldownTimerText().live()).filter(|_| self.there()) else { return Line(Gc::new(TextMeshPro::NULL)) };
        let l = game::instantiate(l, self.go.transform());
        l.gameObject().set_layer(self.layer);
        l.gameObject().SetActive(true);
        l.transform().set_localScale(Vector3::ONE);
        l.transform().set_localPosition(at);
        l.rectTransform().set_pivot(v2(0.5, 0.5));
        l.rectTransform().set_sizeDelta(Vector2::ZERO);
        l.set_margin(Vector4::ZERO);
        l.set_overflowMode(TextOverflowModes::Overflow);
        l.set_enableAutoSizing(false);
        l.set_enableWordWrapping(false);
        l.set_fontSize(size);
        l.set_alignment(align);
        l.set_text("");
        if let Some(r) = l.gameObject().get::<MeshRenderer>().live() { r.set_sortingLayerID(self.sorting); r.set_sortingOrder(LINES); }
        Line(Gc::new(l))
    }
    /// As large as the screen allows, in its middle. Where the mouse is on it, far away without a camera.
    pub fn fit(&self) -> Vector2 {
        const AWAY: Vector2 = v2(99.0, 99.0);
        let Some((c, t)) = camera(self.layer).zip(self.go.live().map(|g| g.transform())) else { return AWAY };
        let (a, b) = (c.ScreenToWorldPoint(v3(0.0, 0.0, 10.0)), c.ScreenToWorldPoint(v3(Screen::width() as f32, Screen::height() as f32, 10.0)));
        let (w, h) = ((b.x - a.x).abs(), (b.y - a.y).abs());
        if w < 0.01 || h < 0.01 { return AWAY; }
        let above = t.parent().live().map_or(1.0, |p| p.lossyScale().x);
        let s = (h / 6.0).min(w * 0.98 / self.width) / if above < 1e-4 { 1.0 } else { above };
        t.set_localScale(v3(s, s, s));
        t.set_position(v3((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, t.position().z));
        t.InverseTransformPoint(c.ScreenToWorldPoint(Input::mousePosition())).xy()
    }
}
pub struct Line(Gc<TextMeshPro>);
impl Line {
    pub fn say(&self, text: &str, color: Color) { if let Some(l) = self.0.live() { if !l.text().is(text) { l.set_text(text); } l.set_color(color); } }
    pub fn show(&self, on: bool) { if let Some(l) = self.0.live() { l.set_enabled(on); } }
    /// Breaks at the edge of a box of this size, around its place.
    pub fn wrap(self, size: Vector2) -> Line { if let Some(l) = self.0.live() { l.set_enableWordWrapping(true); l.rectTransform().set_sizeDelta(size); } self }
}
/// The camera that draws the HUD.
fn camera(layer: i32) -> Option<Camera> {
    static FOUND: MainCell<Held<Camera>> = MainCell::new(Held::new(Camera::NULL));
    let sees = |c: &Camera| c.alive() && c.isActiveAndEnabled() && c.cullingMask() & 1 << layer != 0;
    if let Some(c) = FOUND.get().live().filter(sees) { return Some(c); }
    let (main, all) = (Camera::main(), Camera::allCameras());
    let c = all.iter().find(|c| sees(c) && c.gameObject().name().is("UI Camera")).or_else(|| all.iter().find(|c| sees(c) && !c.same(main))).or(main.live())?;
    FOUND.set(c);
    Some(c)
}
static SPRITES: Kept = Kept::new();
/// Both are one unit wide and high.
fn sharp() -> Sprite { SPRITES.or(0, || fx::made(4, 4, 4.0, |_, _| 1.0)) }
fn soft() -> Sprite { SPRITES.or(1, || fx::made(32, 32, 32.0, |x, y| { let q = |v: f32| ((v - 16.0).abs() - 9.0).max(0.0); ((7.0 - q(x).hypot(q(y))) / 2.5).clamp(0.0, 1.0) })) }

/// A key or a click that means "now" in a game of skill.
pub fn action(keys: bool) -> bool { Input::GetMouseButtonDown(0) || keys && [KeyCode::E, KeyCode::Space, KeyCode::Return, KeyCode::KeypadEnter].into_iter().any(Input::GetKeyDown) }
/// Runs to and fro between 0 and 1.
pub fn to_and_fro(t: f32) -> f32 { 1.0 - (t.rem_euclid(2.0) - 1.0).abs() }
