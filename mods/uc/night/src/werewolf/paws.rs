//! The footprints of the beast that the Detective sees are paws, always black. A print is made anew when its time jumps up: The Other Roles uses the
//! same few objects again and again.
use super::{is_wolf, WEREWOLF};
use tor::FootprintHolder;
use uc_base::prelude::*;

static PAW: Icon = Icon::new(asset!("werewolf_pawprint.png"), 600.0);
/// By the renderer of the print: is it a paw, how long does it still live.
static SEEN: MainCell<RefCell<BTreeMap<usize, (bool, f32)>>> = MainCell::new(RefCell::new(BTreeMap::new()));
static FOOT: MainCell<Held<Sprite>> = MainCell::new(Held::new(Sprite::NULL));
il2::late_frame! { PRINTS @2; while { WEREWOLF.active() && is_wolf() || !SEEN.borrow().is_empty() } {
    let holder = FootprintHolder::_instance();
    if holder.is_null() { return SEEN.borrow_mut().clear(); }
    let mut seen = SEEN.borrow_mut();
    let mut there = BTreeSet::new();
    for f in holder._activeFootprints().to_vec() {
        let Some(r) = f.Renderer().live() else { continue };
        let (key, life) = (r.0 as usize, f.Lifetime());
        there.insert(key);
        let old = seen.get(&key).copied();
        let mut paw = old.is_some_and(|o| o.0);
        if old.is_none_or(|o| life > o.1 + 0.01) {
            if !paw && !FOOT.get().alive() { FOOT.set(r.sprite()); }
            let was = std::mem::replace(&mut paw, is_wolf() && WEREWOLF.is(f.Owner()));
            if paw { r.set_sprite(PAW.get()); } else if was && FOOT.get().alive() { r.set_sprite(FOOT.get()); }
        }
        seen.insert(key, (paw, life));
        if paw { let a = r.color().a; if a > 0.0 { r.set_color(Color::rgb(0.02, 0.02, 0.02).alpha(a)); } }
    }
    // a paw that rests is remembered until it is used again, a foot need not be
    seen.retain(|k, v| there.contains(k) || v.0);
} }
on_load! { round::on_clear("Pawprints", || SEEN.borrow_mut().clear()); }
