//! The windows around `grant`: the list of players and the hex field for the host, the question for the player.
use crate::{colors, grant};
use uc_base::prelude::*;
use common::ui::{self, Kept};
use common::{input_lock, ui_game};
use TextAlignmentOptions as Align;

const FIELD: Color = Color::rgb(0.14, 0.17, 0.22);
const MUTED: Color = Color::rgb(0.66, 0.72, 0.80);
const PURPLE: Color = Color::rgb(0.58, 0.32, 0.86);
const GREY: Color = Color::rgb(0.36, 0.42, 0.50);
const WARN: Color = Color::rgb(1.0, 0.6, 0.5);
const LEFT: ui::Anchor = [v2(0.0, 0.5); 3];
const RIGHT: ui::Anchor = [v2(1.0, 0.5); 3];
const LOCK: &str = "uc.colorgrant";
const PRESETS: [(&str, Color32); 6] = [("Purpur", colors::PURPLE), ("Gold", rgb(0xFFC107)), ("Mint", rgb(0x3DDC97)), ("Ice", rgb(0x8ED6FF)), ("Rose", rgb(0xFF6F91)), ("Kohle", rgb(0x2B2B33))];
const fn rgb(c: u32) -> Color32 { Color32 { r: (c >> 16) as u8, g: (c >> 8) as u8, b: c as u8, a: 255 } }

/// The open hex window: for whom, what has been typed.
struct Hex { who: u8, typed: String, text: Gc<TextMeshProUGUI>, hint: Gc<TextMeshProUGUI>, preview: Gc<GameObject> }
struct State { button: Held<GameObject>, panel: Held<GameObject>, prompt: Held<GameObject>, hex: RefCell<Option<Hex>>, joined: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { button: Held::new(GameObject::NULL), panel: Held::new(GameObject::NULL), prompt: Held::new(GameObject::NULL), hex: RefCell::new(None), joined: Cell::new(false) });

fn offered() -> bool { now::am_host() && grant::in_lobby() && colors::installed() }
fn remove(o: &Held<GameObject>) { let o = o.take(); if o.alive() { UObject::Destroy(o); } }

every_frame! { KEYS; while { S.hex.borrow().is_some() } { keys() } }
every_frame! { TICK @16; while { now::lobby_screen().is_some() || now::gallery() || S.button.get().alive() || S.panel.get().alive() || grant::offer().is_some() || S.prompt.get().alive() } {
    if !S.joined.get() { join_lobby_menu(); }
    let show = offered();
    let own = show && !S.joined.get();
    if own && !S.button.get().alive() { S.button.set(lobby_button()); }
    if !own { remove(&S.button); }
    if !show && S.panel.get().alive() { close(); }
    if let Some(b) = S.button.get().live() { b.transform().GetChild(0).get::<RectTransform>().set_anchoredPosition(button_at()); }
    if grant::offer().is_some() && !grant::in_lobby() { grant::drop_offer(); }
    match grant::offer() { Some(c) => if !S.prompt.get().alive() { ask(c); }, None => remove(&S.prompt) }
} }
/// The lobby menu of Forgotten Fixes, when that mod is there.
fn join_lobby_menu() {
    const KIND: &str = "System.Action{string,int,System.Func{bool},System.Func{string},System.Action,UnityEngine.Color}";
    let add = host::data("UTS.LobbyMenu.Add");
    if !add.is(KIND) { return; }
    let visible = il2::net_fn!("System.Func{bool}", | | -> bool { offered() });
    let label = il2::net_fn!("System.Func{string}", | | -> Str { Str::new(&tr("uc.colorgrant.lobby_button")) });
    let click = il2::net_fn!("System.Action", | | { toggle(); });
    thunk!("call|System.Action{string,int,System.Func{bool},System.Func{string},System.Action,UnityEngine.Color}|Invoke" => (), &add => &Managed, Str::new("uc.colorgrant") => Str, 50 => i32, &visible => &Managed, &label => &Managed, &click => &Managed, Color::rgb(0.35, 0.1, 0.5) => Color);
    S.joined.set(true);
}
fn button_at() -> Vector2 {
    if let Some(x) = host::data("UTS.LobbyButtons.NextFreeX").as_float() { return v2(x, 28.0); }
    v2(28.0, host::data("UTS.LobbyButtons.NextFreeY").as_float().unwrap_or(28.0))
}
fn lobby_button() -> GameObject {
    let root = ui::canvas("UCColorGrantButton", 9000, false);
    ui::button_at(root, &tr("uc.colorgrant.lobby_button"), [v2(0.0, 0.0); 3], button_at(), v2(330.0, 46.0), PURPLE, 0.0, toggle);
    root
}
fn toggle() { if S.panel.get().alive() { close() } else { open() } }
fn close() { remove(&S.panel); S.hex.take(); if input_lock::owner() == Some(LOCK) { input_lock::release(); } }

