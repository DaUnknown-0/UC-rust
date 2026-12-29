//! The Stalker (Neutral): one player is his target. He has to keep him in a narrow cone of light without being seen by anybody else; after enough
//! seconds of that he may strike, and with the target dead (however it came to that) he wins alone. His own client measures the time.
use uc_base::prelude::*;
use tor::{Helpers, Lovers, MurderAttemptResult, Pursuer, ShipStatusPatch, TheOtherRoles_Jester as Jester};

pub static STALKER: Role = Role::new(Def {
    key: "stalker", module: 218, color: DUSK, draft: 220, transfer: Transfer::OnlyTaken, in_pool: false, crew_tasks: || TASKS.bool(), candidate: |p| !picks::lover(p),
    extra: |id| target_for(id).map(|t| vec![t]), on_set: chosen, on_reset: reset, on_message: receive, ..Def::NEUTRAL
});
const DUSK: Color = Color::rgb(0.40, 0.38, 0.65);
static TIME: Opt = Opt::new();
static REACH: Opt = Opt::new();
static WIDTH: Opt = Opt::new();
static METER: Opt = Opt::new();
static EVERY: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static DEATH: Opt = Opt::new();
static TASKS: Opt = Opt::new();
static VENTS: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("stalker_strike.png"), 115.0);
static LOOP: Frames = art::frames("anim.stalker_strike_f", 115.0);
static BUTTON: Button = Button::new(Spec {
    click: strike, shown: || STALKER.mine_alive(), usable: || S.ready.get() && AIM.get().is_some() && buttons::i_can_move(),
    meeting_ends: Some(|| if S.ready.get() { BUTTON.restart(); }),
    icon: Some(&ICON), fallback: buttons::kill_picture, frames: Some(&LOOP), key: KeyCode::F, text: "uc.ui.stalker.button_stalk", cooldown: || 1.0, first: || 0.0, ..Spec::NONE
});
static AIM: Aim = Aim::new(|| S.ready.get() && STALKER.mine_alive(), DUSK).sparing(|p| p.PlayerId() != S.target.get());
const METER_IS: u8 = 1;
const READY: u8 = 2;
const ENDS: u8 = 3;
const TARGET: u8 = 4;
const REASON: i32 = 34;
const TEAM_JACKAL: i32 = 11;

/// `ready`: he watched long enough. `cone`, `seen`: the target is in the light, somebody sees him. `meter`: seconds left and percent, as the
/// target was told, -1 for nothing yet.
struct State {
    target: Cell<u8>, done: Cell<f32>, ready: Cell<bool>, cone: Cell<bool>, seen: Cell<bool>, clock: Cell<Option<f32>>, tell: Cell<f32>, told: Cell<i32>,
    meter: Cell<(i32, i32)>, light: Held<LightSource>, host: Cell<f32>, win: Cell<f32>, winner: Cell<u8>,
}
static S: MainCell<State> = MainCell::new(State {
    target: Cell::new(NOBODY), done: Cell::new(0.0), ready: Cell::new(false), cone: Cell::new(false), seen: Cell::new(false), clock: Cell::new(None), tell: Cell::new(0.0), told: Cell::new(-1),
    meter: Cell::new((-1, 0)), light: Held::new(LightSource::NULL), host: Cell::new(0.0), win: Cell::new(0.0), winner: Cell::new(NOBODY),
});

