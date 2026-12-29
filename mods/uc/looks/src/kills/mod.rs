//! Short scenes in place of the kill overlay of the game: for eight kinds of deaths of this mod and, when the host switches them on, for the
//! killers of The Other Roles. Who shows the overlay stays as the game decides, only the picture is another one.
//!
//! Which scene fits is known in one of three ways: somebody named the victim beforehand (`scene_for`), a time window is open in which every kill
//! belongs to the Maniac (`scene_window`), or the killer has a role that always kills the same way.
mod ours;
mod stage;
mod theirs;
use stage::Stage;
use uc_base::prelude::*;
use uc_base::{ports::{self, Scene}, role::by_key, round};
use tor::RPCProcedure;

static OURS: Opt = Opt::new();
static THEIRS: Opt = Opt::new();
static OF_OURS: [Opt; 8] = [const { Opt::new() }; 8];
static OF_THEIRS: [Opt; 10] = [const { Opt::new() }; 10];
const OUR_NAMES: [&str; 8] = ["Tesla", "Saboteur Task Kill", "Poisoner", "Shade", "Maniac Bomb", "Werewolf", "Monster Hunter", "Pelican"];
const THEIR_NAMES: [&str; 10] = ["Sheriff", "Vampire", "Warlock", "Witch", "Ninja", "Bomber", "Guesser", "Thief", "Jackal", "Bounty Hunter"];

pub fn create_options() {
    let sub = |list: &'static [Opt], id: i32, names: &[&str], parent: &Opt| for (i, (o, n)) in list.iter().zip(names).enumerate() {
        o.on_off(id + i as i32, Kind::General, &format!("Kill Animation: {n}"), true, With { parent: Some(parent.opt()), ..With::NONE });
    };
    OURS.on_off(1800, Kind::General, "UC Role Kill Animations", true, With { header: true, heading: uc_base::NAME, ..With::NONE });
    sub(&OF_OURS, 1801, &OUR_NAMES, &OURS);
    THEIRS.on_off(1810, Kind::General, "TOR Role Kill Animations", false, With::NONE);
    sub(&OF_THEIRS, 1811, &THEIR_NAMES, &THEIRS);
}
fn enabled(s: Scene) -> bool {
    let their = |i: usize| THEIRS.bool() && OF_THEIRS[i].bool();
    match s {
        Scene::None => false,
        Scene::SheriffShot | Scene::SheriffMisfire => their(0),
        Scene::VampireKill | Scene::VampireBiteDeath => their(1),
        Scene::WarlockKill | Scene::WarlockCurse => their(2),
        Scene::WitchKill | Scene::WitchSpellDeath => their(3),
        Scene::NinjaDash => their(4),
        Scene::BomberBomb => their(5),
        Scene::GuesserShot => their(6),
        Scene::ThiefSteal | Scene::ThiefFail => their(7),
        Scene::JackalClaw => their(8),
        Scene::BountyHit => their(9),
        ours => OURS.bool() && OF_OURS[ours as usize - 1].bool(),
    }
}

// ---------------------------------------------------------------------------------------------- which scene

const HOLDS: f32 = 5.0;
/// The next kill of a player: scene, until when, colour of the killer or -1.
type Named = BTreeMap<u8, (Scene, f32, i32)>;
/// Scene, until when, and who was the Maniac when the window opened.
type Window = Option<(Scene, f32, Option<u8>)>;
static NAMED: MainCell<RefCell<Named>> = MainCell::new(RefCell::new(BTreeMap::new()));
static WINDOW: MainCell<Cell<Window>> = MainCell::new(Cell::new(None));
uc_base::provide! {
    scene_for = |victim, scene, seconds, color| { NAMED.borrow_mut().insert(victim, (scene, engine::time() + seconds, color)); };
    scene_window = |scene, seconds| WINDOW.set(Some((scene, engine::time() + seconds, maniac())));
    play_scene = |scene, killer, victim| queue(scene, killer, victim, false, -1);
}
fn maniac() -> Option<u8> { by_key("maniac").and_then(|m| m.holder()).map(|p| p.PlayerId()) }
fn has(role: &str, id: u8) -> bool { by_key(role).is_some_and(|r| r.active() && r.held_by(id)) }

