//! The role guide: a "?" below the buttons in the corner opens a window with every role that is possible in this game, its explanation, and a small
//! scene of what it does. With a search field, in the language of the game or any other.
use crate::book::{self, Entry, Team};
use crate::stage;
use uc_base::prelude::*;

pub const ACCENT: Color = Color::rgb(1.0, 0.82, 0.35);
const CARD: Color = Color::rgb(0.17, 0.17, 0.17);
const HOVER: Color = Color::rgb(0.27, 0.27, 0.27);
const FRAME: Color = Color::rgb(0.71, 0.71, 0.71);
const W: f32 = 8.6;
const H: f32 = 4.9;
const HEAD: f32 = 0.52;
const ROW: f32 = 0.335;
const TOP: f32 = H / 2.0;
const BACK: i32 = 500;
const MID: i32 = 501;
const TEXT: i32 = 502;
const fn white(a: f32) -> Color { Color::new(1.0, 1.0, 1.0, a) }

#[derive(Clone, Copy, PartialEq)]
enum Act { Language, Speak(&'static str), Close, Clear, Search, Page, Pick(usize) }
#[derive(Clone)]
struct Hit { at: Vector2, size: Vector2, act: Act, plate: Option<Gc<SpriteRenderer>> }
/// What stands in the window. Gone with it.
struct Open { root: Gc<GameObject>, list: Option<Gc<GameObject>>, title: Gc<TextMeshPro>, team: Gc<TextMeshPro>, body: Gc<TextMeshPro>, pager: Gc<TextMeshPro>, search: Gc<TextMeshPro>, hits: Vec<Hit>, rows: Vec<Entry> }
struct State {
    open: RefCell<Option<Open>>, button: Held<GameObject>, camera: Held<Camera>,
    /// Other language than that of the game, until the game ends
    language: Cell<Option<&'static str>>, languages: Cell<bool>,
    query: RefCell<String>, typing: Cell<bool>, scroll: Cell<(i32, i32)>, page: Cell<(i32, i32)>, picked: RefCell<Option<String>>,
}
static S: MainCell<State> = MainCell::new(State {
    open: RefCell::new(None), button: Held::new(GameObject::NULL), camera: Held::new(Camera::NULL), language: Cell::new(None), languages: Cell::new(false),
    query: RefCell::new(String::new()), typing: Cell::new(false), scroll: Cell::new((0, 0)), page: Cell::new((1, 1)), picked: RefCell::new(None),
});
fn panel() -> Option<GameObject> { S.open.borrow().as_ref().and_then(|o| o.root.get().live()) }
fn typing() -> bool { S.typing.get() && panel().is_some() }
uc_base::provide! { typing = typing; }
patch! { MOVE = PlayerControl::M_CanMove, (this: PlayerControl) -> (result: bool); while { S.typing.get() } postfix { if result && typing() && now::me().is_some_and(|m| m.same(this)) { result = false; } } }

fn base_language() -> &'static str { let c = loc::code(); book::codes().find(|k| *k == c).unwrap_or("en") }
fn language() -> &'static str { S.language.get().unwrap_or_else(base_language) }
fn t(key: &str) -> String { book::readable(&loc::tr_in(language(), key)) }

// ---- pieces

pub fn text(parent: Transform, s: &str, size: f32, color: Color, align: TextAlignmentOptions, order: i32) -> TextMeshPro {
    let Some(hud) = now::hud() else { return TextMeshPro::NULL };
    let t = instantiate(hud.KillButton().cooldownTimerText(), parent);
    book::use_font(t.font());
    t.gameObject().SetActive(true);
    t.transform().set_localScale(Vector3::ONE);
    t.transform().set_localPosition(Vector3::ZERO);
    let r = t.rectTransform();
    r.set_pivot(v2(0.5, 0.5));
    r.set_sizeDelta(Vector2::ZERO);
    t.set_margin(Vector4::ZERO);
    t.set_overflowMode(TextOverflowModes::Overflow);
    t.set_text(s);
    t.set_enableAutoSizing(false);
    t.set_fontSize(size);
    t.set_enableWordWrapping(false);
    t.set_alignment(align);
    t.set_color(color);
    if let Some(m) = t.get::<MeshRenderer>().live() { m.set_sortingOrder(order); }
    t
}
fn put(parent: GameObject, s: &str, size: f32, color: Color, align: TextAlignmentOptions, x: f32, y: f32) -> TextMeshPro { let t = text(parent.transform(), s, size, color, align, TEXT); t.transform().set_localPosition(v3(x, y, -0.1)); t }
/// On the layer of its parent: the camera of the display draws only that one.
pub fn child(parent: GameObject, name: &str) -> GameObject {
    let go = GameObject::named(name);
    go.set_layer(parent.layer());
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    go
}
pub fn sprite(parent: GameObject, name: &str, s: Sprite, at: Vector3, color: Color, order: i32) -> SpriteRenderer {
    let go = child(parent, name);
    go.transform().set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(s);
    r.set_color(color);
    r.set_sortingOrder(order);
    r
}
pub fn rect(parent: GameObject, name: &str, at: Vector3, size: Vector2, color: Color, order: i32) -> SpriteRenderer { let r = sprite(parent, name, solid(), at, color, order); r.transform().set_localScale(v3(size.x, size.y, 1.0)); r }
/// One white point, one unit large.
fn solid() -> Sprite { static ONE: ui::Kept = ui::Kept::new(); ONE.or(0, || Sprite::Create_Texture2D_Rect_Vector2_Single(ui::paint(1, 1, |_, _| 1.0), Rect::new(0.0, 0.0, 1.0, 1.0), v2(0.5, 0.5), 1.0)) }
fn rounded(parent: GameObject, x: f32, y: f32, z: f32, size: Vector2, color: Color, radius: i32, order: i32) -> SpriteRenderer {
    // With a middle, unlike the picture for the Unity interface: a sprite leaves out a middle without size
    static ROUND: ui::Kept = ui::Kept::new();
    let s = ROUND.or(radius, || {
        let (n, b) = (2 * radius + 8, radius as f32 + 2.0);
        ui::bordered(ui::paint(n, n, |x, y| ui::round_box(x, y, 0.0, 0.0, n as f32, n as f32, radius as f32)), Vector4::new(b, b, b, b))
    });
    let r = sprite(parent, "UCHelpRound", s, v3(x, y, z), color, order);
    r.set_drawMode(SpriteDrawMode::Sliced);
    r.set_size(size);
    r
}
fn window(parent: GameObject, x: f32, y: f32, size: Vector2, order: i32) {
    if let Some(s) = ui_game::sprite("IMAGE-PanelBG").live().filter(|_| ui_game::ready()) {
        let r = sprite(parent, "UCHelpWindow", s, v3(x, y, 0.02), Color::WHITE, order);
        let e = s.bounds().extents;
        return r.transform().set_localScale(v3(size.x / (2.0 * e.x), size.y / (2.0 * e.y), 1.0));
    }
    rounded(parent, x, y - 0.06, 0.03, size, Color::BLACK.alpha(0.45), 18, order);
    rounded(parent, x, y, 0.02, size, FRAME, 18, order);
    rounded(parent, x, y, 0.01, size - v2(0.1, 0.1), Color::rgb(0.07, 0.07, 0.07), 11, order);
}
/// Bright enough for the dark window.
fn bright(c: Color) -> Color {
    let top = c.r.max(c.g).max(c.b);
    let c = if top <= 0.0 { Color::rgb(0.65, 0.65, 0.65) } else if top < 0.65 { let k = 0.65 / top; Color::rgb(c.r * k, c.g * k, c.b * k) } else { c };
    let luma = 0.299 * c.r + 0.587 * c.g + 0.114 * c.b;
    (if luma < 0.4 { c.lerp(Color::WHITE, (0.4 - luma) / (1.0 - luma)) } else { c }).alpha(1.0)
}

// ---- the window

fn camera(layer: i32) -> Option<Camera> {
    let sees = |c: &Camera| c.alive() && c.isActiveAndEnabled() && c.cullingMask() & (1 << layer) != 0;
    if let Some(c) = S.camera.get().live().filter(sees) { return Some(c); }
    let (all, main) = (Camera::allCameras(), Camera::main());
    let c = all.iter().filter(sees).find(|c| c.gameObject().name().is("UI Camera")).or_else(|| all.iter().filter(sees).find(|c| !c.same(main))).or(main.live())?;
    S.camera.set(c);
    Some(c)
}
/// Same size on every screen, in the middle of it.
fn fit(go: GameObject) {
    let Some(cam) = camera(go.layer()) else { return };
    let (a, b) = (cam.ScreenToWorldPoint(v3(0.0, 0.0, 10.0)), cam.ScreenToWorldPoint(v3(Screen::width() as f32, Screen::height() as f32, 10.0)));
    let (w, h) = ((b.x - a.x).abs(), (b.y - a.y).abs());
    if w < 0.01 || h < 0.01 { return; }
    let t = go.transform();
    let up = t.parent().live().map_or(1.0, |p| p.lossyScale().x);
    t.set_localScale(Vector3::ONE * ((h / 6.0).min(w * 0.98 / W) / if up < 0.0001 { 1.0 } else { up }));
    t.set_position(v3((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, t.position().z));
}
fn close() {
    if let Some(p) = panel() { UObject::Destroy(p); }
    forget();
    S.query.borrow_mut().clear();
    S.scroll.set((0, 0));
}
fn forget() { S.open.take(); S.typing.set(false); S.languages.set(false); S.picked.take(); S.page.set((1, 1)); stage::clear(); }
fn open(languages: bool) {
    let Some(hud) = now::hud() else { return };
    let picked = S.picked.borrow().clone();
    let query = S.query.borrow().clone();
    close();
    if picked.is_some() { *S.query.borrow_mut() = query; }
    S.languages.set(languages);
    let root = GameObject::named("UCHelpPanel");
    root.set_layer(hud.gameObject().layer());
    root.transform().SetParent_Transform_Boolean(hud.transform(), false);
    root.transform().set_localPosition(v3(0.0, 0.0, -30.0));
    fit(root);
    modal::add_click_only(root);
    use TextAlignmentOptions as A;
    let mut hits = Vec::new();
    let mut hit = |x, y, w, h, act| hits.push(Hit { at: v2(x, y), size: v2(w, h), act, plate: None });
    window(root, 0.0, 0.0, v2(W, H), BACK);
    rounded(root, 0.0, TOP - HEAD - 0.02, -0.03, v2(W - 0.9, 0.02), FRAME, 1, MID);
    let head = TOP - HEAD / 2.0 - 0.04;
    let title = put(root, &t("uc.helpui.title").to_uppercase(), 1.45, Color::WHITE, A::Left, -W / 2.0 + 0.3, head);
    match ui_game::font(ui_game::BROOK).filter(|_| ui_game::ready()) { Some(f) => { title.set_font(f); title.set_fontSize(1.9); } None => { title.set_fontStyle(FontStyles::Bold); title.set_characterSpacing(4.0); } }
    let (base, now_in) = (base_language(), language());
    let label = if base == "en" { format!("{} {}", book::language(now_in), if languages { "^" } else { "v" }) }
        else if now_in == "en" { format!("EN <color=#777777>| {}</color>", book::language(base)) } else { format!("<color=#777777>EN |</color> {}", book::language(base)) };
    put(root, &book::readable(&label), 1.15, ACCENT, A::Right, W / 2.0 - 0.6, head);
    hit(W / 2.0 - 1.6, head, 2.0, 0.45, Act::Language);
    let x = W / 2.0 - 0.4;
    match ui_game::sprite("BUTTON-ExitStandard").live().filter(|_| ui_game::ready()) {
        Some(s) => sprite(root, "UCHelpClose", s, v3(x, head, -0.06), Color::WHITE, TEXT).transform().set_localScale(Vector3::ONE * (0.46 / (2.0 * s.bounds().extents.y).max(0.01))),
        None => { rounded(root, x, head, -0.04, v2(0.44, 0.34), ui::RED, 17, MID); put(root, "X", 1.3, Color::WHITE, A::Center, x, head).set_fontStyle(FontStyles::Bold); }
    }
    hit(x, head, 0.45, 0.45, Act::Close);
    let (wide, y) = (3.6, TOP - HEAD - 0.30);
    let x = -W / 2.0 + 0.25 + wide / 2.0;
    rounded(root, x, y, -0.02, v2(wide, 0.34), CARD, 7, MID);
    let search = put(root, "", 1.05, white(0.9), A::Left, x - wide / 2.0 + 0.12, y);
    put(root, "x", 1.2, white(0.5), A::Center, x + wide / 2.0 - 0.16, y);
    hit(x + wide / 2.0 - 0.16, y, 0.3, 0.34, Act::Clear);
    hit(x, y, wide, 0.34, Act::Search);
    // the card on the right: name, team, text in pages, below it the scene
    let (cw, ch) = (4.15, 3.7);
    let (cx, cy) = (W / 2.0 - cw / 2.0 - 0.3, TOP - HEAD - 0.30 - ch / 2.0);
    rounded(root, cx, cy, -0.02, v2(cw, ch), CARD, 9, MID);
    let (left, top) = (cx - cw / 2.0 + 0.22, cy + ch / 2.0);
    let title = put(root, &t("uc.helpui.pick_role"), 1.7, Color::WHITE, A::Left, left, top - 0.34);
    let team = put(root, "", 1.05, white(0.65), A::Left, left, top - 0.74);
    let y = top - 1.08 - BODY.y / 2.0;
    let body = put(root, &t("uc.helpui.click_hint"), 1.1, white(0.88), A::TopLeft, cx, y);
    body.set_enableWordWrapping(true);
    body.set_overflowMode(TextOverflowModes::Page);
    body.rectTransform().set_sizeDelta(BODY);
    let pager = put(root, "", 1.05, ACCENT, A::Right, cx + cw / 2.0 - 0.22, top - 0.74);
    hit(cx, y + 0.17, cw, BODY.y + 0.34, Act::Page);
    let (upper, lower) = (top - 1.14 - BODY.y, cy - ch / 2.0 + 0.10);
    stage::place(root, v3(cx, (upper + lower) / 2.0, -0.05), v2(cw - 0.3, upper - lower));
    put(root, &t("uc.helpui.footer"), 0.95, white(0.45), A::Left, -W / 2.0 + 0.25, -TOP + 0.32);
    if languages { hits.splice(0..0, choose_language(root)); }
    *S.open.borrow_mut() = Some(Open {
        root: Gc::new(root), list: None, title: Gc::new(title), team: Gc::new(team), body: Gc::new(body), pager: Gc::new(pager), search: Gc::new(search), hits, rows: Vec::new(),
    });
    list();
    if let Some(p) = picked { pick(&p); }
}
const BODY: Vector2 = v2(3.7, 1.6);
/// Left edge of the card: right of it the wheel turns the pages.
const CARD_LEFT: f32 = W / 2.0 - 4.15 - 0.3;
fn choose_language(root: GameObject) -> Vec<Hit> {
    let (cw, ch, rows) = (1.55, 0.3, 9);
    let (w, h) = (3.0 * cw + 0.2, rows as f32 * ch + 0.2);
    let (cx, cy) = (W / 2.0 - w / 2.0 - 0.35, TOP - HEAD - h / 2.0 - 0.12);
    let drop = child(root, "UCHelpLangDrop");
    drop.transform().set_localPosition(v3(0.0, 0.0, -0.5));
    window(drop, cx, cy, v2(w, h), 520);
    book::codes().enumerate().map(|(i, code)| {
        let at = v2(cx + ((i % 3) as f32 - 1.0) * cw, cy + ((rows - 1) as f32 / 2.0 - (i / 3) as f32) * ch);
        let c = text(drop.transform(), &book::readable(book::LANGUAGES[i]), 0.95, if language() == code { ACCENT } else { white(0.92) }, TextAlignmentOptions::Center, 522);
        c.transform().set_localPosition(v3(at.x, at.y, -0.05));
        Hit { at, size: v2(cw, ch), act: Act::Speak(code), plate: None }
    }).collect()
}

/// Everything that fits the search, in two columns. First what has it in its name, then what has it in its text.
fn list() {
    let Some(root) = panel() else { return };
    let q = S.query.borrow().trim().to_lowercase();
    let rows = book::entries();
    let fits = |e: &&Entry, name: bool| { let n = q.is_empty() || e.name.to_lowercase().contains(&q); if name { n } else { !n && q.chars().count() >= 3 && t(&e.key).to_lowercase().contains(&q) } };
    let column = |left: bool| {
        let mut l: Vec<(Option<usize>, Team)> = Vec::new();
        for (i, e) in rows.iter().enumerate().filter(|(_, e)| e.team.left() == left && fits(e, true)) { if l.last().is_none_or(|x| x.1 != e.team) { l.push((None, e.team)); } l.push((Some(i), e.team)); }
        for (n, (i, e)) in rows.iter().enumerate().filter(|(_, e)| e.team.left() == left && fits(e, false)).enumerate() { if n == 0 { l.push((None, Team::InText)); } l.push((Some(i), e.team)); }
        l
    };
    let columns = [column(true), column(false)];
    let (top, bottom, x) = (TOP - HEAD - 0.72, -TOP + 0.42, -W / 2.0 + 0.35);
    let (visible, wide) = (((top - bottom) / ROW) as i32 + 1, 1.8);
    let most = (columns[0].len().max(columns[1].len()) as i32 - visible).max(0);
    let from = S.scroll.get().0.clamp(0, most);
    S.scroll.set((from, most));
    let go = child(root, "UCHelpList");
    let mut hits = Vec::new();
    for (lines, x) in columns.iter().zip([x, x + 1.95]) {
        for (n, (i, team)) in lines.iter().skip(from as usize).take(visible as usize).enumerate() {
            let y = top - n as f32 * ROW;
            let Some(i) = i else {
                let c = team.color();
                put(go, &t(&team.header()), 1.0, c.alpha(0.8), TextAlignmentOptions::Left, x, y);
                rect(go, "UCHelpRect", v3(x + wide / 2.0 - 0.1, y - 0.15, -0.05), v2(wide - 0.2, 0.018), c.alpha(0.35), MID);
                continue;
            };
            let at = v2(x + wide / 2.0 - 0.1, y);
            let plate = rounded(go, at.x, y, -0.05, v2(wide, ROW * 0.9), CARD, 5, MID);
            put(go, &rows[*i].name, 1.35, bright(rows[*i].color), TextAlignmentOptions::Left, x + 0.12, y);
            hits.push(Hit { at, size: v2(wide, ROW * 0.95), act: Act::Pick(*i), plate: Some(Gc::new(plate)) });
        }
    }
    if columns.iter().all(Vec::is_empty) { put(go, &t(if q.is_empty() { "uc.helpui.none_enabled" } else { "uc.helpui.no_matches" }), 1.25, white(0.7), TextAlignmentOptions::Left, x, top); }
    if most > 0 {
        let (x, high, mid) = (x + 1.95 + wide + 0.14, top - bottom, (top + bottom) / 2.0);
        rounded(go, x, mid, -0.05, v2(0.04, high), CARD, 2, MID);
        let thumb = (high * visible as f32 / (most + visible) as f32).max(0.15);
        rounded(go, x, mid + (high - thumb) / 2.0 - from as f32 / most as f32 * (high - thumb), -0.06, v2(0.05, thumb), FRAME, 2, MID);
    }
    let mut o = S.open.borrow_mut();
    let Some(o) = o.as_mut() else { return };
    let old = o.list.replace(Gc::new(go));
    o.hits.retain(|h| h.plate.is_none());
    o.hits.append(&mut hits);
    o.rows = rows;
    if let Some(old) = old.and_then(|g| g.get().live()) { UObject::Destroy(old); }
}
fn pick(key: &str) -> bool {
    let Some((e, title, team, body)) = S.open.borrow().as_ref().and_then(|o| Some((o.rows.iter().find(|e| e.key == key)?.clone(), o.title.get(), o.team.get(), o.body.get()))) else { return false };
    title.set_text(&e.name);
    title.set_color(bright(e.color));
    team.set_text(t(&e.team.line()));
    team.set_color(e.team.color());
    let s = t(&e.key);
    body.set_fontSize(1.1);
    if body.GetPreferredValues_String_Single_Single(&s, BODY.x, 0.0).y > BODY.y { body.set_fontSize(1.0); }
    body.set_text(&s);
    body.set_pageToDisplay(1);
    body.ForceMeshUpdate(false, false);
    S.page.set((1, body.textInfo().pageCount().max(1)));
    turn(0);
    *S.picked.borrow_mut() = Some(e.key.clone());
    stage::show(&e);
    true
}
fn turn(by: i32) {
    let Some((body, pager)) = S.open.borrow().as_ref().map(|o| (o.body.get(), o.pager.get())) else { return };
    let (at, of) = S.page.get();
    let at = (at + by).clamp(1, of);
    S.page.set((at, of));
    body.set_pageToDisplay(at);
    pager.set_text(if of < 2 { String::new() } else { format!("{at}/{of} {}", if at < of { "v" } else { "^" }) });
}
fn act(a: Act) {
    match a {
        Act::Language if base_language() == "en" => open(!S.languages.get()),
        Act::Language => { S.language.set(if language() == "en" { None } else { Some("en") }); open(false); }
        Act::Speak(c) => { S.language.set(Some(c).filter(|c| *c != base_language())); open(false); }
        Act::Close => close(),
        Act::Clear => { S.query.borrow_mut().clear(); S.typing.set(true); S.scroll.set((0, S.scroll.get().1)); list(); }
        Act::Search => S.typing.set(true),
        Act::Page => { let (at, of) = S.page.get(); turn(if at < of { 1 } else { 1 - of }); }
        Act::Pick(i) => { let key = S.open.borrow().as_ref().and_then(|o| o.rows.get(i).map(|e| e.key.clone())); if let Some(k) = key { pick(&k); } }
    }
}
fn toggle() { if panel().is_some() { close() } else { open(false); if let Some(k) = book::own() { pick(&k); } } }

// ---- the button and what the player does

patch! { BUILD = HudManager::M_Start, (this: HudManager); postfix @LOW {
    forget();
    let b = GameObject::named("UCHelpButton");
    b.set_layer(this.gameObject().layer());
    b.transform().SetParent_Transform_Boolean(this.transform(), false);
    b.transform().set_localPosition(v3(0.0, 0.0, -10.0));
    let tile = ui::tile_sprite().live();
    let (s, c, k) = match tile { Some(s) => (s, Color::WHITE, 0.36), None => (fx::ring(), ACCENT.alpha(0.75), 0.5) };
    sprite(b, "ring", s, Vector3::ZERO, c, BACK).transform().set_localScale(Vector3::ONE * k);
    let q = text(b.transform(), "?", 3.0, if tile.is_some() { Color::rgb(0.9, 0.92, 0.94) } else { white(0.9) }, TextAlignmentOptions::Center, TEXT);
    if q.alive() { q.set_fontStyle(FontStyles::Bold); q.transform().set_localPosition(v3(0.0, 0.0, -0.1)); }
    S.button.set(b);
} }
fn visible(hud: HudManager) -> bool {
    let on = |b: ActionButton| b.alive() && b.isActiveAndEnabled();
    (on(hud.UseButton().up()) || on(hud.PetButton().up())) && !now::meeting() && !now::exile()
}
// Below the chat, or below the settings without one.
every_frame! { FOLLOW @2; while { now::hud().is_some() } {
    let (Some(hud), Some(b)) = (now::hud(), S.button.get().live()) else { return };
    let (seen, open) = (visible(hud), panel().is_some());
    if engine::active_self(b) != (seen && !open) { b.SetActive(seen && !open); }
    if !seen { if open { close(); } return; }
    if open { return; }
    let chat = hud.Chat().live().and_then(|c| c.chatButton().live()).map(|c| c.gameObject()).filter(|g| g.activeInHierarchy());
    let Some(over) = chat.or_else(|| hud.SettingsButton().live().filter(|g| g.activeInHierarchy())) else { return };
    let (p, is) = (over.transform().position(), b.transform().position());
    if (p.x - is.x).abs() + (p.y - 0.74 - is.y).abs() > 0.01 { b.transform().set_position(v3(p.x, p.y - 0.74, is.z)); }
} }
every_frame! { INPUT @1; while { now::hud().is_some() } {
    let clicked = Input::GetMouseButtonDown(0);
    let root = panel();
    if root.is_none() && !clicked { return; }
    let Some(b) = S.button.get().live() else { return };
    if root.is_some() && Input::GetKeyDown(KeyCode::Escape) { if S.typing.get() { S.typing.set(false) } else { close() } return; }
    let Some(cam) = camera(b.layer()) else { return };
    let mouse = cam.ScreenToWorldPoint(Input::mousePosition());
    let Some(root) = root else {
        let p = b.transform().position();
        if engine::active_self(b) && !modal::other_open(GameObject::NULL) && (mouse.x - p.x).abs() < 0.35 && (mouse.y - p.y).abs() < 0.35 { toggle(); }
        return;
    };
    fit(root);
    stage::tick();
    if S.typing.get() { typed(&Input::inputString().to_string()); }
    let at = root.transform().InverseTransformPoint(mouse).xy();
    wheel(Input::mouseScrollDelta().y, at);
    let Some((search, hits)) = S.open.borrow().as_ref().map(|o| (o.search.get(), o.hits.clone())) else { return };
    let typing = S.typing.get();
    let line = format!("{}: {}{}", t("uc.helpui.search"), S.query.borrow(), if typing && engine::unscaled_time() % 1.0 < 0.55 { "_" } else { " " });
    if !search.text().is(&line) { search.set_text(&line); }
    search.set_color(white(if typing { 0.95 } else { 0.55 }));
    let over = |h: &Hit| (at.x - h.at.x).abs() < h.size.x / 2.0 && (at.y - h.at.y).abs() < h.size.y / 2.0;
    let picked = S.picked.borrow().clone();
    let is_picked = |a: Act| if let Act::Pick(i) = a { S.open.borrow().as_ref().and_then(|o| o.rows.get(i).map(|e| picked.as_ref() == Some(&e.key))).unwrap_or(false) } else { false };
    for h in &hits { if let Some(p) = h.plate.as_ref().and_then(|p| p.get().live()) { p.set_color(if is_picked(h.act) { ui::TEAL } else if over(h) { HOVER } else { CARD }); } }
    if !clicked || modal::other_open(root) { return; }
    S.typing.set(false);
    if let Some(h) = hits.iter().find(|h| over(h)) { act(h.act); }
} }
fn typed(s: &str) {
    let old = S.query.borrow().clone();
    let mut q = old.clone();
    for c in s.chars() { match c { '\r' | '\n' => S.typing.set(false), '\u{8}' => { q.pop(); } c if c >= ' ' && c != '\u{7f}' && q.chars().count() < 24 => q.push(c), _ => {} } }
    if q != old { *S.query.borrow_mut() = q; S.scroll.set((0, 0)); list(); }
}
fn wheel(by: f32, at: Vector2) {
    if by.abs() < 0.01 || S.languages.get() { return; }
    if S.page.get().1 > 1 && at.x > CARD_LEFT { return turn(if by > 0.0 { -1 } else { 1 }); }
    let (from, most) = S.scroll.get();
    let next = (from - by.signum() as i32 * 2).clamp(0, most);
    if next != from { S.scroll.set((next, most)); list(); }
}

il2::on_test! {
    // help: opens or closes; help <name of a role>, help search <text>, help lang <code>, help languages, help everything (also what is off),
    // help at <0 to 1> (only the drawn scenes, stopped there, -1 ends it), help film
    "help" => |a| {
        match a { [] => toggle(), ["lang", c] => { if let Some(c) = book::codes().find(|k| k == c) { act(Act::Speak(c)) } } ["languages"] => open(true), ["everything"] => book::EVERYTHING.set(true), ["at", p] => stage::HOLD.set(p.parse().unwrap_or(-1.0)), ["film"] => return crate::film::state(),
            ["layers"] => { let Some(h) = now::hud() else { return String::new() }; return h.gameObject().all_in_children::<Renderer>(false).iter().filter(|r| r.enabled()).take(150).map(|r| format!("{} z{:.0} l{} o{}", r.name(), r.transform().position().z, r.gameObject().layer(), r.sortingOrder())).collect::<Vec<_>>().join(" | "); }
            ["search", s @ ..] => { S.query.borrow_mut().clear(); typed(&s.join(" ")); }
            name => { if panel().is_none() { open(false); } let n = name.join(" "); let k = S.open.borrow().as_ref().and_then(|o| o.rows.iter().find(|e| e.name == n).map(|e| e.key.clone())); return format!("{n}: {}", k.is_some_and(|k| pick(&k))); }
        }
        let o = S.open.borrow();
        o.as_ref().map_or("closed".into(), |o| format!("open, {} rows, {} hits, picked {:?}, pages {:?}, {}", o.rows.len(), o.hits.len(), S.picked.borrow(), S.page.get(), language()))
    };
}
