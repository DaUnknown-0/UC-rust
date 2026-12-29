//! The Poltergeist: whoever dies first may rise as one. He stays on his team and spends energy as a ghost: he slams doors, lays a hex on the living,
//! holds one side of the reactor, or walks as the image of somebody for a while (`manifest`).
mod effects;
mod manifest;
use uc_base::prelude::*;
use tor::{Helpers, Spy};

pub static POLTERGEIST: Role = Role::new(Def {
    key: "poltergeist", module: 208, color: VIOLET, guess: Guess::Never, transfer: Transfer::OnlyTaken, in_pool: false, own_reveal: true, pick: Some(|| S.armed.set(true)),
    crew_tasks: || KEEPS_TASKS.bool() || impostor(), on_set: chosen, on_reset: || { S.armed.set(false); S.risen.set(false); clear(); S.energy.set(0.0); S.mode.set(SPEED); }, on_message: receive,
    // on top of the role he had
    on_info: Some(|p, _, l| if POLTERGEIST.is(p) && !l.contains(POLTERGEIST.info()) { l.insert(0, POLTERGEIST.info()); }), ..Def::CREW
});
const VIOLET: Color = Color::rgb(0.62, 0.42, 1.0);
static EXILE: Opt = Opt::new();
static MOST: Opt = Opt::new();
static GAIN: Opt = Opt::new();
static START: Opt = Opt::new();
static MANIFEST_COST: Opt = Opt::new();
static MANIFEST_TIME: Opt = Opt::new();
static MANIFEST_VENTS: Opt = Opt::new();
static REFUND: Opt = Opt::new();
static DOOR_COST: Opt = Opt::new();
static DOOR_TIME: Opt = Opt::new();
static HAND_COST: Opt = Opt::new();
static HEX_COST: Opt = Opt::new();
static HEX_TIME: Opt = Opt::new();
static MAY_SPEED: Opt = Opt::new();
static MAY_BLIND: Opt = Opt::new();
static MAY_SIGHT: Opt = Opt::new();
static KEEPS_TASKS: Opt = Opt::new();

const HAUNT: u8 = 1;
const HEX: u8 = 2;
const HOLD: u8 = 3;
const LET_GO: u8 = 4;
/// What a hex does.
const SPEED: u8 = 0;
const BLIND: u8 = 1;
const SIGHT: u8 = 2;

