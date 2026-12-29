//! The Necromancer (Neutral): raises fresh bodies. Who he raises lives again as his thrall, without tasks, and wins only with him; the vote of a
//! thrall counts nothing and he cannot guess. When enough of the living are his, he wins at the next meeting. If he falls, they fall with him.
use uc_base::prelude::*;
use tor::{Helpers, MeetingHudPatch, MeetingHudPatch_MeetingCalculateVotesPatch as Votes, SubmergedCompatibility, Swapper, TheOtherRoles_Mayor as Mayor};

pub static NECROMANCER: Role = Role::new(Def {
    key: "necromancer", module: 216, color: MOSS, draft: 219, transfer: Transfer::OnlyTaken, in_pool: false, passive: || true, crew_tasks: || TASKS.bool(), candidate: |p| !picks::lover(p),
    on_set: chosen, on_reset: reset, on_message: receive, ..Def::NEUTRAL
});
const MOSS: Color = Color::rgb(0.42, 0.58, 0.29);
static TAKES: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static FRESH: Opt = Opt::new();
static SHARE: Opt = Opt::new();
static LEAST: Opt = Opt::new();
static VENTS: Opt = Opt::new();
static TASKS: Opt = Opt::new();
static NO_POLTERGEIST: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("necromancer_raise.png"), 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || {
        if S.takes.take().is_some() { return; } // pressed again: he stops
        let Some(at) = now::me().map(|m| m.GetTruePosition()) else { return };
        if let Some(b) = fresh_body(at) { S.takes.set(Some((b.ParentId(), engine::time(), at))); }
    },
    shown: || NECROMANCER.mine_alive(), usable: || S.takes.get().is_some() || buttons::i_can_move() && now::me().is_some_and(|m| fresh_body(m.GetTruePosition()).is_some()),
    meeting_ends: Some(|| S.takes.set(None)), icon: Some(&ICON), key: KeyCode::F, text: "uc.ui.necromancer.button_raise", cooldown: || 1.0, first: || 0.0, ..Spec::NONE
});
const RAISE: u8 = 1;
const ASK: u8 = 2;
const REACH: f32 = 2.0;
const REASON: i32 = 33;

/// `spies`: thralls who were Impostors, the others must not see that they no longer are. `deaths`: when somebody died. `takes`: body, since when, from
/// where. `judged`: until when after an exile the win is looked at.
struct State {
    thralls: RefCell<BTreeSet<u8>>, spies: RefCell<BTreeSet<u8>>, deaths: RefCell<BTreeMap<u8, f32>>, takes: Cell<Option<(u8, f32, Vector2)>>,
    seen: RefCell<(f32, Vec<(u8, Vector2)>)>, exile: Cell<bool>, judged: Cell<f32>, win: Cell<f32>, winners: RefCell<Vec<u8>>,
}
static S: MainCell<State> = MainCell::new(State {
    thralls: RefCell::new(BTreeSet::new()), spies: RefCell::new(BTreeSet::new()), deaths: RefCell::new(BTreeMap::new()), takes: Cell::new(None), seen: RefCell::new((-1.0, Vec::new())),
    exile: Cell::new(false), judged: Cell::new(0.0), win: Cell::new(0.0), winners: RefCell::new(Vec::new()),
});