pub fn create_options() {
    let k = Kind::Neutral;
    STALKER.options(1640, 7.0);
    TIME.number(1642, k, "Stalking Time Needed", 90.0, 30.0, 300.0, 10.0, STALKER.below());
    REACH.number_from(1643, k, "Stalk Cone Reach (x Crew Vision)", &[1.5, 1.75, 2.0], 1, STALKER.below());
    WIDTH.number_from(1644, k, "Stalk Cone Width", &[0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5], 2, STALKER.below());
    METER.choice(1645, k, "Target Sees The Stalk Meter", &["Always", "From 50%", "Never"], STALKER.below());
    EVERY.number(1650, k, "Stalk Meter Update Interval (0 = Live)", 15.0, 0.0, 30.0, 5.0, With { parent: Some(METER.opt()), ..With::NONE });
    COOLDOWN.number(1646, k, "Strike Cooldown", 10.0, 5.0, 60.0, 5.0, STALKER.below());
    DEATH.choice(1647, k, "If The Target Dies Before 100%", &["Stalker Becomes Pursuer", "New Target, Progress Kept"], STALKER.below());
    TASKS.on_off(1648, k, "Stalker Has Tasks", false, STALKER.below());
    VENTS.on_off(1649, k, "Stalker Can Use Vents", false, STALKER.below());
    BUTTON.open();
    AIM.open();
}
fn target() -> Option<PlayerControl> { now::player(S.target.get()).filter(|_| S.target.get() != NOBODY) }
pub(crate) fn may_kill(target: PlayerControl) -> bool { S.ready.get() && S.target.get() == target.PlayerId() }
fn percent() -> i32 { ((S.done.get() / TIME.num().max(1.0) * 100.0) as i32).clamp(0, 100) }
fn say(text: &str) { if let (Some(c), Some(me)) = (now::hud().and_then(|h| h.Chat().live()), now::me()) { c.AddChat(me, text, true); } }

fn chosen(p: Option<PlayerControl>, extra: &[u8]) {
    reset();
    if p.is_none() { return; }
    S.tell.set(engine::time() + 15.0);
    aim_at(extra.first().copied().unwrap_or(NOBODY));
}
fn reset() {
    cone_off();
    AIM.clear();
    S.target.set(NOBODY); S.done.set(0.0); S.ready.set(false); S.cone.set(false); S.seen.set(false); S.clock.set(None); S.tell.set(0.0); S.told.set(-1);
    S.meter.set((-1, 0)); S.host.set(0.0); S.win.set(0.0);
}
fn aim_at(id: u8) {
    // another one after he was ready: half of it again, or from the start
    if S.ready.replace(false) && STALKER.mine() { S.done.set(if DEATH.sel() == 1 { TIME.num() * 0.5 } else { 0.0 }); }
    S.target.set(id);
    S.meter.set((-1, 0));
    S.told.set(-1);
    if let Some(t) = target().filter(|_| STALKER.mine()) { say(&trf("uc.ui.stalker.target_assigned", &[&people::name(t)])); }
}
fn complete() {
    if S.ready.replace(true) { return; }
    S.meter.set((0, 100));
    cone_off();
    if !STALKER.mine() { return; }
    Helpers::showFlash(DUSK, 1.0, tr("uc.ui.stalker.flash_ready").as_str());
    BUTTON.set_cooldown(COOLDOWN.num().max(0.1));
    BUTTON.set_timer(0.0);
}
/// His round as the Stalker is over: he lives on as the Pursuer, or as nothing when that place is taken.
fn ends(as_pursuer: bool) {
    let (Some(p), mine) = (STALKER.holder(), STALKER.mine()) else { return };
    STALKER.set(NOBODY, &[]);
    if as_pursuer { Pursuer::set_pursuer(p); }
    if !mine { return; }
    if as_pursuer { Helpers::showFlash(Pursuer::color(), 1.0, ""); }
    say(&tr(if as_pursuer { "uc.ui.stalker.became_pursuer" } else { "uc.ui.stalker.role_ends" }));
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let owner = |what| net::require_owner_or_host(sender, STALKER.holder().unwrap_or(PlayerControl::NULL), what);
    match what {
        METER_IS => { let (left, percent) = (r.ReadInt32(), r.ReadByte()); if owner("Stalker.Meter") { S.meter.set((left, percent as i32)); } }
        READY => if owner("Stalker.Complete") { complete(); },
        ENDS => { let pursuer = r.ReadBoolean(); if net::require_host(sender, "Stalker.Fallback") { ends(pursuer); } }
        TARGET => { let id = r.ReadByte(); if net::require_host(sender, "Stalker.SetTarget") { aim_at(id); } }
        _ => {}
    }
}

// ---- host: the target, and what happens when he dies

