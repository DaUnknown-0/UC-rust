//! Sleepwalker (modifier): after a meeting he wakes up somewhere else. The host looks for a place next to a console or a vent that can be
//! walked to from where the others stand, and the carrier puts himself there when the exile is over: behind a black screen.
use uc_base::prelude::*;
use std::collections::VecDeque;

pub static SLEEPWALKER: Role = Role::new(Def {
    key: "sleepwalker", module: 221, color: PEACH, base: RoleId(232), candidate: may_have, on_set: |_, _| awake(), on_reset: || { awake(); stop(); },
    on_message: |what, r, sender| if what == WAKE { let at = v2(r.ReadSingle(), r.ReadSingle()); if net::require_host(sender, "Sleepwalker.Wake") { wake(at); } }, ..Def::MODIFIER
});
const PEACH: Color = Color::rgb(0.98, 0.68, 0.58);
const WAKE: u8 = 1;
static WHO: Opt = Opt::new();
static CHANCE: Opt = Opt::new();
static FROM_TABLE: Opt = Opt::new();
static AT_START: Opt = Opt::new();
/// `to`: he still has to be put there. `until`: the choice of a place on the Airship may move him once more.
struct State { at: Cell<Vector2>, armed: Cell<bool>, until: Cell<f32> }
static S: MainCell<State> = MainCell::new(State { at: Cell::new(Vector2::ZERO), armed: Cell::new(false), until: Cell::new(0.0) });

pub fn create_options() {
    SLEEPWALKER.options(1665, 5.0);
    WHO.choice(1667, Kind::Modifier, "Sleepwalker Can Be", &["Crew Only", "Crew & Impostor", "Anyone"], SLEEPWALKER.below());
    CHANCE.number(1668, Kind::Modifier, "Wake-Up Chance Per Meeting", 100.0, 10.0, 100.0, 10.0, SLEEPWALKER.below());
    FROM_TABLE.number(1669, Kind::Modifier, "Minimum Distance From The Table", 10.0, 0.0, 30.0, 2.0, SLEEPWALKER.below());
    AT_START.on_off(1670, Kind::Modifier, "Also Sleepwalks At Game Start", false, SLEEPWALKER.below());
}
fn may_have(p: PlayerControl) -> bool {
    let who = WHO.sel();
    who == 2 || role::main_of(p).is_none_or(|i| !i.isNeutral()) && (who == 1 || !role::is_impostor(p))
}
fn awake() { S.armed.set(false); S.until.set(0.0); }

// ---- the host: where he wakes up

