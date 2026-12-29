//! Last Words (modifier): the carrier writes a line (N), and at the first meeting after his death it stands in the chat, without a sender.
use common::{input_lock, ui};
use uc_base::prelude::*;

pub static LAST_WORDS: Role = Role::new(Def {
    key: "last_words", module: 222, color: BLUE, base: RoleId(233), candidate: |p| WHO.sel() == 1 || crew(p), on_set: |p, _| {
        forget();
        if p.is_some_and(now::mine) { hint("uc.ui.lastwords.hint_set"); }
    }, on_reset: || { close(); if let Some(h) = HINT.get().live() { UObject::Destroy(h.gameObject()); } HINT.set(TextMeshPro::NULL); forget(); },
    on_message: |what, r, sender| if what == WORDS {
        let (id, text) = (r.ReadByte(), r.ReadString().to_string());
        if net::require_owner_or_host(sender, LAST_WORDS.holder().unwrap_or(PlayerControl::NULL), "LastWords.Words") { apply(id, &text); }
    }, ..Def::MODIFIER
});
const BLUE: Color = Color::rgb(0.45, 0.62, 0.90);
const GREY: Color = Color::rgb(0.7, 0.7, 0.76);
const WORDS: u8 = 1;
static WHO: Opt = Opt::new();
static LONGEST: Opt = Opt::new();
struct Open { root: Gc<GameObject>, body: Gc<TextMeshProUGUI>, count: Gc<TextMeshProUGUI>, buffer: String, caret: bool }
struct State { words: RefCell<String>, posted: Cell<bool>, post_at: Cell<f32>, open: RefCell<Option<Open>>, pinned: Cell<bool>, nameless: Cell<bool>, hid: Cell<bool>, hint_at: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { words: RefCell::new(String::new()), posted: Cell::new(false), post_at: Cell::new(-1.0), open: RefCell::new(None), pinned: Cell::new(false), nameless: Cell::new(false), hid: Cell::new(false), hint_at: Cell::new(0.0) });
static HINT: MainCell<Held<TextMeshPro>> = MainCell::new(Held::new(TextMeshPro::NULL));

pub fn create_options() {
    LAST_WORDS.options(1675, 5.0);
    WHO.choice(1677, Kind::Modifier, "Last Words Can Be", &["Crew Only", "Anyone"], LAST_WORDS.below());
    LONGEST.number(1678, Kind::Modifier, "Last Words Maximum Length", 120.0, 40.0, 200.0, 20.0, LAST_WORDS.below());
}
/// Not an impostor and not a neutral.
pub fn crew(p: PlayerControl) -> bool { !role::is_impostor(p) && role::main_of(p).is_none_or(|i| !i.isNeutral()) }
fn cap() -> usize { (LONGEST.num() as usize).clamp(10, 300) }
fn forget() { S.words.borrow_mut().clear(); S.posted.set(false); S.post_at.set(-1.0); }
/// No line breaks and no markup.
fn clean(text: &str, cap: usize) -> String {
    let t: String = text.chars().filter(|c| !c.is_control() && *c != '<' && *c != '>').collect();
    t.trim().chars().take(cap).collect()
}
fn apply(id: u8, text: &str) { if LAST_WORDS.active() && id == LAST_WORDS.id() { *S.words.borrow_mut() = clean(text, cap()); } }

// ---- the box to write in