fn target_for(stalker: u8) -> Option<u8> {
    let alive: Vec<PlayerControl> = now::players().into_iter().filter(|p| net::alive(*p) && p.PlayerId() != stalker).collect();
    let (one, two) = (Lovers::lover1(), Lovers::lover2());
    let bad = |p: PlayerControl| p.same(Jester::jester()) || one.alive() && two.alive() && (one.PlayerId() == stalker && two.same(p) || two.PlayerId() == stalker && one.same(p));
    let good: Vec<PlayerControl> = alive.iter().copied().filter(|p| !bad(*p)).collect();
    round::choose(if good.is_empty() { &alive } else { &good }).map(|p| p.PlayerId())
}
fn new_target() -> bool {
    let Some(id) = target_for(STALKER.id()) else { return false };
    STALKER.send(TARGET, |w| w.Write_Byte(id));
    aim_at(id);
    true
}
il2::every_frame! { FATE @16; while { STALKER.active() && now::am_host() } {
    let now = engine::unscaled_time();
    if now < S.host.get() || !now::in_round() { return; }
    S.host.set(now + 0.5);
    let Some(d) = target().and_then(now::data).filter(|d| !d.Disconnected()) else { new_target(); return };
    if now::meeting_or_exile() || !d.IsDead() || STALKER.living().is_none() { return; }
    if S.ready.get() {
        if engine::time() < S.win.get() { return; }
        S.win.set(engine::time() + 2.0);
        rlog!("[Stalker] the target is dead, he wins.");
        if let Some(m) = GameManager::Instance().live() { m.RpcEndGame(GameOverReason(REASON), false); }
        return;
    }
    let taken = Pursuer::pursuer().live().is_some_and(|p| net::alive(p) && !STALKER.is(p));
    if (DEATH.sel() == 0 && !taken) || !new_target() { STALKER.send(ENDS, |w| w.Write(!taken)); ends(!taken); }
} }
fn team_won(reason: i32) -> bool {
    use GameOverReason as R;
    reason == TEAM_JACKAL || [R::HumansByVote, R::HumansByTask, R::HumansDisconnect, R::ImpostorByVote, R::ImpostorByKill, R::ImpostorBySabotage, R::ImpostorDisconnect].iter().any(|r| r.0 == reason)
}
patch! { TAKES_WIN = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool); while { STALKER.active() && S.ready.get() } prefix @FIRST {
    if now::am_host() && team_won(reason.0) && STALKER.living().is_some() && target().and_then(now::data).is_some_and(|d| !d.Disconnected() && d.IsDead()) {
        rlog!("[Stalker] reason {} came with the target dead: he wins instead.", reason.0);
        reason = GameOverReason(REASON);
    }
    Run
} }

// ---- the Stalker himself

