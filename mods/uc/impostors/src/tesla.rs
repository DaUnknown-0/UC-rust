//! The Tesla (Impostor): charges two players in a meeting, one plus and one minus. When they stand close together for some seconds, both die.
//! Each player can be charged once. The host counts and kills; the two see their pole and hear how little time is left.
use crate::{attempt, distance, living, murder, say};
use uc_base::prelude::*;
use tor::{Helpers, MurderAttemptResult, RPCProcedure, TimeMaster};

pub static TESLA: Role = Role::new(Def {
    key: "tesla", module: 190, draft: 200, own_reveal: true, on_set: appointed, on_reset: || { discharge(); CHARGED.borrow_mut().clear(); GRACE.set(0.0); close_cards(); KEEP.take(); SPARKS.take(); }, on_message: receive,
    residue: || { TESLA.send(CLEAR, |_| ()); discharge(); }, ..Def::IMPOSTOR
});
const PLUS: Color = Color::rgb(0.12, 0.72, 1.0);
const MINUS: Color = Color::rgb(1.0, 0.55, 0.0);
static REACH: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static LIVING: Opt = Opt::new();
static SELF: Opt = Opt::new();
static SELF_DIES: Opt = Opt::new();
static GRACE_TIME: Opt = Opt::new();
static NO_MEDIC: Opt = Opt::new();
static ENDS: Opt = Opt::new();
static WARNING: Cue = art::sound("tesla_warning");
static PROMOTED: Cue = art::sound("tesla_promote");
static BANG: Cue = art::sound("tesla_discharge");
static PULSE: Cue = Cue::new("tesla_pulse", asset!("tesla_pulse.ogg"));
static SELECT: Cue = Cue::new("tesla_select", asset!("tesla_select.ogg"));
const CHARGE: u8 = 1;
const CLEAR: u8 = 2;
const KILL: u8 = 3;
/// `left`: seconds until the discharge. The host counts for the kill, each of the two for his own warning.
#[derive(Clone, Copy)]
struct Pair { plus: u8, minus: u8, left: f32, danger: bool, next_pulse: f32 }
impl Pair { fn has(&self, id: u8) -> bool { self.plus == id || self.minus == id } fn players(&self) -> Option<(PlayerControl, PlayerControl)> { Some((now::player(self.plus)?, now::player(self.minus)?)).filter(|(a, b)| net::alive(*a) && net::alive(*b)) } }
static PAIR: MainCell<Cell<Option<Pair>>> = MainCell::new(Cell::new(None));
/// Who has been charged in this game.
static CHARGED: MainCell<RefCell<BTreeSet<u8>>> = MainCell::new(RefCell::new(BTreeSet::new()));
/// Nothing happens until then: after the start and after each meeting.
static GRACE: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));

pub fn create_options() {
    TESLA.options(1400, 6.0);
    let k = Kind::Impostor;
    REACH.number(1402, k, "Tesla Charge Trigger Distance", 1.5, 0.5, 3.0, 0.25, TESLA.below());
    SECONDS.number(1403, k, "Tesla Charge Countdown (sec)", 5.0, 1.0, 15.0, 0.5, TESLA.below());
    LIVING.number(1404, k, "Tesla Minimum Alive Players For Charges", 4.0, 2.0, 10.0, 1.0, TESLA.below());
    SELF.on_off(1405, k, "Tesla Can Charge Itself", false, TESLA.below());
    SELF_DIES.on_off(1406, k, "Self-Charge Also Kills The Tesla", true, With { parent: Some(SELF.opt()), ..With::NONE });
    GRACE_TIME.number(1407, k, "Tesla Grace Seconds After Meeting", 5.0, 0.0, 30.0, 1.0, TESLA.below());
    NO_MEDIC.on_off(1408, k, "Tesla Discharge Ignores The Medic Shield", false, TESLA.below());
    ENDS.on_off(1409, k, "Tesla Charges End With The Tesla", true, TESLA.below());
}
fn appointed(p: Option<PlayerControl>, _: &[u8]) {
    discharge();
    GRACE.set(engine::time() + GRACE_TIME.num());
    if p.is_some_and(now::mine) { Helpers::showFlash(role::IMPOSTOR_RED, 2.5, tr("uc.ui.tesla.promote_flash").as_str()); PROMOTED.play_private(0.8); }
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = || r.ReadByte();
    let tesla = || TESLA.holder().unwrap_or(PlayerControl::NULL);
    match what {
        CHARGE => { let (plus, minus) = (id(), id()); if net::require_owner_or_host(sender, tesla(), "Tesla.SetCharges") && valid(plus, minus) { charge(plus, minus); } }
        CLEAR => if net::require_owner_or_host(sender, tesla(), "Tesla.Clear") { discharge(); },
        KILL => { let (plus, minus) = (id(), id()); if net::require_host(sender, "Tesla.KillFx") { strikes(plus, minus); } }
        _ => {}
    }
}
fn may_have(id: u8) -> bool { now::player(id).is_some_and(net::alive) && !CHARGED.borrow().contains(&id) && (SELF.bool() || id != TESLA.id()) }
fn valid(plus: u8, minus: u8) -> bool { plus != minus && may_have(plus) && may_have(minus) }
fn charge(plus: u8, minus: u8) {
    PAIR.set(Some(Pair { plus, minus, left: SECONDS.num(), danger: false, next_pulse: 0.0 }));
    CHARGED.borrow_mut().extend([plus, minus]);
}
fn discharge() { PAIR.set(None); POLE.hide(); STATUS.hide(); }
fn close_together(a: PlayerControl, b: PlayerControl) -> bool { distance(a, b) <= REACH.num() }

