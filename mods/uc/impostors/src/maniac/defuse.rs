//! The bomb on the table: cut the one right wire that the card describes, then stop the needle in the green zone twice. Mistakes cost seconds.
//! As a joke in the lobby (`gag`) nothing hangs on it.
use super::*;
use crate::saboteur::{ALARM, DEFUSED, HIT, MISS, SNAP, WRONG};

const N: usize = 5;
const KEYS: [&str; N] = ["red", "blue", "yellow", "white", "green"];
const COLORS: [Color; N] = [Color::rgb(0.93, 0.22, 0.2), Color::rgb(0.25, 0.5, 0.98), Color::rgb(1.0, 0.86, 0.2), Color::rgb(0.94, 0.94, 0.94), Color::rgb(0.3, 0.85, 0.35)];
const WRONG_WIRE: f32 = 5.0;
const MISSED: f32 = 3.0;
fn t(key: &str) -> String { tr(&format!("uc.ui.maniac.defuse.{key}")) }
fn tf(key: &str, args: &[&dyn std::fmt::Display]) -> String { trf(&format!("uc.ui.maniac.defuse.{key}"), args) }
fn color(c: usize) -> String { t(&format!("color.{}", KEYS[c])) }

// ---- the card

/// Which wire: colours by number, places from 1.
#[derive(Clone, Copy, Debug)]
enum Rule { Second(usize), Last(usize), Below(usize), Count(usize), Top(usize), Bottom(usize), Neither(usize, usize) }
impl Rule {
    fn any() -> Rule {
        let c = round::random(N);
        match round::random(7) { 0 => Rule::Second(c), 1 => Rule::Last(c), 2 => Rule::Below(c), 3 => Rule::Count(c), 4 => Rule::Top(1 + round::random(N)), 5 => Rule::Bottom(1 + round::random(N)), _ => Rule::Neither(c, (c + 1 + round::random(N - 1)) % N) }
    }
    /// The place counted from 0. None: these wires have no such one.
    fn wire(self, w: &[usize; N]) -> Option<usize> {
        let of = |c| (0..N).filter(move |i| w[*i] == c);
        match self {
            Rule::Second(c) => of(c).nth(1),
            Rule::Last(c) => of(c).last().filter(|_| of(c).count() >= 2),
            Rule::Below(c) => of(c).next().filter(|i| of(c).count() == 1 && i + 1 < N).map(|i| i + 1),
            Rule::Count(c) => of(c).count().checked_sub(1),
            Rule::Top(k) => Some(k - 1),
            Rule::Bottom(k) => Some(N - k),
            Rule::Neither(c, d) => (0..N).find(|i| w[*i] != c && w[*i] != d),
        }
    }
    /// Needs no look at the colours. Two of these would be too easy.
    fn plain(self) -> bool { matches!(self, Rule::Top(_) | Rule::Bottom(_)) }
    fn text(self) -> String {
        match self {
            Rule::Second(c) => tf("rule.second", &[&color(c)]), Rule::Last(c) => tf("rule.last", &[&color(c)]), Rule::Below(c) => tf("rule.below", &[&color(c)]), Rule::Count(c) => tf("rule.count", &[&color(c)]),
            Rule::Top(k) => tf("rule.top", &[&k]), Rule::Bottom(k) => tf("rule.bottom", &[&k]), Rule::Neither(c, d) => tf("rule.neither", &[&color(c), &color(d)]),
        }
    }
}
struct Puzzle { wires: [usize; N], serial: String, card: String, answer: usize }
fn puzzle() -> Puzzle {
    let letter = || b"ABCDEFGHJKLMNPQRSTUVWXYZ"[round::random(24)] as char;
    for _ in 0..500 {
        let wires = std::array::from_fn(|_| round::random(N));
        let digit = [round::random(10), round::random(10), round::random(10)];
        let serial = format!("{}{}{}-{}{}{}", letter(), digit[0], letter(), digit[1], letter(), digit[2]);
        let c = round::random(N);
        let n = wires.iter().filter(|w| **w == c).count();
        let (when, holds) = match round::random(3) { 0 => (tf("cond.none", &[&color(c)]), n == 0), 1 => (tf("cond.two", &[&color(c)]), n >= 2), _ => (t("cond.odd"), digit[2] % 2 == 1) };
        let (yes, no) = (Rule::any(), Rule::any());
        let (Some(a), Some(b)) = (yes.wire(&wires), no.wire(&wires)) else { continue };
        if a == b || yes.plain() && no.plain() { continue; }
        return Puzzle { wires, serial, card: format!("{}\n{}\n\n{}\n{}", tf("if", &[&when]), yes.text(), t("otherwise"), no.text()), answer: if holds { a } else { b } };
    }
    let answer = round::random(N);
    Puzzle { wires: [0, 1, 2, 3, 4], serial: "A1B-2C3".into(), card: Rule::Top(answer + 1).text(), answer }
}

