//! The Werewolf (Impostor): when he is the last one left and the lights have been out long enough, he becomes the beast for some seconds, or howls
//! and stays who he is. Until it is over everybody else sees only what his torch shows. As the beast he is fast, kills often and cannot use vents,
//! sabotage or report. Silver wounds him.
pub mod corpse;
pub mod dark;
pub mod look;
pub mod paws;
pub mod silver;
pub mod victory;
use crate::hunter;
use tor::{Helpers, Mini, Spy};
use uc_base::music::Song;
use uc_base::prelude::*;

pub static WEREWOLF: Role = Role::new(Def {
    key: "werewolf", module: 211, draft: 216, transfer: Transfer::OnlyTaken, in_pool: false, gate: |_| lights_on_map(), extra: |_| Some(vec![round::random(TUNES.len()) as u8]),
    on_set: chosen, on_reset: reset, on_message: receive, ..Def::IMPOSTOR
});
static COOLDOWN_LESS: Opt = Opt::new();
static SPEED: Opt = Opt::new();
static CHARGE: Opt = Opt::new();
static LASTS: Opt = Opt::new();
pub(crate) static SILVER: Opt = Opt::new();
static HOWLS: Opt = Opt::new();
static CHARGE_LOST: Opt = Opt::new();
static LAST_ONLY: Opt = Opt::new();
static EARLIEST: Opt = Opt::new();
static SPY_COUNTS: Opt = Opt::new();
pub(crate) static TORCH: Opt = Opt::new();
pub(crate) static LIMITS: Opt = Opt::new();
static TIRED: Opt = Opt::new();
pub(crate) static TRAPPER: Opt = Opt::new();
pub(crate) static SABOTEUR: Opt = Opt::new();
static CUFFS: Opt = Opt::new();
static NO_BAIT: Opt = Opt::new();
static HOWL_ON: Opt = Opt::new();
static HOWL_LASTS: Opt = Opt::new();

static CHANGES: Cue = art::sound("werewolf_transform");
static HOWL: Cue = art::sound("werewolf_howl");
static REVERTS: Cue = Cue::new("werewolf_revert", asset!("werewolf_revert.ogg"));
static GROWL: Cue = Cue::new("werewolf_growl", asset!("werewolf_growl.ogg"));
static HEART: Cue = Cue::new("werewolf_heartbeat", asset!("werewolf_heartbeat.ogg"));
static KILLS: Cue = Cue::new("werewolf_kill", asset!("werewolf_kill.ogg"));
pub(crate) static SILVER_HIT: Cue = Cue::new("werewolf_silver", asset!("werewolf_silver.ogg"));
static TUNES: [Cue; 7] = [
    art::sound("werewolf_form_music"), art::sound("werewolf_form_music2"), art::sound("werewolf_form_music3"), art::sound("werewolf_form_music4"), art::sound("werewolf_form_music5"),
    art::sound("werewolf_form_music6"), art::sound("werewolf_form_music7"),
];
const MUSIC: &str = "werewolf_form";
static WOLF_ICON: Icon = Icon::new(asset!("werewolf_transform.png"), 115.0);
static HOWL_ICON: Icon = Icon::new(asset!("werewolf_howl.png"), 115.0);
static MAN_ICON: Icon = Icon::new(asset!("werewolf_revert.png"), 115.0);
static WOLF_LOOP: Frames = art::frames("anim.werewolf_transform_f", 115.0);
static MAN_LOOP: Frames = art::frames("anim.werewolf_revert_f", 115.0);
static BECOME: Button = Button::new(Spec {
    click: || if can_change() { tell_form(true, LASTS.num()); }, shown: || WEREWOLF.mine_alive() && !is_wolf(), usable: || buttons::i_can_move() && can_change(), meeting_ends: Some(|| ()),
    icon: Some(&WOLF_ICON), fallback: buttons::kill_picture, frames: Some(&WOLF_LOOP), at: Grid::lowerRowCenter, key: KeyCode::F, text: "uc.ui.werewolf.button_transform", first: || 0.0, ..Spec::NONE
});
static REVERT: Button = Button::new(Spec {
    click: || tell_form(false, 0.0), shown: || WEREWOLF.mine_alive() && is_wolf(), usable: || buttons::i_can_move() && !now::meeting_or_exile(), meeting_ends: Some(|| ()),
    icon: Some(&MAN_ICON), fallback: buttons::kill_picture, frames: Some(&MAN_LOOP), at: Grid::lowerRowCenter, key: KeyCode::F, text: "uc.ui.werewolf.button_revert", first: || 0.0, ..Spec::NONE
});
static HOWL_BUTTON: Button = Button::new(Spec {
    click: || if can_change() { tell_howl(true, howl_seconds()); }, shown: || HOWL_ON.bool() && WEREWOLF.mine_alive() && !is_wolf(), usable: || buttons::i_can_move() && can_change(),
    meeting_ends: Some(|| ()), icon: Some(&HOWL_ICON), fallback: buttons::kill_picture, at: Grid::lowerRowLeft, key: KeyCode::G, text: "uc.ui.werewolf.button_howl", first: || 0.0, ..Spec::NONE
});
const FORM: u8 = 1;
const WOUND: u8 = 2;
const VERDICT: u8 = 4;
const NIGHT: u8 = 5;
const WOUNDED: (f32, f32) = (0.8, 10.0);
const EXHAUSTED: (f32, f32) = (0.85, 5.0);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase { Human, Wolf, Howl }
/// `charge`: seconds of darkness he still needs. `wounded`, `tired`: slow until then. `hits`: silver that has hit him. `had`: there was a Werewolf who
/// lived or had been the beast, for the end screen.
struct State {
    phase: Cell<Phase>, ends: Cell<f32>, ever: Cell<bool>, tune: Cell<usize>, warm: Cell<bool>, charge: Cell<f32>, dark: Cell<bool>, told: Cell<bool>, wounded: Cell<f32>, tired: Cell<f32>,
    last_wound: Cell<f32>, hits: Cell<u32>, meetings: Cell<i32>, howl_at: Cell<Vector2>, heart: Held<AudioSource>, heart_at: Cell<f32>, cuffed: Cell<bool>, had: Cell<bool>,
}
static S: MainCell<State> = MainCell::new(State {
    phase: Cell::new(Phase::Human), ends: Cell::new(0.0), ever: Cell::new(false), tune: Cell::new(0), warm: Cell::new(false), charge: Cell::new(0.0), dark: Cell::new(false), told: Cell::new(false),
    wounded: Cell::new(0.0), tired: Cell::new(0.0), last_wound: Cell::new(-99.0), hits: Cell::new(0), meetings: Cell::new(0), howl_at: Cell::new(Vector2::ZERO), heart: Held::new(AudioSource::NULL),
    heart_at: Cell::new(0.0), cuffed: Cell::new(false), had: Cell::new(false),
});

