//! The Poisoner (Impostor): his kills are poisoned. Whoever reports such a body feels sick in the next meeting and dies after some more, unless
//! the healer (the Medic, without one the Paramedic) gives him the antidote. The host counts the meetings and decides.
use crate::say;
use uc_base::prelude::*;
use tor::{Bait, DeadPlayer_CustomDeathReason, GameHistory, Lawyer, Medic, PlayerControlFixedUpdatePatch as Tor, RPCProcedure};

pub static POISONER: Role = Role::new(Def {
    key: "poisoner", module: 193, draft: 202, gate: |draft| draft || !NEEDS_HEALER.bool() || healer().is_some(), on_set: |_, _| S.antidotes.set(ANTIDOTES.num().round() as i32), on_reset: || S.clear(), on_message: receive, ..Def::IMPOSTOR
});
static MEETINGS: Opt = Opt::new();
static ANTIDOTES: Opt = Opt::new();
static NEEDS_HEALER: Opt = Opt::new();
static MOST: Opt = Opt::new();
static VIA_BAIT: Opt = Opt::new();
static OWN_REPORT: Opt = Opt::new();
static GURGLE: Cue = Cue::new("poisoner_poison", asset!("poisoner_poison.ogg"));
static CURE: Cue = Cue::new("poisoner_antidote", asset!("poisoner_antidote.ogg"));
static BUTTON: Button = Button::new(Spec {
    click: || if let Some(p) = S.near.get().live() { let id = p.PlayerId(); POISONER.send(ANTIDOTE, |w| w.Write_Byte(id)); cured(id); BUTTON.set_timer(2.0); },
    shown: || POISONER.active() && S.antidotes.get() > 0 && !S.sick.borrow().is_empty() && i_heal(), usable: || buttons::i_can_move() && S.near.get().alive() && !now::meeting(), meeting_ends: Some(|| ()),
    fallback: || now::hud().and_then(|h| h.KillButton().live()).and_then(|k| k.graphic().live()).map_or(Sprite::NULL, |g| g.sprite()), at: Grid::upperRowRight, key: KeyCode::G, text: "uc.ui.poisoner.button_antidote",
    first: || 0.0, ..Spec::NONE
});
const MARK: u8 = 1;
const CATCH: u8 = 2;
const ANTIDOTE: u8 = 3;
const DIES: u8 = 4;
/// `bodies`: poisoned and not yet reported. `sick`: player to the meetings he has left. `marked`: how many since the last meeting. `dying`: when
/// this meeting closes. `exiled`: whom it throws out. `near`: whom the healer can reach.
struct State { bodies: RefCell<BTreeSet<u8>>, sick: RefCell<BTreeMap<u8, i32>>, marked: Cell<i32>, dying: RefCell<Vec<u8>>, exiled: Cell<u8>, antidotes: Cell<i32>, near: Held<PlayerControl> }
static S: MainCell<State> = MainCell::new(State { bodies: RefCell::new(BTreeSet::new()), sick: RefCell::new(BTreeMap::new()), marked: Cell::new(0), dying: RefCell::new(Vec::new()), exiled: Cell::new(NOBODY), antidotes: Cell::new(0), near: Held::new(PlayerControl::NULL) });
impl State { fn clear(&self) { self.bodies.borrow_mut().clear(); self.sick.borrow_mut().clear(); self.marked.set(0); self.dying.borrow_mut().clear(); self.exiled.set(NOBODY); self.antidotes.set(0); self.near.set(PlayerControl::NULL); } }

