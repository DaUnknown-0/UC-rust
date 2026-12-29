//! Gambler (modifier): he bets on what the round will do. Won bets make him faster, do tasks of his or slow down the kills of the Impostors, lost
//! ones do the opposite. The host keeps the books and pays; the panel is in `panel.rs`, the rules are in `bets.rs`.
use uc_base::prelude::*;
use crate::player_tuning as tuning;
use tor::{Helpers, RPCProcedure, Sidekick, Swapper, TheOtherRoles_Mayor as Mayor};
mod bets;
mod panel;
use bets::{Bet, End, On, Poll, Rule, Seen, RULES};

pub static GAMBLER: Role = Role::new(Def {
    key: "gambler", module: 215, color: GREEN, base: RoleId(230), candidate: |p| !role::is_impostor(p) && role::main_of(p).is_none_or(|i| !i.isNeutral()),
    on_set: |p, _| changed(p), on_reset: reset, on_message: receive, ..Def::MODIFIER
});
const GREEN: Color = Color::rgb(0.35, 0.85, 0.45);
static COOLDOWN: Opt = Opt::new();
static AT_ONCE: Opt = Opt::new();
static WINDOW: Opt = Opt::new();
static TASKS: Opt = Opt::new();
static VOTES: Opt = Opt::new();
static SPEED: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static KILL_COOLDOWN: Opt = Opt::new();
static TELL: Opt = Opt::new();

const REQUEST: u8 = 1;
const PLACE: u8 = 2;
const SETTLE: u8 = 3;
const GRANT: u8 = 4;
const REVERT: u8 = 5;
const ANNOUNCE: u8 = 6;

/// A player whose values the Gambler has changed: until when, what was there before, and his own part in it.
#[derive(Clone, Copy)]
struct Changed { until: f32, before: (f32, f32, bool, bool), speed: f32, cooldown: f32 }
#[derive(Default)]
struct Books {
    bets: Vec<Bet>, next: u8, last: Option<u8>, wait: f32, result: Option<(String, f32)>,
    seen: Seen, sabotage: bool, reporter: u8, speed_later: Option<f32>, cooldown_later: Option<bool>, changed: BTreeMap<u8, Changed>, cooldown_now: Option<f32>, again: Option<(Vec<u32>, f32)>,
}
static B: std::sync::LazyLock<MainCell<RefCell<Books>>> = std::sync::LazyLock::new(|| MainCell::new(RefCell::new(Books { reporter: NOBODY, ..Books::default() })));
fn books<R>(f: impl FnOnce(&mut Books) -> R) -> R { f(&mut B.borrow_mut()) }

pub fn create_options() {
    GAMBLER.options(1610, 6.0);
    let n = |o: &'static Opt, id, name, value, min, max, step| o.number(id, Kind::Modifier, name, value, min, max, step, GAMBLER.below());
    n(&COOLDOWN, 1612, "Gambler Bet Cooldown", 45.0, 10.0, 180.0, 5.0);
    n(&AT_ONCE, 1613, "Gambler Open Bets At Once", 2.0, 1.0, 5.0, 1.0);
    n(&WINDOW, 1614, "Gambler Kill Bet Window", 30.0, 10.0, 120.0, 5.0);
    n(&TASKS, 1615, "Gambler Task Bet Threshold", 4.0, 2.0, 10.0, 1.0);
    n(&VOTES, 1616, "Gambler Vote Bet Threshold", 3.0, 2.0, 8.0, 1.0);
    n(&SPEED, 1617, "Gambler Speed Change", 15.0, 5.0, 50.0, 5.0);
    n(&SECONDS, 1618, "Gambler Speed Effect Duration", 30.0, 10.0, 120.0, 5.0);
    n(&KILL_COOLDOWN, 1619, "Gambler Kill Cooldown Change", 5.0, 1.0, 20.0, 1.0);
    TELL.on_off(1620, Kind::Modifier, "Impostors Are Told About Cooldown Changes", true, GAMBLER.below());
    panel::open();
}
fn reset() { *B.borrow_mut() = Books { reporter: NOBODY, ..Books::default() }; panel::clear(); }
/// A new carrier, or none any more. The open bets go with the old one.
fn changed(p: Option<PlayerControl>) {
    let id = p.map(|p| p.PlayerId());
    let old = books(|b| {
        if b.last != id { b.bets.retain(|b| b.settled); b.wait = 0.0; }
        b.last = id;
        if id.is_none() { core::mem::take(&mut b.changed) } else { BTreeMap::new() }
    });
    if now::am_host() { for (player, c) in old { restore(player, c); } }
}
/// On this client only: whoever becomes somebody else's man stops betting.
fn withdraw() { if GAMBLER.active() { GAMBLER.set(NOBODY, &[]); } }
uc_base::provide! { withdraw_bets = withdraw; }

