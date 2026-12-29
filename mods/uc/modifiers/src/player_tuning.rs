//! What a host tool can set for single players: speed, cooldowns, vents, tasks, side, look, a scene for the next kill, coming
//! back to life. Only the host sends it, and only while everybody has this mod. Other packages use `ports::tune` and its neighbours.
use uc_base::prelude::*;
use tor::{CustomButton, Helpers};
use il2::meta::{ClassRef, Field, Method};

const MODULE: u8 = 213;
const TUNE: u8 = 0;
const CLEAR: u8 = 1;
const TASKS: u8 = 2;
const SCRUB: u8 = 3;
const FACTION: u8 = 4;
const REVIVE: u8 = 5;
const KILL_FX: u8 = 6;
const LOOK: u8 = 7;
const EVERYBODY: u8 = 255;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tune { pub speed: f32, pub cooldown: f32, pub no_vent: bool, pub can_vent: bool }
static TUNES: MainCell<RefCell<BTreeMap<u8, Tune>>> = MainCell::new(RefCell::new(BTreeMap::new()));

fn of(player: u8) -> Option<Tune> { TUNES.borrow().get(&player).copied() }
fn any() -> bool { !TUNES.borrow().is_empty() }
fn clear() { TUNES.borrow_mut().clear() }
pub fn speed_of(player: u8) -> f32 { of(player).map_or(1.0, |t| t.speed.clamp(0.05, 10.0)) }
pub fn cooldown_of(player: u8) -> f32 { of(player).map_or(1.0, |t| t.cooldown.clamp(0.05, 20.0)) }
pub fn vent_banned(player: u8) -> bool { of(player).is_some_and(|t| t.no_vent) }
pub fn vent_granted(player: u8) -> bool { of(player).is_some_and(|t| t.can_vent && !t.no_vent) }
/// "speed x1.5, cooldown x0.5, no vents", for the list of a host tool.
pub fn describe(player: u8) -> String { of(player).map(describe_tune).unwrap_or_default() }
fn describe_tune(t: Tune) -> String {
    let n = |v: f32| (v * 100.0).round() / 100.0;
    format!("speed x{}, cooldown x{}{}", n(t.speed), n(t.cooldown), if t.no_vent { ", no vents" } else if t.can_vent { ", may vent" } else { "" })
}

uc_base::provide! {
    tuned_speed = speed_of;
    tuned_cooldown = cooldown_of;
    vent_banned = vent_banned;
    vent_granted = vent_granted;
    tune = send_tune;
    untune = send_clear;
    give_tasks = send_tasks;
    revive = revive;
    set_faction = set_faction;
    scrub_tor_roles = scrub;
}
on_load! {
    rpc::register(MODULE, receive);
    round::on_reset("PlayerTuning", clear);
    speed::add(any, |p| speed_of(p.PlayerId()));
}

// ---- sending: host only

fn send(what: u8, write: impl FnOnce(MessageWriter)) -> bool {
    if !now::am_host() { rlog!("[PlayerTuning] {what} not sent: not host."); return false; }
    if !everyone_has_mod() { rlog!("[PlayerTuning] {what} not sent: not everyone runs this build."); return false; }
    rpc::send(MODULE, |w| { w.Write_Byte(what); write(w) });
    true
}
pub fn send_tune(player: u8, speed: f32, cooldown: f32, no_vent: bool, can_vent: bool) -> bool {
    let sent = send(TUNE, |w| { w.Write_Byte(player); w.Write_Single(speed); w.Write_Single(cooldown); w.Write(no_vent); w.Write(can_vent); });
    if sent { TUNES.borrow_mut().insert(player, Tune { speed, cooldown, no_vent, can_vent }); }
    sent
}
/// 255: everybody.
pub fn send_clear(player: u8) -> bool { let sent = send(CLEAR, |w| w.Write_Byte(player)); if sent { forget(player); } sent }
pub fn send_tasks(player: u8, ids: &[u8]) -> bool {
    let Some(d) = now::player(player).and_then(now::data) else { return false };
    if !send(TASKS, |w| { w.Write_Byte(player); w.Write_Byte(ids.len() as u8); for i in ids { w.Write_Byte(*i); } }) { return false; }
    tasks_replaced(player);
    tasks::assign(d, ids);
    tasks::recount();
    rlog!("[PlayerTuning] tasks of {} replaced ({} tasks).", people::name(d.Object()), ids.len());
    true
}
pub fn send_scrub(player: u8) -> bool { let sent = send(SCRUB, |w| w.Write_Byte(player)); if sent { scrub(player); } sent }
pub fn send_faction(player: u8, impostor: bool) -> bool { let sent = send(FACTION, |w| { w.Write_Byte(player); w.Write(impostor); }); if sent { set_faction(player, impostor); } sent }
pub fn send_revive(player: u8) -> bool { let sent = send(REVIVE, |w| w.Write_Byte(player)); if sent { revive(player); } sent }
/// `scene` as in `ports::Scene`, 0 for none.
pub fn send_kill_fx(victim: u8, scene: u8) -> bool { let sent = send(KILL_FX, |w| { w.Write_Byte(victim); w.Write_Byte(scene); }); if sent { kill_fx(victim, scene); } sent }
/// `part`: 0 hat, 1 skin, 2 visor, 3 pet.
pub fn send_look(player: u8, part: u8, id: &str) -> bool { let sent = part <= 3 && send(LOOK, |w| { w.Write_Byte(player); w.Write_Byte(part); w.Write_String(id); }); if sent { set_look(player, part, id); } sent }

