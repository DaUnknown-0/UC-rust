//! The Copycat (Neutral): what he sees others do he can do too. He keeps only a few abilities, the oldest goes when a new one comes, and he wins
//! with the winners when he lives and has used enough of them. The host decides what he has seen; only a jump into a vent he reports himself.
use uc_base::prelude::*;
use tor::{Camouflager, CustomRPC, Helpers, Jackal, Mini, Morphling, MurderAttemptResult, RPCProcedure, Sidekick, Spy, TheOtherRoles_Deputy as Deputy, TheOtherRoles_Sheriff as Sheriff, TimeMaster, Trapper};

pub static COPYCAT: Role = Role::new(Def {
    key: "copycat", module: 206, color: COLOR, draft: 211, transfer: Transfer::Free, passive: || true,
    on_set: set, on_reset: reset, on_message: receive, ..Def::NEUTRAL
});
const COLOR: Color = Color::rgb(0.85, 0.45, 0.85);
const PALE: Color = Color::rgb(0.95, 0.90, 0.98);
static MOST: Opt = Opt::new();
static TASKS: Opt = Opt::new();
static NEEDED: Opt = Opt::new();
static LEARNS: Cue = Cue::new("copycat_learn", asset!("copycat_learn.ogg"));
static WARDS: Cue = Cue::new("copycat_ward", asset!("copycat_ward.ogg"));
static MISSES: Cue = Cue::new("copycat_miss", asset!("copycat_miss.ogg"));
/// The numbers go over the wire.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Can { Camo, Morph, Ward, Shoot, Vent }
impl Can {
    const ALL: [Can; 5] = [Can::Camo, Can::Morph, Can::Ward, Can::Shoot, Can::Vent];
    fn read(r: MessageReader) -> Option<Can> { Can::ALL.get(r.ReadByte() as usize).copied() }
    fn known(self) -> bool { S.knows.borrow().contains(&self) }
    fn shown(self) -> bool { COPYCAT.mine_alive() && self.known() }
}
/// `used`: a bit for each ability. `before_vent`: his role in the game before he learned to vent, for the host. `real_camo`: the Camouflager's timer a frame ago.
struct State { knows: RefCell<Vec<Can>>, used: Cell<u8>, camo: Cell<Option<f32>>, morph: Cell<Option<(u8, f32)>>, ward: Cell<Option<f32>>, before_vent: Cell<Option<RoleTypes>>, real_camo: Cell<f32>, winner: Cell<u8> }
static S: MainCell<State> = MainCell::new(State { knows: RefCell::new(Vec::new()), used: Cell::new(0), camo: Cell::new(None), morph: Cell::new(None), ward: Cell::new(None), before_vent: Cell::new(None), real_camo: Cell::new(0.0), winner: Cell::new(NOBODY) });
const USE: u8 = 1;
const LEARN: u8 = 2;
const MISS: u8 = 3;
uc_base::provide! { winning_copycat = || S.winner.get(); copycat_look = |p| S.camo.get().is_some() || S.morph.get().is_some() && COPYCAT.is(p); }

fn or(seconds: f32, default: f32) -> f32 { if seconds > 0.0 { seconds } else { default } }
macro_rules! button { ($name:ident, $can:ident, $key:ident, $at:ident, $text:literal, $cooldown:expr, $target:expr, $usable:expr, $picture:expr) => {
    static $name: Button = Button::new(Spec {
        click: || { let t: Option<u8> = $target; if let Some(t) = t { let write = |w: MessageWriter| { w.Write_Byte(Can::$can as u8); w.Write_Byte(t); }; COPYCAT.send(USE, write); uses(Can::$can, t); $name.set_cooldown(or($cooldown, 25.0)); $name.restart(); } },
        shown: || Can::$can.shown(), usable: || buttons::i_can_move() && !now::meeting_or_exile() && $usable, fallback: || $picture, at: Grid::$at, key: KeyCode::$key, text: $text,
        cooldown: || or($cooldown, 25.0), first: || or($cooldown, 25.0), meeting_ends: Some(|| ()), ..Spec::NONE
    });
} }
fn picture(name: &str) -> Sprite { Helpers::loadSpriteFromResources(&format!("TheOtherRoles.Resources.{name}Button.png"), 115.0, true) }
button!(CAMO, Camo, H, lowerRowLeft, "uc.ui.copycat.button_camo", Camouflager::cooldown(), Some(NOBODY), S.camo.get().is_none(), picture("Camo"));
button!(MORPH, Morph, G, lowerRowCenter, "uc.ui.copycat.button_morph", Morphling::cooldown(), nearest(5.0), S.morph.get().is_none() && nearest(5.0).is_some(), picture("Morph"));
button!(WARD, Ward, F, lowerRowRight, "uc.ui.copycat.button_shield", TimeMaster::cooldown(), Some(NOBODY), S.ward.get().is_none(), picture("TimeShield"));
button!(SHOOT, Shoot, Q, upperRowRight, "uc.ui.copycat.button_shoot", Sheriff::cooldown(), nearest(uc_base::aim::kill_range()), nearest(uc_base::aim::kill_range()).is_some(), now::hud().and_then(|h| h.KillButton().live()).and_then(|k| k.graphic().live()).map_or(Sprite::NULL, |g| g.sprite()));