patch! { STARTS = IntroCutscene::M_OnDestroy, (this: IntroCutscene); postfix @LAST { if now::am_host() && SLEEPWALKER.active() && AT_START.bool() { send_to_bed("game start"); } } }
patch! { EXILE = ExileController::M_BeginForGameplay, (this: ExileController, who: NetworkedPlayerInfo, tie: bool); while { SLEEPWALKER.active() } postfix @LOW {
    if !now::am_host() { return; }
    let i = this.initData();
    let out = if i.is_null() { None } else { i.networkedPlayer().live().map(|d| d.PlayerId()) };
    if out != Some(SLEEPWALKER.id()) && (round::random(100) as f32) < CHANCE.num() { send_to_bed("meeting"); }
} }
fn send_to_bed(why: &str) {
    let Some(p) = SLEEPWALKER.living() else { return };
    let Some(at) = place() else { return rlog!("[Sleepwalker] {why}: no place found, he stays.") };
    rlog!("[Sleepwalker] {why}: {} wakes up in {} ({:.1}, {:.1}).", people::name(p), room(at).unwrap_or_else(|| "none".into()), at.x, at.y);
    SLEEPWALKER.send(WAKE, |w| { w.Write_Single(at.x); w.Write_Single(at.y); });
    wake(at);
}
fn place() -> Option<Vector2> {
    let ship = ShipStatus::Instance().live()?;
    if tor::SubmergedCompatibility::IsSubmerged() { return None; }
    let mut near: Vec<(Vector2, f32)> = UObject::find_all::<Console>(false).iter().filter(|c| c.alive()).map(|c| (c.transform().position().xy(), 1.3)).collect();
    if !ship.AllVents().is_null() { near.extend(ship.AllVents().iter().filter(|v| v.alive()).map(|v| (v.transform().position().xy(), 0.4))); }
    for i in (1..near.len()).rev() { near.swap(i, round::random(i + 1)); }
    let reach = Reach::of(ship);
    let table = ship.MeetingSpawnCenter();
    let mut far = FROM_TABLE.num();
    for pass in 0..6 {
        if pass == 5 { far = 0.0; }
        let mut tries = 0;
        for (at, spread) in near.iter().filter(|a| a.0.distance(table) >= far) {
            for _ in 0..6 {
                if tries >= 60 { break; }
                tries += 1;
                let (sin, cos) = (Random::value() * std::f32::consts::TAU).sin_cos();
                let p = *at + v2(cos, sin) * (spread * (0.25 + 0.75 * Random::value()));
                if p.distance(table) >= far && walkable(p) && reach.as_ref().is_none_or(|r| r.has(p, blocked)) { return Some(p); }
            }
            if tries >= 60 { break; }
        }
        if far <= 0.0 { break; }
        far *= 0.75;
    }
    None
}
fn rooms(ship: ShipStatus) -> Vec<(SystemTypes, Collider2D)> { ship.AllRooms().iter().filter(|r| r.alive() && r.roomArea().alive()).map(|r| (r.RoomId(), r.roomArea())).collect() }
/// Hallways have names as well.
fn room(at: Vector2) -> Option<String> { rooms(ShipStatus::Instance().live()?).into_iter().find(|r| r.1.OverlapPoint(at)).map(|r| places::room_name(r.0)) }
fn solid(at: Vector2, radius: f32) -> bool { let l = Physics2D::OverlapCircleAll(at, radius, Constants::ShipAndObjectsMask()); !l.is_null() && l.iter().any(|c| c.alive() && !c.isTrigger()) }
fn blocked(from: Vector2, to: Vector2) -> bool { !places::free_line(from, to) }
fn walkable(at: Vector2) -> bool {
    let all = ShipStatus::Instance().live().map(rooms).unwrap_or_default();
    (all.is_empty() || all.iter().any(|r| r.1.OverlapPoint(at))) && !solid(at, 0.3)
}