// ---- the game

#[derive(Clone, Copy, PartialEq)]
enum Step { Wires, Needle(usize), Over { until: f32 } }
struct Wire { left: fx::Part, right: fx::Part, light: fx::Part, cut: bool }
struct Game {
    p: Puzzle, gag: bool, step: Step, left: f32, from: f32, zone: f32, offset: f32, board: Board, clicks: Gc<GameObject>,
    title: Line, stage: Line, time: Line, status: Line, hint: Line, card: Line, led: fx::Part, wires: Vec<Wire>, gauge: fx::Part, green: fx::Part, needle: fx::Part,
}
static GAME: MainCell<RefCell<Option<Game>>> = MainCell::new(RefCell::new(None));
const W: f32 = 7.4;
const H: f32 = 4.5;
const HEAD: f32 = 0.55;
const BOX: Vector2 = v2(-1.75, -0.15);
const BOX_SIZE: Vector2 = v2(3.6, 3.3);
const LONG: f32 = 3.0;
const INK: Color = Color::rgb(0.12, 0.1, 0.08);
const DIM: Color = Color::rgb(0.65, 0.67, 0.7);
const GOOD: Color = Color::rgb(0.4, 1.0, 0.5);
const BAD: Color = Color::rgb(1.0, 0.32, 0.25);
fn row(i: usize) -> f32 { BOX.y + 0.9 - i as f32 * 0.45 }
fn gauge_x(k: f32) -> f32 { BOX.x + (k - 0.5) * LONG }

