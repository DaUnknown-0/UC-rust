//! The Auditor (Impostor): every task a living crewmate finishes lands on his list. When he does the same task himself in time, the crewmate
//! has to do it again. The more he takes back, the faster he can kill.
//!
//! His own copies exist only on his client: nobody has to know about tasks of an Impostor. The victim gets a really new list from the host
//! (`RpcSetTasks`, the server sees it too) and reports by himself what he had done of the others.
use uc_base::prelude::*;
use std::fmt::Write;
use common::written::written;
use tor::{CustomOptionHolder, Helpers, RoleInfo};

pub static AUDITOR: Role = Role::new(Def { key: "auditor", module: 214, draft: 218, on_set: set, on_reset: reset, on_message: receive, ..Def::IMPOSTOR });
const PANEL: Color = Color::rgb(1.0, 0.86, 0.5);
const WARN: Color = Color::rgb(1.0, 0.35, 0.3);
const HOLD: Color = Color::rgb(0.55, 0.95, 0.6);
static MOST: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static SLOWEST: Opt = Opt::new();
static FASTEST: Opt = Opt::new();
static FULL: Opt = Opt::new();
static NAMES: Opt = Opt::new();
static NO_SNITCH: Opt = Opt::new();
static NOTICE: Opt = Opt::new();
static VISUAL: Opt = Opt::new();
static STAMP: Cue = Cue::new("auditor_stamp", asset!("auditor_stamp.ogg"));
static REVERT: Cue = Cue::new("auditor_revert", asset!("auditor_revert.ogg"));
const ADD: u8 = 1;
const DROP: u8 = 2;
const REVERTED: u8 = 3;
const ASK: u8 = 4;
const LOCK: u8 = 5;
const TOO_MANY: u8 = 6;
/// The numbers of his copies start here; no real task has one like that.
const COPIES: u32 = 5000;

/// `left` stands still while he works on it (`locked`). `copy`: his own task, on his client only; `line`: its text and the step it belongs to.
struct Entry { id: u8, victim: u8, task: u32, left: f32, locked: bool, copy: Gc<NormalPlayerTask>, line: Option<((i32, bool), String)> }
static LIST: MainCell<RefCell<Vec<Entry>>> = MainCell::new(RefCell::new(Vec::new()));
static NEXT: MainCell<Cell<u8>> = MainCell::new(Cell::new(0));
static REVERTS: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
/// When the list was full last.
static OVERFLOW: MainCell<Cell<f32>> = MainCell::new(Cell::new(f32::MIN));
static TELL: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
static LAST: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));

