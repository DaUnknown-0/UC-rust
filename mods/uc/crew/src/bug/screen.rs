//! What a player sees of the crash: his own screen falls apart, a blue screen, then the text of a computer that starts. He types the code that
//! stands there; the Bug sees the list of the others instead.
use super::{crash, GLITCH};
use crate::pixels::{Dice, Pixels};
use uc_base::prelude::*;

const GLITCHES: f32 = 1.8;
const BLUE: f32 = 3.0;
const SHOWS: f32 = 1.8;
/// A little more time for some than for others.
pub const EXTRA: f32 = 8.0;
const LETTERS: usize = 6;
/// Without those that look alike.
const ALPHABET: &[u8] = b"ACDEFGHJKLMNPQRTUVWXY34679";
const GREY: Color = Color::rgb(0.75, 0.75, 0.75);
const AMBER: Color = Color::rgb(1.0, 0.78, 0.25);
const GOOD: Color = Color::rgb(0.4, 1.0, 0.5);
const BAD: Color = Color::rgb(1.0, 0.35, 0.3);
const WIDE: Vector2 = v2(1920.0, 1080.0);
static WRONG: Cue = Cue::new("saboteur_wirewrong", asset!("saboteur_wirewrong.ogg"));
static STARTS: Cue = Cue::new("saboteur_defused", asset!("saboteur_defused.ogg"));
static FAILS: Cue = Cue::new("saboteur_alarm", asset!("saboteur_alarm.ogg"));

/// Who sits in front of the screen. `Gag`: a joke in the lobby, nobody hears about the result.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Seat { Types, Watches, Gag }
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase { Breaks, Blue, Boots, Over }
#[derive(Clone, Copy, PartialEq, Eq)]
enum Boot { Runs, Done, Failed }
struct Row { id: u8, name: String, boot: Boot }
/// Now and then a letter is wrong or two change places for a moment: just copying what stands there is not enough.
#[derive(Default)]
struct Flicker { wrong: (usize, u8), wrong_until: f32, swap: usize, swap_until: f32 }
type Label = Gc<TextMeshProUGUI>;
struct Screen {
    seat: Seat, phase: Phase, since: f32, seconds: f32, left: f32, next: f32,
    root: Gc<GameObject>, broken: Gc<GameObject>, blue: Gc<GameObject>, bios: Gc<GameObject>,
    /// What stood on the screen before, small.
    before: Vec<Color32>, pixels: Option<Pixels>,
    percent: Label, code: Label, input: Label, status: Label, time: Label, lists: [Label; 2],
    rows: Vec<Row>, wanted: Vec<u8>, typed: Vec<u8>, flicker: Flicker,
    muted: Vec<Gc<AudioSource>>, next_mute: f32,
}
static S: MainCell<RefCell<Option<Screen>>> = MainCell::new(RefCell::new(None));
/// Waits for the end of the frame, to read the screen. `close` says no to it.
static COMING: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static DICE: MainCell<Dice> = MainCell::new(Dice::new());

pub fn open() -> bool { COMING.get() || S.borrow().is_some() }
pub fn play(seconds: f32, seat: Seat) {
    if open() || now::hud().is_none() { return; }
    DICE.stir();
    COMING.set(true);
    close_chat();
    il2::frame::at_end(move || if COMING.replace(false) {
        let new = Screen::new(seconds.max(3.0), seat);
        *S.borrow_mut() = Some(new);
        TICK.wake();
        GLITCH.play(0.8);
    });
}
pub fn close() { COMING.set(false); let old = S.take(); if let Some(mut s) = old { s.sound(); if s.root.alive() { UObject::Destroy(*s.root); } } }
/// Another player has typed his code or not.
pub fn finished(id: u8, ok: bool) {
    let mut s = S.borrow_mut();
    let Some(s) = s.as_mut().filter(|s| s.seat == Seat::Watches) else { return };
    if let Some(r) = s.rows.iter_mut().find(|r| r.id == id && r.boot == Boot::Runs) { r.boot = if ok { Boot::Done } else { Boot::Failed }; s.list(); }
}
fn close_chat() { if let Some(c) = now::hud().and_then(|h| h.Chat().live()) { if c.IsOpenOrOpening() { c.ForceClosed(); } } }
patch! { JOINS = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { close(); } }
patch! { ENDS = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix { close(); Run } }
il2::every_frame! { TICK @16; while { S.borrow().is_some() } {
    stay();
    let go_on = { let mut s = S.borrow_mut(); s.as_mut().is_some_and(Screen::tick) };
    if !go_on { close(); }
} }

