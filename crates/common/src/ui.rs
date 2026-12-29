//! Our menus in the look of the game (uGUI, 1920 x 1080 units).
//! ```ignore
//! let root = ui::canvas("MyMenu", 9000, true);                      // true: blocks the game's buttons under it
//! ui::backdrop(root, close);
//! let panel = ui::center_panel(root, v2(900.0, 640.0));
//! let y = ui::title(panel, &tr("uts.x.title"));                     // y below the title
//! ui::text(panel, "..", 20.0, ui::TEXT, v2(40.0, y), v2(800.0, 60.0));
//! let b = ui::button(panel, "OK", v2(0.0, 24.0), v2(200.0, 52.0), ui::TEAL, move || ..);
//! ui::close_button(panel, close);
//! ```
//! `()` in place of a closure means "nothing to click".
use super::{assets::Icon, modal, ui_game};
use game::*;
use il2::prelude::*;
use std::collections::HashMap;
use TextAlignmentOptions as Align;

pub const FRAME: Color = Color::rgb(0.71, 0.71, 0.71);
pub const BODY: Color = Color::rgb(0.07, 0.07, 0.07);
pub const FIELD: Color = Color::rgb(0.17, 0.17, 0.17);
pub const FIELD_LIGHT: Color = Color::rgb(0.27, 0.27, 0.27);
pub const TITLE: Color = Color::WHITE;
pub const TEXT: Color = Color::WHITE;
pub const MUTED: Color = Color::rgb(0.70, 0.70, 0.70);
pub const RULE: Color = Color::rgb(0.35, 0.35, 0.35);
pub const SHADOW: Color = Color::new(0.0, 0.0, 0.0, 0.55);
pub const BACKDROP: Color = Color::new(0.0, 0.0, 0.0, 0.72);
pub const TEAL: Color = Color::rgb(0.16, 0.70, 0.66);
pub const TEAL_BRIGHT: Color = Color::rgb(0.36, 0.88, 0.82);
pub const GREEN: Color = Color::rgb(0.30, 0.74, 0.42);
pub const AMBER: Color = Color::rgb(0.94, 0.66, 0.18);
pub const YELLOW: Color = Color::rgb(0.98, 0.86, 0.22);
pub const RED: Color = Color::rgb(0.86, 0.28, 0.32);
pub const GREY: Color = Color::rgb(0.40, 0.40, 0.42);
pub const BLUE: Color = Color::rgb(0.30, 0.56, 0.90);
pub const PINK: Color = Color::rgb(0.90, 0.42, 0.74);
pub const GOOD: Color = Color::rgb(0.62, 1.0, 0.63);
pub const WARN: Color = Color::rgb(1.0, 0.82, 0.5);
pub const BAD: Color = Color::rgb(1.0, 0.5, 0.5);
/// Width of the outline.
pub const FRAME_W: f32 = 5.0;
pub const RADIUS_PANEL: i32 = 22;
pub const RADIUS_BOX: i32 = 10;
pub const RADIUS_BUTTON: i32 = 16;
pub const RADIUS_TILE: i32 = 12;
pub const SCROLLBAR: f32 = 14.0;
/// Anchor and pivot points: [anchor min, anchor max, pivot]
pub type Anchor = [Vector2; 3];
pub const TOP_LEFT: Anchor = [v2(0.0, 1.0); 3];
pub const TOP_RIGHT: Anchor = [v2(1.0, 1.0); 3];
pub const CENTER: Anchor = [v2(0.5, 0.5); 3];
pub const BOTTOM: Anchor = [v2(0.5, 0.0); 3];
pub const FILL: Anchor = [v2(0.0, 0.0), v2(1.0, 1.0), v2(0.5, 0.5)];
/// The whole width, hanging from the top.
pub const TOP: Anchor = [v2(0.0, 1.0), v2(1.0, 1.0), v2(0.5, 1.0)];

/// What a click does: a closure, or `()` for nothing.
pub trait Click { const ACTIVE: bool = true; fn set(self, b: Button); }
impl Click for () { const ACTIVE: bool = false; fn set(self, _: Button) {} }
impl<F: Fn() + 'static> Click for F { fn set(self, b: Button) { UnityEvent(b.onClick().0).AddListener(unity_action(self)); } }