pub fn create_options() {
    AUDITOR.options(1600, 6.0);
    let k = Kind::Impostor;
    let steps = |from: f32, step: f32, n: usize| (0..n).map(|i| ((from + step * i as f32) * 100.0).round() / 100.0).collect::<Vec<f32>>();
    MOST.number(1602, k, "Stolen Tasks Kept At Once", 3.0, 1.0, 8.0, 1.0, AUDITOR.below());
    SECONDS.number(1603, k, "Stolen Task Lifetime", 90.0, 30.0, 300.0, 10.0, AUDITOR.below());
    SLOWEST.number_from(1604, k, "Kill Cooldown Multiplier At 0 Reverts", &steps(0.5, 0.1, 26), 15, AUDITOR.below());
    FASTEST.number_from(1605, k, "Kill Cooldown Multiplier At Full Reverts", &steps(0.25, 0.05, 36), 5, AUDITOR.below());
    FULL.number(1606, k, "Reverts For Full Effect", 8.0, 1.0, 20.0, 1.0, AUDITOR.below());
    NAMES.on_off(1607, k, "Auditor Sees Who Completed The Task", true, AUDITOR.below());
    NO_SNITCH.on_off(1608, k, "Auditor Cannot Guess The Snitch", true, AUDITOR.below());
    NOTICE.choice(1609, k, "Victim Notification", &["Immediately", "At The Next Meeting", "Off"], AUDITOR.below());
    VISUAL.on_off(1599, k, "Auditor Can Steal Visual Tasks", false, AUDITOR.below());
    guess::hide(RoleInfo::snitch, || AUDITOR.mine() && NO_SNITCH.bool());
}
fn set(p: Option<PlayerControl>, _: &[u8]) { REVERTS.set(0); clear(); if p.is_some() && AUDITOR.mine() { no_other_tasks(); } }
fn reset() { REVERTS.set(0); NEXT.set(0); OVERFLOW.set(f32::MIN); TELL.set(false); AGAIN.take(); HALF.take(); clear(); PAPER.hide(); }
fn clear() { for e in LIST.take() { destroy(*e.copy); } }
/// How much slower (over 1) or faster than usual his kill timer runs down.
fn factor() -> f32 { fx::lerp(SLOWEST.num(), FASTEST.num(), REVERTS.get() as f32 / FULL.num().max(1.0)) }

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = if what == TOO_MANY { 0 } else { r.ReadByte() };
    let owner = || net::require_owner_or_host(sender, AUDITOR.holder().unwrap_or(PlayerControl::NULL), "Auditor");
    match what {
        ADD => { let e = (r.ReadByte(), r.ReadByte(), r.ReadUInt32(), r.ReadSingle()); if net::require_host(sender, "Auditor.Add") { add(id, e.0, e.1, e.2, e.3); } }
        DROP => if net::require_host(sender, "Auditor.Drop") { take(id); },
        REVERTED => { let victim = r.ReadByte(); let keep: Vec<u32> = (0..r.ReadByte()).map(|_| r.ReadUInt32()).collect(); if net::require_host(sender, "Auditor.Reverted") { reverted(id, victim, &keep); } }
        ASK => if now::am_host() && owner() { revert(id); },
        LOCK => { let on = r.ReadBoolean(); if owner() { lock(id, on); } }
        TOO_MANY => if net::require_host(sender, "Auditor.Overflow") { OVERFLOW.set(engine::time()); },
        _ => {}
    }
}
fn has(id: u8) -> bool { LIST.borrow().iter().any(|e| e.id == id) }
fn add(id: u8, victim: u8, kind: u8, task: u32, left: f32) {
    if has(id) { return; }
    let mine = AUDITOR.mine();
    let copy = if mine { copy_of(kind, id) } else { NormalPlayerTask::NULL };
    LIST.borrow_mut().push(Entry { id, victim, task, left, locked: false, copy: Gc::new(copy), line: None });
    if mine { STAMP.play_private(0.6); }
}
fn take(id: u8) -> Option<Entry> {
    let e = { let mut l = LIST.borrow_mut(); let i = l.iter().position(|e| e.id == id)?; l.remove(i) };
    destroy(*e.copy);
    Some(e)
}
fn lock(id: u8, on: bool) { if let Some(e) = LIST.borrow_mut().iter_mut().find(|e| e.id == id) { e.locked = on; } }
/// Host
fn drop_entry(id: u8) { AUDITOR.send(DROP, |w| w.Write_Byte(id)); take(id); }

// ---- the host: what comes onto the list and what goes