static DOOR_ICON: Icon = Icon::new(asset!("poltergeist_door.png"), 115.0);
static HEX_ICON: Icon = Icon::new(asset!("poltergeist_hex.png"), 115.0);
static HAND_ICON: Icon = Icon::new(asset!("poltergeist_hand.png"), 115.0);
static DOOR_LOOP: Frames = art::frames("anim.poltergeist_door_f", 115.0);
static HEX_LOOP: Frames = art::frames("anim.poltergeist_hex_f", 115.0);
static HAND_LOOP: Frames = art::frames("anim.poltergeist_hand_f", 115.0);
static SLAM: Cue = Cue::new("poltergeist_door", asset!("poltergeist_door.ogg"));
static HEXED: Cue = Cue::new("poltergeist_hex", asset!("poltergeist_hex.ogg"));
static HEX_OVER: Cue = Cue::new("poltergeist_hexend", asset!("poltergeist_hexend.ogg"));
static GRASP: Cue = Cue::new("poltergeist_hand", asset!("poltergeist_hand.ogg"));
static RELEASE: Cue = Cue::new("poltergeist_handstop", asset!("poltergeist_handstop.ogg"));
fn sound(c: &'static Cue, at: Vector2, volume: f32) { c.play_from(at, volume, 2.0, 9.0); }

const GHOST: Spec = Spec { meeting_ends: Some(|| ()), cooldown: || 1.0, first: || 0.0, ..Spec::NONE };
static DOOR_BUTTON: Button = Button::new(Spec {
    click: || {
        let Some(d) = near_door().filter(|_| pay(DOOR_COST.num())) else { return };
        let (id, time) = (d.Id(), DOOR_TIME.num());
        POLTERGEIST.send(HAUNT, |w| { w.Write_Int32(id); w.Write_Single(time); });
        haunt(id, time);
    },
    shown: haunting, usable: || S.energy.get() >= DOOR_COST.num() && near_door().is_some(),
    icon: Some(&DOOR_ICON), frames: Some(&DOOR_LOOP), at: Grid::lowerRowLeft, key: KeyCode::F, text: "uc.ui.poltergeist.button_door", ..GHOST
});
static HEX_BUTTON: Button = Button::new(Spec {
    click: || {
        let Some(mode) = mode() else { return };
        S.mode.set(mode);
        let Some(t) = near_player(3.0, mode).filter(|_| pay(HEX_COST.num())) else { return };
        let (id, time) = (t.PlayerId(), HEX_TIME.num());
        POLTERGEIST.send(HEX, |w| { w.Write_Byte(id); w.Write_Byte(mode); w.Write_Single(time); });
        hex(id, mode, time);
    },
    shown: || haunting() && mode().is_some(), usable: || S.energy.get() >= HEX_COST.num() && mode().is_some_and(|m| near_player(3.0, m).is_some()),
    icon: Some(&HEX_ICON), frames: Some(&HEX_LOOP), at: Grid::lowerRowCenter, key: KeyCode::G, text: "uc.ui.poltergeist.button_hex", ..GHOST
});
static HAND_BUTTON: Button = Button::new(Spec {
    click: || if S.hand.get() { let_go(true); } else if let Some((room, _)) = reactor().filter(|_| S.energy.get() >= HAND_COST.num()) {
        if let Some(s) = ShipStatus::Instance().live() { s.RpcUpdateSystem(room, ADD_HAND); }
        POLTERGEIST.send(HOLD, |_| ());
        hold();
    },
    shown: || haunting() || POLTERGEIST.mine() && S.hand.get(), usable: || S.hand.get() || S.energy.get() >= HAND_COST.num() && reactor().is_some(),
    icon: Some(&HAND_ICON), frames: Some(&HAND_LOOP), at: Grid::lowerRowRight, key: KeyCode::H, text: "uc.ui.poltergeist.button_hand", ..GHOST
});

/// `armed`: this round the first death makes one (host). `hexes`: whom, what, until when. `doors`: those that nobody opens by himself, until when.
struct State { armed: Cell<bool>, risen: Cell<bool>, energy: Cell<f32>, mode: Cell<u8>, hand: Cell<bool>, hexes: RefCell<BTreeMap<u8, (u8, f32)>>, doors: RefCell<Vec<(i32, f32)>>, last: Cell<f32> }
static S: MainCell<State> = MainCell::new(State {
    armed: Cell::new(false), risen: Cell::new(false), energy: Cell::new(0.0), mode: Cell::new(SPEED), hand: Cell::new(false), hexes: RefCell::new(BTreeMap::new()), doors: RefCell::new(Vec::new()), last: Cell::new(0.0),
});

pub fn create_options() {
    let (k, b) = (Kind::Neutral, || POLTERGEIST.below());
    // among the neutral roles in the settings, although he belongs to a team
    POLTERGEIST.register();
    POLTERGEIST.rate.choice_list(1560, k, "Poltergeist", &tor::CustomOptionHolder::rates(), With { header: true, ..With::NONE });
    POLTERGEIST.min.number(1561, k, "Poltergeist Minimum Players To Spawn", 6.0, 4.0, 15.0, 1.0, b());
    EXILE.on_off(1562, k, "Exile Counts As First Death", false, b());
    MOST.number(1563, k, "Poltergeist Energy Maximum", 100.0, 50.0, 200.0, 10.0, b());
    GAIN.number(1564, k, "Energy Regeneration Per Second", 3.0, 1.0, 10.0, 0.5, b());
    START.number(1565, k, "Starting Energy (%)", 50.0, 0.0, 100.0, 10.0, b());
    MANIFEST_COST.number(1566, k, "Manifest Energy Cost", 60.0, 20.0, 150.0, 5.0, b());
    MANIFEST_TIME.number(1567, k, "Manifest Duration", 12.0, 5.0, 30.0, 1.0, b());
    MANIFEST_VENTS.on_off(1568, k, "Manifested Poltergeist Can Vent", true, b());
    REFUND.choice(1569, k, "Killing A Manifest Refunds Kill Cooldown", &["No Refund", "Half Refund", "Full Refund"], b());
    DOOR_COST.number(1570, k, "Door Haunt Energy Cost", 20.0, 5.0, 60.0, 5.0, b());
    DOOR_TIME.number(1571, k, "Door Haunt Duration", 8.0, 3.0, 20.0, 1.0, b());
    HAND_COST.number(1572, k, "Ghost Hand Energy Drain Per Second", 5.0, 1.0, 15.0, 1.0, b());
    HEX_COST.number(1573, k, "Hex Energy Cost", 35.0, 10.0, 80.0, 5.0, b());
    HEX_TIME.number(1574, k, "Hex Duration", 10.0, 5.0, 30.0, 1.0, b());
    MAY_SPEED.on_off(1575, k, "Hex: Speed Boost Allowed", true, b());
    MAY_BLIND.on_off(1576, k, "Hex: Blindness Allowed", true, b());
    MAY_SIGHT.on_off(1577, k, "Hex: Night Vision Allowed", true, b());
    KEEPS_TASKS.on_off(1578, k, "Poltergeist Keeps Its Tasks", false, b());
    for button in [&DOOR_BUTTON, &HEX_BUTTON, &HAND_BUTTON, &manifest::BUTTON] { button.open(); }
    speed::add(cursed, |p| if hexed(p.PlayerId()) == Some(SPEED) && !now::meeting_or_exile() { 1.4 } else { 1.0 });
    vision::add(cursed, vision::Stage::Full(|p, _| hexed(p.PlayerId()) == Some(SIGHT)));
    vision::add(cursed, vision::Stage::Dimmed(|p, _| if hexed(p.PlayerId()) == Some(BLIND) { 0.35 } else { 1.0 }));
    round::after_exile("Poltergeist", |p| if let Some(p) = p.filter(|_| EXILE.bool()) { first_death(p); });
}
uc_base::provide! { show_poof = effects::poof; show_hex = effects::hex; show_manifest = effects::reveal; }
uc_base::provide! { poltergeist_revived = revived; }

fn cursed() -> bool { !S.hexes.borrow().is_empty() }
fn hexed(id: u8) -> Option<u8> { S.hexes.borrow().get(&id).filter(|h| engine::time() < h.1).map(|h| h.0) }
fn impostor() -> bool { POLTERGEIST.holder().is_some_and(role::is_impostor) }
fn my_ghost() -> bool { POLTERGEIST.mine() && now::i_am_dead() && !manifest::on() && !ports::hunt() }
fn haunting() -> bool { my_ghost() && !now::meeting_or_exile() }
fn keys_free() -> bool { !now::hud().and_then(|h| h.Chat().live()).is_some_and(|c| c.IsOpenOrOpening()) && !ports::typing() && !common::modal::any_open() }
fn pay(cost: f32) -> bool { let e = S.energy.get(); if e >= cost { S.energy.set(e - cost); } e >= cost }

fn clear() {
    manifest::end_now();
    effects::clear();
    S.hexes.borrow_mut().clear();
    S.doors.borrow_mut().clear();
    S.hand.set(false);
}
fn chosen(p: Option<PlayerControl>, _: &[u8]) {
    clear();
    if p.is_none() { return; }
    // also when a host tool gave it to him: the first death makes no second one
    S.risen.set(true);
    S.energy.set(MOST.num() * START.num() / 100.0);
    if !POLTERGEIST.mine() { return; }
    Helpers::showFlash(VIOLET, 2.5, tr("uc.ui.poltergeist.rise_flash").as_str());
    manifest::APPEARS.play_private(0.7);
}
fn receive(what: u8, r: MessageReader, sender: PlayerControl) {
    let owner = |what| net::require_owner_or_host(sender, POLTERGEIST.holder().unwrap_or(PlayerControl::NULL), what);
    match what {
        HAUNT => { let (id, time) = (r.ReadInt32(), r.ReadSingle()); if owner("Poltergeist.DoorHaunt") { haunt(id, time); } }
        HEX => { let (id, mode, time) = (r.ReadByte(), r.ReadByte(), r.ReadSingle()); if owner("Poltergeist.Hex") { hex(id, mode, time); } }
        HOLD => if owner("Poltergeist.HandStart") { hold(); },
        LET_GO => if owner("Poltergeist.HandStop") { released(); },
        _ => manifest::receive(what, r, sender),
    }
}

// ---- the first death (host)

fn first_death(p: PlayerControl) {
    if !now::am_host() || !S.armed.get() || S.risen.get() || !p.alive() || !now::dead(p) { return; }
    if ports::no_poltergeist() { return rlog!("[Poltergeist] a Necromancer is in the round, nobody rises."); }
    S.risen.set(true);
    POLTERGEIST.give(p.PlayerId());
}
patch! { DEATH = PlayerControl::M_MurderPlayer, (this: PlayerControl, target: PlayerControl, result: MurderResultFlags); while { S.armed.get() && !S.risen.get() } postfix {
    if target.alive() && !ports::swallows_death(this, target) { first_death(target); }
} }
/// He lives again: no ghost any more, and the next death may make a new one.
fn revived(id: u8) {
    if !POLTERGEIST.active() || POLTERGEIST.id() != id { return; }
    POLTERGEIST.set(NOBODY, &[]);
    if now::am_host() { S.risen.set(false); }
    tasks::recount();
}

// ---- doors

fn doors() -> Vec<OpenableDoor> { ShipStatus::Instance().live().map(|s| s.AllDoors()).filter(|d| !d.is_null()).map_or(Vec::new(), |d| d.iter().filter(|d| d.alive()).collect()) }
fn near_door() -> Option<OpenableDoor> {
    let at = now::me()?.GetTruePosition();
    doors().into_iter().filter(|d| d.IsOpen()).map(|d| (at.distance(d.transform().position().xy()), d)).filter(|d| d.0 < 1.6).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1)
}
fn haunt(id: i32, time: f32) {
    let Some(d) = doors().into_iter().find(|d| d.Id() == id) else { return };
    d.SetDoorway(false);
    match d.cast::<AutoOpenDoor>().some() { Some(auto) => auto.set_ClosedTimer(time), None => S.doors.borrow_mut().push((id, engine::time() + time)) }
    let at = d.transform().position().xy();
    effects::door(at);
    sound(&SLAM, at, 1.0);
}
/// A sabotage holds the doors of this room, then they open when it says so.
fn doors_held(room: SystemTypes) -> bool { sabotage::system::<DoorsSystemType>(SystemTypes::Doors).is_some_and(|d| d.GetTimer(room) > 0.0) }
fn opens(id: i32) { if let Some(d) = doors().into_iter().find(|d| d.Id() == id && !d.IsOpen()) { if !doors_held(d.Room()) { d.SetDoorway(true); } } }

