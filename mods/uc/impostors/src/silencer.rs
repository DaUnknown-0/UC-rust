//! The Silencer (Impostor): marks a player, who can neither chat nor vote in the next meeting. Everybody sees him as [MUTED].
use uc_base::prelude::*;
use tor::{Helpers, PlayerControlFixedUpdatePatch as Tor};

pub static SILENCER: Role = Role::new(Def { key: "silencer", module: 194, draft: 203, on_set: |_, _| { MUTED.borrow_mut().clear(); refill(); }, on_reset: clear, on_message: receive, ..Def::IMPOSTOR });
const MARK: Color = Color::rgb(1.0, 0.31, 0.31);
static COOLDOWN: Opt = Opt::new();
static TARGETS: Opt = Opt::new();
static CAN_SKIP: Opt = Opt::new();
static MORE: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("silencer_silence.png"), 115.0);
static LOOP: Frames = art::frames("anim.silencer_silence_f", 115.0);
static MARKED: Cue = Cue::new("silencer_mark", asset!("silencer_mark.ogg"));
static HUSH: Cue = art::sound("silencer_silence");
static AIM: Aim = Aim::new(|| LEFT.get() > 0 && SILENCER.mine_alive(), MARK).sparing(|p| MORE.sel() == 0 && role::is_impostor(p));
static BUTTON: Button = Button::new(Spec {
    click, shown: || LEFT.get() > 0 && SILENCER.mine_alive(), usable: || buttons::i_can_move() && target().is_some(), meeting_ends: Some(|| ()), icon: Some(&ICON), frames: Some(&LOOP), at: Grid::lowerRowCenter,
    text: "uc.ui.silencer.button_silence", cooldown: || COOLDOWN.num(), ..Spec::NONE
});
const SILENCE: u8 = 1;
/// "Has voted, for nobody": the meeting does not wait for him and he is not counted. (254 would become a vote for himself in The Other Roles.)
const NO_VOTE: u8 = 252;
const SKIP: u8 = 253;
static MUTED: MainCell<RefCell<BTreeSet<u8>>> = MainCell::new(RefCell::new(BTreeSet::new()));
/// Marks of this round that are left. Every client counts them, so more than allowed never arrive.
static LEFT: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
/// He has clicked on himself and has to do it once more until then.
static SURE: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
static IN_MEETING: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
/// Card, since when it shows the mark, size of the card.
static SHOWN: MainCell<RefCell<BTreeMap<u8, (f32, Vector3)>>> = MainCell::new(RefCell::new(BTreeMap::new()));

pub fn create_options() {
    SILENCER.options(1440, 6.0);
    let k = Kind::Impostor;
    COOLDOWN.number(1442, k, "Silencer Mark Cooldown", 25.0, 10.0, 60.0, 2.5, SILENCER.below());
    TARGETS.number(1443, k, "Silencer Targets Per Round", 1.0, 1.0, 3.0, 1.0, SILENCER.below());
    CAN_SKIP.on_off(1444, k, "Muted Player Can Still Skip", false, SILENCER.below());
    MORE.choice(1445, k, "Silencer Can Also Silence", &["No One Extra", "Teammates", "Teammates & Self"], SILENCER.below());
    AIM.open();
    BUTTON.open();
}
fn refill() { LEFT.set(TARGETS.num().round() as i32); }
fn clear() { MUTED.borrow_mut().clear(); SHOWN.borrow_mut().clear(); LEFT.set(0); SURE.set(0.0); IN_MEETING.set(false); }
fn receive(_: u8, r: MessageReader, sender: PlayerControl) { let id = r.ReadByte(); if net::require_owner_or_host(sender, SILENCER.holder().unwrap_or(PlayerControl::NULL), "Silencer.Silence") { silence(id); } }
fn silence(id: u8) {
    if LEFT.get() <= 0 || !MUTED.borrow_mut().insert(id) { return; }
    LEFT.set(LEFT.get() - 1);
    if SILENCER.mine() { MARKED.play_private(0.6); }
}
/// Somebody near him, with the last choice of the option he himself when nobody is there.
fn target() -> Option<PlayerControl> { AIM.get().or_else(|| now::me().filter(|_| MORE.sel() == 2 && LEFT.get() > 0 && !now::meeting() && SILENCER.mine_alive())) }
fn click() {
    let Some(t) = target() else { return };
    if now::mine(t) && engine::time() > SURE.get() {
        SURE.set(engine::time() + 2.5);
        return Helpers::showFlash(role::IMPOSTOR_RED, 0.6, tr("uc.ui.silencer.self_confirm").as_str());
    }
    SURE.set(0.0);
    let id = t.PlayerId();
    SILENCER.send(SILENCE, |w| w.Write_Byte(id));
    silence(id);
    BUTTON.restart();
}
il2::every_frame! { LABEL @4; while { BUTTON.visible() } {
    let me = target().filter(|t| now::mine(*t));
    if let Some(me) = me { Tor::setPlayerOutline(me, MARK); }
    BUTTON.label(&tr(if me.is_some() { "uc.ui.silencer.button_self" } else { "uc.ui.silencer.button_silence" }));
} }