fn open_bets() -> usize { books(|b| b.bets.iter().filter(|b| !b.settled).count()) }
fn most_bets() -> usize { AT_ONCE.num().round() as usize }
fn may_bet() -> bool { GAMBLER.mine_alive() && !now::meeting_or_exile() && books(|b| b.wait) <= 0.0 && open_bets() < most_bets() }
fn label(r: &Rule) -> String {
    let n = match r.on { On::KillInWindow => WINDOW.num(), On::Votes => VOTES.num(), On::Tasks => TASKS.num(), _ => return tr(&format!("uc.gambler.bet.{}", r.key)) };
    trf(&format!("uc.gambler.bet.{}", r.key), &[&(n.round() as i32)])
}

// ---- messages

fn request(on: u8, target: u8) {
    GAMBLER.send(REQUEST, |w| { w.Write_Byte(on); w.Write_Byte(target); });
    if now::am_host() { if let Some(me) = now::me() { accept(on, target, me); } }
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let host = |what: &str| net::require_host(sender, what);
    match what {
        REQUEST => { let (on, target) = (r.ReadByte(), r.ReadByte()); if now::am_host() { accept(on, target, sender); } }
        PLACE => { let (id, on, target) = (r.ReadByte(), r.ReadByte(), r.ReadByte()); if host("Gambler.PlaceBet") { place(id, on, target); } }
        SETTLE => { let (id, how) = (r.ReadByte(), r.ReadByte()); if host("Gambler.Settle") { settled(id, match how { 0 => End::Lost, 1 => End::Won, _ => End::Void }); } }
        GRANT => { let n = r.ReadByte(); if host("Gambler.GrantTasks") { grant(n); } }
        REVERT => { let ids = (0..r.ReadByte()).map(|_| r.ReadUInt32()).collect(); if host("Gambler.RevertTasks") { do_again(ids); } }
        ANNOUNCE => { let (won, seconds) = (r.ReadBoolean(), r.ReadSingle()); if host("Gambler.Announce") { announce(won, seconds); } }
        _ => {}
    }
}
/// Host: is this bet allowed?
fn accept(on: u8, target: u8, sender: PlayerControl) {
    let Some(g) = GAMBLER.living().filter(|g| sender.alive() && sender.same(*g)) else { return };
    let Some(rule) = RULES.get(on as usize) else { return };
    if now::meeting_or_exile() || open_bets() >= most_bets() { return; }
    let target = if rule.needs_target { target } else { NOBODY };
    if rule.needs_target && !now::player(target).is_some_and(|t| net::alive(t) && !t.same(g)) { return; }
    if rule.on == On::DeadlySabotage && deadly_sabotage() { return rlog!("[Gambler] bet refused: the sabotage already runs."); }
    if books(|b| b.bets.iter().any(|b| !b.settled && b.on == on && b.target == target)) { return; }
    let id = books(|b| { let id = b.next; b.next = b.next.wrapping_add(1); id });
    GAMBLER.send(PLACE, |w| { w.Write_Byte(id); w.Write_Byte(on); w.Write_Byte(target); });
    place(id, on, target);
}
fn place(id: u8, on: u8, target: u8) {
    if on as usize >= RULES.len() { return; }
    let wait = if GAMBLER.mine() { Some(COOLDOWN.num()) } else { None };
    books(|b| {
        if b.bets.iter().any(|b| b.id == id) { return; }
        b.bets.push(Bet { id, on, target, placed: engine::time(), settled: false });
        if let Some(w) = wait { b.wait = w; }
    });
    rlog!("[Gambler] bet {id}: {} on {target}.", RULES[on as usize].key);
}
fn settle(bet: &Bet, how: End) {
    // a dead Gambler neither wins nor loses
    let how = if GAMBLER.living().is_some() { how } else { End::Void };
    GAMBLER.send(SETTLE, |w| { w.Write_Byte(bet.id); w.Write_Byte(match how { End::Lost => 0, End::Won => 1, End::Void => 2 }); });
    settled(bet.id, how);
    if how != End::Void { pay(bet.rule().tier, how == End::Won); }
}
fn settled(id: u8, how: End) {
    let Some(on) = books(|b| b.bets.iter_mut().find(|b| b.id == id).map(|b| { b.settled = true; b.on })) else { return };
    let rule = &RULES[on as usize];
    rlog!("[Gambler] bet {id} ({}): {how:?}.", rule.key);
    if !GAMBLER.mine() { return; }
    let text = trf(match how { End::Void => "uc.gambler.result_push", End::Won => "uc.gambler.result_won", End::Lost => "uc.gambler.result_lost" }, &[&label(rule)]);
    books(|b| b.result = Some((text, engine::time() + 8.0)));
}