// ---- hexes

/// Allowed for him: a curse is for the others, a gift for his own. A crew ghost may give either to anybody, he does not know.
fn may_hex(p: PlayerControl, mode: u8) -> bool {
    if !impostor() { return true; }
    let own = role::is_impostor(p) || p.same(Spy::spy()) || ports::shown_as_impostor(p.PlayerId());
    if mode == BLIND { !own } else { own }
}
fn modes() -> Vec<u8> { [(SPEED, &MAY_SPEED), (BLIND, &MAY_BLIND), (SIGHT, &MAY_SIGHT)].iter().filter(|m| m.1.bool()).map(|m| m.0).collect() }
fn mode() -> Option<u8> { let all = modes(); if all.contains(&S.mode.get()) { Some(S.mode.get()) } else { all.first().copied() } }
fn near_player(reach: f32, mode: u8) -> Option<PlayerControl> {
    let me = now::me()?;
    let at = me.GetTruePosition();
    now::players().into_iter().filter(|p| net::alive(*p) && !p.same(me) && may_hex(*p, mode)).map(|p| (at.distance(p.GetTruePosition()), p)).filter(|p| p.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1)
}
fn hex(id: u8, mode: u8, time: f32) {
    let Some(p) = now::player(id) else { return };
    S.hexes.borrow_mut().insert(id, (mode, engine::time() + time));
    effects::hex(p);
    sound(&HEXED, p.GetTruePosition(), 0.7);
}

