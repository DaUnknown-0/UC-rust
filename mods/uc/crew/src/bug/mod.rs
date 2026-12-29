//! The Bug (Neutral): he does nothing but stay alive. When the crew, the Impostors or the Jackal win while he lives, the win is his: the end
//! screen first shows the team he robbed, then it breaks and shows him alone (`end`). Once per round he can arm a system crash (`crash`).
use uc_base::prelude::*;

mod crash;
mod end;
mod screen;

pub static BUG: Role = Role::new(Def { key: "bug", module: 198, color: Color::rgb(0.20, 1.0, 0.35), draft: 207, passive: || true, on_reset: crash::reset, on_message: crash::receive, ..Def::NEUTRAL });
static GLITCH: Cue = Cue::new("Glitch", asset!("Glitch.ogg"));
il2::cfg! { EFFECTS: bool = ("Bug", "Bug Win Glitch Effects", true, "Glitch effects on the end screen when the Bug wins."); }

pub fn create_options() {
    BUG.options(1480, 6.0);
    crash::create_options();
}
/// A stolen win goes to everybody as its own reason plus this.
const STOLEN: i32 = 20;
const TEAM_JACKAL: i32 = 11;
/// The reason before the Bug took it.
fn stolen(reason: i32) -> Option<i32> { (STOLEN..=STOLEN + TEAM_JACKAL).contains(&reason).then(|| reason - STOLEN) }
uc_base::provide! { original_reason = |r| stolen(r).unwrap_or(-1); force_crash = crash::force; crash_on_screen = crash::on_screen; crash_gag = |seconds| screen::play(seconds, screen::Seat::Gag); }

patch! { STEAL = GameManager::M_RpcEndGame, (this: GameManager, reason: GameOverReason, ad: bool); while { BUG.active() } prefix @LOW {
    // somebody who wins alone (Jester, Arsonist, ..) keeps his win
    if !now::am_host() || BUG.living().is_none() || reason.0 >= 10 && reason.0 != TEAM_JACKAL { return Run; }
    if ports::collector_takes_win() { rlog!("[Bug] the Collector has all his relics and lives: the win is his."); return Run; }
    rlog!("[Bug] steals the win with reason {}.", reason.0);
    reason = GameOverReason(STOLEN + reason.0);
    Run
} }
patch! { MEETING_ENDS = MeetingHud::M_Close, (this: MeetingHud); while { BUG.active() } postfix {
    let Some(bug) = BUG.living() else { return };
    if this.exiledPlayer().live().is_none_or(|d| d.PlayerId() != bug.PlayerId()) { GLITCH.play(0.6); }
} }