// ---- what a bet pays (host)

fn pay(tier: u8, won: bool) {
    match tier {
        1 | 2 => run(won),
        3 | 4 => if !tasks_change(won, 1) { run(won); },
        5 => kills_change(won),
        _ => { if !tasks_change(won, 2) { run(won); } kills_change(won); }
    }
}
fn write(player: u8, speed: Option<f32>, cooldown: Option<f32>, until: f32) {
    let now = (tuning::speed_of(player), tuning::cooldown_of(player), tuning::vent_banned(player), tuning::vent_granted(player));
    let mut c = books(|b| b.changed.get(&player).copied()).unwrap_or(Changed { until, before: now, speed: 1.0, cooldown: 1.0 });
    c.until = c.until.max(until);
    books(|b| b.changed.insert(player, c));
    // his own part from before is taken out first, what a host tool has set stays
    let (s, k) = (speed.map_or(now.0, |s| now.0 / c.speed * s), cooldown.map_or(now.1, |k| now.1 / c.cooldown * k));
    if tuning::send_tune(player, s, k, now.2, now.3) {
        c.speed = speed.unwrap_or(c.speed);
        c.cooldown = cooldown.unwrap_or(c.cooldown);
        books(|b| b.changed.insert(player, c));
    }
}
fn restore(player: u8, c: Changed) {
    let (speed, cooldown, banned, granted) = c.before;
    if (speed - 1.0).abs() < 1e-5 && (cooldown - 1.0).abs() < 1e-5 && !banned && !granted { tuning::send_clear(player); } else { tuning::send_tune(player, speed, cooldown, banned, granted); }
}
fn run(won: bool) {
    let k = SPEED.num() / 100.0;
    let speed = if won { 1.0 + k } else { 1.0 - k };
    if now::meeting_or_exile() { return books(|b| b.speed_later = Some(speed)); }
    if let Some(g) = GAMBLER.holder() { write(g.PlayerId(), Some(speed), None, engine::time() + SECONDS.num()); }
}
/// How many tasks he gets for nothing, or has to do once more. False: there is none.
fn tasks_change(won: bool, count: usize) -> bool {
    let Some(d) = GAMBLER.holder().and_then(now::data).filter(|d| !d.Tasks().is_null()) else { return false };
    let all: Vec<(u32, u8, bool)> = d.Tasks().iter().filter(|t| !t.is_null()).map(|t| (t.Id(), t.TypeId(), t.Complete())).collect();
    if won {
        let n = all.iter().filter(|t| !t.2).count().min(count) as u8;
        if n == 0 { return false; }
        GAMBLER.send(GRANT, |w| w.Write_Byte(n));
        grant(n);
        return true;
    }
    let done: Vec<u32> = all.iter().filter(|t| t.2).map(|t| t.0).collect();
    if done.is_empty() { return false; }
    let keep = done[..done.len() - count.min(done.len())].to_vec();
    // the whole list is dealt anew; what stays done he does again by himself at once
    tasks::expect(GAMBLER.id(), keep.iter().copied());
    tasks::assign(d, &all.iter().map(|t| t.1).collect::<Vec<_>>());
    GAMBLER.send(REVERT, |w| { w.Write_Byte(keep.len().min(255) as u8); for i in keep.iter().take(255) { w.Write_UInt32(*i); } });
    rlog!("[Gambler] {} task(s) taken back, {} are done again.", done.len() - keep.len(), keep.len());
    do_again(keep);
    true
}
fn kills_change(won: bool) {
    if now::meeting_or_exile() { return books(|b| b.cooldown_later = Some(won)); }
    let change = KILL_COOLDOWN.num();
    let base = GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown().max(1.0);
    let k = ((base + if won { change } else { -change }) / base).clamp(0.1, 5.0);
    books(|b| b.cooldown_now = Some(k));
    for p in now::players().into_iter().filter(|p| kills(*p)) { write(p.PlayerId(), None, Some(k), engine::time() + 600.0); }
    if TELL.bool() {
        GAMBLER.send(ANNOUNCE, |w| { w.Write(won); w.Write_Single(change); });
        announce(won, change);
    }
}
fn is_sidekick(id: u8) -> bool { Sidekick::sidekick().live().is_some_and(|s| s.PlayerId() == id) }
fn kills(p: PlayerControl) -> bool { now::data(p).is_some_and(|d| !d.Disconnected() && d.Role().live().is_some_and(|r| r.IsImpostor() || is_sidekick(d.PlayerId()))) }

