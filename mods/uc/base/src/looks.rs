//! Changes to how a player looks on this client only.
use crate::prelude::*;

/// How visible the whole figure is, with name, hat and pet. Only the alpha changes, the colours stay with whoever set them.
pub fn set_alpha(p: PlayerControl, alpha: f32) {
    let Some(c) = p.live().and_then(|p| p.cosmetics().live()) else { return };
    let alpha = alpha.clamp(0.0, 1.0);
    p.SetHatAndVisorAlpha(alpha);
    let tint = |r: SpriteRenderer| if r.alive() { r.set_color(r.color().alpha(alpha)) };
    let body = c.currentBodySprite();
    if !body.is_null() { tint(body.BodySprite()); }
    if let Some(s) = c.skin().live() { tint(s.layer()); }
    if let Some(n) = c.nameText().live() { n.set_color(n.color().alpha(alpha)); }
    if let Some(t) = c.colorBlindText().live() { if DataManager::Settings().Accessibility().ColorBlindMode() { t.set_color(t.color().alpha(alpha)); } }
    if let Some(pet) = c.currentPet().live() { for r in pet.renderers().iter().chain(pet.shadows().iter()) { tint(r); } }
}

/// The small line under a name ("Info", the one in which The Other Roles shows roles), made when there is none.
fn info_line(name: TextMeshPro, up: f32, size: f32) -> (TextMeshPro, bool) {
    let parent = name.transform().parent();
    if let Some(i) = parent.Find("Info").live().map(|i| i.gameObject().get::<TextMeshPro>()).filter(|i| i.alive()) { return (i, false); }
    let i = UObject::Instantiate_Object_Transform(name, parent).obj().cast::<TextMeshPro>();
    i.transform().set_localPosition(i.transform().localPosition() + v3(0.0, up, 0.0));
    i.set_fontSize(i.fontSize() * size);
    i.gameObject().set_name("Info");
    (i, true)
}
/// Writes into the line above the head of a player. To be called again and again, others write there too.
pub fn info_over(p: PlayerControl, text: &str) {
    let Some(name) = p.live().and_then(|p| p.cosmetics().live()).and_then(|c| c.nameText().live()) else { return };
    let (i, new) = info_line(name, 0.225, 0.75);
    if new { i.set_color(i.color().alpha(1.0)); }
    if !i.text().is(text) { i.set_text(text); }
    if i.gameObject().activeSelf() != p.Visible() { i.gameObject().SetActive(p.Visible()); }
}
/// The same on his card in the meeting. Empty while the votes are shown.
pub fn info_on_card(player: u8, text: &str) {
    let Some(m) = MeetingHud::Instance().live() else { return };
    let Some(name) = m.playerStates().iter().find(|c| c.alive() && c.TargetPlayerId() == player).and_then(|c| c.NameText().live()) else { return };
    let (i, new) = info_line(name, -0.2, 0.6);
    if new { name.transform().set_localPosition(v3(0.3384, 0.0311, -0.1)); }
    let text = if m.state() == MeetingHud_VoteStates::Results { "" } else { text };
    if !i.text().is(text) { i.set_text(text); }
}

/// The two costumes that roles put on, as The Other Roles builds the numbers of hats out of their names.
pub const WEREWOLF_HAT: &str = "hat_Werewolf";
pub const HUNTER_HAT: &str = "hat_Monster_Hunter";
/// Camouflage or the mushrooms: everybody looks the same right now, and gets his own look back when it ends.
pub fn all_alike() -> bool { tor::Camouflager::camouflageTimer() > 0.0 || tor::Helpers::MushroomSabotageActive() }
/// He has this hat on. Also true when he has nothing to wear a hat with.
pub fn wears(p: PlayerControl, hat: &str) -> bool {
    let Some(c) = p.live().and_then(|p| p.cosmetics().live()) else { return true };
    c.hat().live().and_then(|h| h.Hat().live()).is_some_and(|h| h.ProductId().is(hat))
}
/// Back to his own clothes, unless everybody looks the same.
pub fn undress(p: PlayerControl) { if p.alive() && !all_alike() { tor::Helpers::setDefaultLook(p, true); } }

