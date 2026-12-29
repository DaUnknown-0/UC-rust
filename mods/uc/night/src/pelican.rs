//! The Pelican (Neutral): swallows instead of killing. The body is gone at once, only he sees who is in his belly. The first meeting digests them; if
//! he dies before, they come out alive. With one other player left the hunt begins: a public countdown without meetings, reports and vents. Alone at
//! the end he wins, and when the time runs out the other one wins as he would have without him.
use uc_base::prelude::*;
use tor::{Bait, DeadPlayer, GameHistory, Helpers, HudManagerStartPatch as Hud, Lovers, Medium, MurderAttemptResult, Seer, SubmergedCompatibility, TORMapOptions as Ghosts, Tracker};

pub static PELICAN: Role = Role::new(Def {
    key: "pelican", module: 212, color: TEAL, draft: 217, transfer: Transfer::OnlyTaken, in_pool: false, crew_tasks: || TASKS.bool(), candidate: |p| !picks::lover(p),
    extra: |_| Some(vec![round::random(LOOPS.len()) as u8]), on_set: chosen, on_reset: reset, on_message: receive, ..Def::NEUTRAL
});
const TEAL: Color = Color::rgb(0.16, 0.78, 0.74);
const WARN: Color = Color::rgb(1.0, 0.45, 0.15);
static COOLDOWN: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static TASKS: Opt = Opt::new();
static NO_SABOTAGE: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("pelican_swallow.png"), 115.0);
static FULL: Icon = Icon::new(asset!("pelican_belly.png"), 115.0);
static LOOP: Frames = art::frames("anim.pelican_swallow_f", 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || {
        let (Some(me), Some(t)) = (PELICAN.holder(), AIM.get()) else { return };
        if Helpers::checkMurderAttemptAndKill(me, t, false, true, false, false) == MurderAttemptResult::SuppressKill { return; }
        BUTTON.restart();
        AIM.clear();
    },
    shown: || PELICAN.mine_alive(), usable: || AIM.get().is_some() && buttons::i_can_move(), icon: Some(&ICON), frames: Some(&LOOP), at: Grid::upperRowRight, key: KeyCode::Q,
    text: "uc.ui.pelican.button_swallow", cooldown: || COOLDOWN.num(), first: || COOLDOWN.num(), ..Spec::NONE
});
static AIM: Aim = Aim::new(|| PELICAN.mine_alive(), TEAL);
static SWALLOW: Cue = Cue::new("pelican_swallow", asset!("pelican_swallow.ogg"));
static DIGEST: Cue = Cue::new("pelican_digest", asset!("pelican_digest.ogg"));
static RELEASE: Cue = Cue::new("pelican_release", asset!("pelican_release.ogg"));
static CALL: Cue = Cue::new("pelican_call", asset!("pelican_call.ogg"));
static INTRO: Cue = art::sound("pelican_hunt_intro");
static OUTRO: Cue = art::sound("pelican_hunt_end");
static LOOPS: [Cue; 6] = [art::sound("pelican_hunt_music"), art::sound("pelican_hunt_music2"), art::sound("pelican_hunt_music3"), art::sound("pelican_hunt_music4"), art::sound("pelican_hunt_music5"), art::sound("pelican_hunt_music6")];
il2::cfg! { ALLOWED: bool = ("Music", "Pelican Hunt Music", true, "Play the hunt music during the pelican's final chase."); }
const MUSIC: &str = "pelican_hunt";
const START: u8 = 1;
const SYNC: u8 = 2;
const END: u8 = 3;
const REASON: i32 = 32;
const TEAM_JACKAL: i32 = 11;