pub fn create_options() {
    let (k, below) = (Kind::Impostor, || WEREWOLF.below());
    WEREWOLF.options(1551, 6.0);
    COOLDOWN_LESS.number(1553, k, "Wolf Kill Cooldown Reduction (%)", 30.0, 0.0, 75.0, 5.0, below());
    SPEED.number(1554, k, "Wolf Speed Multiplier (%)", 140.0, 100.0, 200.0, 5.0, below());
    CHARGE.number(1555, k, "Alpha Charge Time In Darkness (s)", 8.0, 3.0, 30.0, 1.0, below());
    LASTS.number(1556, k, "Wolf Form Duration (s)", 12.0, 5.0, 30.0, 1.0, below());
    SILVER.choice(1557, k, "Silver Interaction", &["Wounds The Wolf", "Kills The Wolf", "No Silver Effect"], below());
    HOWLS.on_off(1558, k, "Howl On Transform", true, below());
    CHARGE_LOST.on_off(1559, k, "Charge Reset On Lights Fix", false, below());
    LAST_ONLY.on_off(1513, k, "Only As Last Impostor", true, below());
    EARLIEST.number(1784, k, "Earliest Transformation Round", 1.0, 1.0, 5.0, 1.0, below());
    SPY_COUNTS.on_off(1514, k, "Spy Counts As Impostor", false, below());
    TORCH.choice(1515, k, "Flashlight Radius For Everyone", &["0.5x", "0.6x", "0.7x", "0.8x", "0.9x", "1.0x", "1.1x", "1.2x", "1.3x", "1.4x", "1.5x", "1.6x", "1.7x", "1.8x", "1.9x", "2.0x", "Infinite"], below());
    LIMITS.on_off(1516, k, "Wolf Form Restrictions", true, below());
    TIRED.on_off(1517, k, "Exhaustion Slow After Revert", true, below());
    TRAPPER.on_off(1518, k, "Trapper Trap Wounds The Wolf", true, below());
    SABOTEUR.on_off(1519, k, "Saboteur Trap Wounds The Wolf", true, below());
    CUFFS.on_off(1482, k, "Deputy Handcuffs Force Revert", true, below());
    NO_BAIT.on_off(1509, k, "Wolf Form Ignores Bait", true, below());
    HOWL_ON.on_off(1780, k, "Howl Ability (Alternative To Transforming)", true, below());
    HOWL_LASTS.number(1781, k, "Howl Night Duration (% Of Wolf Form)", 50.0, 25.0, 100.0, 5.0, below());
    for b in [&BECOME, &REVERT, &HOWL_BUTTON] { b.open(); }
    music::switch(MUSIC, || ALLOWED.get());
    speed::add(|| WEREWOLF.active() && (is_wolf() || engine::time() < S.wounded.get().max(S.tired.get())), |p| if WEREWOLF.is(p) { pace() } else { 1.0 });
    dark::open();
}
il2::cfg! { ALLOWED: bool = ("Music", "Werewolf Form Music", true, "Play the wolf-form music while the werewolf is transformed."); }
uc_base::provide! { wolf_dark = dark; wolf_form = is_wolf; silver_shot = silver::held; trapped = silver::saboteur_trap; }

