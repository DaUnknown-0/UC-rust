//! The Saboteur (Impostor): sabotages one task per meeting, whoever does a step of it dies. Or he lays traps that hold people and let them limp.
//! The crew can search a console and cut the wires. The host decides about the kill.
mod search;
mod traps;
use crate::{attempt, living, murder};
use uc_base::prelude::*;
use tor::{Helpers, MurderAttemptResult};

pub static SABOTEUR: Role = Role::new(Def {
    key: "saboteur", module: 192, draft: 201, on_set: |_, _| { new_tokens(); traps::clear(); }, on_reset: || { S.clear(); traps::clear(); search::close(); }, on_message: receive,
    residue: || { defuse(); SABOTEUR.send(CLEAR, |_| ()); new_tokens(); }, ..Def::IMPOSTOR
});
pub(crate) const VIOLET: Color = Color::rgb(0.72, 0.25, 1.0);
static LIVING: Opt = Opt::new();
static TOKENS: Opt = Opt::new();
static TASK_COST: Opt = Opt::new();
static TRAP_COST: Opt = Opt::new();
static PENALTY: Opt = Opt::new();
static CREW_SEARCHES: Opt = Opt::new();
static CREW_DEFUSES: Opt = Opt::new();
static SEARCH_COOLDOWN: Opt = Opt::new();
static NO_MEDIC: Opt = Opt::new();
static MARK: Cue = Cue::new("saboteur_mark", asset!("saboteur_mark.ogg"));
static ZAP: Cue = Cue::new("saboteur_zap", asset!("saboteur_zap.ogg"));
pub(crate) static SNAP: Cue = Cue::new("saboteur_trap", asset!("saboteur_trap.ogg"));
pub(crate) static ALARM: Cue = Cue::new("saboteur_alarm", asset!("saboteur_alarm.ogg"));
pub(crate) static DEFUSED: Cue = Cue::new("saboteur_defused", asset!("saboteur_defused.ogg"));
pub(crate) static HIT: Cue = Cue::new("saboteur_scanhit", asset!("saboteur_scanhit.ogg"));
pub(crate) static MISS: Cue = Cue::new("saboteur_scanmiss", asset!("saboteur_scanmiss.ogg"));
pub(crate) static WRONG: Cue = Cue::new("saboteur_wirewrong", asset!("saboteur_wirewrong.ogg"));
static TASK_ICON: Icon = Icon::new(asset!("saboteur_sabotage.png"), 115.0);
static SEARCH_ICON: Icon = Icon::new(asset!("saboteur_search.png"), 100.0);
static TASK_LOOP: Frames = art::frames("anim.saboteur_sabotage_f", 115.0);
static SEARCH_LOOP: Frames = art::frames("anim.saboteur_search_f", 100.0);
static TASK: Button = Button::new(Spec {
    click: || if let Some(at) = console(0.0, |_| true).filter(|_| S.tokens.get() >= TASK_COST.num() as i32) { S.pay(&TASK_COST); SABOTEUR.send(SABOTAGED, |w| point(w, at)); sabotaged(at); },
    shown: || SABOTEUR.mine_alive() && S.task.get().is_none() && S.tokens.get() >= TASK_COST.num() as i32, usable: || buttons::i_can_move() && !S.used.get() && living() >= LIVING.num() as usize && console(0.0, |_| true).is_some(),
    meeting_ends: Some(|| ()), icon: Some(&TASK_ICON), frames: Some(&TASK_LOOP), at: Grid::lowerRowCenter, text: "uc.ui.saboteur.button_sabotage", first: || 0.0, ..Spec::NONE
});
static SEARCH: Button = Button::new(Spec {
    click: || if let Some(at) = searchable() { search::open(at); SEARCH.set_cooldown(SEARCH_COOLDOWN.num()); SEARCH.restart(); },
    shown: || SABOTEUR.rate.sel() > 0 && CREW_SEARCHES.bool() && now::in_round() && !now::i_am_dead() && !now::me().is_none_or(role::is_impostor) && !search::is_open(), usable: || buttons::i_can_move() && searchable().is_some(),
    meeting_ends: Some(|| ()), icon: Some(&SEARCH_ICON), frames: Some(&SEARCH_LOOP), at: Grid::lowerRowRight, free_place: true, key: KeyCode::None, text: "uc.ui.saboteur.button_search", first: || 0.0, private: false, ..Spec::NONE
});
// Nightfall gives it the same key in every round.
on_load! { common::link::slot::uc_search_button.set(Some(|| SEARCH.get().map_or(Managed::NULL, |b| b.0))); }
const CLEAR: u8 = 1;
const SABOTAGED: u8 = 2;
const DEFUSE: u8 = 3;
const REQUEST: u8 = 4;
const KILLED: u8 = 5;
const TRAP: u8 = 6;
const CAUGHT: u8 = 7;
const LIMP: u8 = 8;
const USED: u8 = 9;
/// Seconds after the use of a console in which a step of a task counts as done there. A task can close long after.
const FRESH: f32 = 20.0;
/// How far the victim may have walked from it by then.
const NEAR: f32 = 2.0;
/// From here on the search ends by itself.
const TOO_FAR: f32 = NEAR + 0.5;
/// `task`: the sabotaged console. `used`: his kill since the last meeting. `steps`: how far the own tasks were. `last`: the console used last and
/// when. `penalty`: for this kill his cooldown starts later, `hold` until then.
struct State { tokens: Cell<i32>, used: Cell<bool>, task: Cell<Option<Vector2>>, steps: Cell<Option<i32>>, last: Cell<Option<(Vector2, f32)>>, penalty: Cell<u8>, hold: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { tokens: Cell::new(0), used: Cell::new(false), task: Cell::new(None), steps: Cell::new(None), last: Cell::new(None), penalty: Cell::new(NOBODY), hold: Cell::new(0.0) });
impl State {
    fn clear(&self) { self.tokens.set(0); self.used.set(false); self.task.set(None); self.steps.set(None); self.last.set(None); self.penalty.set(NOBODY); self.hold.set(0.0); CONSOLES.take(); }
    fn pay(&self, what: &Opt) { self.tokens.set(self.tokens.get() - what.num() as i32) }
}
fn new_tokens() { S.tokens.set(TOKENS.num() as i32); S.used.set(false); }
fn point(w: MessageWriter, at: Vector2) { w.Write_Single(at.x); w.Write_Single(at.y); }

