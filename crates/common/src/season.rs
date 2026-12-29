//! What Unknown's Halloween and Unknown's Cold Case know of each other when both are installed: two boxes of sweets and two wardrobes for the
//! same players, the same buttons and one screen.
use game::*;
use il2::share::Place;

crate::shared_trait! {
    /// A box of sweets.
    pub trait Sweets in boxes {
        /// 0 candy, 1 cookies.
        fn kind(&self) -> u8;
        /// What it makes of the size of this player, 1.0 as always.
        fn size(&self, player: u8) -> f32;
        /// He walks the wrong way round.
        fn reversed(&self, player: u8) -> bool;
        /// He cannot kill right now.
        fn blocks_kill(&self, killer: PlayerControl) -> bool;
        /// How much room its list on the left side takes.
        fn list_height(&self) -> f32;
        /// The other one shows a card, or a line in the upper half: both share one place.
        fn hide_card(&self);
        fn hide_line(&self);
    }
}
/// The place of a box among them, from the bottom.
pub fn row(kind: u8) -> usize { boxes::all().iter().position(|b| b.kind() == kind).unwrap_or(0) }

crate::shared_trait! {
    /// The costumes of a mod.
    pub trait Costumes in wardrobes {
        /// Which name it goes by, to tell them apart.
        fn name(&self) -> &'static str;
        /// How good its reason is to show a scene of its own for a kill of this player: 0 none, 1 his hat, 2 his costume, 3 what he has turned into.
        fn scene_for(&self, killer: NetworkedPlayerInfo) -> u8;
    }
}
/// This wardrobe has the best reason of all; between equals the first.
pub fn scene_is_of(name: &str, killer: NetworkedPlayerInfo) -> bool {
    let all: Vec<(&str, u8)> = wardrobes::all().iter().map(|w| (w.name(), w.scene_for(killer))).collect();
    best(&all).is_none_or(|b| b == name)
}
fn best<'a>(all: &[(&'a str, u8)]) -> Option<&'a str> { let most = all.iter().map(|w| w.1).max().filter(|m| *m > 0)?; all.iter().find(|w| w.1 == most).map(|w| w.0) }

/// Something of which only one is on the screen at a time, whichever DLL shows it. Whoever shows it says so in every frame, so nothing stays taken
/// when he fails.
pub struct Stage { at: Place, who: Place }
/// The drawn kill scenes.
pub static SCENE: Stage = Stage { at: Place::new("season.scene/1"), who: Place::new("season.scene.of/1") };
/// The line in the upper half.
pub static LINE: Stage = Stage { at: Place::new("season.line/1"), who: Place::new("season.line.of/1") };
/// Tells the DLLs apart.
fn me() -> usize { static ME: u8 = 0; &raw const ME as usize }
impl Stage {
    /// Somebody else has it. `frame`: the number of this frame.
    pub fn taken(&self, frame: i32) -> bool { let w = self.who.get(); w != 0 && w != me() && (frame as usize).wrapping_sub(self.at.get()) <= 1 }
    /// It is ours, in this frame.
    pub fn hold(&self, frame: i32) { self.at.set(frame as usize); self.who.set(me()); }
    /// It was ours, and nobody took it over.
    pub fn mine(&self) -> bool { self.who.get() == me() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_best_reason_wins() {
        assert_eq!(best(&[("a", 0), ("b", 0)]), None);
        assert_eq!(best(&[("a", 1), ("b", 2)]), Some("b"));
        assert_eq!(best(&[("a", 2), ("b", 2)]), Some("a"));
        assert_eq!(best(&[("a", 3), ("b", 2)]), Some("a"));
    }
    #[test]
    fn one_at_a_time() {
        static S: Stage = Stage { at: Place::new("test.stage/1"), who: Place::new("test.stage.of/1") };
        assert!(!S.taken(5) && !S.mine());
        S.hold(5);
        assert!(!S.taken(5) && S.mine());
        // another DLL shows its own
        S.who.set(4); S.at.set(9);
        assert!(S.taken(9) && S.taken(10) && !S.taken(11) && !S.mine());
    }
}