// ---- questions

pub fn is_wolf() -> bool { S.phase.get() == Phase::Wolf }
/// Everybody else sees by torch light.
pub fn dark() -> bool { S.phase.get() != Phase::Human && WEREWOLF.living().is_some() }
pub(crate) fn ever_changed() -> bool { S.ever.get() }
fn howl_seconds() -> f32 { LASTS.num() * (HOWL_LASTS.num() / 100.0).clamp(0.1, 1.0) }
fn phase(p: Phase) -> Phase { let old = S.phase.replace(p); if old != p { uc_base::mirror!("Werewolf|wolfForm", p == Phase::Wolf => bool); uc_base::mirror!("Werewolf|howlNight", p == Phase::Howl => bool); } old }
fn quicker() -> f32 { 1.0 - (COOLDOWN_LESS.num() / 100.0).clamp(0.0, 1.0) }
pub(crate) fn kill_cooldown() -> f32 { GameOptionsManager::Instance().currentNormalGameOptions().KillCooldown() }
fn lights_on_map() -> bool { ShipStatus::Instance().live().is_none() || sabotage::system::<SwitchSystem>(SystemTypes::Electrical).is_some() }
pub fn last_impostor() -> bool {
    let Some(w) = WEREWOLF.living().filter(|w| role::is_impostor(*w)) else { return false };
    let others = now::players().into_iter().filter(|p| !p.same(w) && net::alive(*p) && role::is_impostor(*p)).count();
    others + (SPY_COUNTS.bool() && Spy::spy().live().is_some_and(net::alive)) as usize == 0
}
fn allowed() -> bool { (!LAST_ONLY.bool() || last_impostor()) && S.meetings.get() + 1 >= EARLIEST.num() as i32 }
fn can_change() -> bool { WEREWOLF.mine_alive() && S.phase.get() == Phase::Human && !now::meeting_or_exile() && S.charge.get() <= 0.0 && sabotage::lights_out() && allowed() }
fn pace() -> f32 {
    let t = engine::time();
    let slow = if t < S.wounded.get() { WOUNDED.0 } else if t < S.tired.get() { EXHAUSTED.0 } else { 1.0 };
    slow * if is_wolf() { SPEED.num() / 100.0 } else { 1.0 }
}

// ---- messages

