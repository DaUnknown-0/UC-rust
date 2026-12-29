//! The button, the panel to choose a bet, and the open bets on the left of the screen.
use super::*;
use std::rc::Rc;

const W: f32 = 7.4;
const H: f32 = 4.5;
const HEAD: f32 = 0.5;
const ROW: f32 = 0.42;
// what lies above what: surfaces, lines and highlights, text
const SURFACE: i32 = 500;
const LINE: i32 = 510;
const TEXT: i32 = 520;
const DIM: Color = Color::rgb(0.62, 0.68, 0.64);
const FRAME: Color = Color::new(0.35, 0.85, 0.45, 0.9);
static ICON: Icon = Icon::new(asset!("gambler_bet.png"), 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || if shown() { close() } else { list() }, shown: || GAMBLER.mine_alive(), usable: may_bet, meeting_ends: Some(close), icon: Some(&ICON), at: buttons::Grid::lowerRowRight, free_place: true, key: KeyCode::B, text: "uc.gambler.ui.button",
    cooldown: || COOLDOWN.num(), first: || 0.0, ..Spec::NONE
});
struct Area { at: Vector2, size: Vector2, click: Rc<dyn Fn()>, light: Gc<SpriteRenderer> }
struct Panel { root: Gc<GameObject>, areas: Vec<Area> }
static PANEL: MainCell<RefCell<Option<Panel>>> = MainCell::new(RefCell::new(None));
static STRIP: MainCell<Held<TextMeshPro>> = MainCell::new(Held::new(TextMeshPro::NULL));

pub fn open() { BUTTON.open(); }
fn shown() -> bool { PANEL.borrow().as_ref().is_some_and(|p| p.root.alive()) }
pub fn close() { if let Some(p) = PANEL.take() { if p.root.alive() { UObject::Destroy(*p.root); } } }
pub fn clear() { close(); if let Some(s) = STRIP.get().live() { UObject::Destroy(s.gameObject()); } STRIP.set(TextMeshPro::NULL); }

// ---- building