// ---- his hand on the reactor

/// ReactorSystemType.AddUserOp and RemoveUserOp, both for console 0. They are constants, the game has no field to read.
const ADD_HAND: u8 = 64;
const REMOVE_HAND: u8 = 32;
const REACTORS: [SystemTypes; 2] = [SystemTypes::Reactor, SystemTypes::Laboratory];
fn reactor() -> Option<(SystemTypes, ReactorSystemType)> { REACTORS.iter().find_map(|r| Some((*r, sabotage::system::<ReactorSystemType>(*r)?))).filter(|r| r.1.IsActive()) }
/// The middle of the room, where everybody hears and sees it.
fn reactor_room(otherwise: Vector2) -> Vector2 {
    let rooms = ShipStatus::Instance().live().map(|s| s.FastRooms()).filter(|r| !r.is_null());
    rooms.and_then(|r| r.iter().find(|r| REACTORS.contains(&r.0)).and_then(|r| r.1.live())).and_then(|r| r.roomArea().live()).map_or(otherwise, |a| a.bounds().center.xy())
}
fn hand_place() -> Vector2 { reactor_room(POLTERGEIST.holder().map_or(Vector2::ZERO, |p| p.GetTruePosition())) }
fn hold() { S.hand.set(true); sound(&GRASP, hand_place(), 0.6); }
fn released() { if S.hand.replace(false) { sound(&RELEASE, hand_place(), 0.6); effects::channel(None); } }
/// `console`: the reactor still runs, so his place there has to be given back.
fn let_go(console: bool) {
    if let (true, Some((room, _)), Some(s)) = (console, reactor(), ShipStatus::Instance().live()) { s.RpcUpdateSystem(room, REMOVE_HAND); }
    POLTERGEIST.send(LET_GO, |_| ());
    released();
}
/// Host: he left the game with his hand still on it.
fn free_console() {
    let Some((_, r)) = reactor() else { return };
    // HashSet<Tuple<byte, byte>>: who stands at which of the two consoles. His is always 0.
    let pairs = il2::obj::Set::<Obj>::from_ptr(r.UserConsolePairs().ptr());
    let his = pairs.copy().into_iter().find(|p| unsafe { *(p.ptr() as *const u8).add(il2::obj::HEAD) } == POLTERGEIST.id());
    if his.is_some_and(|p| pairs.remove(p)) { r.set_IsDirty(true); }
}

