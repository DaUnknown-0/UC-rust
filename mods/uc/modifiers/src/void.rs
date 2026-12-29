//! Void (modifier): the first exile does not reach him, and his own vote does not count until then. Instead of a flight there is a tear in
//! space that opens, chokes and closes again, and the line about nobody being thrown out flickers. Hidden like the VIP.
use uc_base::prelude::*;
use common::eject;
use tor::{CustomOptionHolder, MeetingHudPatch_MeetingCalculateVotesPatch as Votes, TheOtherRoles_Mayor as Mayor};

pub static VOID: Role = Role::new(Def {
    key: "void", module: 219, color: PURPLE, base: RoleId(231), own_reveal: true,
    candidate: |p| !role::is_impostor(p) && role::main_of(p).is_none_or(|i| !i.isNeutral()),
    on_set: |_, _| { S.used.set(false); S.pending.set(false); if VOID.mine() && shows() { reveal::play(); } },
    on_reset: || { stop(); S.used.set(false); S.pending.set(false); },
    on_message: |what, _, sender| if what == TRIGGERED && net::require_host(sender, "Void.Triggered") { triggered(); },
    on_info: Some(|p, modifiers, list| if modifiers && VOID.is(p) && shows() && !list.contains(&VOID.info()) { list.add(&VOID.info()); }),
    ..Def::MODIFIER
});
const PURPLE: Color = Color::rgb(0.62, 0.22, 0.95);
const MAGENTA: Color = Color::rgb(1.0, 0.25, 0.90);
const DEEP: Color = Color::rgb(0.512, 0.128, 0.88);
const TRIGGERED: u8 = 1;
static OWN_VOTE: Opt = Opt::new();
static SCENE: Opt = Opt::new();
struct State { used: Cell<bool>, pending: Cell<bool> }
static S: MainCell<State> = MainCell::new(State { used: Cell::new(false), pending: Cell::new(false) });

pub fn create_options() {
    VOID.options_as(1655, 5.0, 15.0, "After Death Modifier (hidden like VIP, Bait & Bloody)");
    OWN_VOTE.on_off(1657, Kind::Modifier, "Void's Own Vote Counts", false, VOID.below());
    SCENE.choice(1658, Kind::Modifier, "Void Exile Scene", &["All Maps", "Atlas Maps Only", "Off"], VOID.below());
}
/// Like the VIP: with the option of The Other Roles nobody learns of it before he is dead.
fn shows() -> bool { !CustomOptionHolder::modifiersAreHidden().getBool() || now::i_am_dead() || now::client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Ended) }
fn triggered() {
    if !VOID.active() { return; }
    S.used.set(true);
    S.pending.set(true);
    rlog!("[Void] the exile went through the Void.");
}

patch_tor! { COUNT = Votes::M_CalculateVotes, (hud: MeetingHud) -> (votes: tor::Dict_u8_i32); while { VOID.active() && !S.used.get() } postfix {
    if OWN_VOTE.bool() || votes.is_null() || !hud.alive() { return; }
    let Some(mine) = hud.playerStates().iter().find(|s| s.alive() && s.TargetPlayerId() == VOID.id()).filter(|s| !s.AmDead() && s.DidVote()) else { return };
    let voted = mine.VotedFor();
    if [252, 254, 255].contains(&voted) { return; }
    let voted = ports::swapped_vote(hud, voted);
    let weight = if Mayor::voteTwice() && Mayor::mayor().live().is_some_and(|m| m.PlayerId() == VOID.id()) { 2 } else { 1 };
    let Some(n) = votes.get(&voted) else { return };
    if n > weight { votes.set(&voted, &(n - weight)); } else { votes.remove(&voted); }
} }
patch! { RESULT = MeetingHud::M_RpcVotingComplete, (this: MeetingHud, states: Arr<MeetingHud_VoterState>, exiled: NetworkedPlayerInfo, tie: bool); while { VOID.active() && !S.used.get() } prefix @HIGH {
    if !exiled.is_null() && exiled.PlayerId() == VOID.id() && VOID.living().is_some() {
        VOID.send(TRIGGERED, |_| ());
        triggered();
        exiled = NetworkedPlayerInfo::NULL;
        tie = false;
    }
    Run
} }

