//! The Hypnotist (Impostor): hypnotises a player; in the next meeting the vote of that one goes where he clicks. The host swaps it just before the
//! votes are counted, so nobody sees it change. In between he can look through the eyes of his victim (`view`).
mod view;
use uc_base::prelude::*;

pub static HYPNOTIST: Role = Role::new(Def { key: "hypnotist", module: 227, draft: 224, on_set: |_, _| { LEFT.set(USES.num() as i32); wake(); }, on_reset: || { LEFT.set(0); wake(); view::close(); }, on_message: receive, ..Def::IMPOSTOR });
const SPIRAL: Color = Color::rgb(0.72, 0.40, 1.0);
static COOLDOWN: Opt = Opt::new();
static USES: Opt = Opt::new();
static NO_ESCAPE: Opt = Opt::new();
static BREAKS: Opt = Opt::new();
static VIEW: Opt = Opt::new();
static PEEK_FOR: Opt = Opt::new();
static PEEK_EVERY: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("hypnotist_hypnotize.png"), 115.0);
static EYE: Icon = Icon::new(asset!("hypnotist_vote.png"), 115.0);
static AIM: Aim = Aim::new(|| HYPNOTIST.mine_alive() && LEFT.get() > 0 && VICTIM.get().is_none(), SPIRAL).at_crew();
static CARDS: Cards = Cards::new("HypnotistPick");
static BUTTON: Button = Button::new(Spec {
    click: || if let Some(id) = AIM.id() { HYPNOTIST.send(HYPNOTISE, |w| w.Write_Byte(id)); hypnotised(id); BUTTON.restart(); },
    shown: || LEFT.get() > 0 && HYPNOTIST.mine_alive(), usable: || buttons::i_can_move() && AIM.get().is_some() && VICTIM.get().is_none(), icon: Some(&ICON), at: Grid::upperRowLeft, key: KeyCode::F, text: "uc.ui.hypnotist.button",
    cooldown: || COOLDOWN.num(), ..Spec::NONE
});
static PEEK: Button = Button::new(Spec {
    shown: || HYPNOTIST.mine_alive() && VIEW.sel() == 1, usable: || seen().is_some(), icon: Some(&EYE), at: Grid::upperRowFarLeft, key: KeyCode::G, text: "uc.ui.hypnotist.peek",
    cooldown: || PEEK_EVERY.num(), effect: Some((|| PEEK_FOR.num(), || ())), ..Spec::NONE
});
const HYPNOTISE: u8 = 1;
const PICK: u8 = 2;
/// The numbers of a vote that is no player: 253 skips, 255 not chosen.
const SKIP: u8 = 253;
const NONE: u8 = 255;
static LEFT: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
static VICTIM: MainCell<Cell<Option<u8>>> = MainCell::new(Cell::new(None));
/// Where his vote shall go, and where it went by itself.
static WANTED: MainCell<Cell<u8>> = MainCell::new(Cell::new(NONE));
static OWN_VOTE: MainCell<Cell<Option<u8>>> = MainCell::new(Cell::new(None));

pub fn create_options() {
    HYPNOTIST.options(1750, 6.0);
    let k = Kind::Impostor;
    COOLDOWN.number(1752, k, "Hypnotize Cooldown", 25.0, 10.0, 60.0, 2.5, HYPNOTIST.below());
    USES.number(1753, k, "Hypnoses Per Game", 2.0, 1.0, 5.0, 1.0, HYPNOTIST.below());
    NO_ESCAPE.on_off(1754, k, "Hypnotised Player Cannot Escape", true, HYPNOTIST.below());
    BREAKS.on_off(1755, k, "Hypnosis Breaks When The Hypnotist Dies", true, HYPNOTIST.below());
    VIEW.choice_from(1756, k, "Hypnotist Sees Through The Victim", &["Off", "Peek", "Until The Meeting"], 1, HYPNOTIST.below());
    let below = || With { parent: Some(VIEW.opt()), ..With::NONE };
    PEEK_FOR.number(1782, k, "Hypnotist Peek Duration", 5.0, 2.0, 15.0, 1.0, below());
    PEEK_EVERY.number(1783, k, "Hypnotist Peek Cooldown", 20.0, 5.0, 60.0, 2.5, below());
    AIM.open();
    BUTTON.open();
    PEEK.open();
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let who = r.ReadByte();
    if !net::require_owner_or_host(sender, HYPNOTIST.holder().unwrap_or(PlayerControl::NULL), "Hypnotist") { return; }
    match what { HYPNOTISE => hypnotised(who), PICK => picked(who), _ => {} }
}
fn wake() { VICTIM.set(None); WANTED.set(NONE); OWN_VOTE.set(None); }
fn hypnotised(id: u8) {
    if !HYPNOTIST.active() || now::meeting_or_exile() || !now::player(id).is_some_and(|p| !now::dead(p)) { return; }
    wake();
    VICTIM.set(Some(id));
    LEFT.set((LEFT.get() - 1).max(0));
}
fn picked(id: u8) { if VICTIM.get().is_some() && HYPNOTIST.living().is_some() && !MeetingHud::Instance().live().is_some_and(votes_shown) { WANTED.set(id); } }
/// The victim, as long as he is under the spell.
fn under() -> Option<u8> { VICTIM.get().filter(|_| HYPNOTIST.active() && (!BREAKS.bool() || HYPNOTIST.living().is_some())) }
/// Whose eyes the local player may use right now.
fn seen() -> Option<PlayerControl> { under().filter(|_| HYPNOTIST.mine_alive() && !now::meeting_or_exile()).and_then(now::player).filter(|p| net::alive(*p)) }
fn view_on() -> bool { match VIEW.sel() { 1 => PEEK.effect_runs(), 2 => true, _ => false } }
// dead or gone before the meeting: he may try somebody else
il2::every_frame! { LOST @16; while { VICTIM.get().is_some() } {
    if now::meeting_or_exile() || VICTIM.get().and_then(now::player).is_some_and(net::alive) { return; }
    wake();
    LEFT.set(LEFT.get() + 1);
} }

