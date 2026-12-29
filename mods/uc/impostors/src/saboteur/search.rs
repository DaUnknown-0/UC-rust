//! The search of a console: stop the marker in the window, then the answer; when it is sabotaged and the settings allow it, four wires in the
//! right order. For a drunk player everything is faster, and half of the answers are wrong.
use super::*;
use tor::Invert;

static SAFE: Cue = Cue::new("saboteur_safe", asset!("saboteur_safe.ogg"));
const WIRES: usize = 4;
const COLORS: [Color; WIRES] = [Color::rgb(1.0, 0.3, 0.3), Color::rgb(0.4, 0.7, 1.0), Color::rgb(1.0, 0.9, 0.3), Color::rgb(0.5, 1.0, 0.5)];
const GREEN: Color = Color::rgb(0.4, 1.0, 0.5);
/// `Scan`: where the window is and from when a click counts. `Result`: what it says and until when. `Wires`: how many are cut, where the cursor is.
#[derive(Clone, Copy)]
enum Step { Scan { window: f32, from: f32 }, Result { sabotaged: bool, until: f32 }, Wires { cut: usize, cursor: f32 }, Done { until: f32 } }
/// `order[i]`: when the wire i has its turn, from 0.
struct Search { at: Vector2, drunk: bool, since: f32, step: Step, order: [usize; WIRES], board: Board, title: Line, hint: Line, bar: fx::Part, window: fx::Part, marker: fx::Part, cursor: fx::Part, wires: Vec<(fx::Part, Line)> }
static NOW: MainCell<RefCell<Option<Search>>> = MainCell::new(RefCell::new(None));