pub fn is_open() -> bool { GAME.borrow().is_some() }
pub fn close() { if GAME.take().is_some() { no_fuse(); } }
pub fn open(seconds: f32, gag: bool) {
    if is_open() || !gag && !MeetingHud::Instance().alive() { return; }
    let Some(b) = Board::open("ManiacDefusePanel", -80.0, W) else { return };
    let (left, middle, right) = (TextAlignmentOptions::Left, TextAlignmentOptions::Center, TextAlignmentOptions::Right);
    let p = puzzle();
    let (top, card_x, card_w) = (H / 2.0, 1.95, 3.1);
    b.rect(Vector3::ZERO, v2(W, H), Color::new(0.06, 0.06, 0.07, 0.97), 0);
    b.frame(v3(0.0, 0.0, -0.005), v2(W, H), 0.035, Color::new(0.9, 0.22, 0.15, 0.95), 10);
    b.rect(v3(0.0, top - HEAD / 2.0, -0.01), v2(W, HEAD), Color::new(0.32, 0.05, 0.04, 0.98), 10);
    let head = top - HEAD / 2.0 - 0.02;
    b.rect(v3(BOX.x, BOX.y, -0.01), BOX_SIZE, Color::rgb(0.17, 0.18, 0.2), 10);
    b.frame(v3(BOX.x, BOX.y, -0.015), BOX_SIZE, 0.03, Color::rgb(0.4, 0.42, 0.45), 10);
    let plate = BOX.y + BOX_SIZE.y / 2.0 - 0.3;
    b.rect(v3(BOX.x - 0.6, plate, -0.02), v2(1.9, 0.34), Color::rgb(0.82, 0.82, 0.78), 15);
    b.line(v3(BOX.x - 0.6, plate - 0.01, -0.1), 1.05, middle).say(&tf("serial", &[&p.serial]), INK);
    let wires = (0..N).map(|i| {
        let y = row(i);
        let light = b.rect(v3(BOX.x, y, -0.015), v2(LONG + 0.3, 0.36), Color::WHITE.alpha(0.0), 11);
        for s in [-1.0, 1.0] { b.rect(v3(BOX.x + s * (LONG / 2.0 + 0.05), y, -0.03), v2(0.16, 0.26), Color::rgb(0.55, 0.56, 0.58), 15); }
        let half = |s: f32| b.rect(v3(BOX.x + s * LONG / 4.0, y, -0.04), v2(LONG / 2.0, 0.13), COLORS[p.wires[i]], 16);
        Wire { left: half(-1.0), right: half(1.0), light, cut: false }
    }).collect();
    b.rect(v3(card_x, BOX.y, -0.01), v2(card_w, BOX_SIZE.y), Color::rgb(0.86, 0.82, 0.68), 10);
    b.line(v3(card_x, BOX.y + BOX_SIZE.y / 2.0 - 0.3, -0.1), 1.3, middle).say(&t("manual"), INK);
    b.rect(v3(card_x, BOX.y + BOX_SIZE.y / 2.0 - 0.55, -0.02), v2(card_w - 0.4, 0.025), INK, 15);
    // while it is there, no click reaches the meeting behind it
    let clicks = GameObject::named("Clicks");
    clicks.transform().SetParent_Transform_Boolean(b.root().transform(), false);
    modal::add_click_only(clicks);
    let g = Game {
        gag, step: Step::Wires, left: seconds.max(5.0), from: engine::time() + 0.6, zone: 0.5, offset: 0.0, clicks: Gc::new(clicks), wires,
        title: b.line(v3(-W / 2.0 + 0.25, head, -0.1), 1.5, left), stage: b.line(v3(0.9, head, -0.1), 1.1, middle), time: b.line(v3(W / 2.0 - 0.25, head, -0.1), 1.9, right),
        status: b.line(v3(BOX.x, BOX.y - BOX_SIZE.y / 2.0 + 0.3, -0.1), 1.15, middle), hint: b.line(v3(0.0, -H / 2.0 + 0.2, -0.1), 0.95, middle),
        card: b.line(v3(card_x, BOX.y - 0.3, -0.1), 1.12, TextAlignmentOptions::TopLeft).wrap(v2(card_w - 0.4, BOX_SIZE.y - 0.9)), led: b.rect(v3(BOX.x + 1.35, plate, -0.02), v2(0.2, 0.2), BAD, 15),
        gauge: b.rect(v3(BOX.x, BOX.y, -0.02), v2(LONG, 0.5), Color::rgb(0.05, 0.05, 0.06), 15), green: b.rect(v3(BOX.x, BOX.y, -0.03), v2(0.6, 0.5), Color::new(0.2, 0.95, 0.3, 0.75), 16), needle: b.rect(v3(BOX.x, BOX.y, -0.05), v2(0.07, 0.8), Color::WHITE, 17),
        board: b, p,
    };
    g.show_gauge(false);
    g.title.say(&t("title"), Color::WHITE);
    g.stage.say(&tf("step", &[&1]), DIM);
    g.card.say(&g.p.card, INK);
    g.hint.say(&tf("hint_wires", &[&WRONG_WIRE]), DIM);
    g.status.say(&t("intro"), BAD);
    g.board.fit();
    if gag { if let Some(c) = now::hud().and_then(|h| h.Chat().live()).filter(|c| c.IsOpenOrOpening()) { c.ForceClosed(); } }
    fuse(0.45);
    ALARM.play(0.6);
    *GAME.borrow_mut() = Some(g);
}
il2::every_frame! { PLAY; while { is_open() } {
    let alive = now::me().and_then(now::data).is_some_and(|d| !d.IsDead());
    let mut said = None;
    let goes_on = GAME.borrow_mut().as_mut().is_some_and(|g| alive && g.board.there() && g.play(&mut said));
    if let Some((ok, gag)) = said { no_fuse(); if !gag { send_result(ok); } }
    if !goes_on { close(); }
} }
on_load! { round::on_clear("ManiacDefuse", close); }