fn receive(r: MessageReader, sender: PlayerControl) {
    let what = r.ReadByte();
    if !net::require_host(sender, &format!("PlayerTuning.{what}")) { return; }
    let player = r.ReadByte();
    match what {
        TUNE => { let t = Tune { speed: r.ReadSingle(), cooldown: r.ReadSingle(), no_vent: r.ReadBoolean(), can_vent: r.ReadBoolean() }; TUNES.borrow_mut().insert(player, t); }
        CLEAR => forget(player),
        TASKS => tasks_replaced(player),
        SCRUB => scrub(player),
        FACTION => set_faction(player, r.ReadBoolean()),
        REVIVE => revive(player),
        KILL_FX => kill_fx(player, r.ReadByte()),
        LOOK => { let part = r.ReadByte(); set_look(player, part, &r.ReadString().to_string()); }
        _ => {}
    }
}

// ---- what happens on every client

fn forget(player: u8) { if player == EVERYBODY { clear(); } else { TUNES.borrow_mut().remove(&player); } }
/// The list itself comes from the game right after this.
fn tasks_replaced(player: u8) {
    if let Some(me) = now::me().filter(|p| p.PlayerId() == player) { Helpers::clearAllTasks(me); }
    tasks::recount();
}
pub fn set_faction(player: u8, impostor: bool) {
    let Some(p) = now::player(player).filter(|p| now::data(*p).is_some()) else { return };
    SIDES.borrow_mut().insert(player, impostor);
    RoleManager::Instance().SetRole(p, if impostor { RoleTypes::Impostor } else { RoleTypes::Crewmate });
    rlog!("[PlayerTuning] side of {} -> {}.", people::name(p), if impostor { "Impostor" } else { "Crewmate" });
}
// A change of side at the start of a round reaches the guests while the game's own deal still waits there for the GameManager
// (PlayerControl.CoSetRole). Its late step turned the change back: the guest played on for the side he had been dealt.
static SIDES: MainCell<RefCell<BTreeMap<u8, bool>>> = MainCell::new(RefCell::new(BTreeMap::new()));
static C_DEAL: ClassRef = ClassRef::nested(&C_PlayerControl, "<CoSetRole>d__154\0");
static M_DEAL: Method = Method::named(&C_DEAL, "MoveNext\0", 0);
static F_PLAYER: Field = Field::new(&C_DEAL, "<>4__this\0");
static F_ROLE: Field = Field::new(&C_DEAL, "role\0");
static F_OVERRIDE: Field = Field::new(&C_DEAL, "canOverride\0"); // set for a change in the round (ghosts, werewolf), not for the deal
patch! { DEAL = &M_DEAL, (this: Obj) -> (more: bool); while { !SIDES.borrow().is_empty() } prefix {
    if il2::obj::read::<bool>(this.0, F_OVERRIDE.offset(), "deal.canOverride") { return Run; }
    let p: PlayerControl = il2::obj::read(this.0, F_PLAYER.offset(), "deal.player");
    let role: RoleTypes = il2::obj::read(this.0, F_ROLE.offset(), "deal.role");
    let Some(side) = p.live().and_then(|p| SIDES.borrow().get(&p.PlayerId()).copied()) else { return Run };
    let wanted = if side { RoleTypes::Impostor } else { RoleTypes::Crewmate };
    if (role == RoleTypes::Impostor || role == RoleTypes::Crewmate) && role != wanted { il2::obj::write(this.0, F_ROLE.offset(), wanted, "deal.role"); }
    Run
} }
patch! { DEAL_OVER = LobbyBehaviour::M_Start, (this: LobbyBehaviour); while { !SIDES.borrow().is_empty() } postfix { SIDES.borrow_mut().clear(); } }