pub fn create_options() {
    COPYCAT.options(1520, 6.0);
    MOST.number(1522, Kind::Neutral, "Copycat Max Stored Abilities", 3.0, 1.0, 5.0, 1.0, COPYCAT.below());
    TASKS.on_off(1523, Kind::Neutral, "Copycat Gets Fake Tasks", true, COPYCAT.below());
    NEEDED.number(1524, Kind::Neutral, "Copycat Abilities Needed To Win", 1.0, 0.0, 5.0, 1.0, COPYCAT.below());
    for b in [&CAMO, &MORPH, &WARD, &SHOOT] { b.open(); }
}
fn forget() { S.knows.borrow_mut().clear(); S.used.set(0); S.camo.set(None); S.morph.set(None); S.ward.set(None); S.before_vent.set(None); S.real_camo.set(0.0); }
fn reset() { forget(); hide_aura(); }
fn set(p: Option<PlayerControl>, _: &[u8]) {
    if S.camo.get().is_some() { camo_ends(); }
    forget();
    if let Some(p) = p { if !TASKS.bool() { Helpers::clearAllTasks(p); } }
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let owner = |what| net::require_owner_or_host(sender, COPYCAT.holder().unwrap_or(PlayerControl::NULL), what);
    match what {
        USE => { let (can, target) = (Can::read(r), r.ReadByte()); if let Some(c) = can { if owner("Copycat.Use") { uses(c, target); } } }
        LEARN => if let Some(c) = Can::read(r) { if owner("Copycat.Learn") { learns(c); } },
        MISS => if net::require_host(sender, "Copycat.Miss") { misses(); },
        _ => {}
    }
}

// ---- learning

fn learn(c: Can) { COPYCAT.send(LEARN, |w| w.Write_Byte(c as u8)); learns(c); }
fn learns(c: Can) {
    let most = MOST.num().round() as usize;
    let Some(p) = COPYCAT.living().filter(|_| !c.known() && most > 0) else { return };
    let old = { let mut k = S.knows.borrow_mut(); let old = if k.len() >= most { Some(k.remove(0)) } else { None }; k.push(c); old };
    if old == Some(Can::Vent) { vent_role_ends(p); }
    if COPYCAT.mine() {
        LEARNS.play_private(0.7);
        if let Some(b) = [&CAMO, &MORPH, &WARD, &SHOOT].get(c as usize) { b.set_timer(b.get().map_or(10.0, |b| b.MaxTimer()).min(10.0)); }
    }
    if c == Can::Vent && now::am_host() && !role::is_impostor(p) {
        if let Some(r) = now::data(p).and_then(|d| d.Role().live()) { S.before_vent.set(Some(r.Role())); p.RpcSetRole(RoleTypes::Engineer, false); }
    }
}
fn vent_role_ends(p: PlayerControl) {
    let Some(before) = S.before_vent.take().filter(|_| now::am_host()) else { return };
    if now::data(p).and_then(|d| d.Role().live()).is_some_and(|r| r.Role() == RoleTypes::Engineer) { p.RpcSetRole(before, false); }
}
/// Within his light and not behind a wall.
fn sees(p: PlayerControl) -> bool {
    let (Some(me), Some(ship)) = (COPYCAT.living(), ShipStatus::Instance().live()) else { return false };
    let (from, to) = (me.GetTruePosition(), p.GetTruePosition());
    now::data(me).is_some_and(|d| (to - from).magnitude() <= ship.CalculateLightRadius(d)) && places::free_line(from, to)
}
/// Host: somebody did it, in front of him or with him.
fn done(c: Can, by: &[PlayerControl]) { if !c.known() && COPYCAT.living().is_some() && (by.is_empty() || by.iter().any(|p| p.alive() && (COPYCAT.is(*p) || sees(*p)))) { learn(c); } }
fn watching() -> bool { COPYCAT.active() && now::am_host() }
patch_tor! { CAMOUFLAGED = RPCProcedure::M_camouflagerCamouflage, (); while { watching() } postfix { if Camouflager::camouflager().alive() { done(Can::Camo, &[]); } } }
patch_tor! { MORPHED = RPCProcedure::M_morphlingMorph, (target: u8); while { watching() } postfix { if let Some(m) = Morphling::morphling().live() { done(Can::Morph, &[m]); } } }
patch_tor! { WARDED = RPCProcedure::M_timeMasterShield, (); while { watching() } postfix { if let Some(t) = TimeMaster::timeMaster().live() { done(Can::Ward, &[t]); } } }
patch! { KILLED = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { watching() } postfix { if now::dead(target) { done(Can::Shoot, &[this, target]); } } }
patch! { VENTED = Vent::M_EnterVent, (this: Vent, p: PlayerControl); while { COPYCAT.mine_alive() } postfix { if !Can::Vent.known() && p.alive() && !now::mine(p) && sees(p) { learn(Can::Vent); } } }