fn chosen(p: Option<PlayerControl>, extra: &[u8]) {
    reset();
    let Some(p) = p else { return };
    S.tune.set(extra.first().copied().unwrap_or(p.PlayerId()) as usize % TUNES.len());
    S.charge.set(CHARGE.num());
}
fn reset() {
    quiet();
    phase(Phase::Human);
    for f in [&S.ever, &S.warm, &S.dark, &S.told, &S.cuffed] { f.set(false); }
    for f in [&S.ends, &S.charge, &S.wounded, &S.tired, &S.heart_at] { f.set(0.0); }
    S.last_wound.set(-99.0);
    S.hits.set(0);
    S.meetings.set(0);
    silver::reset();
    corpse::reset();
}
fn quiet() { look::clear(); music::stop(MUSIC); heart_off(); dark::cone_off(); }
fn tell_form(wolf: bool, seconds: f32) {
    WEREWOLF.send(FORM, |w| { w.Write(wolf); w.Write_Single(seconds); });
    form(wolf, seconds);
}
fn tell_howl(on: bool, seconds: f32) {
    // from any room, so that nobody learns where he stands
    let rooms: Vec<Vector2> = ShipStatus::Instance().live().map_or(Vec::new(), |s| s.AllRooms().iter().filter(|r| r.alive()).filter_map(|r| r.roomArea().live()).map(|a| a.bounds().center.xy()).collect());
    let at = round::choose(&rooms).or_else(|| now::me().map(|m| m.GetTruePosition())).unwrap_or(Vector2::ZERO);
    WEREWOLF.send(NIGHT, |w| { w.Write(on); w.Write_Single(seconds); w.Write_Single(at.x); w.Write_Single(at.y); });
    howl(on, seconds, Some(at));
}
pub(crate) fn tell_wound() { WEREWOLF.send(WOUND, |_| ()); wound(); }
pub(crate) fn tell_verdict(by: u8, kills: bool, shown: u8) { WEREWOLF.send(VERDICT, |w| { w.Write_Byte(by); w.Write(kills); w.Write_Byte(shown); }); }
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let owner = |what| net::require_owner_or_host(sender, WEREWOLF.holder().unwrap_or(PlayerControl::NULL), what);
    match what {
        FORM => { let (wolf, seconds) = (r.ReadBoolean(), r.ReadSingle()); if owner("Werewolf.SetForm") { form(wolf, seconds); } }
        NIGHT => { let (on, seconds, at) = (r.ReadBoolean(), r.ReadSingle(), v2(r.ReadSingle(), r.ReadSingle())); if owner("Werewolf.SetHowl") { howl(on, seconds, Some(at)); } }
        WOUND => if owner("Werewolf.Wound") { wound(); },
        VERDICT => { let (by, kills, shown) = (r.ReadByte(), r.ReadBoolean(), r.ReadByte()); if net::require_host(sender, "Werewolf.SilverVerdict") { silver::verdict(by, kills, shown); } }
        _ => {}
    }
}

// ---- the change

fn recharge() { if WEREWOLF.mine() { S.charge.set(CHARGE.num()); S.told.set(false); } }
// The Full Moon of Unknown's Halloween: how long he is the beast, and that many seconds longer. Answer: whether he is one.
uc_base::answers! { "beast_longer" => |a| {
    if !is_wolf() { return String::new(); }
    let end = S.ends.get() + LASTS.num() * uc_base::facade::arg::<f32>(a, 0);
    S.ends.set(end);
    uc_base::mirror!("Werewolf|formEndTime", end => f32);
    "1".into()
}; }
/// An open light panel is closed: he took the lights.
fn close_panel() { if let Some(m) = Minigame::Instance().live().filter(|m| !m.obj().cast::<SwitchMinigame>().is_null()) { m.Close(); } }
fn form(wolf: bool, seconds: f32) {
    let Some(w) = WEREWOLF.holder() else { return };
    if wolf && now::meeting_or_exile() { return; }
    let t = engine::time();
    if wolf { S.ends.set(t + seconds); uc_base::mirror!("Werewolf|formEndTime", t + seconds => f32); }
    if wolf == is_wolf() { return; }
    let at = w.GetTruePosition();
    if !wolf { return man(at); }
    S.ever.set(true);
    phase(Phase::Wolf);
    CHANGES.play_at(at, 0.8);
    if HOWLS.bool() { HOWL.play_from(at, 1.0, 6.0, 40.0); }
    look::flare(at, 0.55);
    look::to_wolf(w);
    close_panel();
    if WEREWOLF.mine() {
        heart_off();
        if w.killTimer() > 0.0 { w.SetKillTimer(w.killTimer() * quicker()); }
    }
    rlog!("[Werewolf] is the beast for {seconds:.0} s.");
}
/// Out of the beast, with everything that can be seen and heard.
fn man(at: Vector2) {
    phase(Phase::Human);
    REVERTS.play_at(at, 0.8);
    look::flare(at, 0.35);
    look::to_man();
    music::stop(MUSIC);
    if TIRED.bool() { S.tired.set(engine::time() + EXHAUSTED.1); }
    recharge();
}
fn howl(on: bool, seconds: f32, at: Option<Vector2>) {
    let Some(w) = WEREWOLF.holder() else { return };
    let until = engine::time() + seconds;
    match (on, S.phase.get() == Phase::Howl) {
        (true, true) => S.ends.set(until),
        (true, false) => {
            if now::meeting_or_exile() { return; }
            let at = at.unwrap_or(w.GetTruePosition());
            phase(Phase::Howl);
            S.ends.set(until);
            S.howl_at.set(at);
            CHANGES.play_at(at, 0.8);
            if HOWLS.bool() { HOWL.play_from(at, 1.0, 6.0, 40.0); }
            close_panel();
            if WEREWOLF.mine() { heart_off(); recharge(); }
            rlog!("[Werewolf] howls, dark for {seconds:.0} s.");
        }
        (false, true) => { phase(Phase::Human); REVERTS.play_at(at.unwrap_or(S.howl_at.get()), 0.8); music::stop(MUSIC); }
        (false, false) => {}
    }
}
/// A death, an exile, a meeting: over without a show.
fn over() {
    if phase(Phase::Human) == Phase::Human { return; }
    look::clear();
    music::stop(MUSIC);
    recharge();
}
pub(crate) fn wound() {
    let (Some(w), t) = (WEREWOLF.holder(), engine::time()) else { return };
    if t - S.last_wound.replace(t) < 0.5 { return; }
    let at = w.GetTruePosition();
    SILVER_HIT.play_at(at, 0.8);
    S.wounded.set(t + WOUNDED.1);
    if is_wolf() { let tired = S.tired.get(); man(at); S.tired.set(tired); }
    if WEREWOLF.mine() { w.SetKillTimer(kill_cooldown()); }
}
pub(crate) fn hits() -> &'static Cell<u32> { &S.hits }