// ---- the round

static IN_MEETING: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
il2::every_frame! { TICK; while { TESLA.active() } {
    let meeting = now::meeting();
    if IN_MEETING.replace(meeting) && !meeting { GRACE.set(engine::time() + GRACE_TIME.num()); }
    if !SPARKS.borrow().is_empty() || PAIR.get().is_some() { shown(meeting); }
    if now::am_host() && !meeting { count(); }
} }
fn count() {
    let Some(mut pair) = PAIR.get() else { return };
    let players = pair.players().filter(|_| !ENDS.bool() || TESLA.living().is_some());
    let Some((plus, minus)) = players else { TESLA.send(CLEAR, |_| ()); return discharge() };
    if living() < LIVING.num() as usize || engine::time() < GRACE.get() || !close_together(plus, minus) { return; }
    // the warning of the host himself runs on the same pair
    if !pair.has(PlayerControl::LocalPlayer().PlayerId()) { pair.left -= engine::delta_time(); PAIR.set(Some(pair)); }
    if pair.left <= 0.0 { kill(plus, minus); }
}
fn kill(plus: PlayerControl, minus: PlayerControl) {
    let tesla = TESLA.holder().filter(|t| now::data(*t).is_some_and(|d| !d.Disconnected()));
    let spared = |p: PlayerControl| TESLA.is(p) && !SELF_DIES.bool();
    let allowed = |p: PlayerControl| attempt(tesla.unwrap_or(p), p, true, NO_MEDIC.bool()) == MurderAttemptResult::PerformKill;
    // his shield turns back the time for everybody, then nobody dies
    let time = |p: PlayerControl| TimeMaster::shieldActive() && TimeMaster::timeMaster().same(p);
    let mut dying: Vec<PlayerControl> = [plus, minus].into_iter().filter(|p| !spared(*p)).collect();
    if let Some(p) = dying.iter().copied().find(|p| time(*p)) { allowed(p); dying.clear(); }
    dying.retain(|p| allowed(*p));
    let id = |p: PlayerControl| if dying.iter().any(|d| d.same(p)) { p.PlayerId() } else { NOBODY };
    let (a, b) = (id(plus), id(minus));
    TESLA.send(KILL, |w| { w.Write_Byte(a); w.Write_Byte(b); });
    strikes(a, b);
    // he himself last: the others are his kills
    dying.sort_by_key(|p| TESLA.is(*p));
    for p in dying { let id = p.PlayerId(); murder(tesla.map_or(id, |t| t.PlayerId()), id); }
    TESLA.send(CLEAR, |_| ());
    discharge();
}

