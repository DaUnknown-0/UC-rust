//! A slider for our panels. The panel calls `ui_slider::tick()` every frame while it is open and must not be rebuilt while
//! `ui_slider::dragging()`.
use super::ui;
use game::*;
use il2::prelude::*;
use std::rc::Rc;

pub struct Slider { track: Gc<RectTransform>, fill: Gc<RectTransform>, knob: Gc<RectTransform>, width: f32, value: Cell<f32>, change: Box<dyn Fn(f32)>, release: Box<dyn Fn(f32)> }
static LIVE: MainCell<RefCell<Vec<Rc<Slider>>>> = MainCell::new(RefCell::new(Vec::new()));
static HELD: MainCell<RefCell<Option<Rc<Slider>>>> = MainCell::new(RefCell::new(None));

/// Values from 0 to 1. `change` runs while dragging, `release` once at the end.
#[allow(clippy::too_many_arguments)]
pub fn create(parent: GameObject, top_left: Vector2, width: f32, height: f32, value: f32, color: Color, change: impl Fn(f32) + 'static, release: impl Fn(f32) + 'static) -> Rc<Slider> {
    let r = ((height / 2.0).round_ties_even() as i32).max(2);
    let track = ui::rounded(parent, Color::rgb(0.06, 0.07, 0.10), r);
    track.set_name("SliderTrack");
    let trt = ui::place(track, ui::TOP_LEFT, top_left, v2(width, height));
    let fill = ui::rect(ui::rounded(track, color, r), [v2(0.0, 0.0), v2(0.0, 1.0), v2(0.0, 0.5)]);
    fill.set_anchoredPosition(Vector2::ZERO);
    let k = height + 14.0;
    let kr = (k / 2.0).round_ties_even() as i32;
    let knob = ui::rounded(track, ui::FRAME, kr);
    knob.set_name("SliderKnob");
    let krt = ui::rect(knob, [v2(0.0, 0.5), v2(0.0, 0.5), v2(0.5, 0.5)]);
    krt.set_sizeDelta(v2(k, k));
    ui::inset(ui::rounded(knob, Color::WHITE, kr - 3), 4.0);
    let s = Rc::new(Slider { track: Gc::new(trt), fill: Gc::new(fill), knob: Gc::new(krt), width, value: Cell::new(value.clamp(0.0, 1.0)), change: Box::new(change), release: Box::new(release) });
    s.layout();
    LIVE.borrow_mut().push(s.clone());
    s
}
impl Slider {
    pub fn value(&self) -> f32 { self.value.get() }
    fn layout(&self) {
        let x = self.value.get() * self.width;
        self.fill.set_sizeDelta(v2(x.max(self.track.get().sizeDelta().y), 0.0));
        self.knob.set_anchoredPosition(v2(x, 0.0));
    }
    fn point(&self, mouse: Vector3) -> Option<Vector2> { let mut p = Vector2::ZERO; if RectTransformUtility::ScreenPointToLocalPointInRectangle(self.track.get(), mouse.xy(), Camera::NULL, &mut p) { Some(p) } else { None } }
    fn hit(&self, mouse: Vector3) -> bool { self.point(mouse).is_some_and(|p| p.x >= -18.0 && p.x <= self.width + 18.0 && p.y >= -self.track.get().sizeDelta().y - 18.0 && p.y <= 18.0) }
    fn follow(&self, mouse: Vector3) {
        let Some(p) = self.point(mouse) else { return };
        let v = (p.x / self.width).clamp(0.0, 1.0);
        if (v - self.value.get()).abs() < 1e-6 { return; }
        self.value.set(v);
        self.layout();
        if let Err(e) = guard(|| (self.change)(v)) { warning!("slider: {e}"); }
    }
    fn end(&self) { if let Err(e) = guard(|| (self.release)(self.value.get())) { warning!("slider: {e}"); } }
}
pub fn dragging() -> bool { HELD.borrow().is_some() }
/// Ends a drag at once, for a panel that closes. NULL: whatever is held.
pub fn finish_drag(panel: GameObject) {
    let Some(s) = HELD.borrow().clone() else { return };
    if panel.alive() && s.track.get().alive() && !s.track.get().IsChildOf(panel.transform()) { return; }
    *HELD.borrow_mut() = None;
    s.end();
}
pub fn tick() {
    LIVE.borrow_mut().retain(|s| s.track.get().alive());
    let mouse = Input::mousePosition();
    if !dragging() && Input::GetMouseButtonDown(0) { *HELD.borrow_mut() = LIVE.borrow().iter().find(|s| s.hit(mouse)).cloned(); }
    let Some(s) = HELD.borrow().clone() else { return };
    if s.track.get().alive() && Input::GetMouseButton(0) { s.follow(mouse); } else { finish_drag(GameObject::NULL); }
}