pub fn revive(player: u8) {
    let Some(p) = now::player(player) else { return };
    let Some(d) = now::data(p).filter(|d| d.IsDead() && !d.Disconnected()) else { return };
    if now::meeting_or_exile() { return rlog!("[PlayerTuning] revive of {} ignored: a meeting is running.", people::name(p)); }
    let impostor = d.Role().live().is_some_and(|r| r.IsImpostor());
    p.Revive();
    RoleManager::Instance().SetRole(p, if impostor { RoleTypes::Impostor } else { RoleTypes::Crewmate });
    places::remove_body(player);
    tasks::recount();
    ports::forget_death(player);
    rlog!("[PlayerTuning] {} is back.", people::name(p));
}
fn kill_fx(victim: u8, scene: u8) {
    // the numbers of the scenes are their order
    let Some(s) = SCENES.get(scene as usize).copied().filter(|s| *s != Scene::None) else { return };
    ports::scene_for(victim, s, 5.0, -1);
}
use ports::Scene;
pub const SCENES: [Scene; 24] = [
    Scene::None, Scene::Tesla, Scene::SaboteurTask, Scene::Poisoner, Scene::Shade, Scene::ManiacBomb, Scene::WerewolfMaul, Scene::SilverBolt, Scene::Pelican, Scene::SheriffShot, Scene::SheriffMisfire, Scene::VampireKill,
    Scene::WarlockKill, Scene::WitchKill, Scene::NinjaDash, Scene::BomberBomb, Scene::GuesserShot, Scene::ThiefSteal, Scene::ThiefFail, Scene::JackalClaw, Scene::BountyHit, Scene::VampireBiteDeath, Scene::WarlockCurse, Scene::WitchSpellDeath,
];
fn set_look(player: u8, part: u8, id: &str) {
    const NOTHING: [&str; 4] = ["hat_NoHat", "skin_None", "visor_EmptyVisor", "pet_EmptyPet"];
    let Some(p) = now::player(player) else { return };
    let (Some(d), Some(nothing)) = (now::data(p), NOTHING.get(part as usize)) else { return };
    let id = if id.is_empty() || id == "none" { nothing } else { id };
    let o = d.DefaultOutfit();
    match part { 0 => o.set_HatId(id), 1 => o.set_SkinId(id), 2 => o.set_VisorId(id), _ => o.set_PetId(id) }
    // whoever looks like somebody else keeps that until it is over
    let foreign = p.same(tor::Morphling::morphling()) && tor::Morphling::morphTimer() > 0.0 || tor::Camouflager::camouflageTimer() > 0.0 || now::mushroom_mixup() || ports::copycat_look(p) || ports::disguised(p);
    if foreign { return; }
    let color = o.ColorId();
    if now::ship() { return Helpers::setLook(p, d.PlayerName(), color, o.HatId(), o.VisorId(), o.SkinId(), o.PetId(), true); }
    match part { 0 => p.RawSetHat(id, color), 1 => p.RawSetSkin(id, color), 2 => p.RawSetVisor(id, color), _ => p.RawSetPet(id, color) }
}