/// Everybody sees these happen: taking one back would say that it was real, and who did it.
fn visual(kind: u8) -> bool {
    let o = GameOptionsManager::Instance().CurrentGameOptions();
    if o.is_null() || !o.GetBool(BoolOptionNames::VisualTasks) { return false; }
    ShipStatus::Instance().GetTaskById(kind).live().is_some_and(|t| matches!(t.TaskType(), TaskTypes::SubmitScan | TaskTypes::ClearAsteroids | TaskTypes::PrimeShields | TaskTypes::EmptyGarbage | TaskTypes::EmptyChute))
}
patch! { DONE = PlayerControl::M_CompleteTask, (this: PlayerControl, task: u32); while { AUDITOR.active() && now::am_host() } postfix {
    let Some(d) = now::data(this).filter(|_| net::alive(this)) else { return };
    let victim = d.PlayerId();
    if tasks::expected(victim, task) || AUDITOR.living().is_none() || AUDITOR.is(this) || !tasks::count(d) { return; }
    if LIST.borrow().len() as f32 >= MOST.num() { AUDITOR.send(TOO_MANY, |_| ()); return OVERFLOW.set(engine::time()); }
    let info = d.FindTaskById(task);
    if info.is_null() || !VISUAL.bool() && visual(info.TypeId()) { return; }
    let (kind, seconds) = (info.TypeId(), SECONDS.num());
    let Some(id) = (0..=255u8).map(|i| NEXT.get().wrapping_add(i)).find(|id| !has(*id)) else { return };
    NEXT.set(id.wrapping_add(1));
    AUDITOR.send(ADD, |w| { for b in [id, victim, kind] { w.Write_Byte(b); } w.Write_UInt32(task); w.Write_Single(seconds); });
    add(id, victim, kind, task, seconds);
    rlog!("[Auditor] queued task {kind} of {} (entry {id}).", people::name(this));
} }
/// He has done it: the victim gets a new list, on which only this one stays open in the end.
fn revert(id: u8) {
    let Some((victim, task)) = LIST.borrow().iter().find(|e| e.id == id).map(|e| (e.victim, e.task)) else { return };
    let Some(d) = now::player(victim).and_then(now::data).filter(|d| !d.Tasks().is_null()) else { return drop_entry(id) };
    let l: Vec<_> = d.Tasks().iter().collect();
    if l.iter().any(|t| t.is_null()) { return drop_entry(id); }
    let done = |t: &NetworkedPlayerInfo_TaskInfo| t.Complete() || tasks::expected(victim, t.Id());
    if !l.iter().any(|t| t.Id() == task && done(t)) { return drop_entry(id); }
    let keep: Vec<u32> = l.iter().filter(|t| t.Id() != task && done(t)).map(|t| t.Id()).take(255).collect();
    let kinds: Vec<u8> = l.iter().map(|t| t.TypeId()).collect();
    tasks::expect_not(victim, task);
    tasks::expect(victim, keep.iter().copied());
    tasks::assign(d, &kinds);
    AUDITOR.send(REVERTED, |w| { w.Write_Byte(id); w.Write_Byte(victim); w.Write_Byte(keep.len() as u8); for k in &keep { w.Write_UInt32(*k); } });
    reverted(id, victim, &keep);
    rlog!("[Auditor] task {task} of {} is open again, {} others are reported once more.", d.PlayerName().to_string(), keep.len());
}
patch! { MEETING_ENDS = MeetingHud::M_Close, (this: MeetingHud); while { AUDITOR.active() && now::am_host() } postfix {
    let out = this.exiledPlayer().live().map(|d| d.PlayerId());
    let gone: Vec<u8> = LIST.borrow().iter().filter(|e| Some(e.victim) == out || !now::player(e.victim).is_some_and(net::alive)).map(|e| e.id).collect();
    for id in gone { drop_entry(id); }
} }
il2::every_frame! { LISTS @8; while { AUDITOR.active() } {
    let t = engine::time();
    let dt = (t - LAST.replace(t)).clamp(0.0, 0.5);
    let meeting = now::meeting_or_exile();
    if !meeting {
        if AUDITOR.mine() { no_other_tasks(); look_at_minigame(); }
        for e in LIST.borrow_mut().iter_mut().filter(|e| !e.locked) { e.left = (e.left - dt).max(0.0); }
    }
    if !now::am_host() { return; }
    let dead = AUDITOR.living().is_none();
    if meeting && !dead { return; }
    let gone: Vec<u8> = LIST.borrow().iter().filter(|e| dead || !e.locked && e.left <= 0.0).map(|e| e.id).collect();
    for id in gone { drop_entry(id); }
} }

// ---- his own copies of the tasks