#[derive(Clone, Copy, PartialEq)]
enum Hunt { Not, Runs { since: f32, end: f32 }, Over }
/// `belly`: who is inside. `bodies`: theirs, hidden. `hide`: bodies that are not there yet, until when. `now`: whom he swallows right now. `last`: where
/// he was seen last. `several`: more than one lived already. `outro`: he is alone, the game ends then.
struct State {
    belly: RefCell<Vec<u8>>, bodies: RefCell<BTreeMap<u8, Held<GameObject>>>, hide: RefCell<(Vec<u8>, f32)>, now: Cell<u8>, last: Cell<Vector2>, tune: Cell<usize>, warm: Cell<bool>,
    hunt: Cell<Hunt>, sync: Cell<f32>, call: Cell<f32>, several: Cell<bool>, outro: Cell<Option<f32>>, win: Cell<f32>, told: Cell<f32>, winner: Cell<u8>, survivor: Cell<u8>,
}
static S: MainCell<State> = MainCell::new(State {
    belly: RefCell::new(Vec::new()), bodies: RefCell::new(BTreeMap::new()), hide: RefCell::new((Vec::new(), 0.0)), now: Cell::new(NOBODY), last: Cell::new(Vector2::ZERO), tune: Cell::new(0), warm: Cell::new(false),
    hunt: Cell::new(Hunt::Not), sync: Cell::new(0.0), call: Cell::new(0.0), several: Cell::new(false), outro: Cell::new(None), win: Cell::new(0.0), told: Cell::new(0.0), winner: Cell::new(NOBODY), survivor: Cell::new(NOBODY),
});

