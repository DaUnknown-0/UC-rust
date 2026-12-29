//! One role: a `static` with what is special about it, everything else happens here.
//! ```ignore
//! pub static BEACON: Role = Role::new(Def { key: "beacon", module: 204, color: Color::rgb(1.0, 0.92, 0.35), draft: 213, ..Def::CREW });
//! pub fn create_options() {
//!     BEACON.options(1540, 6.0);          // chance and smallest lobby: 1540 and 1541
//!     RADIUS.number(1542, BEACON.kind(), "Beacon Share Radius", 15.0, 5.0, 30.0, 1.0, BEACON.below());
//! }
//! if BEACON.mine() { .. }                 // 2 ns, false in every round without him
//! ```
//! Names and descriptions are the texts `uc.role.<key>.name`, `.desc`, `.intro`, `.draftdesc`; titles of options find their key by themselves.
//!
//! Done here for all roles: the pick when the intro ends (`picks`), the Role Draft (`draft`), the grid of the Guesser (`guess`), the name of the
//! role everywhere, stealing, shifting, erasing (`moves`), the reset of the round, the message that says who has the role. Only the host sends it.
use crate::prelude::*;
use std::cell::OnceCell;
use tor::{CustomOptionHolder, List_RoleInfo, RoleInfo};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side { Impostor, Crew, Neutral, Modifier }
/// How the role comes into the grid of the Guesser.
#[derive(Clone, Copy)]
pub enum Guess { WhenEnabled, Never, When(fn() -> bool) }
/// What happens when the role changes hands (Thief, Shifter, Mixer) or is lost (Sidekick, Eraser).
#[derive(Clone, Copy)]
pub enum Transfer { Free, OnlyTaken, Own(fn(from: u8, to: u8)) }
pub const NOBODY: u8 = 255;
/// Palette.ImpostorRed
pub const IMPOSTOR_RED: Color = Color::rgb(1.0, 25.0 / 255.0, 25.0 / 255.0);

/// Hooks get called on every client unless it says otherwise.
#[derive(Clone, Copy)]
pub struct Def {
    pub key: &'static str,
    /// Module byte of its messages.
    pub module: u8,
    pub color: Color,
    pub side: Side,
    /// The entry of The Other Roles that this role lies on; for a modifier a number of its own (230 and up).
    pub base: RoleId,
    /// Number in the Role Draft, 0: not in there.
    pub draft: u8,
    /// Picked after the others, because it looks at what they are.
    pub late: bool,
    /// The holder sees something of his own instead of the flash.
    pub own_reveal: bool,
    /// More conditions to be handed out at all (host). `true`: asked for the Role Draft, before anybody has a role.
    pub gate: fn(draft: bool) -> bool,
    /// Who can get it, on top of what the side asks for (host).
    pub candidate: fn(PlayerControl) -> bool,
    /// Bytes that travel with the holder. None: nobody gets it after all (host).
    pub extra: fn(u8) -> Option<Vec<u8>>,
    /// The whole pick is different (host). Asked only when the chance came up.
    pub pick: Option<fn()>,
    /// The holder was chosen or taken away. `extra` is empty when he comes from the Role Draft.
    pub on_set: fn(Option<PlayerControl>, &[u8]),
    /// A new round or lobby. The holder is already gone.
    pub on_reset: fn(),
    /// Messages of the role: first byte (never 0), the rest, sender.
    pub on_message: fn(u8, MessageReader, PlayerControl),
    /// Shows itself in the list of roles of a player. Called for every player, None: the holder has this role instead of `base`.
    pub on_info: Option<fn(PlayerControl, bool, &List_RoleInfo)>,
    /// For a role with several holders.
    pub holds: Option<fn(u8) -> bool>,
    pub guess: Guess,
    pub transfer: Transfer,
    /// Before the role is taken away: what would stay behind (host, sends its own messages).
    pub residue: fn(),
    /// The Mixer can hand it out.
    pub in_pool: bool,
    /// A neutral role that hurts nobody: not a killer for the Snitch and the Hunter.
    pub passive: fn() -> bool,
    /// Do the tasks of the holder count for the crew right now?
    pub crew_tasks: fn() -> bool,
}
fn yes() -> bool { true }
fn no() -> bool { false }
impl Def {
    const PLAIN: Def = Def {
        key: "", module: 0, color: Color::WHITE, side: Side::Crew, base: RoleId::Crewmate, draft: 0, late: false, own_reveal: false, gate: |_| true, candidate: |_| true,
        extra: |_| Some(Vec::new()), pick: None, on_set: |_, _| (), on_reset: || (), on_message: |_, _, _| (), on_info: None, holds: None, guess: Guess::WhenEnabled,
        transfer: Transfer::Free, residue: || (), in_pool: true, passive: no, crew_tasks: yes,
    };
    pub const CREW: Def = Def::PLAIN;
    pub const IMPOSTOR: Def = Def { side: Side::Impostor, base: RoleId::Impostor, color: IMPOSTOR_RED, ..Def::PLAIN };
    pub const NEUTRAL: Def = Def { side: Side::Neutral, crew_tasks: no, ..Def::PLAIN };
    pub const MODIFIER: Def = Def { side: Side::Modifier, guess: Guess::Never, transfer: Transfer::OnlyTaken, in_pool: false, ..Def::PLAIN };
}