// ---- every frame

il2::every_frame! { NIGHT_RUNS @4; while { S.phase.get() != Phase::Human } {
    if WEREWOLF.living().is_none() { return over(); }
    // another mod may give the beast more time
    if is_wolf() && facade::others() { S.ends.set(il2::thunk!("sget|UnknownsCollection.Werewolf|formEndTime" => f32)); }
    let (t, end) = (engine::time(), S.ends.get());
    if t >= end {
        let wolf = is_wolf();
        if WEREWOLF.mine() { return if wolf { tell_form(false, 0.0) } else { tell_howl(false, 0.0) }; }
        if t >= end + 0.5 { return if wolf { over() } else { howl(false, 0.0, None) }; } // his message got lost
    }
    if !now::meeting() { music::play(MUSIC, &TUNES[S.tune.get()], Song { prio: 50, volume: 0.55, left: Some((end - t).max(0.0)), looped: true }); }
    if is_wolf() && hunter::HUNTER.living().is_some() { silver::warm(); }
} }
il2::every_frame! { WARM @16; while { WEREWOLF.active() && !S.warm.get() } { if now::in_round() { S.warm.set(true); music::warm(MUSIC, &TUNES[S.tune.get()]); } } }

fn heart_off() { if S.heart.get().alive() { HEART.stop(); } S.heart.set(AudioSource::NULL); }
il2::every_frame! { CHARGES; while { WEREWOLF.mine() } {
    let (t, dark, human) = (engine::time(), sabotage::lights_out(), S.phase.get() == Phase::Human);
    let left = S.charge.get();
    if now::meeting_or_exile() || now::i_am_dead() || !human { heart_off(); }
    else if dark && left > 0.0 {
        S.charge.set((left - engine::delta_time()).max(0.0));
        if !S.heart.get().alive() && t >= S.heart_at.get() { S.heart_at.set(t + 1.0); if !uc_base::stream::mute_sound() { if let Some(s) = HEART.start(0.6, true) { S.heart.set(s); } } }
    } else {
        heart_off();
        if !dark && S.dark.get() && CHARGE_LOST.bool() { recharge(); }
    }
    if human && S.charge.get() <= 0.0 && !S.told.replace(true) { heart_off(); GROWL.play_private(0.6); }
    S.dark.set(dark);
    buttons_show(t);
    let cuffed = { let l = tor::TheOtherRoles_Deputy::handcuffedPlayers(); !l.is_null() && l.contains(&WEREWOLF.id()) };
    if cuffed && !S.cuffed.replace(true) { end_by_cuffs(); }
    if !cuffed { S.cuffed.set(false); }
} }
fn buttons_show(t: f32) {
    let left = |text: &str| format!("{} ({}s)", tr(text), (S.ends.get() - t).max(0.0).ceil() as i32);
    match S.phase.get() {
        Phase::Wolf => { REVERT.label(&left("uc.ui.werewolf.button_revert")); REVERT.set_timer(-1.0); }
        p => {
            let timer = if S.charge.get() > 0.0 { S.charge.get() } else { -1.0 };
            for b in [&BECOME, &HOWL_BUTTON] { b.set_cooldown(CHARGE.num()); b.set_timer(timer); }
            if p == Phase::Howl { HOWL_BUTTON.label(&left("uc.ui.werewolf.button_howl")); HOWL_BUTTON.set_timer(0.0); } else { HOWL_BUTTON.label(&tr("uc.ui.werewolf.button_howl")); }
        }
    }
}
fn end_by_cuffs() { if CUFFS.bool() { match S.phase.get() { Phase::Human => {} Phase::Wolf => tell_form(false, 0.0), Phase::Howl => tell_howl(false, 0.0) } } }