pub fn create_options() {
    SABOTEUR.options(1410, 6.0);
    let k = Kind::Impostor;
    LIVING.number(1412, k, "Minimum Alive Players For Sabotage Kill", 4.0, 2.0, 10.0, 1.0, SABOTEUR.below());
    TOKENS.number(1413, k, "Saboteur Tokens Per Round", 1.0, 1.0, 5.0, 1.0, SABOTEUR.below());
    TASK_COST.number(1414, k, "Sabotage-Task Token Cost", 1.0, 1.0, 5.0, 1.0, SABOTEUR.below());
    TRAP_COST.number(1415, k, "Trap Token Cost", 1.0, 1.0, 5.0, 1.0, SABOTEUR.below());
    PENALTY.number(1416, k, "Extra Kill Cooldown After Sabotage Kill", 10.0, 0.0, 60.0, 2.5, SABOTEUR.below());
    traps::create_options(k);
    CREW_SEARCHES.on_off(1425, k, "Crew Can Search Tasks", true, SABOTEUR.below());
    CREW_DEFUSES.on_off(1426, k, "Crew Can Defuse Sabotage", true, With { parent: Some(CREW_SEARCHES.opt()), ..With::NONE });
    traps::LIVING.number(1427, k, "Minimum Alive Players For Traps", 3.0, 2.0, 10.0, 1.0, SABOTEUR.below());
    NO_MEDIC.on_off(1428, k, "Saboteur Trap Ignores The Medic Shield", false, SABOTEUR.below());
    SEARCH_COOLDOWN.number(1429, k, "Crew Search Cooldown", 20.0, 0.0, 60.0, 2.5, With { parent: Some(CREW_SEARCHES.opt()), ..With::NONE });
    TASK.open();
    traps::open();
    SEARCH.open();
}

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let at = || v2(r.ReadSingle(), r.ReadSingle());
    let owner = |name| net::require_owner_or_host(sender, SABOTEUR.holder().unwrap_or(PlayerControl::NULL), name);
    let own = |id: u8, name| net::require_owner_or_host(sender, now::player(id).unwrap_or(PlayerControl::NULL), name);
    match what {
        CLEAR => if net::require_host(sender, "Saboteur.Clear") { new_tokens(); },
        SABOTAGED => { let at = at(); if owner("Saboteur.SetSabotagedConsole") { sabotaged(at); } }
        USED => if net::require_host(sender, "Saboteur.KillUsed") { S.used.set(true); },
        // whoever has cut the wires, right there
        DEFUSE => if net::is_host(sender) || net::alive(sender) && !role::is_impostor(sender) && S.task.get().is_none_or(|t| (sender.GetTruePosition() - t).magnitude() <= TOO_FAR + 2.0) || net::require_host(sender, "Saboteur.ClearSabotage") { S.task.set(None); },
        REQUEST => { let (id, at) = (r.ReadByte(), at()); if own(id, "Saboteur.RequestKill") { judge(id, at); } }
        KILLED => { let id = r.ReadByte(); if net::require_host(sender, "Saboteur.KillFx") { killed(id); } }
        TRAP => { let (id, at) = (r.ReadInt32(), at()); if owner("Saboteur.PlaceTrap") { traps::place(id, at); } }
        CAUGHT => { let (id, trap) = (r.ReadByte(), r.ReadInt32()); if own(id, "Saboteur.TriggerTrap") { traps::caught(id, trap); } }
        LIMP => { let on = r.ReadByte() != 0; if owner("Saboteur.SelfLimp") { traps::limp(on); } }
        _ => {}
    }
}