pub struct Role { pub def: Def, pub rate: Opt, pub min: Opt, s: MainCell<State> }
struct State { who: Held<PlayerControl>, id: Cell<u8>, on: Cell<bool>, info: OnceCell<RoleInfo>, drafted: OnceCell<RoleInfo> }

static ALL: MainCell<RefCell<Vec<&'static Role>>> = MainCell::new(RefCell::new(Vec::new()));
/// In the order in which their options were created. A copy of a short list: cheap, and nothing is borrowed while a role runs.
pub fn all() -> Vec<&'static Role> { ALL.borrow().clone() }
pub fn each(mut f: impl FnMut(&'static Role)) { let mut i = 0; loop { let Some(r) = ALL.borrow().get(i).copied() else { return }; f(r); i += 1; } }
pub fn by_key(key: &str) -> Option<&'static Role> { ALL.borrow().iter().copied().find(|r| r.def.key == key) }
pub fn by_module(module: u8) -> Option<&'static Role> { ALL.borrow().iter().copied().find(|r| r.def.module == module) }
pub fn find(f: impl Fn(&Role) -> bool) -> Option<&'static Role> { ALL.borrow().iter().copied().find(|r| f(r)) }
pub fn any(mut f: impl FnMut(&'static Role) -> bool) -> bool { let mut found = false; each(|r| found = found || f(r)); found }
/// Somebody has a role of ours.
pub fn any_active() -> bool { ALL.borrow().iter().any(|r| r.active()) }
/// Some role is on: everybody needs the mod.
pub fn any_enabled() -> bool { ALL.borrow().iter().any(|r| r.rate.sel() > 0) }

impl Role {
    pub const fn new(def: Def) -> Role {
        Role { def, rate: Opt::new(), min: Opt::new(), s: MainCell::new(State { who: Held::new(PlayerControl::NULL), id: Cell::new(NOBODY), on: Cell::new(false), info: OnceCell::new(), drafted: OnceCell::new() }) }
    }
    /// Makes the role known. `options` does it as well.
    pub fn register(&'static self) {
        ALL.borrow_mut().push(self);
        if self.def.module != 0 { rpc::register(self.def.module, receive); }
    }
    pub fn kind(&self) -> Kind { match self.def.side { Side::Impostor => Kind::Impostor, Side::Crew => Kind::Crewmate, Side::Neutral => Kind::Neutral, Side::Modifier => Kind::Modifier } }
    /// Chance (`id`) and smallest lobby (`id + 1`), then below them whatever the role adds.
    pub fn options(&'static self, id: i32, players: f32) { self.options_as(id, players, 15.0, "") }
    pub fn options_as(&'static self, id: i32, players: f32, most: f32, heading: &str) {
        self.register();
        let (name, rates) = (self.english("name"), CustomOptionHolder::rates());
        self.rate.choice_list(id, self.kind(), &name, &rates, With { header: true, heading, ..With::NONE });
        self.min.number(id + 1, self.kind(), &format!("{name} Minimum Players To Spawn"), players, 4.0, most, 1.0, self.below());
    }
    /// For its other options.
    pub fn below(&self) -> With<'_> { With { parent: Some(self.rate.opt()), ..With::NONE } }

    // ---- who has it

    pub fn active(&self) -> bool { self.s.on.get() }
    /// The holder as long as he is connected, alive or not.
    pub fn holder(&self) -> Option<PlayerControl> { if self.s.on.get() { self.s.who.get().live() } else { None } }
    pub fn living(&self) -> Option<PlayerControl> { self.holder().filter(|p| net::alive(*p)) }
    /// His number, also after he left. NOBODY without one.
    pub fn id(&self) -> u8 { self.s.id.get() }
    pub fn is(&self, p: PlayerControl) -> bool { self.s.on.get() && !p.is_null() && self.s.who.get().same(p) }
    pub fn mine(&self) -> bool { self.s.on.get() && self.is(PlayerControl::LocalPlayer()) }
    pub fn mine_alive(&self) -> bool { self.mine() && !now::i_am_dead() }
    pub fn held_by(&self, id: u8) -> bool { match self.def.holds { Some(f) => f(id), None => self.s.on.get() && self.s.id.get() == id && id != NOBODY } }

    /// Host: this player has the role from now on, NOBODY takes it away. Tells everybody.
    pub fn give(&'static self, id: u8) {
        let extra = if id == NOBODY { Some(Vec::new()) } else { (self.def.extra)(id) };
        if let Some(extra) = extra { self.give_with(id, &extra); }
    }
    pub fn give_with(&'static self, id: u8, extra: &[u8]) {
        self.send(0, |w| { w.Write_Byte(id); for b in extra { w.Write_Byte(*b); } });
        self.set(id, extra);
    }
    pub fn set(&'static self, id: u8, extra: &[u8]) {
        let p = if id == NOBODY { None } else { now::player(id) };
        // the same one again: something that belongs to the role has changed
        let new = !self.s.on.get() || self.s.id.get() != id;
        self.s.who.set(p.unwrap_or(PlayerControl::NULL));
        self.s.id.set(if p.is_some() { id } else { NOBODY });
        self.s.on.set(p.is_some());
        if self.def.holds.is_none() { facade::seat(self); }
        if p.is_some() && new { picks::got(self, id); }
        (self.def.on_set)(p, extra);
        if self.def.holds.is_some() { facade::seat(self); }
        match p { Some(p) => rlog!("[{}] is {}.", self.name(), people::name(p)), None => rlog!("[{}] nobody any more.", self.name()) }
    }
    fn forget(&self) { self.s.on.set(false); self.s.who.set(PlayerControl::NULL); self.s.id.set(NOBODY); }

    /// A message of the role to everybody else. `sub` comes back in `on_message`; 0 belongs to `give`.
    pub fn send(&self, sub: u8, write: impl FnOnce(MessageWriter)) { rpc::send(self.def.module, |w| { w.Write_Byte(sub); write(w) }) }

    // ---- its name

    fn english(&self, part: &str) -> String { let key = format!("uc.role.{}.{part}", self.def.key); loc::tr_in("en", &key) }
    fn text(&self, part: &str) -> Option<String> { tr_or(&format!("uc.role.{}.{part}", self.def.key)) }
    /// In the language of the player.
    pub fn name(&self) -> String { self.text("name").unwrap_or_else(|| self.def.key.into()) }
    pub fn info(&self) -> &RoleInfo {
        self.s.info.get_or_init(|| { let i = RoleInfo::new(self.english("name").as_str(), self.def.color, "", "", self.def.base, self.def.side == Side::Neutral, self.def.side == Side::Modifier); self.write(&i, false); i })
    }
    /// Its entry in the Role Draft. There the colour decides who is offered it: red for Impostors.
    pub fn draft_info(&self) -> &RoleInfo {
        self.s.drafted.get_or_init(|| {
            let color = if self.def.side == Side::Impostor { Color::from(Palette::ImpostorRed()) } else { self.def.color };
            let i = RoleInfo::new(self.english("name").as_str(), color, "", "", RoleId(self.def.draft as i32), self.def.side == Side::Neutral, false);
            self.write(&i, true);
            i
        })
    }
    fn write(&self, i: &RoleInfo, draft: bool) {
        let short = self.text("desc").unwrap_or_default();
        let long = if draft { self.text("draftdesc") } else { self.text("intro") }.unwrap_or_else(|| short.clone());
        i.set_name(self.name().as_str());
        i.set_introDescription(long.as_str());
        i.set_shortDescription(if draft { long.as_str() } else { short.as_str() });
    }
}
/// After a change of the language.
pub fn translate() { each(|r| { if let Some(i) = r.s.info.get() { r.write(i, false); } if let Some(i) = r.s.drafted.get() { r.write(i, true); } }) }
/// The settings of Forgotten Fixes paint the title of a role in its colour: `UTS.OptionColors`, "id:<option>" or name to RRGGBB.
pub(crate) fn publish_colors() {
    const TABLE: &str = "UTS.OptionColors";
    let old = host::data(TABLE);
    let table = if old.is("System.Collections.Generic.Dictionary{string,string}") { old } else {
        let new = thunk!("new|System.Collections.Generic.Dictionary{string,string}|" => Managed);
        host::set_data(TABLE, &new);
        new
    };
    let put = |key: &str, hex: &str| thunk!("call|System.Collections.Generic.Dictionary{string,string}|set_Item" => (), &table => &Managed, Str::new(key) => Str, Str::new(hex) => Str);
    each(|r| {
        let c = Color32::from(r.def.color);
        let hex = format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
        put(&r.english("name"), &hex);
        if r.rate.created() { put(&format!("id:{}", r.rate.id()), &hex); }
    });
}

fn receive(r: MessageReader, sender: PlayerControl) {
    let Some(role) = by_module(common::rpc::module()) else { return };
    let sub = r.ReadByte();
    if sub != 0 { return (role.def.on_message)(sub, r, sender); }
    let id = r.ReadByte();
    if !net::require_host(sender, role.def.key) { return; }
    let extra: Vec<u8> = (r.Position()..r.Length()).map(|_| r.ReadByte()).collect();
    role.set(id, &extra);
}
pub(crate) fn reset() {
    each(|r| {
        let had = r.active();
        r.forget();
        if let Err(e) = guard(r.def.on_reset) { error!("[{}] round reset failed: {e}", r.def.key); }
        if had { facade::seat(r); }
    })
}

/// Puts `info` where one of `over` stands, at the front when there is none.
pub fn cover(list: &List_RoleInfo, over: &[RoleId], info: &RoleInfo) {
    let mut there = false;
    for (i, r) in list.to_vec().iter().enumerate() { if !r.is_null() && over.contains(&r.roleId()) { list.set(i, info); there = true; } }
    if !there { list.insert(0, info); }
}
patch_tor! { NAMES = RoleInfo::M_getRoleInfoForPlayer, (p: PlayerControl, modifiers: bool) -> (result: List_RoleInfo); postfix {
    if result.is_null() || !p.alive() { return; }
    each(|r| match r.def.on_info {
        Some(f) => f(p, modifiers, &result),
        None if !r.is(p) => {}
        None if r.def.side == Side::Modifier => if modifiers && !result.contains(r.info()) { result.add(r.info()); },
        None => cover(&result, &[r.def.base], r.info()),
    });
} }

/// The first entry of a player's roles, without modifiers.
pub fn main_of(p: PlayerControl) -> Option<RoleInfo> { RoleInfo::getRoleInfoForPlayer(p, false).to_vec().into_iter().find(|i| !i.is_null()) }
/// A neutral one who kills: Jackal, Sidekick, Thief, and those of ours that are not `passive`. Not the Arsonist.
pub fn neutral_killer(p: PlayerControl) -> bool {
    [tor::Jackal::jackal(), tor::Sidekick::sidekick(), tor::Thief::thief()].into_iter().any(|k| k.alive() && k.same(p)) || any(|r| r.def.side == Side::Neutral && !(r.def.passive)() && r.held_by(p.PlayerId()))
}
pub fn is_impostor(p: PlayerControl) -> bool { now::data(p).and_then(|d| d.Role().live()).is_some_and(|r| r.IsImpostor()) }

il2::on_test! {
    // role <key> <player>: gives it as the host does; without a player: who has what
    "role" => |a| match a {
        [key, id] => { let Some(r) = by_key(key) else { return format!("no role {key}") }; r.give(id.parse().unwrap_or(NOBODY)); format!("{} is player {}", r.name(), r.id()) }
        _ => ALL.borrow().iter().filter(|r| r.active()).map(|r| format!("{}={}", r.def.key, r.id())).collect::<Vec<_>>().join(" "),
    };
    // opt <id> <number of the choice>
    "opt" => |a| { let [id, to] = a else { return "opt <id> <choice>".into() }; let Some(o) = common::opt::by_id(id.parse().unwrap_or(-1)) else { return format!("no option {id}") }; o.opt().set_selection(to.parse().unwrap_or(0)); format!("{id} is {}", o.sel()) };
    // rates <choice>: the chance of every role
    "rates" => |a| { let to = a.first().and_then(|i| i.parse().ok()).unwrap_or(10); let mut n = 0; each(|r| if r.rate.created() { r.rate.opt().set_selection(to); n += 1; }); format!("{n} roles at {to}") };
    // deal <group>: players 0 to 2 are Impostors and get three of those roles, 3 a neutral one, the others one of the crew each, modifiers all around. deal all: every role at once. A second number shifts them: deal 0 4 gives player 0 what 4 would have
    "deal" => |a| {
        let whole = a.first() == Some(&"all");
        let group = a.first().and_then(|i| i.parse::<usize>().ok()).unwrap_or(0);
        let shift = a.get(1).and_then(|i| i.parse::<u8>().ok()).unwrap_or(0);
        for r in all() { if r.active() { r.give(NOBODY); } }
        for p in (0..3).filter_map(now::player).filter(|p| !is_impostor(*p)) { RoleManager::Instance().SetRole(p, RoleTypes::Impostor); }
        let n = now::players().len() as u8;
        for (side, first, places) in [(Side::Impostor, 0, 3), (Side::Neutral, 3, 1), (Side::Crew, 4, 6), (Side::Modifier, 0, 10)] {
            let of: Vec<_> = all().into_iter().filter(|r| r.def.side == side).collect();
            let of: Vec<_> = if whole || side == Side::Modifier { of } else { of.into_iter().skip(group * places as usize).take(places as usize).collect() };
            for (i, r) in of.into_iter().enumerate() { r.give((first + i as u8 % places + n - shift % n) % n); }
        }
        all().iter().filter(|r| r.active()).map(|r| format!("{}={}", r.def.key, r.id())).collect::<Vec<_>>().join(" ")
    };
    // roles <player>: what the list of roles says
    // The first player of a test round is always an Impostor, the Judge has to be a Crewmate.
    "plain" => |a| { let Some(p) = a.first().and_then(|i| i.parse().ok()).and_then(now::player) else { return "no player".into() }; RoleManager::Instance().SetRole(p, RoleTypes::Crewmate); format!("impostor {}", is_impostor(p)) };
    "roles" => |a| { let Some(p) = a.first().and_then(|i| i.parse().ok()).and_then(now::player) else { return "no player".into() }; RoleInfo::getRoleInfoForPlayer(p, true).to_vec().iter().filter(|r| !r.is_null()).map(|r| r.name().to_string()).collect::<Vec<_>>().join(", ") };
}