/// A blocking window with its title.
fn window(name: &str, size: Vector2, title_text: &str, closed: impl Fn() + 'static) -> GameObject {
    close();
    let root = ui::canvas(name, 9010, true);
    ui::backdrop(root, ());
    S.panel.set(root);
    let card = ui::center_panel(root, size);
    title(card, title_text);
    ui::close_button(card, closed);
    card
}
/// The font of the game for plain letters. It says it has none of them until they are drawn, so `common` would take another one.
fn say(t: TextMeshProUGUI, text: &str) {
    ui::set_text(t, text);
    if let Some(f) = ui::fonts().0.filter(|f| text.is_ascii() && !t.font().same(*f)) { t.set_font(f); }
}
fn label(parent: GameObject, text: &str, size: f32, color: Color, a: ui::Anchor, pos: Vector2, area: Vector2, align: Align) -> TextMeshProUGUI {
    let t = ui::label(parent, "", size, color, a, pos, area, align);
    say(t, text);
    t
}
fn title(card: GameObject, text: &str) {
    let (inset, h) = (ui::FRAME_W, 52.0);
    let t = ui::label(card, text, 50.0, Color::WHITE, [v2(0.0, 1.0), v2(1.0, 1.0), v2(0.0, 1.0)], v2(inset + 26.0, -inset - 8.0), v2(-2.0 * inset - 160.0, h), Align::Left);
    t.set_fontStyle(FontStyles::UpperCase);
    ui::heading(t);
    ui::fit(t, 18.0, 50.0);
    let line = ui_game::sprite("IMAGE-TitleDivider");
    if line.alive() { ui::place(ui::image(card, "TitleDivider", line, Color::WHITE).gameObject(), ui::TOP, v2(0.0, -inset - 8.0 - h), v2(-2.0 * inset - 52.0, 3.0)); }
}
fn open() {
    let players: Vec<_> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())).collect();
    let step = if players.len() > 10 { 42.0 } else { 54.0 };
    let safe = everyone_has_mod();
    let card = window("UCColorGrantPanel", v2(820.0, (170.0 + players.len() as f32 * step).clamp(320.0, 1010.0)), &tr("uc.colorgrant.title"), close);
    label(card, &tr(if safe { "uc.colorgrant.subtitle" } else { "uc.colorgrant.blocked" }), 15.0, if safe { MUTED } else { WARN }, ui::TOP, v2(0.0, -78.0), v2(-64.0, 44.0), Align::Center);
    for (i, p) in players.into_iter().enumerate() { row(card, p, -130.0 - i as f32 * step, step - 8.0, safe); }
}
fn row(card: GameObject, p: PlayerControl, y: f32, h: f32, safe: bool) {
    let row = ui::row(card, y, h, 30.0, FIELD);
    figure(ui::place(ui::child(row, "Swatch"), LEFT, v2(12.0, 0.0), v2(h - 6.0, h - 6.0)).gameObject(), worn_color(p), h - 8.0, Vector2::ZERO);
    label(row, &people::name(p), 18.0, Color::WHITE, LEFT, v2(h + 14.0, 0.0), v2(300.0, 30.0), Align::Left).set_fontStyle(FontStyles::Bold);
    let id = p.PlayerId();
    let bh = (h - 8.0).min(40.0);
    let state = |key: &str, x: f32, w: f32| label(row, &tr(key), 15.0, MUTED, RIGHT, v2(x, 0.0), v2(w, 30.0), Align::Right);
    if !grant::has_mod(p) { state("uc.colorgrant.no_mod", -16.0, 300.0); }
    else if grant::waiting(id) {
        state("uc.colorgrant.waiting", -196.0, 230.0);
        ui::button_at(row, &tr("uc.colorgrant.cancel"), RIGHT, v2(-10.0, 0.0), v2(170.0, bh), GREY, 0.0, move || { grant::cancel(id); open(); });
    }
    else if !safe { state("uc.colorgrant.blocked_short", -16.0, 300.0); }
    else { ui::button_at(row, &tr("uc.colorgrant.pick"), RIGHT, v2(-10.0, 0.0), v2(200.0, bh), PURPLE, 0.0, move || pick(id)); }
}
fn pick(who: u8) {
    let name = now::player(who).map_or("?".into(), people::name);
    let card = window("UCColorGrantHex", v2(740.0, 450.0), &trf("uc.colorgrant.pick_for", &[&name]), open);
    let field = ui::field_in(card, v2(36.0, -96.0), v2(380.0, 70.0), FIELD, 12);
    let text = label(field, "#", 40.0, Color::WHITE, ui::FILL, Vector2::ZERO, Vector2::ZERO, Align::Center);
    text.set_fontStyle(FontStyles::Bold);
    let preview = ui::place(ui::child(card, "Preview"), ui::TOP_LEFT, v2(470.0, -82.0), v2(130.0, 130.0)).gameObject();
    let hint = label(card, "", 15.0, MUTED, ui::TOP_LEFT, v2(36.0, -176.0), v2(420.0, 30.0), Align::Left);
    for (i, (name, c)) in PRESETS.into_iter().enumerate() {
        let chip = ui::field_in(card, v2(36.0 + i as f32 * 112.0, -228.0), v2(100.0, 112.0), FIELD, 12);
        figure(chip, c, 66.0, v2(0.0, 12.0));
        label(chip, name, 14.0, MUTED, ui::BOTTOM, v2(0.0, 6.0), v2(96.0, 20.0), Align::Center);
        ui::hover(chip, 16, move || typed(|t| *t = colors::hex(c)));
    }
    ui::button(card, &tr("uc.colorgrant.send"), v2(-110.0, 30.0), v2(200.0, 52.0), ui::GREEN, send);
    ui::button(card, &tr("uc.colorgrant.back"), v2(110.0, 30.0), v2(200.0, 52.0), GREY, open);
    *S.hex.borrow_mut() = Some(Hex { who, typed: String::new(), text: Gc::new(text), hint: Gc::new(hint), preview: Gc::new(preview) });
    input_lock::engage(LOCK);
    typed(|_| ());
}
fn keys() {
    if !S.panel.get().alive() { return close(); }
    let new = input_lock::own(|| Input::inputString().to_string());
    if new.is_empty() { return; }
    for c in new.chars() { match c {
        '\n' | '\r' => return send(),
        '\u{8}' => typed(|t| { t.pop(); }),
        c if c.is_ascii_hexdigit() => typed(|t| if t.len() < 6 { t.push(c.to_ascii_uppercase()) }),
        _ => {}
    } }
}
/// Changes what is in the field and shows it.
fn typed(change: impl FnOnce(&mut String)) {
    let Some((t, text, hint, preview)) = S.hex.borrow_mut().as_mut().map(|h| { change(&mut h.typed); (h.typed.clone(), h.text.get(), h.hint.get(), h.preview.get()) }) else { return };
    if !preview.alive() { return; }
    let c = grant::parse(&t);
    say(text, &format!("#{t:_<6}"));
    say(hint, &tr(if c.is_some() { "uc.colorgrant.hex_ok" } else { "uc.colorgrant.hex_hint" }));
    let old = preview.transform();
    for i in 0..old.childCount() { UObject::Destroy(old.GetChild(i).gameObject()); }
    if let Some(c) = c { figure(preview, c, 104.0, Vector2::ZERO); }
}
fn send() {
    let Some((who, Some(c), hint)) = S.hex.borrow().as_ref().map(|h| (h.who, grant::parse(&h.typed), h.hint.get())) else { return };
    if let Some(p) = now::player(who) {
        if let Some(other) = grant::too_close(who, c) { return say(hint, &trf("uc.colorgrant.too_similar", &[&other])); }
        grant::ask(p, c);
    }
    close();
}
/// Bottom of the screen order, over everything, but the lobby stays usable.
fn ask(c: Color32) {
    let root = ui::canvas("UCColorGrantPrompt", 9020, false);
    S.prompt.set(root);
    let card = ui::center_panel(root, v2(600.0, 360.0));
    title(card, &tr("uc.colorgrant.lobby_button"));
    label(card, &trf("uc.colorgrant.prompt", &[&format!("#{}", colors::hex(c))]), 18.0, Color::WHITE, ui::TOP, v2(0.0, -80.0), v2(-60.0, 56.0), Align::Top);
    let stage = ui::rounded(card, FIELD, 12);
    ui::place(stage, ui::CENTER, v2(0.0, -12.0), v2(360.0, 108.0));
    if let Some(me) = now::me() { figure(stage, worn_color(me), 84.0, v2(-90.0, 0.0)); }
    figure(stage, c, 84.0, v2(90.0, 0.0));
    ui::heading(ui::label(stage, ">", 40.0, MUTED, ui::CENTER, Vector2::ZERO, v2(60.0, 40.0), Align::Center));
    let say = |yes: bool| move || { grant::answer(yes); remove(&S.prompt); };
    ui::button(card, &tr("uc.colorgrant.accept"), v2(-110.0, 28.0), v2(200.0, 52.0), ui::GREEN, say(true));
    ui::button(card, &tr("uc.colorgrant.decline"), v2(110.0, 28.0), v2(200.0, 52.0), ui::RED, say(false));
}
fn worn_color(p: PlayerControl) -> Color32 { colors::worn(p).and_then(|c| Palette::PlayerColors().slice().get(c as usize).copied()).unwrap_or(rgb(0x808080)) }

