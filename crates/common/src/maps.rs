//! Which map stands. Every map of Unknown's Atlas is built into the Skeld, so the ship itself always answers "The Skeld";
//! Atlas publishes the truth in the AppDomain while such a map stands.
use il2::host::data;

fn text(key: &str) -> Option<String> { data(key).as_text().filter(|s| !s.is_empty()) }
/// Key of the Atlas map ("museum"), None on a map of the game.
pub fn atlas() -> Option<String> { text("UnknownsAtlas.ActiveMap") }
/// Its name for people ("Vesper Museum").
pub fn atlas_name() -> Option<String> { let k = atlas()?; Some(text("UnknownsAtlas.ActiveMapName").unwrap_or_else(|| name(&k.to_lowercase()))) }
pub fn name(key: &str) -> String {
    match key {
        "skeld" => "The Skeld", "dleks" => "dlekS ehT", "mira" => "MIRA HQ", "polus" => "Polus", "airship" => "Airship", "fungle" => "The Fungle", "submerged" => "Submerged", "lobby" => "Lobby",
        "museum" => "Vesper Museum", "wald" => "Forest Station", "park" => "Moonlight Carnival", "train" => "Polaris Express", "amberhive" => "Amberhive", "villa" => "Hollowmere Manor", "graveyard" => "Ravenhollow Cemetery",
        "wintermanor" => "Hollowmere Manor: Winter", "polarwinter" => "Polaris Express: Christmas Eve", "glacier" => "Glacier Lodge", "krampusmarket" => "Krampus Market", "" => "?",
        _ => return if atlas().is_some_and(|a| a.eq_ignore_ascii_case(key)) { text("UnknownsAtlas.ActiveMapName").unwrap_or_else(|| key.into()) } else { key.into() },
    }.into()
}
crate::wire! {
    /// A map of Atlas as Nightfall needs it: several shapes of one map have the same key.
    #[derive(Clone, PartialEq, Debug)]
    pub struct Shape { pub key: String, pub width: f32, pub stairs: bool }
}
crate::bridge! {
    /// Atlas in Rust: the map that stands, or the one `chosen` in the lobby. Its version in C# is no part of this.
    fn shape(chosen: bool) -> Option<Shape> = None;
}