pub fn create_options() {
    let k = Kind::Neutral;
    PELICAN.options(1544, 6.0);
    COOLDOWN.number(1546, k, "Pelican Swallow Cooldown", 27.5, 10.0, 60.0, 2.5, PELICAN.below());
    SECONDS.number(1547, k, "Pelican Hunt Countdown (s)", 60.0, 15.0, 180.0, 5.0, PELICAN.below());
    TASKS.on_off(1548, k, "Pelican Has Tasks", false, PELICAN.below());
    NO_SABOTAGE.on_off(1549, k, "Hunt Phase Also Blocks Sabotage", true, PELICAN.below());
    BUTTON.open();
    AIM.open();
    music::switch(MUSIC, || ALLOWED.get());
}
uc_base::provide! { forget_death = forget_death; hunt = hunted; swallows_death = swallows; }
pub(crate) fn may_kill() -> bool { S.hunt.get() != Hunt::Over }
fn hunted() -> bool { PELICAN.active() && matches!(S.hunt.get(), Hunt::Runs { .. }) }
fn no_sabotage() -> bool { hunted() && NO_SABOTAGE.bool() }
fn alive_count() -> usize { now::players().into_iter().filter(|p| net::alive(*p)).count() }
fn is_bait(p: PlayerControl) -> bool { let l = Bait::bait(); !l.is_null() && l.to_vec().into_iter().any(|b| b.same(p)) }
fn partners(a: PlayerControl, b: u8) -> bool {
    let (Some(one), Some(two)) = (Lovers::lover1().live(), Lovers::lover2().live()) else { return false };
    one.same(a) && two.PlayerId() == b || two.same(a) && one.PlayerId() == b
}
/// The death that is a meal: his own kill, except of the Bait, and the lover who dies along with it.
fn swallows(killer: PlayerControl, target: PlayerControl) -> bool {
    if !PELICAN.active() || !killer.alive() || !target.alive() { return false; }
    if PELICAN.is(killer) { !is_bait(target) } else { killer.same(target) && partners(target, S.now.get()) }
}
fn length(c: &'static Cue, otherwise: f32) -> f32 { c.ready().map(|c| c.length()).filter(|l| *l > 0.1).unwrap_or(otherwise) }

fn chosen(p: Option<PlayerControl>, extra: &[u8]) {
    reset();
    if let Some(p) = p { S.tune.set((extra.first().copied().unwrap_or(p.PlayerId()) as usize) % LOOPS.len()); }
}
fn reset() {
    music::stop(MUSIC);
    leave_belly();
    PAPER.hide(); PICTURE.with(|p| p.show(false)); CLOCK.hide();
    S.belly.borrow_mut().clear(); S.bodies.borrow_mut().clear(); S.hide.borrow_mut().0.clear();
    S.now.set(NOBODY); S.warm.set(false); S.hunt.set(Hunt::Not); S.several.set(false); S.outro.set(None);
    for c in [&S.sync, &S.call, &S.win, &S.told] { c.set(0.0); }
    AIM.clear();
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    match what {
        START => { let s = r.ReadSingle(); if net::require_host(sender, "Pelican.StartHunt") { starts(s); } }
        SYNC => { let s = r.ReadSingle(); if net::require_host(sender, "Pelican.HuntSync") { left(s); } }
        END => if net::require_host(sender, "Pelican.EndHunt") { ends(); },
        _ => {}
    }
}

// ---- the hunt

fn starts(seconds: f32) {
    if !PELICAN.active() || S.hunt.get() != Hunt::Not { return; }
    let t = engine::time();
    S.hunt.set(Hunt::Runs { since: t, end: t + seconds });
    S.call.set(t + 4.0);
    rlog!("[Pelican] the hunt begins, {seconds:.0} seconds.");
    Helpers::showFlash(TEAL, 2.0, tr("uc.ui.pelican.hunt_flash").as_str());
}
fn left(seconds: f32) { if let Hunt::Runs { since, .. } = S.hunt.get() { S.hunt.set(Hunt::Runs { since, end: engine::time() + seconds.max(0.0) }); } }
fn ends() {
    if !matches!(S.hunt.get(), Hunt::Runs { .. }) { return; }
    rlog!("[Pelican] the hunt is over.");
    S.hunt.set(Hunt::Over);
    music::stop(MUSIC);
    CLOCK.hide();
}
il2::every_frame! { ROUND @8; while { PELICAN.active() } {
    let (t, meeting, alive) = (engine::time(), now::meeting(), PELICAN.living().is_some());
    match PELICAN.holder().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected())) {
        Some(p) => if alive { S.last.set(p.GetTruePosition()); },
        None => if !meeting { release(S.last.get()); }
    }
    if !S.warm.replace(true) { music::warm(MUSIC, &INTRO); music::warm(MUSIC, &LOOPS[S.tune.get()]); }
    let running = now::client().is_some_and(|c| c.IsGameStarted());
    if S.outro.get().is_none() {
        if alive_count() >= 2 { S.several.set(true); } else if S.several.get() && alive && running {
            // nobody else is left: the last bars, then the end. Not `Over`: until then no other end may come through the guard
            if matches!(S.hunt.get(), Hunt::Runs { .. }) { S.hunt.set(Hunt::Not); }
            CLOCK.hide();
            S.outro.set(Some(t + length(&OUTRO, 6.0)));
        }
    }
    if matches!(S.hunt.get(), Hunt::Runs { .. }) && !alive { ends(); }
    if now::am_host() { host(t, meeting, alive, running); }
    if meeting { return; }
    if let Some(end) = S.outro.get() { return music::play(MUSIC, &OUTRO, music::Song { prio: 50, volume: 0.6, left: Some((end - t).max(0.0)), looped: false }); }
    let Hunt::Runs { since, end } = S.hunt.get() else { return };
    if t >= S.call.get() { S.call.set(t + 8.0); if let Some(p) = PELICAN.holder() { CALL.play_from(p.GetTruePosition(), 1.0, 6.0, 40.0); } }
    let intro = t < since + length(&INTRO, 9.23);
    music::play(MUSIC, if intro { &INTRO } else { &LOOPS[S.tune.get()] }, music::Song { prio: 50, volume: 0.6, left: Some((end - t).max(0.0)), looped: !intro });
} }
fn host(t: f32, meeting: bool, alive: bool, running: bool) {
    match S.hunt.get() {
        Hunt::Not => if alive && !meeting && running && alive_count() == 2 { let s = SECONDS.num(); PELICAN.send(START, |w| w.Write_Single(s)); starts(s); },
        Hunt::Runs { end, .. } => if t >= end { PELICAN.send(END, |_| ()); ends(); } else if t >= S.sync.get() { S.sync.set(t + 5.0); PELICAN.send(SYNC, |w| w.Write_Single(end - t)); },
        Hunt::Over => {}
    }
    if S.outro.get().is_some_and(|e| t >= e) && t >= S.win.get() {
        S.win.set(t + 2.0);
        rlog!("[Pelican] he is alone and wins.");
        if let Some(m) = GameManager::Instance().live() { m.RpcEndGame(GameOverReason(REASON), false); }
    }
}
// While he lives the crew has not won by votes, and in the hunt nobody has: it goes on until one of the two is left or the time is up.
patch! { GUARD = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool); while { PELICAN.active() && S.hunt.get() != Hunt::Over } prefix @FIRST {
    use GameOverReason as R;
    if !now::am_host() || PELICAN.living().is_none() || reason.0 == REASON || reason == R::HumansByTask || reason == R::ImpostorBySabotage && !no_sabotage() { return Run; }
    let crew = [R::HumansByVote, R::HumansDisconnect].contains(&reason);
    let team = crew || [R::ImpostorByVote, R::ImpostorByKill, R::ImpostorBySabotage, R::ImpostorDisconnect].contains(&reason) || reason.0 == TEAM_JACKAL;
    if !(if alive_count() <= 2 { team } else { crew }) { return Run; }
    if engine::time() >= S.told.get() { S.told.set(engine::time() + 5.0); rlog!("[Pelican] the end with reason {} waits, he still lives.", reason.0); }
    Skip
} }

