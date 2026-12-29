//! The Collector (Neutral): relics lie next to the consoles, only he sees them (with an option the Impostors feel them). He picks one up by
//! standing still next to it. With enough of them he wins, at once or, with the other option, when he lives at the end. The crew can add relics
//! by doing tasks. The host lays them out and ends the round.
mod relics;
use uc_base::prelude::*;

pub static COLLECTOR: Role = Role::new(Def {
    key: "collector", module: 209, color: GOLD, draft: 214, transfer: Transfer::OnlyTaken, in_pool: false, passive: || true, crew_tasks: || TASKS.bool(),
    on_set: |p, _| { S.got.set(0); if p.is_none() { relics::clear(); } }, on_reset: reset, on_message: receive, ..Def::NEUTRAL
});
const GOLD: Color = Color::rgb(1.0, 0.78, 0.25);
static LAID: Opt = Opt::new();
static NEEDED: Opt = Opt::new();
static TAKES: Opt = Opt::new();
static WIN: Opt = Opt::new();
static SENSE: Opt = Opt::new();
static SENSE_RANGE: Opt = Opt::new();
static TASKS: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static PER_TASKS: Opt = Opt::new();
static RAISES: Opt = Opt::new();
static LIVING: Opt = Opt::new();
static HUMS: Cue = Cue::new("collector_channel", asset!("collector_channel.ogg"));
static READY: Cue = Cue::new("collector_ready", asset!("collector_ready.ogg"));
static PICKUP: Cue = Cue::new("collector_pickup", asset!("collector_pickup.ogg"));
static FANFARE: Cue = art::sound("collector_win");
static ICON: Icon = Icon::new(asset!("collector_collect.png"), 115.0);
static LOOP: Frames = art::frames("anim.collector_collect_f", 115.0);
const REACH: f32 = 2.0;
static BUTTON: Button = Button::new(Spec {
    click: || {
        if S.takes.take().is_some() { return; } // pressed again: he stops
        let Some(at) = now::me().map(|m| m.GetTruePosition()) else { return };
        if let Some(id) = in_reach(at) { S.takes.set(Some(Taking { id, since: engine::time(), at })); HUMS.play_private(0.6); }
    },
    shown: || COLLECTOR.mine_alive() && !has_all(), usable: || S.takes.get().is_some() || buttons::i_can_move() && now::me().is_some_and(|m| in_reach(m.GetTruePosition()).is_some()),
    icon: Some(&ICON), frames: Some(&LOOP), key: KeyCode::F, text: "uc.ui.collector.button_collect", cooldown: || 1.0, first: || 0.0, meeting_ends: Some(|| S.takes.set(None)), ..Spec::NONE
});
const LAY: u8 = 1;
const TAKE: u8 = 2;
const MORE: u8 = 3;
/// The Other Roles knows nothing of this reason, so nobody else wins with it.
const REASON: i32 = 19;
const TEAM_JACKAL: i32 = 11;
#[derive(Clone, Copy)]
struct Taking { id: u8, since: f32, at: Vector2 }
/// `laid`: at the start, `more`: those that came later. The host only: `begun`, `next` (number of the next relic), `earned`, `look` and `win` (time of the next try).
struct State { got: Cell<u8>, laid: Cell<u8>, more: Cell<u8>, takes: Cell<Option<Taking>>, told: Cell<bool>, begun: Cell<bool>, next: Cell<u8>, earned: Cell<i32>, look: Cell<f32>, win: Cell<f32>, winner: Cell<u8>, reach: RefCell<Option<Reach>> }
type Reach = Option<Box<dyn Fn(Vector2) -> bool>>;
static S: MainCell<State> = MainCell::new(State { got: Cell::new(0), laid: Cell::new(0), more: Cell::new(0), takes: Cell::new(None), told: Cell::new(false), begun: Cell::new(false), next: Cell::new(0), earned: Cell::new(0), look: Cell::new(0.0), win: Cell::new(0.0), winner: Cell::new(NOBODY), reach: RefCell::new(None) });
uc_base::provide! { show_relic = |at| relics::burst(at, true); }
uc_base::provide! { collector_takes_win = || WIN.sel() == 1 && has_all() && COLLECTOR.living().is_some(); }

