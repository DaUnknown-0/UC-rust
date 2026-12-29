//! The Mixer (Crewmate): he mixes a player next to him, and after the next meeting that one has another role of his team that is switched on and
//! that nobody has. The mixed one hears it in the meeting; when he is evil he may guess the Mixer once, right and the Mixer dies, wrong and he
//! dies himself. After mixing a killer the Mixer learns his old role and has no mixes left. Mixes that did nothing come back.
//! The host does all of it; the message about the role of The Other Roles makes every client do the same.
use uc_base::prelude::*;
use uc_base::moves::{self, Cause};
use uc_base::tor_roles::{self, TorRole};
use tor::{CustomOptionHolder, CustomRPC, Guesser, GuesserGM, HandleGuesser, Helpers, Medic, RPCProcedure, RoleInfo, SoundEffectsManager};

pub static MIXER: Role = Role::new(Def { key: "mixer", module: 232, color: COLOR, draft: 226, transfer: Transfer::OnlyTaken, in_pool: false, on_set: |_, _| { S.left.set(MIXES.num().round() as i32); S.host_left.set(MIXES.num().round() as i32); }, on_reset: reset, on_message: receive, ..Def::CREW });
const COLOR: Color = Color::rgb(0.20, 0.82, 0.78);
static COOLDOWN: Opt = Opt::new();
static MIXES: Opt = Opt::new();
static REVENGE: Opt = Opt::new();
static AIM: Aim = Aim::new(|| MIXER.mine_alive() && S.left.get() > 0, COLOR);
static BUTTON: Button = Button::new(Spec {
    click: || if let Some(p) = AIM.get() {
        if now::am_host() { queue(p.PlayerId()) } else { MIXER.send(MIX, |w| w.Write_Byte(p.PlayerId())); S.left.set((S.left.get() - 1).max(0)); }
        Helpers::showFlash(COLOR, 0.8, &trf("uc.ui.mixer.queued", &[&people::name(p)]));
        BUTTON.restart();
    },
    shown: || MIXER.mine_alive() && S.left.get() > 0, usable: || { BUTTON.uses(S.left.get()); buttons::i_can_move() && AIM.get().is_some() },
    fallback: || Helpers::loadSpriteFromResources("TheOtherRoles.Resources.ShiftButton.png", 115.0, true), at: Grid::lowerRowRight, key: KeyCode::F, text: "uc.ui.mixer.button", cooldown: || COOLDOWN.num(), ..Spec::NONE
});
static TARGETS: Cards = Cards::new("MixerRevenge");
const MIX: u8 = 1;
const NOTIFY: u8 = 2;
const SHOOT: u8 = 3;
const DIES: u8 = 4;
const SWAP: u8 = 5;
const RESULT: u8 = 6;
/// What became of a mix.
const REFUND: u8 = 0;
const KILLER: u8 = 1;
const NEW_ROLE: u8 = 2;
const SYNC: u8 = 3;
const DIED: u8 = 4;
/// `queued`, `may_shoot` and `host_left` belong to the host. `armed`: this player has a guess, `marked`: clicked once.
struct State { left: Cell<i32>, host_left: Cell<i32>, queued: RefCell<Vec<u8>>, may_shoot: RefCell<Vec<u8>>, armed: Cell<bool>, marked: Cell<u8> }
static S: MainCell<State> = MainCell::new(State { left: Cell::new(0), host_left: Cell::new(0), queued: RefCell::new(Vec::new()), may_shoot: RefCell::new(Vec::new()), armed: Cell::new(false), marked: Cell::new(NOBODY) });