pub static LOGO: Icon = Icon::new(include_bytes!("../res/uts_logo.png"), 100.0);

// ---------------------------------------------------------------------------------------------- objects and rects

/// A new object below `parent`, with a RectTransform.
pub fn child(parent: GameObject, name: &str) -> GameObject {
    let go = GameObject::named(name);
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    go.add::<RectTransform>();
    go
}
pub fn rect(go: GameObject, a: Anchor) -> RectTransform {
    let mut rt = go.get::<RectTransform>();
    if !rt.alive() { rt = go.add(); }
    rt.set_anchorMin(a[0]);
    rt.set_anchorMax(a[1]);
    rt.set_pivot(a[2]);
    rt
}
/// Anchor, position and size at once.
pub fn place(go: GameObject, a: Anchor, pos: Vector2, size: Vector2) -> RectTransform { let rt = rect(go, a); rt.set_anchoredPosition(pos); rt.set_sizeDelta(size); rt }
pub fn stretch(go: GameObject) -> RectTransform { place(go, FILL, Vector2::ZERO, Vector2::ZERO) }
/// Stretched over the parent with this margin on every side.
pub fn inset(go: GameObject, margin: f32) -> RectTransform { offsets(go, v2(margin, margin), v2(-margin, -margin)) }
/// Stretched over the parent, moved in by these corners.
pub fn offsets(go: GameObject, min: Vector2, max: Vector2) -> RectTransform { let rt = stretch(go); rt.set_offsetMin(min); rt.set_offsetMax(max); rt }
/// An image below `parent` that does not catch clicks. Place it afterwards.
pub fn image(parent: GameObject, name: &str, sprite: Sprite, color: Color) -> Image {
    let i = child(parent, name).add::<Image>();
    i.set_sprite(sprite);
    i.set_color(color);
    i.set_raycastTarget(false);
    i
}
fn sliced(i: Image, border: f32) -> Image { i.set_type(Image_Type::Sliced); if border != 1.0 { i.set_pixelsPerUnitMultiplier(border); } i }
/// Pixels per canvas unit.
pub fn scale(root: GameObject) -> f32 { let c = if root.alive() { root.get::<Canvas>() } else { Canvas::NULL }; if c.alive() && c.scaleFactor() > 0.0 { c.scaleFactor() } else { 1.0 } }

// ---------------------------------------------------------------------------------------------- windows

