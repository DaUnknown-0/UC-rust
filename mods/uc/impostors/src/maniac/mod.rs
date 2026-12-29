//! The Maniac (Impostor): sticks a bomb on a player. After a while the carrier hears the fuse and can pass it on; whoever has it when it goes off
//! dies with all around. A meeting stops the bomb: the carrier has to defuse it there or dies when the meeting closes. The host keeps the time.
mod defuse;
use crate::murder;
use uc_base::prelude::*;
use tor::{Bomber, CustomOptionHolder, DeadPlayer_CustomDeathReason, GameHistory, Helpers, Lawyer, Medic, Mini, MurderAttemptResult, RPCProcedure, TORMapOptions, TimeMaster};

pub static MANIAC: Role = Role::new(Def {
    key: "maniac", module: 199, draft: 208, gate: |draft| draft || !EXCLUDES.bool() || !Bomber::bomber().alive(), on_set: |_, _| no_bomb(), on_reset: || { no_bomb(); DEFUSE.set(None); BLAST.set(0.0); defuse::close(); }, on_message: receive,
    residue: || { MANIAC.send(CLEAR, |_| ()); no_bomb(); }, in_pool: false, ..Def::IMPOSTOR
});
static COOLDOWN: Opt = Opt::new();
static UNAWARE: Opt = Opt::new();
static WINDOW: Opt = Opt::new();
static RANGE: Opt = Opt::new();
static HITS: Opt = Opt::new();
static PIERCES: Opt = Opt::new();
static EXCLUDES: Opt = Opt::new();
static IN_MEETINGS: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static PLANTED: Cue = Cue::new("maniac_plant", asset!("maniac_plant.ogg"));
static PASSED: Cue = Cue::new("maniac_pass", asset!("maniac_pass.ogg"));
static BOOM: Cue = art::sound("maniac_explosion");
static FUSE: Cue = art::sound("maniac_fuse");
static BOMB_ICON: Icon = Icon::new(asset!("maniac_bomb.png"), 115.0);
static PASS_ICON: Icon = Icon::new(asset!("maniac_pass.png"), 115.0);
static BOMB_LOOP: Frames = art::frames("anim.maniac_bomb_f", 115.0);
static PASS_LOOP: Frames = art::frames("anim.maniac_pass_f", 115.0);
static AIM: Aim = Aim::new(|| MANIAC.mine_alive() && BOMB.get().is_none(), role::IMPOSTOR_RED).at_crew().sparing(small_mini);
static PLANT_BUTTON: Button = Button::new(Spec {
    click: || if let Some(id) = AIM.id().filter(|_| BOMB.get().is_none()) { MANIAC.send(PLANT, |w| w.Write_Byte(id)); plant(id); AIM.clear(); PLANT_BUTTON.restart(); },
    shown: || MANIAC.mine_alive(), usable: || buttons::i_can_move() && AIM.get().is_some() && BOMB.get().is_none(), meeting_ends: Some(|| ()), icon: Some(&BOMB_ICON), frames: Some(&BOMB_LOOP), at: Grid::lowerRowCenter,
    text: "uc.ui.maniac.button_bomb", cooldown: || COOLDOWN.num(), ..Spec::NONE
});
static PASS_BUTTON: Button = Button::new(Spec {
    click: || if let (Some(b), Some(to)) = (BOMB.get(), next_carrier()) { let to = to.PlayerId(); MANIAC.send(PASS, |w| { w.Write_Byte(b.carrier); w.Write_Byte(to); }); pass(b.carrier, to); PASS_BUTTON.set_timer(0.1); },
    shown: || i_carry_it() && !now::i_am_dead(), usable: || buttons::i_can_move() && next_carrier().is_some(), meeting_ends: Some(|| ()), icon: Some(&PASS_ICON), frames: Some(&PASS_LOOP), at: Grid::upperRowLeft, key: KeyCode::G,
    text: "uc.ui.maniac.button_pass", first: || 0.0, ..Spec::NONE
});
const PLANT: u8 = 1;
const WARN: u8 = 2;
const PASS: u8 = 3;
const EXPLODE: u8 = 4;
const CLEAR: u8 = 5;
const DEFUSE_START: u8 = 6;
const DEFUSE_RESULT: u8 = 7;
const BOMB_DEATH: u8 = 8;
/// `placed`: when he stuck it on somebody. `known`: since when the carrier hears it. Passing it on changes neither.
#[derive(Clone, Copy)]
struct Bomb { carrier: u8, placed: f32, known: Option<f32> }
static BOMB: MainCell<Cell<Option<Bomb>>> = MainCell::new(Cell::new(None));
/// The kills until then come from the explosion.
static BLAST: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));