// ---- consoles

struct Consoles { ship: Gc<ShipStatus>, all: Vec<(Gc<Console>, bool)>, looked: f32 }
static CONSOLES: MainCell<RefCell<Option<Consoles>>> = MainCell::new(RefCell::new(None));
const REPAIRS: [TaskTypes; 6] = [TaskTypes::FixLights, TaskTypes::FixComms, TaskTypes::RestoreOxy, TaskTypes::ResetReactor, TaskTypes::ResetSeismic, TaskTypes::StopCharles];
/// The nearest console for tasks around him: `more` beyond its own reach, and `ok`.
fn console(more: f32, ok: impl Fn(Console) -> bool) -> Option<Vector2> {
    let (me, ship) = (now::me()?, ShipStatus::Instance().live()?);
    let mut kept = CONSOLES.borrow_mut();
    let t = engine::time();
    let stale = kept.as_mut().is_none_or(|k| !k.ship.same(ship) || k.all.is_empty() || t - k.looked >= 0.5 && { k.looked = t; !k.all[0].0.alive() });
    if stale {
        let all = UObject::find_all::<Console>(false).iter().filter(|c| c.alive()).map(|c| (Gc::new(c), c.TaskTypes().is_null() || !c.TaskTypes().iter().any(|t| REPAIRS.contains(&t)))).collect();
        *kept = Some(Consoles { ship: Gc::new(ship), all, looked: t });
    }
    let here = me.GetTruePosition();
    let near = kept.as_ref()?.all.iter().filter(|c| c.1 && c.0.alive()).filter_map(|c| {
        let at = c.0.transform().position().xy();
        let far = (at - here).magnitude();
        (far <= c.0.usableDistance().max(1.5) + more).then_some((*c.0, at, far))
    }).collect::<Vec<_>>();
    drop(kept);
    near.into_iter().filter(|c| ok(c.0)).min_by(|a, b| a.2.total_cmp(&b.2)).map(|c| c.1)
}
/// He has a task there.
fn searchable() -> Option<Vector2> {
    let me = now::me().and_then(now::data)?;
    console(0.5, |c| { let (mut can, mut could) = (false, false); guard(std::panic::AssertUnwindSafe(|| c.CanUse(me, &mut can, &mut could))).is_ok() && can })
}
patch! { USES = Console::M_Use, (this: Console); while { SABOTEUR.active() } postfix { if this.alive() { S.last.set(Some((this.transform().position().xy(), engine::time()))); } } }

