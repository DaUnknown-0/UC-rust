//! Music for a sabotage of the reactor: a start, one of six loops, the end with the explosion, or a relief when it was repaired.
//! Another mod can hand in its own loop and a volume ("Unknowns.Music.ReactorLoop" and "Unknowns.Music.ReactorVolume").
use uc_base::prelude::*;
use il2::host::{self, Managed};

il2::cfg! { ALLOWED: bool = ("Music", "Reactor Music", true, "Play the reactor/seismic sabotage score (only ever heard if the host enabled it in the game options)."); }
static ENABLED: Opt = Opt::new();
const ID: &str = "reactor";
/// The start is 3.2 s long, the loop takes over before its end.
const START: f32 = 2.0;
/// The end is 9.5 s long, its explosion sounds after 7.98 s: it has to begin this long before the meltdown.
const BOOM: f32 = 9.5;
const BOOM_LEAD: f32 = 8.0;
const RELIEF: f32 = 4.0;
const EXPLODED: f32 = 0.35;
static INTRO: Cue = art::sound("reactor_intro");
static END: Cue = art::sound("reactor_boom");
static FIXED: Cue = art::sound("reactor_fixed");
static LOOPS: [Cue; 6] = [art::sound("reactor_music"), art::sound("reactor_music2"), art::sound("reactor_music3"), art::sound("reactor_music4"), art::sound("reactor_music5"), art::sound("reactor_music6")];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Idle,
    /// Since when, and since when the end plays.
    Live { since: f32, boom: Option<f32> },
    Tail { blew: bool, until: f32 },
    /// The end has played, the sabotage has not gone yet.
    Done,
}
struct State { phase: Cell<Phase>, countdown: Cell<f32>, seed: Cell<u32>, count: Cell<u32>, tune: Cell<usize>, own: RefCell<Option<Gc<AudioClip>>>, map: Held<ShipStatus>, critical: RefCell<Vec<Gc<ICriticalSabotage>>> }
static S: MainCell<State> = MainCell::new(State {
    phase: Cell::new(Phase::Idle), countdown: Cell::new(f32::MAX), seed: Cell::new(0), count: Cell::new(0), tune: Cell::new(0), own: RefCell::new(None), map: Held::new(ShipStatus::NULL), critical: RefCell::new(Vec::new()),
});

pub fn create_options() { ENABLED.on_off(1483, Kind::General, "Reactor Music", false, With { header: true, heading: "Unknown's Collection", ..With::NONE }); }
on_load! {
    music::switch(ID, || ALLOWED.get());
    round::on_clear("ReactorMusic", || { stop(); S.seed.set(0); S.count.set(0); S.tune.set(0); });
}

// ---- the same loop for everybody

/// From the lobby and the impostors: every client comes to the same number.
fn seed(game: i32, impostors: impl Iterator<Item = u8>) -> u32 {
    let mut h = 2_166_136_261u32 ^ game as u32;
    for id in impostors { let x = (id as u32 + 1).wrapping_mul(2_654_435_761); h ^= x ^ (x >> 15); }
    h.max(1)
}
fn round_seed() -> u32 { seed(now::client().map_or(0, |c| c.GameId()), now::players().into_iter().filter(|p| role::is_impostor(*p)).map(|p| p.PlayerId())) }
fn variant(seed: u32, nth: u32) -> usize {
    let mut s = seed ^ nth.wrapping_mul(0x9E37_79B1);
    s = (s ^ (s >> 16)).wrapping_mul(0x7feb_352d);
    s = (s ^ (s >> 15)).wrapping_mul(0x846c_a68b);
    ((s ^ (s >> 16)) % LOOPS.len() as u32) as usize
}
patch! { DEALT = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LOW { S.seed.set(round_seed()); S.count.set(0); } }

// ---- what runs

/// Reactor, seismic stabilizers and the helicopter of the Airship; not the oxygen. Looked up once per map.
fn countdown() -> Option<f32> {
    let ship = ShipStatus::Instance().live()?;
    if !S.map.get().same(ship) {
        let l: Vec<_> = ship.Systems().iter().filter(|s| [SystemTypes::Reactor, SystemTypes::Laboratory, SystemTypes::HeliSabotage].contains(&s.0)).map(|s| s.1.cast::<ICriticalSabotage>()).filter(|c| !c.is_null()).map(Gc::new).collect();
        S.map.set(ship);
        *S.critical.borrow_mut() = l;
    }
    let l: Vec<ICriticalSabotage> = S.critical.borrow().iter().map(|c| c.get()).collect();
    l.into_iter().find(|c| c.IsActive()).map(|c| c.Countdown())
}
fn volume() -> f32 {
    let f = host::data("Unknowns.Music.ReactorVolume");
    let level = if f.is("System.Func{object}") { guard(|| thunk!("call|System.Func{object}|Invoke" => Managed, &f => &Managed)).ok().and_then(|v| v.as_float()) } else { None };
    level.map_or(0.6, |v| (0.6 * v.clamp(0.0, 2.0)).min(1.0))
}
/// The loop another mod has ready for this sabotage.
fn own_loop() -> Option<AudioClip> {
    let f = host::data("Unknowns.Music.ReactorLoop");
    if f.is_null() { return None; }
    guard(|| {
        let clip = thunk!("call|System.Func{object}|Invoke" => Managed, &f => &Managed);
        if !clip.is("UnityEngine.AudioClip") { return None; }
        thunk!("call|TorRust.Box|Game" => AudioClip, &clip => &Managed).live()
    }).ok().flatten()
}
fn ask(tune: impl music::Tune, left: f32, looped: bool) { music::play(ID, tune, music::Song { prio: 100, volume: volume(), left: Some(left.max(0.0)), looped }); }
fn stop() { if S.phase.replace(Phase::Idle) != Phase::Idle { music::stop(ID); } S.countdown.set(f32::MAX); *S.own.borrow_mut() = None; }