pub fn create_options() {
    POISONER.options(1430, 6.0);
    let k = Kind::Impostor;
    MEETINGS.number(1432, k, "Poison Death After Meetings", 2.0, 2.0, 5.0, 1.0, POISONER.below());
    ANTIDOTES.number(1433, k, "Medic Antidote Uses Per Round", 1.0, 0.0, 5.0, 1.0, POISONER.below());
    MOST.number(1434, k, "Max Poisoned Bodies Per Round", 3.0, 1.0, 5.0, 1.0, POISONER.below());
    VIA_BAIT.on_off(1435, k, "Poisoner Poisons Himself Via Bait", false, POISONER.below());
    OWN_REPORT.on_off(1436, k, "Poisoner Poisons Himself On Self-Report", false, POISONER.below());
    NEEDS_HEALER.on_off(1437, k, "Poisoner Needs A Healer In Play", true, POISONER.below());
    BUTTON.open();
}
/// The Medic, without one the Paramedic. Alive or not.
fn healer() -> Option<PlayerControl> { Some(Medic::medic()).filter(|m| now::data(*m).is_some_and(|d| !d.Disconnected())).or_else(|| role::by_key("paramedic")?.holder().filter(|p| now::data(*p).is_some_and(|d| !d.Disconnected()))) }
fn i_heal() -> bool { !now::i_am_dead() && healer().is_some_and(now::mine) }
fn most() -> i32 { MOST.num().round() as i32 }
pub(crate) fn forget_body(player: u8) { S.bodies.borrow_mut().remove(&player); }

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = r.ReadByte();
    match what {
        MARK => if net::require_host(sender, "Poisoner.MarkBody") { poisoned(id); },
        CATCH => if net::require_host(sender, "Poisoner.PoisonReporter") { caught(id); },
        ANTIDOTE => if net::require_owner_or_host(sender, healer().unwrap_or(PlayerControl::NULL), "Poisoner.Antidote") { cured(id); },
        DIES => if net::require_host(sender, "Poisoner.PoisonDeath") { dies(id); },
        _ => {}
    }
}
fn poisoned(victim: u8) {
    S.bodies.borrow_mut().insert(victim);
    S.marked.set(S.marked.get() + 1);
    if POISONER.mine() { say(&trf("uc.ui.poisoner.marked", &[&S.marked.get(), &most()])); }
}
fn caught(reporter: u8) {
    if !POISONER.active() || S.sick.borrow().contains_key(&reporter) { return; }
    let n = MEETINGS.num().round() as i32;
    S.sick.borrow_mut().insert(reporter, n);
    if POISONER.mine() { say(&trf("uc.ui.poisoner.caught", &[&now::player(reporter).map_or("?".into(), people::name), &n])); }
}
fn cured(id: u8) {
    S.sick.borrow_mut().remove(&id);
    S.antidotes.set(S.antidotes.get() - 1);
    S.near.set(PlayerControl::NULL);
    let (healer, me) = (healer().is_some_and(now::mine), now::me().is_some_and(|m| m.PlayerId() == id));
    if !healer && !me { return; }
    if let Some(p) = now::player(id) { cleanse(p.GetTruePosition(), healer); }
    if me { CURE.play(0.8) } else { CURE.play_private(0.8) }
}
fn dies(id: u8) {
    S.sick.borrow_mut().remove(&id);
    if !POISONER.active() { return; }
    let Some((p, d)) = now::player(id).and_then(|p| Some((p, now::data(p)?))) else { return };
    if !d.IsDead() && Lawyer::lawyer().alive() && p.same(Lawyer::target()) { RPCProcedure::lawyerPromotesToPursuer(); }
    p.Exiled();
    let killer = POISONER.holder();
    if let (Some(k), Some(e)) = (killer, GameHistory::deadPlayers().to_vec().into_iter().rev().find(|e| !e.is_null() && e.player().same(p))) { e.set_deathReason(DeadPlayer_CustomDeathReason::Kill); e.set_killerIfExisting(k); }
    if now::mine(p) || POISONER.mine() { ports::play_scene(ports::Scene::Poisoner, killer.and_then(now::data), d); }
}

// ---- how it gets to somebody

patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { POISONER.active() } postfix {
    if !POISONER.is(this) || !now::dead(target) || target.same(this) { return; }
    if S.marked.get() >= most() { if POISONER.mine() { say(&trf("uc.ui.poisoner.limit", &[&most()])); } return; }
    if !now::am_host() { return; }
    let id = target.PlayerId();
    POISONER.send(MARK, |w| w.Write_Byte(id));
    poisoned(id);
} }
patch! { REPORT = PlayerControl::M_ReportDeadBody, (this: PlayerControl, target: NetworkedPlayerInfo); while { !S.bodies.borrow().is_empty() } postfix {
    if !now::am_host() || !POISONER.active() || !target.alive() { return; }
    let victim = target.PlayerId();
    if !S.bodies.borrow().contains(&victim) { return; }
    let own = POISONER.is(this);
    let by_bait = own && Bait::bait().to_vec().into_iter().any(|b| b.alive() && b.PlayerId() == victim);
    if own && !(if by_bait { VIA_BAIT.bool() } else { OWN_REPORT.bool() }) { forget_body(victim); return; }
    if !net::alive(this) { return; }
    let id = this.PlayerId();
    POISONER.send(CATCH, |w| w.Write_Byte(id));
    caught(id);
    forget_body(victim);
} }