/// Takes every role of The Other Roles from the player, on this client. Modifiers and "former" marks of other players stay.
pub fn scrub(player: u8) {
    if now::player(player).is_none() { return; }
    let mut names = Vec::new();
    macro_rules! each { ($($t:ident $get:ident $set:ident),* $(,)?) => { $( { let p = tor::$t::$get(); if p.alive() && p.PlayerId() == player { tor::$t::$set(PlayerControl::NULL); names.push(stringify!($get)); } } )* } }
    each! {
        Arsonist arsonist set_arsonist, Bomber bomber set_bomber, BountyHunter bountyHunter set_bountyHunter, Camouflager camouflager set_camouflager, Cleaner cleaner set_cleaner, Eraser eraser set_eraser,
        Guesser evilGuesser set_evilGuesser, Guesser niceGuesser set_niceGuesser, Hacker hacker set_hacker, Jackal jackal set_jackal, Lawyer lawyer set_lawyer, Medic medic set_medic, Medium medium set_medium,
        Morphling morphling set_morphling, Ninja ninja set_ninja, Pursuer pursuer set_pursuer, SecurityGuard securityGuard set_securityGuard, Seer seer set_seer, Sidekick sidekick set_sidekick, Snitch snitch set_snitch,
        Spy spy set_spy, Swapper swapper set_swapper, TheOtherRoles_Deputy deputy set_deputy, TheOtherRoles_Detective detective set_detective, TheOtherRoles_Engineer engineer set_engineer,
        TheOtherRoles_Godfather godfather set_godfather, TheOtherRoles_Janitor janitor set_janitor, TheOtherRoles_Jester jester set_jester, TheOtherRoles_Lighter lighter set_lighter, TheOtherRoles_Mafioso mafioso set_mafioso,
        TheOtherRoles_Mayor mayor set_mayor, TheOtherRoles_Portalmaker portalmaker set_portalmaker, TheOtherRoles_Sheriff formerSheriff set_formerSheriff, TheOtherRoles_Sheriff sheriff set_sheriff,
        Thief formerThief set_formerThief, Thief thief set_thief, TimeMaster timeMaster set_timeMaster, Tracker tracker set_tracker, Trapper trapper set_trapper, Trickster trickster set_trickster, Vampire vampire set_vampire,
        Vulture vulture set_vulture, Warlock warlock set_warlock, Witch witch set_witch, Yoyo yoyo set_yoyo,
    }
    if !names.is_empty() { rlog!("[PlayerTuning] player {player} lost what was left of {}.", names.join(", ")); }
}

// ---- lists for the menu of a host tool

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Length { Common, Short, Long }
/// Number of the task on this map, its kind and room. Empty outside a round.
pub fn catalog() -> Vec<(u8, Length, TaskTypes, SystemTypes)> {
    let Some(ship) = ShipStatus::Instance().live() else { return Vec::new() };
    [(ship.CommonTasks(), Length::Common), (ship.ShortTasks(), Length::Short), (ship.LongTasks(), Length::Long)].into_iter().filter(|(l, _)| !l.is_null())
        .flat_map(|(l, kind)| l.iter().filter(|t| t.alive()).map(move |t| (t.Index() as u8, kind, t.TaskType(), t.StartAt())).collect::<Vec<_>>()).collect()
}
/// A random list with this many of each kind.
pub fn random_tasks(common: usize, short: usize, long: usize) -> Vec<u8> {
    let all = catalog();
    let mut out = Vec::new();
    for (kind, want) in [(Length::Common, common), (Length::Short, short), (Length::Long, long)] {
        let mut pool: Vec<u8> = all.iter().filter(|t| t.1 == kind).map(|t| t.0).collect();
        for _ in 0..want.min(pool.len()) { out.push(pool.remove(round::random(pool.len()))); }
    }
    out
}
/// "3/7"
pub fn task_summary(player: u8) -> String {
    let Some(l) = now::player(player).and_then(now::data).map(|d| d.Tasks()).filter(|l| !l.is_null()) else { return String::new() };
    format!("{}/{}", l.iter().filter(|t| !t.is_null() && t.Complete()).count(), l.len())
}
/// Number and name of everything that can be worn. `part` as in `send_look`.
pub fn look_catalog(part: u8) -> Vec<(String, String)> {
    let Some(m) = HatManager::Instance().live() else { return Vec::new() };
    let l: Vec<CosmeticData> = match part {
        0 => m.allHats().iter().map(|c| c.up()).collect(),
        1 => m.allSkins().iter().map(|c| c.up()).collect(),
        2 => m.allVisors().iter().map(|c| c.cast()).collect(),
        3 => m.allPets().iter().map(|c| c.up()).collect(),
        _ => Vec::new(),
    };
    l.into_iter().filter(|c| c.alive()).map(|c| { let id = c.ProductId().to_string(); let name = guard(|| c.GetItemName().to_string()).ok().filter(|n| !n.trim().is_empty()); (id.clone(), name.unwrap_or(id)) }).collect()
}