// ---- the belly

fn hide_body(id: u8) -> bool {
    let Some(b) = places::bodies().into_iter().find(|b| b.ParentId() == id) else { return false };
    b.gameObject().SetActive(false);
    S.bodies.borrow_mut().insert(id, Held::new(b.gameObject()));
    true
}
il2::every_frame! { HIDES; while { !S.hide.borrow().0.is_empty() } {
    let (ids, until) = { let h = S.hide.borrow(); (h.0.clone(), h.1) };
    let rest = if engine::time() > until { Vec::new() } else { ids.into_iter().filter(|id| !hide_body(*id)).collect() };
    S.hide.borrow_mut().0 = rest;
} }
patch! { SWALLOWED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { PELICAN.active() }
    prefix @FIRST { if PELICAN.is(this) && target.alive() && !is_bait(target) { S.now.set(target.PlayerId()); } Run }
    postfix @LOW {
        if !this.alive() || !target.alive() { return; }
        let eaten = now::dead(target) && !PELICAN.is(target) && swallows(this, target);
        if PELICAN.is(target) && now::dead(target) { release(target.GetTruePosition()); }
        if PELICAN.is(this) { S.now.set(NOBODY); }
        if eaten { eat(target); }
    }
}
fn eat(target: PlayerControl) {
    let id = target.PlayerId();
    forget_traces(target);
    { let mut b = S.belly.borrow_mut(); if !b.contains(&id) { b.push(id); } }
    if !hide_body(id) { let mut h = S.hide.borrow_mut(); h.0.push(id); h.1 = engine::time() + 0.5; }
    if PELICAN.mine() || now::mine(target) { SWALLOW.play_at(target.GetTruePosition(), 0.8); }
    rlog!("[Pelican] swallowed {}, {} in the belly.", people::name(target), S.belly.borrow().len());
}
/// Nobody finds a trace of this death: not the Seer, not the Tracker, not the Medium.
fn forget_traces(target: PlayerControl) {
    let at = target.transform().position();
    for l in [Seer::deadBodyPositions(), Tracker::deadBodyPositions()] {
        if let Some(i) = l.to_vec().iter().rposition(|p| (*p - at).sqr_magnitude() < 0.0001) { l.remove_at(i); }
    }
    let l = Medium::futureDeadBodies();
    if l.is_null() { return; }
    let l = tor::List_Tuple_DeadPlayer_Vector3(l);
    let count = l.len() as i32;
    for i in (0..count).rev() {
        let pair = l.get(i as usize).0;
        if pair.is_null() { continue; }
        let d = thunk!("get|System.Tuple{TheOtherRoles.DeadPlayer,UnityEngine.Vector3}|Item1" => DeadPlayer, &pair => &Managed);
        if !d.is_null() && d.player().same(target) { l.remove_at(i as usize); }
    }
}
patch! { EXILED = PlayerControl::M_Exiled, (this: PlayerControl); while { PELICAN.active() } postfix { if PELICAN.is(this) { release(this.GetTruePosition()); } } }
/// He is dead or gone: everybody walks out, around the place where he was.
fn release(at: Vector2) {
    let (ids, bodies) = (S.belly.take(), S.bodies.take());
    S.hide.borrow_mut().0.clear();
    for b in bodies.into_values() { if b.get().alive() { UObject::Destroy(b.get()); } }
    if ids.is_empty() { return; }
    let r = if ids.len() == 1 { 0.0 } else { 0.55 };
    for (i, id) in ids.iter().enumerate() {
        let a = std::f32::consts::TAU * i as f32 / ids.len() as f32;
        out(*id, Vector2 { x: at.x + a.cos() * r, y: at.y + a.sin() * r });
    }
    rlog!("[Pelican] {} came out alive.", ids.len());
    RELEASE.play_at(at, 1.0);
}
fn out(id: u8, at: Vector2) {
    let Some((p, d)) = now::player(id).and_then(|p| Some((p, now::data(p)?))).filter(|(_, d)| !d.Disconnected() && d.IsDead()) else { return };
    let impostor = role::is_impostor(p);
    p.Revive();
    d.set_IsDead(false);
    RoleManager::Instance().SetRole(p, if impostor { RoleTypes::Impostor } else { RoleTypes::Crewmate });
    tasks::recount();
    forget_death(id);
    if now::am_host() { d.MarkDirty(); }
    if !now::mine(p) { return p.transform().set_position(v3(at.x, at.y, at.y / 1000.0)); }
    if SubmergedCompatibility::IsSubmerged() { SubmergedCompatibility::ChangeFloor(at.y > -7.0); }
    p.NetTransform().RpcSnapTo(at);
    Helpers::showFlash(TEAL, 1.5, tr("uc.ui.pelican.freed_flash").as_str());
}
/// Somebody lives again: he must not stay in the list of the dead, and no late report of the Bait comes for him.
fn forget_death(id: u8) {
    ports::poltergeist_revived(id);
    ports::forget_body(id);
    let l = GameHistory::deadPlayers();
    let is = |d: &DeadPlayer| !d.is_null() && d.player().live().is_some_and(|p| p.PlayerId() == id);
    for (i, d) in l.to_vec().iter().enumerate().rev() { if is(d) { l.remove_at(i); } }
    let waits = Bait::active();
    for (d, _) in waits.to_vec() { if is(&d) { waits.remove(&d); } }
}
// a meeting digests them
patch! { DIGESTED = MeetingHud::M_Start, (this: MeetingHud); while { PELICAN.active() } postfix {
    if !S.belly.borrow().is_empty() && PELICAN.mine() { if let Some(m) = now::me() { DIGEST.play_at(m.GetTruePosition(), 0.8); } }
    for b in S.bodies.take().into_values() { if b.get().alive() { UObject::Destroy(b.get()); } }
    S.belly.borrow_mut().clear();
    S.hide.borrow_mut().0.clear();
    PAPER.hide(); PICTURE.with(|p| p.show(false)); CLOCK.hide();
} }
// at the vitals they live
patch! { VITALS = VitalsMinigame::M_Update, (this: VitalsMinigame); while { !S.belly.borrow().is_empty() } postfix {
    let all = this.vitals();
    if all.is_null() { return; }
    for v in all.iter().filter(|v| v.alive() && v.IsDead()) {
        if !v.PlayerInfo().live().is_some_and(|d| !d.Disconnected() && S.belly.borrow().contains(&d.PlayerId())) { continue; }
        v.SetAlive();
        if let (Some(from), Some(to)) = (this.PanelPrefab().live().and_then(|p| p.Background().live()), v.Background().live()) { to.set_sprite(from.sprite()); }
    }
} }