// ---- what the carrier does for it

fn grant(count: u8) {
    let Some(me) = now::me().filter(|_| GAMBLER.mine()) else { return };
    let Some(d) = now::data(me).filter(|d| !d.Tasks().is_null()) else { return };
    let open: Vec<u32> = d.Tasks().iter().filter(|t| !t.is_null() && !t.Complete()).map(|t| t.Id()).take(count as usize).collect();
    for i in open { me.RpcCompleteTask(i); }
}
fn do_again(ids: Vec<u32>) {
    if !GAMBLER.mine() { return; }
    books(|b| { let l = b.again.get_or_insert_with(|| (Vec::new(), 0.0)); for i in ids { if !l.0.contains(&i) { l.0.push(i); } } l.1 = engine::time(); });
}
/// As soon as the new list has arrived and its tasks stand in the world, after 8 seconds in any case.
fn finish_again() {
    let Some((ids, since)) = books(|b| b.again.clone()) else { return };
    let Some((me, d)) = now::me().and_then(|m| Some((m, now::data(m)?))).filter(|(m, d)| !d.Tasks().is_null() && !m.myTasks().is_null()) else { return };
    let open = |id: u32| { let t = d.FindTaskById(id); !t.is_null() && !t.Complete() };
    let there: BTreeSet<u32> = me.myTasks().iter().filter(|t| t.alive()).map(|t| t.Id()).collect();
    if !ids.iter().all(|i| open(*i) && there.contains(i)) && engine::time() - since < 8.0 { return; }
    books(|b| b.again = None);
    let l: Vec<u32> = ids.iter().copied().filter(|i| open(*i)).collect();
    for i in &l { me.RpcCompleteTask(*i); }
    rlog!("[Gambler] {} of {} task(s) done again.", l.len(), ids.len());
}
fn announce(won: bool, seconds: f32) {
    let Some((me, chat)) = now::me().zip(now::hud().and_then(|h| h.Chat().live())).filter(|(m, _)| role::is_impostor(*m)) else { return };
    chat.AddChat(me, &trf(if won { "uc.gambler.announce_worse" } else { "uc.gambler.announce_better" }, &[&seconds]), true);
}

