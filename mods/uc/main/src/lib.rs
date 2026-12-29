//! Unknown's Collection: the order in which the parts start (UnknownsCollectionPlugin.Load).
use uc_base::prelude::*;
use common::collective;
use uc_base::{REPO_NAME, VERSION};
#[cfg(feature = "help")]
use uc_help as _;

il2::cfg! { ENABLED: bool = ("General", "Enabled", true, "Enable this mod"); }

// Pictures of the night roles for the jokes in the lobby.
uc_base::provide! { show_flare = uc_night::werewolf::look::flare; show_silver_death = uc_night::werewolf::silver::show_death; }

pub fn load() {
    let on = ENABLED.get();
    if on {
        uc_base::begin();
        options();
        uc_base::options_done();
        #[cfg(feature = "looks")] uc_looks::start();
        common::guest_options::guard_them("UC");
        // Before the patches: the line at the ping counter is only patched when somebody has one.
        collective::show(GUID, || Some(format!("<color=#1FB8FF>{}</color> v{}", tr("uc.ui.modname"), VERSION.rich())));
        let n = il2::hook::install_all();
        info!("{n} patches");
    } else { info!("disabled in the config, only listed in the Mod Manager"); }
    host::register_in_manager(ENABLED.setting(), on, Color::rgb(0.12, 0.72, 1.0), common::REPO_OWNER, REPO_NAME, VERSION.0);
}
/// The order decides where the options stand in the settings, and it is the order of the C# version.
fn options() {
    #[cfg(feature = "looks")] uc_looks::kills::create_options();
    uc_impostors::tesla::create_options();
    uc_impostors::saboteur::create_options();
    uc_impostors::silencer::create_options();
    uc_crew::siphoner::create_options();
    uc_crew::witness::create_options();
    uc_impostors::poisoner::create_options();
    uc_impostors::illusionist::create_options();
    uc_crew::bug::create_options();
    uc_impostors::maniac::create_options();
    uc_crew::follower::create_options();
    uc_impostors::shade::create_options();
    uc_crew::copycat::create_options();
    uc_crew::scout::create_options();
    uc_crew::beacon::create_options();
    uc_night::poltergeist::create_options();
    uc_crew::collector::create_options();
    uc_tricksters::manipulator::create_options();
    uc_night::werewolf::create_options();
    uc_night::werewolf::corpse::create_options();
    uc_night::hunter::create_options();
    uc_night::pelican::create_options();
    uc_tricksters::auditor::create_options();
    uc_modifiers::gambler::create_options();
    uc_night::necromancer::create_options();
    uc_night::stalker::create_options();
    uc_modifiers::void::create_options();
    uc_crew::king::create_options();
    uc_modifiers::sleepwalker::create_options();
    uc_modifiers::last_words::create_options();
    uc_modifiers::sixth_sense::create_options();
    uc_modifiers::colorblind::create_options();
    uc_crew::paramedic::create_options();
    uc_crew::surveyor::create_options();
    uc_crew::judge::create_options();
    uc_tricksters::hypnotist::create_options();
    uc_tricksters::skinwalker::create_options();
    uc_tricksters::faker::create_options();
    uc_crew::bellringer::create_options();
    uc_tricksters::mistweaver::create_options();
    uc_modifiers::giant::create_options();
    uc_modifiers::muddy_boots::create_options();
    uc_crew::mixer::create_options();
    uc_tricksters::cursed_pirate::create_options();
    uc_modifiers::reactor_music::create_options();
}
patch! { GAME_END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix @LAST { round_log::flush(); } }
patch! { NEXT_GAME = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { round_log::flush(); } }
