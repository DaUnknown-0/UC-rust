//! The Judge (Crewmate): once in the game he ends a meeting and throws out whom he wants, whatever the votes say. He asks, the host decides:
//! the voting of the game is closed with this player, so everything that follows from an exile works as always. With "Evil Only" the wrong
//! choice throws himself out. It is no kill: no shield helps. A Swapper who has swapped in this meeting gets his swap back.
use uc_base::prelude::*;
use tor::{List_RoleInfo, MeetingHudPatch, RoleInfo, Swapper};

pub static JUDGE: Role = Role::new(Def {
    key: "judge", module: 247, color: MAHOGANY, draft: 241, on_set: appointed, on_reset: reset, on_message: receive, holds: Some(is_judge), transfer: Transfer::Own(moved),
    pick: Some(|| { let mut l: Vec<u8> = now::players().into_iter().filter(|p| picks::plain_crewmate(*p)).map(|p| p.PlayerId()).collect(); let n = COUNT.num().round() as usize; give((0..n).filter_map(|_| { let i = round::random(l.len()); (i < l.len()).then(|| l.swap_remove(i)) }).collect()); }),
    on_info: Some(names), ..Def::CREW
});
const MAHOGANY: Color = Color::rgb(0.72, 0.38, 0.22);
static COUNT: Opt = Opt::new();
static TASKS: Opt = Opt::new();
static MODE: Opt = Opt::new();
static GAVELS: Cards = Cards::new("JudgeGavel");
const ASK: u8 = 1;
const VERDICT: u8 = 2;
const CANCEL: u8 = 3;
#[derive(Clone, Copy)]
struct Verdict { judge: u8, target: u8, exiled: u8 }
/// `verdict`: this meeting has been overruled. `shown`: its votes are on screen. `told`: the text of the exile is written. `raw`: the list of
/// roles right now without him. `ending`: his own end of the voting. `marked`: clicked once. `swaps`: what the Swapper had when the meeting began.
struct State { judges: RefCell<Vec<u8>>, used: RefCell<Vec<u8>>, verdict: Cell<Option<Verdict>>, shown: Cell<bool>, told: Cell<bool>, raw: Cell<bool>, ending: Cell<bool>, marked: Cell<u8>, swaps: Cell<i32> }
static S: MainCell<State> = MainCell::new(State { judges: RefCell::new(Vec::new()), used: RefCell::new(Vec::new()), verdict: Cell::new(None), shown: Cell::new(false), told: Cell::new(false), raw: Cell::new(false), ending: Cell::new(false), marked: Cell::new(NOBODY), swaps: Cell::new(-1) });

pub fn create_options() {
    JUDGE.options(1870, 6.0);
    COUNT.number(1872, Kind::Crewmate, "Number Of Judges", 1.0, 1.0, 3.0, 1.0, JUDGE.below());
    TASKS.number(1873, Kind::Crewmate, "Tasks Needed To Overrule", 3.0, 0.0, 10.0, 1.0, JUDGE.below());
    MODE.choice(1874, Kind::Crewmate, "Overrule Mode", &["Always Eject", "Evil Only"], JUDGE.below());
}

// ---- who they are

fn is_judge(id: u8) -> bool { S.judges.borrow().contains(&id) }
fn give(ids: Vec<u8>) { if let Some((first, more)) = ids.split_first() { JUDGE.give_with(*first, more); } }
uc_base::answers! { "judges" => |a| { let ids = uc_base::facade::list(a, 0); if ids.is_empty() { JUDGE.give(NOBODY) } else { give(ids) } String::new() }; }
/// The message names all of them.
fn appointed(p: Option<PlayerControl>, more: &[u8]) {
    let Some(p) = p else { return reset() };
    let ids: Vec<u8> = core::iter::once(p.PlayerId()).chain(more.iter().copied()).filter(|i| now::player(*i).is_some()).collect();
    for i in &ids[1..] { if !is_judge(*i) { picks::claim(*i, false); } }
    S.used.borrow_mut().retain(|i| ids.contains(i));
    *S.judges.borrow_mut() = ids;
}
/// The others keep what they have, also whether it is used up.
fn moved(from: u8, to: u8) {
    let mut ids: Vec<u8> = S.judges.borrow().iter().copied().filter(|i| *i != from).collect();
    if to != NOBODY && !ids.contains(&to) { ids.push(to); }
    if ids.is_empty() { JUDGE.give(NOBODY) } else { give(ids) }
}
fn names(p: PlayerControl, _: bool, list: &List_RoleInfo) {
    if S.raw.get() || !JUDGE.active() || !is_judge(p.PlayerId()) { return; }
    for (i, r) in list.to_vec().iter().enumerate() { if !r.is_null() && r.roleId() == RoleId::Crewmate { list.set(i, JUDGE.info()); } }
}
/// He could have been given another role in the meantime.
fn still_plain(p: PlayerControl) -> bool {
    if role::is_impostor(p) { return false; }
    S.raw.set(true);
    let r = guard(|| RoleInfo::getRoleInfoForPlayer(p, false).to_vec().iter().find(|i| !i.is_null() && !i.isModifier()).map(|i| i.roleId()));
    S.raw.set(false);
    match r { Ok(r) => r == Some(RoleId::Crewmate), Err(_) => true }
}
fn missing(p: PlayerControl) -> i32 { let (done, all) = now::data(p).map_or((0, 0), tasks::of); ((TASKS.num().round() as i32).min(all) - done).max(0) }
fn ready(p: PlayerControl) -> bool { is_judge(p.PlayerId()) && net::alive(p) && !S.used.borrow().contains(&p.PlayerId()) && still_plain(p) }
fn voting(m: MeetingHud) -> bool { matches!(m.state(), MeetingHud_VoteStates::NotVoted | MeetingHud_VoteStates::Voted) }