fn copy_of(kind: u8, id: u8) -> NormalPlayerTask {
    let (Some(me), Some(task)) = (now::me(), ShipStatus::Instance().live().and_then(|s| s.GetTaskById(kind).live())) else { warning!("[Auditor] no task {kind} on this map."); return NormalPlayerTask::NULL };
    let t = game::instantiate(task, me.transform());
    t.set_Id(COPIES + id as u32);
    t.set_Owner(me);
    t.Initialize();
    me.myTasks().add(t.up());
    t
}
fn destroy(t: NormalPlayerTask) {
    if !t.alive() { return; }
    if let Some(l) = now::me().map(|m| m.myTasks()).filter(|l| !l.is_null()) { if let Some(i) = l.iter().position(|x| x.same(t)) { l.remove_at(i); } }
    remove(t);
}
fn remove(t: NormalPlayerTask) { if let Err(e) = guard(|| t.OnRemove()) { warning!("[Auditor] a task was not cleaned up: {e}"); } UObject::Destroy(t.gameObject()); }
/// The fake tasks of an Impostor would stand among the stolen ones.
fn no_other_tasks() {
    let Some(l) = now::me().map(|m| m.myTasks()).filter(|l| !l.is_null()) else { return };
    for (i, t) in l.iter().collect::<Vec<_>>().into_iter().enumerate().rev() {
        if !t.alive() || t.Id() >= COPIES || t.TaskType() == TaskTypes::SubmitScan && ports::i_am_colorblind() { continue; }
        let n = t.obj().cast::<NormalPlayerTask>();
        if !n.is_null() { l.remove_at(i); remove(n); }
    }
}
/// What he has open or half done does not run out.
fn look_at_minigame() {
    let open = Minigame::Instance().live().and_then(|m| m.MyNormTask().live());
    let change: Vec<(u8, bool)> = LIST.borrow().iter().filter(|e| e.copy.alive()).filter_map(|e| {
        let is = open.is_some_and(|o| o.same(*e.copy));
        if is && !e.locked { Some((e.id, true)) } else if !is && e.locked && e.copy.taskStep() == 0 { Some((e.id, false)) } else { None }
    }).collect();
    for (id, on) in change { AUDITOR.send(LOCK, |w| { w.Write_Byte(id); w.Write_Byte(on as u8); }); lock(id, on); }
}
// An Impostor cannot use a console of a task. He can use those of his copies.
patch! { CONSOLE = Console::M_CanUse, (this: Console, pc: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { AUDITOR.mine() } postfix {
    if unsafe { *can } || !pc.alive() { return; }
    let Some(me) = now::me().filter(|m| m.same(pc.Object()) && net::alive(*m) && m.CanMove()) else { return };
    let copies: Vec<NormalPlayerTask> = LIST.borrow().iter().map(|e| *e.copy).filter(|c| c.alive()).collect();
    if !copies.iter().any(|c| !c.IsComplete() && c.ValidConsole(this)) { return; }
    distance = (me.GetTruePosition() - this.transform().position().xy()).magnitude();
    unsafe { *could = true; *can = distance <= this.UsableDistance(); }
} }
// The game completes a task only by telling everybody, and the others do not know this one: its own half happens here.
patch! { TELLS = PlayerControl::M_RpcCompleteTask, (this: PlayerControl, task: u32); while { AUDITOR.mine() } prefix @FIRST {
    if task < COPIES || !AUDITOR.is(this) { return Run; }
    let copy = LIST.borrow().iter().find(|e| e.copy.alive() && e.copy.Id() == task).map(|e| *e.copy);
    if let Some(c) = copy { c.Complete(); }
    Skip
} }
patch! { COPY_DONE = NormalPlayerTask::M_Complete, (this: NormalPlayerTask); while { AUDITOR.mine() } postfix {
    let Some(id) = LIST.borrow().iter().find(|e| e.copy.same(this)).map(|e| e.id) else { return };
    AUDITOR.send(ASK, |w| w.Write_Byte(id));
    if now::am_host() { revert(id); }
} }
patch! { KILL_TIMER = PlayerControl::M_FixedUpdate, (this: PlayerControl); while { AUDITOR.mine() } state (before: f32);
    prefix @LOW { before = this.killTimer(); Run }
    postfix @LOW {
        if !AUDITOR.is(this) { return; }
        let (gone, f) = (before - this.killTimer(), factor());
        if gone > 0.0 && (f - 1.0).abs() > 0.0001 { this.set_killTimer((before - gone / f).max(0.0)); }
    }
}

// ---- everybody: a task was taken back

/// The victim: tasks to report again once the new list is there, and since when he waits.
static AGAIN: MainCell<RefCell<(Vec<u32>, f32)>> = MainCell::new(RefCell::new((Vec::new(), 0.0)));
/// Tasks he had begun: number, step, what the minigame remembers, and the object of the old list.
struct Half { task: u32, step: i32, data: Vec<u8>, old: Gc<NormalPlayerTask> }
static HALF: MainCell<RefCell<(Vec<Half>, f32)>> = MainCell::new(RefCell::new((Vec::new(), 0.0)));
/// The new list can come late. After this time he reports whatever is there.
const PATIENCE: f32 = 8.0;

fn my_tasks() -> Vec<NormalPlayerTask> { now::me().map(|m| m.myTasks()).filter(|l| !l.is_null()).map_or(Vec::new(), |l| l.iter().filter(|t| t.alive()).map(|t| t.obj().cast::<NormalPlayerTask>()).filter(|t| !t.is_null()).collect()) }
fn reverted(id: u8, victim: u8, keep: &[u32]) {
    take(id);
    REVERTS.set(REVERTS.get() + 1);
    let t = engine::time();
    if now::me().is_some_and(|m| m.PlayerId() == victim) {
        { let mut a = AGAIN.borrow_mut(); a.1 = t; for k in keep { if !a.0.contains(k) { a.0.push(*k); } } }
        let half = my_tasks().into_iter().filter(|n| !n.IsComplete() && n.taskStep() > 0).map(|n| Half { task: n.Id(), step: n.taskStep(), data: if n.Data().is_null() { Vec::new() } else { n.Data().slice().to_vec() }, old: Gc::new(n) }).collect();
        *HALF.borrow_mut() = (half, t);
        match NOTICE.sel() { 0 => { SHAME.say(&tr("uc.ui.auditor.victim_notice"), WARN, 4.0); SHAME_ON.set(true); } 1 => TELL.set(true), _ => {} }
    }
    if AUDITOR.mine() { REVERT.play_private(0.8); Helpers::showFlash(Color::rgb(0.85, 0.15, 0.15).alpha(0.25), 0.25, ""); }
    tasks::recount();
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { TELL.get() } postfix {
    TELL.set(false);
    if let (Some(c), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) { c.AddChat(me, &tr("uc.ui.auditor.victim_chat"), true); }
} }
il2::every_frame! { CATCH_UP @8; while { !AGAIN.borrow().0.is_empty() || !HALF.borrow().0.is_empty() } { half_done(); report_again(); } }
fn half_done() {
    let (here, late) = (my_tasks(), engine::time() - HALF.borrow().1 >= PATIENCE);
    if HALF.borrow().0.is_empty() { return; }
    // all of them stand there as new objects
    let fresh = HALF.borrow().0.iter().all(|h| here.iter().any(|t| t.Id() == h.task && !t.same(*h.old)));
    if !fresh { if late { HALF.take(); } return; }
    for h in HALF.take().0 {
        let Some(t) = here.iter().find(|t| t.Id() == h.task && !t.IsComplete()) else { continue };
        let data = t.Data();
        if !data.is_null() && data.len() == h.data.len() { data.fill(&h.data); }
        if t.taskStep() < h.step { t.set_taskStep(h.step); }
        t.UpdateArrowAndLocation();
    }
}
fn report_again() {
    let (Some(me), Some(d)) = (now::me(), now::my_data()) else { return };
    if AGAIN.borrow().0.is_empty() { return; }
    let (ids, since) = AGAIN.borrow().clone();
    let open = |id: &u32| { let t = d.FindTaskById(*id); !t.is_null() && !t.Complete() };
    let here = my_tasks();
    if !ids.iter().all(|id| open(id) && here.iter().any(|t| t.Id() == *id)) && engine::time() - since < PATIENCE { return; }
    AGAIN.take();
    for id in ids.iter().filter(|id| open(id)) { me.RpcCompleteTask(*id); }
}

// ---- what he and his victims read

static PAPER: fx::Badge = fx::Badge::new("AuditorPanel", v3(0.0, 0.0, -50.0), 1.55);
static SHAME: fx::Note = fx::Note::new("AuditorVictimNotice", -2.2, 2.1);
il2::every_frame! { READ @8; while { AUDITOR.mine() || SHAME_ON.get() || PAPER.shown() } {
    if SHAME_ON.get() { stay(); if !SHAME.tick() { SHAME_ON.set(false); } }
    if !AUDITOR.mine_alive() || now::meeting() { return PAPER.hide(); }
    let new = !PAPER.label().alive();
    PAPER.show(&paper(), PANEL);
    if let Some(l) = PAPER.label().live().filter(|_| new) {
        // from the left edge to the right, below the list of tasks
        let r = l.rectTransform();
        r.set_pivot(v2(0.0, 1.0));
        r.set_sizeDelta(v2(5.0, 3.0));
        l.set_alignment(TextAlignmentOptions::TopLeft);
        l.transform().set_localPosition(v3(-3.6, 0.9, -50.0));
    }
} }
static SHAME_ON: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
fn paper() -> String {
    let mut s = trf("uc.ui.auditor.header", &[&REVERTS.get().to_string(), &format!("{:.0}", FULL.num()), &format!("{:.2}", factor())]);
    let names = NAMES.bool() && { let o = CustomOptionHolder::spySpawnRate(); o.is_null() || o.getSelection() == 0 }; // an Impostor who finishes real tasks could only be the Spy
    let mut l = LIST.borrow_mut();
    if l.is_empty() { let _ = write!(s, "\n{}", tr("uc.ui.auditor.queue_empty")); }
    for (i, e) in l.iter_mut().enumerate() {
        let step = if e.copy.alive() { (e.copy.taskStep(), e.copy.IsComplete()) } else { (-1, false) };
        if e.line.as_ref().is_none_or(|l| l.0 != step) { e.line = Some((step, line_of(*e.copy))); }
        let _ = write!(s, "\n[{}] {}", i + 1, e.line.as_ref().map_or("?", |l| &l.1));
        if let Some(p) = now::player(e.victim).filter(|_| names) { let _ = write!(s, "  {}", Helpers::cs(now::color(p), &people::name(p)).to_string()); }
        if e.locked { let _ = write!(s, "  {}", Helpers::cs(HOLD, &tr("uc.ui.auditor.hold")).to_string()); } else { let _ = write!(s, "  {:.0}s", e.left.ceil()); }
    }
    if engine::time() - OVERFLOW.get() < 3.0 { let _ = write!(s, "\n{}", Helpers::cs(WARN, &tr("uc.ui.auditor.queue_full")).to_string()); }
    s
}
fn line_of(t: NormalPlayerTask) -> String {
    if !t.alive() { return "?".into(); }
    let s = guard(|| written(|b| t.AppendTaskText(b))).unwrap_or_default().replace('\r', "").replace('\n', " ");
    if s.trim().is_empty() { format!("{:?}", t.TaskType()) } else { s.trim().into() }
}
il2::on_test! {
    // audit do <n>: finishes the copy with this place in the list. audit: what stands on it
    "audit" => |a| {
        if let ["do", n] = a { let copy = LIST.borrow().get(n.parse::<usize>().unwrap_or(0)).map(|e| *e.copy); if let (Some(c), Some(me)) = (copy, now::me()) { me.RpcCompleteTask(c.Id()); } }
        let l = LIST.borrow().iter().map(|e| format!("{}:{}#{} {:.0}s{}", e.id, e.victim, e.task, e.left, if e.copy.alive() { "" } else { " no copy" })).collect::<Vec<_>>().join(", ");
        format!("reverts {} factor {:.2} list [{l}] again {}", REVERTS.get(), factor(), AGAIN.borrow().0.len())
    };
    // task <player> <n>: he finishes the n-th task of his list
    "task" => |a| {
        let Some(p) = a.first().and_then(|i| i.parse().ok()).and_then(now::player) else { return "no player".into() };
        if a.get(1) == Some(&"give") { if let Some(d) = now::data(p) { tasks::assign(d, &[0, 1, 2]); } }
        let ids: Vec<(u32, bool)> = now::data(p).map(|d| d.Tasks()).filter(|l| !l.is_null()).map_or(Vec::new(), |l| l.iter().map(|t| (t.Id(), t.Complete())).collect());
        if let Some((id, _)) = a.get(1).and_then(|n| n.parse::<usize>().ok()).and_then(|n| ids.get(n)) { p.RpcCompleteTask(*id); }
        format!("{ids:?}")
    };
}