il2::on_test! {
    // looks [player]: how this client shows him; without a player everybody
    "looks" => |a| {
        let one = a.first().and_then(|i| i.parse::<u8>().ok());
        let mut l: Vec<_> = now::players().into_iter().filter(|p| one.is_none_or(|i| p.PlayerId() == i)).collect();
        l.sort_by_key(|p| p.PlayerId());
        l.iter().map(|p| {
            let Some(c) = p.cosmetics().live() else { return format!("{} no cosmetics", p.PlayerId()) };
            let body = Some(c.currentBodySprite()).filter(|b| !b.is_null()).and_then(|b| b.BodySprite().live());
            let hue = body.map_or(Color::WHITE, |b| b.material().GetColor("_BodyColor"));
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            let (at, name) = (p.GetTruePosition(), c.nameText());
            format!("{} name [{}] body {:02X}{:02X}{:02X} alpha {:.2} hat {} skin {} scale {:.2} visible {} dead {} layer {} vent {} at {:.1}/{:.1}", p.PlayerId(), name.live().map(|n| n.text().to_string()).unwrap_or_default(), byte(hue.r), byte(hue.g), byte(hue.b),
                body.map_or(-1.0, |b| b.color().a), c.hat().live().and_then(|h| h.Hat().live()).map(|h| h.ProductId().to_string()).unwrap_or_default(), Some(p.CurrentOutfit()).filter(|o| !o.is_null()).map(|o| o.SkinId().to_string()).unwrap_or_default(),
                p.transform().localScale().x, p.Visible(), now::dead(*p), p.gameObject().layer(), p.inVent(), at.x, at.y)
        }).collect::<Vec<_>>().join(" | ")
    };
    // go <player> <dx> <dy>: I go next to him, and the others see it
    "go" => |a| {
        let (Some(me), Some(to)) = (now::me(), a.first().and_then(|i| i.parse().ok()).and_then(now::player)) else { return "no player".into() };
        let n = |i: usize| a.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
        let at = to.GetTruePosition();
        me.NetTransform().RpcSnapTo(v2(at.x + n(1), at.y + n(2)));
        format!("{:.1}/{:.1}", at.x + n(1), at.y + n(2))
    };
    // strike: my kill button, clicked; "strike ready" a moment before ends its cooldown
    "strike" => |a| {
        let (Some(me), Some(b)) = (now::me(), now::hud().and_then(|h| h.KillButton().live())) else { return "no button".into() };
        if a.first() == Some(&"ready") { me.SetKillTimer(0.0); } else { b.DoClick(); }
        format!("target {:?} cooling {} timer {:.1}", b.currentTarget().live().map(|t| t.PlayerId()), b.isCoolingDown(), me.killTimer())
    };
    // side <player> <impostor|crew>: on this client only, so both have to say it
    "side" => |a| {
        let Some(p) = a.first().and_then(|i| i.parse().ok()).and_then(now::player) else { return "no player".into() };
        RoleManager::Instance().SetRole(p, if a.get(1) == Some(&"impostor") { RoleTypes::Impostor } else { RoleTypes::Crewmate });
        format!("impostor {}", role::is_impostor(p))
    };
    // map <number>: the map of the next round, on the host
    "map" => |a| {
        let o = GameOptionsManager::Instance().CurrentGameOptions();
        if let Some(n) = a.first().and_then(|i| i.parse().ok()) { o.SetByte(ByteOptionNames::MapId, n); }
        format!("ship {:?}", ShipStatus::Instance().live().map(|s| s.name().to_string()))
    };
    // ends: who has won, and why
    "ends" => |_| {
        let l = EndGameResult::CachedWinners();
        let who: Vec<_> = l.iter().filter(|w| !w.is_null()).map(|w| format!("{}/{}", w.PlayerName(), w.ColorId())).collect();
        format!("winners {who:?} reason {} condition {}", tor::OnGameEndPatch::gameOverReason().0, tor::AdditionalTempData::winCondition().0)
    };
}