pub fn create_options() {
    MIXER.options(1769, 6.0);
    COOLDOWN.number(1771, Kind::Crewmate, "Mix Cooldown", 30.0, 10.0, 60.0, 2.5, MIXER.below());
    MIXES.number(1772, Kind::Crewmate, "Mixes Per Game", 3.0, 1.0, 3.0, 1.0, MIXER.below());
    REVENGE.on_off(1773, Kind::Crewmate, "An Evil Mixed Player Gets A Revenge Guess", true, MIXER.below());
    BUTTON.open();
    AIM.open();
    round::after_exile("Mixer", |_| { S.may_shoot.borrow_mut().clear(); if now::am_host() { for id in S.queued.take() { swap(id); } } });
}
fn reset() { S.left.set(0); S.host_left.set(0); S.queued.borrow_mut().clear(); S.may_shoot.borrow_mut().clear(); S.armed.set(false); S.marked.set(NOBODY); AIM.clear(); }
fn say(text: &str) { if let (Some(c), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) { c.AddChat(me, text, true); } }
fn name(id: u8) -> String { now::player(id).map_or("?".into(), people::name) }

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = || r.ReadByte();
    match what {
        MIX => { let target = id(); if now::am_host() && net::require_owner_or_host(sender, MIXER.holder().unwrap_or(PlayerControl::NULL), "Mixer.Mix") { queue(target); } }
        SHOOT => { let guessed = id(); if now::am_host() && sender.alive() { shoots(sender.PlayerId(), guessed); } }
        _ if !net::require_host(sender, "Mixer") => {}
        NOTIFY => mixed(id(), r.ReadBoolean()),
        DIES => dies(id(), id(), id()),
        SWAP => change_tor_role(id(), id()),
        RESULT => { let (target, kind, left) = (id(), id(), id()); result(target, kind, left, &r.ReadString().to_string(), &r.ReadString().to_string()); }
        _ => {}
    }
}
/// Host.
fn queue(target: u8) {
    let ok = MIXER.living().is_some() && MIXER.id() != target && S.host_left.get() > 0 && !now::meeting_or_exile() && now::player(target).is_some_and(net::alive) && !S.queued.borrow().contains(&target);
    // his button has already counted it
    if !ok { return tell(target, SYNC, "", ""); }
    S.host_left.set(S.host_left.get() - 1);
    if MIXER.mine() { S.left.set(S.host_left.get()); }
    S.queued.borrow_mut().push(target);
    rlog!("[Mixer] {} is mixed after the next meeting.", name(target));
}

// ---- the meeting in between

patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { MIXER.active() || S.armed.get() } postfix @LOW {
    S.armed.set(false);
    if !now::am_host() { return; }
    S.may_shoot.borrow_mut().clear();
    for id in S.queued.borrow().clone() {
        let Some(p) = now::player(id).filter(|p| net::alive(*p)) else { continue };
        let has = Has::of(p);
        // nothing will happen to him, so he is not told
        if !has.erasable(p) || pool(&has, id).is_empty() { continue; }
        let revenge = REVENGE.bool() && has.side != Side::Crew && !HandleGuesser::isGuesser(id) && MIXER.living().is_some();
        if revenge { S.may_shoot.borrow_mut().push(id); }
        MIXER.send(NOTIFY, |w| { w.Write_Byte(id); w.Write_Byte(revenge as u8); });
        mixed(id, revenge);
    }
} }
common::for_others! { may_avenge = |id| S.may_shoot.borrow().contains(&id); }
fn mixed(id: u8, revenge: bool) {
    if revenge && !S.may_shoot.borrow().contains(&id) { S.may_shoot.borrow_mut().push(id); }
    if !now::me().is_some_and(|m| m.PlayerId() == id) { return; }
    Helpers::showFlash(COLOR, 1.5, &tr("uc.ui.mixer.mixed"));
    say(&tr("uc.ui.mixer.mixed"));
    if !revenge { return; }
    say(&tr("uc.ui.mixer.revenge"));
    S.marked.set(NOBODY);
    // the message can be faster than the meeting on this screen
    task::spawn(async {
        let end = engine::real_time() + 20.0;
        task::until(|| engine::real_time() > end || MeetingHud::Instance().live().is_some_and(|m| !m.playerStates().is_empty() && m.state() != MeetingHud_VoteStates::Animating)).await;
        if !now::meeting() { return; }
        S.armed.set(true);
        let taken = ["hypnotist", "tesla"].iter().any(|k| role::by_key(k).is_some_and(|r| r.mine()));
        for c in cards::others() { TARGETS.put(c, if taken { -0.5 } else { -0.95 }, HandleGuesser::getTargetSprite(), 0.85, clicked); }
    });
}
fn mark(id: u8) { S.marked.set(id); TARGETS.paint(|p| if p == id { Color::rgb(1.0, 0.3, 0.3) } else { Color::WHITE }); }
/// The first click marks, the second on the same one shoots.
fn clicked(target: u8) {
    let Some(me) = now::me().filter(|m| S.armed.get() && net::alive(*m) && now::meeting()) else { return };
    if S.marked.get() != target { return mark(target); }
    // as with every guess in The Other Roles: refused, told as an attempt, and not used up
    if shielded(target) {
        mark(NOBODY);
        rpc::send_raw(CustomRPC::ShieldedMurderAttempt.0 as u8, -1, |_| ());
        RPCProcedure::shieldedMurderAttempt();
        SoundEffectsManager::play("fail", 1.0, false, false);
        return;
    }
    S.armed.set(false);
    TARGETS.hide();
    if now::am_host() { shoots(me.PlayerId(), target) } else { MIXER.send(SHOOT, |w| w.Write_Byte(target)) }
}
fn shielded(id: u8) -> bool { !HandleGuesser::killsThroughShield() && Medic::shielded().live().is_some_and(|p| p.PlayerId() == id) }
/// Host.
fn shoots(shooter: u8, guessed: u8) {
    let Some(m) = MeetingHud::Instance().live().filter(|_| shooter != guessed && S.may_shoot.borrow().contains(&shooter) && !shielded(guessed)) else { return };
    S.may_shoot.borrow_mut().retain(|i| *i != shooter);
    if ![shooter, guessed].iter().all(|i| now::player(*i).is_some_and(net::alive)) || matches!(m.state(), MeetingHud_VoteStates::Results | MeetingHud_VoteStates::Proceeding) { return; }
    let dying = if MIXER.id() == guessed { guessed } else { shooter };
    MIXER.send(DIES, |w| for i in [shooter, dying, guessed] { w.Write_Byte(i); });
    dies(shooter, dying, guessed);
}
/// The shot of a Guesser, without costing one: he has none of his own to lose, and nobody else's either.
fn dies(shooter: u8, dying: u8, guessed: u8) {
    S.may_shoot.borrow_mut().retain(|i| *i != shooter);
    let (evil, nice) = (Guesser::remainingShotsEvilGuesser(), Guesser::remainingShotsNiceGuesser());
    let list = GuesserGM::guessers();
    let mode = if list.is_null() { None } else { list.to_vec().into_iter().find(|g| !g.is_null() && g.guesser().live().is_some_and(|p| p.PlayerId() == shooter)).map(|g| (g.shots(), g)) };
    let r = guard(|| RPCProcedure::guesserShoot(shooter, dying, NOBODY, RoleId::Crewmate.0 as u8));
    Guesser::set_remainingShotsEvilGuesser(evil);
    Guesser::set_remainingShotsNiceGuesser(nice);
    if let Some((shots, g)) = mode { g.set_shots(shots); }
    if let Err(e) = r { error!("[Mixer] the shot failed: {e}"); }
    if !now::i_am_dead() { return; }
    let text = trf(if dying == shooter { "uc.ui.mixer.ghost_miss" } else { "uc.ui.mixer.ghost_hit" }, &[&name(shooter), &name(guessed)]);
    if let (Some(c), Some(s)) = (now::hud().and_then(|h| h.Chat().live()), now::player(shooter)) { c.AddChat(s, &text, true); }
}

// ---- the new role