uc_base::provide! { show_explosion = explosion; }
uc_base::provide! { defuse_this_meeting = || DEFUSE.get().is_some(); force_defuse = force; defuse_gag = |seconds| defuse::open(seconds, true); }

pub fn create_options() {
    MANIAC.options(1490, 6.0);
    let k = Kind::Impostor;
    COOLDOWN.number(1492, k, "Maniac Bomb Cooldown", 25.0, 10.0, 60.0, 2.5, MANIAC.below());
    UNAWARE.number(1493, k, "Maniac Unaware Delay", 8.0, 2.0, 30.0, 1.0, MANIAC.below());
    WINDOW.number(1494, k, "Maniac Pass Window", 10.0, 3.0, 30.0, 1.0, MANIAC.below());
    RANGE.number(1495, k, "Maniac Explosion Range", 1.5, 0.5, 4.0, 0.5, MANIAC.below());
    HITS.choice(1496, k, "Maniac Explosion Hits", &["Everyone But Impostors", "Everyone But The Maniac", "Everyone"], MANIAC.below());
    PIERCES.choice(1497, k, "Maniac Bomb Pierces Shield", &["None", "Medic Shield", "Time Master Shield", "Both Shields"], MANIAC.below());
    EXCLUDES.on_off(1498, k, "Maniac And Bomber Exclude Each Other", true, MANIAC.below());
    IN_MEETINGS.on_off(1499, k, "Maniac Bomb Defuse In Meetings", true, MANIAC.below());
    SECONDS.number(1692, k, "Maniac Defuse Time", 30.0, 15.0, 60.0, 5.0, With { parent: Some(IN_MEETINGS.opt()), ..With::NONE });
    AIM.open();
    PLANT_BUTTON.open();
    PASS_BUTTON.open();
}
// The Role Draft asks its own table which roles do not go together, when it begins.
patch! { DRAFT = IntroCutscene::M_ShowTeam, (this: IntroCutscene, team: List<PlayerControl>, seconds: f32) -> (result: Obj); prefix {
    let table = CustomOptionHolder::blockedRolePairings();
    if table.is_null() { return Run; }
    let (bomber, maniac) = (RoleId::Bomber.0 as u8, MANIAC.def.draft);
    for (key, other) in [(bomber, maniac), (maniac, bomber)] {
        let mut l = table.get(&key).map_or(Vec::new(), |l| l.to_vec());
        l.retain(|x| *x != other);
        if EXCLUDES.bool() { l.push(other); }
        if l.is_empty() { table.remove(&key); } else { table.set(&key, &tor::Array_u8::of(&l)); }
    }
    Run
} }

fn small_mini(p: PlayerControl) -> bool { Mini::mini().same(p) && !Mini::isGrownUp() }
/// Whom the carrier can give it to.
fn next_carrier() -> Option<PlayerControl> { uc_base::aim::nearest(small_mini) }
fn i_carry_it() -> bool { BOMB.get().is_some_and(|b| b.known.is_some() && now::me().is_some_and(|m| m.PlayerId() == b.carrier)) }
fn is_me(id: u8) -> bool { now::me().is_some_and(|m| m.PlayerId() == id) }

fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let id = || r.ReadByte();
    let host = |name| net::require_host(sender, name);
    let own = |p: Option<PlayerControl>, name| net::require_owner_or_host(sender, p.unwrap_or(PlayerControl::NULL), name);
    match what {
        PLANT => { let id = id(); if own(MANIAC.holder(), "Maniac.PlantBomb") { plant(id); } }
        WARN => { let id = id(); if host("Maniac.WarnBomb") { warn(id); } }
        PASS => { let (from, to) = (id(), id()); if own(now::player(from), "Maniac.PassBomb") { pass(from, to); } }
        EXPLODE => { let id = id(); if host("Maniac.Explode") { explode(id); } }
        CLEAR => if host("Maniac.Clear") { no_bomb(); },
        DEFUSE_START => { let (id, seconds) = (id(), id()); if host("Maniac.DefuseStart") { start(id, seconds); } }
        DEFUSE_RESULT => { let (id, ok) = (id(), r.ReadBoolean()); if own(now::player(id), "Maniac.DefuseResult") { result(id, ok); } }
        BOMB_DEATH => { let id = id(); if host("Maniac.BombDeath") { dies(id); } }
        _ => {}
    }
}