use uc_base::facade::{arg, flag, list, yes};
uc_base::answers! {
    "tune" => |a| yes(send_tune(arg(a, 0), arg(a, 1), arg(a, 2), flag(a, 3), flag(a, 4)));
    "untune" => |a| yes(send_clear(arg(a, 0)));
    "tasks" => |a| yes(send_tasks(arg(a, 0), &list::<u8>(a, 1)));
    "scrub" => |a| yes(send_scrub(arg(a, 0)));
    "faction" => |a| yes(send_faction(arg(a, 0), flag(a, 1)));
    "revive" => |a| yes(send_revive(arg(a, 0)));
    "killfx" => |a| yes(send_kill_fx(arg(a, 0), arg(a, 1)));
    "look" => |a| yes(send_look(arg(a, 0), arg(a, 1), a.get(2).unwrap_or(&"")));
    "tuned" => |a| describe(arg(a, 0));
    "tasksdone" => |a| task_summary(arg(a, 0));
    "taskcatalog" => |_| catalog().into_iter().map(|(i, kind, task, room)| format!("{i}|{}|{task:?}|{room:?}", kind as u8)).collect::<Vec<_>>().join("\n");
    "randomtasks" => |a| random_tasks(arg(a, 0), arg(a, 1), arg(a, 2)).iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    "killfxnames" => |_| SCENES.map(|s| format!("{s:?}")).join("\n");
    "looks" => |a| look_catalog(arg(a, 0)).into_iter().map(|(id, name)| format!("{id}|{}", name.replace('\n', " "))).collect::<Vec<_>>().join("\n");
}

// ---- cooldowns: what has passed since the last frame counts more or less

fn my_rate() -> f32 { if any() { now::me().map_or(1.0, |p| cooldown_of(p.PlayerId())) } else { 1.0 } }
fn slower(before: f32, after: f32, rate: f32) -> Option<f32> { (before > after).then(|| before - (before - after) / rate) }
#[repr(C)]
#[derive(Clone, Copy)]
struct Clock { timer: f32, effect: u32, runs: u32 }
fn clocks() -> Vec<Clock> {
    static ROWS: il2::host::Rows<Clock> = il2::host::Rows::new("rows|TheOtherRoles.Objects.CustomButton|buttons|Timer,HasEffect,isEffectActive");
    let mut l = Vec::new();
    ROWS.each(|r| l.push(*r));
    l
}
patch_tor! { BUTTONS = CustomButton::M_HudUpdate, (); while { (my_rate() - 1.0).abs() >= 1e-4 } state (before: Vec<Clock>);
    prefix @FIRST { before = clocks(); Run }
    postfix @LAST {
        let now = clocks();
        // a button left the list in this very frame
        if now.len() != before.len() { return; }
        let changed: Vec<(usize, f32)> = before.iter().zip(&now).enumerate().filter(|(_, (_, n))| n.effect == 0 || n.runs == 0).filter_map(|(i, (b, n))| slower(b.timer, n.timer, my_rate()).map(|t| (i, t))).collect();
        if changed.is_empty() { return; }
        let all = CustomButton::buttons().to_vec();
        for (i, t) in changed { if let Some(b) = all.get(i) { b.set_Timer(t); } }
    }
}
patch! { KILL_TIMER = PlayerControl::M_FixedUpdate, (this: PlayerControl); while { any() } state (before: f32);
    prefix @LOW { before = this.killTimer(); Run }
    postfix @LOW {
        if !now::mine(this) { return; }
        let rate = cooldown_of(this.PlayerId());
        if (rate - 1.0).abs() < 1e-4 { return; }
        if let Some(t) = slower(before, this.killTimer(), rate) { this.set_killTimer(t.max(0.0)); }
    }
}

// ---- vents