fn say(t: &Label, text: &str) { ui::set_text(**t, text) }
fn t(key: &str) -> String { tr(&format!("uc.ui.bug.crash.{key}")) }
fn part(root: GameObject, name: &str, color: Color) -> Gc<GameObject> {
    let i = ui::image(root, name, ui::solid(), color);
    i.set_raycastTarget(true);
    ui::stretch(i.gameObject());
    Gc::new(i.gameObject())
}
/// The picture of this moment, 480 pixels wide.
fn screenshot() -> Option<(usize, usize, Vec<Color32>)> {
    let full = ScreenCapture::CaptureScreenshotAsTexture().live()?;
    let (w, h) = (480, (480 * full.height() / full.width().max(1)).clamp(120, 480));
    let rt = RenderTexture::GetTemporary_Int32_Int32(w, h);
    let active = RenderTexture::active();
    let read = guard(|| {
        Graphics::Blit(full, rt);
        RenderTexture::set_active(rt);
        let small = Texture2D::new_Int32_Int32_TextureFormat_Boolean(w, h, TextureFormat::RGBA32, false);
        small.ReadPixels(Rect::new(0.0, 0.0, w as f32, h as f32), 0, 0);
        let px = small.GetPixels32().slice().to_vec();
        UObject::Destroy(small);
        px
    });
    RenderTexture::set_active(active);
    RenderTexture::ReleaseTemporary(rt);
    UObject::Destroy(full);
    match read { Ok(px) if px.len() == (w * h) as usize => Some((w as usize, h as usize, px)), Ok(_) => None, Err(e) => { warning!("[Bug] no picture of the screen: {e}"); None } }
}
fn noise() -> (usize, usize, Vec<Color32>) { (480, 270, (0..480 * 270).map(|_| { let v = DICE.from(20, 60) as u8; Color32 { r: v, g: v + 10, b: v + 40, a: 255 } }).collect()) }