// ---- the bomb

/// The sound of the fuse, only for the carrier.
static SOUND: MainCell<Held<AudioSource>> = MainCell::new(Held::new(AudioSource::NULL));
fn fuse(volume: f32) { SOUND.set(FUSE.start(volume, true).unwrap_or(AudioSource::NULL)); }
fn no_fuse() { if SOUND.get().alive() { FUSE.stop(); } SOUND.set(AudioSource::NULL); }
fn no_bomb() { if let Some(b) = BOMB.take() { no_fuse(); MANIAC.did(What::BombGone, None, b.carrier, Vector2::ZERO); } }
fn given(by: Option<PlayerControl>, to: u8) { MANIAC.did(What::BombGiven, by, to, now::player(to).map_or(Vector2::ZERO, |p| p.GetTruePosition())); }
fn plant(id: u8) { BOMB.set(Some(Bomb { carrier: id, placed: engine::time(), known: None })); if MANIAC.mine() { PLANTED.play_private(0.6); } given(MANIAC.holder(), id); }
fn warn(id: u8) {
    let Some(b) = BOMB.get().filter(|b| b.carrier == id) else { return };
    BOMB.set(Some(Bomb { known: Some(engine::time()), ..b }));
    if is_me(id) { fuse(0.7); }
    MANIAC.did(What::BombNoticed, None, id, Vector2::ZERO);
}
fn pass(from: u8, to: u8) {
    let Some(b) = BOMB.get().filter(|b| b.carrier == from) else { return };
    let at = now::player(from).map(|p| p.GetTruePosition());
    no_fuse();
    BOMB.set(Some(Bomb { carrier: to, ..b }));
    if b.known.is_some() && is_me(to) { fuse(0.7); }
    if let Some(at) = at.filter(|_| is_me(from) || is_me(to)) { PASSED.play_at(at, 0.8); wisp(at); }
    given(now::player(from), to);
    if b.known.is_some() { MANIAC.did(What::BombNoticed, None, to, Vector2::ZERO); }
}
fn explode(carrier: u8) {
    ports::scene_window(ports::Scene::ManiacBomb, 1.5);
    BLAST.set(engine::time() + 3.0);
    if !BOMB.get().is_some_and(|b| b.carrier == carrier) { return; }
    no_bomb();
    let Some(at) = now::player(carrier).map(|p| p.GetTruePosition()) else { return };
    if let Some(me) = now::me().filter(|m| (m.GetTruePosition() - at).magnitude() <= RANGE.num()) {
        Helpers::showFlash(Color::new(1.0, 0.3, 0.0, 0.6), 0.4, "");
        if !now::i_am_dead() && me.PlayerId() != carrier && !me.inVent() { stunned(me); }
    }
    BOOM.play_at(at, 1.0);
    explosion(at);
}
/// Whoever lives through it nearby cannot walk for a moment.
fn stunned(me: PlayerControl) {
    if !me.moveable() { return; }
    me.set_moveable(false);
    if let Some(n) = me.NetTransform().live() { n.Halt(); }
    let me = Gc::new(me);
    task::spawn(async move { task::wait(1.5).await; if me.alive() { me.set_moveable(true); } });
}