// ---- what the host watches

fn watching() -> bool { GAMBLER.active() && now::am_host() }
fn deadly_sabotage() -> bool {
    [SystemTypes::Reactor, SystemTypes::Laboratory].into_iter().any(|s| sabotage::system::<ReactorSystemType>(s).is_some_and(|r| r.IsActive())) || sabotage::system::<LifeSuppSystemType>(SystemTypes::LifeSupp).is_some_and(|o| o.IsActive())
}
patch_tor! { SIDEKICK = RPCProcedure::M_jackalCreatesSidekick, (target: u8); while { GAMBLER.active() } postfix {
    if !is_sidekick(target) { return; }
    if GAMBLER.id() == target { rlog!("[Gambler] the carrier became a Sidekick, no more bets."); withdraw(); }
    // he kills from now on: what the others already have counts for him as well
    if let Some(k) = books(|b| b.cooldown_now).filter(|_| now::am_host()) { write(target, None, Some(k), engine::time() + 600.0); }
} }
patch! { KILL = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { GAMBLER.active() } postfix {
    if !target.alive() || !now::dead(target) { return; }
    let (id, t) = (target.PlayerId(), engine::time());
    if now::am_host() { books(|b| { b.seen.kills.push(t); b.seen.died(id, t); }); }
    if id == GAMBLER.id() { books(|b| b.bets.retain(|b| b.settled)); }
} }
patch! { GONE = PlayerControl::M_Exiled, (this: PlayerControl); while { watching() } postfix {
    if this.alive() && now::dead(this) && !now::meeting_or_exile() { let (id, t) = (this.PlayerId(), engine::time()); books(|b| b.seen.died(id, t)); }
} }
patch! { TASK = PlayerControl::M_CompleteTask, (this: PlayerControl, task: u32); while { watching() } postfix {
    if !this.alive() || now::data(this).is_none() || tasks::expected(this.PlayerId(), task) || Helpers::hasFakeTasks(this) { return; }
    let (id, t) = (this.PlayerId(), engine::time());
    books(|b| b.seen.tasks.entry(id).or_default().push(t));
} }
patch! { REPORT = PlayerControl::M_ReportDeadBody, (this: PlayerControl, body: NetworkedPlayerInfo); while { watching() } postfix {
    if this.alive() { let id = if body.is_null() { NOBODY } else { this.PlayerId() }; books(|b| b.reporter = id); }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { watching() } postfix {
    let (t, window, tasks) = (engine::time(), WINDOW.num(), TASKS.num().round() as usize);
    let l: Vec<(Bet, End)> = books(|b| b.bets.iter().filter(|x| !x.settled && !x.rule().at_vote).map(|x| (*x, bets::after_round(x, &b.seen, t, window, tasks, |p| now::player(p).is_some_and(net::alive)))).collect());
    for (b, how) in l { settle(&b, how); }
} }
patch! { VOTED = MeetingHud::M_VotingComplete, (this: MeetingHud, states: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); while { watching() } postfix {
    let id = |p: PlayerControl| p.live().map(|p| p.PlayerId());
    let cards = this.playerStates().iter().filter(|c| c.alive()).map(|c| (c.TargetPlayerId(), c.VotedFor())).collect();
    let swap = Swapper::swapper().live().filter(|s| now::data(*s).is_some_and(|d| !d.IsDead())).map(|_| (Swapper::playerId1(), Swapper::playerId2())).filter(|s| s.0 != NOBODY && s.1 != NOBODY);
    let poll = Poll::new(cards, GAMBLER.id(), id(Mayor::mayor()).filter(|_| Mayor::voteTwice()), swap);
    let (out, votes) = (if exiled.is_null() { None } else { Some(exiled.PlayerId()) }, VOTES.num().round() as i32);
    let l: Vec<(Bet, End)> = books(|b| b.bets.iter().filter(|x| !x.settled && x.rule().at_vote).map(|x| (*x, bets::after_vote(x, &poll, out, tie, votes, b.reporter, GAMBLER.id()))).collect());
    for (b, how) in l { settle(&b, how); }
} }
patch! { CLOSED = MeetingHud::M_Close, (this: MeetingHud); while { GAMBLER.active() } postfix {
    let host = now::am_host();
    // the kill cooldowns of this round are over, his own speed runs on until its time
    let over: Vec<u8> = now::players().into_iter().filter(|p| now::data(*p).is_some_and(|d| d.Role().live().is_some_and(|r| r.IsImpostor() || is_sidekick(d.PlayerId())))).map(|p| p.PlayerId()).collect();
    let l: Vec<(u8, Changed)> = books(|b| {
        b.seen = Seen::default();
        b.sabotage = false;
        b.reporter = NOBODY;
        b.bets.clear();
        b.wait = 0.0;
        if !host { return Vec::new(); }
        b.cooldown_now = None;
        over.into_iter().filter_map(|p| b.changed.remove(&p).map(|c| (p, c))).collect()
    });
    for (p, c) in l { restore(p, c); }
} }
every_frame! { TICK; while { GAMBLER.active() } {
    if is_sidekick(GAMBLER.id()) { return withdraw(); }
    let (meeting, t, dt) = (now::meeting_or_exile(), engine::time(), engine::delta_time());
    if GAMBLER.mine() { finish_again(); if !meeting { books(|b| b.wait = (b.wait - dt).max(0.0)); } }
    if !now::am_host() { return; }
    if !meeting && now::ship() {
        let (speed, won) = books(|b| (b.speed_later.take(), b.cooldown_later.take()));
        if let Some((s, g)) = speed.zip(GAMBLER.living()) { write(g.PlayerId(), Some(s), None, t + SECONDS.num()); }
        if let Some(won) = won { kills_change(won); }
        let on = deadly_sabotage();
        books(|b| { if on && !b.sabotage { b.seen.sabotages.push(t); } b.sabotage = on; });
    }
    let over: Vec<(u8, Changed)> = books(|b| { let l: Vec<_> = b.changed.iter().filter(|c| t >= c.1.until).map(|c| (*c.0, *c.1)).collect(); for (p, _) in &l { b.changed.remove(p); } l });
    for (p, c) in over { restore(p, c); }
} }

il2::on_test! {
    // bet: what is open; bet <number> [player]: places one now; bet pay <tier> <0|1>
    "bet" => |a| {
        if a.first() == Some(&"pay") { pay(a.get(1).and_then(|x| x.parse().ok()).unwrap_or(1), a.get(2) == Some(&"1")); }
        else if let Some(on) = a.first().and_then(|x| x.parse().ok()) { books(|b| b.wait = 0.0); request(on, a.get(1).and_then(|x| x.parse().ok()).unwrap_or(NOBODY)); }
        let changed: Vec<String> = books(|b| b.changed.keys().copied().collect::<Vec<_>>()).into_iter().map(|p| format!("{p}: {}", tuning::describe(p))).collect();
        books(|b| format!("{} wait {:.0} result {:?} changed {changed:?}", b.bets.iter().map(|b| format!("{}->{}{}", b.rule().key, b.target, if b.settled { " settled" } else { "" })).collect::<Vec<_>>().join(", "), b.wait, b.result.as_ref().map(|r| &r.0)))
    };
}