// ---- I am inside: I see what he sees, know nothing a ghost knows, and stay where I am

struct Inside { knew: Cell<Option<[bool; 3]>>, camera: Cell<bool>, held: Cell<bool> }
static ME: MainCell<Inside> = MainCell::new(Inside { knew: Cell::new(None), camera: Cell::new(false), held: Cell::new(false) });
fn i_am_inside() -> bool { PELICAN.active() && !S.belly.borrow().is_empty() && now::me().is_some_and(|m| now::i_am_dead() && S.belly.borrow().contains(&m.PlayerId())) }
fn ghost_knows(k: [bool; 3]) { Ghosts::set_ghostsSeeRoles(k[0]); Ghosts::set_ghostsSeeModifier(k[1]); Ghosts::set_ghostsSeeInformation(k[2]); }
il2::every_frame! { INSIDE @2; while { i_am_inside() || ME.knew.get().is_some() || ME.camera.get() || ME.held.get() } {
    if !i_am_inside() { return leave_belly(); }
    stay();
    let Some(me) = now::me() else { return };
    if ME.knew.get().is_none() { ME.knew.set(Some([Ghosts::ghostsSeeRoles(), Ghosts::ghostsSeeModifier(), Ghosts::ghostsSeeInformation()])); }
    ghost_knows([false; 3]);
    if let (Some(c), Some(p)) = (now::hud().and_then(|h| h.PlayerCam().live()), PELICAN.holder().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected()))) {
        if !UObject(c.Target().0).same(UObject(p.0)) { c.SetTarget(p); }
        ME.camera.set(true);
    }
    if !now::meeting() { ME.held.set(true); if me.moveable() { me.set_moveable(false); } }
} }
fn leave_belly() {
    if let Some(k) = ME.knew.take() { ghost_knows(k); }
    let me = now::me();
    if ME.camera.replace(false) { if let (Some(c), Some(m)) = (now::hud().and_then(|h| h.PlayerCam().live()), me) { c.SetTarget(m); } }
    if ME.held.replace(false) { if let Some(m) = me { m.set_moveable(true); } }
}