static MASKS: Kept = Kept::new();
/// A little crewmate in this colour.
fn figure(parent: GameObject, c: Color32, size: f32, at: Vector2) {
    // corners from the lower left, 0..1
    let part = |x: f32, y: f32, [x0, y0, x1, y1, r]: [f32; 5]| ui::round_box(x, 96.0 - y, x0 * 96.0, y0 * 96.0, (x1 - x0) * 96.0, (y1 - y0) * 96.0, r * 96.0);
    let body = MASKS.or(0, || ui::draw(96, 96, |x, y| [[0.16, 0.10, 0.62, 0.86, 0.22], [0.60, 0.30, 0.82, 0.66, 0.09], [0.20, 0.02, 0.38, 0.22, 0.05], [0.44, 0.02, 0.62, 0.22, 0.05]].map(|b| part(x, y, b)).into_iter().fold(0.0, f32::max)));
    let visor = MASKS.or(1, || ui::draw(96, 96, |x, y| part(x, y, [0.30, 0.58, 0.68, 0.80, 0.10])));
    let off = -size * 0.045;
    for (s, color, at) in [(body, Color::from(colors::darker(c)), at + v2(off, off)), (body, c.into(), at), (visor, Color::rgb(0.65, 0.79, 0.85), at)] {
        ui::place(ui::image(parent, "P", s, color).gameObject(), ui::CENTER, at, v2(size, size));
    }
}
// colorwindow list|ask|off|<hex>, click <name>: the button that lies in an object with this name
il2::on_test! { "colorwindow" => |a| {
    if let ["click", name] = a[..] {
        let inside = |b: &game::Button| { let mut t = b.transform(); loop { if t.name().to_string().contains(name) { return true; } match t.parent().live() { Some(p) => t = p, None => return false } } };
        let Some(b) = UObject::find_all::<game::Button>(false).iter().find(inside) else { return format!("no button in {name}") };
        UnityEvent(b.onClick().0).Invoke();
        return format!("clicked {name}");
    }
    match a.first().copied().unwrap_or("") { "list" => open(), "ask" => { grant::ask(now::me().unwrap_or(PlayerControl::NULL), rgb(0xFFC107)); } "off" => close(), hex => { pick(now::me().map_or(0, |m| m.PlayerId())); typed(|t| *t = hex.into()); } }
    format!("joined {} button {} panel {} offer {:?}", S.joined.get(), S.button.get().alive(), S.panel.get().alive(), grant::offer().map(colors::hex))
}; }
