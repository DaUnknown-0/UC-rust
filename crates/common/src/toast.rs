//! A short line at the top of the screen ("saved", "delivered"). The newest wins, it fades out after a few seconds.
use super::ui;
use game::*;
use il2::prelude::*;

struct Toast { root: Gc<GameObject>, group: Gc<CanvasGroup>, label: Gc<TextMeshProUGUI>, at: f32, seconds: f32 }
static T: MainCell<RefCell<Option<Toast>>> = MainCell::new(RefCell::new(None));

pub fn info(text: &str) { show(text, ui::TEXT, 4.5) }
pub fn good(text: &str) { show(text, ui::GOOD, 4.5) }
pub fn warn(text: &str) { show(text, ui::WARN, 4.5) }
pub fn show(text: &str, color: Color, seconds: f32) {
    let mut t = T.borrow_mut();
    if !t.as_ref().is_some_and(|t| t.root.get().alive()) { *t = Some(build()); }
    let t = t.as_mut().unwrap();
    ui::set_text(*t.label, text);
    t.label.set_color(color);
    (t.at, t.seconds) = (engine::real_time(), seconds);
    t.root.get().SetActive(true);
    t.group.set_alpha(1.0);
}
fn build() -> Toast {
    let root = ui::canvas("UnknownsFeedbackToast", 32000, false);
    let group = root.add::<CanvasGroup>();
    group.set_blocksRaycasts(false);
    group.set_interactable(false);
    let panel = ui::panel(root, v2(1100.0, 84.0), v2(0.5, 1.0), v2(0.5, 1.0), v2(0.0, -24.0));
    let label = ui::label(panel, "", 24.0, ui::TEXT, [Vector2::ZERO, Vector2::ONE, v2(0.5, 0.5)], Vector2::ZERO, v2(-40.0, -16.0), TextAlignmentOptions::Center);
    label.set_overflowMode(TextOverflowModes::Ellipsis);
    root.SetActive(false);
    Toast { root: Gc::new(root), group: Gc::new(group), label: Gc::new(label), at: 0.0, seconds: 0.0 }
}
every_frame! { TICK @8; {
    let t = T.borrow();
    let Some(t) = &*t else { return };
    if !engine::active_self(t.root.get()) { return; }
    stay();
    let age = engine::real_time() - t.at;
    if age > t.seconds + 0.6 { t.root.get().SetActive(false); }
    else if age > t.seconds { t.group.set_alpha(1.0 - (age - t.seconds) / 0.6); }
} }
