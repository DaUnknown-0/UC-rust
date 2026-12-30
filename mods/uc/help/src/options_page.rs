//! The page "Unknown's Collection" in the "Mod Options..." of The Other Roles: switches that concern only this player, ours and those that other
//! mods hang on. `Unknowns.Options.Toggles` is a List of object[] { Func<string> title, Func<bool> get, Action<bool> set }, read whenever it opens.
use tor::ClientOptionsPatch;
use uc_base::prelude::*;

// The packages with the roles read the same entries of the same file.
il2::cfg! {
    BUG_GLITCH: bool = ("Bug", "Bug Win Glitch Effects", true, "Glitch effects on the end screen when the Bug wins.");
    MUSIC_WEREWOLF: bool = ("Music", "Werewolf Form Music", true, "Play the wolf-form music while the werewolf is transformed.");
    MUSIC_PELICAN: bool = ("Music", "Pelican Hunt Music", true, "Play the hunt music during the pelican's final chase.");
    MUSIC_REACTOR: bool = ("Music", "Reactor Music", true, "Play the reactor/seismic sabotage score (only ever heard if the host enabled it in the game options).");
}
const NAV: &str = "UCNavButton";
const TITLE: &str = "UCTitle";
const ARROW: &str = "UCPageArrow";
/// Switches on one page: two columns of five, a sixth row would lie over the frame. With all our mods there are twelve.
const ON_A_PAGE: usize = 10;
const BLUE: Color = Color::rgb(30.0 / 255.0, 40.0 / 255.0, 80.0 / 255.0);
const BLUE_LIT: Color = Color::rgb(50.0 / 255.0, 70.0 / 255.0, 140.0 / 255.0);
static PAGE: MainCell<Held<GameObject>> = MainCell::new(Held::new(GameObject::NULL));
/// The page of the switches being shown, from 0.
static AT: MainCell<Cell<usize>> = MainCell::new(Cell::new(0));

struct Switch { title: String, get: Box<dyn Fn() -> bool>, set: Box<dyn Fn(bool)> }
fn switches() -> Vec<Switch> {
    let own = |key: &str, c: &'static host::Cfg<bool>| Switch { title: tr(key), get: Box::new(|| c.get()), set: Box::new(|on| c.set(on)) };
    let mut l = vec![
        own("uc.ui.options.bug_glitch_toggle", &BUG_GLITCH), own("uc.ui.options.music_werewolf_toggle", &MUSIC_WEREWOLF),
        own("uc.ui.options.music_pelican_toggle", &MUSIC_PELICAN), own("uc.ui.options.music_reactor_toggle", &MUSIC_REACTOR),
    ];
    let rows = host::data("Unknowns.Options.Toggles");
    if !rows.is("System.Collections.Generic.List{object}") { return l; }
    let count = thunk!("get|System.Collections.Generic.List{object}|Count" => i32, &rows => &Managed);
    for i in 0..count {
        let row = thunk!("call|System.Collections.Generic.List{object}|get_Item" => Managed, &rows => &Managed, i => i32);
        if !row.is("System.Object[]") || thunk!("get|System.Array|Length" => i32, &row => &Managed) < 3 { continue; }
        let at = |i: i32| thunk!("call|System.Array|GetValue|int" => Managed, &row => &Managed, i => i32);
        let (title, get, set) = (at(0), at(1), at(2));
        if !title.is("System.Func{string}") || !get.is("System.Func{bool}") || !set.is("System.Action{bool}") { continue; }
        l.push(Switch {
            title: thunk!("call|System.Func{string}|Invoke" => Str, &title => &Managed).to_string(),
            get: Box::new(move || thunk!("call|System.Func{bool}|Invoke" => bool, &get => &Managed)),
            set: Box::new(move |on| thunk!("call|System.Action{bool}|Invoke" => (), &set => &Managed, on => bool)),
        });
    }
    l
}