pub fn create_options() {
    let k = Kind::Neutral;
    NECROMANCER.options(1625, 7.0);
    TAKES.number(1627, k, "Raising Duration", 3.0, 1.0, 8.0, 0.5, NECROMANCER.below());
    COOLDOWN.number(1628, k, "Raise Cooldown", 20.0, 0.0, 60.0, 2.5, NECROMANCER.below());
    FRESH.number(1629, k, "Corpse Freshness Window", 60.0, 10.0, 180.0, 5.0, NECROMANCER.below());
    SHARE.choice(1630, k, "Necromancer Win Threshold", &["More Than Two Thirds", "More Than Half"], NECROMANCER.below());
    LEAST.number(1631, k, "Minimum Thralls To Win", 2.0, 1.0, 5.0, 1.0, NECROMANCER.below());
    VENTS.on_off(1632, k, "Necromancer Can Use Vents", false, NECROMANCER.below());
    TASKS.on_off(1633, k, "Necromancer Has Tasks", false, NECROMANCER.below());
    NO_POLTERGEIST.on_off(1634, k, "Necromancer And Poltergeist Exclude Each Other", true, NECROMANCER.below());
    BUTTON.open();
}
uc_base::provide! {
    no_poltergeist = || NECROMANCER.active() && NO_POLTERGEIST.bool();
    shown_as_impostor = |id| NECROMANCER.active() && S.spies.borrow().contains(&id);
    swapped_vote = swapped;
}
fn thrall(id: u8) -> bool { NECROMANCER.active() && S.thralls.borrow().contains(&id) }
fn i_am_thrall() -> bool { now::me().is_some_and(|m| thrall(m.PlayerId())) }
fn reset() {
    for l in [&S.thralls, &S.spies] { l.borrow_mut().clear(); }
    S.deaths.borrow_mut().clear();
    S.seen.borrow_mut().0 = -1.0;
    S.takes.set(None); S.exile.set(false); S.judged.set(0.0); S.win.set(0.0);
}
fn chosen(p: Option<PlayerControl>, _: &[u8]) {
    reset();
    if let Some(d) = p.filter(|_| now::am_host() && !TASKS.bool()).and_then(now::data) { tasks::assign(d, &[]); }
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = r.ReadByte();
    match what {
        RAISE => if net::require_host(sender, "Necromancer.Raise") { raise(id); },
        ASK => if net::require_owner_or_host(sender, NECROMANCER.holder().unwrap_or(PlayerControl::NULL), "Necromancer.RaiseRequest") { decide(id); },
        _ => {}
    }
}

// ---- bodies

patch! { DIES = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { NECROMANCER.active() } postfix {
    if now::dead(target) { S.deaths.borrow_mut().insert(target.PlayerId(), engine::time()); }
} }
fn fresh(id: u8) -> bool { S.deaths.borrow().get(&id).is_some_and(|t| engine::time() - t <= FRESH.num()) }
/// The bodies of the map, looked for five times a second.
fn bodies() -> Vec<(u8, Vector2)> {
    let t = engine::time();
    let mut seen = S.seen.borrow_mut();
    if seen.0 < 0.0 || t - seen.0 >= 0.2 || t < seen.0 { *seen = (t, places::bodies().into_iter().map(|b| (b.ParentId(), b.TruePosition())).collect()); }
    seen.1.clone()
}
fn fresh_body(from: Vector2) -> Option<DeadBody> {
    if S.deaths.borrow().is_empty() { return None; }
    let near = bodies().into_iter().filter(|(id, at)| fresh(*id) && from.distance(*at) < REACH).min_by(|a, b| from.distance(a.1).total_cmp(&from.distance(b.1)))?;
    places::bodies().into_iter().find(|b| b.ParentId() == near.0)
}
il2::every_frame! { CHANNEL @8; while { NECROMANCER.mine() } {
    let Some((body, since, from)) = S.takes.get() else {
        let army = S.thralls.borrow().iter().filter(|id| now::player(**id).is_some_and(net::alive)).count();
        return BUTTON.label(&trf("uc.ui.necromancer.button_army_count", &[&army.to_string()]));
    };
    stay();
    let Some(me) = now::me() else { return };
    let k = (engine::time() - since) / TAKES.num();
    let (moved, gone, blocked) = (me.GetTruePosition().distance(from) > 0.5, !bodies().iter().any(|b| b.0 == body), now::meeting_or_exile() || now::i_am_dead());
    if moved || gone || blocked {
        S.takes.set(None);
        if moved { Helpers::showFlash(Color::rgb(1.0, 0.75, 0.2).alpha(0.3), 0.2, ""); } else if gone && !blocked { Helpers::showFlash(Color::rgb(0.35, 0.55, 1.0).alpha(0.3), 0.2, ""); }
    } else if k >= 1.0 {
        S.takes.set(None);
        if now::am_host() { decide(body); } else { NECROMANCER.send(ASK, |w| w.Write_Byte(body)); }
        if COOLDOWN.num() > 0.0 { BUTTON.set_cooldown(COOLDOWN.num()); BUTTON.restart(); }
    } else {
        BUTTON.label(&trf("uc.ui.necromancer.button_raise_progress", &[&((k * 100.0) as i32).to_string()]));
        if let Some(r) = BUTTON.get().and_then(|b| b.actionButtonRenderer().live()) { r.set_color(Color::WHITE.lerp(MOSS, k)); }
    }
} }
/// Host: looks at everything once more, a little more generous for the way of the message.
fn decide(id: u8) {
    if !now::am_host() || !NECROMANCER.active() { return; }
    let body = places::bodies().into_iter().find(|b| b.ParentId() == id).map(|b| b.TruePosition());
    let far = NECROMANCER.living().zip(body).map(|(n, b)| n.GetTruePosition().distance(b));
    let no = if now::meeting_or_exile() { "meeting running" } else if !now::player(id).is_some_and(now::dead) { "not dead" } else if !fresh(id) { "no longer fresh" }
        else if NECROMANCER.living().is_none() { "no living Necromancer" } else if far.is_none() { "no body" } else if far > Some(REACH + 1.0) { "too far away" } else { "" };
    if !no.is_empty() { return rlog!("[Necromancer] raising player {id} refused: {no}."); }
    NECROMANCER.send(RAISE, |w| w.Write_Byte(id));
    raise(id);
}
fn raise(id: u8) {
    let (Some(p), Some(d)) = (now::player(id), now::player(id).and_then(now::data)) else { return };
    let at = places::bodies().into_iter().find(|b| b.ParentId() == id).map(|b| b.TruePosition());
    places::remove_body(id);
    if d.IsDead() {
        let spy = role::is_impostor(p);
        p.Revive();
        RoleManager::Instance().SetRole(p, RoleTypes::Crewmate);
        if spy { S.spies.borrow_mut().insert(id); }
    }
    ports::forget_death(id);
    S.thralls.borrow_mut().insert(id);
    tasks::recount();
    if now::am_host() { tasks::assign(d, &[]); }
    rlog!("[Necromancer] raised {}, {} thralls.", people::name(p), S.thralls.borrow().len());
    if let Some(n) = NECROMANCER.holder() { NECROMANCER.did(What::Raised, n, id, n.GetTruePosition()); }
    if !now::mine(p) { return; }
    if let Some(at) = at {
        if SubmergedCompatibility::IsSubmerged() { SubmergedCompatibility::ChangeFloor(at.y > -7.0); }
        p.NetTransform().RpcSnapTo(at);
    }
    Helpers::showFlash(MOSS, 1.0, "");
    if let Some(c) = now::hud().and_then(|h| h.Chat().live()) { c.AddChat(p, &tr("uc.ui.necromancer.raised"), true); }
}