// ---- the meeting

fn muted(id: u8) -> bool { SILENCER.active() && MUTED.borrow().contains(&id) }
fn i_am_muted() -> bool { now::meeting() && now::me().is_some_and(|m| muted(m.PlayerId())) }
fn any() -> bool { SILENCER.active() && !MUTED.borrow().is_empty() }
// The Other Roles has just written the names again.
patch! { NAMES = HudManager::M_Update, (this: HudManager); while { SILENCER.active() } postfix @LOW {
    let meeting = now::meeting();
    let before = IN_MEETING.replace(meeting);
    if before && !meeting { MUTED.borrow_mut().clear(); SHOWN.borrow_mut().clear(); refill(); }
    if !before && meeting && i_am_muted() { HUSH.play(0.8); }
    if !meeting || !any() { return; }
    let t = engine::time();
    for c in MeetingHud::Instance().playerStates().iter() {
        if !c.alive() || !muted(c.TargetPlayerId()) { continue; }
        let Some(name) = c.NameText().live() else { continue };
        let (since, size) = *SHOWN.borrow_mut().entry(c.TargetPlayerId()).or_insert_with(|| (t, c.transform().localScale()));
        let text = name.text().to_string();
        if text.contains("<color=#FF5050") { continue; }
        let k = ((t - since) / 0.35).clamp(0.0, 1.0);
        name.set_text(format!("{text}{}", trf("uc.ui.silencer.muted_marker", &[&format!("{:02X}", (255.0 * k).round() as u8)])));
        // the card jumps a little when the mark appears
        if t - since < 0.5 { c.transform().set_localScale(size * (1.0 + 0.10 * (1.0 - k) * (k * std::f32::consts::PI).sin())); }
    }
} }
patch! { COUNTED = MeetingHud::M_Update, (this: MeetingHud); while { any() } postfix {
    // who may still skip is waited for
    if CAN_SKIP.bool() { return; }
    for c in this.playerStates().iter() { if c.alive() && c.VotedFor() == 255 && muted(c.TargetPlayerId()) { c.set_VotedFor(NO_VOTE); } }
} }
patch! { SELECT = PlayerVoteArea::M_Select, (this: PlayerVoteArea); while { any() } prefix @HIGH { if i_am_muted() && !(CAN_SKIP.bool() && this.TargetPlayerId() == SKIP) { Skip } else { Run } } }
// The host counts: here every vote arrives, whoever sends it.
patch! { VOTE = MeetingHud::M_CastVote, (this: MeetingHud, from: u8, on: u8); while { any() } prefix @HIGH { if muted(from) && !(on == SKIP && CAN_SKIP.bool()) { Skip } else { Run } } }
patch! { CHAT = ChatController::M_SendChat, (this: ChatController); while { any() } prefix @HIGH {
    if !i_am_muted() { return Run; }
    if let Some(f) = this.freeChatField().live() { f.Clear(); }
    if let Some(q) = this.quickChatMenu().live() { q.Clear(); }
    Skip
} }
// swapping and guessing are votes of their own
patch_tor! { SWAP = tor::MeetingHudPatch::M_swapperOnClick, (i: i32, meeting: MeetingHud); while { any() } prefix { if i_am_muted() { Skip } else { Run } } }
patch_tor! { GUESS = tor::MeetingHudPatch::M_guesserOnClick, (target: i32, meeting: MeetingHud); while { any() } prefix { if i_am_muted() { Skip } else { Run } } }
il2::on_test! { "muted" => |_| format!("{:?} left {}", MUTED.borrow(), LEFT.get()); }