/// A canvas over everything, kept between scenes. `blocking`: the game's buttons under it stop reacting while it is active.
pub fn canvas(name: &str, order: i32, blocking: bool) -> GameObject {
    let go = GameObject::named(name);
    UObject::DontDestroyOnLoad(go);
    let c = go.add::<Canvas>();
    c.set_renderMode(RenderMode::ScreenSpaceOverlay);
    c.set_sortingOrder(order);
    let s = go.add::<CanvasScaler>();
    s.set_uiScaleMode(CanvasScaler_ScaleMode::ScaleWithScreenSize);
    s.set_referenceResolution(v2(1920.0, 1080.0));
    s.set_matchWidthOrHeight(0.5);
    let r = go.add::<GraphicRaycaster>();
    if blocking { r.set_blockingObjects(GraphicRaycaster_BlockingObjects::All); modal::add(go); }
    go
}
/// The dark layer behind a window.
pub fn backdrop<F: Click>(root: GameObject, click: F) -> GameObject {
    let i = image(root, "Backdrop", solid(), BACKDROP);
    i.set_raycastTarget(true);
    let go = i.gameObject();
    stretch(go);
    if F::ACTIVE { click.set(go.add::<Button>()); }
    go
}
pub fn center_panel(root: GameObject, size: Vector2) -> GameObject { panel(root, size, v2(0.5, 0.5), v2(0.5, 0.5), Vector2::ZERO) }
pub fn panel(parent: GameObject, size: Vector2, anchor: Vector2, pivot: Vector2, pos: Vector2) -> GameObject {
    let go = child(parent, "Panel");
    place(go, [anchor, anchor, pivot], pos, size);
    if ui_game::ready() {
        let aspect = if size.y > 0.0 { size.x / size.y } else { 2.0 };
        let i = go.add::<Image>();
        if (1.55..=2.6).contains(&aspect) { i.set_sprite(ui_game::sprite("IMAGE-PanelBG")); i.set_type(Image_Type::Simple); i.set_color(Color::WHITE); }
        else { i.set_sprite(ui_game::sprite("IMAGE-FieldCube")); sliced(i, 0.8); i.set_color(FRAME); }
        i.set_raycastTarget(true); // a click on the panel does not reach the backdrop
        return go;
    }
    let shadow = rounded(go, SHADOW, RADIUS_PANEL);
    shadow.set_name("Shadow");
    stretch(shadow).set_anchoredPosition(v2(8.0, -10.0));
    let body = rounded(go, BODY, RADIUS_PANEL);
    stretch(body);
    body.get::<Image>().set_raycastTarget(true);
    stretch(ring(go, FRAME, RADIUS_PANEL, FRAME_W as i32));
    go
}
/// The title of a panel; returns the y below it for what follows.
pub fn title(panel: GameObject, text: &str) -> f32 { title_at(panel, text, 16.0, 34.0, TEAL) }
pub fn title_at(panel: GameObject, text: &str, top: f32, size: f32, color: Color) -> f32 {
    let h = size * 1.2 + 14.0;
    let mark = |parent, a: Anchor, pos, ms| { let l = LOGO.get(); if l.alive() { let i = image(parent, "CollectiveMark", l, Color::WHITE); i.set_preserveAspect(true); place(i.gameObject(), a, pos, v2(ms, ms)); } l.alive() };
    if ui_game::ready() {
        let mut x = FRAME_W + 30.0;
        let ms = h - 10.0;
        if mark(panel, [v2(0.0, 1.0), v2(0.0, 1.0), v2(0.0, 0.5)], v2(x, -FRAME_W - top - h / 2.0 + 2.0), ms) { x += ms + 12.0; }
        let t = label(panel, text, size * 1.45, TITLE, [v2(0.0, 1.0), v2(1.0, 1.0), v2(0.0, 1.0)], v2(x, -FRAME_W - top + 4.0), v2(-x - 120.0, h), Align::Left);
        t.set_fontStyle(FontStyles::UpperCase);
        heading(t);
        fit(t, 14.0, size * 1.45);
        let line = ui_game::sprite("IMAGE-TitleDivider");
        let d = if line.alive() { image(panel, "TitleDivider", line, Color::WHITE) } else { image(panel, "TitleDivider", solid(), RULE) };
        place(d.gameObject(), TOP, v2(0.0, -FRAME_W - top - h), v2(-2.0 * (FRAME_W + 26.0), 3.0));
        return -FRAME_W - top - h - 8.0;
    }
    let w = (text.chars().count() as f32 * size * 0.62 + 90.0).clamp(260.0, 760.0);
    let tab = sliced(image(panel, "TitleTab", slant(), color), 1.0).gameObject();
    place(tab, TOP_LEFT, v2(FRAME_W + 18.0, -FRAME_W - top + 6.0), v2(w, h));
    let t = label(tab, text, size * 1.15, TITLE, FILL, Vector2::ZERO, v2(-60.0, 0.0), Align::Left);
    t.set_fontStyle(FontStyles::UpperCase);
    t.rectTransform().set_offsetMin(v2(22.0, 0.0));
    heading(t);
    mark(tab, [v2(1.0, 0.5); 3], v2(-18.0, 0.0), (h - 14.0).max(28.0));
    -FRAME_W - top - h - 4.0
}
pub fn subtitle(panel: GameObject, text: &str, y: f32) -> TextMeshProUGUI { label(panel, text, 15.0, MUTED, TOP, v2(0.0, y), v2(-2.0 * (FRAME_W + 30.0), 30.0), Align::Top) }
pub fn close_button(panel: GameObject, click: impl Click) -> GameObject {
    if ui_game::ready() && ui_game::sprite("BUTTON-ExitStandard").alive() { return ui_game::close(panel, click); }
    let (go, t) = button_at(panel, "X", TOP_RIGHT, v2(-FRAME_W - 10.0, -FRAME_W - 10.0), v2(54.0, 54.0), RED, 40.0, click);
    go.set_name("Close");
    t.set_fontStyle(FontStyles(t.fontStyle().0 | FontStyles::Bold.0));
    go
}

// ---------------------------------------------------------------------------------------------- boxes and rows

