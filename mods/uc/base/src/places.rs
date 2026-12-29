//! Rooms and bodies of the map that stands.
use crate::prelude::*;

/// The smallest room around the point, None in a hallway.
pub fn room_at(at: Vector2) -> Option<SystemTypes> {
    let mut best: Option<(f32, SystemTypes)> = None;
    for r in ShipStatus::Instance().live()?.AllRooms().iter().filter(|r| r.alive() && r.RoomId() != SystemTypes::Hallway) {
        let Some(area) = r.roomArea().live().filter(|a| a.OverlapPoint(at)) else { continue };
        let s = area.bounds().extents;
        if best.is_none_or(|b| s.x * s.y < b.0) { best = Some((s.x * s.y, r.RoomId())); }
    }
    best.map(|b| b.1)
}
/// In the language of the game.
pub fn room_name(room: SystemTypes) -> String { TranslationController::InstanceRaw().live().map(|t| t.GetString(room).to_string()).unwrap_or_else(|| format!("{room:?}")) }

pub fn bodies() -> Vec<DeadBody> { UObject::find_all::<DeadBody>(false).iter().filter(|b| b.alive()).collect() }
/// Nobody has reported it yet.
pub fn body_of(player: u8) -> Option<DeadBody> { bodies().into_iter().find(|b| b.ParentId() == player && !b.Reported()) }
pub fn remove_body(player: u8) { for b in bodies() { if b.ParentId() == player { UObject::Destroy(b.gameObject()); } } }

/// Nothing stands between the two points.
pub fn free_line(from: Vector2, to: Vector2) -> bool { !PhysicsHelpers::AnythingBetween(from, to, Constants::ShipAndObjectsMask(), false) }