// ---- kills

/// The beast tears a Bait: nobody reports.
fn eats_bait(killer: PlayerControl, target: PlayerControl) -> bool {
    is_wolf() && NO_BAIT.bool() && WEREWOLF.is(killer) && target.alive() && tor::Bait::bait().to_vec().into_iter().any(|b| b.same(target))
}
patch! { MURDER = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { WEREWOLF.active() } state (hushed: bool);
    prefix @LOW { if eats_bait(this, target) && tor::Bait::showKillFlash() { tor::Bait::set_showKillFlash(false); hushed = true; } Run }
    postfix @LOW {
        if hushed { tor::Bait::set_showKillFlash(true); }
        if eats_bait(this, target) {
            let waiting = tor::Bait::active();
            for (dead, _) in waiting.to_vec() { if !dead.is_null() && dead.player().same(target) { waiting.remove(&dead); rlog!("[Werewolf] no report of the Bait."); } }
        }
        if !now::dead(target) { return; }
        if WEREWOLF.is(target) { return over(); }
        if !is_wolf() || !WEREWOLF.is(this) { return; }
        let id = target.PlayerId();
        let at = places::bodies().into_iter().find(|b| b.ParentId() == id).map_or_else(|| target.GetTruePosition(), |b| b.transform().position().xy());
        look::ring(at);
        KILLS.play_at(at, 0.8);
        if WEREWOLF.mine() { this.SetKillTimer(kill_cooldown() * quicker()); }
    }
}
patch! { THROWN_OUT = PlayerControl::M_Exiled, (this: PlayerControl); while { S.phase.get() != Phase::Human } postfix { if WEREWOLF.is(this) { over(); } } }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { WEREWOLF.active() } postfix { S.meetings.set(S.meetings.get() + 1); over(); heart_off(); look::clear_rings(); corpse::reset(); } }
patch! { ENDS = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix @FIRST {
    S.had.set(WEREWOLF.active() && (S.ever.get() || WEREWOLF.living().is_some()));
    Run
} }
pub(crate) fn was_there() -> bool { S.had.get() }

// ---- the size of the beast

const PLAIN: f32 = 0.7;
const BEAST: f32 = 1.05;
patch! { SIZE = PlayerControl::M_FixedUpdate, (this: PlayerControl); while { look::as_wolf() } postfix @LOW {
    if WEREWOLF.is(this) && now::in_round() { size(this, BEAST); }
} }
pub(crate) fn size(p: PlayerControl, to: f32) {
    p.transform().set_localScale(v3(to, to, 1.0));
    if let Some(c) = p.Collider().live().map(|c| c.obj().cast::<CircleCollider2D>()).filter(|c| !c.is_null()) {
        c.set_radius(Mini::defaultColliderRadius * PLAIN / to);
        if to == PLAIN { c.set_offset(v2(0.0, -Mini::defaultColliderOffset)); }
    }
}
pub(crate) fn plain_size(p: PlayerControl) { size(p, PLAIN); }

il2::on_test! { "wolf" => |a| {
    match a.first().copied().unwrap_or("") {
        "charge" => S.charge.set(0.0),
        "form" => tell_form(true, a.get(1).and_then(|x| x.parse().ok()).unwrap_or(LASTS.num())),
        "man" => tell_form(false, 0.0),
        "howl" => tell_howl(true, howl_seconds()),
        "silver" => silver::show_death(WEREWOLF.holder().map_or(Vector2::ZERO, |w| w.GetTruePosition())),
        "lights" => { if let Some(s) = ShipStatus::Instance().live() { Helpers::RpcRepairSystem(s, SystemTypes::Electrical, 128 | 31); } }
        _ => {}
    }
    format!("{:?} charge {:.1} lights out {} last {} can {} ever {} hits {} look {} meetings {}", S.phase.get(), S.charge.get(), sabotage::lights_out(), last_impostor(), can_change(), S.ever.get(), S.hits.get(), look::as_wolf(), S.meetings.get())
}; }
