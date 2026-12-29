//! The shields of TOR - Forgotten Fixes, for all our mods. Without that mod nobody is protected.

crate::bridge! {
    /// Holds a shield against kills: first round, or the seconds after the start.
    fn protected(player: u8) -> bool = false;
    /// First round ever.
    fn newcomer(player: u8) -> bool = false;
    /// While this is on the shields do not hide anybody.
    fn set_friendly(on: bool) = ();
}
pub struct Shields { pub protected: fn(u8) -> bool, pub newcomer: fn(u8) -> bool, pub friendly: fn(bool) }
/// Only for Forgotten Fixes itself.
pub fn provide(s: Shields) { slot::protected.set(Some(s.protected)); slot::newcomer.set(Some(s.newcomer)); slot::set_friendly.set(Some(s.friendly)); }
/// Looks for a target for something that is no kill: the shields do not hide anybody meanwhile.
pub fn friendly<T>(f: impl FnOnce() -> T) -> T {
    struct Off;
    impl Drop for Off { fn drop(&mut self) { set_friendly(false) } }
    set_friendly(true);
    let _off = Off;
    f()
}