impl Screen {
    fn new(seconds: f32, seat: Seat) -> Screen {
        let (w, h, before) = screenshot().unwrap_or_else(noise);
        let root = ui::canvas("UCBugCrash", 9100, false);
        modal::add_click_only(root);
        let broken = part(root, "Broken", Color::BLACK);
        let pixels = Pixels::new(*broken, w, h);
        let blue = part(root, "Blue", Color::rgb(0.0, 0.47, 0.84));
        let text = |on: &Gc<GameObject>, s: &str, size, color, x, y, w, h| Gc::new(ui::text(**on, s, size, color, v2(x, y), v2(w, h)));
        text(&blue, ":(", 190.0, Color::WHITE, 200.0, -150.0, 600.0, 260.0);
        text(&blue, &t("line1"), 44.0, Color::WHITE, 200.0, -430.0, 1500.0, 120.0);
        text(&blue, &t("line2"), 44.0, Color::WHITE, 200.0, -540.0, 1500.0, 120.0);
        text(&blue, &t("stop"), 26.0, Color::WHITE, 200.0, -860.0, 1500.0, 50.0);
        let percent = text(&blue, "", 44.0, Color::WHITE, 200.0, -680.0, 1000.0, 70.0);
        let bios = part(root, "Bios", Color::rgb(0.02, 0.02, 0.03));
        let watches = seat == Seat::Watches;
        for (line, color, y) in [("bios", GREY, -90.0), ("line_sector", BAD, -170.0), (if watches { "watch_line" } else { "line_type" }, GREY, -250.0)] { text(&bios, &t(line), 34.0, color, 120.0, y, 1600.0, 50.0); }
        text(&bios, &t(if watches { "watch_hint" } else { "hint" }), 28.0, GREY, 120.0, -960.0, 1600.0, 50.0);
        let time = text(&bios, "", 34.0, GREY, 120.0, -900.0, 800.0, 50.0);
        let middle = |size, color, y, h| { let l = text(&bios, "", size, color, 0.0, y, WIDE.x, h); l.set_alignment(TextAlignmentOptions::Center); l };
        let status = middle(46.0, BAD, if watches { -815.0 } else { -720.0 }, 80.0);
        let rows: Vec<Row> = if !watches { Vec::new() } else {
            now::players().into_iter().filter(|p| net::alive(*p) && !now::mine(*p)).map(|p| Row { id: p.PlayerId(), name: people::name(p).replace(['<', '>'], ""), boot: Boot::Runs }).collect()
        };
        let (mut code, mut input, mut lists) = (Label::default(), Label::default(), [Label::default(), Label::default()]);
        if watches {
            let size = if rows.len() > 16 { 28.0 } else { 34.0 };
            lists = [120.0, 980.0].map(|x| { let l = text(&bios, "", size, Color::WHITE, x, -330.0, 820.0, 480.0); l.set_enableWordWrapping(false); l });
        } else { code = middle(110.0, Color::WHITE, -380.0, 150.0); input = middle(80.0, AMBER, -560.0, 120.0); }
        blue.SetActive(false);
        bios.SetActive(false);
        let now = engine::time();
        let mut s = Screen {
            seat, phase: Phase::Breaks, since: now, seconds, left: 0.0, next: 0.0, root: Gc::new(root), broken, blue, bios, before, pixels: Some(pixels), percent, code, input, status, time, lists, rows,
            wanted: (0..LETTERS).map(|_| DICE.of(ALPHABET)).collect(), typed: Vec::new(), flicker: Flicker::default(), muted: Vec::new(), next_mute: 0.0,
        };
        s.draw(0.0);
        s.silence(now);
        s
    }
    /// The music stops with the picture.
    fn silence(&mut self, now: f32) {
        if now < self.next_mute { return; }
        self.next_mute = now + 0.4;
        let Some(music) = SoundManager::instance().live().and_then(|m| m.MusicChannel().live()) else { return };
        for a in UObject::find_all::<AudioSource>(false).iter().filter(|a| a.alive() && !a.mute() && a.outputAudioMixerGroup().same(music)) { a.set_mute(true); self.muted.push(Gc::new(a)); }
    }
    fn sound(&mut self) { for a in self.muted.drain(..) { if a.alive() { a.set_mute(false); } } }
    fn go(&mut self, phase: Phase, now: f32) { self.phase = phase; self.since = now; }

