//! The Manipulator (Impostor): for some seconds the admin table shows people where nobody is, and vitals show the dead as alive. Impostors
//! see the truth. Every client works the lie out from the same number, so all see the same one.
use uc_base::prelude::*;
use tor::AdminPanelPatch;

pub static MANIPULATOR: Role = Role::new(Def { key: "manipulator", module: 210, draft: 215, gate: |draft| draft || anything(), on_set: |_, _| UNTIL.set(0.0), on_reset: || { UNTIL.set(0.0); LIED.set(false); }, on_message: receive, ..Def::IMPOSTOR });
static COOLDOWN: Opt = Opt::new();
static SECONDS: Opt = Opt::new();
static ADMIN: Opt = Opt::new();
static VITALS: Opt = Opt::new();
static WARP: Cue = Cue::new("manipulator_warp", asset!("manipulator_warp.ogg"));
static END: Cue = Cue::new("manipulator_end", asset!("manipulator_end.ogg"));
static ICON: Icon = Icon::new(asset!("manipulator_fake.png"), 115.0);
static LOOP: Frames = art::frames("anim.manipulator_fake_f", 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || { let (seed, s) = (Random::Range_Int32_Int32(i32::MIN, i32::MAX), SECONDS.num()); MANIPULATOR.send(LIE, |w| { w.Write_Int32(seed); w.Write_Single(s); }); lie(seed, s); },
    shown: || MANIPULATOR.mine_alive() && anything(), usable: || buttons::i_can_move() && !lying(), icon: Some(&ICON), frames: Some(&LOOP), at: Grid::upperRowLeft, key: KeyCode::F, text: "uc.ui.manipulator.button_fake",
    cooldown: || COOLDOWN.num(), effect: Some((|| SECONDS.num(), || ())), ..Spec::NONE
});
const LIE: u8 = 1;
static UNTIL: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
static SEED: MainCell<Cell<i32>> = MainCell::new(Cell::new(0));
/// He heard the start of the lie and still has to hear the end.
static LIED: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));

pub fn create_options() {
    MANIPULATOR.options(1590, 6.0);
    let k = Kind::Impostor;
    COOLDOWN.number(1592, k, "Manipulation Cooldown", 30.0, 10.0, 60.0, 2.5, MANIPULATOR.below());
    SECONDS.number(1593, k, "Manipulation Duration", 12.0, 5.0, 30.0, 1.0, MANIPULATOR.below());
    ADMIN.on_off(1594, k, "Admin Table Shows Fake Positions", true, MANIPULATOR.below());
    VITALS.on_off(1595, k, "Vitals Shows Dead Players As Alive", true, MANIPULATOR.below());
    BUTTON.open();
}
/// The Fungle has no admin table; The Skeld, Mira HQ and its mirror no vitals.
fn anything() -> bool {
    let o = GameOptionsManager::Instance().currentNormalGameOptions();
    let map = if o.is_null() { 2 } else { o.MapId() };
    ADMIN.bool() && map != 5 || VITALS.bool() && !matches!(map, 0 | 1 | 3)
}
fn lying() -> bool { MANIPULATOR.active() && engine::time() < UNTIL.get() }
fn fooled() -> bool { lying() && !now::me().is_some_and(role::is_impostor) }
fn receive(_: u8, r: MessageReader, sender: PlayerControl) {
    let (seed, seconds) = (r.ReadInt32(), r.ReadSingle());
    if net::require_owner_or_host(sender, MANIPULATOR.holder().unwrap_or(PlayerControl::NULL), "Manipulator") { lie(seed, seconds); }
}
fn lie(seed: i32, seconds: f32) {
    SEED.set(seed);
    UNTIL.set(engine::time() + seconds);
    if MANIPULATOR.mine() { WARP.play_private(0.7); LIED.set(true); glitch(); }
}
il2::every_frame! { OVER @16; while { LIED.get() } { if !lying() { LIED.set(false); if MANIPULATOR.mine() { END.play_private(0.8); } } } }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { MANIPULATOR.active() } postfix { UNTIL.set(0.0); } }