/// A plain box, `top_left` from the parent's upper left corner.
pub fn field(parent: GameObject, top_left: Vector2, size: Vector2) -> GameObject { field_in(parent, top_left, size, FIELD, RADIUS_BOX) }
pub fn field_in(parent: GameObject, top_left: Vector2, size: Vector2, color: Color, radius: i32) -> GameObject { let go = plate(parent, color, radius); place(go, TOP_LEFT, top_left, size); go }
/// A box over the whole width of the parent.
pub fn row(parent: GameObject, y: f32, height: f32, inset: f32, color: Color) -> GameObject { let go = plate(parent, color, RADIUS_BOX); place(go, TOP, v2(0.0, y), v2(-2.0 * inset, height)); go }
fn plate(parent: GameObject, color: Color, radius: i32) -> GameObject {
    let light = near(color, FIELD_LIGHT);
    if radius >= 8 && (light || near(color, FIELD)) && ui_game::ready() {
        let s = ui_game::sprite("IMAGE-LabelCube");
        if s.alive() { return sliced(image(parent, "Fill", s, if light { ui_game::hex(0x4A4A4A) } else { ui_game::hex(0x373636) }), 1.6).gameObject(); }
    }
    rounded(parent, color, radius)
}
/// Makes a box react to the mouse.
pub fn clickable(go: GameObject, click: impl Click) { hover(go, RADIUS_BOX, click) }
/// A list that scrolls. Put the rows into `content` and set its height: `content.set_sizeDelta(v2(0.0, height))`.
pub fn scroll_area(parent: GameObject, min: Vector2, max: Vector2) -> (ScrollRect, RectTransform) {
    let view = child(parent, "ScrollView");
    offsets(view, min, max);
    let s = view.add::<ScrollRect>();
    s.set_horizontal(false);
    s.set_vertical(true);
    s.set_movementType(ScrollRect_MovementType::Clamped);
    s.set_scrollSensitivity(35.0);
    s.set_inertia(false);
    let port = image(view, "Viewport", Sprite::NULL, Color::CLEAR);
    port.set_raycastTarget(true);
    let port = port.gameObject();
    let prt = rect(port, [Vector2::ZERO, Vector2::ONE, v2(0.0, 1.0)]);
    prt.set_offsetMin(Vector2::ZERO);
    prt.set_offsetMax(v2(-SCROLLBAR, 0.0));
    port.add::<RectMask2D>();
    let content = place(child(port, "Content"), TOP, Vector2::ZERO, Vector2::ZERO);
    s.set_viewport(prt);
    s.set_content(content);
    s.set_verticalScrollbar(scroll_bar(view));
    s.set_verticalScrollbarVisibility(ScrollRect_ScrollbarVisibility::AutoHide);
    (s, content)
}
fn scroll_bar(view: GameObject) -> UnityEngine_UI_Scrollbar {
    let bar = rounded(view, FIELD, 5);
    bar.set_name("Scrollbar");
    place(bar, [v2(1.0, 0.0), v2(1.0, 1.0), v2(1.0, 1.0)], Vector2::ZERO, v2(SCROLLBAR - 4.0, 0.0));
    let area = child(bar, "SlidingArea");
    stretch(area);
    let handle = rounded(area, FRAME, 5);
    handle.set_name("Handle");
    let rt = handle.get::<RectTransform>();
    rt.set_sizeDelta(Vector2::ZERO);
    let img = handle.get::<Image>();
    img.set_raycastTarget(true);
    let b = bar.add::<UnityEngine_UI_Scrollbar>();
    b.set_direction(Scrollbar_Direction::BottomToTop);
    b.set_handleRect(rt);
    b.set_targetGraphic(img);
    b
}

// ---------------------------------------------------------------------------------------------- buttons

