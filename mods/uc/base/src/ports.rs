//! What one package of this mod needs from another (the packages do not know each other). The one that has the function hands it in with
//! `provide!`, the others call it here; without a provider the answer is the value after `=`. The name in C# stands above each.
//! ```ignore
//! uc_base::provide! { in_fog = in_fog; }        // in the package that has it, at top level
//! if ports::in_fog(at) { .. }                   // anywhere else
//! ```
//! Who has a role, its options and its messages need no port: `role::by_key("tesla")`, `role::all()`.
use game::*;
use il2::prelude::*;

/// A cutscene of a kill, for the victim (UCKillOverlay.Kind).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Scene {
    None, Tesla, SaboteurTask, Poisoner, Shade, ManiacBomb, WerewolfMaul, SilverBolt, Pelican,
    SheriffShot, SheriffMisfire, VampireKill, WarlockKill, WitchKill, NinjaDash, BomberBomb, GuesserShot, ThiefSteal, ThiefFail, JackalClaw, BountyHit,
    VampireBiteDeath, WarlockCurse, WitchSpellDeath,
}

#[macro_export]
macro_rules! provide { ($($n:ident = $f:expr;)*) => { il2::on_load! { $($crate::ports::slot::$n.set(Some($f));)* } }; }

common::ports! {
    // ---- looks
    /// UCKillOverlay.ArmVictim: the next kill of this player shows this scene. Colour of the killer or -1.
    fn scene_for(victim: u8, scene: Scene, seconds: f32, killer_color: i32) = ();
    /// UCKillOverlay.ArmWindow: every kill within this time.
    fn scene_window(scene: Scene, seconds: f32) = ();
    /// UCKillOverlay.PlayFor: right now, without a kill of the game.
    fn play_scene(scene: Scene, killer: Option<NetworkedPlayerInfo>, victim: NetworkedPlayerInfo) = ();
    // ---- tuning (PlayerTuning)
    /// SpeedMult, CdMult, VentBanned, VentGranted
    fn tuned_speed(player: u8) -> f32 = 1.0;
    fn tuned_cooldown(player: u8) -> f32 = 1.0;
    fn vent_banned(player: u8) -> bool = false;
    fn vent_granted(player: u8) -> bool = false;
    /// SendSetTuning and SendClear (host). 255 clears everybody.
    fn tune(player: u8, speed: f32, cooldown: f32, no_vent: bool, can_vent: bool) -> bool = false;
    fn untune(player: u8) -> bool = false;
    /// SendSetTasks (host): new task list, numbers of the tasks of the map.
    fn give_tasks(player: u8, tasks: &[u8]) -> bool = false;
    /// ApplyRevive, ApplySetFaction, ScrubTorRolesLocal: on this client only, every client calls it by itself.
    fn revive(player: u8) = ();
    fn set_faction(player: u8, impostor: bool) = ();
    fn scrub_tor_roles(player: u8) = ();
    // ---- impostors
    /// Maniac.DefuseThisMeeting, ForceDefuse (host, answers in English)
    fn defuse_this_meeting() -> bool = false;
    fn force_defuse(player: u8) -> String = "The Maniac is not part of this build.".into();
    /// ManiacDefuse.Open(seconds, gag: true): the bomb as a joke in the lobby.
    fn defuse_gag(seconds: f32) = ();
    /// SaboteurTrap.NearCriticalSpot, Trigger
    fn near_critical_spot(at: Vector2, distance: f32) -> bool = false;
    /// Skinwalker.IsDisguised, WearsSkinOf
    fn disguised(p: PlayerControl) -> bool = false;
    fn wears_skin_of(p: PlayerControl, owner: u8) -> bool = false;
    /// Mistweaver.MufflesAt
    fn fog_muffles(at: Vector2) -> bool = false;
    /// Poisoner.ForgetBody, Shade.ForgetBody
    fn forget_body(player: u8) = ();
    /// CursedPirate.EnoughImpostors
    fn enough_impostors() -> bool = true;
    // ---- crew and neutrals
    /// BugCrash.ForceNow (host, answers in English)
    fn force_crash() -> String = "The Bug is not part of this build.".into();
    /// BugCrash.ShowRunning (host), BugCrashScreen.Active: the show runs in this meeting or covers this screen.
    fn crash_on_screen() -> bool = false;
    /// BugCrashScreen.Play(seconds, gag: true): the same picture as a joke in the lobby.
    fn crash_gag(seconds: f32) = ();
    /// Bug.OriginalReason: the reason of the end before the Bug replaced it, -1 when he did not.
    fn original_reason(reason: i32) -> i32 = -1;
    /// Collector.WouldHijackTeamWin
    fn collector_takes_win() -> bool = false;
    /// Copycat.WinnerCopycatId (255: none), OverridesLook
    fn winning_copycat() -> u8 = 255;
    fn copycat_look(p: PlayerControl) -> bool = false;
    /// Paramedic.PendingReviveWindow, seconds
    fn revive_window() -> f32 = 0.0;
    // ---- night
    /// Pelican.ForgetDeath, HuntRestrictionsActive, SwallowsDeath
    fn forget_death(player: u8) = ();
    fn hunt() -> bool = false;
    fn swallows_death(killer: PlayerControl, target: PlayerControl) -> bool = false;
    /// Necromancer.BlocksPoltergeist, ShownAsImpostor, SwappedKey (whom this vote counts for)
    fn no_poltergeist() -> bool = false;
    fn shown_as_impostor(player: u8) -> bool = false;
    fn swapped_vote(meeting: MeetingHud, voted: u8) -> u8 = voted;
    /// Poltergeist.OnRevived
    fn poltergeist_revived(player: u8) = ();
    /// Werewolf.WolfDarkActive, wolfForm, SilverShotHeld, IsLastImpostor
    fn wolf_dark() -> bool = false;
    fn wolf_form() -> bool = false;
    fn silver_shot(source: u8, target: u8) -> bool = false;
    /// Somebody ran into a trap of the Saboteur (every client).
    fn trapped(player: u8) = ();
    // ---- modifiers
    /// Gambler.WithdrawLocal
    fn withdraw_bets() = ();
    /// Colorblind.IsLocalCarrier and not cured
    fn i_am_colorblind() -> bool = false;
    /// Sleepwalker.ReachTest: a test whether a spot can be walked to from where the players stand.
    fn reach_test() -> Option<Box<dyn Fn(Vector2) -> bool>> = None;
    // ---- help
    /// UCHelpMenu.Typing: the search box of the role book has the keyboard.
    fn typing() -> bool = false;
    // ---- pictures of abilities, as a joke in the lobby (UCLobbyCommands), on this client only
    /// ManiacFx.SpawnExplosion, TeslaKillFx.Play for one player, CollectorRelics.SpawnRelicArrival
    fn show_explosion(at: Vector2) = ();
    fn show_discharge(at: Vector2) = ();
    fn show_relic(at: Vector2) = ();
    /// WerewolfFx.SpawnFlare, PlaySilverDeath
    fn show_flare(at: Vector2, life: f32) = ();
    fn show_silver_death(at: Vector2) = ();
    /// PoltergeistFx.SpawnPoof, SpawnHexBurst, SpawnManifestReveal
    fn show_poof(at: Vector2) = ();
    fn show_hex(on: PlayerControl) = ();
    fn show_manifest(at: Vector2) = ();
}