/// The scene for this kill and the colour that was named for the killer.
fn choose(killer: Option<u8>, victim: Option<u8>) -> (Scene, i32) {
    let time = engine::time();
    if let Some((scene, until, color)) = victim.and_then(|v| NAMED.borrow_mut().remove(&v)) { if time <= until { return (scene, color); } }
    let (Some(killer), Some(victim)) = (killer, victim) else { return (Scene::None, -1) };
    let scene = if killer == victim { WINDOW.get().filter(|w| time <= w.1 && w.2.is_some() && w.2 == maniac()).map_or(Scene::None, |w| w.0) }
        else if now::meeting() { if guesses(killer) { Scene::GuesserShot } else { Scene::None } }
        else if has("shade", killer) { Scene::Shade }
        else if has("werewolf", killer) && ports::wolf_form() { Scene::WerewolfMaul }
        else if has("hunter", killer) { Scene::SilverBolt }
        else if has("pelican", killer) { Scene::Pelican }
        else { Scene::None };
    (scene, -1)
}
fn is(p: PlayerControl, id: u8) -> bool { p.alive() && p.PlayerId() == id }
fn guesses(id: u8) -> bool { is(tor::Guesser::niceGuesser(), id) || is(tor::Guesser::evilGuesser(), id) || tor::HandleGuesser::isGuesserGm() && tor::HandleGuesser::isGuesser(id) }

patch! { SHOW = KillOverlay::M_ShowKillAnimation, (this: KillOverlay, killer: NetworkedPlayerInfo, victim: NetworkedPlayerInfo); prefix {
    let id = |p: NetworkedPlayerInfo| p.live().map(|p| p.PlayerId());
    let (scene, color) = choose(id(killer), id(victim));
    if !enabled(scene) { return Run; }
    queue(scene, killer.live(), victim, now::meeting(), color);
    Skip
} }

// ---- The Other Roles: how somebody dies is known when the message arrives, a moment before the overlay

/// Does not take the place of a scene that has been named already.
fn name(scene: Scene, victim: u8, killer: u8) {
    if NAMED.borrow().get(&victim).is_some_and(|n| engine::time() <= n.1) { return; }
    let color = now::player(killer).and_then(now::data).map_or(-1, |d| d.DefaultOutfit().ColorId());
    NAMED.borrow_mut().insert(victim, (scene, engine::time() + HOLDS, color));
}
patch_tor! { STEALS = RPCProcedure::M_thiefStealsRole, (victim: u8); while { THEIRS.bool() } prefix {
    if let Some(t) = tor::Thief::thief().live() { if t.PlayerId() != victim { name(Scene::ThiefSteal, victim, t.PlayerId()); } }
    Run
} }
patch_tor! { MURDER = RPCProcedure::M_uncheckedMurderPlayer, (by: u8, victim: u8, shown: u8); while { THEIRS.bool() } prefix {
    if let Some(s) = way_of(by, victim, shown == 0) { name(s, victim, by); }
    Run
} }
/// `masked`: the game is told not to show who it was.
fn way_of(by: u8, victim: u8, masked: bool) -> Option<Scene> {
    let own = by == victim;
    if is(tor::Thief::thief(), by) { return own.then_some(Scene::ThiefFail); }
    if !own && has("hunter", by) { return None; }
    if is(tor::TheOtherRoles_Sheriff::sheriff(), by) { return if ports::silver_shot(by, victim) { None } else if own { Some(Scene::SheriffMisfire) } else { Some(Scene::SheriffShot) }; }
    if is(tor::Bomber::bomber(), by) { return masked.then_some(Scene::BomberBomb); }
    if own { return None; }
    if is(tor::Ninja::ninja(), by) { return Some(Scene::NinjaDash); }
    if is(tor::Jackal::jackal(), by) || is(tor::Sidekick::sidekick(), by) { return Some(Scene::JackalClaw); }
    if is(tor::Vampire::vampire(), by) { return Some(if masked { Scene::VampireBiteDeath } else { Scene::VampireKill }); }
    if is(tor::Witch::witch(), by) { return (!masked).then_some(Scene::WitchKill); }
    if is(tor::Warlock::warlock(), by) { return Some(if masked { Scene::WarlockCurse } else { Scene::WarlockKill }); }
    (is(tor::BountyHunter::bountyHunter(), by) && is(tor::BountyHunter::bounty(), victim)).then_some(Scene::BountyHit)
}
// Whoever dies of a spell is not killed but exiled, without any overlay: he and the Witch see the scene after the meeting.
patch_tor! { SPELL = RPCProcedure::M_uncheckedExilePlayer, (victim: u8); while { THEIRS.bool() } prefix {
    let (Some(witch), Some(me)) = (tor::Witch::witch().live(), now::me()) else { return Run };
    if host::data("TORMods.NonWitchExile").as_bool() || !now::mine(witch) && me.PlayerId() != victim { return Run; }
    if let Some(v) = now::player(victim).and_then(now::data) { queue(Scene::WitchSpellDeath, now::data(witch), v, false, -1); }
    Run
} }

// ---------------------------------------------------------------------------------------------- playing