    /// False: it is over.
    fn tick(&mut self) -> bool {
        let gag = self.seat == Seat::Gag;
        if !self.root.alive() || now::me().is_none() || !gag && (!now::meeting() || now::i_am_dead()) { return false; }
        close_chat();
        let now = engine::time();
        let age = now - self.since;
        match self.phase {
            Phase::Breaks => {
                self.silence(now);
                let p = age / GLITCHES;
                if p >= 1.0 {
                    self.broken.SetActive(false);
                    self.blue.SetActive(true);
                    self.pixels = None;
                    self.before = Vec::new();
                    self.go(Phase::Blue, now);
                    GLITCH.play(0.8);
                } else if now >= self.next {
                    self.next = now + fx::lerp(0.09, 0.03, p);
                    self.draw(p);
                    if DICE.chance(0.3) { GLITCH.play(0.2); }
                }
            }
            Phase::Blue => {
                self.silence(now);
                let p = (age / BLUE).min(1.0);
                say(&self.percent, &trf("uc.ui.bug.crash.progress", &[&percent(p).to_string()]));
                if p >= 1.0 {
                    self.blue.SetActive(false);
                    self.bios.SetActive(true);
                    self.sound();
                    self.left = self.seconds + if gag { 0.0 } else { DICE.unit() * EXTRA };
                    self.go(Phase::Boots, now);
                    self.list();
                }
            }
            Phase::Boots => {
                self.left -= engine::delta_time();
                if self.seat != Seat::Watches && self.type_code() { return true; }
                if self.left <= 0.0 { self.finish(self.seat == Seat::Watches); return true; }
                say(&self.time, &trf("uc.ui.bug.crash.time", &[&(self.left.ceil() as i32).to_string()]));
                self.time.set_color(if self.left > 3.0 || now % 0.5 < 0.3 { GREY } else { BAD });
            }
            Phase::Over => return age < SHOWS,
        }
        true
    }
    /// True: the last letter was right.
    fn type_code(&mut self) -> bool {
        for c in input_lock::own(|| Input::inputString().to_string()).chars() {
            if c == '\u{8}' { self.typed.pop(); continue; }
            if !c.is_ascii_alphanumeric() || self.typed.len() >= LETTERS { continue; }
            self.typed.push(c.to_ascii_uppercase() as u8);
            if self.typed.len() < LETTERS { continue; }
            if self.typed == self.wanted { self.finish(true); return true; }
            self.typed.clear();
            say(&self.status, &t("wrong"));
            WRONG.play(0.6);
        }
        let shown = self.shown_code(engine::time());
        say(&self.code, &spaced(&shown, " ", "  -  "));
        let mut typed = self.typed.clone();
        typed.resize(LETTERS, b'_');
        say(&self.input, &format!("> {}", spaced(&typed, " ", "  ")));
        false
    }
    fn shown_code(&mut self, now: f32) -> Vec<u8> {
        let (f, mut c) = (&mut self.flicker, self.wanted.clone());
        if now >= f.wrong_until && DICE.chance(0.06) { f.wrong = (DICE.below(LETTERS), DICE.of(ALPHABET)); f.wrong_until = now + 0.12; }
        if now >= f.swap_until && DICE.chance(0.025) { f.swap = DICE.below(LETTERS - 1); f.swap_until = now + 0.18; }
        if now < f.swap_until { c.swap(f.swap, f.swap + 1); }
        if now < f.wrong_until { c[f.wrong.0] = f.wrong.1; }
        c
    }
    fn finish(&mut self, ok: bool) {
        self.go(Phase::Over, engine::time());
        say(&self.time, "");
        say(&self.status, &t(if ok { "ok" } else { "fail" }));
        self.status.set_color(if ok { GOOD } else { BAD });
        if self.seat == Seat::Watches { return; }
        say(&self.code, "");
        say(&self.input, "");
        if ok { STARTS.play(0.8); } else { FAILS.play(0.8); }
        if self.seat == Seat::Types { crash::typed(ok); }
    }
    /// The players and how far they are, in two columns.
    fn list(&self) {
        let half = self.rows.len().div_ceil(2);
        for (i, l) in self.lists.iter().enumerate().filter(|(_, l)| l.alive()) {
            let lines: Vec<String> = self.rows.iter().skip(i * half).take(half).map(|r| {
                let (key, color) = match r.boot { Boot::Runs => ("watch_running", "FFC740"), Boot::Done => ("watch_ok", "66FF80"), Boot::Failed => ("watch_fail", "FF594D") };
                format!("{}   <color=#{color}>{}</color>", r.name, t(key))
            }).collect();
            say(l, &lines.join("\n"));
        }
    }
    fn draw(&mut self, p: f32) { if let Some(px) = &mut self.pixels { shatter(&DICE, &self.before, px, p); px.show(); } }
}
/// It jumps in tens and stops at 97 for a while, as such screens do.
fn percent(p: f32) -> i32 { ((p.powf(1.7) * 10.0) as i32 * 10 + if p > 0.35 { 7 } else { 0 }).min(100) }
fn spaced(letters: &[u8], gap: &str, middle: &str) -> String {
    let mut s = String::new();
    for (i, c) in letters.iter().enumerate() { s.push(*c as char); if i + 1 < letters.len() { s.push_str(if i == 2 { middle } else { gap }); } }
    s
}