il2::every_frame! { TICK; while { BOMB.get().is_some() || DEFUSE.get().is_some() || MANIAC.mine() } {
    if now::am_host() { host(); }
    let bomb = BOMB.get();
    if MANIAC.mine() { clock(bomb); }
    let Some(b) = bomb.filter(|_| i_carry_it()) else { return };
    let home = Grid::upperRowLeft();
    PASS_BUTTON.place(if buttons::occupied(&PASS_BUTTON, home) { home + v3(0.0, 0.6, 0.0) } else { home });
    // the fuse gets louder and higher towards the end
    let Some(s) = SOUND.get().live() else { return };
    let k = (engine::time() - b.known.unwrap_or(0.0)) / WINDOW.num().max(0.1);
    s.set_volume(fx::lerp(0.7, 1.0, (k - 0.7) / 0.3));
    s.set_pitch(fx::lerp(1.0, 1.4, (k - 0.7) / 0.3));
} }
/// His button shows how long the bomb still burns.
fn clock(b: Option<Bomb>) {
    static SHOWN: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
    PLANT_BUTTON.set_cooldown(COOLDOWN.num() * if !now::me().is_some_and(|m| Mini::mini().same(m)) { 1.0 } else if Mini::isGrownUp() { 0.66 } else { 2.0 });
    let t = engine::time();
    match b {
        Some(b) => PLANT_BUTTON.set_timer(b.known.map_or(UNAWARE.num() - (t - b.placed) + WINDOW.num(), |k| WINDOW.num() - (t - k)).max(0.05)),
        None if SHOWN.get() => PLANT_BUTTON.restart(),
        None => {}
    }
    SHOWN.set(b.is_some());
}
fn host() {
    defuse_goes_on();
    let Some(b) = BOMB.get().filter(|_| MANIAC.active()) else { return };
    if now::meeting() { arm(); return no_bomb(); }
    let Some(carrier) = now::player(b.carrier).filter(|p| net::alive(*p)) else { MANIAC.send(CLEAR, |_| ()); return no_bomb() };
    let t = engine::time();
    match b.known {
        None if t - b.placed >= UNAWARE.num() => { MANIAC.send(WARN, |w| w.Write_Byte(b.carrier)); warn(b.carrier); }
        Some(since) if t - since >= WINDOW.num() => goes_off(b.carrier, carrier.GetTruePosition()),
        _ => {}
    }
}
fn goes_off(carrier: u8, at: Vector2) {
    let killer = MANIAC.holder().map_or(carrier, |m| m.PlayerId());
    let mut dying: Vec<PlayerControl> = now::players().into_iter().filter(|p| p.alive() && (p.GetTruePosition() - at).magnitude() <= RANGE.num() && can_die(*p)).collect();
    // he himself last: the others are his kills
    dying.sort_by_key(|p| p.PlayerId() == killer);
    MANIAC.send(EXPLODE, |w| w.Write_Byte(carrier));
    explode(carrier);
    let by = now::player(killer);
    for p in dying { let id = p.PlayerId(); if id == killer || by.is_none_or(|k| let_through(k, p)) { murder(killer, id); } }
    MANIAC.send(CLEAR, |_| ());
    no_bomb();
}
fn through_medic() -> bool { matches!(PIERCES.sel(), 1 | 3) }
fn through_time() -> bool { matches!(PIERCES.sel(), 2 | 3) }
fn time_shield(p: PlayerControl) -> bool { TimeMaster::shieldActive() && TimeMaster::timeMaster().same(p) }
fn can_die(p: PlayerControl) -> bool {
    if !net::alive(p) || small_mini(p) || HITS.sel() == 0 && role::is_impostor(p) || HITS.sel() == 1 && MANIAC.is(p) { return false; }
    if TORMapOptions::shieldFirstKill() && TORMapOptions::firstKillPlayer().same(p) || shields::protected(p.PlayerId()) { return false; }
    if Medic::shielded().same(p) && !through_medic() {
        // his shield flashes
        let _ = guard(|| Helpers::checkMuderAttempt(MANIAC.holder().unwrap_or(p), p, true, true, true, false));
        return false;
    }
    !time_shield(p) || through_time()
}
/// What else The Other Roles has against this kill.
fn let_through(killer: PlayerControl, p: PlayerControl) -> bool { time_shield(p) && through_time() || guard(|| Helpers::checkMuderAttempt(killer, p, true, true, true, true)).map_or(true, |r| r == MurderAttemptResult::PerformKill) }
patch_tor! { BY_BOMB = RPCProcedure::M_uncheckedMurderPlayer, (killer: u8, victim: u8, animation: u8); while { MANIAC.active() && engine::time() <= BLAST.get() } postfix {
    if let (0, Some(m), Some(v)) = (animation, MANIAC.holder().filter(|m| m.PlayerId() == killer), now::player(victim)) { GameHistory::overrideDeathReasonAndKiller(v, DeadPlayer_CustomDeathReason::Bomb, m); }
} }
patch! { TAG = HudManager::M_Update, (this: HudManager); while { BOMB.get().is_some() } postfix @LOW {
    if !i_carry_it() || now::meeting() { return; }
    let Some(name) = now::me().and_then(|m| m.cosmetics().live()).and_then(|c| c.nameText().live()) else { return };
    let (text, tag) = (name.text().to_string(), tr("uc.ui.maniac.nametag_bomb"));
    if !text.contains(&tag) { name.set_text(&(text + &tag)); }
} }

// ---- the meeting

/// Host. `from`: when it starts, `sent`: it has.
#[derive(Clone, Copy)]
struct Defuse { carrier: u8, from: f32, sent: bool, ok: bool }
static DEFUSE: MainCell<Cell<Option<Defuse>>> = MainCell::new(Cell::new(None));
static EXILED: MainCell<Cell<u8>> = MainCell::new(Cell::new(NOBODY));