// ---- using it

fn uses(c: Can, target: u8) {
    let Some(me) = COPYCAT.living().filter(|_| c.known()) else { return };
    let t = now::player(target);
    match c {
        Can::Camo => camo_begins(),
        Can::Morph => if let Some(t) = t { S.morph.set(Some((t.PlayerId(), engine::time() + or(Morphling::duration(), 10.0)))); if Camouflager::camouflageTimer() <= 0.0 { look(); } shimmer(me.GetTruePosition()); COPYCAT.did(What::Changed, me, t.PlayerId(), me.GetTruePosition()); },
        Can::Ward => { S.ward.set(Some(engine::time() + or(TimeMaster::shieldDuration(), 3.0))); if COPYCAT.mine() { WARDS.play_private(0.8); } }
        Can::Shoot => if let Some(t) = t { if COPYCAT.mine() { tracer(me.GetTruePosition(), t.GetTruePosition()); } shoot(me, t); },
        Can::Vent => {}
    }
    S.used.set(S.used.get() | 1 << c as u8);
}
fn nearest(range: f32) -> Option<u8> {
    let from = now::me()?.GetTruePosition();
    let near = now::players().into_iter().filter(|p| net::alive(*p) && !now::mine(*p) && !p.inVent()).map(|p| (p.PlayerId(), p.GetTruePosition())).map(|(id, at)| (id, at, (at - from).magnitude()));
    near.filter(|(_, at, far)| *far < range && places::free_line(from, *at)).min_by(|a, b| a.2.total_cmp(&b.2)).map(|(id, ..)| id)
}
/// Host. The rules of the Sheriff.
fn shoot(me: PlayerControl, t: PlayerControl) {
    if !now::am_host() || !net::alive(t) { return; }
    let miss = || { COPYCAT.send(MISS, |_| ()); misses(); };
    if Helpers::checkMuderAttempt(me, t, false, false, false, false) != MurderAttemptResult::PerformKill { return miss(); }
    let legal = role::is_impostor(t) && (!Mini::mini().same(t) || Mini::isGrownUp()) || Sheriff::spyCanDieToSheriff() && Spy::spy().same(t) || Sheriff::canKillNeutrals() && Helpers::isNeutral(t) || Jackal::jackal().same(t) || Sidekick::sidekick().same(t);
    let dying = if legal { t } else if !Helpers::checkArmored(me, true, false, true) { me } else { return miss() };
    let (me, dying) = (me.PlayerId(), dying.PlayerId());
    rpc::send_raw(CustomRPC::UncheckedMurderPlayer.0 as u8, -1, |w| for b in [me, dying, 255] { w.Write_Byte(b); });
    RPCProcedure::uncheckedMurderPlayer(me, dying, 255);
}
fn misses() { if COPYCAT.mine() { MISSES.play_private(0.6); Helpers::showFlash(Color::rgb(0.75, 0.08, 0.08).alpha(0.28), 0.22, ""); } }