/// Which area each of the `people` seems to be in: the same for everybody, another picture every four seconds.
fn places_of(people: usize, areas: usize, seed: i32) -> impl Iterator<Item = usize> { (0..people as i32).map(move |i| ((fx::hash(seed.wrapping_add(i.wrapping_mul(7919))) * areas as f32) as usize).min(areas - 1)) }
patch! { ADMIN_TABLE = MapCountOverlay::M_Update, (this: MapCountOverlay); while { fooled() } prefix @FIRST {
    static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
    let Some(me) = now::me().filter(|_| ADMIN.bool()) else { return Run };
    if me.myTasks().iter().any(|t| t.alive() && t.TaskType() == TaskTypes::FixComms) { return Run; }
    this.set_timer(0.0);
    let t = engine::time();
    if (t..t + 0.1).contains(&NEXT.get()) { return Skip; }
    NEXT.set(t + 0.1);
    if this.isSab() { this.set_isSab(false); this.BackgroundColor().SetColor(Color::rgb(0.0, 1.0, 0.0)); this.SabotageText().gameObject().SetActive(false); }
    let areas = this.CountAreas();
    if areas.is_empty() { return Skip; }
    let mut counts = vec![0; areas.len()];
    let mut people = now::players().into_iter().filter(|p| net::alive(*p)).count();
    // where he stands himself has to be right
    if this.showLivePlayerPosition() && net::alive(me) {
        let (at, rooms) = (me.GetTruePosition(), ShipStatus::Instance().AllRooms());
        let own = areas.iter().position(|a| rooms.iter().any(|r| r.alive() && r.RoomId() == a.RoomType() && r.roomArea().live().is_some_and(|c| c.OverlapPoint(at))));
        if let Some(i) = own { counts[i] = 1; people -= 1; }
    }
    if this.includeDeadBodies() { people += places::bodies().len(); }
    let seed = SEED.get() ^ (((UNTIL.get() - t) / 4.0) as i32).wrapping_mul(486_187_739);
    for i in places_of(people, areas.len(), seed) { counts[i] += 1; }
    // the colours The Other Roles gives a Hacker would tell the truth
    let colors = AdminPanelPatch::players();
    if !colors.is_null() { colors.clear(); }
    for (a, n) in areas.iter().zip(counts) { a.UpdateCount(n); }
    Skip
} }
patch! { VITALS_LIE = VitalsMinigame::M_Update, (this: VitalsMinigame); while { fooled() } postfix {
    if !VITALS.bool() || this.vitals().is_null() { return; }
    let healthy = this.PanelPrefab().live().and_then(|p| p.Background().live());
    for p in this.vitals().iter().filter(|p| p.alive() && p.IsDead() && p.PlayerInfo().live().is_some_and(|d| !d.Disconnected())) {
        p.SetAlive();
        if let (Some(h), Some(b)) = (healthy, p.Background().live()) { b.set_sprite(h.sprite()); }
    }
} }

/// Around him, for himself only.
fn glitch() {
    let Some(me) = now::me() else { return };
    let sprite: fn(usize) -> Sprite = |i| if i % 3 == 0 { fx::streak() } else { fx::spark() };
    fx::burst(fx::Burst { name: "ManipulatorGlitch", at: me.GetTruePosition(), life: 0.6, count: 16, sprite, additive: true, private: true, follow: Some(me.transform()), ..fx::Burst::NONE }, |parts, t, seed| for (n, p) in parts.iter().enumerate() {
        let i = n as i32;
        let (u, v, jitter) = (fx::hash(seed + i), fx::hash(seed + i * 7 + 3), fx::hash(seed + i * 13 + ((t * 14.0) as i32 + i) * 91));
        let (a, r) = (u * std::f32::consts::TAU + t * (6.0 + v * 4.0), 0.26 + 0.20 * v + (jitter - 0.5) * 0.16);
        p.at(v3(a.cos() * r, a.sin() * r * 0.8 + 0.15, 0.0));
        if n % 3 == 0 { p.stretch(0.26 * (1.0 - t * 0.3), 0.06); p.turn(jitter * 360.0); } else { p.scale((0.13 + 0.09 * v) * (1.0 - t * 0.4)); }
        let flicker = (engine::time() * 20.0 + n as f32 * 2.3).sin().abs();
        p.tint(Color::rgb(0.95, 0.25, 0.3).lerp(Color::rgb(0.62, 0.3, 0.95), u).alpha((1.0 - t) * (0.5 + 0.5 * flicker)));
    });
}
il2::on_test! { "lie" => |a| {
    // lie [start]: also fools the local Impostor, to look at the admin table
    if a.first() == Some(&"start") { lie(4711, 30.0); }
    let areas: Vec<_> = MapCountOverlay_counts();
    format!("lying {} fooled {} counts {areas:?}", lying(), fooled())
}; }
#[allow(non_snake_case)]
fn MapCountOverlay_counts() -> Vec<usize> { UObject::find_all::<MapCountOverlay>(false).iter().filter(|m| m.alive()).flat_map(|m| m.CountAreas().iter().map(|a| a.myIcons().len()).collect::<Vec<_>>()).collect() }

#[cfg(test)]
mod tests {
    #[test]
    fn everybody_somewhere() {
        for seed in [0, 4711, i32::MIN, i32::MAX] {
            let l: Vec<_> = super::places_of(15, 9, seed).collect();
            assert!(l.len() == 15 && l.iter().all(|i| *i < 9));
            assert_eq!(l, super::places_of(15, 9, seed).collect::<Vec<_>>());
        }
        assert_ne!(super::places_of(15, 9, 1).collect::<Vec<_>>(), super::places_of(15, 9, 2).collect::<Vec<_>>());
    }
}