fn typing() -> bool { S.open.try_borrow().is_ok_and(|o| o.is_some()) }
fn may_open() -> bool {
    LAST_WORDS.mine_alive() && ShipStatus::Instance().alive() && !now::meeting_or_exile() && !Minigame::Instance().alive() && now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| !c.IsOpenOrOpening())
}
fn open() {
    close();
    let root = ui::canvas("UCLastWordsBox", 9020, false);
    stream::hide(root);
    let part = |parent: GameObject, a: [Vector2; 3], pos: Vector2, size: Vector2, color: Color| { let g = ui::image(parent, "B", ui::solid(), color).gameObject(); ui::place(g, a, pos, size); g };
    let line = |parent: GameObject, text: &str, size: f32, color: Color, align: TextAlignmentOptions| ui::label(parent, text, size, color, ui::FILL, Vector2::ZERO, Vector2::ZERO, align);
    const FOOT: [Vector2; 3] = [v2(0.0, 0.0), v2(1.0, 0.0), v2(0.5, 0.0)];
    let card = part(root, ui::BOTTOM, v2(0.0, 150.0), v2(780.0, 170.0), Color::new(0.08, 0.09, 0.14, 0.96));
    let head = part(card, ui::TOP, v2(0.0, -12.0), v2(-36.0, 30.0), Color::CLEAR);
    line(head, &tr("uc.ui.lastwords.title"), 22.0, BLUE, TextAlignmentOptions::Left).set_fontStyle(FontStyles::Bold);
    let field = part(card, ui::FILL, v2(0.0, -6.0), v2(-36.0, -78.0), Color::WHITE.alpha(0.06));
    let body = line(field, "", 20.0, Color::WHITE, TextAlignmentOptions::TopLeft);
    body.set_margin(Vector4 { x: 10.0, y: 8.0, z: 10.0, w: 8.0 });
    let foot = part(card, FOOT, v2(0.0, 10.0), v2(-36.0, 26.0), Color::CLEAR);
    line(foot, &tr("uc.ui.lastwords.hint_keys"), 14.0, GREY, TextAlignmentOptions::Left);
    let count = line(foot, "", 14.0, GREY, TextAlignmentOptions::Right);
    let buffer = S.words.borrow().clone();
    *S.open.borrow_mut() = Some(Open { root: Gc::new(root), body: Gc::new(body), count: Gc::new(count), buffer, caret: false });
    input_lock::engage(OWNER);
    draw(true);
}
const OWNER: &str = "LastWords";
fn close() {
    let Some(o) = S.open.take() else { return };
    if input_lock::owner() == Some(OWNER) { input_lock::release(); }
    if o.root.alive() { UObject::Destroy(o.root.get()); }
    if S.pinned.replace(false) { if let Some(me) = now::me() { me.set_moveable(true); } }
}
fn draw(always: bool) {
    let caret = engine::time() % 1.0 < 0.5;
    let (body, count, text, letters) = {
        let mut o = S.open.borrow_mut();
        let Some(o) = o.as_mut() else { return };
        if !always && o.caret == caret { return; }
        o.caret = caret;
        (o.body.get(), o.count.get(), format!("{}{}", o.buffer, if caret { "|" } else { " " }), o.buffer.chars().count())
    };
    ui::set_text(body, &text);
    ui::set_text(count, &format!("{letters}/{}", cap()));
}
fn read_keys() {
    if let Some(me) = now::me() { me.set_moveable(false); S.pinned.set(true); }
    let (escape, typed) = input_lock::own(|| (Input::GetKeyDown(KeyCode::Escape), Input::inputString().to_string()));
    if escape { return close(); }
    let Some(mut buffer) = S.open.borrow().as_ref().map(|o| o.buffer.clone()) else { return };
    for c in typed.chars() {
        match c {
            '\u{8}' => { buffer.pop(); }
            '\n' | '\r' => return save(&buffer),
            c if !c.is_control() && c != '<' && c != '>' && buffer.chars().count() < cap() => buffer.push(c),
            _ => {}
        }
    }
    if let Some(o) = S.open.borrow_mut().as_mut() { o.buffer = buffer; }
    draw(!typed.is_empty());
}
fn save(text: &str) {
    let text = clean(text, cap());
    let id = LAST_WORDS.id();
    LAST_WORDS.send(WORDS, |w| { w.Write_Byte(id); w.Write_String(&text); });
    apply(id, &text);
    close();
    hint(if text.is_empty() { "uc.ui.lastwords.cleared" } else { "uc.ui.lastwords.saved" });
}
patch! { KEYS = KeyboardJoystick::M_HandleHud, (); while { typing() } prefix { Skip } }
patch_tor! { ABILITY = tor::CustomButton::M_onClickEvent, (this: tor::CustomButton); while { typing() } prefix { Skip } }