uc_base::provide! { show_discharge = |at| lightning(Some(at), None); }
/// (kill timer, since when, victims): the discharge must not reset the kill cooldown of the Tesla.
static KEEP: MainCell<RefCell<Option<(f32, f32, Vec<u8>)>>> = MainCell::new(RefCell::new(None));
fn strikes(plus: u8, minus: u8) {
    for id in [plus, minus] { if id != NOBODY { ports::scene_for(id, ports::Scene::Tesla, 5.0, -1); } }
    let (a, b) = (now::player(plus), now::player(minus));
    if a.is_none() && b.is_none() { return; }
    if let Some(me) = now::me().filter(|_| TESLA.mine_alive()) { *KEEP.borrow_mut() = Some((me.killTimer(), engine::time(), [a, b].into_iter().flatten().filter(|p| !p.same(me)).map(|p| p.PlayerId()).collect())); }
    lightning(a.map(|p| p.GetTruePosition()), b.map(|p| p.GetTruePosition()));
}
patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { KEEP.borrow().is_some() } postfix {
    if !now::mine(this) || !target.alive() { return; }
    let mut keep = KEEP.borrow_mut();
    let Some((timer, since, victims)) = keep.as_mut() else { return };
    let Some(i) = victims.iter().position(|v| *v == target.PlayerId()) else { return };
    victims.swap_remove(i);
    let (timer, fresh, over) = (*timer, engine::time() - *since < 2.0, victims.is_empty());
    if over { *keep = None; }
    drop(keep);
    if fresh && !now::i_am_dead() { this.SetKillTimer(timer); }
} }

// ---- what the two and he see