fn strike() {
    let (Some(me), Some(t)) = (STALKER.holder(), AIM.get().filter(|t| t.PlayerId() == S.target.get())) else { return };
    let r = Helpers::checkMuderAttempt(me, t, false, false, false, false);
    if r == MurderAttemptResult::SuppressKill { return; }
    if r == MurderAttemptResult::PerformKill { Helpers::MurderPlayer(me, t); }
    BUTTON.restart();
    AIM.clear();
}
/// How far a crewmate sees with the light as it is.
fn crew_sight() -> f32 { ShipStatus::Instance().live().map_or(0.0, |s| ShipStatusPatch::GetNeutralLightRadius(s, false)) }
fn free(from: Vector2, to: Vector2) -> bool { let d = to - from; let far = d.magnitude(); far < 0.05 || !PhysicsHelpers::AnyNonTriggersBetween(from, d * (1.0 / far), far, Constants::ShipAndObjectsMask()) }
fn looks_to() -> Vector2 {
    if let Some(d) = S.light.get().live().map(|l| l.lastFlashlightDirection()).filter(|d| d.sqr_magnitude() > 0.0001) { return d.normalized(); }
    let left = now::me().and_then(|m| m.cosmetics().live()).and_then(|c| c.currentBodySprite().BodySprite().live()).is_some_and(|b| b.flipX());
    v2(if left { -1.0 } else { 1.0 }, 0.0)
}
fn angle(a: Vector2, b: Vector2) -> f32 { let m = a.magnitude() * b.magnitude(); if m < 1e-6 { 0.0 } else { ((a.x * b.x + a.y * b.y) / m).clamp(-1.0, 1.0).acos().to_degrees() } }
/// In the cone, seen by somebody.
fn watch() -> (bool, bool) {
    let (Some(me), Some(t)) = (STALKER.living(), target().filter(|t| net::alive(*t))) else { return (false, false) };
    if now::meeting_or_exile() || me.inVent() || t.inVent() { return (false, false); }
    let sight = crew_sight();
    let (at, to) = (me.GetTruePosition(), t.GetTruePosition());
    let far = (to - at).magnitude();
    if sight <= 0.0 || far <= 0.05 || far > sight * REACH.num() || angle(looks_to(), to - at) > WIDTH.num().clamp(0.1, 1.0) * 180.0 || !free(at, to) { return (false, false); }
    (true, now::players().into_iter().any(|p| net::alive(p) && !STALKER.is(p) && !p.inVent() && (p.GetTruePosition() - at).magnitude() <= sight && free(p.GetTruePosition(), at)))
}
il2::every_frame! { CLOCK @4; while { STALKER.mine() && !S.ready.get() } {
    let t = engine::time();
    if S.clock.get().is_some_and(|l| t - l < 0.1) { return; }
    let dt = S.clock.replace(Some(t)).map_or(0.0, |l| (t - l).min(0.25));
    let (cone, seen) = watch();
    S.cone.set(cone);
    S.seen.set(seen);
    if cone && !seen { S.done.set(S.done.get() + dt); }
    if S.done.get() >= TIME.num() { S.done.set(TIME.num()); STALKER.send(READY, |_| ()); return complete(); }
    tell(t);
    let key = if seen { "seen" } else if cone { "locked" } else { "stalk" };
    BUTTON.label(&trf(&format!("uc.ui.stalker.button_{key}"), &[&percent().to_string()]));
    if let Some(r) = BUTTON.get().and_then(|b| b.actionButtonRenderer().live()) { r.set_color(if seen { Color::rgb(1.0, 0.55, 0.35) } else if cone { DUSK } else { Palette::EnabledColor().into() }); }
} }
il2::every_frame! { STRIKES @16; while { STALKER.mine() && S.ready.get() } {
    BUTTON.label(&tr("uc.ui.stalker.button_strike"));
    if let Some(r) = BUTTON.get().and_then(|b| b.actionButtonRenderer().live()) { r.set_color(Palette::EnabledColor()); }
} }
/// The meter of the target: live, or every few seconds so that he learns less.
fn tell(t: f32) {
    let p = percent();
    if now::meeting() || STALKER.living().is_none() || !(METER.sel() == 0 || METER.sel() == 1 && p >= 50) { return; }
    let left = (TIME.num() - S.done.get()).ceil() as i32;
    if EVERY.num() <= 0.0 { if left == S.told.get() { return; } } else if t < S.tell.get() { return; } else { S.tell.set(t + EVERY.num()); }
    S.told.set(left);
    STALKER.send(METER_IS, |w| { w.Write_Int32(left); w.Write_Byte(p as u8); });
    S.meter.set((left, p));
}
// The target in the colour of the Stalker, for him only. The Other Roles writes the names anew in every frame.
patch! { NAMES = HudManager::M_Update, (this: HudManager); while { STALKER.mine() } postfix @LOW {
    if let Some(n) = target().and_then(|t| t.cosmetics().live()).and_then(|c| c.nameText().live()) { n.set_color(DUSK); }
    if let Some(m) = now::meeting().then(MeetingHud::Instance).and_then(|m| m.live()) {
        if let Some(n) = m.playerStates().iter().find(|c| c.alive() && c.TargetPlayerId() == S.target.get()).and_then(|c| c.NameText().live()) { n.set_color(DUSK); }
    }
} }

// ---- the cone: a second light of the game in the shape of a torch