/// What a player is at the moment.
struct Has { name: String, side: Side, ours: Option<&'static Role>, id: Option<RoleId> }
impl Has {
    fn of(p: PlayerControl) -> Has {
        if let Some(r) = moves::role_of(p.PlayerId()) { return Has { name: r.name(), side: r.def.side, ours: Some(r), id: None }; }
        let (i, impostor) = (role::main_of(p), role::is_impostor(p));
        let side = if impostor { Side::Impostor } else if i.as_ref().is_some_and(|i| i.isNeutral()) { Side::Neutral } else { Side::Crew };
        Has { name: i.as_ref().map_or_else(|| "?".into(), |i| i.name().to_string()), side, ours: None, id: i.map(|i| i.roleId()) }
    }
    fn erasable(&self, p: PlayerControl) -> bool { Helpers::canBeErased(p) && self.ours.is_none_or(moves::movable) }
    fn killer(&self, p: PlayerControl) -> bool { self.side == Side::Impostor || self.id == Some(RoleId::Arsonist) || role::neutral_killer(p) }
}
#[derive(Clone, Copy)]
enum New { Tor(&'static TorRole), Ours(&'static Role) }
impl New { fn name(self) -> String { match self { New::Tor(r) => r.name(), New::Ours(r) => r.name() } } }
/// Switched on, of his side, and nobody else has it, dead or alive.
fn pool(has: &Has, target: u8) -> Vec<New> {
    let others: Vec<_> = now::players().into_iter().filter(|p| now::data(*p).is_some() && p.PlayerId() != target).collect();
    let mut held: BTreeSet<i32> = others.iter().flat_map(|p| RoleInfo::getRoleInfoForPlayer(*p, false).to_vec()).filter(|i| !i.is_null()).map(|i| i.roleId().0).collect();
    held.extend(has.id.map(|i| i.0));
    let bomber_and_maniac = role::by_key("maniac").is_some_and(|m| m.active()) && uc_base::opt::by_id(1498).is_none_or(|o| o.bool());
    let pairs = CustomOptionHolder::blockedRolePairings();
    let blocked = |r: &TorRole| r.id == RoleId::Bomber && bomber_and_maniac || !pairs.is_null() && pairs.get(&(r.id.0 as u8)).is_some_and(|p| p.to_vec().into_iter().any(|b| b < 100 && held.contains(&(b as i32))));
    let tor = tor_roles::ALL.iter().filter(|r| r.in_pool && r.side == has.side && !held.contains(&r.id.0) && r.rate() > 0 && !blocked(r)).map(New::Tor);
    let ours = role::all().into_iter().filter(|r| r.def.in_pool && r.def.side == has.side && !r.active() && r.rate.sel() > 0).map(New::Ours);
    tor.chain(ours).collect()
}
/// Host, after the exile.
fn swap(target: u8) {
    let Some(p) = now::player(target).filter(|p| net::alive(*p)) else { S.host_left.set(S.host_left.get() + 1); return tell(target, DIED, "", "") };
    let has = Has::of(p);
    let killer = has.killer(p);
    let new = if has.erasable(p) { round::choose(&pool(&has, target)) } else { None };
    if let Some(new) = new {
        moves::take_all(target);
        moves::raise(target, Cause::Mixer);
        let id = match new { New::Tor(r) => r.id.0 as u8, New::Ours(_) => NOBODY };
        MIXER.send(SWAP, |w| { w.Write_Byte(target); w.Write_Byte(id); });
        change_tor_role(target, id);
        if let New::Ours(r) = new { r.give(target); }
        tasks::recount();
    }
    let new = new.map(New::name).unwrap_or_default();
    rlog!("[Mixer] {}: {} -> {}.", people::name(p), has.name, if new.is_empty() { "no role free" } else { &new });
    let kind = if killer { S.host_left.set(0); KILLER } else if new.is_empty() { S.host_left.set(S.host_left.get() + 1); REFUND } else { NEW_ROLE };
    tell(target, kind, if killer { &has.name } else { "" }, &new);
}
fn change_tor_role(target: u8, id: u8) {
    RPCProcedure::erasePlayerRoles(target, true);
    ports::scrub_tor_roles(target);
    if id != NOBODY { RPCProcedure::setRole(id, target); }
}
fn tell(target: u8, kind: u8, old: &str, new: &str) {
    let left = S.host_left.get().clamp(0, 255) as u8;
    MIXER.send(RESULT, |w| { for i in [target, kind, left] { w.Write_Byte(i); } w.Write_String(old); w.Write_String(new); });
    result(target, kind, left, old, new);
}
fn result(target: u8, kind: u8, left: u8, old: &str, new: &str) {
    if MIXER.mine() {
        S.left.set(left as i32);
        let who = name(target);
        match kind {
            KILLER => { let t = trf("uc.ui.mixer.killer_info", &[&who, &old]); Helpers::showFlash(COLOR, 2.0, &t); say(&t); }
            REFUND => say(&trf("uc.ui.mixer.refund", &[&who])),
            DIED => say(&trf("uc.ui.mixer.target_died", &[&who])),
            NEW_ROLE => say(&trf("uc.ui.mixer.mixed_ok", &[&who])),
            _ => {}
        }
    }
    if !new.is_empty() && now::me().is_some_and(|m| m.PlayerId() == target) { let t = trf("uc.ui.mixer.new_role", &[&new]); Helpers::showFlash(COLOR, 2.0, &t); say(&t); }
}
il2::on_test! { "mix" => |a| { let Some(id) = a.first().and_then(|i| i.parse().ok()) else { return "mix <player>".into() }; let before = now::player(id).map(|p| Has::of(p).name); swap(id); format!("{before:?} -> {:?}", now::player(id).map(|p| Has::of(p).name)) }; }