static POLE: fx::Badge = fx::Badge::new("TeslaChargeIndicator", v3(0.0, -2.6, -50.0), 2.2);
static STATUS: fx::Badge = fx::Badge::new("TeslaSelfStatus", v3(-3.3, -2.15, -50.0), 1.3);
static BOLT: MainCell<RefCell<Vec<fx::Part>>> = MainCell::new(RefCell::new(Vec::new()));
fn shown(meeting: bool) {
    let (t, pair, me) = (engine::time(), PAIR.get(), now::me());
    // he: are they close to each other?
    match pair.and_then(|p| p.players()).filter(|_| !meeting && TESLA.mine_alive()) {
        Some((a, b)) => { let close = close_together(a, b); STATUS.show(&tr(if close { "uc.ui.tesla.self_status_closing" } else { "uc.ui.tesla.self_status_separated" }), if close { Color::rgb(1.0, 0.55, 0.3) } else { Color::rgb(0.7, 0.7, 0.7) }); }
        None => STATUS.hide(),
    }
    let mine = me.filter(|m| net::alive(*m)).and_then(|m| Some((m, pair.filter(|p| p.has(m.PlayerId()))?))).filter(|_| !meeting && living() >= LIVING.num() as usize);
    let Some((me, mut pair)) = mine else { POLE.hide(); return sparks(me, None) };
    let (plus, grace) = (pair.plus == me.PlayerId(), t < GRACE.get());
    let danger = !grace && now::player(if plus { pair.minus } else { pair.plus }).is_some_and(|o| net::alive(o) && close_together(me, o));
    if danger {
        pair.left = (pair.left - engine::delta_time()).max(0.0);
        if !pair.danger { Helpers::showFlash(Color::rgb(1.0, 0.1, 0.1), 0.6, ""); WARNING.play(0.8); pair.next_pulse = t + 0.15; }
        if t >= pair.next_pulse { PULSE.play(0.6); pair.next_pulse = t + fx::lerp(0.9, 0.18, 1.0 - pair.left / SECONDS.num()); }
    }
    pair.danger = danger;
    PAIR.set(Some(pair));
    let own = if plus { PLUS } else { MINUS };
    let (key, color) = if danger {
        let x = t * fx::lerp(2.5, 10.0, 1.0 - pair.left / SECONDS.num());
        ("uc.ui.tesla.indicator_danger", Color::rgb(1.0, 0.85, 0.85).lerp(Color::rgb(1.0, 0.05, 0.05), 1.0 - (x % 2.0 - 1.0).abs()))
    } else if grace { ("uc.ui.tesla.indicator_grace", Color::rgb(0.45, 0.85, 0.45)) } else { ("uc.ui.tesla.indicator_charged", own) };
    POLE.show(&trf(key, &[&if plus { "+" } else { "-" }]), color);
    bolt(color);
    sparks(Some(me), danger.then_some(own));
}
/// Two strokes beside the text.
fn bolt(color: Color) {
    let Some(label) = POLE.label().live() else { return };
    let mut bolt = BOLT.borrow_mut();
    if !bolt.first().is_some_and(|b| b.there()) {
        *bolt = [(-1.95, 0.11), (-1.85, -0.07)].into_iter().map(|(x, y)| {
            let b = fx::Part::new(label.gameObject(), "bolt", fx::streak());
            b.r.gameObject().set_layer(label.gameObject().layer());
            b.at(v3(x, y, -0.1));
            b.turn(-50.0);
            b.stretch(0.16, 0.09);
            b
        }).collect();
    }
    for b in bolt.iter() { b.tint(color); }
}
/// Sparks around him while it is dangerous. `glow` falls within 0.4 s when it is over.
struct Sparks { go: Gc<GameObject>, parts: Vec<fx::Part>, glow: f32, tint: Color }
impl Drop for Sparks { fn drop(&mut self) { if let Some(go) = self.go.live() { UObject::Destroy(go); } } }
static SPARKS: MainCell<RefCell<Vec<Sparks>>> = MainCell::new(RefCell::new(Vec::new()));
fn sparks(me: Option<PlayerControl>, on: Option<Color>) {
    let mut all = SPARKS.borrow_mut();
    let Some(me) = me else { return all.clear() };
    if let (Some(tint), true) = (on, all.is_empty()) {
        let go = fx::root("TeslaSparks", me.GetTruePosition(), -1.0);
        stream::hide(go);
        all.push(Sparks { go: Gc::new(go), parts: fx::parts(go, 12, |_| fx::dot()).into_iter().map(|p| p.additive()).collect(), glow: 1.0, tint });
    }
    let Some(s) = all.first_mut() else { return };
    s.glow = if on.is_some() { 1.0 } else { s.glow - engine::delta_time() / 0.4 };
    if s.glow <= 0.0 || !s.go.alive() { return all.clear(); }
    s.go.transform().set_position(me.GetTruePosition().xy0().with_z(-1.0));
    let t = engine::time();
    for (i, p) in s.parts.iter().enumerate() {
        let n = i as f32;
        let (a, r) = (t * (3.0 + n * 0.7) + n * 1.3, 0.25 + 0.25 * (t * 5.0 + n).sin().abs());
        p.at(v3(a.cos() * r, a.sin() * r, 0.0));
        p.tint(s.tint.alpha((0.35 + 0.65 * (t * 12.0 + n * 2.0).sin().abs()) * s.glow));
        p.scale((0.18 + 0.06 * (i % 3) as f32) * fx::lerp(0.55, 1.0, s.glow));
    }
}
/// The discharge: sparks at both, a chain between them.
fn lightning(plus: Option<Vector2>, minus: Option<Vector2>) {
    const CLUSTER: usize = 12;
    const LINKS: usize = 7;
    let chain = PLUS.lerp(MINUS, 0.5);
    let ends: Vec<(Vector2, Color)> = [plus.map(|p| (p, PLUS)), minus.map(|p| (p, MINUS))].into_iter().flatten().collect();
    let Some(near) = now::me().and_then(|m| ends.iter().map(|e| (e.0 - m.GetTruePosition()).magnitude()).min_by(f32::total_cmp)) else { return };
    if near <= 12.0 { Helpers::showFlash(chain, 0.55, ""); }
    for e in &ends { BANG.play_from(e.0, 1.0, 3.0, 12.0); }
    let middle = ends.iter().fold(Vector2::ZERO, |s, e| s + e.0) * (1.0 / ends.len() as f32);
    let count = ends.len() * CLUSTER + if ends.len() == 2 { LINKS } else { 0 };
    fx::burst(fx::Burst { name: "TeslaDischarge", at: middle, z: -1.0, life: 0.7, count, sprite: |i| if i >= 2 * CLUSTER || i % 3 == 0 { fx::streak() } else { fx::spark() }, additive: true, ..fx::Burst::NONE }, move |parts, t, _| {
        let (time, fade) = (engine::time(), 1.0 - t);
        for (i, p) in parts.iter().enumerate() {
            let n = (i % CLUSTER) as f32;
            if let Some((at, tint)) = ends.get(i / CLUSTER) {
                let (a, r) = (time * (14.0 + n * 1.3) + n * 1.7, 0.15 + 0.45 * (time * 22.0 + n).sin().abs());
                p.at((*at - middle + v2(a.cos(), a.sin()) * r).xy0());
                p.scale(0.16 + 0.08 * (i % 3) as f32);
                p.tint(tint.alpha((0.4 + 0.6 * (time * 30.0 + n * 2.0).sin().abs()) * fade));
            } else {
                let (from, way) = (ends[0].0, ends[1].0 - ends[0].0);
                let long = way.magnitude();
                let side = if long > 0.001 { v2(-way.y, way.x) * (1.0 / long) } else { Vector2::ZERO };
                let shake = (fx::hash(n as i32) - 0.5) * 0.22 + (time * 26.0 + n * 3.1).sin() * 0.02;
                p.at((from + way * ((n + 0.5) / LINKS as f32) + side * shake - middle).xy0());
                p.turn(way.y.atan2(way.x).to_degrees());
                p.stretch((long / LINKS as f32 * 1.6).clamp(0.1, 1.2), 0.10);
                p.tint(chain.alpha((0.5 + 0.5 * (time * 34.0 + n * 2.7).sin().abs()) * fade));
            }
        }
    });
}