// ---- who knows whom. The Other Roles writes the names anew in every frame.

patch! { NAMES = HudManager::M_Update, (this: HudManager); while { NECROMANCER.active() && !S.thralls.borrow().is_empty() } postfix @LAST {
    let Some(me) = now::me() else { return };
    let (color, whom): (Color, Vec<u8>) = if NECROMANCER.is(me) { (MOSS, S.thralls.borrow().iter().copied().collect()) } else if thrall(me.PlayerId()) { (MOSS, vec![NECROMANCER.id()]) }
        else if !S.spies.borrow().is_empty() && role::is_impostor(me) { (role::IMPOSTOR_RED, S.spies.borrow().iter().copied().collect()) } else { return };
    for id in &whom { if let Some(n) = now::player(*id).and_then(|p| p.cosmetics().live()).and_then(|c| c.nameText().live()) { n.set_color(color.alpha(n.color().a)); } }
    let Some(m) = now::meeting().then(MeetingHud::Instance).and_then(|m| m.live()) else { return };
    for c in m.playerStates().iter().filter(|c| c.alive() && whom.contains(&c.TargetPlayerId())) { if let Some(n) = c.NameText().live() { n.set_color(color); } }
} }

// ---- host: the thralls fall with him, or he wins

il2::every_frame! { HOST @16; while { NECROMANCER.active() && now::am_host() } {
    let exile = now::exile();
    if S.exile.replace(exile) && !exile { S.judged.set(engine::time() + 5.0); }
    let Some(d) = now::player(NECROMANCER.id()).and_then(now::data) else { return };
    if (d.IsDead() || d.Disconnected()) && !now::meeting_or_exile() {
        for p in now::players().into_iter().filter(|p| net::alive(*p) && thrall(p.PlayerId())) { rlog!("[Necromancer] {} falls with him.", people::name(p)); Helpers::MurderPlayer_PlayerControl_PlayerControl_Boolean(p, p, false); }
    }
    let t = engine::time();
    if !(now::meeting() || t <= S.judged.get()) || t < S.win.get() || !outnumbered() { return; }
    S.win.set(t + 2.0);
    rlog!("[Necromancer] the dead outnumber the living.");
    if let Some(m) = GameManager::Instance().live() { m.RpcEndGame(GameOverReason(REASON), false); }
} }
fn outnumbered() -> bool {
    if NECROMANCER.living().is_none() { return false; }
    let living: Vec<u8> = now::players().into_iter().filter(|p| net::alive(*p)).map(|p| p.PlayerId()).collect();
    let thralls = living.iter().filter(|id| **id != NECROMANCER.id() && thrall(**id)).count();
    thralls >= LEAST.num().round() as usize && if SHARE.sel() == 0 { (thralls + 1) * 3 > living.len() * 2 } else { (thralls + 1) * 2 > living.len() }
}