pub fn create_options() {
    COLLECTOR.options(1580, 6.0);
    let kind = Kind::Neutral;
    LAID.number(1582, kind, "Relics Spawned On The Map", 6.0, 3.0, 8.0, 1.0, COLLECTOR.below());
    NEEDED.number(1583, kind, "Relics Needed To Win", 4.0, 2.0, 8.0, 1.0, COLLECTOR.below());
    TAKES.number(1584, kind, "Collecting Duration", 3.0, 1.0, 8.0, 0.5, COLLECTOR.below());
    WIN.choice(1585, kind, "Collector Win", &["Instantly", "Survive To The End"], COLLECTOR.below());
    SENSE.on_off(1586, kind, "Impostors Sense Nearby Relics", false, COLLECTOR.below());
    SENSE_RANGE.number(1587, kind, "Relic Sense Radius", 5.0, 2.0, 10.0, 1.0, COLLECTOR.below());
    TASKS.on_off(1588, kind, "Collector's Tasks Count For The Crew", false, COLLECTOR.below());
    COOLDOWN.number(1589, kind, "Collect Cooldown", 15.0, 0.0, 60.0, 2.5, COLLECTOR.below());
    PER_TASKS.number(1596, kind, "New Relic Every X Crew Tasks (0 = Off)", 0.0, 0.0, 15.0, 1.0, COLLECTOR.below());
    RAISES.on_off(1597, kind, "Extra Relics Raise The Needed Count", true, COLLECTOR.below());
    LIVING.on_off(1598, kind, "Only Count Living Crews Tasks", false, COLLECTOR.below());
    BUTTON.open();
}
fn reset() {
    for c in [&S.got, &S.laid, &S.more, &S.next] { c.set(0); }
    for c in [&S.look, &S.win] { c.set(0.0); }
    S.takes.set(None);
    S.told.set(false);
    S.begun.set(false);
    S.earned.set(0);
    *S.reach.borrow_mut() = None;
    relics::clear();
}
fn needed() -> u8 {
    let laid = if S.laid.get() > 0 { S.laid.get() } else { LAID.num() as u8 };
    (NEEDED.num() as u8).min(laid) + if RAISES.bool() { S.more.get() } else { 0 }
}
fn has_all() -> bool { COLLECTOR.active() && S.got.get() >= needed() }

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let spot = || Vector2 { x: r.ReadSingle(), y: r.ReadSingle() };
    match what {
        LAY => { let spots: Vec<_> = (0..r.ReadByte()).map(|_| spot()).collect(); if net::require_host(sender, "Collector.Lay") { lay(&spots); } }
        TAKE => { let id = r.ReadByte(); if net::require_owner_or_host(sender, COLLECTOR.holder().unwrap_or(PlayerControl::NULL), "Collector.Take") { taken(id); } }
        MORE => { let (id, at) = (r.ReadByte(), spot()); if net::require_host(sender, "Collector.More") { more(id, at); } }
        _ => {}
    }
}
fn write(w: MessageWriter, at: Vector2) { w.Write_Single(at.x); w.Write_Single(at.y); }
fn lay(spots: &[Vector2]) { relics::clear(); for (i, at) in spots.iter().enumerate() { relics::add(i as u8, *at); } S.laid.set(spots.len() as u8); }
fn more(id: u8, at: Vector2) { relics::add(id, at); relics::burst(at, true); S.more.set(S.more.get() + 1); }
fn taken(id: u8) {
    let Some(at) = relics::take(id) else { return };
    S.got.set(S.got.get() + 1);
    PICKUP.play_at(at, 0.7);
    rlog!("[Collector] relic {id} collected, {} of {}.", S.got.get(), needed());
}

// ---- host