fn arm() {
    let Some(b) = BOMB.get().filter(|b| now::am_host() && MANIAC.active() && IN_MEETINGS.bool() && DEFUSE.get().is_none() && now::player(b.carrier).is_some_and(net::alive)) else { return };
    DEFUSE.set(Some(Defuse { carrier: b.carrier, from: engine::time() + 3.0, sent: false, ok: false }));
    EXILED.set(NOBODY);
}
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { MANIAC.active() } postfix { arm(); no_bomb(); PLANT_BUTTON.restart(); } }
fn voting(m: MeetingHud) -> bool { m.state() != MeetingHud_VoteStates::Results && m.state() != MeetingHud_VoteStates::Proceeding }
/// Without a limit there is always enough time.
fn time_left(m: MeetingHud) -> f32 {
    let o = GameOptionsManager::Instance().currentNormalGameOptions();
    if o.is_null() || o.VotingTime() <= 0 { f32::MAX } else { (o.DiscussionTime() + o.VotingTime()) as f32 - m.discussionTimer() }
}
fn defuse_goes_on() {
    let Some(d) = DEFUSE.get().filter(|d| !d.sent && engine::time() >= d.from && !ports::crash_on_screen()) else { return };
    let Some(m) = MeetingHud::Instance().live() else { return };
    let seconds = SECONDS.num().min(time_left(m) - 3.0);
    if !voting(m) || seconds < 10.0 || !now::player(d.carrier).is_some_and(net::alive) { return DEFUSE.set(None); }
    DEFUSE.set(Some(Defuse { sent: true, ..d }));
    let seconds = seconds.round().clamp(1.0, 250.0) as u8;
    MANIAC.send(DEFUSE_START, |w| { w.Write_Byte(d.carrier); w.Write_Byte(seconds); });
    start(d.carrier, seconds);
}
fn start(id: u8, seconds: u8) { if is_me(id) && !now::i_am_dead() { defuse::open(seconds as f32, false); } }
/// The carrier says how it went.
fn send_result(ok: bool) {
    let Some(id) = now::me().map(|m| m.PlayerId()) else { return };
    MANIAC.send(DEFUSE_RESULT, |w| { w.Write_Byte(id); w.Write(ok); });
    result(id, ok);
}
fn result(id: u8, ok: bool) { if let Some(d) = DEFUSE.get().filter(|d| now::am_host() && d.carrier == id) { DEFUSE.set(Some(Defuse { ok, ..d })); } }
patch! { VOTED = MeetingHud::M_VotingComplete, (this: MeetingHud, votes: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); while { DEFUSE.get().is_some() } postfix { EXILED.set(exiled.live().map_or(NOBODY, |e| e.PlayerId())); } }
patch! { CLOSED = MeetingHud::M_Close, (this: MeetingHud); while { DEFUSE.get().is_some() || defuse::is_open() } postfix {
    defuse::close();
    let Some(d) = DEFUSE.take().filter(|d| now::am_host() && d.sent && !d.ok && d.carrier != EXILED.get() && now::player(d.carrier).is_some_and(net::alive)) else { return };
    MANIAC.send(BOMB_DEATH, |w| w.Write_Byte(d.carrier));
    dies(d.carrier);
} }
fn dies(id: u8) {
    let Some((p, d)) = now::player(id).and_then(|p| Some((p, now::data(p)?))).filter(|(_, d)| !d.IsDead()) else { return };
    if Lawyer::lawyer().alive() && p.same(Lawyer::target()) { RPCProcedure::lawyerPromotesToPursuer(); }
    p.Exiled();
    if let Some(e) = GameHistory::deadPlayers().to_vec().into_iter().rev().find(|e| !e.is_null() && e.player().same(p)) {
        e.set_deathReason(DeadPlayer_CustomDeathReason::Bomb);
        if let Some(m) = MANIAC.holder() { e.set_killerIfExisting(m); }
    }
    if now::mine(p) || MANIAC.mine() { ports::play_scene(ports::Scene::ManiacBomb, Some(d), d); }
}
/// For a host tool: this player gets the game in this meeting, with or without a bomb.
fn force(id: u8) -> String {
    let Some(m) = MeetingHud::Instance().live() else { return "The defuse minigame only runs in a meeting.".into() };
    if !now::am_host() { return "Only the host can start the defuse minigame.".into(); }
    if !voting(m) { return "The voting is over, too late for this meeting.".into(); }
    let Some(p) = now::player(id).filter(|p| net::alive(*p)) else { return "That player is not alive.".into() };
    if DEFUSE.get().is_some_and(|d| d.sent) { return "A defuse minigame already ran in this meeting.".into(); }
    if ports::crash_on_screen() { return "A system crash is on screen: start the defuse after it.".into(); }
    DEFUSE.set(Some(Defuse { carrier: id, from: engine::time(), sent: false, ok: false }));
    EXILED.set(NOBODY);
    format!("Defuse minigame starts for {} (fails = dies at the meeting's end).", people::name(p))
}

