//! Parts of the game's own settings window. The sprites are loaded with the lobby; before that the drawn look of `ui` is used.
use super::ui::{self, Click, Kept, CENTER, TOP, TOP_LEFT};
use game::*;
use il2::prelude::*;
use std::sync::LazyLock;
use TextAlignmentOptions as Align;

pub const TAB_TEXT: Color = hex(0x10584B);
pub const TAB_STRIP: Color = hex(0x292929);
pub const LABEL_GREY: Color = hex(0x373636);
pub const DIMMED: Color = Color::new(1.0, 1.0, 1.0, 0.45);
/// Opaque colour from 0xRRGGBB.
pub const fn hex(c: u32) -> Color { Color::rgb((c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0) }

const WANTED: [&str; 15] = ["IMAGE-PanelBG", "IMAGE-SettingsHeader", "IMAGE-TitleDivider", "IMAGE-Subheader", "IMAGE-SettingHeaderBG", "BUTTON-CheckboxInactive", "BUTTON-CheckboxHighlight", "CTAInactive", "CTAActive", "BUTTON-CTAShine", "BUTTON-CTAActiveShine", "BUTTON-ExitStandard", "BUTTON-ExitHover", "IMAGE-LabelCube", "IMAGE-FieldCube"];
static SPRITES: Kept = Kept::new();
/// (last search, number found, logged)
static SEARCH: MainCell<Cell<(f32, usize, bool)>> = MainCell::new(Cell::new((-100.0, 0, false)));

/// A sprite of the settings window by name, null when it is not loaded yet.
pub fn sprite(name: &str) -> Sprite {
    let Some(i) = WANTED.iter().position(|w| *w == name) else { return Sprite::NULL };
    if let Some(s) = SPRITES.get(i as i32) { return s; }
    search();
    SPRITES.get(i as i32).unwrap_or(Sprite::NULL)
}
pub fn ready() -> bool { sprite("IMAGE-PanelBG").alive() && sprite("CTAInactive").alive() }
fn search() {
    let (at, found, logged) = SEARCH.get();
    let now = engine::real_time();
    if found >= WANTED.len() || now - at < 2.0 { return; }
    let mut found = 0;
    for s in find_loaded::<Sprite>().iter() {
        let name = s.name();
        let Some(i) = WANTED.iter().position(|w| name.is(w)) else { continue };
        if SPRITES.get(i as i32).is_some() { continue; }
        if let Some(t) = s.texture().live() { t.set_hideFlags(HideFlags(t.hideFlags().0 | HideFlags::DontUnloadUnusedAsset.0)); }
        SPRITES.put(i as i32, s);
    }
    for i in 0..WANTED.len() { found += SPRITES.get(i as i32).is_some() as usize; }
    if !logged && found > 0 { info!("[GameUI] {found}/{} menu sprites found.", WANTED.len()); }
    SEARCH.set((now, found, logged || found >= WANTED.len()));
}
patch! { WARM = LobbyBehaviour::M_Start, (this: LobbyBehaviour); postfix { SEARCH.set((-100.0, SEARCH.get().1, SEARCH.get().2)); search(); } }

pub const BROOK: &str = "Brook SDF";
pub const BARLOW_BLACK: &str = "Barlow-Black SDF";
pub const BARLOW_SEMI: &str = "Barlow-SemiBold SDF";
pub const BARLOW_ITALIC: &str = "Barlow-Italic SDF";
struct Fonts { list: Vec<(String, Gc<TMP_FontAsset>)>, at: f32 }
static FONTS: MainCell<RefCell<Fonts>> = MainCell::new(RefCell::new(Fonts { list: Vec::new(), at: -100.0 }));
pub fn font(name: &str) -> Option<TMP_FontAsset> {
    let mut f = FONTS.borrow_mut();
    let get = |f: &Fonts| f.list.iter().find(|(n, _)| n == name).and_then(|(_, a)| a.get().live());
    if let Some(a) = get(&f) { return Some(a); }
    let now = engine::real_time();
    if now - f.at < 2.0 { return None; }
    f.at = now;
    f.list.clear();
    for a in find_loaded::<TMP_FontAsset>().iter() { f.list.push((a.name().to_string(), Gc::new(a))); }
    get(&f)
}
/// One line of text in one of the game's fonts.
pub fn text(parent: GameObject, text: &str, font: &str, size: f32, color: Color, align: TextAlignmentOptions) -> TextMeshProUGUI {
    let t = ui::child(parent, "T").add::<TextMeshProUGUI>();
    t.set_fontSize(size);
    t.set_color(color);
    t.set_alignment(align);
    t.set_enableWordWrapping(false);
    t.set_overflowMode(TextOverflowModes::Ellipsis);
    t.set_raycastTarget(false);
    set_text(t, text, font);
    t
}
pub fn set_text(t: TextMeshProUGUI, text: &str, name: &str) {
    if !t.alive() { return; }
    static TAG: LazyLock<kit::Regex> = LazyLock::new(|| kit::Regex::new("<[^>]*>").unwrap());
    match font(name) {
        Some(f) if f.HasCharacters(&*TAG.replace_all(text, "")) => { if !t.font().same(f) { t.set_font(f); } t.set_text(text); }
        _ => ui::set_text(t, text),
    }
}
fn upper(t: TextMeshProUGUI) -> TextMeshProUGUI { t.set_fontStyle(FontStyles::UpperCase); t }
fn auto(t: TextMeshProUGUI, min: f32, max: f32) { t.set_enableAutoSizing(true); t.set_fontSizeMin(min); t.set_fontSizeMax(max); }
/// `ppu` 0: a plain image, else a stretched frame with this scale.
fn part(parent: GameObject, name: &str, sprite_name: &str, ppu: f32) -> Image {
    let s = sprite(sprite_name);
    let i = ui::image(parent, name, if s.alive() { s } else { ui::rounded_sprite(10) }, if s.alive() { Color::WHITE } else { Color::rgb(0.3, 0.3, 0.3) });
    i.set_type(if ppu > 0.0 || !s.alive() { Image_Type::Sliced } else { Image_Type::Simple });
    if ppu > 0.0 && s.alive() { i.set_pixelsPerUnitMultiplier(ppu); }
    i
}

/// A window like the settings: background, heading, line, X.
pub fn window(root: GameObject, size: Vector2, title: &str, on_close: impl Click) -> GameObject {
    let win = ui::child(root, "GameWindow");
    ui::place(win, CENTER, Vector2::ZERO, size);
    let bg = part(win, "Background", "IMAGE-PanelBG", 0.0);
    ui::stretch(bg.gameObject());
    bg.set_raycastTarget(true); // a click on the window does not reach the backdrop behind it
    if !sprite("IMAGE-PanelBG").alive() { bg.set_color(ui::BODY); ui::stretch(ui::ring(win, ui::FRAME, ui::RADIUS_PANEL, 5)); }
    let head = part(win, "HeaderArt", "IMAGE-SettingsHeader", 0.0);
    head.set_preserveAspect(true);
    ui::place(head.gameObject(), ui::TOP_RIGHT, v2(-size.x * 0.05, -6.0), v2(112.0 * 796.0 / 240.0, 112.0));
    let t = upper(text(win, title, BROOK, 64.0, Color::WHITE, Align::Left));
    ui::place(t.gameObject(), TOP_LEFT, v2(54.0, -26.0), v2(size.x * 0.55, 76.0));
    let line = part(win, "Divider", "IMAGE-TitleDivider", 0.0);
    ui::place(line.gameObject(), [v2(0.5, 1.0); 3], v2(-size.x * 0.02, -108.0), v2(size.x * 0.92, 3.0));
    close(win, on_close);
    win
}
pub fn close(window: GameObject, click: impl Click) -> GameObject {
    let i = part(window, "Close", "BUTTON-ExitStandard", 0.0);
    i.set_preserveAspect(true);
    i.set_raycastTarget(true);
    let go = i.gameObject();
    ui::place(go, [v2(1.0, 1.0), v2(1.0, 1.0), v2(0.5, 0.5)], v2(-6.0, -6.0), v2(78.0, 78.0));
    let b = go.add::<Button>();
    b.set_targetGraphic(i);
    let hover = sprite("BUTTON-ExitHover");
    if hover.alive() { b.set_transition(Selectable_Transition::SpriteSwap); b.set_sprite_state(hover, hover, Sprite::NULL, Sprite::NULL); }
    if !sprite("BUTTON-ExitStandard").alive() { ui::stretch(text(go, "X", BARLOW_BLACK, 40.0, Color::WHITE, Align::Center).gameObject()); }
    click.set(b);
    go
}
pub fn tab_strip(window: GameObject, y: f32, height: f32) -> GameObject { let go = ui::image(window, "TabStrip", ui::solid(), TAB_STRIP).gameObject(); ui::place(go, TOP, v2(-6.0, y), v2(-104.0, height)); go }
#[allow(clippy::too_many_arguments)]
pub fn tab(parent: GameObject, label: &str, top_left: Vector2, size: Vector2, selected: bool, font_size: f32, click: impl Click) -> GameObject {
    let i = part(parent, "Tab", if selected { "CTAActive" } else { "CTAInactive" }, 0.9);
    let go = i.gameObject();
    ui::place(go, TOP_LEFT, top_left, size);
    i.set_raycastTarget(true);
    let t = upper(text(go, label, BROOK, font_size, TAB_TEXT, Align::Center));
    auto(t, 12.0, font_size);
    ui::offsets(t.gameObject(), v2(12.0, 2.0), v2(-12.0, -4.0));
    let b = go.add::<Button>();
    b.set_targetGraphic(i);
    let active = sprite("CTAActive");
    if !selected && active.alive() { b.set_transition(Selectable_Transition::SpriteSwap); b.set_sprite_state(active, active, Sprite::NULL, Sprite::NULL); } else { b.set_transition(Selectable_Transition::None); }
    click.set(b);
    go
}
/// A heading over a group of rows with a line behind it. The game uses 360 for `bar`.
pub fn section(parent: GameObject, label: &str, top_left: Vector2, width: f32, bar: f32) -> GameObject {
    let go = ui::child(parent, "Section");
    ui::place(go, TOP_LEFT, top_left, v2(width, 44.0));
    let left = [v2(0.0, 0.5); 3];
    let b = part(go, "Bar", "IMAGE-Subheader", 1.6).gameObject();
    ui::place(b, left, Vector2::ZERO, v2(bar, 40.0));
    let t = upper(text(b, label, BARLOW_ITALIC, 24.0, Color::WHITE, Align::Left));
    ui::offsets(t.gameObject(), v2(18.0, 0.0), v2(-30.0, 0.0));
    ui::place(part(go, "Divider", "IMAGE-TitleDivider", 0.0).gameObject(), left, v2(bar + 6.0, 0.0), v2(width - bar - 6.0, 3.0));
    go
}
/// The name of a setting on its grey plate.
pub fn label(parent: GameObject, s: &str, top_left: Vector2, size: Vector2, color: Color, align: TextAlignmentOptions, font_size: f32) -> TextMeshProUGUI { plated(parent, "Label", "IMAGE-SettingHeaderBG", 1.4, s, BARLOW_SEMI, top_left, size, color, align, font_size, (12.0, 16.0)) }
/// The value of a setting in its frame.
pub fn value(parent: GameObject, s: &str, top_left: Vector2, size: Vector2, color: Color, font_size: f32) -> TextMeshProUGUI { plated(parent, "Value", "BUTTON-CheckboxInactive", 2.2, s, BARLOW_BLACK, top_left, size, color, Align::Center, font_size, (11.0, 8.0)) }
#[allow(clippy::too_many_arguments)]
fn plated(parent: GameObject, name: &str, sprite: &str, ppu: f32, s: &str, font: &str, top_left: Vector2, size: Vector2, color: Color, align: TextAlignmentOptions, font_size: f32, (min, side): (f32, f32)) -> TextMeshProUGUI {
    let go = part(parent, name, sprite, ppu).gameObject();
    ui::place(go, TOP_LEFT, top_left, size);
    let t = text(go, s, font, font_size, color, align);
    auto(t, min, font_size);
    ui::offsets(t.gameObject(), v2(side, 2.0), v2(-side, -2.0));
    t
}
/// Small print with wrapping. The game's grey: `Color::rgb(0.8, 0.8, 0.8)`.
pub fn note(parent: GameObject, s: &str, top_left: Vector2, size: Vector2, font_size: f32, color: Color) -> TextMeshProUGUI {
    let t = text(parent, s, BARLOW_SEMI, font_size, color, Align::TopLeft);
    t.set_enableWordWrapping(true);
    t.set_overflowMode(TextOverflowModes::Truncate);
    ui::place(t.gameObject(), TOP_LEFT, top_left, size);
    t
}