fn rect(parent: GameObject, at: Vector3, size: Vector2, color: Color, order: i32) -> SpriteRenderer {
    let go = GameObject::named("GamblerRect");
    go.set_layer(parent.layer());
    go.transform().SetParent_Transform_Boolean(parent.transform(), false);
    go.transform().set_localPosition(at);
    let r = go.add::<SpriteRenderer>();
    r.set_sprite(ui::solid());
    // the picture is one pixel of a hundredth
    go.transform().set_localScale(v3(size.x * 100.0, size.y * 100.0, 1.0));
    r.set_color(color);
    r.set_sortingOrder(order);
    r
}
fn text(parent: Transform, line: &str, size: f32, color: Color, align: TextAlignmentOptions) -> Option<TextMeshPro> {
    let l = instantiate(now::hud()?.KillButton().live()?.cooldownTimerText().live()?, parent);
    l.gameObject().SetActive(true);
    l.transform().set_localScale(Vector3::ONE);
    l.transform().set_localPosition(Vector3::ZERO);
    l.rectTransform().set_pivot(v2(0.5, 0.5));
    l.rectTransform().set_sizeDelta(Vector2::ZERO);
    l.set_margin(Vector4::ZERO);
    l.set_overflowMode(TextOverflowModes::Overflow);
    l.set_text(line);
    l.set_fontSize(size);
    l.set_enableAutoSizing(false);
    l.set_enableWordWrapping(false);
    l.set_alignment(align);
    l.set_color(color);
    if let Some(r) = l.gameObject().get::<MeshRenderer>().live() { r.set_sortingOrder(TEXT); }
    Some(l)
}
fn put(root: GameObject, line: &str, x: f32, y: f32, size: f32, color: Color, align: TextAlignmentOptions) { if let Some(l) = text(root.transform(), line, size, color, align) { l.transform().set_localPosition(v3(x, y, -0.1)); } }
fn area(l: &mut Vec<Area>, root: GameObject, at: Vector2, size: Vector2, light: bool, click: impl Fn() + 'static) {
    let light = if light { rect(root, v3(at.x, at.y, 0.01), size, Color::WHITE.alpha(0.0), LINE) } else { SpriteRenderer::NULL };
    l.push(Area { at, size, click: Rc::new(click), light: Gc::new(light) });
}
/// The empty panel with its head; `fill` puts the rest on it.
fn panel(title: &str, right: &str, fill: impl FnOnce(GameObject, &mut Vec<Area>)) {
    close();
    let Some(hud) = now::hud() else { return };
    let root = GameObject::named("GamblerPanel");
    stream::hide(root);
    root.set_layer(hud.gameObject().layer());
    root.transform().SetParent_Transform_Boolean(hud.transform(), false);
    root.transform().set_localPosition(v3(0.0, 0.0, -30.0));
    let mut areas = Vec::new();
    rect(root, Vector3::ZERO, v2(W, H), Color::new(0.05, 0.13, 0.09, 0.96), SURFACE);
    const THIN: f32 = 0.025;
    for (at, size) in [(v3(0.0, H / 2.0, 0.0), v2(W, THIN)), (v3(0.0, -H / 2.0, 0.0), v2(W, THIN)), (v3(-W / 2.0, 0.0, 0.0), v2(THIN, H)), (v3(W / 2.0, 0.0, 0.0), v2(THIN, H))] { rect(root, at, size, FRAME, LINE); }
    rect(root, v3(0.0, H / 2.0 - HEAD / 2.0, -0.02), v2(W, HEAD), Color::new(0.08, 0.22, 0.15, 0.98), LINE);
    let y = H / 2.0 - HEAD / 2.0 - 0.02;
    put(root, title, -W / 2.0 + 0.25, y, 1.4, Color::WHITE, TextAlignmentOptions::Left);
    if !right.is_empty() { put(root, right, W / 2.0 - 0.9, y, 1.0, DIM, TextAlignmentOptions::Right); }
    put(root, "X", W / 2.0 - 0.3, y, 1.4, Color::WHITE, TextAlignmentOptions::Center);
    area(&mut areas, root, v2(W / 2.0 - 0.3, y), v2(0.45, 0.45), false, close);
    fill(root, &mut areas);
    fit(root);
    *PANEL.borrow_mut() = Some(Panel { root: Gc::new(root), areas });
}
/// Two columns.
fn rows(root: GameObject, areas: &mut Vec<Area>, size: f32, lines: Vec<(String, Rc<dyn Fn()>)>) {
    let half = lines.len().div_ceil(2).max(1);
    for (i, (line, click)) in lines.into_iter().enumerate() {
        let (x, y) = (-W / 2.0 + 0.3 + (i / half) as f32 * (W / 2.0 - 0.15), H / 2.0 - HEAD - 0.35 - (i % half) as f32 * ROW);
        put(root, &line, x, y, size, Color::WHITE, TextAlignmentOptions::Left);
        area(areas, root, v2(x + W / 4.0 - 0.35, y), v2(W / 2.0 - 0.4, ROW * 0.92), true, move || click());
    }
}
const FOOT: f32 = -H / 2.0 + 0.28;
pub fn list() {
    panel(&tr("uc.gambler.ui.title"), &trf("uc.gambler.ui.open_bets", &[&open_bets(), &most_bets()]), |root, areas| {
        rows(root, areas, 1.02, RULES.iter().enumerate().map(|(i, r)| (format!("[{}] {}", r.tier, label(r)), Rc::new(move || choose(i)) as Rc<dyn Fn()>)).collect());
        put(root, &tr("uc.gambler.ui.hint"), -W / 2.0 + 0.3, FOOT, 0.92, DIM, TextAlignmentOptions::Left);
    });
}
fn choose(on: usize) {
    if RULES[on].needs_target { return targets(on); }
    request(on as u8, NOBODY);
    close();
}
fn targets(on: usize) {
    panel(&tr("uc.gambler.ui.pick_target"), &label(&RULES[on]), |root, areas| {
        let l = now::players().into_iter().filter(|p| net::alive(*p) && !now::mine(*p)).map(|p| (people::name(p), Rc::new({ let id = p.PlayerId(); move || { request(on as u8, id); close(); } }) as Rc<dyn Fn()>)).collect();
        rows(root, areas, 1.05, l);
        put(root, &tr("uc.gambler.ui.back"), -W / 2.0 + 0.3, FOOT, 1.0, FRAME, TextAlignmentOptions::Left);
        area(areas, root, v2(-W / 2.0 + 0.8, FOOT), v2(1.4, 0.4), true, list);
    });
}

