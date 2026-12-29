//! The Other Roles builds the icons of the Arsonist and the countdown of the Bounty Hunter when the intro ends. Whoever gets such a role later
//! (Role Draft, a host tool) would play without them.
use crate::prelude::*;
use tor::{Arsonist, BountyHunter, Helpers, IntroCutsceneOnDestroyPatch, TORMapOptions};

static AFTER_INTRO: MainCell<Cell<f32>> = MainCell::new(Cell::new(f32::MAX));
patch! { OVER = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LAST { AFTER_INTRO.set(engine::time() + 1.0); } }
on_load! { round::on_reset("LateRoleIntro", || AFTER_INTRO.set(f32::MAX)); }
patch! { ENDED = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); postfix { AFTER_INTRO.set(f32::MAX); } }
every_frame! { TICK @16; {
    if engine::time() < AFTER_INTRO.get() || now::meeting() || now::i_am_dead() { return; }
    let (Some(me), Some(hud)) = (now::me(), now::hud()) else { return };
    if Arsonist::arsonist().same(me) { icons(me); }
    if BountyHunter::bountyHunter().same(me) { countdown(hud); }
} }
fn icons(me: PlayerControl) {
    let icons = TORMapOptions::playerIcons();
    let l: Vec<_> = now::players().into_iter().filter(|p| !p.same(me)).filter_map(|p| icons.get(&p.PlayerId()).and_then(|i| i.live()).map(|i| (p, i))).collect();
    if l.is_empty() || l.iter().any(|(_, i)| engine::active_self(i.gameObject())) { return; }
    let doused = Arsonist::dousedPlayers().to_vec();
    let corner = IntroCutsceneOnDestroyPatch::bottomLeft() + v3(-0.25, -0.25, 0.0);
    for (n, (p, i)) in l.iter().enumerate() {
        i.transform().set_localPosition(corner + v3(n as f32 * 0.35, 0.0, 0.0));
        i.transform().set_localScale(v3(0.2, 0.2, 0.2));
        Helpers::setSemiTransparent(*i, !doused.iter().any(|d| d.same(*p)), 0.25);
        i.gameObject().SetActive(net::alive(*p));
    }
    rlog!("[LateRoleIntro] Arsonist assigned after the intro: douse icons laid out.");
}
fn countdown(hud: HudManager) {
    if BountyHunter::cooldownText().alive() || !hud.KillButton().alive() { return; }
    let t = instantiate(hud.KillButton().cooldownTimerText(), hud.transform());
    t.set_alignment(TextAlignmentOptions::Center);
    t.transform().set_localPosition(IntroCutsceneOnDestroyPatch::bottomLeft() + v3(0.0, -0.35, -62.0));
    t.transform().set_localScale(v3(0.4, 0.4, 0.4));
    t.gameObject().SetActive(true);
    BountyHunter::set_cooldownText(t);
    rlog!("[LateRoleIntro] Bounty Hunter assigned after the intro: countdown created.");
}