impl Game {
    fn show_gauge(&self, on: bool) { for p in [&self.gauge, &self.green, &self.needle] { p.show(on); } }
    /// False: the panel can go. `said`: how it ended just now.
    fn play(&mut self, said: &mut Option<(bool, bool)>) -> bool {
        let now = engine::time();
        let mouse = self.board.fit();
        let meeting = MeetingHud::Instance().live();
        if let Step::Over { until } = self.step { return now < until && (self.gag || meeting.is_some()); }
        if !self.gag && !meeting.is_some_and(voting) { self.over(false, said); return true; }
        if ports::crash_on_screen() { return true; }
        self.left -= engine::delta_time();
        match self.step { Step::Wires => self.wires(now, mouse), Step::Needle(n) => self.needle(now, n, said), Step::Over { .. } => {} }
        if matches!(self.step, Step::Over { .. }) { return true; }
        if self.left <= 0.0 { self.over(false, said); return true; }
        let (s, hurry) = (self.left.ceil() as i32, self.left <= 10.0);
        self.time.say(&format!("{}:{:02}", s / 60, s % 60), if hurry && now % 0.5 >= 0.3 { BAD } else { Color::WHITE });
        self.led.tint(if now % if hurry { 0.35 } else { 1.0 } < 0.15 { BAD } else { Color::rgb(0.35, 0.08, 0.06) });
        true
    }
    fn over(&mut self, won: bool, said: &mut Option<(bool, bool)>) {
        self.step = Step::Over { until: engine::time() + if won { 1.6 } else { 2.6 } };
        *said = Some((won, self.gag));
        self.clicks.SetActive(false);
        if won { DEFUSED.play(0.8); } else { ALARM.play(0.8); Helpers::showFlash(Color::new(1.0, 0.25, 0.1, 0.45), 0.5, ""); self.time.say("0:00", BAD); }
        let (c, a, b) = if won { (GOOD, "won", "won_line") } else { (BAD, "lost", "lost_line") };
        self.title.say(&t(a), c);
        self.status.say(&t(b), c);
        self.hint.say("", DIM);
    }
    fn wires(&mut self, now: f32, mouse: Vector2) {
        let over = (0..N).find(|i| (mouse.x - BOX.x).abs() < LONG / 2.0 + 0.15 && (mouse.y - row(*i)).abs() < 0.2);
        for (i, w) in self.wires.iter().enumerate() { w.light.tint(Color::WHITE.alpha(if over == Some(i) && !w.cut { 0.13 } else { 0.0 })); }
        if now >= self.from && Input::GetMouseButtonDown(0) { if let Some(i) = over { self.cut(i); } }
    }
    fn cut(&mut self, i: usize) {
        let w = &mut self.wires[i];
        if w.cut { return; }
        w.cut = true;
        let (long, c) = (LONG / 2.0 - 0.22, COLORS[self.p.wires[i]]);
        for (p, s) in [(&w.left, -1.0), (&w.right, 1.0)] { p.at(v3(BOX.x + s * (LONG - long) / 2.0, row(i), -0.04)); p.stretch(long, 0.13); p.tint(Color::rgb(c.r * 0.5, c.g * 0.5, c.b * 0.5)); }
        if let Some(me) = now::me() { SNAP.play_at(me.GetTruePosition(), 0.6); }
        if i == self.p.answer { HIT.play(0.6); return self.start_needle(0); }
        self.left -= WRONG_WIRE;
        WRONG.play(0.6);
        self.status.say(&tf("wrong", &[&WRONG_WIRE]), BAD);
    }
    fn start_needle(&mut self, n: usize) {
        self.step = Step::Needle(n);
        self.offset = Random::value() * 2.0;
        self.from = engine::time() + 0.35;
        for w in &self.wires { for p in [&w.left, &w.right, &w.light] { p.show(false); } }
        self.show_gauge(true);
        self.new_zone(n);
        self.stage.say(&tf("step", &[&(n + 2)]), DIM);
        self.hint.say(&tf("hint_needle", &[&MISSED]), DIM);
        self.status.say(&t("needle"), Color::WHITE);
        self.card.say(&t("needle"), INK);
    }
    /// Half its width and how fast the needle is.
    fn hard(n: usize) -> (f32, f32) { if n == 0 { (0.11, 0.9) } else { (0.07, 1.15) } }
    fn new_zone(&mut self, n: usize) {
        let old = self.zone;
        while (self.zone - old).abs() < 0.2 { self.zone = fx::lerp(0.15, 0.85, Random::value()); }
        self.green.at(v3(gauge_x(self.zone), BOX.y, -0.03));
        self.green.stretch(LONG * Self::hard(n).0 * 2.0, 0.5);
    }
    fn needle(&mut self, now: f32, n: usize, said: &mut Option<(bool, bool)>) {
        let k = board::to_and_fro((now + self.offset) * Self::hard(n).1);
        self.needle.at(v3(gauge_x(k), BOX.y, -0.05));
        let chat = now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| c.IsOpenOrOpening());
        if now >= self.from && board::action(!chat) { self.stop(k, n, said); }
    }
    fn stop(&mut self, k: f32, n: usize, said: &mut Option<(bool, bool)>) {
        if (k - self.zone).abs() <= Self::hard(n).0 {
            HIT.play(0.6);
            if n == 0 { self.start_needle(1) } else { self.over(true, said) }
            return;
        }
        self.left -= MISSED;
        MISS.play(0.6);
        self.status.say(&tf("miss", &[&MISSED]), BAD);
        self.new_zone(n);
        self.from = engine::time() + 0.35;
    }
}
pub fn state() -> String { GAME.borrow().as_ref().map_or("closed".into(), |g| format!("{} left {:.1} wires {:?} answer {}", match g.step { Step::Wires => "wires".into(), Step::Needle(n) => format!("needle {n}"), Step::Over { .. } => "over".into() }, g.left, g.p.wires, g.p.answer)) }
/// Test: does the next step right.
pub fn help() {
    let mut said = None;
    if let Some(g) = GAME.borrow_mut().as_mut() { match g.step { Step::Wires => g.cut(g.p.answer), Step::Needle(n) => g.stop(g.zone, n, &mut said), Step::Over { .. } => {} } }
    if let Some((ok, gag)) = said { no_fuse(); if !gag { send_result(ok); } }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_card_names_the_right_wire() {
        // red blue red green white
        let w = [0, 1, 0, 4, 3];
        assert_eq!([Rule::Second(0), Rule::Last(0), Rule::Count(0), Rule::Top(2), Rule::Bottom(1), Rule::Neither(0, 1), Rule::Below(1)].map(|r| r.wire(&w)), [Some(2), Some(2), Some(1), Some(1), Some(4), Some(3), Some(2)]);
        assert_eq!([Rule::Second(1), Rule::Last(1), Rule::Count(2), Rule::Below(0), Rule::Below(3)].map(|r| r.wire(&w)), [None; 5]);
    }
}