il2::every_frame! { HOST @8; while { COLLECTOR.active() && now::am_host() } {
    let now = engine::time();
    if !S.begun.get() {
        if !now::in_round() { return; }
        S.begun.set(true);
        let spots = pick(LAID.num() as usize);
        if spots.is_empty() { return warning!("[Collector] no consoles on this map, no relics."); }
        COLLECTOR.send(LAY, |w| { w.Write_Byte(spots.len() as u8); for at in &spots { write(w, *at); } });
        S.next.set(spots.len() as u8);
        lay(&spots);
    }
    if WIN.sel() == 0 && now >= S.win.get() && has_all() && COLLECTOR.living().is_some() {
        S.win.set(now + 2.0);
        rlog!("[Collector] has all relics and wins.");
        if let Some(m) = GameManager::Instance().live() { m.RpcEndGame(GameOverReason(REASON), false); }
    }
    let per = PER_TASKS.num() as i32;
    if per <= 0 || now < S.look.get() { return; }
    S.look.set(now + 1.0);
    let Some(done) = GameData::Instance().live().map(|g| if LIVING.bool() { tasks::done_by_living() } else { g.CompletedTasks() }) else { return };
    while S.earned.get() < done / per {
        S.earned.set(S.earned.get() + 1);
        let Some(at) = pick_one() else { return };
        let id = S.next.replace(S.next.get().wrapping_add(1));
        rlog!("[Collector] {done} tasks of the crew: relic {id} is new.");
        COLLECTOR.send(MORE, |w| { w.Write_Byte(id); write(w, at); });
        more(id, at);
    }
} }
patch! { TAKES_WIN = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool); while { COLLECTOR.active() } prefix @HIGH {
    // somebody who wins alone keeps his win
    if now::am_host() && ports::collector_takes_win() && (reason.0 < 10 || reason.0 == TEAM_JACKAL) { rlog!("[Collector] takes the win with reason {}.", reason.0); reason = GameOverReason(REASON); }
    Run
} }

/// The consoles of the map in any order, without those of the sabotages.
fn consoles() -> Vec<Vector2> {
    let mut l: Vec<Vector2> = UObject::find_all::<Console>(false).iter().filter(|c| c.alive()).map(|c| c.transform().position().xy()).filter(|p| !ports::near_critical_spot(*p, 5.0)).collect();
    for i in (1..l.len()).rev() { l.swap(i, round::random(i + 1)); }
    l
}
/// Next to it, where somebody can stand. None: there is no such place.
fn beside(at: Vector2) -> Option<Vector2> {
    let mut reach = S.reach.borrow_mut();
    let near = || { let f = || Random::Range(-0.8, 0.8); Vector2 { x: at.x + f(), y: at.y + f() } };
    match reach.get_or_insert_with(ports::reach_test) { None => Some(near()), Some(ok) => (0..12).map(|_| near()).find(|p| ok(*p)) }
}
const APART: [f32; 4] = [7.0, 5.0, 3.0, 0.0];
/// Up to `count` of the places, as far apart as it goes.
fn spread(places: &[Vector2], count: usize) -> Vec<Vector2> {
    let mut l: Vec<Vector2> = Vec::new();
    for far in APART { for p in places { if l.len() < count && !l.iter().any(|q| q == p || (*q - *p).magnitude() < far) { l.push(*p); } } }
    l
}
fn pick(count: usize) -> Vec<Vector2> {
    let all = consoles();
    let good: Vec<Vector2> = all.iter().copied().filter(|a| beside(*a).is_some()).collect();
    spread(if good.len() >= count { &good } else { &all }, count).into_iter().map(|a| beside(a).unwrap_or(a)).collect()
}
fn pick_one() -> Option<Vector2> {
    let (all, there) = (consoles(), relics::places());
    let far = |far: f32| all.iter().filter(|a| !there.iter().any(|p| (*p - **a).magnitude() < far)).find_map(|a| beside(*a));
    APART.into_iter().find_map(far).or(all.first().copied())
}

// ---- the Collector himself

fn in_reach(from: Vector2) -> Option<u8> { relics::nearest(from).filter(|(_, at)| (*at - from).magnitude() < REACH && places::free_line(from, *at)).map(|(id, _)| id) }
il2::every_frame! { MINE @8; while { COLLECTOR.mine() } {
    if !S.told.get() && has_all() { S.told.set(true); READY.play_private(0.8); }
    aura();
    let Some(t) = S.takes.get() else { return BUTTON.label(&trf("uc.ui.collector.button_relics_count", &[&S.got.get().to_string(), &needed().to_string()])) };
    stay();
    let Some(me) = now::me() else { return };
    let progress = (engine::time() - t.since) / TAKES.num();
    let (moved, gone) = ((me.GetTruePosition() - t.at).magnitude() > 0.5, !relics::there(t.id));
    if moved || gone || now::meeting() || now::i_am_dead() {
        S.takes.set(None);
        if moved { tor::Helpers::showFlash(Color::rgb(1.0, 0.75, 0.2).alpha(0.3), 0.2, ""); } else if gone { tor::Helpers::showFlash(Color::rgb(0.35, 0.55, 1.0).alpha(0.3), 0.2, ""); }
    } else if progress >= 1.0 {
        S.takes.set(None);
        COLLECTOR.send(TAKE, |w| w.Write_Byte(t.id));
        taken(t.id);
        if COOLDOWN.num() > 0.0 { BUTTON.set_cooldown(COOLDOWN.num()); BUTTON.restart(); }
    } else {
        BUTTON.label(&trf("uc.ui.collector.button_collect_progress", &[&((progress * 100.0) as i32).to_string()]));
        if let Some(r) = BUTTON.get().and_then(|b| b.actionButtonRenderer().live()) { r.set_color(Color::WHITE.lerp(GOLD, progress)); }
    }
} }