/// A stream guard of another mod keeps the cone out of the picture.
fn light(l: LightSource) { S.light.set(l); uc_base::mirror!("Stalker|coneLight", l => LightSource); }
fn cone_off() { if S.light.get().is_null() { return; } if let Some(l) = S.light.get().live() { UObject::Destroy(l.gameObject()); } light(LightSource::NULL); }
il2::every_frame! { CONE @4; while { S.light.get().alive() || STALKER.mine() && !S.ready.get() } {
    if !STALKER.mine_alive() || S.ready.get() || now::meeting_or_exile() || ports::wolf_dark() { return cone_off(); }
    let Some(me) = now::me() else { return };
    let (Some(own), Some(torch)) = (me.lightSource().live(), me.TargetFlashlight().live()) else { return };
    let light = match S.light.get().live() {
        Some(l) => l,
        None => {
            let (from, go) = (own.transform(), UObject::Instantiate_Object_Transform(own.gameObject(), own.transform().parent()).obj().cast::<GameObject>());
            go.set_name("StalkerConeLight");
            let t = go.transform();
            t.set_localPosition(from.localPosition());
            t.set_localRotation(from.localRotation());
            t.set_localScale(from.localScale());
            let l = go.get::<LightSource>();
            if !l.alive() { return UObject::Destroy(go); }
            light(l);
            me.SetFlashlightInputMethod();
            l.SetupLightingForGameplay(true, WIDTH.num().clamp(0.1, 1.0), torch.transform());
            l
        }
    };
    let far = crew_sight() * REACH.num();
    if far > 0.0 { light.SetViewDistance(far); }
    light.SetFlashlightEnabled(true);
} }

// ---- what the target sees

fn meter_shown() -> bool {
    let (left, percent) = S.meter.get();
    STALKER.active() && left >= 0 && now::me().is_some_and(|m| m.PlayerId() == S.target.get()) && !now::i_am_dead() && !now::meeting_or_exile() && STALKER.living().is_some()
        && match METER.sel() { 2 => false, 1 => percent >= 50 || S.ready.get(), _ => true }
}
static LINE: fx::Note = fx::Note::new("StalkerMeterText", -1.95, 1.9);
il2::every_frame! { METER_LINE @4; while { STALKER.active() && S.meter.get().0 >= 0 || LINE.shown() } {
    if !meter_shown() { return LINE.hide(); }
    if S.ready.get() { stay(); LINE.show(&tr("uc.ui.stalker.meter_ready"), Color::rgb(1.0, 0.45, 0.35)); } else { LINE.show(&trf("uc.ui.stalker.meter", &[&S.meter.get().0.to_string()]), DUSK); }
    let k = if S.ready.get() { 1.0 + 0.06 * (engine::time() * 5.0).sin() } else { 1.0 };
    if let Some(l) = LINE.label() { l.transform().set_localScale(v3(k, k, k)); }
} }

// ---- the end, the vents

patch! { END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult);
    // `reset` leaves the winner alone: The Other Roles calls it at the end of the round, before the postfix here
    prefix @LAST { S.winner.set(STALKER.id()); Run }
    postfix @LAST { if won() { if let Some(d) = now::player(S.winner.get()).and_then(now::data) { winners::alone(d, 15); } } }
}
fn won() -> bool { tor::OnGameEndPatch::gameOverReason().0 == REASON }
patch! { SCREEN = EndGameManager::M_SetEverythingUp, (this: EndGameManager); while { won() } postfix @LAST { winners::banner(this, &tr("uc.ui.stalker.win_banner"), DUSK); } }
patch_tor! { VENT = Helpers::M_roleCanUseVents, (p: PlayerControl) -> (result: bool); while { STALKER.active() } postfix { if !result && STALKER.is(p) && VENTS.bool() { result = true; } } }

il2::on_test! { "stalk" => |a| {
    if let Some(s) = a.first().and_then(|x| x.parse().ok()) { S.done.set(s); }
    if let Some(id) = a.get(1).and_then(|x| x.parse().ok()) { STALKER.send(TARGET, |w| w.Write_Byte(id)); aim_at(id); }
    format!("target {} done {:.1} ready {} cone {} seen {} meter {:?} light {} angle to {:?}", S.target.get(), S.done.get(), S.ready.get(), S.cone.get(), S.seen.get(), S.meter.get(), S.light.get().alive(), looks_to())
}; }