const HINT_LIFE: f32 = 5.0;
fn hint(key: &str) {
    if let Some(old) = HINT.get().live() { UObject::Destroy(old.gameObject()); HINT.set(TextMeshPro::NULL); }
    let Some(hud) = now::hud() else { return };
    let Some(l) = hud.KillButton().live().and_then(|b| b.cooldownTimerText().live()) else { return };
    let t = instantiate(l, hud.transform());
    t.gameObject().set_name("LastWordsHint");
    stream::hide(t.gameObject());
    t.set_text(&tr(key));
    t.set_enableWordWrapping(false);
    t.transform().set_localScale(v3(0.5, 0.5, 0.5));
    t.transform().set_localPosition(t.transform().localPosition() + v3(0.0, 2.0, -69.0));
    t.set_color(BLUE.alpha(0.0));
    t.gameObject().SetActive(true);
    S.hint_at.set(engine::time());
    HINT.set(t);
}

every_frame! { TICK; while { LAST_WORDS.active() || typing() || HINT.get().alive() } {
    if typing() {
        let there = S.open.borrow().as_ref().is_some_and(|o| o.root.alive());
        if !there || !LAST_WORDS.mine_alive() || now::meeting() { close(); } else { read_keys(); }
    } else if LAST_WORDS.mine() && Input::GetKeyDown(KeyCode::N) && may_open() { open(); }
    if let Some(h) = HINT.get().live() {
        let t = engine::time() - S.hint_at.get();
        h.set_color(BLUE.alpha((t / 0.4).clamp(0.0, 1.0) * (1.0 - ((t - (HINT_LIFE - 0.8)) / 0.8).clamp(0.0, 1.0))));
        if t >= HINT_LIFE { UObject::Destroy(h.gameObject()); HINT.set(TextMeshPro::NULL); }
    }
    let at = S.post_at.get();
    if at >= 0.0 && engine::time() >= at {
        S.post_at.set(-1.0);
        if !S.posted.get() && now::meeting() { S.posted.set(true); post(); }
    }
} }

// ---- read out in the meeting, on every client by itself

patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { LAST_WORDS.active() || typing() } postfix {
    close();
    if LAST_WORDS.active() && !S.posted.get() && !S.words.borrow().is_empty() && LAST_WORDS.holder().is_some_and(now::dead) { S.post_at.set(engine::time() + 1.5); }
} }
fn post() {
    let words = S.words.borrow().clone();
    let censor = DataManager::Settings().Multiplayer().CensorChat();
    let words = if censor { BlockedWords::CensorWords(&words, false).to_string() } else { words };
    let (Some(chat), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) else { return };
    S.nameless.set(true);
    let done = guard(|| chat.AddChat(me, &format!("\"{words}\""), true));
    S.nameless.set(false);
    if let Err(e) = done { rlog!("[LastWords] chat: {e}"); }
    tor::Helpers::showFlash(BLUE, 1.2, &tr("uc.ui.lastwords.posted"));
}
// The bubbles are used again and again: the figure has to come back for the next writer.
patch! { BUBBLE = ChatBubble::M_SetName, (this: ChatBubble, name: Str, dead: bool, voted: bool, color: Color); while { S.nameless.get() || S.hid.get() } postfix @LAST {
    let figure = this.Player();
    if S.nameless.get() {
        if this.NameText().alive() { this.NameText().set_text(&tr("uc.ui.lastwords.sender")); this.NameText().set_color(BLUE); }
        if figure.alive() { figure.gameObject().SetActive(false); S.hid.set(true); }
    } else if figure.alive() && !engine::active_self(figure.gameObject()) { figure.gameObject().SetActive(true); }
} }

il2::on_test! {
    // words <text..>: the carrier here saves this text; words box: the box; words chat: the chat of the meeting; words: what is known
    "words" => |a| {
        match a.first() { None => {} Some(&"box") => open(), Some(&"chat") => if let Some(c) = now::hud().and_then(|h| h.Chat().live()) { c.Toggle(); }, Some(_) => save(&a.join(" ")) }
        format!("mine {} words {:?} posted {} due {:.1} box {}", LAST_WORDS.mine(), S.words.borrow(), S.posted.get(), S.post_at.get(), typing())
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_plain_text_is_kept() {
        assert_eq!(super::clean("  it was <b>him</b>\n ", 100), "it was bhim/b");
        assert_eq!(super::clean("äöüß", 3), "äöü");
        assert_eq!(super::clean(" \r\n", 10), "");
    }
}