// ---- the verdict

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = || r.ReadByte();
    match what {
        ASK => { let target = id(); if now::am_host() && sender.alive() { decide(sender.PlayerId(), target); } }
        VERDICT => { let v = Verdict { judge: id(), target: id(), exiled: id() }; if net::require_host(sender, "Judge.Verdict") { speaks(v); } }
        CANCEL => { let judge = id(); if net::require_host(sender, "Judge.Cancel") { cancel(judge); } }
        _ => {}
    }
}
/// Host.
fn decide(judge: u8, target: u8) {
    let (Some(m), Some(j), Some(t)) = (MeetingHud::Instance().live(), now::player(judge), now::player(target)) else { return };
    let no = if S.verdict.get().is_some() { "another overrule came first" } else if !voting(m) { "voting is not open" } else if !ready(j) { "no judge who could" }
        else if missing(j) > 0 { "tasks are missing" } else if !net::alive(t) || judge == target { "invalid target" } else { "" };
    if !no.is_empty() { return rlog!("[Judge] overrule of player {judge} refused: {no}."); }
    let evil = role::is_impostor(t) || role::neutral_killer(t);
    let v = Verdict { judge, target, exiled: if evil || MODE.sel() == 0 { target } else { judge } };
    JUDGE.send(VERDICT, |w| for i in [v.judge, v.target, v.exiled] { w.Write_Byte(i); });
    speaks(v);
    // nobody has voted, only he
    let votes: Vec<_> = m.playerStates().iter().map(|c| MeetingHud_VoterState { VoterId: c.TargetPlayerId(), VotedForId: if c.TargetPlayerId() == judge { target } else if c.AmDead() { 252 } else { 254 } }).collect();
    S.ending.set(true);
    let r = guard(|| m.RpcVotingComplete(game::votes(&votes), GameData::Instance().GetPlayerById(v.exiled), false));
    S.ending.set(false);
    if let Err(e) = r { error!("[Judge] ending the voting failed: {e}"); }
    if voting(m) { JUDGE.send(CANCEL, |w| w.Write_Byte(judge)); cancel(judge); } else { rlog!("[Judge] player {judge} overrules: player {} is ejected.", v.exiled); }
}
fn speaks(v: Verdict) {
    S.verdict.set(Some(v));
    S.told.set(false);
    S.used.borrow_mut().push(v.judge);
    S.marked.set(NOBODY);
    GAVELS.hide();
    if S.shown.get() { swap_back(); title(MeetingHud::Instance()); }
}
fn cancel(judge: u8) { if S.verdict.get().is_some_and(|v| v.judge == judge) { new_meeting(); S.used.borrow_mut().retain(|i| *i != judge); } }
fn new_meeting() { S.verdict.set(None); S.shown.set(false); S.told.set(false); S.marked.set(NOBODY); }
fn reset() { new_meeting(); S.judges.borrow_mut().clear(); S.used.borrow_mut().clear(); S.swaps.set(-1); }
fn title(m: MeetingHud) { if m.alive() && S.verdict.get().is_some() { let c = Color32::from(MAHOGANY.lerp(Color::WHITE, 0.35)); m.TitleText().set_text(format!("<color=#{:02X}{:02X}{:02X}>{}</color>", c.r, c.g, c.b, tr("uc.ui.judge.title"))); } }
/// His swap did nothing in this meeting.
fn swap_back() {
    let (had, has) = (S.swaps.get(), Swapper::charges());
    if !now::me().is_some_and(|m| Swapper::swapper().same(m)) || had < 0 || has >= had { return; }
    Swapper::set_charges(had);
    let (count, label) = (MeetingHudPatch::meetingExtraButtonText(), MeetingHudPatch::meetingExtraButtonLabel());
    if count.alive() { count.set_text(format!("Swaps: {had}")); }
    if label.alive() { label.set_text(tor::Helpers::cs(MAHOGANY.lerp(Color::WHITE, 0.35), &tr("uc.ui.judge.swap_back"))); }
}
// A count that the host still tries after the verdict, because of a late vote.
patch! { COUNTED = MeetingHud::M_RpcVotingComplete, (this: MeetingHud, votes: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); while { S.verdict.get().is_some() } prefix @FIRST { if S.ending.get() { Run } else { Skip } } }
patch! { VOTES = MeetingHud::M_VotingComplete, (this: MeetingHud, votes: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); while { JUDGE.active() }
    prefix { if S.verdict.get().is_some() { swap_back(); Swapper::set_playerId1(NOBODY); Swapper::set_playerId2(NOBODY); } Run }
    postfix { S.shown.set(true); title(this); }
}
patch! { EXILE = ExileController::M_BeginForGameplay, (this: ExileController, player: NetworkedPlayerInfo, tie: bool); while { S.verdict.get().is_some() } postfix @LAST {
    let Some(v) = S.verdict.get().filter(|_| !S.told.replace(true)) else { return };
    let text = this.completeString().to_string();
    this.set_completeString(if v.exiled == v.target { trf("uc.ui.judge.exile_ok", &[&text]) } else { trf("uc.ui.judge.exile_wrong", &[&now::player(v.target).map_or("?".into(), people::name), &text]) });
} }

