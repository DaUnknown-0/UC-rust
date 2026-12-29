//! What is going on right now. Plain reads of game memory: cheap enough for every frame, no caching needed.
use game::*;
use il2::prelude::*;

pub fn client() -> Option<AmongUsClient> { AmongUsClient::Instance().live() }
/// Host of this game. False without a client.
pub fn am_host() -> bool { client().is_some_and(|c| c.HostId() == c.ClientId()) }
pub fn started() -> bool { client().is_some_and(|c| c.GameState() == InnerNetClient_GameStates::Started) }
pub fn free_play() -> bool { client().is_some_and(|c| c.NetworkMode() == NetworkModes::FreePlay) }
pub fn ship() -> bool { ShipStatus::Instance().alive() }
/// Round running and the map stands (also in freeplay).
pub fn in_round() -> bool { started() && ship() }
pub fn lobby() -> bool { LobbyBehaviour::Instance().alive() }
pub fn meeting() -> bool { MeetingHud::Instance().alive() }
pub fn exile() -> bool { ExileController::Instance().alive() }
pub fn meeting_or_exile() -> bool { meeting() || exile() }
/// The local player, None before there is one.
pub fn me() -> Option<PlayerControl> { PlayerControl::LocalPlayer().live() }
pub fn my_data() -> Option<NetworkedPlayerInfo> { me().and_then(data) }
pub fn i_am_dead() -> bool { my_data().is_some_and(|d| d.IsDead()) }
/// The HUD, None in the main menu. (`HudManager::Instance()` would create a phantom there.)
pub fn hud() -> Option<HudManager> { HudManager::InstanceRaw().live() }

/// `p.Data` without the detour over the player list when the player has it cached. None when missing or destroyed.
pub fn data(p: PlayerControl) -> Option<NetworkedPlayerInfo> { let p = p.live()?; p.CachedPlayerData().live().or_else(|| p.Data().live()) }
pub fn dead(p: PlayerControl) -> bool { data(p).is_some_and(|d| d.IsDead()) }
/// Everybody with a body in the game, destroyed ones left out. A copy: the list may change while you walk it.
pub fn players() -> Vec<PlayerControl> { PlayerControl::AllPlayerControls().iter().filter(|p| p.alive()).collect() }
pub fn player(id: u8) -> Option<PlayerControl> { PlayerControl::AllPlayerControls().iter().find(|p| p.alive() && p.PlayerId() == id) }
pub fn mine(p: impl Is<InnerNetObject>) -> bool { let p: InnerNetObject = p.up(); p.alive() && client().is_some_and(|c| c.ClientId() == p.OwnerId()) }
/// The colour of a player's costume.
pub fn color(p: PlayerControl) -> Color {
    let c = Palette::PlayerColors();
    data(p).and_then(|d| c.slice().get(d.DefaultOutfit().ColorId() as usize).copied()).map_or(Color::rgb(0.75, 0.78, 0.83), Color::from)
}
/// The Mushroom Mixup of The Fungle is on. (Faster than Helpers.MushroomSabotageActive, same answer.)
pub fn mushroom_mixup() -> bool { me().is_some_and(|p| p.myTasks().iter().any(|t| !t.is_null() && t.TaskType() == TaskTypes::MushroomMixupSabotage)) }
/// Autotest: all menus are shown one after another without a lobby.
pub fn gallery() -> bool { GALLERY.get() }
pub fn set_gallery(on: bool) { GALLERY.set(on) }
static GALLERY: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

/// The lobby with its start button. (`GameStartManager::Instance()` would create a phantom, and one that somebody else has created has no texts.)
pub fn lobby_screen() -> Option<GameStartManager> { GameStartManager::InstanceRaw().live().filter(|g| g.GameStartTextParent().alive()) }
pub fn in_lobby_screen() -> bool { gallery() || lobby_screen().is_some() }

static INTRO: MainCell<Held<IntroCutscene>> = MainCell::new(Held::new(IntroCutscene::NULL));
/// The round intro (team screen, Role Draft) is on screen.
pub fn intro() -> bool { intro_object().is_some() || hud().is_some_and(|h| h.IsIntroDisplayed()) }
/// Its object. `IntroCutscene.Instance` stays empty in online rounds, so it is noted when it begins.
pub fn intro_object() -> Option<IntroCutscene> { IntroCutscene::Instance().live().or(INTRO.get().live()) }
patch! { INTRO_BEGINS = IntroCutscene::M_CoBegin, (this: IntroCutscene) -> (result: Obj); prefix @FIRST { INTRO.set(this); Run } }

/// TOR's game mode and the game's own: no Hide N Seek, no Prop Hunt.
pub fn normal_tor_game() -> bool {
    let m = GameOptionsManager::Instance();
    if m.is_null() || m.CurrentGameOptions().is_null() || m.CurrentGameOptions().GameMode() != GameModes::Normal { return false; }
    let mode = tor::TORMapOptions::gameMode();
    mode != tor::CustomGamemodes::HideNSeek && mode != tor::CustomGamemodes::PropHunt
}
/// Can an eye with this light radius see the point (range and walls)?
pub fn can_see(eye: Vector2, radius: f32, target: Vector2) -> bool {
    (target - eye).magnitude() <= radius + 0.25 && !PhysicsHelpers::AnythingBetween(eye, target, Constants::ShadowMask(), false)
}

type Later = Box<dyn FnOnce()>;
static AFTER_AIRSHIP: MainCell<RefCell<Vec<(Gc<AirshipExileController>, f32, &'static str, Later)>>> = MainCell::new(RefCell::new(Vec::new()));
/// AirshipExileController.WrapUpAndSpawn is a coroutine: a postfix on it runs before its body. This runs `f` once the
/// controller is gone, the moment that a postfix on ExileController.WrapUp means on the other maps.
pub fn after_airship(c: AirshipExileController, name: &'static str, f: impl FnOnce() + 'static) { AFTER_AIRSHIP.borrow_mut().push((Gc::new(c), engine::unscaled_time() + 120.0, name, Box::new(f))) }
every_frame! { AIRSHIP @8; {
    if AFTER_AIRSHIP.borrow().is_empty() { return; }
    stay();
    let t = engine::unscaled_time();
    let due: Vec<_> = { let mut l = AFTER_AIRSHIP.borrow_mut(); let (due, wait) = std::mem::take(&mut *l).into_iter().partition(|e| !e.0.alive() || t >= e.1); *l = wait; due };
    for (_, _, name, f) in due { if let Err(e) = guard(std::panic::AssertUnwindSafe(f)) { error!("[AirshipWrapUp] deferred {name} failed: {e}"); } }
} }
patch! { AIRSHIP_END = AmongUsClient::M_OnGameEnd, (this: AmongUsClient, result: EndGameResult); prefix { AFTER_AIRSHIP.borrow_mut().clear(); Run } }
patch! { AIRSHIP_JOIN = AmongUsClient::M_OnGameJoined, (this: AmongUsClient, code: Str); postfix { AFTER_AIRSHIP.borrow_mut().clear(); } }