// ---- the meeting: their votes count nothing, nobody waits for them, they do not guess

/// Whom this vote counts for after the Swapper.
fn swapped(m: MeetingHud, voted: u8) -> u8 {
    if !Swapper::swapper().live().is_some_and(|s| !now::dead(s)) { return voted; }
    let (a, b) = (Swapper::playerId1(), Swapper::playerId2());
    let there = |id: u8| id != NOBODY && m.playerStates().iter().any(|c| c.alive() && c.TargetPlayerId() == id);
    if !there(a) || !there(b) { voted } else if voted == a { b } else if voted == b { a } else { voted }
}
fn cards_of_thralls(m: MeetingHud) -> Vec<PlayerVoteArea> { m.playerStates().iter().filter(|c| c.alive() && !c.AmDead() && thrall(c.TargetPlayerId())).collect() }
patch_tor! { COUNT = Votes::M_CalculateVotes, (hud: MeetingHud) -> (votes: tor::Dict_u8_i32); while { NECROMANCER.active() && !S.thralls.borrow().is_empty() } postfix {
    if !hud.alive() || votes.is_null() { return; }
    for c in cards_of_thralls(hud).into_iter().filter(|c| c.DidVote() && !matches!(c.VotedFor(), 252 | 254 | 255)) {
        let whom = swapped(hud, c.VotedFor());
        let weight = if Mayor::voteTwice() && Mayor::mayor().live().is_some_and(|m| m.PlayerId() == c.TargetPlayerId()) { 2 } else { 1 };
        let Some(n) = votes.get(&whom) else { continue };
        if n > weight { votes.set(&whom, &(n - weight)); } else { votes.remove(&whom); }
    }
} }
patch! { NO_WAIT = MeetingHud::M_CheckForEndVoting, (this: MeetingHud); while { NECROMANCER.active() && !S.thralls.borrow().is_empty() } prefix @FIRST {
    if now::am_host() && !this.playerStates().iter().any(|c| c.alive() && !c.AmDead() && !c.DidVote() && !thrall(c.TargetPlayerId())) {
        for c in cards_of_thralls(this).into_iter().filter(|c| !c.DidVote()) { c.SetVote(253); }
    }
    Run
} }
patch_tor! { NO_GUESS = MeetingHudPatch::M_guesserOnClick, (target: i32, meeting: MeetingHud); while { NECROMANCER.active() } prefix { if i_am_thrall() && !now::i_am_dead() { Skip } else { Run } } }

// ---- the end, the vents

patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    // `reset` leaves the winners alone: The Other Roles calls it at the end of the round, before the postfix here
    prefix @LAST { *S.winners.borrow_mut() = if NECROMANCER.active() { std::iter::once(NECROMANCER.id()).chain(S.thralls.borrow().iter().copied()).collect() } else { Vec::new() }; Run }
    postfix @LAST {
        if !won() { return; }
        let l: Vec<NetworkedPlayerInfo> = S.winners.borrow().iter().filter_map(|id| now::player(*id).and_then(now::data)).collect();
        let Some((first, rest)) = l.split_first() else { return };
        winners::alone(*first, 14);
        for d in rest { winners::add(*d); }
    }
}
fn won() -> bool { tor::OnGameEndPatch::gameOverReason().0 == REASON }
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { won() } postfix @LAST { winners::banner(this, &tr("uc.ui.necromancer.win_banner"), MOSS); } }
patch_tor! { VENT = Helpers::M_roleCanUseVents, (p: PlayerControl) -> (result: bool); while { NECROMANCER.active() } postfix { if !result && NECROMANCER.is(p) && VENTS.bool() { result = true; } } }

il2::on_test! { "raise" => |a| {
    if let Some(id) = a.first().and_then(|x| x.parse().ok()) { decide(id); }
    format!("thralls {:?} spies {:?} bodies {:?} takes {:?} outnumbered {}", S.thralls.borrow(), S.spies.borrow(), bodies(), S.takes.get(), outnumbered())
}; }