// ---- the gavels on his screen

patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { JUDGE.active() } postfix @LOW {
    new_meeting();
    S.swaps.set(Swapper::charges());
    let Some(me) = now::me().filter(|m| ready(*m)) else { return };
    for c in cards::others() { GAVELS.put(c, cards::place(false), gavel(), 0.95, clicked); }
    paint(me);
} }
fn paint(me: PlayerControl) {
    let (locked, marked) = (missing(me) > 0, S.marked.get());
    GAVELS.paint(|p| if locked { Color::new(0.45, 0.45, 0.45, 0.8) } else if p == marked { MAHOGANY } else { Color::WHITE });
}
/// The first click marks and asks, the second on the same one does it.
fn clicked(target: u8) {
    let (Some(m), Some(me)) = (MeetingHud::Instance().live(), now::me()) else { return };
    if !voting(m) || S.verdict.get().is_some() || !ready(me) { return; }
    if missing(me) > 0 { return m.TitleText().set_text(trf("uc.ui.judge.locked", &[&missing(me)])); }
    let Some(p) = now::player(target).filter(|p| net::alive(*p)) else { return };
    if S.marked.replace(target) != target { m.TitleText().set_text(trf("uc.ui.judge.confirm", &[&people::name(p)])); return paint(me); }
    S.marked.set(NOBODY);
    if now::am_host() { decide(me.PlayerId(), target) } else { JUDGE.send(ASK, |w| w.Write_Byte(target)) }
}
// a task that is done while the meeting runs opens them
il2::every_frame! { LOCK @16; while { JUDGE.active() && GAVELS.any() } { if now::meeting() { if let Some(me) = now::me() { paint(me); } } } }

/// A gavel on a seal of parchment.
fn gavel() -> Sprite {
    static SPRITE: MainCell<Held<Sprite>> = MainCell::new(Held::new(Sprite::NULL));
    if SPRITE.get().alive() { return SPRITE.get(); }
    const INK: Color = Color::rgb(0.08, 0.05, 0.04);
    const WOOD: Color = Color::rgb(0.62, 0.36, 0.18);
    const DARK: Color = Color::rgb(0.42, 0.22, 0.10);
    let line = |p: Vector2, a: Vector2, b: Vector2| { let v = b - a; (p - (a + v * ((p - a).dot(v) / v.dot(v)).clamp(0.0, 1.0))).magnitude() };
    let (middle, slant) = (v2(72.0, 56.0), v2(0.7071, 0.7071));
    SPRITE.set(fx::painted(128, 150.0, |u, v| {
        // from the upper left corner
        let p = v2(u * 128.0 + 64.0, 128.0 - v * 128.0);
        let handle = line(p, v2(20.0, 108.0), middle) - 7.0;
        let head = line(p, middle - slant * 30.0, middle + slant * 30.0) - 17.0;
        let edge = handle.min(head).min(line(p, v2(80.0, 112.0), v2(116.0, 112.0)) - 6.0);
        let r = p.distance(v2(63.5, 63.5));
        let seal = if r < 62.0 { if r > 55.0 { Color::rgb(0.50, 0.24, 0.13) } else { Color::rgb(0.96, 0.91, 0.80) }.alpha((62.0 - r).min(1.0)) } else { Color::CLEAR };
        if edge >= 1.2 { return seal; }
        if edge >= 0.0 { let c = INK.lerp(seal, edge / 1.2); return c.alpha(c.a.max(1.0 - edge / 1.2)); }
        if edge > -4.0 { return INK; }
        if head >= 0.0 { return if handle < 0.0 { WOOD } else { DARK }; }
        let along = (p - middle).dot(slant).abs();
        if along > 18.0 && along < 24.0 { Color::rgb(0.95, 0.76, 0.30) } else if head < -11.0 { WOOD } else { DARK }
    }));
    SPRITE.get()
}