// ---- while it is there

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
/// As large as the screen allows, in its middle.
fn fit(root: GameObject) -> Option<Camera> {
    let c = camera(root.layer())?;
    let (a, b) = (c.ScreenToWorldPoint(v3(0.0, 0.0, 10.0)), c.ScreenToWorldPoint(v3(Screen::width() as f32, Screen::height() as f32, 10.0)));
    let (w, h) = ((b.x - a.x).abs(), (b.y - a.y).abs());
    if w < 0.01 || h < 0.01 { return Some(c); }
    let t = root.transform();
    let above = t.parent().live().map_or(1.0, |p| p.lossyScale().x);
    let s = (h / 6.0).min(w * 0.98 / W) / if above < 1e-4 { 1.0 } else { above };
    t.set_localScale(v3(s, s, s));
    t.set_position(v3((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, t.position().z));
    Some(c)
}
every_frame! { FRAME_TICK; while { GAMBLER.active() || STRIP.get().alive() || PANEL.borrow().is_some() } {
    if !GAMBLER.mine() { return clear(); }
    strip();
    BUTTON.set_cooldown(COOLDOWN.num().max(1.0));
    BUTTON.set_timer(books(|b| b.wait));
    if !shown() { return; }
    if now::meeting_or_exile() || now::i_am_dead() || Input::GetKeyDown(KeyCode::Escape) { return close(); }
    let root = match PANEL.borrow().as_ref() { Some(p) => p.root.get(), None => return };
    let Some(c) = fit(root) else { return };
    let at = root.transform().InverseTransformPoint(c.ScreenToWorldPoint(Input::mousePosition()));
    let click = {
        let p = PANEL.borrow();
        let Some(p) = p.as_ref() else { return };
        let mut hit = None;
        for a in &p.areas {
            let over = (at.x - a.at.x).abs() < a.size.x / 2.0 && (at.y - a.at.y).abs() < a.size.y / 2.0;
            if a.light.alive() { a.light.set_color(Color::WHITE.alpha(if over { 0.10 } else { 0.0 })); }
            if over && hit.is_none() { hit = Some(a.click.clone()); }
        }
        hit
    };
    if Input::GetMouseButtonDown(0) { if let Some(f) = click { f(); } }
} }
/// The last result and the open bets.
fn strip() {
    let s = match STRIP.get().live() {
        Some(s) => s,
        None => {
            let Some(s) = now::hud().and_then(|h| text(h.transform(), "", 1.1, Color::WHITE, TextAlignmentOptions::Left)) else { return };
            s.transform().set_localPosition(v3(-3.6, 2.05, -20.0));
            stream::hide(s.gameObject());
            STRIP.set(s);
            s
        }
    };
    let (result, open) = books(|b| (b.result.as_ref().filter(|r| engine::time() < r.1).map(|r| r.0.clone()), b.bets.iter().filter(|b| !b.settled).map(|b| (b.on, b.target)).collect::<Vec<_>>()));
    let mut out = result.map(|r| r + "\n").unwrap_or_default();
    for (on, target) in open {
        let whom = if target == NOBODY { String::new() } else { format!(" {}", now::player(target).map_or("?".into(), people::name)) };
        out += &trf("uc.gambler.ui.open_row", &[&(label(&RULES[on as usize]) + &whom)]);
        out.push('\n');
    }
    if !s.text().is(&out) { s.set_text(&out); }
}

il2::on_test! {
    // betpanel [number]: the panel, or the players for this bet; betpanel off
    "betpanel" => |a| {
        match a.first() { Some(&"off") => close(), Some(n) => choose(n.parse().unwrap_or(0)), None => list() }
        format!("shown {} areas {}", shown(), PANEL.borrow().as_ref().map_or(0, |p| p.areas.len()))
    };
}