// ---- effects

const ORANGE: Color = Color::rgb(1.0, 0.55, 0.15);
fn explosion(at: Vector2) {
    const RED: Color = Color::rgb(1.0, 0.25, 0.15);
    const SOOT: Color = Color::rgb(0.25, 0.22, 0.20);
    fx::burst(fx::Burst { name: "ManiacFx", at, life: 1.15, count: 22, sprite: |i| match i % 4 { 0 => fx::streak(), 1 => fx::smoke(), _ => fx::dot() }, ..fx::Burst::NONE }, |parts, t, seed| {
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        for (i, p) in parts.iter().enumerate() {
            let (a, v) = (fx::hash(seed + i as i32) * std::f32::consts::TAU, fx::hash(seed + i as i32 * 7 + 3));
            let out = |r: f32, up: f32| p.at(v3(a.cos() * r, a.sin() * r + up, 0.0));
            match i % 4 {
                0 => { out(ease * (1.1 + 0.6 * v), 0.0); p.turn(a.to_degrees()); p.stretch(0.55 * (1.0 - t * 0.4), 0.12); p.tint(Color::WHITE.lerp(ORANGE, 0.6).alpha((1.0 - t * 1.6).max(0.0))); }
                1 => { out(0.15 + t * (0.35 + 0.3 * v), t * (0.6 + 0.4 * v)); p.scale((0.35 + 0.25 * v) * (0.5 + t)); p.tint(SOOT.alpha((1.0 - t) * 0.55)); }
                _ => { out(ease * (0.5 + 0.7 * v), a.sin() * 0.05 - t * 0.15); p.scale((0.16 + 0.12 * v) * (1.0 - t * 0.6)); p.tint(RED.lerp(ORANGE, v).alpha((1.0 - t * 1.3).max(0.0))); }
            }
        }
    });
}
/// From hand to hand.
fn wisp(at: Vector2) {
    fx::burst(fx::Burst { name: "ManiacFx", at, life: 0.55, count: 10, ..fx::Burst::NONE }, |parts, t, seed| {
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        for (i, p) in parts.iter().enumerate() {
            let (a, v) = (fx::hash(seed + i as i32) * std::f32::consts::TAU, fx::hash(seed + i as i32 * 7 + 3));
            let r = 0.08 + ease * (0.22 + 0.15 * v);
            p.at(v3(a.cos() * r, a.sin() * r + ease * 0.12, 0.0));
            p.scale((0.13 + 0.08 * v) * (1.0 - t * 0.5));
            p.tint(ORANGE.lerp(Color::WHITE, v * 0.4).alpha((1.0 - t) * 0.7));
        }
    });
}
il2::on_test! {
    // bomb [player]: he sticks it on this one; bomb pass <player>
    "bomb" => |a| {
        match a { ["pass", to] => if let (Some(b), Ok(to)) = (BOMB.get(), to.parse()) { MANIAC.send(PASS, |w| { w.Write_Byte(b.carrier); w.Write_Byte(to); }); pass(b.carrier, to); }, [id] => if let Ok(id) = id.parse() { MANIAC.send(PLANT, |w| w.Write_Byte(id)); plant(id); }, _ => {} }
        let t = engine::time();
        format!("{:?} defuse {:?} {}", BOMB.get().map(|b| (b.carrier, t - b.placed, b.known.map(|k| t - k))), DEFUSE.get().map(|d| (d.carrier, d.sent, d.ok)), defuse::state())
    };
    // defuse <player>; defuse gag; defuse cut: the right wire; defuse hit: the needle in the zone
    "defuse" => |a| match a { ["gag"] => { defuse::open(20.0, true); defuse::state() } ["cut"] | ["hit"] => { defuse::help(); defuse::state() } [id] => force(id.parse().unwrap_or(NOBODY)), _ => defuse::state() };
}