fn warded(p: PlayerControl) -> bool { COPYCAT.is(p) && COPYCAT.living().is_some() }
patch_tor! { ATTEMPT = Helpers::M_checkMuderAttempt, (killer: PlayerControl, target: PlayerControl, block_rewind: bool, ignore_blank: bool, ignore_dead: bool, ignore_medic: bool) -> (result: MurderAttemptResult); while { S.ward.get().is_some() } prefix {
    if warded(target) { result = MurderAttemptResult::SuppressKill; Skip } else { Run }
} }
patch! { CLICK = KillButton::M_DoClick, (this: KillButton); while { S.ward.get().is_some() } prefix @FIRST { if warded(this.currentTarget()) { this.set_currentTarget(PlayerControl::NULL); } Run } }
patch_tor! { VENTS = Helpers::M_roleCanUseVents, (p: PlayerControl) -> (result: bool); while { COPYCAT.active() } postfix { if !result && Can::Vent.known() && COPYCAT.is(p) && COPYCAT.living().is_some() { result = true; } } }
patch! { VENT = Vent::M_Use, (this: Vent); while { Can::Vent.shown() } postfix {
    let (Some(me), used) = (now::me(), S.used.get() & 1 << Can::Vent as u8 != 0) else { return };
    if used || Deputy::handcuffedPlayers().contains(&me.PlayerId()) || Trapper::playersOnMap().contains(&me.PlayerId()) { return; }
    COPYCAT.send(USE, |w| { w.Write_Byte(Can::Vent as u8); w.Write_Byte(NOBODY); });
    uses(Can::Vent, NOBODY);
} }

// ---- how players look

fn grey(p: PlayerControl) { Helpers::setLook(p, "", 6, "", "", "", "", true) }
fn camo_begins() {
    S.camo.set(Some(engine::time() + or(Camouflager::duration(), 10.0)));
    if Helpers::MushroomSabotageActive() { return; }
    Helpers::showFlash(Color::rgb(0.65, 0.65, 0.70).alpha(0.35), 0.25, "");
    for p in now::players() { grey(p); }
}
fn camo_ends() {
    S.camo.set(None);
    if Helpers::MushroomSabotageActive() || Camouflager::camouflageTimer() > 0.0 { return; }
    Helpers::showFlash(Color::rgb(0.65, 0.65, 0.70).alpha(0.30), 0.20, "");
    for p in now::players() { if now::data(p).is_some() { Helpers::setDefaultLook(p, true); } }
    look();
}
fn morph_ends() { S.morph.set(None); look(); if let Some(p) = COPYCAT.holder() { shimmer(p.GetTruePosition()); } }
/// How the Copycat himself has to look right now.
fn look() {
    let Some(p) = COPYCAT.holder() else { return };
    if S.camo.get().is_some() { return grey(p); }
    match S.morph.get().and_then(|(id, _)| now::player(id)).and_then(now::data) {
        Some(d) => { let o = d.DefaultOutfit(); Helpers::setLook(p, d.PlayerName(), o.ColorId(), o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true); }
        None => Helpers::setDefaultLook(p, true),
    }
}
il2::every_frame! { TICK @8; while { COPYCAT.active() } {
    let (now, over) = (engine::time(), |at: Option<f32>| at.is_some_and(|at| engine::time() >= at));
    if S.camo.get().is_some() || S.morph.get().is_some() || S.ward.get().is_some() { stay(); }
    if over(S.ward.get()) { S.ward.set(None); }
    if over(S.camo.get()) { camo_ends(); }
    if S.morph.get().is_some_and(|(_, at)| now >= at) { morph_ends(); }
    // when the real one ends, everybody gets his own look back
    let real = Camouflager::camouflageTimer();
    if real > 0.0 && (S.camo.get().is_some() || S.morph.get().is_some()) { stay(); }
    if S.real_camo.replace(real) > 0.0 && real <= 0.0 && !Helpers::MushroomSabotageActive() {
        if S.camo.get().is_some() { for p in now::players() { grey(p); } } else if S.morph.get().is_some() { look(); }
    }
    aura();
} }
// The Other Roles writes the names again in every frame
il2::late_frame! { NAMES @8; while { S.camo.get().is_some() || S.morph.get().is_some() } {
    stay();
    if now::meeting() || Helpers::MushroomSabotageActive() || Camouflager::camouflageTimer() > 0.0 { return; }
    let write = |p: PlayerControl, text: Str| if let Some(t) = p.cosmetics().live().and_then(|c| c.nameText().live()) { if !t.text().same(text) { t.set_text(text); } };
    if S.camo.get().is_some() { for p in now::players() { write(p, Str::new("")); } return; }
    let (Some(p), Some(d), Some(me)) = (COPYCAT.holder(), S.morph.get().and_then(|(id, _)| now::player(id)).and_then(now::data), now::me()) else { return };
    write(p, if Helpers::hidePlayerName(me, p) { Str::new("") } else { d.PlayerName() });
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { COPYCAT.active() } postfix { S.ward.set(None); if S.camo.get().is_some() { camo_ends(); } if S.morph.get().is_some() { morph_ends(); } } }

// ---- the end

patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, end: EndGameResult);
    prefix @LAST {
        let reason = end.GameOverReason().0;
        let reason = match ports::original_reason(reason) { r if r >= 0 => r, _ => reason };
        let wins = (0..10).contains(&reason) || reason == 11;
        S.winner.set(if wins && COPYCAT.living().is_some() && S.used.get().count_ones() as f32 >= NEEDED.num().round() { COPYCAT.id() } else { NOBODY });
        Run
    }
    postfix @LAST { if let Some(d) = now::player(S.winner.get()).and_then(now::data) { winners::add(d); } }
}