// ---- no meeting, no report, no vent, and no sabotage in the hunt

patch! { VENTS = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { hunted() } postfix { unsafe { *can = false; *could = false; } distance = f32::MAX; } }
patch! { ASKS = PlayerControl::M_CmdReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { hunted() } prefix { Skip } }
patch! { REPORTS = PlayerControl::M_ReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { hunted() } prefix @FIRST { Skip } }
patch! { REPORT_BUTTON = ReportButton::M_DoClick, (this: ReportButton); while { hunted() } prefix { Skip } }
patch! { HUD = HudManager::M_Start, (this: HudManager); postfix @LAST {
    // the Mayor calls his meeting past all of that
    let b = Hud::mayorMeetingButton();
    if b.is_null() { return; }
    let usable = b.CouldUse();
    b.set_CouldUse(&net_fn!("ask", | | -> bool { !hunted() && (usable.is_null() || il2::own::ask(&usable)) }));
} }
patch! { EMERGENCY = EmergencyMinigame::M_Update, (this: EmergencyMinigame); while { hunted() } postfix {
    this.StatusText().set_text(&*tr("uc.ui.pelican.hunt_no_meeting"));
    this.NumberText().set_text("");
    this.ClosedLid().gameObject().SetActive(true);
    this.OpenLid().gameObject().SetActive(false);
    this.set_ButtonActive(false);
} }
patch! { SABOTAGE_BUTTON = SabotageButton::M_Refresh, (this: SabotageButton); while { no_sabotage() } postfix { this.SetDisabled(); } }
patch! { MAP = MapBehaviour::M_Show, (this: MapBehaviour, options: MapOptions); while { no_sabotage() || i_am_inside() }
    prefix { if no_sabotage() && !options.is_null() && options.Mode() == MapOptions_Modes::Sabotage { options.set_Mode(MapOptions_Modes::Normal); } Run }
    postfix { if i_am_inside() { this.Close(); } }
}
patch! { SABOTAGE = ShipStatus::M_RpcUpdateSystem, (this: ShipStatus, system: SystemTypes, what: u8); while { no_sabotage() } prefix { if system == SystemTypes::Sabotage { Skip } else { Run } } }

// ---- what he sees in his belly, and the clock for everybody

