//! Sabotages of the map, the same on every client.
use crate::prelude::*;
use il2::obj::Typed;

/// The system of the map, when the map has one of this kind.
pub fn system<T: Typed>(which: SystemTypes) -> Option<T> {
    let ship = ShipStatus::Instance().live()?;
    ship.Systems().iter().find(|s| s.0 == which).and_then(|s| s.1.cast::<T>().some())
}
/// The lights are sabotaged. Cheap enough for every frame.
pub fn lights_out() -> bool { system::<SwitchSystem>(SystemTypes::Electrical).is_some_and(|s| s.IsActive()) }
