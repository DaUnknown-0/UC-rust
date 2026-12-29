//! The system crash. The Bug arms it once per round; some seconds into the next meeting the host lets the screens of all living players crash
//! together. Each has to type a recovery code: the one who does not make it in time has skipped the vote.
use super::{screen, BUG, GLITCH};
use tor::{Helpers, MeetingHudPatch, TORMapOptions};
use uc_base::prelude::*;

const ARM: u8 = 1;
const START: u8 = 2;
const RESULT: u8 = 3;
/// Seconds from the beginning of the meeting.
const WAITS: (f32, f32) = (6.0, 10.0);
/// Everything around the typing, at its longest.
const AROUND: f32 = 1.6 + 3.0 + 2.0 + screen::EXTRA;
const SKIP: u8 = 253;
static ALLOWED: Opt = Opt::new();
static REBOOT: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("bug_crash.png"), 115.0);
static BUTTON: Button = Button::new(Spec {
    click: arm, shown: || BUG.mine_alive() && ALLOWED.bool() && !S.pressed.get(), usable: || buttons::i_can_move() && !now::meeting_or_exile(), icon: Some(&ICON), free_place: true, text: "uc.ui.bug.button_crash",
    cooldown: || 10.0, meeting_ends: Some(|| ()), ..Spec::NONE
});
/// `pressed`: on the client of the Bug. The rest belongs to the host, except `owes`: this player has to skip.
struct State { pressed: Cell<bool>, used: Cell<bool>, armed: Cell<bool>, at: Cell<Option<f32>>, until: Cell<f32>, owes: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { pressed: Cell::new(false), used: Cell::new(false), armed: Cell::new(false), at: Cell::new(None), until: Cell::new(-1.0), owes: Cell::new(false) });

pub fn create_options() {
    ALLOWED.on_off(1484, Kind::Neutral, "Bug System Crash", true, BUG.below());
    REBOOT.number(1485, Kind::Neutral, "Bug Reboot Time", 10.0, 6.0, 20.0, 1.0, With { parent: Some(ALLOWED.opt()), ..With::NONE });
    BUTTON.open();
}
pub fn reset() {
    for f in [&S.pressed, &S.used, &S.armed, &S.owes] { f.set(false); }
    S.at.set(None);
    screen::close();
}
pub fn on_screen() -> bool { screen::open() || engine::time() < S.until.get() && now::meeting() }
fn arm() {
    S.pressed.set(true);
    BUG.send(ARM, |_| ());
    armed();
    Helpers::showFlash(BUG.def.color, 1.2, &tr("uc.ui.bug.crash_armed"));
    GLITCH.play(0.6);
}
fn armed() { if now::am_host() && ALLOWED.bool() && !S.used.get() && BUG.living().is_some() { S.used.set(true); S.armed.set(true); } }
pub fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    match what {
        ARM => if net::require_owner_or_host(sender, BUG.holder().unwrap_or(PlayerControl::NULL), "Bug.CrashArm") { armed(); },
        START => { let seconds = r.ReadByte(); if net::require_host(sender, "Bug.CrashStart") { began(seconds); } }
        RESULT => { let (id, ok) = (r.ReadByte(), r.ReadBoolean()); if sender.alive() && sender.PlayerId() == id { screen::finished(id, ok); } }
        _ => {}
    }
}
fn start() {
    let seconds = REBOOT.num().round().clamp(1.0, 60.0) as u8;
    S.until.set(engine::time() + seconds as f32 + AROUND + 1.0);
    BUG.send(START, |w| w.Write_Byte(seconds));
    began(seconds);
}
/// The Bug watches how the others are doing.
fn began(seconds: u8) { if net::alive(PlayerControl::LocalPlayer()) && now::meeting() { screen::play(seconds as f32, if BUG.mine() { screen::Seat::Watches } else { screen::Seat::Types }); } }
pub fn typed(ok: bool) {
    let Some(me) = now::me() else { return };
    BUG.send(RESULT, |w| { w.Write_Byte(me.PlayerId()); w.Write_Byte(ok as u8); });
    if !ok { S.owes.set(true); }
}
/// For the events of the Host Tools.
pub fn force() -> String {
    if !now::am_host() { return "Only the host can start the system crash.".into(); }
    let Some(m) = MeetingHud::Instance().live().filter(|_| !now::exile()) else { S.armed.set(true); return "System crash armed: it hits the next meeting.".into(); };
    if voted(m) { return "The voting is over, too late for this meeting.".into(); }
    if on_screen() { return "A system crash is already running.".into(); }
    if ports::defuse_this_meeting() { S.armed.set(true); return "A bomb defuse runs in this meeting: the system crash hits the next meeting.".into(); }
    S.at.set(None);
    start();
    format!("System crash started for every living player (reboot {:.0} s).", REBOOT.num())
}
fn voted(m: MeetingHud) -> bool { matches!(m.state(), MeetingHud_VoteStates::Results | MeetingHud_VoteStates::Proceeding) }

patch! { BEGINS = MeetingHud::M_Start, (this: MeetingHud); postfix {
    S.owes.set(false);
    if now::am_host() && S.armed.replace(false) { S.at.set(Some(engine::time() + Random::Range(WAITS.0, WAITS.1))); }
} }
patch! { ENDS = MeetingHud::M_Close, (this: MeetingHud); postfix {
    S.owes.set(false);
    screen::close();
    // the vote was over before it came: next time
    if S.at.take().is_some() { S.armed.set(true); }
} }
il2::every_frame! { WATCH @16; while { S.at.get().is_some() || S.owes.get() } {
    let Some(m) = MeetingHud::Instance().live() else { return };
    if S.owes.get() { skip(m); }
    if !now::am_host() || voted(m) || S.at.get().is_none_or(|at| engine::time() < at) { return; }
    S.at.set(None);
    // one trouble per meeting, and only when there is time for it
    if ports::defuse_this_meeting() || seconds_left(m) < REBOOT.num() + AROUND + 3.0 { S.armed.set(true); } else { start(); }
} }
fn seconds_left(m: MeetingHud) -> f32 {
    let o = Some(GameOptionsManager::Instance()).filter(|g| !g.is_null()).map(|g| g.currentNormalGameOptions()).filter(|o| !o.is_null());
    o.filter(|o| o.VotingTime() > 0).map_or(f32::MAX, |o| (o.DiscussionTime() + o.VotingTime()) as f32 - m.discussionTimer())
}
/// The boot failed. During the discussion nobody can vote yet, so it waits.
fn skip(m: MeetingHud) {
    let Some(me) = now::me().filter(|p| net::alive(*p)) else { return S.owes.set(false) };
    if !matches!(m.state(), MeetingHud_VoteStates::NotVoted | MeetingHud_VoteStates::Voted) { if voted(m) { S.owes.set(false); } return; }
    S.owes.set(false);
    // the host may have forbidden to skip in emergency meetings
    if TORMapOptions::blockSkippingInEmergencyMeetings() && !MeetingHudPatch::target().alive() { return; }
    let id = me.PlayerId();
    if m.playerStates().iter().any(|a| a.alive() && a.TargetPlayerId() == id && (a.DidVote() || a.AmDead())) { return; }
    m.CmdCastVote(id, SKIP);
}
il2::on_test! { "crash" => |_| force(); }