pub(super) fn is_open() -> bool { NOW.borrow().is_some() }
pub(super) fn close() { NOW.take(); }
fn drunk() -> bool { Invert::meetings() > 0 && Invert::invert().to_vec().into_iter().any(|p| p.alive() && now::mine(p)) }
fn there(at: Vector2) -> bool { S.task.get().is_some_and(|t| (t - at).magnitude() <= 1.0) }
fn row(i: usize) -> f32 { 0.7 - i as f32 * 0.45 }
pub(super) fn open(at: Vector2) {
    let Some(board) = Board::open("SaboteurScanUI", -50.0, 7.0) else { return };
    let middle = TextAlignmentOptions::Center;
    let mut order = [0, 1, 2, 3];
    for i in (1..WIRES).rev() { order.swap(i, round::random(i + 1)); }
    let s = Search {
        at, drunk: drunk(), since: engine::time(), order, step: Step::Scan { window: fx::lerp(0.2, 0.8, Random::value()), from: engine::time() + 0.25 },
        title: board.line(v3(0.0, 1.5, -1.0), 2.4, middle), hint: board.line(v3(0.0, -1.6, -1.0), 1.1, middle),
        bar: board.soft(Vector3::ZERO, v2(4.0, 0.5), Color::new(0.08, 0.08, 0.1, 0.95), 0), window: board.soft(v3(0.0, 0.0, -0.5), v2(0.8, 0.5), Color::new(0.2, 1.0, 0.3, 0.6), 1),
        marker: board.soft(v3(0.0, 0.0, -1.0), v2(0.08, 0.7), Color::WHITE, 2), cursor: board.soft(v3(-1.6, row(0), -1.0), v2(0.5, 0.36), Color::WHITE.alpha(0.35), 2),
        wires: (0..WIRES).map(|i| (board.soft(v3(0.2, row(i), 0.0), v2(3.0, 0.28), COLORS[i], 1), board.line(v3(-1.6, row(i), -1.0), 1.3, middle))).collect(), board,
    };
    s.title.say(&tr("uc.ui.saboteur.scan_title"), Color::rgb(0.7, 0.9, 1.0));
    s.hint.say(&tr("uc.ui.saboteur.scan_hint"), Color::WHITE);
    s.parts(true, false);
    *NOW.borrow_mut() = Some(s);
}
il2::every_frame! { PLAY; while { NOW.borrow().is_some() } {
    let me = now::me().filter(|m| net::alive(*m) && !now::meeting());
    let goes_on = NOW.borrow_mut().as_mut().is_some_and(|s| me.is_some_and(|m| (m.GetTruePosition() - s.at).magnitude() <= TOO_FAR) && !Input::GetKeyDown(KeyCode::Escape) && s.board.there() && s.play());
    if !goes_on { close(); }
} }
// The same key opens the task behind it.
patch! { USE = UseButton::M_DoClick, (this: UseButton); while { is_open() } prefix { Skip } }
impl Search {
    fn parts(&self, scan: bool, wires: bool) {
        for p in [&self.bar, &self.window, &self.marker] { p.show(scan); }
        self.cursor.show(wires);
        for (w, l) in &self.wires { w.show(wires); l.show(wires); }
    }
    /// False: it is over.
    fn play(&mut self) -> bool {
        let t = engine::time();
        let pop = ((t - self.since) / 0.15).clamp(0.0, 1.0);
        let pop = fx::lerp(0.85, 1.0, pop * pop * (3.0 - 2.0 * pop));
        self.board.root().transform().set_localPosition(v3(0.0, 0.3, -50.0));
        self.board.root().transform().set_localScale(v3(pop, pop, pop));
        match self.step {
            Step::Scan { window, from } => self.scan(t, window, from),
            Step::Result { until, .. } if t < until => {}
            Step::Result { sabotaged, .. } => { if !sabotaged || !CREW_DEFUSES.bool() { return false; } self.start_wires(); }
            Step::Wires { cut, cursor } => self.cut(t, cut, cursor + engine::delta_time() * if self.drunk { 4.5 } else { 2.2 }),
            Step::Done { until } => return t < until,
        }
        true
    }
    fn scan(&mut self, t: f32, window: f32, from: f32) {
        let half = if self.drunk { 0.06 } else { 0.12 };
        let x = (board::to_and_fro(t * if self.drunk { 1.7 } else { 1.0 }) + if self.drunk { (t * 40.0).sin() * 0.02 } else { 0.0 }).clamp(0.0, 1.0);
        self.marker.at(v3(x * 4.0 - 2.0, 0.0, -1.0));
        self.window.at(v3(window * 4.0 - 2.0, 0.0, -0.5));
        self.window.stretch(8.0 * half, 0.5);
        if t >= from && board::action(true) { self.stopped(t, x, window, half); }
    }
    fn stopped(&mut self, t: f32, x: f32, window: f32, half: f32) {
        if (x - window).abs() > half { MISS.play(0.6); return self.hint.say(&tr("uc.ui.saboteur.scan_hint_miss"), Color::WHITE); }
        HIT.play(0.6);
        let sabotaged = there(self.at) != (self.drunk && Random::value() < 0.5);
        self.step = Step::Result { sabotaged, until: t + 1.2 };
        self.parts(false, false);
        if sabotaged { ALARM.play(0.8); self.title.say(&tr("uc.ui.saboteur.scan_result_sabotaged"), Color::rgb(1.0, 0.35, 0.2)); } else { SAFE.play(0.8); self.title.say(&tr("uc.ui.saboteur.scan_result_safe"), GREEN); }
        self.hint.say(&if self.drunk { tr("uc.ui.saboteur.scan_hint_drunk") } else { String::new() }, Color::WHITE);
    }
    fn start_wires(&mut self) {
        self.step = Step::Wires { cut: 0, cursor: 0.0 };
        self.parts(false, true);
        self.title.say(&tr("uc.ui.saboteur.wire_title"), Color::rgb(1.0, 0.8, 0.3));
        self.hint.say(&trf("uc.ui.saboteur.wire_hint", &[&WIRES]), Color::WHITE);
        for (i, (_, l)) in self.wires.iter().enumerate() { l.say(&(self.order[i] + 1).to_string(), Color::WHITE); }
    }
    fn cut(&mut self, t: f32, mut cut: usize, cursor: f32) {
        let i = cursor as usize % WIRES;
        self.cursor.at(v3(-1.6, row(i), -1.0));
        if board::action(true) {
            if self.order[i] == cut { cut += 1; SNAP.play_at(self.at, 0.6); }
            else if self.order[i] > cut { cut = 0; WRONG.play(0.6); Helpers::showFlash(Color::new(1.0, 0.2, 0.2, 0.4), 0.25, ""); }
        }
        for (n, (w, l)) in self.wires.iter().enumerate() {
            let gone = self.order[n] < cut;
            w.tint(if gone { Color::new(0.25, 0.25, 0.25, 0.6) } else { COLORS[n] });
            l.show(!gone && (!self.drunk || (t * 18.0 + n as f32).sin() > -0.2));
        }
        self.step = Step::Wires { cut, cursor };
        if cut < WIRES { return; }
        DEFUSED.play(0.8);
        if there(self.at) { defuse(); }
        self.title.say(&tr("uc.ui.saboteur.wire_done"), GREEN);
        self.hint.say("", Color::WHITE);
        self.step = Step::Done { until: t + 0.8 };
    }
}
/// Test: does the next step right.
pub(super) fn help() {
    let mut now = NOW.borrow_mut();
    let Some(s) = now.as_mut() else { return };
    match s.step { Step::Scan { window, .. } => s.stopped(engine::time(), window, window, 0.1), Step::Wires { cut, cursor } if cut < WIRES => s.step = Step::Wires { cut: cut + 1, cursor }, _ => {} }
}
pub(super) fn state() -> String {
    NOW.borrow().as_ref().map_or("no search".into(), |s| match s.step { Step::Scan { window, .. } => format!("scan window {window:.2}"), Step::Result { sabotaged, .. } => format!("result {sabotaged}"), Step::Wires { cut, .. } => format!("wires {cut} order {:?}", s.order), Step::Done { .. } => "done".into() })
}