static AURA: MainCell<RefCell<Option<(Gc<GameObject>, Vec<fx::Part>)>>> = MainCell::new(RefCell::new(None));
/// He has everything and only has to live: a little gold around him, for himself.
fn aura() {
    let me = now::me().filter(|_| WIN.sel() == 1 && has_all() && !now::i_am_dead() && !now::meeting());
    let Some(me) = me else { if let Some((go, _)) = AURA.take() { if go.alive() { UObject::Destroy(*go); } } return };
    il2::frame::stay();
    if AURA.borrow().as_ref().is_none_or(|a| !a.0.alive()) { let go = fx::root("CollectorAura", me.GetTruePosition(), -1.2); stream::hide(go); let l = fx::parts(go, 6, |i| if i % 2 == 0 { fx::dot() } else { fx::spark() }); *AURA.borrow_mut() = Some((Gc::new(go), l)); }
    let (aura, at, t) = (AURA.borrow(), me.GetTruePosition(), engine::time());
    let Some((go, parts)) = aura.as_ref() else { return };
    go.transform().set_position(v3(at.x, at.y, -1.2));
    for (i, p) in parts.iter().enumerate() {
        let i = i as f32;
        let (a, r) = (t * (0.7 + i * 0.11) + i * 1.05, 0.40 + 0.09 * (t * 1.5 + i * 1.7).sin());
        p.at(v3(a.cos() * r, a.sin() * r * 0.75 + 0.05, 0.0));
        p.scale(0.12 + 0.04 * (t * 2.1 + i).sin());
        p.tint(Color::rgb(1.0, 0.86, 0.4).alpha(0.24 + 0.12 * (t * 4.5 + i * 2.3).sin().abs()));
    }
}
// somebody else has the role now, or a new round begins
il2::every_frame! { FADES @16; while { !COLLECTOR.mine() && AURA.borrow().is_some() } { if let Some((go, _)) = AURA.take() { if go.alive() { UObject::Destroy(*go); } } } }

// ---- the end

patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    prefix @LAST { S.winner.set(COLLECTOR.id()); Run }
    postfix @LAST { if won() { if let Some(d) = now::player(S.winner.get()).and_then(now::data) { winners::alone(d, 13); } } }
}
fn won() -> bool { tor::OnGameEndPatch::gameOverReason().0 == REASON }
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { won() } postfix @LAST { winners::banner(this, &tr("uc.ui.collector.win_banner"), GOLD); FANFARE.play(0.85); } }

il2::on_test! { "relics" => |a| {
    // go: next to the first one
    if a.first() == Some(&"go") { if let (Some(p), Some(at)) = (now::me(), relics::places().first()) { p.NetTransform().SnapTo(*at); } }
    if let Some(id) = a.first().and_then(|i| i.parse().ok()) { COLLECTOR.send(TAKE, |w| w.Write_Byte(id)); taken(id); }
    format!("{} of {}: {}", S.got.get(), needed(), relics::places().iter().map(|p| format!("{:.1}/{:.1}", p.x, p.y)).collect::<Vec<_>>().join(" "))
}; }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn far_apart() {
        let row: Vec<Vector2> = (0..20).map(|i| Vector2 { x: i as f32, y: 0.0 }).collect();
        assert_eq!(spread(&row, 3).iter().map(|p| p.x).collect::<Vec<_>>(), [0.0, 7.0, 14.0]);
        assert_eq!(spread(&row, 5).len(), 5);
        assert_eq!(spread(&row[..3], 8).len(), 3);
    }
}