const CELL: f32 = 0.5;
/// What can be walked to, in squares of half a unit: flooded from the table and the players.
struct Reach { min: Vector2, w: i32, h: i32, hit: Vec<bool> }
impl Reach {
    fn of(ship: ShipStatus) -> Option<Reach> {
        let all: Vec<Bounds> = rooms(ship).into_iter().map(|r| r.1.bounds()).collect();
        let (mut min, mut max) = (v2(f32::MAX, f32::MAX), v2(f32::MIN, f32::MIN));
        for b in &all { min = v2(min.x.min(b.center.x - b.extents.x), min.y.min(b.center.y - b.extents.y)); max = v2(max.x.max(b.center.x + b.extents.x), max.y.max(b.center.y + b.extents.y)); }
        if all.is_empty() { return None; }
        let mut seeds = vec![ship.MeetingSpawnCenter()];
        seeds.extend(now::players().into_iter().filter(|p| net::alive(*p)).map(|p| p.GetTruePosition()));
        Reach::flood(min - Vector2::ONE, max + Vector2::ONE, &seeds, |p| !solid(p, 0.2), blocked)
    }
    fn middle(&self, x: i32, y: i32) -> Vector2 { self.min + v2((x as f32 + 0.5) * CELL, (y as f32 + 0.5) * CELL) }
    fn cell(&self, p: Vector2) -> Option<(i32, i32)> { let (x, y) = (((p.x - self.min.x) / CELL).floor() as i32, ((p.y - self.min.y) / CELL).floor() as i32); self.index(x, y).map(|_| (x, y)) }
    fn index(&self, x: i32, y: i32) -> Option<usize> { (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize) }
    /// None when next to nothing can be reached: then the map is built in another way and this says nothing.
    fn flood(min: Vector2, max: Vector2, seeds: &[Vector2], open: impl Fn(Vector2) -> bool, blocked: impl Fn(Vector2, Vector2) -> bool) -> Option<Reach> {
        let (w, h) = (((max.x - min.x) / CELL).ceil() as i32, ((max.y - min.y) / CELL).ceil() as i32);
        if w <= 0 || h <= 0 || w as i64 * h as i64 > 250_000 { return None; }
        let mut g = Reach { min, w, h, hit: vec![false; (w * h) as usize] };
        let mut known: Vec<Option<bool>> = vec![None; (w * h) as usize];
        let mut queue: VecDeque<(i32, i32)> = VecDeque::new();
        let mut free = |g: &Reach, x: i32, y: i32, i: usize| *known[i].get_or_insert_with(|| open(g.middle(x, y)));
        for s in seeds {
            let Some((x, y)) = g.cell(*s) else { continue };
            let Some(i) = g.index(x, y).filter(|i| !g.hit[*i]) else { continue };
            if free(&g, x, y, i) { g.hit[i] = true; queue.push_back((x, y)); }
        }
        let mut count = 0;
        while let Some((x, y)) = queue.pop_front() {
            count += 1;
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                let Some(i) = g.index(nx, ny).filter(|i| !g.hit[*i]) else { continue };
                if free(&g, nx, ny, i) && !blocked(g.middle(x, y), g.middle(nx, ny)) { g.hit[i] = true; queue.push_back((nx, ny)); }
            }
        }
        (count > 20).then_some(g)
    }
    /// In a square that was reached or in sight of one next to it.
    fn has(&self, p: Vector2, blocked: impl Fn(Vector2, Vector2) -> bool) -> bool {
        let Some((x, y)) = self.cell(p) else { return false };
        (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))).any(|(nx, ny)| self.index(nx, ny).is_some_and(|i| self.hit[i]) && !blocked(self.middle(nx, ny), p))
    }
}
fn reach_test() -> Option<Box<dyn Fn(Vector2) -> bool>> {
    let ship = ShipStatus::Instance().live().filter(|_| !tor::SubmergedCompatibility::IsSubmerged())?;
    let r = Reach::of(ship)?;
    Some(Box::new(move |p| walkable(p) && r.has(p, blocked)))
}
uc_base::provide! { reach_test = reach_test; }

// ---- the carrier: put there