// ---- the meeting

fn votes_shown(m: MeetingHud) -> bool { matches!(m.state(), MeetingHud_VoteStates::Results | MeetingHud_VoteStates::Proceeding) }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { HYPNOTIST.active() } postfix @LOW {
    OWN_VOTE.set(None);
    let Some(victim) = under().filter(|_| HYPNOTIST.mine_alive()).and_then(now::player).filter(|p| net::alive(*p)) else { return };
    let x = cards::place(false);
    let alive = |c: &PlayerVoteArea| c.alive() && !c.AmDead() && now::player(c.TargetPlayerId()).is_some_and(net::alive);
    for c in this.playerStates().iter().filter(alive) { CARDS.put(c, x, EYE.get(), 0.85, |to| clicked(to)); }
    if let Some(c) = this.SkipVoteButton().live() { CARDS.put_as(SKIP, c, x, EYE.get(), 0.85, |to| clicked(to)); }
    tor::Helpers::showFlash(SPIRAL.alpha(0.4), 1.0, &trf("uc.ui.hypnotist.meeting_hint", &[&people::name(victim)]));
} }
fn clicked(to: u8) {
    if MeetingHud::Instance().live().is_none_or(votes_shown) { return; }
    let to = if WANTED.get() == to { NONE } else { to };
    HYPNOTIST.send(PICK, |w| w.Write_Byte(to));
    picked(to);
    CARDS.paint(|id| if id == to { SPIRAL } else { Color::WHITE });
}
// The place beside the name is taken by his button when he is a Guesser as well: the sign of the Witch moves away from it, once.
patch! { WITCH = MeetingHud::M_Update, (this: MeetingHud); while { CARDS.any() } postfix {
    static DONE: MainCell<Held<MeetingHud>> = MainCell::new(Held::new(MeetingHud::NULL));
    if DONE.get().same(this) { return; }
    DONE.set(this);
    let sign = tor::Witch::getSpelledOverlaySprite();
    if cards::place(false) < -0.9 || !sign.alive() { return; }
    for c in this.playerStates().iter().filter(|c| c.alive()) {
        for r in c.all_in_children::<SpriteRenderer>(true).iter() { if r.alive() && r.sprite().same(sign) { r.transform().set_localPosition(v3(-0.725, -0.15, -1.0)); } }
    }
} }
/// Host: his card in the meeting while he is under the spell.
fn card(m: MeetingHud) -> Option<PlayerVoteArea> { let id = under().filter(|_| now::am_host() && !votes_shown(m))?; m.playerStates().iter().find(|c| c.alive() && c.TargetPlayerId() == id && !c.AmDead()) }
fn votable(to: u8) -> bool { to >= 252 || now::player(to).is_some_and(net::alive) }
patch! { COUNT = MeetingHud::M_CheckForEndVoting, (this: MeetingHud); while { VICTIM.get().is_some() } prefix @FIRST {
    let Some(c) = card(this) else { return Run };
    if !c.DidVote() { OWN_VOTE.set(None); return Run; }
    let own = OWN_VOTE.get().unwrap_or_else(|| c.VotedFor());
    OWN_VOTE.set(Some(own));
    let (to, can) = (WANTED.get(), own < 252 || own >= SKIP && NO_ESCAPE.bool());
    let to = if to != NONE && can && votable(to) { to } else { own };
    if c.VotedFor() != to { c.set_VotedFor(to); rlog!("[Hypnotist] the vote of player {} goes to {to} instead of {own}.", c.TargetPlayerId()); }
    Run
} }
// Time is up and he has not voted at all
patch! { TIME_UP = MeetingHud::M_ForceSkipAll, (this: MeetingHud); while { VICTIM.get().is_some() } prefix @FIRST {
    let to = WANTED.get();
    if let Some(c) = card(this).filter(|c| NO_ESCAPE.bool() && to != NONE && votable(to) && !c.DidVote()) { c.SetVote(to); }
    Run
} }
patch! { OVER = MeetingHud::M_OnDestroy, (this: MeetingHud); while { HYPNOTIST.active() } postfix { wake(); } }

il2::on_test! { "hypnosis" => |a| {
    if let Some(id) = a.first().and_then(|i| i.parse().ok()) { hypnotised(id); }
    format!("victim {:?} wanted {} own {:?} left {} view {}", VICTIM.get(), WANTED.get(), OWN_VOTE.get(), LEFT.get(), view::shown())
}; }