// ---- the meeting: first plus, then minus, minus once more to confirm

static CARDS: Cards = Cards::new("TeslaCharge");
struct Choice { plus: Cell<Option<u8>>, minus: Cell<Option<u8>>, done: Cell<bool> }
static CHOICE: MainCell<Choice> = MainCell::new(Choice { plus: Cell::new(None), minus: Cell::new(None), done: Cell::new(false) });
fn close_cards() { CHOICE.plus.set(None); CHOICE.minus.set(None); CHOICE.done.set(false); }
fn open_cards(m: MeetingHud) {
    close_cards();
    CARDS.remove();
    if !TESLA.mine_alive() { return; }
    for c in m.playerStates().iter().filter(|c| c.alive() && !c.AmDead() && may_have(c.TargetPlayerId())) { CARDS.put(c, cards::place(false), Sprite::NULL, 1.0, clicked); }
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { TESLA.active() } postfix { discharge(); open_cards(this); } }
fn paint() {
    let (plus, minus, done) = (CHOICE.plus.get(), CHOICE.minus.get(), CHOICE.done.get());
    CARDS.paint(|p| if plus == Some(p) { PLUS } else if minus == Some(p) { MINUS } else if done { Color::rgb(0.5, 0.5, 0.5) } else { Color::WHITE });
}
fn clicked(id: u8) {
    let Some(m) = MeetingHud::Instance().live().filter(|m| m.state() != MeetingHud_VoteStates::Results) else { return };
    let c = &*CHOICE;
    if c.done.get() || !TESLA.mine_alive() { return; }
    if !now::player(id).is_some_and(net::alive) { return; }
    // one of the two has died since
    for s in [&c.plus, &c.minus] { if s.get().is_some_and(|p| !now::player(p).is_some_and(net::alive)) { s.set(None); } }
    match (c.plus.get(), c.minus.get()) {
        (Some(plus), Some(minus)) if id == minus => return confirm(plus, minus, m),
        (Some(plus), _) if id == plus => c.plus.set(None),
        (_, Some(minus)) if id == minus => c.minus.set(None),
        (Some(_), Some(_)) => return,
        (None, _) => { c.plus.set(Some(id)); SELECT.play_private(0.6); }
        (_, None) => { c.minus.set(Some(id)); SELECT.play_private(0.6); }
    }
    if c.plus.get().is_some() && c.minus.get() == Some(id) { say(&tr("uc.chat.tesla.confirm_hint")); }
    paint();
}
fn confirm(plus: u8, minus: u8, _: MeetingHud) {
    if !valid(plus, minus) { return; }
    TESLA.send(CHARGE, |w| { w.Write_Byte(plus); w.Write_Byte(minus); });
    charge(plus, minus);
    CHOICE.done.set(true);
    SELECT.play_private(0.8);
    paint();
    let name = |id| now::player(id).map_or("?".into(), people::name);
    say(&trf("uc.chat.tesla.charged", &[&name(plus), &name(minus)]));
}
// One of the two was guessed: both can be charged again, and he chooses anew.
patch_tor! { GUESSED = RPCProcedure::M_guesserShoot, (killer: u8, dying: u8, guessed: u8, number: u8); while { TESLA.active() } postfix {
    CHARGED.borrow_mut().remove(&dying);
    let Some(pair) = PAIR.get().filter(|p| p.has(dying)) else { return };
    CHARGED.borrow_mut().remove(&if dying == pair.plus { pair.minus } else { pair.plus });
    discharge();
    if let Some(m) = MeetingHud::Instance().live().filter(|_| TESLA.mine_alive()) { open_cards(m); say(&tr("uc.chat.tesla.refund")); }
    rlog!("[Tesla] the charged player {dying} was guessed, the charge is given back.");
} }
il2::on_test! {
    // charge <plus> <minus>: as he does in the meeting
    "charge" => |a| { let id = |i: usize| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(NOBODY); if a.len() == 2 { clicked(id(0)); clicked(id(1)); clicked(id(1)); } format!("{:?} grace {:.1}", PAIR.get().map(|p| (p.plus, p.minus, p.left, p.danger)), GRACE.get() - engine::time()) };
}