// ---- the sabotaged task

fn sabotaged(at: Vector2) { S.task.set(Some(at)); if SABOTEUR.mine() { MARK.play_private(0.6); } }
fn defuse() { SABOTEUR.send(DEFUSE, |_| ()); S.task.set(None); }
il2::every_frame! { TICK; while { SABOTEUR.active() || S.hold.get() > 0.0 } {
    victim();
    hold();
    traps::tick();
    if SABOTEUR.living().is_some() { return; }
    // he died: nothing of him goes off any more
    traps::forget();
    if now::am_host() && S.task.get().is_some() { defuse(); }
} }
/// Has he just done a step of the sabotaged task? Then the host has to decide.
fn victim() {
    let me = now::me().filter(|m| S.task.get().is_some() && !now::meeting() && net::alive(*m) && !role::is_impostor(*m));
    let Some(me) = me else { return S.steps.set(None) };
    let steps = me.myTasks().iter().filter(|t| t.alive()).map(|t| match t.cast::<NormalPlayerTask>().some() { Some(n) => n.taskStep(), None => t.IsComplete() as i32 }).sum();
    if S.steps.replace(Some(steps)).is_none_or(|before| steps <= before) { return; }
    let Some((at, _)) = S.last.take().filter(|(_, t)| engine::time() - t <= FRESH) else { return };
    if !S.task.get().is_some_and(|t| (t - at).magnitude() < 0.01) { return; }
    let (id, here) = (me.PlayerId(), me.GetTruePosition());
    SABOTEUR.send(REQUEST, |w| { w.Write_Byte(id); point(w, here); });
    judge(id, here);
}
/// Host: does he die?
fn judge(id: u8, at: Vector2) {
    let Some((task, victim)) = S.task.get().zip(now::player(id)).filter(|_| now::am_host() && SABOTEUR.active() && !S.used.get()) else { return };
    if living() < LIVING.num() as usize || !net::alive(victim) || role::is_impostor(victim) || shields::protected(id) || (at - task).magnitude() > NEAR { return; }
    let Some(saboteur) = SABOTEUR.living() else { return defuse() };
    match attempt(saboteur, victim, false, NO_MEDIC.bool()) {
        MurderAttemptResult::PerformKill => { S.used.set(true); SABOTEUR.send(KILLED, |w| w.Write_Byte(id)); killed(id); murder(saboteur.PlayerId(), id); }
        // the blank of the Pursuer costs him the attempt
        MurderAttemptResult::BlankKill => { S.used.set(true); SABOTEUR.send(USED, |_| ()); }
        _ => return,
    }
    defuse();
}
fn killed(id: u8) {
    S.used.set(true);
    ports::scene_for(id, ports::Scene::SaboteurTask, 5.0, -1);
    if SABOTEUR.mine() { S.penalty.set(id); Helpers::showFlash(Color::rgb(0.6, 0.1, 0.95), 0.5, ""); }
    if let Some(v) = now::player(id) { ZAP.play_at(v.GetTruePosition(), 0.9); zap(v.GetTruePosition(), 14, 0.95, 1.0); }
}
fn kill_cooldown() -> f32 { GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown() }
patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { S.penalty.get() != NOBODY } postfix {
    if !target.alive() || target.PlayerId() != S.penalty.get() { return; }
    S.penalty.set(NOBODY);
    if SABOTEUR.mine() && SABOTEUR.is(this) && PENALTY.num() > 0.0 { S.hold.set(engine::time() + PENALTY.num()); hold(); }
} }
/// The kill cooldown stands still for the time of the penalty. More seconds on the timer would be cut off at the maximum of the game.
fn hold() {
    if S.hold.get() <= 0.0 { return; }
    let Some(me) = SABOTEUR.living().filter(|p| now::mine(*p) && !now::meeting() && engine::time() < S.hold.get()) else { return S.hold.set(0.0) };
    let seconds = kill_cooldown();
    if seconds > 0.0 { me.SetKillTimer(seconds); }
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { SABOTEUR.active() } postfix { new_tokens(); S.task.set(None); S.steps.set(None); traps::clear(); } }

// ---- what one sees