fn begin() {
    if S.seed.get() == 0 { S.seed.set(round_seed()); }
    let nth = S.count.replace(S.count.get() + 1);
    S.tune.set(variant(S.seed.get(), nth));
    let own = own_loop();
    rlog!("[ReactorMusic] sabotage #{}, loop {} of {}{}.", nth + 1, S.tune.get() + 1, LOOPS.len(), if own.is_some() { ", replaced by the own pick of the player" } else { "" });
    if own.is_none() { for c in [&LOOPS[S.tune.get()], &END, &FIXED] { music::warm(ID, c); } }
    *S.own.borrow_mut() = own.map(Gc::new);
    S.countdown.set(f32::MAX);
}
/// The end begins when it is due and then runs through.
fn boom_from(old: Option<f32>, countdown: f32, t: f32) -> Option<f32> { old.or((countdown <= BOOM_LEAD).then_some(t)) }
/// The sabotage is over: the end rings out when the reactor blew up.
fn tail(boom: Option<f32>, countdown: f32, t: f32) -> (bool, f32) {
    match boom { Some(b) if countdown <= EXPLODED => (true, t + (BOOM - (t - b).max(0.0)).max(0.0)), _ => (false, t + RELIEF) }
}
fn end_of(blew: bool) -> &'static Cue { if blew { &END } else { &FIXED } }
fn live(since: f32, boom: Option<f32>, left: f32, t: f32) {
    S.countdown.set(left);
    let own = S.own.borrow().as_ref().and_then(|c| c.get().live());
    // the player's own pick plays from the alarm to the repair, without start and end
    let boom = if own.is_some() { None } else { boom_from(boom, left, t) };
    S.phase.set(Phase::Live { since, boom });
    if let Some(c) = own { return ask(c, left, true); }
    match boom {
        Some(b) if t - b > BOOM => { stop(); S.phase.set(Phase::Done); }
        Some(b) => ask(&END, BOOM - (t - b), false),
        None if t - since < START => ask(&INTRO, left, false),
        None => ask(&LOOPS[S.tune.get()], left, true),
    }
}
every_frame! { TICK; while { ENABLED.bool() || S.phase.get() != Phase::Idle } {
    if !ENABLED.bool() || !now::in_round() || !ShipStatus::Instance().alive() || now::me().is_none() || now::meeting_or_exile() { return stop(); }
    let t = engine::time();
    match (countdown(), S.phase.get()) {
        (Some(_), Phase::Done) | (None, Phase::Idle) => {}
        (Some(left), Phase::Live { since, boom }) => live(since, boom, left, t),
        (Some(left), _) => { begin(); live(t, None, left, t); }
        (None, Phase::Done) => S.phase.set(Phase::Idle),
        (None, Phase::Live { boom, .. }) => {
            if S.own.borrow().is_some() { return stop(); }
            let (blew, until) = tail(boom, S.countdown.get(), t);
            rlog!("[ReactorMusic] {}.", if blew { "it blew up, the end rings out" } else { "repaired" });
            S.phase.set(Phase::Tail { blew, until });
            ask(end_of(blew), until - t, false);
        }
        (None, Phase::Tail { blew, until }) => if t >= until { stop() } else { ask(end_of(blew), until - t, false) },
    }
} }

il2::on_test! {
    // reactor: how it is; reactor on: a meltdown begins; reactor left <seconds>; reactor fix: repaired
    "reactor" => |a| {
        if let ["pick"] = a {
            let clip = thunk!("call|System.Func{object}|Invoke" => Managed, &host::data("Unknowns.Music.ReactorLoop") => &Managed);
            let game = thunk!("call|TorRust.Box|Game" => AudioClip, &clip => &Managed);
            return format!("{} is a clip {} in the game {} alive {}", clip.show(), clip.is("UnityEngine.AudioClip"), !game.is_null(), game.alive());
        }
        if let (Some(&"on"), Some(ship)) = (a.first(), ShipStatus::Instance().live()) { ship.RpcUpdateSystem(SystemTypes::Reactor, 128); }
        if let Some(r) = uc_base::sabotage::system::<ReactorSystemType>(SystemTypes::Reactor) {
            match a { ["left", s] => r.set_Countdown(s.parse().unwrap_or(9.0)), ["fix"] => r.ClearSabotage(), _ => {} }
        }
        let own = S.own.borrow().as_ref().map(|c| c.get().name().to_string());
        format!("on {} phase {:?} countdown {:?} loop {} seed {} volume {:.2} own {own:?}", ENABLED.bool(), S.phase.get(), countdown(), S.tune.get() + 1, S.seed.get(), volume())
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everybody_hears_the_same_loop() {
        let a = seed(1234, [3, 7].into_iter());
        assert_eq!(a, seed(1234, [7, 3].into_iter()));
        assert!((0..6).map(|n| variant(a, n)).collect::<BTreeSet<_>>().len() > 1);
    }
    #[test]
    fn the_end_fits_the_meltdown() {
        assert_eq!((boom_from(None, 8.1, 5.0), boom_from(None, 8.0, 5.0), boom_from(Some(2.0), 3.0, 5.0)), (None, Some(5.0), Some(2.0)));
        assert_eq!(tail(Some(2.0), 0.1, 10.0), (true, 11.5));
        assert_eq!(tail(Some(2.0), 4.0, 6.0), (false, 10.0));
        assert_eq!(tail(None, 30.0, 6.0), (false, 10.0));
    }
}
