//! The Surveyor (Crewmate): a small admin table of his own. He marks up to three rooms by standing in them, and a line on his screen says all
//! the time how many others are in there. Nobody else sees any of it, so nothing is sent.
use uc_base::prelude::*;
use tor::Helpers;

pub static SURVEYOR: Role = Role::new(Def { key: "surveyor", module: 226, color: COLOR, draft: 223, on_set: |_, _| forget(), on_reset: forget, ..Def::CREW });
const COLOR: Color = Color::rgb(0.30, 0.80, 0.62);
static ROOMS: Opt = Opt::new();
static COOLDOWN: Opt = Opt::new();
static STAY: Opt = Opt::new();
static ICON: Icon = Icon::new(asset!("surveyor_mark.png"), 115.0);
static BUTTON: Button = Button::new(Spec {
    click: || { mark(); BUTTON.restart(); }, shown: || SURVEYOR.mine_alive(), usable: || buttons::i_can_move() && my_room().is_some_and(|r| !MARKS.borrow().contains(&r)),
    icon: Some(&ICON), at: Grid::lowerRowRight, key: KeyCode::F, text: "uc.ui.surveyor.button", cooldown: || COOLDOWN.num(), first: || 5.0, ..Spec::NONE
});
static MARKS: MainCell<RefCell<Vec<SystemTypes>>> = MainCell::new(RefCell::new(Vec::new()));
static LINE: fx::Note = fx::Note::new("UCSurveyorHud", -1.25, 2.0);

pub fn create_options() {
    SURVEYOR.options(1745, 6.0);
    ROOMS.number(1747, Kind::Crewmate, "Surveyor Marked Rooms", 3.0, 1.0, 3.0, 1.0, SURVEYOR.below());
    COOLDOWN.number(1748, Kind::Crewmate, "Surveyor Mark Cooldown", 15.0, 5.0, 60.0, 2.5, SURVEYOR.below());
    STAY.on_off(1749, Kind::Crewmate, "Marks Stay After A Meeting", true, SURVEYOR.below());
    BUTTON.open();
}
fn forget() { MARKS.borrow_mut().clear(); LINE.hide(); }
/// What the game shows him as the name of the room.
fn my_room() -> Option<SystemTypes> {
    let shown = now::hud().and_then(|h| h.roomTracker().live()).and_then(|t| t.LastRoom().live()).map(|r| r.RoomId()).filter(|r| *r != SystemTypes::Hallway);
    shown.or_else(|| places::room_at(now::me()?.GetTruePosition()))
}
/// One more than allowed pushes the oldest out.
fn mark() {
    let Some(room) = my_room().filter(|r| !MARKS.borrow().contains(r)) else { return };
    let mut marks = MARKS.borrow_mut();
    marks.push(room);
    while marks.len() > ROOMS.num().round() as usize { marks.remove(0); }
    drop(marks);
    Helpers::showFlash(COLOR, 0.5, &trf("uc.ui.surveyor.marked", &[&places::room_name(room)]));
    rlog!("[Surveyor] marked {room:?}.");
}
il2::every_frame! { COUNT @8; while { SURVEYOR.active() } {
    static NEXT: MainCell<Cell<f32>> = MainCell::new(Cell::new(0.0));
    let t = engine::time();
    if t < NEXT.get() && t > NEXT.get() - 1.0 { return; }
    NEXT.set(t + 0.25);
    let marks = MARKS.borrow();
    if marks.is_empty() || !SURVEYOR.mine_alive() || now::meeting_or_exile() { return LINE.hide(); }
    let Some(me) = now::me() else { return };
    let dark = me.myTasks().iter().any(|t| t.alive() && t.TaskType() == TaskTypes::FixComms);
    // like on the admin table a player in a vent does not count
    let others: Vec<_> = if dark { Vec::new() } else { now::players().into_iter().filter(|p| !p.same(me) && net::alive(*p) && !p.inVent()).filter_map(|p| places::room_at(p.GetTruePosition())).collect() };
    let parts: Vec<_> = marks.iter().map(|m| format!("{} <b>{}</b>", places::room_name(*m), if dark { "?".into() } else { others.iter().filter(|r| *r == m).count().to_string() })).collect();
    LINE.show(&parts.join("   "), COLOR);
} }
patch! { MEETING = MeetingHud::M_Start, (this: MeetingHud); while { SURVEYOR.active() } postfix { if !STAY.bool() { MARKS.borrow_mut().clear(); } } }