/// What a scene is played with. `killer` and `victim` are colours.
pub struct Cast { scene: Scene, killer: i32, victim: i32, unknown: bool, meeting: bool, until: f32 }
struct Running { stage: Stage, play: fn(&Stage, f32, f32), from: f32, meeting: bool }
static WAITING: MainCell<RefCell<Vec<Cast>>> = MainCell::new(RefCell::new(Vec::new()));
static RUNNING: MainCell<RefCell<Option<Running>>> = MainCell::new(RefCell::new(None));

fn queue(scene: Scene, killer: Option<NetworkedPlayerInfo>, victim: NetworkedPlayerInfo, meeting: bool, color: i32) {
    if !enabled(scene) { return; }
    let color_of = |p: Option<NetworkedPlayerInfo>| p.and_then(|p| p.live()).map_or(0, |p| p.DefaultOutfit().ColorId());
    let masked = matches!(scene, Scene::VampireBiteDeath | Scene::WarlockCurse | Scene::WitchSpellDeath);
    let i_did = killer.is_some_and(|k| !k.same(victim) && now::me().is_some_and(|m| m.PlayerId() == k.PlayerId()));
    WAITING.borrow_mut().push(Cast {
        scene, killer: if color >= 0 { color } else { color_of(killer) }, victim: color_of(Some(victim)), meeting, until: engine::time() + 20.0,
        unknown: masked && !i_did && !ghosts_see_roles(),
    });
    TICK.wake();
}
fn ghosts_see_roles() -> bool { thunk!("get|BepInEx.Configuration.ConfigEntry{bool}|Value" => bool, &tor::TheOtherRolesPlugin::GhostsSeeRoles() => &Managed) }

il2::every_frame! { TICK @4; while { RUNNING.borrow().is_some() || !WAITING.borrow().is_empty() } {
    il2::frame::stay();
    let time = engine::time();
    WAITING.borrow_mut().retain(|c| time <= c.until);
    let meeting = now::meeting();
    if RUNNING.borrow().is_some() {
        let over = {
            let r = RUNNING.borrow();
            let Some(r) = r.as_ref() else { return };
            let t = (time - r.from) / r.stage.seconds;
            let over = !r.stage.alive() || meeting && !r.meeting || t >= 1.0;
            over || match guard(|| r.stage.frame(t.clamp(0.0, 1.0), r.play)) { Ok(()) => false, Err(e) => { warning!("[Kill scenes] stopped: {e}"); true } }
        };
        if over { drop(RUNNING.take()); }
        return;
    }
    let Some(hud) = now::hud() else { return };
    if WAITING.borrow().first().is_none_or(|c| meeting && !c.meeting) { return; }
    let c = WAITING.borrow_mut().remove(0);
    let mut stage = Stage::new(hud);
    let ours = (c.scene as u8) < Scene::SheriffShot as u8;
    match guard(|| if ours { ours::build(&mut stage, &c) } else { theirs::build(&mut stage, &c) }) {
        Ok(()) => { *RUNNING.borrow_mut() = Some(Running { stage, play: if ours { ours::play(c.scene) } else { theirs::play(c.scene) }, from: time, meeting: c.meeting }); }
        Err(e) => warning!("[Kill scenes] {:?}: {e}", c.scene),
    }
} }
fn clear() {
    drop(RUNNING.take());
    WAITING.borrow_mut().clear();
    NAMED.borrow_mut().clear();
    WINDOW.set(None);
}
pub fn start() { round::on_clear("kill scenes", clear); }

il2::on_test! { "scene" => |a| {
    // scene <number> [victim] [killer]: plays it whatever the options say; scene all: prints what is running
    let n = |i: usize| a.get(i).and_then(|s| s.parse::<i32>().ok());
    if let Some(i) = n(0).filter(|i| (1..24).contains(i)) {
        const ALL: [Scene; 23] = [Scene::Tesla, Scene::SaboteurTask, Scene::Poisoner, Scene::Shade, Scene::ManiacBomb, Scene::WerewolfMaul, Scene::SilverBolt, Scene::Pelican, Scene::SheriffShot, Scene::SheriffMisfire, Scene::VampireKill, Scene::WarlockKill, Scene::WitchKill, Scene::NinjaDash,
            Scene::BomberBomb, Scene::GuesserShot, Scene::ThiefSteal, Scene::ThiefFail, Scene::JackalClaw, Scene::BountyHit, Scene::VampireBiteDeath, Scene::WarlockCurse, Scene::WitchSpellDeath];
        WAITING.borrow_mut().push(Cast { scene: ALL[i as usize - 1], killer: n(2).unwrap_or(0), victim: n(1).unwrap_or(1), unknown: i > 20, meeting: true, until: engine::time() + 20.0 });
        TICK.wake();
    }
    format!("ours {} theirs {} waiting {} running {} named {:?}", OURS.bool(), THEIRS.bool(), WAITING.borrow().len(), RUNNING.borrow().is_some(), NAMED.borrow())
}; }