/// A button at the lower middle of `parent`.
pub fn button(parent: GameObject, text: &str, pos: Vector2, size: Vector2, color: Color, click: impl Click) -> GameObject { button_at(parent, text, BOTTOM, pos, size, color, 0.0, click).0 }
/// `font` 0: chosen by the height. Returns the button and its text.
#[allow(clippy::too_many_arguments)]
pub fn button_at(parent: GameObject, text: &str, a: Anchor, pos: Vector2, size: Vector2, color: Color, font: f32, click: impl Click) -> (GameObject, TextMeshProUGUI) {
    let go = child(parent, "Btn");
    place(go, a, pos, size);
    let game = ui_game::ready();
    let (font, tint, pad) = if game {
        let p = image(go, "Fill", Sprite::NULL, color);
        stretch(p.gameObject());
        face(p, color);
        (if font <= 0.0 { (size.y * 0.62).clamp(15.0, 36.0) } else { font }, face_text(color), v2(-18.0, -4.0))
    } else {
        let radius = ((size.y / 2.0).round_ties_even() as i32 - 1).clamp(4, 30);
        let shadow = rounded(go, SHADOW, radius);
        shadow.set_name("Shadow");
        stretch(shadow).set_anchoredPosition(v2(3.0, -5.0));
        stretch(rounded(go, color, radius));
        let edge = ring(go, darker(color), radius, 3);
        edge.set_name("Edge");
        stretch(edge);
        (if font <= 0.0 { (size.y * 0.6).clamp(15.0, 34.0) } else { font }, label_color(color), v2(-14.0, 0.0))
    };
    let t = label(go, text, font, tint, FILL, Vector2::ZERO, pad, Align::Center);
    t.set_fontStyle(FontStyles::UpperCase);
    heading(t);
    fit(t, 11.0, font);
    hover(go, if game { ((size.y * 0.3).round_ties_even() as i32).clamp(6, 18) } else { RADIUS_BUTTON }, click);
    (go, t)
}
/// A switch that is on: the plate of the game's own settings window, green without the pictures of the game.
pub fn on_color() -> Color { if ui_game::ready() { TEAL } else { GREEN } }
/// Another colour for a finished button.
pub fn recolor(button: GameObject, color: Color) {
    if !button.alive() { return; }
    let part = |n: &str| button.transform().Find(n).live().map(|t| t.get::<Image>());
    let mut plated = false;
    if let Some(f) = part("Fill") {
        plated = f.sprite().live().is_some_and(|s| { let n = s.name(); n.is("CTAInactive") || n.is("CTAActive") });
        if plated { face(f, color) } else { f.set_color(color) }
    }
    if let Some(e) = part("Edge") { e.set_color(darker(color)); }
    if let Some(t) = button.get_in_children::<TextMeshProUGUI>(false).live() { t.set_color(if plated { face_text(color) } else { label_color(color) }); }
}
fn near(a: Color, b: Color) -> bool { (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs() < 0.06 }
fn face(i: Image, color: Color) {
    let (teal, bright) = (near(color, TEAL), near(color, TEAL_BRIGHT));
    let s = ui_game::sprite(if teal { "CTAInactive" } else { "CTAActive" });
    i.set_sprite(if s.alive() { s } else { rounded_sprite(12) });
    sliced(i, 0.9);
    i.set_color(if teal || bright { Color::WHITE } else { color });
}
fn face_text(c: Color) -> Color { if near(c, TEAL) || near(c, TEAL_BRIGHT) { ui_game::TAB_TEXT } else { label_color(c) } }
fn darker(c: Color) -> Color { Color::new(c.r * 0.55, c.g * 0.55, c.b * 0.55, c.a) }
/// White, or dark on a bright button.
pub fn label_color(fill: Color) -> Color { if 0.299 * fill.r + 0.587 * fill.g + 0.114 * fill.b < 0.8 { Color::WHITE } else { Color::rgb(0.1, 0.1, 0.1) } }
/// A veil over `target` that lights up under the mouse and takes the click.
pub fn hover(target: GameObject, radius: i32, click: impl Click) {
    let veil = rounded(target, Color::WHITE, radius);
    stretch(veil);
    let i = veil.get::<Image>();
    i.set_raycastTarget(true);
    let b = veil.add::<Button>();
    b.set_targetGraphic(i);
    let mut c = b.colors();
    let none = Color::new(1.0, 1.0, 1.0, 0.0);
    (c.m_NormalColor, c.m_HighlightedColor, c.m_PressedColor, c.m_SelectedColor) = (none, Color::new(1.0, 1.0, 1.0, 0.2), Color::new(0.0, 0.0, 0.0, 0.25), none);
    (c.m_ColorMultiplier, c.m_FadeDuration) = (1.0, 0.06);
    b.set_colors(c);
    i.CrossFadeColor(none, 0.0, true, true);
    click.set(b);
}

// ---------------------------------------------------------------------------------------------- text

/// A text with wrapping. `a`: anchor min, anchor max, pivot.
#[allow(clippy::too_many_arguments)]
pub fn label(parent: GameObject, text: &str, size: f32, color: Color, a: Anchor, pos: Vector2, size_delta: Vector2, align: TextAlignmentOptions) -> TextMeshProUGUI {
    let go = child(parent, "L");
    place(go, a, pos, size_delta);
    let t = go.add::<TextMeshProUGUI>();
    t.set_fontSize(size);
    t.set_color(color);
    t.set_alignment(align);
    t.set_enableWordWrapping(true);
    t.set_raycastTarget(false);
    set_text(t, text);
    t
}
/// A text in a box measured from the upper left corner of `parent`.
pub fn text(parent: GameObject, text: &str, size: f32, color: Color, top_left: Vector2, area: Vector2) -> TextMeshProUGUI { label(parent, text, size, color, TOP_LEFT, top_left, area, Align::TopLeft) }
/// One line that shrinks down to `min` when it is too long.
pub fn fit(t: TextMeshProUGUI, min: f32, max: f32) { t.set_enableWordWrapping(false); t.set_enableAutoSizing(true); t.set_fontSizeMin(min); t.set_fontSizeMax(max); }
/// The font of headings.
pub fn heading(t: TextMeshProUGUI) {
    if !t.alive() { return; }
    t.gameObject().set_name("H");
    if let Some(f) = fonts().1 { if f.HasCharacters(t.text()) { t.set_font(f); t.set_fontStyle(FontStyles(t.fontStyle().0 & !FontStyles::Bold.0)); } }
    t.set_characterSpacing(1.0);
}
static CHECKED: MainCell<RefCell<Option<HashMap<usize, f32>>>> = MainCell::new(RefCell::new(None));
/// Sets the text and the font that has all its letters. Free of charge every frame while the text stays the same.
pub fn set_text(t: TextMeshProUGUI, text: &str) {
    if !t.alive() { return; }
    let now = engine::real_time();
    let same = t.text().is(text);
    {
        let mut c = CHECKED.borrow_mut();
        let c = c.get_or_insert_default();
        if same && c.get(&(t.0 as usize)).is_some_and(|at| now - at < 1.0) { return; }
        if c.len() > 1024 { c.clear(); }
        c.insert(t.0 as usize, now);
    }
    let s = Str::new(text);
    let (body, head) = fonts();
    let has = |f: &TMP_FontAsset| f.HasCharacters(s);
    let font = head.filter(|_| t.gameObject().name().is("H")).filter(has).or_else(|| body.filter(has)).or_else(|| TMP_Settings::defaultFontAsset().live());
    if let Some(f) = font { if !t.font().same(f) { t.set_font(f); } }
    if !same { t.set_text(s); }
}
struct Fonts { body: Held<TMP_FontAsset>, head: Held<TMP_FontAsset>, state: Cell<(f32, bool)> }
static FONTS: MainCell<Fonts> = MainCell::new(Fonts { body: Held::new(TMP_FontAsset::NULL), head: Held::new(TMP_FontAsset::NULL), state: Cell::new((-100.0, false)) });
/// The game's fonts for text (Barlow) and headings (Brook).
pub fn fonts() -> (Option<TMP_FontAsset>, Option<TMP_FontAsset>) {
    let (body, head, (at, logged)) = (FONTS.body.get(), FONTS.head.get(), FONTS.state.get());
    let now = engine::real_time();
    if (body.alive() && head.alive()) || now - at < 3.0 { return (body.live(), head.live()); }
    let (mut body, mut head, mut scores, mut names) = (body, head, (-1, -1), Vec::new());
    for f in find_loaded::<TMP_FontAsset>().iter() {
        let name = f.name().to_string();
        let n = name.to_lowercase();
        names.push(name);
        if ["outline", "italic", "masked"].iter().any(|w| n.contains(w)) { continue; }
        if n.contains("barlow") { let s = if n.contains("bold") { 3 } else { 1 }; if s > scores.0 { scores.0 = s; body = f; } }
        else if n.contains("brook") { let s = if n.contains("sdf") { 2 } else { 1 }; if s > scores.1 { scores.1 = s; head = f; } }
    }
    if !logged && !names.is_empty() { info!("[VanillaUI] fonts: body={}, heading={}; loaded: {}", body.live().map_or("-".into(), |f| f.name().to_string()), head.live().map_or("-".into(), |f| f.name().to_string()), names.join(", ")); }
    // HasCharacters says no as long as nobody has used the font, this one reads its table in
    for f in [body, head] { if f.alive() { f.HasCharacter_Char_Boolean_Boolean('A' as u16, false, false); } }
    FONTS.body.set(body);
    FONTS.head.set(head);
    FONTS.state.set((now, logged || !names.is_empty()));
    (body.live(), head.live())
}

// ---------------------------------------------------------------------------------------------- tiles and drawn sprites

/// The grey plate of the game's round HUD buttons, null before the HUD was there.
pub fn tile_sprite() -> Sprite {
    static S: Kept = Kept::new();
    if let Some(s) = S.get(0) { return s; }
    let Some(h) = super::now::hud() else { return Sprite::NULL };
    let s = h.MapButton().live().and_then(|m| m.transform().Find("Background").live()).and_then(|t| t.get::<SpriteRenderer>().live()).and_then(|r| r.sprite().live());
    match s { Some(s) => S.put(0, s), None => Sprite::NULL }
}
pub fn tile(parent: GameObject, size: f32, glyph: Sprite, color: Color, click: impl Click) -> GameObject {
    let go = child(parent, "Tile");
    place(go, [Vector2::ZERO; 3], Vector2::ZERO, v2(size, size));
    let back = tile_sprite();
    if back.alive() { let i = image(go, "Back", back, Color::WHITE); i.set_preserveAspect(true); stretch(i.gameObject()); }
    else {
        let s = rounded(go, SHADOW, RADIUS_TILE);
        s.set_name("Shadow");
        stretch(s).set_anchoredPosition(v2(0.0, -4.0));
        stretch(rounded(go, Color::rgb(0.76, 0.78, 0.8), RADIUS_TILE));
        inset(rounded(go, Color::rgb(0.4, 0.43, 0.46), RADIUS_TILE - 4), 5.0);
    }
    let i = image(go, "Glyph", glyph, color);
    i.set_preserveAspect(true);
    inset(i.gameObject(), size * 0.22);
    hover(go, RADIUS_TILE, click);
    go
}
/// Sprites made here, by number. They are kept for the whole session.
pub struct Kept(MainCell<RefCell<Vec<(i32, Gc<Sprite>)>>>);
impl Kept {
    pub const fn new() -> Self { Self(MainCell::new(RefCell::new(Vec::new()))) }
    pub fn get(&self, key: i32) -> Option<Sprite> { self.0.borrow().iter().find(|(k, _)| *k == key).and_then(|(_, s)| s.get().live()) }
    pub fn put(&self, key: i32, s: Sprite) -> Sprite { let mut l = self.0.borrow_mut(); l.retain(|(k, _)| *k != key); s.set_hideFlags(HideFlags(s.hideFlags().0 | HideFlags::DontUnloadUnusedAsset.0)); l.push((key, Gc::new(s))); s }
    pub fn or(&self, key: i32, make: impl FnOnce() -> Sprite) -> Sprite { self.get(key).unwrap_or_else(|| self.put(key, make())) }
}
/// Coverage 0..1 of a rounded box at a point.
pub fn round_box(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 { (0.5 - distance(px - (x + w / 2.0), py - (y + h / 2.0), w / 2.0, h / 2.0, r)).clamp(0.0, 1.0) }
fn distance(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 { let (qx, qy) = (x.abs() - (hw - r), y.abs() - (hh - r)); qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r }
/// A white texture with the opacity `alpha(x, y)`, y down like in a drawing.
pub fn paint(w: i32, h: i32, alpha: impl Fn(f32, f32) -> f32) -> Texture2D { paint_colors(w, h, |x, y| Color::WHITE.alpha(alpha(x, y))) }
/// The same in colour.
pub fn paint_colors(w: i32, h: i32, color: impl Fn(f32, f32) -> Color) -> Texture2D {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { for x in 0..w { let c = color(x as f32 + 0.5, h as f32 - (y as f32 + 0.5)); px.extend([c.r, c.g, c.b, c.a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8)); } }
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(w, h, TextureFormat::RGBA32, false);
    t.LoadRawTextureData(bytes(&px));
    t.set_filterMode(FilterMode::Bilinear);
    t.set_wrapMode(TextureWrapMode::Clamp);
    t.Apply_Boolean_Boolean(false, true);
    t.set_hideFlags(HideFlags(t.hideFlags().0 | HideFlags::DontUnloadUnusedAsset.0));
    t
}
/// `border`: how much stays unstretched on the left, below, right, above. Zero for a plain sprite.
pub fn bordered(t: Texture2D, border: Vector4) -> Sprite { Sprite::Create_Texture2D_Rect_Vector2_Single_UInt32_SpriteMeshType_Vector4(t, Rect::new(0.0, 0.0, t.width() as f32, t.height() as f32), v2(0.5, 0.5), 100.0, 0, SpriteMeshType::FullRect, border) }
pub fn draw(w: i32, h: i32, alpha: impl Fn(f32, f32) -> f32) -> Sprite { bordered(paint(w, h, alpha), Vector4::ZERO) }
static DRAWN: Kept = Kept::new();
/// Three lines.
pub fn glyph_menu() -> Sprite { DRAWN.or(0, || draw(64, 64, |x, y| (0..3).map(|i| round_box(x, y, 6.0, 10.0 + i as f32 * 19.0, 52.0, 11.0, 5.0)).fold(0.0, f32::max))) }
/// Arrow into a tray.
pub fn glyph_download() -> Sprite {
    DRAWN.or(1, || draw(64, 64, |x, y| {
        let mut a = round_box(x, y, 8.0, 50.0, 48.0, 9.0, 4.0).max(round_box(x, y, 27.0, 6.0, 10.0, 26.0, 4.0));
        let ty = y - 28.0;
        if (0.0..=16.0).contains(&ty) { a = a.max((16.0 * (1.0 - ty / 16.0) + 1.0 - (x - 32.0).abs() + 0.5).clamp(0.0, 1.0)); }
        a
    }))
}
pub fn circle() -> Sprite { DRAWN.or(2, || draw(96, 96, |x, y| 47.0 - (x - 48.0).hypot(y - 48.0) + 0.5)) }
pub fn solid() -> Sprite { DRAWN.or(3, || draw(1, 1, |_, _| 1.0)) }
/// The plate of a tab: slanted on the right.
pub fn slant() -> Sprite {
    DRAWN.or(4, || {
        let (w, h, lean, r) = (70.0, 48.0, 22.0, 8.0);
        bordered(paint(70, 48, |x, y| {
            let corner = if x < r && y > h - r { (r - (x - r).hypot(y - (h - r)) + 0.5).clamp(0.0, 1.0) } else { 1.0 };
            corner * (w - 1.0 - lean * (1.0 - y / h) - x + 0.5).clamp(0.0, 1.0)
        }), Vector4::new(12.0, 2.0, 30.0, 2.0))
    })
}
static ROUND: Kept = Kept::new();
static RINGS: Kept = Kept::new();
fn frame_sprite(radius: i32, alpha: impl Fn(f32) -> f32) -> Sprite {
    let n = radius * 2 + 4;
    let half = n as f32 / 2.0;
    let b = radius as f32 + 2.0;
    bordered(paint(n, n, |x, y| alpha(distance(x - half, y - half, half, half, radius as f32))), Vector4::new(b, b, b, b))
}
pub fn rounded_sprite(radius: i32) -> Sprite { ROUND.or(radius, || frame_sprite(radius, |d| 0.5 - d)) }
fn ring_sprite(radius: i32, border: i32) -> Sprite { RINGS.or(radius * 100 + border, || frame_sprite(radius, |d| (0.5 - d).clamp(0.0, 1.0) * (d + border as f32 + 0.5).clamp(0.0, 1.0))) }
pub fn rounded(parent: GameObject, color: Color, radius: i32) -> GameObject { sliced(image(parent, if radius <= 1 { "Rule" } else { "Fill" }, rounded_sprite(radius.max(1)), color), 1.0).gameObject() }
pub fn ring(parent: GameObject, color: Color, radius: i32, border: i32) -> GameObject { sliced(image(parent, "Outline", ring_sprite(radius.max(2), border.clamp(1, radius)), color), 1.0).gameObject() }