static PAPER: fx::Badge = fx::Badge::new("PelicanBellyText", v3(-3.95, 0.35, -50.0), 1.25);
static PICTURE: BellyPicture = BellyPicture(MainCell::new(RefCell::new(None)));
struct BellyPicture(MainCell<RefCell<Option<fx::Part>>>);
impl BellyPicture { fn with(&self, f: impl FnOnce(&fx::Part)) { if let Some(p) = &*self.0.borrow() { f(p); } } }
static CLOCK: fx::Badge = fx::Badge::new("PelicanHuntCountdown", v3(0.0, 2.05, -50.0), 2.4).for_all();
static PING: MainCell<Held<Renderer>> = MainCell::new(Held::new(Renderer::NULL));
il2::every_frame! { BELLY @4; while { PELICAN.mine() || PAPER.shown() } {
    if !PELICAN.mine_alive() || now::meeting() { PAPER.hide(); return PICTURE.with(|p| p.show(false)); }
    let inside = S.belly.borrow().clone();
    if !PICTURE.0.borrow().as_ref().is_some_and(|p| p.there()) {
        let Some(h) = now::hud() else { return };
        let p = fx::Part::new(h.gameObject(), "PelicanBellyIcon", FULL.get());
        p.at(v3(-3.95, 0.75, -50.0));
        stream::hide(p.r.get().gameObject());
        *PICTURE.0.borrow_mut() = Some(p);
    }
    PICTURE.with(|p| {
        p.show(true);
        p.scale(0.6 * if inside.is_empty() { 1.0 } else { 1.0 + 0.05 * (engine::time() * 2.2).sin() });
        p.tint(Color::WHITE.alpha(if inside.is_empty() { 0.55 } else { 1.0 }));
    });
    if inside.is_empty() { return PAPER.show(&tr("uc.ui.pelican.belly_empty"), TEAL.alpha(0.6)); }
    stay();
    let names: Vec<String> = inside.iter().take(3).map(|id| now::player(*id).map_or(id.to_string(), people::name)).collect();
    let more = if inside.len() > 3 { trf("uc.ui.pelican.belly_more", &[&(inside.len() - 3).to_string()]) } else { String::new().into() };
    PAPER.show(&format!("{}\n{}{more}", trf("uc.ui.pelican.belly_label", &[&inside.len().to_string()]), names.join(", ")), TEAL);
} }
il2::every_frame! { COUNTDOWN @4; while { hunted() || CLOCK.shown() } {
    let Hunt::Runs { end, .. } = S.hunt.get() else { return CLOCK.hide() };
    if now::meeting() { return CLOCK.hide(); }
    stay();
    let (t, s) = (engine::time(), (end - engine::time()).max(0.0));
    let color = if s > 10.0 { TEAL } else {
        // faster and faster, orange to red
        let k = (t * fx::lerp(3.0, 9.0, 1.0 - s / 10.0)).rem_euclid(2.0);
        WARN.lerp(Color::rgb(1.0, 0.05, 0.05), if k > 1.0 { 2.0 - k } else { k })
    };
    CLOCK.show(&format!("{}  {}:{:02}", tr("uc.ui.pelican.hunt_title"), s as i32 / 60, s as i32 % 60), color);
    let (Some(l), Some(hud)) = (CLOCK.label().live(), now::hud()) else { return };
    // below the lines of the ping, however many there are
    if !PING.get().alive() { if let Some(p) = UObject::find_all::<PingTracker>(false).iter().find_map(|p| p.live()?.text().live()) { PING.set(p.renderer()); } }
    let y = PING.get().live().filter(|r| r.isVisible()).map_or(2.05, |r| { let b = r.bounds(); (hud.transform().InverseTransformPoint(v3(0.0, b.center.y - b.extents.y, 0.0)).y - 0.28).clamp(0.95, 2.05) });
    l.transform().set_localPosition(v3(0.0, y, -50.0));
} }

// ---- the end

fn won() -> bool { tor::OnGameEndPatch::gameOverReason().0 == REASON }
patch! { OVER = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    prefix @LAST {
        S.winner.set(if PELICAN.active() { PELICAN.id() } else { NOBODY });
        S.survivor.set(NOBODY);
        if PELICAN.active() && S.hunt.get() == Hunt::Over {
            for p in now::players().into_iter().filter(|p| net::alive(*p) && !PELICAN.is(*p)) {
                let neutral = uc_base::passive::is_passive(p) || tor::RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().any(|r| !r.is_null() && r.isNeutral());
                if neutral && !Helpers::isKiller(p) { S.survivor.set(p.PlayerId()); }
            }
        }
        Run
    }
    postfix @LAST {
        let Some(bird) = now::player(S.winner.get()).filter(|_| S.winner.get() != NOBODY).and_then(now::data) else { return };
        let l = EndGameResult::CachedWinners();
        if won() { l.clear(); return winners::add(bird); }
        // he has lost, and a harmless Neutral who outlived the hunt has won with the others
        for i in (0..l.iter().count()).rev() { if l.iter().nth(i).is_some_and(|w| winners::is(w, bird)) { l.remove_at(i); } }
        if let Some(d) = now::player(S.survivor.get()).filter(|_| S.survivor.get() != NOBODY).and_then(now::data) { winners::add(d); }
    }
}
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { won() } postfix @LAST { winners::banner(this, &tr("uc.ui.pelican.win_banner"), TEAL); } }

il2::on_test! { "belly" => |a| {
    match a.first().map(|s| s as &str) {
        Some("hunt") => { let s = a.get(1).and_then(|x| x.parse().ok()).unwrap_or(20.0); PELICAN.send(START, |w| w.Write_Single(s)); starts(s); }
        Some("out") => release(S.last.get()),
        _ => {}
    }
    let hunt = match S.hunt.get() { Hunt::Not => "not yet".to_string(), Hunt::Runs { end, .. } => format!("{:.1} left", end - engine::time()), Hunt::Over => "over".into() };
    format!("belly {:?} bodies {:?} hunt {hunt} outro {:?} inside {} alive {}", S.belly.borrow(), S.bodies.borrow().keys().collect::<Vec<_>>(), S.outro.get().map(|e| e - engine::time()), i_am_inside(), alive_count())
}; }