// ---- effects

fn shimmer(at: Vector2) {
    fx::burst(fx::Burst { name: "CopycatFx", at, life: 0.40, count: 14, sprite: |i| if i % 3 == 0 { fx::streak() } else { fx::dot() }, ..fx::Burst::NONE }, |parts, t, seed| for (i, p) in parts.iter().enumerate() {
        let (u, v, ease) = (fx::hash(seed + i as i32), fx::hash(seed + i as i32 * 7 + 3), 1.0 - (1.0 - t) * (1.0 - t));
        let (a, r) = (u * std::f32::consts::TAU, 0.10 + ease * (0.40 + 0.30 * v));
        p.at(v3(a.cos() * r, a.sin() * r + ease * 0.30, 0.0));
        p.scale((0.18 + 0.12 * v) * (0.6 + t * 0.6));
        p.tint(PALE.lerp(COLOR, v).alpha((1.0 - ease) * 0.85));
    });
}
fn tracer(from: Vector2, to: Vector2) {
    let way = to - from;
    fx::burst(fx::Burst { name: "CopycatFx", at: from, life: 0.14, count: 10, sprite: |_| fx::streak(), ..fx::Burst::NONE }, move |parts, t, seed| {
        let head = way * (t * 2.2).min(1.0);
        for (i, p) in parts.iter().enumerate() {
            let trail = i as f32 / (parts.len() - 1) as f32;
            let at = head * (1.0 - trail * 0.5);
            p.at(v3(at.x, at.y, 0.0));
            p.turn(way.y.atan2(way.x).to_degrees());
            p.stretch(0.5 - trail * 0.25, 0.07);
            p.tint(PALE.lerp(COLOR, fx::hash(seed + i as i32) * 0.5).alpha((1.0 - t) * (1.0 - trail * 0.4)));
        }
    });
}
static AURA: MainCell<RefCell<Option<(Gc<GameObject>, Vec<fx::Part>)>>> = MainCell::new(RefCell::new(None));
fn hide_aura() { if let Some((go, _)) = AURA.take() { if go.alive() { UObject::Destroy(*go); } } }
/// Around him while the ward holds, for himself only.
fn aura() {
    let Some(me) = now::me().filter(|_| S.ward.get().is_some() && COPYCAT.mine_alive() && !now::meeting()) else { if AURA.borrow().is_some() { hide_aura(); } return };
    if AURA.borrow().as_ref().is_none_or(|a| !a.0.alive()) { let go = fx::root("CopycatAura", me.GetTruePosition(), -1.2); stream::hide(go); let rings = fx::parts(go, 6, |_| fx::ring()); *AURA.borrow_mut() = Some((Gc::new(go), rings)); }
    let (aura, at, t) = (AURA.borrow(), me.GetTruePosition(), engine::time());
    let Some((go, rings)) = aura.as_ref() else { return };
    go.transform().set_position(v3(at.x, at.y, -1.2));
    for (i, p) in rings.iter().enumerate() {
        let i = i as f32;
        let (a, r) = (t * (0.7 + i * 0.11) + i * 1.1, 0.40 + 0.08 * (t * 1.5 + i * 2.0).sin());
        p.at(v3(a.cos() * r, a.sin() * r * 0.7 + 0.05, 0.0));
        p.scale(0.22 + 0.05 * (t * 2.0 + i).sin());
        p.tint(COLOR.alpha(0.20 + 0.10 * (t * 4.5 + i * 2.3).sin().abs()));
    }
}
il2::on_test! { "copycat" => |a| {
    let which = a.first().and_then(|i| i.parse::<usize>().ok()).and_then(|i| Can::ALL.get(i).copied());
    if let Some(c) = which { if c.known() { let t = a.get(1).and_then(|i| i.parse().ok()).unwrap_or(NOBODY); COPYCAT.send(USE, |w| { w.Write_Byte(c as u8); w.Write_Byte(t); }); uses(c, t); } else { learn(c); } }
    format!("knows {:?} used {:05b} camo {} morph {:?} ward {}", S.knows.borrow(), S.used.get(), S.camo.get().is_some(), S.morph.get(), S.ward.get().is_some())
}; }