// ---- the meetings

patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { POISONER.active() } postfix {
    S.marked.set(0);
    S.bodies.borrow_mut().clear();
    S.exiled.set(NOBODY);
    S.sick.borrow_mut().retain(|id, _| now::player(*id).is_some_and(net::alive));
    for n in S.sick.borrow_mut().values_mut() { *n -= 1; }
    *S.dying.borrow_mut() = S.sick.borrow().iter().filter(|(_, n)| **n <= 0).map(|(id, _)| *id).collect();
    if now::me().is_some_and(|m| S.sick.borrow().contains_key(&m.PlayerId())) {
        say(&tr(["uc.chat.poisoner.sick1", "uc.chat.poisoner.sick2", "uc.chat.poisoner.sick3", "uc.chat.poisoner.sick4", "uc.chat.poisoner.sick5", "uc.chat.poisoner.sick6", "uc.chat.poisoner.sick7", "uc.chat.poisoner.sick8"][round::random(8)]));
        GURGLE.play(0.8);
    }
} }
patch! { VOTED = MeetingHud::M_VotingComplete, (this: MeetingHud, votes: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); while { POISONER.active() } postfix { S.exiled.set(if exiled.alive() { exiled.PlayerId() } else { NOBODY }); } }
patch! { CLOSED = MeetingHud::M_Close, (this: MeetingHud); while { !S.dying.borrow().is_empty() } postfix {
    let due = S.dying.take();
    if !now::am_host() || !POISONER.active() { return; }
    for id in due {
        if !S.sick.borrow().contains_key(&id) { continue; }
        if id == S.exiled.get() || !now::player(id).is_some_and(net::alive) { S.sick.borrow_mut().remove(&id); continue; }
        POISONER.send(DIES, |w| w.Write_Byte(id));
        dies(id);
    }
} }

// ---- the healer

il2::every_frame! { NEAR @4; while { !S.sick.borrow().is_empty() } {
    if !POISONER.active() || !i_heal() { return; }
    stay();
    let Some(me) = now::me() else { return };
    let near = S.sick.borrow().keys().filter_map(|id| now::player(*id)).filter(|p| net::alive(*p)).map(|p| (p, crate::distance(me, p))).filter(|p| p.1 < 2.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0);
    S.near.set(near.unwrap_or(PlayerControl::NULL));
    if let Some(p) = near { Tor::setPlayerOutline(p, Color::rgb(0.10, 0.5, 0.20).lerp(Color::rgb(0.0, 1.0, 0.0), 0.5 + 0.5 * (engine::time() * 4.0).sin())); }
} }
fn cleanse(at: Vector2, private: bool) {
    const WHITE: Color = Color::rgb(0.94, 0.99, 0.96);
    const GREEN: Color = Color::rgb(0.45, 0.95, 0.55);
    fx::burst(fx::Burst { name: "PoisonerFx", at, life: 0.9, count: 15, sprite: |i| if i % 3 == 0 { fx::ring() } else { fx::dot() }, private, ..fx::Burst::NONE }, |parts, t, seed| for (i, p) in parts.iter().enumerate() {
        let (a, v) = (fx::hash(seed + i as i32) * std::f32::consts::TAU, fx::hash(seed + i as i32 * 7 + 3));
        if i % 3 == 0 {
            p.scale(0.25 + (1.0 - (1.0 - t) * (1.0 - t)) * 0.9);
            p.tint(WHITE.lerp(GREEN, 0.4).alpha((1.0 - t) * 0.7));
        } else {
            let r = 0.12 + t * (0.3 + 0.25 * v);
            p.at(v3(a.cos() * r, a.sin() * r + t * (0.5 + 0.4 * v), 0.0));
            p.scale((0.14 + 0.10 * v) * (1.0 - t * 0.5));
            p.tint(GREEN.lerp(WHITE, v).alpha((1.0 - t) * 0.85));
        }
    });
}
il2::on_test! { "poison" => |_| format!("bodies {:?} sick {:?} marked {} dying {:?} antidotes {} healer {:?}", S.bodies.borrow(), S.sick.borrow(), S.marked.get(), S.dying.borrow(), S.antidotes.get(), healer().map(|p| p.PlayerId())); }