const fn c32(r: u8, g: u8, b: u8) -> Color32 { Color32 { r, g, b, a: 255 } }
const STREAKS: [Color32; 6] = [c32(240, 110, 40), c32(240, 110, 40), c32(225, 70, 45), c32(120, 190, 255), c32(230, 110, 190), c32(240, 220, 120)];
const BLOCKS: [Color32; 5] = [c32(60, 210, 160), c32(60, 210, 160), c32(80, 230, 120), c32(230, 110, 190), c32(240, 110, 40)];
/// The picture turns blue and falls into bands, streaks and blocks, more and more while `p` goes from 0 to 1.
fn shatter(dice: &Dice, before: &[Color32], to: &mut Pixels, p: f32) {
    let (w, h, px) = (to.w, to.h, &mut to.px);
    let blue = 0.1 + 0.85 * p * p;
    let most = ((w as f32 * 0.3 * p * p) as i32).max(1);
    let (mut band, mut shift) = (0, 0);
    for (row, old) in px.chunks_mut(w).zip(before.chunks(w)) {
        if band == 0 { band = dice.from(1, 15); shift = if dice.chance(0.1 + 0.6 * p) { dice.from(-most, most + 1) } else { 0 }; }
        band -= 1;
        let k = shift.rem_euclid(w as i32) as usize;
        let (left, right) = row.split_at_mut(k);
        for (to, from) in left.iter_mut().zip(&old[w - k..]).chain(right.iter_mut().zip(&old[..w - k])) {
            let l = (from.r as f32 * 0.3 + from.g as f32 * 0.59 + from.b as f32 * 0.11) / 255.0;
            let mix = |a: u8, b: f32| (a as f32 + (b - a as f32) * blue) as u8;
            *to = c32(mix(from.r, 10.0 + 70.0 * l), mix(from.g, 60.0 + 120.0 * l), mix(from.b, 150.0 + 105.0 * l));
        }
    }
    let longest = (12.0 + w as f32 * 0.7 * p) as i32;
    for _ in 0..(20.0 + 1400.0 * p * p) as usize {
        let (x, y, len) = (dice.below(w), dice.below(h), dice.from(4, longest) as usize);
        let c = if dice.chance(0.06 + 0.12 * p) { dice.of(&STREAKS) } else { let (o, k) = (px[y * w + x], dice.between(0.75, 1.3)); let f = |v: u8| (v as f32 * k).min(255.0) as u8; c32(f(o.r), f(o.g), f(o.b)) };
        for y in y..(y + if dice.chance(0.2) { 2 } else { 1 }).min(h) { px[y * w + x..y * w + (x + len).min(w)].fill(c); }
    }
    for _ in 0..(2.0 + 30.0 * p) as usize {
        let (bw, bh, bx, by) = (dice.from(6, 28) as usize, dice.from(4, 18) as usize, dice.below(w), dice.below(h));
        let (copy, sx, sy) = (dice.chance(0.5), dice.below(w), dice.below(h));
        let c = dice.of(&BLOCKS);
        for y in 0..bh.min(h - by) { for x in 0..bw.min(w - bx) {
            px[(by + y) * w + bx + x] = if copy { px[(sy + y) % h * w + (sx + x) % w] } else if x % 3 == 0 || y % 3 == 0 { c32(c.r / 2, c.g / 2, c.b / 2) } else { c };
        } }
    }
    for _ in 0..(25.0 * p) as usize {
        let (x, y, len) = (dice.below(w), dice.below(h), dice.from(2, 10) as usize);
        let c = if dice.chance(0.5) { c32(230, 240, 255) } else { dice.of(&STREAKS) };
        for y in y..(y + len).min(h) { px[y * w + x] = c; }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texts() {
        assert_eq!((spaced(b"ABCDEF", " ", "  -  "), spaced(b"AB", " ", "-")), ("A B C  -  D E F".into(), "A B".into()));
        assert_eq!((percent(0.0), percent(1.0)), (0, 100));
        assert!((0..=100).all(|i| (0..=100).contains(&percent(i as f32 / 100.0))));
    }
}