il2::every_frame! { TICK @4; while { POLTERGEIST.active() } {
    let (t, mine) = (engine::time(), POLTERGEIST.mine());
    let passed = (t - S.last.replace(t)).clamp(0.0, 0.5);
    if mine && !now::meeting() { S.energy.set((S.energy.get() + GAIN.num() * passed).min(MOST.num())); }
    let over: Vec<(u8, u8)> = S.hexes.borrow().iter().filter(|h| t >= h.1.1).map(|h| (*h.0, h.1.0)).collect();
    for (id, mode) in over {
        S.hexes.borrow_mut().remove(&id);
        if let Some(p) = now::player(id) { effects::hex_over(p.GetTruePosition(), mode); sound(&HEX_OVER, p.GetTruePosition(), 0.8); }
    }
    let due: Vec<i32> = S.doors.borrow().iter().filter(|d| t >= d.1).map(|d| d.0).collect();
    if !due.is_empty() { S.doors.borrow_mut().retain(|d| t < d.1); for id in due { opens(id); } }
    if S.hand.get() {
        effects::channel(Some(hand_place()));
        let running = reactor().is_some();
        if mine {
            S.energy.set(S.energy.get() - HAND_COST.num() * passed);
            if S.energy.get() <= 0.0 || !running || now::meeting() || !my_ghost() { S.energy.set(S.energy.get().max(0.0)); let_go(running); }
        } else if now::am_host() && now::player(POLTERGEIST.id()).and_then(now::data).is_none_or(|d| d.Disconnected()) {
            free_console();
            let_go(false);
        }
    }
    effects::tick();
    manifest::tick();
    if !mine { return; }
    let e = &(S.energy.get() as i32).to_string();
    DOOR_BUTTON.label(&trf("uc.ui.poltergeist.button_door_energy", &[e]));
    let name = ["uc.ui.poltergeist.hexmode_speed", "uc.ui.poltergeist.hexmode_blind", "uc.ui.poltergeist.hexmode_sight"][mode().unwrap_or(S.mode.get()) as usize];
    HEX_BUTTON.label(&trf("uc.ui.poltergeist.button_hex_energy", &[&tr(name), e]));
    HAND_BUTTON.label(&trf(if S.hand.get() { "uc.ui.poltergeist.button_hand_holding" } else { "uc.ui.poltergeist.button_hand_energy" }, &[e]));
} }
// keys are seen in one frame only
il2::every_frame! { KEYS; while { POLTERGEIST.mine() && !manifest::on() } {
    if Input::GetKeyDown(KeyCode::J) && keys_free() {
        let all = modes();
        if !all.is_empty() { let i = all.iter().position(|m| Some(*m) == mode()).map_or(0, |i| i + 1); S.mode.set(all[i % all.len()]); }
    }
    if Input::GetKeyDown(KeyCode::K) && keys_free() { manifest::next_template(); }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { POLTERGEIST.active() } postfix {
    S.hexes.borrow_mut().clear();
    S.doors.borrow_mut().clear();
    if S.hand.get() { if POLTERGEIST.mine() { let_go(false); } else { S.hand.set(false); } }
    effects::channel(None);
    effects::tick();
    manifest::end_now();
} }

// ---- pressed without enough energy or a target: the button flashes red

static NO: MainCell<Cell<Option<(usize, f32)>>> = MainCell::new(Cell::new(None));
static MINE: [&Button; 4] = [&DOOR_BUTTON, &HEX_BUTTON, &HAND_BUTTON, &manifest::BUTTON];
fn mine_of(b: &tor::CustomButton) -> Option<usize> { MINE.iter().position(|x| x.get().is_some_and(|x| x.same(b))) }
patch_tor! { PRESSED = tor::CustomButton::M_onClickEvent, (this: tor::CustomButton); while { POLTERGEIST.mine() } postfix {
    let Some(i) = mine_of(&this).filter(|_| this.Timer() < 0.0) else { return };
    let ok = [|| S.energy.get() >= DOOR_COST.num() && near_door().is_some(), || S.energy.get() >= HEX_COST.num() && mode().is_some_and(|m| near_player(3.0, m).is_some()),
        || S.hand.get() || S.energy.get() >= HAND_COST.num() && reactor().is_some(), manifest::possible][i]();
    if !ok { NO.set(Some((i, engine::time() + 0.22))); }
} }
patch_tor! { FLASH = tor::CustomButton::M_HudUpdate, (); while { NO.get().is_some() } postfix {
    let Some((i, until)) = NO.get() else { return };
    if engine::time() >= until { return NO.set(None); }
    if let Some(r) = MINE[i].get().and_then(|b| b.actionButtonRenderer().live()) { r.set_color(Color::rgb(1.0, 0.25, 0.25)); }
} }

il2::on_test! { "haunt" => |a| {
    match a.first().copied().unwrap_or("") {
        "arm" => { S.armed.set(true); S.risen.set(false); }
        "full" => S.energy.set(MOST.num()),
        "hex" => if let (Some(id), Some(m)) = (a.get(1).and_then(|x| x.parse().ok()), a.get(2).and_then(|x| x.parse().ok())) { hex(id, m, HEX_TIME.num()); },
        "door" => if let Some(d) = doors().first() { haunt(d.Id(), 3.0); },
        "reactor" => if let Some(s) = ShipStatus::Instance().live() { s.RpcUpdateSystem(SystemTypes::Reactor, 128); },
        "mode" => if let Some(m) = a.get(1).and_then(|x| x.parse().ok()) { S.mode.set(m); },
        _ => {}
    }
    format!("armed {} risen {} ghost {} energy {:.0} hexes {:?} doors {:?} hand {} reactor {:?} near door {} {}", S.armed.get(), S.risen.get(), POLTERGEIST.id(), S.energy.get(), S.hexes.borrow(), S.doors.borrow(), S.hand.get(), reactor().map(|r| r.0), near_door().is_some(), manifest::state())
}; }