patch_tor! { MAY_VENT = Helpers::M_roleCanUseVents, (player: PlayerControl) -> (may: bool); while { any() } postfix {
    // who sits in one can always get out
    if !player.alive() || player.inVent() { return; }
    let id = player.PlayerId();
    if vent_banned(id) { may = false; } else if vent_granted(id) { may = true; }
} }
patch! { CAN_USE = Vent::M_CanUse, (this: Vent, who: NetworkedPlayerInfo, can: *mut bool, could: *mut bool) -> (distance: f32); while { any() } postfix {
    if who.is_null() || !vent_banned(who.PlayerId()) || who.Object().live().is_some_and(|p| p.inVent()) { return; }
    unsafe { *can = false; *could = false; }
    distance = f32::MAX;
} }
patch! { ENTER = PlayerPhysics::M_RpcEnterVent, (this: PlayerPhysics, id: i32); while { any() } prefix {
    if this.myPlayer().live().is_some_and(|p| !p.inVent() && vent_banned(p.PlayerId())) { Skip } else { Run }
} }
patch! { HUD = HudManager::M_Update, (this: HudManager); while { any() } postfix @LOW {
    let (Some(me), Some(vent)) = (now::me(), this.ImpostorVentButton().live()) else { return };
    let id = me.PlayerId();
    if vent_banned(id) { if !me.inVent() && vent.isActiveAndEnabled() { vent.Hide(); } }
    else if vent_granted(id) && vent.isActiveAndEnabled() { place(this, vent); }
} }
/// The vent button of the game stands where a crewmate has other buttons: it moves to the first free place.
fn place(hud: HudManager, vent: VentButton) {
    use buttons::Grid;
    if now::my_data().is_none_or(|d| d.Role().live().is_some_and(|r| r.IsImpostor())) { return; }
    let Some(anchor) = hud.UseButton().live() else { return };
    let taken: Vec<Vector3> = CustomButton::buttons().to_vec().iter().filter(|b| !b.is_null() && !b.mirror() && engine::active_self(b.actionButtonGameObject())).map(|b| b.PositionOffset()).collect();
    let places = [Grid::lowerRowRight, Grid::lowerRowCenter, Grid::lowerRowLeft, Grid::upperRowLeft, Grid::upperRowCenter, Grid::upperRowFarLeft, Grid::upperRowRight, Grid::highRowRight].map(|f| f());
    let to = places.into_iter().find(|p| !taken.iter().any(|t| (t.x - p.x).abs() < 0.25 && (t.y - p.y).abs() < 0.25)).unwrap_or_else(|| Grid::highRowRight() + v3(0.0, 0.6, 0.0));
    let at = anchor.transform().position();
    vent.transform().set_position(v3(at.x + to.x, at.y + to.y, at.z - 1.0));
}

il2::on_test! {
    // tune <player> <speed> <cooldown> <no vents 0|1> <may vent 0|1>, untune <player|255>
    "tune" => |a| { let n = |i: usize| a.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0); let id = n(0) as u8; let sent = send_tune(id, n(1), n(2), n(3) > 0.0, n(4) > 0.0); format!("{sent} {}", describe(id)) };
    "untune" => |a| { format!("{} {} left", send_clear(a.first().and_then(|x| x.parse().ok()).unwrap_or(255)), TUNES.borrow().len()) };
    // tasks <player> <common> <short> <long>: a new random list
    "tasks" => |a| { let n = |i: usize| a.get(i).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0); let id = n(0) as u8; let l = random_tasks(n(1), n(2), n(3)); format!("{} {:?} of {} -> {}", send_tasks(id, &l), l, catalog().len(), task_summary(id)) };
    "revive" => |a| { let id = a.first().and_then(|x| x.parse().ok()).unwrap_or(0); format!("{} dead {}", send_revive(id), now::player(id).is_some_and(now::dead)) };
    "faction" => |a| { let id = a.first().and_then(|x| x.parse().ok()).unwrap_or(0); format!("{} impostor {}", send_faction(id, a.get(1) == Some(&"1")), now::player(id).is_some_and(role::is_impostor)) };
    "scrub" => |a| { let id = a.first().and_then(|x| x.parse().ok()).unwrap_or(0); format!("{} now {:?}", send_scrub(id), now::player(id).and_then(role::main_of).map(|i| i.name().to_string())) };
    // look <player> <0 hat, 1 skin, 2 visor, 3 pet> <id>
    "look" => |a| { let id = a.first().and_then(|x| x.parse().ok()).unwrap_or(0); let part = a.get(1).and_then(|x| x.parse().ok()).unwrap_or(0); let l = look_catalog(part); format!("{} of {} e.g. {:?}", send_look(id, part, a.get(2).copied().unwrap_or("")), l.len(), l.get(3)) };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cooldowns_run_at_another_rate() {
        assert_eq!(slower(10.0, 9.0, 2.0), Some(9.5));
        assert_eq!(slower(10.0, 9.5, 0.5), Some(9.0));
        assert_eq!(slower(0.0, 30.0, 2.0), None, "a fresh cooldown stays whole");
    }
    #[test]
    fn a_tune_in_words() {
        assert_eq!(describe_tune(Tune { speed: 1.5, cooldown: 0.333, no_vent: true, can_vent: true }), "speed x1.5, cooldown x0.33, no vents");
        assert_eq!(describe_tune(Tune { speed: 1.0, cooldown: 2.0, no_vent: false, can_vent: true }), "speed x1, cooldown x2, may vent");
    }
    #[test]
    fn scenes_have_the_numbers_of_the_message() { for (i, s) in SCENES.iter().enumerate() { assert_eq!(*s as usize, i); } }
}
