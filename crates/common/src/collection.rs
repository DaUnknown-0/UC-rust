//! What our other mods ask Unknown's Collection, and what it tells them on its own (over `wire.rs`: each of them is a DLL of its own). It hands its answers in with `for_others!`,
//! without it every answer is the value after `=`. Its version in C# is no part of this: who still works with that one asks `here()` first.
//! ```ignore
//! if collection::holder("hunter").is_some_and(net::alive) { .. }
//! on_load! { collection::on_deed(|d| if d.what == What::Changed { stands(d.by, d.role); }); }
//! ```
//! Roles go by their key (`role.rs` in uc-base): "cursed_pirate", "sixth_sense".
use game::*;
use il2::prelude::*;

crate::wire! { #[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum Team { Impostor, Crew, Neutral, Modifier } }
crate::wire! {
    /// `name`: in the language of the player.
    #[derive(Clone, PartialEq, Debug)]
    pub struct Entry { pub key: &'static str, pub name: String, pub team: Team }
}

#[macro_export]
macro_rules! for_others { ($($n:ident = $f:expr;)*) => { il2::on_load! { $($crate::collection::slot::$n.set(Some($f));)* } }; }

crate::bridge! {
    /// It runs in Rust (also when it is switched off in its config: then nobody has a role).
    fn here() -> bool = false;
    /// Who has the role, alive or not, as long as he is connected.
    fn holder(key: &str) -> Option<PlayerControl> = None;
    /// The roles of a player, modifiers last.
    fn roles_of(player: u8) -> Vec<Entry> = Vec::new();
    /// He got a role in this round, of the Collection or of a mod that registers its roles there (Halloween), and is no plain player any more, even if it has gone since.
    fn claimed(player: u8) -> bool = false;
    /// The role a message on its channel belongs to. None: no role (hats, colours, handshake).
    fn by_module(module: u8) -> Option<Entry> = None;
    /// The Werewolf, while he is the beast.
    fn beast() -> Option<PlayerControl> = None;
    /// May he kill this one? None: he has none of its roles that kill by rules of their own. The source as its own target: a shot that failed.
    fn may_kill(source: PlayerControl, target: PlayerControl) -> Option<bool> = None;
    /// The Mixer has made him somebody else, and he has his one shot in this meeting (known to everybody).
    fn may_avenge(player: u8) -> bool = false;
    /// What the guesser clicked last in the grid, when it is one of its roles.
    fn guessed(guesser: u8) -> Option<tor::RoleInfo> = None;
    /// A question of Unknown's Smokescreen, type and method as in C#: ("Werewolf", "IsLocalWerewolf"), ("Werewolf", "WolfDarkActive").
    fn ask(kind: &str, what: &str) -> bool = false;
    /// How far a Crewmate sees in the night of the Werewolf.
    fn torch(ship: ShipStatus) -> f32 = 0.0;
    /// Everybody in the lobby has the same build of it.
    fn everyone() -> bool = true;
    /// The Role Draft hands out the roles of this lobby.
    fn draft_runs() -> bool = false;
    /// A word and its arguments with tabs between, what the C# classes in our loader ask as well (`facade.rs` in uc-base): "claim\t3".
    fn call(question: &str) -> String = String::new();
    /// 0 alive, 1 lover, 2 crewmate without a role, 3 has a modifier, 4 looks like somebody else.
    fn about(question: i32, p: PlayerControl) -> bool = false;
    /// "dot", "white"
    fn picture(name: &str) -> Sprite = Sprite::NULL;
    /// Takes the tasks of a player out of the total.
    fn subtract(all: GameData, of: NetworkedPlayerInfo) = ();
    // ---- the other way round: what a mod that builds on it tells the Collection
    /// A game mode runs in which nobody gets a role.
    fn no_roles() -> bool = false;
}

crate::shared_trait! {
    /// A role of another mod that is drafted, guessed and counted like those of the Collection (Halloween). `season::uc` hangs the same role into
    /// the Collection in C# as well.
    pub trait Guest in visitors {
        fn key(&self) -> &'static str;
        fn team(&self) -> Team;
        fn module(&self) -> u8;
        /// Its entry in the lists of The Other Roles, always the same one.
        fn info(&self) -> tor::RoleInfo;
        fn holder(&self) -> Option<PlayerControl>;
        /// Its chance is not 0.
        fn on(&self) -> bool;
        /// Stands in the grid of the Guesser.
        fn guess(&self) -> bool;
        /// Its number in the Role Draft, 0: not in there.
        fn draft(&self) -> u8;
        /// The entry with that number, always the same one.
        fn draft_info(&self) -> tor::RoleInfo;
        /// 0..10 for the draft, 0 when it cannot be had in this lobby.
        fn chance(&self) -> i32;
        /// A player chose it in the draft.
        fn take(&self, player: u8);
    }
}
pub fn add_guest(g: &'static dyn Guest) { visitors::add(g) }
pub fn guests() -> Vec<&'static dyn Guest> { visitors::all() }
pub fn has_guests() -> bool { visitors::any() }
crate::listeners! {
    fn needs() -> bool;
    fn losses(player: u8, cause: &str);
    fn deeds(d: Deed);
}
/// A thing of another mod is switched on for which everybody needs the Collection too.
pub fn add_need(on: fn() -> bool) { needs::add(on) }
pub fn needed_by_others() -> bool { needs::tell().into_iter().any(|on| on) || guests().into_iter().any(|g| g.on()) }
/// Host only: this player just lost his role, "Sidekick", "Eraser", "Mixer", "Shifter".
pub fn on_lost(f: fn(u8, &str)) { losses::add(f) }
/// Only for the Collection itself.
pub fn tell_lost(player: u8, cause: &str) { losses::tell(player, cause); }

crate::wire! { #[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum What {
    /// `on` carries the bomb now, `by` gave it to him.
    BombGiven,
    /// `on` hears the fuse.
    BombNoticed,
    /// Nobody carries it any more.
    BombGone,
    /// `by` looks like `on` from now on.
    Changed,
    /// `by` laid a body of the living `on`.
    BodyLaid,
    /// `by` brought `on` back.
    Raised,
} }
crate::wire! {
    /// Somebody has just used his role; told on every client. `by` can be null, `on` 255. `at`: where it is to be seen.
    #[derive(Clone, Copy)]
    pub struct Deed { pub role: &'static str, pub what: What, pub by: PlayerControl, pub on: u8, pub at: Vector2 }
}
pub fn on_deed(f: fn(Deed)) { deeds::add(f) }
/// Only for the Collection itself. An error of a listener stays with him.
pub fn tell(d: Deed) { deeds::tell(d); }

#[cfg(test)]
mod tests {
    use super::*;
    /// Without the Collection everything goes on as if nobody had one of its roles.
    #[test]
    fn nobody_answers() {
        assert!(!here() && holder("hunter").is_none() && roles_of(3).is_empty() && by_module(236).is_none() && beast().is_none());
        assert!(may_kill(PlayerControl::NULL, PlayerControl::NULL).is_none() && !may_avenge(3) && guessed(3).is_none() && !ask("Werewolf", "IsLocalWerewolf"));
    }
    #[test]
    fn everybody_hears_it() {
        static HEARD: MainCell<Cell<u32>> = MainCell::new(Cell::new(0));
        on_deed(|d| HEARD.set(HEARD.get() + d.on as u32));
        on_deed(|d| if d.what == What::Changed { HEARD.set(HEARD.get() + 100); });
        for what in [What::Raised, What::Changed] { tell(Deed { role: "copycat", what, by: PlayerControl::NULL, on: 4, at: Vector2::ZERO }); }
        assert_eq!(HEARD.get(), 108);
    }
}