/// The button of The Other Roles.
fn mod_options(menu: OptionsMenuBehaviour) -> Option<PassiveButton> {
    let list = menu.live()?.CensorChatButton().live()?.transform().parent().live()?;
    (0..list.childCount()).filter_map(|i| list.GetChild(i).get::<ToggleButtonBehaviour>().live()).find(|b| b.Text().live().is_some_and(|t| t.text().to_string().contains("Mod Options")))?.get::<PassiveButton>().live()
}
patch! { MENU = OptionsMenuBehaviour::M_Start, (this: OptionsMenuBehaviour); postfix @LAST {
    let Some(click) = mod_options(this) else { return };
    UnityEvent(click.OnClick().0).AddListener(unity_action(|| {
        let Some(tor) = ClientOptionsPatch::popUp().live() else { return };
        add_button(tor);
        // left open the last time it would lie in front of the page of The Other Roles and swallow every click
        if let Some(p) = PAGE.get().live() { p.SetActive(false); }
    }));
} }
fn look(b: ToggleButtonBehaviour, name: &str, text: &str, at: Vector3, size: Vector2) {
    b.set_name(name);
    b.gameObject().SetActive(true);
    b.transform().set_localPosition(at);
    let t = b.Text();
    t.set_text(text);
    t.set_fontSizeMin(1.8);
    t.set_fontSizeMax(1.8);
    if let Some(c) = b.get::<BoxCollider2D>().live() { c.set_size(size); }
    for r in b.all_in_children::<SpriteRenderer>(false).iter() { r.set_size(size); }
}
/// `color(lit)`: under the mouse or not.
fn wire(b: ToggleButtonBehaviour, click: impl Fn() + 'static, color: impl Fn(bool) -> Color + Clone + 'static) {
    let p = b.get::<PassiveButton>();
    p.set_OnClick(Button_ButtonClickedEvent::new());
    p.set_OnMouseOver(UnityEvent::new());
    p.set_OnMouseOut(UnityEvent::new());
    UnityEvent(p.OnClick().0).AddListener(unity_action(click));
    b.Background().set_color(color(false));
    for (event, lit) in [(p.OnMouseOver(), true), (p.OnMouseOut(), false)] {
        let (back, color) = (Gc::new(b.Background()), color.clone());
        event.AddListener(unity_action(move || back.get().set_color(color(lit))));
    }
}
fn add_button(tor: GameObject) {
    let there = tor.all_in_children::<ToggleButtonBehaviour>(true);
    if there.iter().any(|t| t.name().is(NAV)) { return; }
    let Some(prefab) = ClientOptionsPatch::buttonPrefab().live().or_else(|| there.iter().next()) else { return };
    let b = instantiate(prefab, tor.transform());
    look(b, NAV, &tr("uc.ui.options.nav_title"), v3(1.17, -1.9, -0.5), v2(2.2, 0.6));
    b.Text().transform().set_localScale(Vector3::ONE);
    b.set_onState(false);
    wire(b, open, |lit| if lit { BLUE_LIT } else { BLUE });
}
/// The empty page. It can die with the scene, then it is made again.
fn page(tor: GameObject) -> GameObject {
    if let Some(p) = PAGE.get().live() { return p; }
    let p = instantiate_free(tor);
    UObject::DontDestroyOnLoad(p);
    let t = p.transform();
    for i in 0..t.childCount() { let c = t.GetChild(i).gameObject(); if !c.name().is("Background") && !c.name().is("CloseButton") { UObject::Destroy(c); } }
    if let Some(close) = t.Find("CloseButton").live().and_then(|c| c.get::<PassiveButton>().live()) {
        close.set_OnClick(Button_ButtonClickedEvent::new());
        UnityEvent(close.OnClick().0).AddListener(unity_action(|| {
            if let Some(p) = PAGE.get().live() { p.SetActive(false); }
            if let Some(tor) = ClientOptionsPatch::popUp().live() { tor.SetActive(true); }
        }));
    }
    PAGE.set(p);
    p
}
fn open() {
    let Some(tor) = ClientOptionsPatch::popUp().live() else { return };
    let p = page(tor);
    match tor.transform().parent().live() { Some(up) => p.transform().SetParent(up), None => { p.transform().SetParent(Transform::NULL); UObject::DontDestroyOnLoad(p); } }
    p.transform().set_localPosition(tor.transform().localPosition());
    AT.set(0);
    draw(p);
    p.SetActive(true);
    tor.SetActive(false);
}
fn draw(p: GameObject) {
    // closed it is inactive, and so is everything on it
    for b in p.all_in_children::<ToggleButtonBehaviour>(true).iter() { UObject::Destroy(b.gameObject()); }
    for t in p.all_in_children::<TextMeshPro>(true).iter() { if t.name().is(TITLE) { UObject::Destroy(t.gameObject()); } }
    fill(p);
}
/// The arrow to another page, below the rows.
fn arrow(page: GameObject, prefab: ToggleButtonBehaviour, font: TMP_FontAsset, sign: &str, x: f32, to: usize) {
    let b = instantiate(prefab, page.transform());
    look(b, ARROW, sign, v3(x, -2.52, -0.5), v2(0.9, 0.4));
    let t = b.Text();
    if font.alive() { t.set_font(font); }
    t.set_fontSizeMin(2.4);
    t.set_fontSizeMax(2.4);
    b.set_onState(false);
    wire(b, move || { AT.set(to); if let Some(p) = PAGE.get().live() { draw(p); } }, |lit| if lit { BLUE_LIT } else { BLUE });
}
fn fill(page: GameObject) {
    // both are made anew by The Other Roles with every menu, a template of our own would lose its font with the scene
    let Some(prefab) = ClientOptionsPatch::buttonPrefab().live().filter(|p| p.Text().alive()) else { return warning!("[UCOptions] no button to copy, the page stays empty") };
    let font = ClientOptionsPatch::titleText().live().map_or_else(|| prefab.Text().font(), |t| t.font());
    let line = |text: &str, size: f32, y: f32| {
        let t = instantiate(prefab.Text(), page.transform());
        t.set_name(TITLE);
        t.set_text(text);
        if font.alive() { t.set_font(font); }
        t.set_enableAutoSizing(false);
        t.set_enableWordWrapping(false);
        t.set_fontSizeMin(size);
        t.set_fontSizeMax(size);
        t.set_fontSize(size);
        t.set_alignment(TextAlignmentOptions::Center);
        t.rectTransform().set_sizeDelta(v2(6.0, 1.2));
        t.transform().set_localPosition(v3(0.0, y, -0.5));
        t.transform().set_localScale(Vector3::ONE);
        t.gameObject().SetActive(true);
    };
    line(&tr("uc.ui.options.nav_title"), 4.0, 2.3);
    let all = switches();
    let pages = all.len().div_ceil(ON_A_PAGE).max(1);
    let at = AT.get().min(pages - 1);
    for (i, s) in all.into_iter().skip(at * ON_A_PAGE).take(ON_A_PAGE).enumerate() {
        let b = instantiate(prefab, page.transform());
        look(b, &format!("{}Toggle", s.title.replace(' ', "")), &s.title, v3(if i % 2 == 0 { -1.17 } else { 1.17 }, 1.3 - (i / 2) as f32 * 0.8, -0.5), v2(2.2, 0.7));
        if font.alive() { b.Text().set_font(font); }
        b.Text().rectTransform().set_sizeDelta(v2(2.0, 2.0));
        b.set_onState((s.get)());
        let this = Gc::new(b);
        let color = move |lit: bool| match (this.onState(), lit) {
            (true, false) => Color::GREEN, (true, true) => Color::rgb(34.0 / 255.0, 139.0 / 255.0, 34.0 / 255.0),
            (false, false) => Color::from(Palette::ImpostorRed()), (false, true) => Color::rgb(139.0 / 255.0, 34.0 / 255.0, 34.0 / 255.0),
        };
        let (this, plain) = (Gc::new(b), color.clone());
        wire(b, move || { (s.set)(!(s.get)()); this.set_onState((s.get)()); this.Background().set_color(plain(false)); }, color);
    }
    if pages > 1 {
        line(&format!("{} / {pages}", at + 1), 2.0, -2.52);
        if at > 0 { arrow(page, prefab, font, "<", -1.17, at - 1); }
        if at + 1 < pages { arrow(page, prefab, font, ">", 1.17, at + 1); }
    }
}
il2::on_test! {
    // ucpage menu, mods, close: the menu of the game, its button "Mod Options...", all closed; ucpage: opens the page, as the button does; ucpage <n>: clicks the switch; then what stands on it
    "ucpage" => |a| {
        if let (Some(m), Some(what)) = (now::hud().and_then(|h| h.GameMenu().live()), a.first().filter(|w| ["menu", "close"].contains(*w))) { if *what == "menu" { m.Open(); } else { m.Close(); if let Some(p) = PAGE.get().live() { p.SetActive(false); } } return what.to_string(); }
        if a == ["mods"] { let b = mod_options(now::hud().map_or(OptionsMenuBehaviour::NULL, |h| h.GameMenu())); return b.map_or("no button".into(), |b| { UnityEvent(b.OnClick().0).Invoke(); "clicked".into() }); }
        if ClientOptionsPatch::popUp().alive() && !PAGE.get().live().is_some_and(engine::active_self) { open(); }
        let Some(p) = PAGE.get().live() else { return "no page".into() };
        let l: Vec<_> = p.all_in_children::<ToggleButtonBehaviour>(true).iter().collect();
        if let Some(b) = a.first().and_then(|n| n.parse::<usize>().ok()).and_then(|n| l.get(n)) { UnityEvent(b.get::<PassiveButton>().OnClick().0).Invoke(); }
        l.iter().map(|b| format!("{}={}", b.Text().text(), b.onState())).collect::<Vec<_>>().join(", ")
    };
}