fn wake(at: Vector2) {
    if !SLEEPWALKER.active() { return; }
    S.at.set(at);
    S.armed.set(true);
    if SLEEPWALKER.mine() && !now::meeting_or_exile() { snap(); }
}
fn snap() {
    let Some(me) = now::me().filter(|p| net::alive(*p)) else { return S.armed.set(false) };
    if !me.NetTransform().alive() || me.inMovingPlat() { return; }
    S.armed.set(false);
    S.until.set(engine::time() + 30.0);
    put(me);
    show();
}
fn put(me: PlayerControl) {
    me.NetTransform().RpcSnapTo(S.at.get());
    let moved = tor::Chameleon::lastMoved();
    if !moved.is_null() { moved.remove(&me.PlayerId()); }
}
fn waiting() -> bool { S.armed.get() && SLEEPWALKER.mine() }
patch! { OVER = ExileController::M_WrapUp, (this: ExileController); while { waiting() } postfix @LAST { snap(); } }
patch! { OVER_AIRSHIP = AirshipExileController::M_WrapUpAndSpawn, (this: AirshipExileController) -> (r: Obj); while { waiting() } postfix @LAST { snap(); } }
patch! { CHOSEN = SpawnInMinigame::M_Close, (this: SpawnInMinigame); while { SLEEPWALKER.mine() } postfix {
    if S.armed.get() { snap(); } else if engine::time() < S.until.get() { if let Some(me) = now::me() { put(me); show(); } }
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { SLEEPWALKER.active() } postfix { awake(); stop(); } }

// ---- a black screen that opens, and where he is

const DARK: f32 = 0.35;
const OPENS: f32 = 0.9;
const READ: f32 = 3.0;
struct Waking { black: Gc<SpriteRenderer>, text: Gc<TextMeshPro>, since: f32 }
static WAKING: MainCell<RefCell<Option<Waking>>> = MainCell::new(RefCell::new(None));
fn stop() { if let Some(w) = WAKING.take() { if w.black.alive() { UObject::Destroy(w.black.gameObject()); } if w.text.alive() { UObject::Destroy(w.text.gameObject()); } } }
fn show() {
    stop();
    let Some(hud) = now::hud().filter(|h| h.FullScreen().alive()) else { return };
    let black = instantiate(hud.FullScreen(), hud.transform());
    black.gameObject().set_name("SleepwalkerWakeOverlay");
    stream::hide(black.gameObject());
    black.gameObject().SetActive(true);
    black.set_enabled(true);
    black.set_color(Color::BLACK);
    let mut text = TextMeshPro::NULL;
    if let Some(l) = hud.KillButton().live().and_then(|b| b.cooldownTimerText().live()) {
        text = instantiate(l, hud.transform());
        text.gameObject().set_name("SleepwalkerWakeText");
        stream::hide(text.gameObject());
        text.set_text(&match room(S.at.get()) { Some(r) => trf("uc.ui.sleepwalker.wake", &[&r]), None => tr("uc.ui.sleepwalker.wake_nowhere") });
        text.set_enableWordWrapping(false);
        text.transform().set_localScale(v3(0.5, 0.5, 0.5));
        text.transform().set_localPosition(text.transform().localPosition() + v3(0.0, 2.0, -69.0));
        text.set_color(PEACH.alpha(0.0));
        text.gameObject().SetActive(true);
    }
    *WAKING.borrow_mut() = Some(Waking { black: Gc::new(black), text: Gc::new(text), since: engine::time() });
}
every_frame! { OPEN; while { WAKING.borrow().is_some() } {
    let (black, text, t) = { let w = WAKING.borrow(); let Some(w) = w.as_ref() else { return }; (w.black.get(), w.text.get(), engine::time() - w.since) };
    if black.alive() {
        let k = 1.0 - ((t - DARK) / OPENS).clamp(0.0, 1.0);
        if k > 0.0 { black.set_color(Color::BLACK.alpha(k * k)); } else { UObject::Destroy(black.gameObject()); }
    }
    if text.alive() { text.set_color(PEACH.alpha((t / 0.5).min(1.0) * (1.0 - ((t - (READ - 0.7)) / 0.7).clamp(0.0, 1.0)))); }
    if t >= READ { stop(); }
} }

il2::on_test! {
    // sleepwalk: the host sends him now; sleepwalk <n>: that many places, how many of them the old test (without the flood) would have lost
    "sleepwalk" => |a| {
        if let Some(n) = a.first().and_then(|x| x.parse::<usize>().ok()) {
            let l: Vec<_> = (0..n).filter_map(|_| place()).collect();
            let rooms: BTreeSet<_> = l.iter().filter_map(|p| room(*p)).collect();
            let table = ShipStatus::Instance().MeetingSpawnCenter();
            return format!("{} places in {rooms:?}, nearest to the table {:.1}", l.len(), l.iter().map(|p| p.distance(table)).fold(f32::MAX, f32::min));
        }
        send_to_bed("test");
        let at = now::me().map(|m| m.GetTruePosition()).unwrap_or_default();
        format!("mine {} armed {} to {:?} now at {at:?}", SLEEPWALKER.mine(), S.armed.get(), S.at.get())
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Two halves of a field with a wall in the middle.
    #[test]
    fn walls_stop_the_flood() {
        let wall = |a: Vector2, b: Vector2| (a.x - 5.0) * (b.x - 5.0) < 0.0;
        let r = Reach::flood(Vector2::ZERO, v2(10.0, 10.0), &[v2(1.0, 1.0)], |p| p.y < 9.0, wall).unwrap();
        assert!(r.has(v2(4.4, 8.0), wall) && !r.has(v2(5.4, 8.0), wall) && !r.has(v2(20.0, 1.0), wall));
        assert!(r.has(v2(2.0, 9.2), wall), "next to a square that was reached");
        assert!(!r.has(v2(2.0, 9.8), wall));
        assert!(Reach::flood(Vector2::ZERO, v2(10.0, 10.0), &[v2(1.0, 9.5)], |p| p.y < 9.0, wall).is_none());
    }
}
