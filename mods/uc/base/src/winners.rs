//! The list on the end screen. It carries no player numbers: name and colour together tell who is who (two players may have the same name).
use crate::prelude::*;

pub fn is(entry: CachedPlayerData, player: NetworkedPlayerInfo) -> bool {
    if entry.is_null() || !player.alive() || entry.PlayerName().to_string() != player.PlayerName().to_string() { return false; }
    let o = player.DefaultOutfit();
    o.is_null() || entry.ColorId() == o.ColorId()
}
/// Adds the player unless he is there already.
pub fn add(player: NetworkedPlayerInfo) {
    let l = EndGameResult::CachedWinners();
    if player.alive() && !l.iter().any(|w| is(w, player)) { l.add(CachedPlayerData::new(player)); }
}
/// He wins alone. In a postfix @LAST on OnGameEnd. `condition`: a number The Other Roles does not know, so it writes no line of its own
/// (Bug 12, Collector 13, Necromancer 14, Stalker 15).
pub fn alone(player: NetworkedPlayerInfo, condition: i32) {
    EndGameResult::CachedWinners().clear();
    add(player);
    tor::AdditionalTempData::set_winCondition(tor::WinCondition(condition));
}
/// A line of text on the end screen, in the letters of "Victory".
pub fn line(s: EndGameManager, at: Vector3, size: f32, text: &str, color: Color) -> TextMeshPro {
    let t = game::instantiate_free(s.WinText());
    t.transform().set_position(at);
    t.transform().set_localScale(v3(size, size, 1.0));
    t.set_text(text);
    t.set_color(color);
    t
}
/// Where The Other Roles says who has won.
pub fn banner(s: EndGameManager, text: &str, color: Color) -> TextMeshPro { line(s, s.WinText().transform().position() - v3(0.0, 0.5, 0.0), 0.7, text, color) }