/// Dots that circle around the sabotaged console, for him alone.
struct Marker { go: Gc<GameObject>, dots: Vec<fx::Part> }
impl Drop for Marker { fn drop(&mut self) { if let Some(go) = self.go.live() { UObject::Destroy(go); } } }
static MARKER: MainCell<RefCell<Option<Marker>>> = MainCell::new(RefCell::new(None));
il2::every_frame! { CIRCLE; while { S.task.get().is_some() || MARKER.borrow().is_some() } {
    let Some(at) = S.task.get().filter(|_| SABOTEUR.mine()) else { MARKER.take(); return };
    let mut m = MARKER.borrow_mut();
    if !m.as_ref().is_some_and(|m| m.go.alive()) { let go = fx::root("SaboteurMark", at, -1.3); stream::hide(go); *m = Some(Marker { go: Gc::new(go), dots: fx::parts(go, 8, |_| fx::dot()) }); }
    let Some(m) = m.as_ref() else { return };
    m.go.transform().set_position(at.xy0().with_z(-1.3));
    let t = engine::time();
    let r = 0.32 * (0.85 + 0.15 * (t * 3.2).sin());
    for (i, d) in m.dots.iter().enumerate() {
        let a = t * 1.4 + i as f32 * std::f32::consts::TAU / 8.0;
        d.at(v3(a.cos() * r, a.sin() * r, 0.0));
        d.scale(0.16);
        d.tint(VIOLET.alpha(0.5 + 0.25 * (t * 5.0 + i as f32 * 2.1).sin().abs()));
    }
} }
/// Sparks that rush together, flash and fly on.
fn zap(at: Vector2, count: usize, life: f32, size: f32) {
    const MEET: f32 = 0.2;
    fx::burst(fx::Burst { name: "SaboteurZap", at, z: -1.0, life, count: count + 1, sprite: |i| if i == 0 { fx::spark() } else if i % 3 == 1 { fx::streak() } else { fx::dot() }, additive: true, ..fx::Burst::NONE }, move |parts, t, _| {
        let (time, bloom) = (engine::time(), (1.0 - (t - MEET).abs() * 8.0).max(0.0));
        parts[0].scale((0.5 + bloom * 0.9) * size);
        parts[0].tint(Color::rgb(0.88, 0.62, 1.0).alpha(bloom));
        for (i, p) in parts[1..].iter().enumerate() {
            let n = i as f32;
            let (a, orbit) = (time * (14.0 + n * 1.3) + n * 1.7, 0.15 + 0.45 * (time * 22.0 + n).sin().abs());
            let r = if t < MEET { fx::lerp(0.85 + 0.25 * (i % 5) as f32 / 5.0, orbit, (t / MEET).powi(2)) } else { orbit };
            p.at(v3(a.cos() * r, a.sin() * r, 0.0));
            if i % 3 == 0 { p.turn(a.to_degrees()); }
            p.scale((0.18 + 0.08 * (i % 3) as f32) * size);
            p.tint(VIOLET.alpha((0.4 + 0.6 * (time * 30.0 + n * 2.0).sin().abs()) * if t < MEET { 1.0 } else { 1.0 - (t - MEET) / (1.0 - MEET) }));
        }
    });
}
il2::on_test! {
    // sabo here: the console the own player stands at is sabotaged; search: he searches it; hit: does the next step right; trap: he stands on one; without: how things are
    "sabo" => |a| {
        let at = console(4.0, |_| true);
        match (a.first().copied(), at) {
            (Some("here"), Some(at)) => sabotaged(at),
            (Some("search"), Some(at)) => { if let Some(me) = now::me() { me.NetTransform().RpcSnapTo(at); } search::open(at) }
            (Some("hit"), _) => search::help(),
            (Some("trap"), _) => if let Some(me) = now::me() { traps::place(90, me.GetTruePosition()); },
            _ => {}
        }
        format!("console {:?} tokens {} used {} task {:?} steps {:?} hold {:.1} {} {}", at.map(|t| (t.x, t.y)), S.tokens.get(), S.used.get(), S.task.get().map(|t| (t.x, t.y)), S.steps.get(), (S.hold.get() - engine::time()).max(0.0), traps::state(), search::state())
    };
}