// ---- the exile

/// Other mods of the family look here before they play a scene of their own (Atlas, Halloween).
const SCENE_RUNS: &str = "UnknownsCollection.VoidScene";
static GROWL: Cue = Cue::new("sfx_growl", asset!("sfx_growl.ogg"));
static THUD: Cue = Cue::new("sfx_thud", asset!("sfx_thud.ogg"));
static WHOOSH: Cue = Cue::new("sfx_whoosh", asset!("sfx_whoosh.ogg"));
static ZAP: Cue = Cue::new("sfx_zap", asset!("sfx_zap.ogg"));
const SOURCE: eject::Source = eject::Source { picture: |n| art::ART.read(n), sound: |n| [("growl", &GROWL), ("thud", &THUD), ("whoosh", &WHOOSH), ("zap", &ZAP)].into_iter().find(|s| s.0 == n).map(|s| s.1) };

fn wanted() -> bool { match SCENE.sel() { 0 => true, 1 => on_atlas_map(), _ => false } }
fn on_atlas_map() -> bool { host::data("UnknownsAtlas.ActiveMap").as_text().is_some_and(|m| !m.is_empty()) }
fn doc() -> Option<&'static eject::Doc> {
    static DOC: std::sync::OnceLock<Option<eject::Doc>> = std::sync::OnceLock::new();
    DOC.get_or_init(|| eject::parse(include_str!("../../../uc_res/eject_void.json")).map_err(|e| warning!("[Void] the scene cannot be read: {e}")).ok()).as_ref()
}
/// `who`: seen in the scene, the game itself throws nobody out.
fn play_scene(ec: ExileController, who: Option<NetworkedPlayerInfo>) -> bool {
    if !art::ART.all_ready("task_eject_") { rlog!("[Void] the pictures of the scene are not there yet, the exile of the game runs."); return false; }
    let Some((d, s)) = doc().and_then(|d| Some((d, d.scenes.first()?))) else { return false };
    let run = eject::Run::new(d, s, SOURCE, ec, who);
    host::set_data(SCENE_RUNS, &Managed::bool(true));
    eject::play(run);
    true
}
patch! { BEGIN = ExileController::M_BeginForGameplay, (this: ExileController, who: NetworkedPlayerInfo, tie: bool); while { S.pending.get() } postfix @LAST {
    S.pending.set(false);
    if wanted() { if let Err(e) = guard(|| play_scene(this, VOID.holder().and_then(now::data))) { warning!("[Void] the scene failed: {e}"); host::set_data(SCENE_RUNS, &Managed::bool(false)); } }
    style(this);
} }
patch! { OVER = ExileController::M_WrapUp, (this: ExileController); while { styling() } prefix { stop(); Run } }
patch! { LINE = TranslationController::M_GetString_StringNames_Array, (this: TranslationController, id: StringNames, parts: Arr<Obj>) -> (text: Str); while { styling() } postfix @LAST {
    if id == StringNames::NoExileSkip || id == StringNames::NoExileTie { text = Str::new(&tr("uc.ui.void.exile_text")); }
} }

