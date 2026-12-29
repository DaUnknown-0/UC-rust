//! While one of our menus is open, the game's own buttons under it do nothing. All mods share one list of open menus through
//! the AppDomain: every blocking canvas of `ui::canvas` is in it, other mods add theirs. A menu counts while it is alive,
//! active and its canvas enabled.
use super::now;
use game::*;
use il2::host::{data, set_data};
use il2::prelude::*;
use std::cell::OnceCell;
use tor::List_GameObject;

struct Roots { key: &'static str, list: MainCell<OnceCell<List_GameObject>> }
static MENUS: Roots = Roots { key: "TORMods.ModalRoots", list: MainCell::new(OnceCell::new()) };
/// These block only clicks, not the keyboard and not walking.
static CLICK: Roots = Roots { key: "TORMods.ClickBlockRoots", list: MainCell::new(OnceCell::new()) };
impl Roots {
    fn list(&self) -> &List_GameObject {
        self.list.get_or_init(|| {
            let d = data(self.key);
            if d.is("System.Collections.Generic.List{UnityEngine.GameObject}") { return List_GameObject(d); }
            let l = List_GameObject(thunk!("new|System.Collections.Generic.List{UnityEngine.GameObject}|" => Managed));
            set_data(self.key, &l.0);
            l
        })
    }
    fn add(&self, root: GameObject) { if root.alive() && !self.list().to_vec().iter().any(|g| g.same(root)) { self.list().add(&root); } }
    fn open(&self, except: GameObject) -> bool {
        let l = self.list();
        if l.len() == 0 { return false; }
        let mut open = false;
        for (i, g) in l.to_vec().into_iter().enumerate().rev() {
            if !g.alive() { l.remove_at(i); continue; }
            if g.same(except) || !g.activeInHierarchy() { continue; }
            let c = g.get::<Canvas>();
            if c.alive() && !c.enabled() { continue; }
            open = true;
        }
        open
    }
}
pub fn add(root: GameObject) { MENUS.add(root); FRAME.set((-1, false)); }
pub fn add_click_only(root: GameObject) { CLICK.add(root) }

static FRAME: MainCell<Cell<(i32, bool)>> = MainCell::new(Cell::new((-1, false)));
/// Is any menu open? Looked up once per frame.
pub fn any_open() -> bool {
    let f = engine::frame_count();
    if FRAME.get().0 != f { FRAME.set((f, MENUS.open(GameObject::NULL))); }
    FRAME.get().1
}
pub fn clicks_blocked() -> bool { any_open() || CLICK.open(GameObject::NULL) }
/// Any menu apart from this one.
pub fn other_open(except: GameObject) -> bool { MENUS.open(except) || CLICK.open(except) }

/// The list is one for all our mods, so one of them is enough to watch it.
fn first() -> bool { il2::share::claim("modal.watch/1") }
patch! { DOWN = PassiveButton::M_ReceiveClickDown, (this: PassiveButton); when { first() } prefix { if clicks_blocked() { Skip } else { Run } } }
patch! { UP = PassiveButton::M_ReceiveClickUp, (this: PassiveButton); when { first() } prefix { if clicks_blocked() { Skip } else { Run } } }
patch! { REPEAT = PassiveButton::M_ReceiveRepeatDown, (this: PassiveButton); when { first() } prefix { if clicks_blocked() { Skip } else { Run } } }
patch! { HOTKEYS = KeyboardJoystick::M_HandleHud, (); when { first() } prefix { if any_open() { Skip } else { Run } } }
patch_tor! { ABILITY = tor::CustomButton::M_onClickEvent, (this: tor::CustomButton); when { first() } prefix { if any_open() { Skip } else { Run } } }

static FROZE: MainCell<Cell<bool>> = MainCell::new(Cell::new(false));
// Mouse control walked the player towards a click on a menu.
every_frame! { STAND_STILL; when { first() } {
    let Some(me) = now::me() else { FROZE.set(false); return };
    if any_open() { if me.moveable() { me.set_moveable(false); FROZE.set(true); } }
    else if FROZE.replace(false) && !now::meeting_or_exile() { me.set_moveable(true); }
} }