/// The line with its two ghosts.
struct Styled { main: Gc<TextMeshPro>, color: Color, home: Vector3, ghosts: Vec<(Gc<TextMeshPro>, Color, f32)>, since: f32, next: f32, until: f32, noisy: String }
static STYLED: MainCell<RefCell<Option<Styled>>> = MainCell::new(RefCell::new(None));
fn styling() -> bool { STYLED.try_borrow().map_or(true, |s| s.is_some()) }
fn style(ec: ExileController) {
    unstyle();
    let Some(main) = ec.Text().live() else { return };
    ec.set_completeString(&tr("uc.ui.void.exile_text"));
    let (color, home, t) = (main.color(), main.transform().localPosition(), engine::time());
    main.set_color(PURPLE);
    let ghost = |name: &str, tint: Color, side: f32| {
        let g = instantiate(main, main.transform().parent());
        g.gameObject().set_name(name);
        g.set_text("");
        g.set_color(tint.alpha(0.35));
        g.transform().set_localPosition(home + v3(0.0, 0.0, 0.01));
        g.transform().set_localScale(main.transform().localScale());
        (Gc::new(g), tint, side)
    };
    let ghosts = vec![ghost("VoidGhostA", MAGENTA, -1.0), ghost("VoidGhostB", DEEP, 1.0)];
    *STYLED.borrow_mut() = Some(Styled { main: Gc::new(main), color, home, ghosts, since: t, next: t + 0.6, until: 0.0, noisy: String::new() });
}
fn unstyle() {
    let Some(s) = STYLED.take() else { return };
    if s.main.alive() { s.main.set_color(s.color); s.main.transform().set_localPosition(s.home); }
    for (g, ..) in s.ghosts { if g.alive() { UObject::Destroy(g.gameObject()); } }
}
fn stop() { if styling() { unstyle(); host::set_data(SCENE_RUNS, &Managed::bool(false)); } }
fn half() -> f32 { Random::value() - 0.5 }
/// One to three letters become noise.
fn corrupt(text: &str, mut random: impl FnMut(usize) -> usize) -> String {
    const NOISE: &[u8] = b"#%&/|_-=+<>*";
    let mut l: Vec<char> = text.chars().collect();
    if l.is_empty() { return String::new(); }
    for _ in 0..1 + random(3) { let i = random(l.len()); if l[i] != ' ' { l[i] = NOISE[random(NOISE.len())] as char; } }
    l.into_iter().collect()
}
every_frame! { FLICKER; while { styling() } {
    if !now::exile() || !STYLED.borrow().as_ref().is_some_and(|s| s.main.alive()) { return stop(); }
    let mut l = STYLED.borrow_mut();
    let Some(s) = l.as_mut() else { return };
    let t = engine::time();
    let shown = s.main.text().to_string();
    if t >= s.next {
        s.until = t + 0.06 + Random::value() * 0.08;
        s.next = s.until + 0.35 + Random::value() * 0.55;
        s.noisy = corrupt(&shown, round::random);
    }
    let burst = t < s.until;
    let breath = 0.85 + 0.15 * ((t - s.since) * 5.5).sin();
    let c = if burst { PURPLE.lerp(MAGENTA, 0.6) } else { Color::rgb(PURPLE.r * breath, PURPLE.g * breath, PURPLE.b * breath) };
    s.main.set_color(c);
    let jolt = if burst { v3(half() * 0.06, half() * 0.03, 0.0) } else { Vector3::ZERO };
    s.main.transform().set_localPosition(s.home + jolt);
    let (spread, alpha) = if burst { (0.09, 0.75) } else { (0.025, 0.30) };
    let noisy = burst && s.noisy.chars().count() == shown.chars().count();
    for (g, tint, side) in s.ghosts.iter().filter(|g| g.0.alive()) {
        let text = if noisy && *side < 0.0 { s.noisy.as_str() } else { shown.as_str() };
        if !g.text().is(text) { g.set_text(text); }
        g.set_color(tint.alpha(alpha));
        g.transform().set_localPosition(s.home + v3(spread * side, spread * -0.35 * side, 0.01) - jolt * (0.5 * side));
    }
} }

il2::on_test! {
    // void: state; void scene: the scene and the line in the exile that runs; void quiet: the players of the test do not vote by themselves
    "void" => |a| {
        if a.first() == Some(&"quiet") { for d in now::players().iter().map(|p| p.gameObject().get::<DummyBehaviour>()).filter(|d| d.alive()) { d.set_enabled(false); } }
        let played = a.first() == Some(&"scene") && ExileController::Instance().live().is_some_and(|ec| { let p = play_scene(ec, now::my_data()); style(ec); p });
        format!("active {} used {} pending {} styling {} played {played} pictures {}", VOID.active(), S.used.get(), S.pending.get(), styling(), art::ART.all_ready("task_eject_"))
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn noise_keeps_length_and_gaps() {
        let mut n = 0;
        let s = super::corrupt("No one was ejected.", |k| { n += 5; n % k });
        assert_eq!(s.chars().count(), 19);
        assert_ne!(s, "No one was ejected.");
        assert_eq!(super::corrupt("", |_| 0), "");
    }
}
