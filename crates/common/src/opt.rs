//! Options in the lobby settings. Real options of The Other Roles, created and saved by it.
//! ```ignore
//! static ON: Opt = Opt::new();
//! static LIMIT: Opt = Opt::new();
//! pub fn create_options() {
//!     ON.on_off(1396, Kind::General, "Kill Feed For Ghosts", false, With { header: true, ..With::NONE });
//!     LIMIT.number(1397, Kind::General, "Limit", 10.0, 0.0, 30.0, 2.5, With { parent: Some(ON.opt()), ..With::NONE });
//!     ON.title("ff.opt.killfeed");           // translated title
//! }
//! if ON.bool() && x < LIMIT.num() { .. }     // 15 ns
//! ```
use super::loc;
use il2::host;
use il2::prelude::*;
use std::cell::OnceCell;
pub use tor::CustomOption_CustomOptionType as Kind;
use tor::CustomOption;

type Gate = fn(i32) -> bool;
struct Data { opt: CustomOption, id: i32, default: i32, numbers: Vec<f32>, gate: Option<Gate> }
pub struct Opt { data: MainCell<OnceCell<Data>>, always: MainCell<Cell<bool>> }
/// The optional arguments of CustomOption.Create.
#[derive(Clone, Copy)]
pub struct With<'a> { pub parent: Option<&'a CustomOption>, pub header: bool, pub heading: &'a str, pub on_change: Option<fn()>, pub inverted: bool }
impl With<'_> { pub const NONE: With<'static> = With { parent: None, header: false, heading: "", on_change: None, inverted: false }; pub const HEADER: With<'static> = With { header: true, ..With::NONE }; }

static GATE: MainCell<Cell<Option<(u32, Gate)>>> = MainCell::new(Cell::new(None));
/// For the options the mod that is loading creates from now on, asked before one is read: may its value be used, or does the default count?
/// Options marked `always` are exempt.
pub fn gate(may_use: Gate) { GATE.set(Some((host::plugin(), may_use))) }

/// Mod, id, option.
static ALL: MainCell<RefCell<Vec<(u32, i32, *const Opt)>>> = MainCell::new(RefCell::new(Vec::new()));
/// An option of this mod by its id, for the packages that read options of others. None when it was not created.
pub fn by_id(id: i32) -> Option<&'static Opt> {
    let l = ALL.borrow();
    // every Opt is a static
    l.iter().find(|o| o.1 == id).map(|o| unsafe { &*o.2 })
}

/// All options of a mod (`host::plugin()` while it loads, `mods::plugin_of(module_path!())` later).
pub fn of(plugin: u32) -> Vec<&'static Opt> { ALL.borrow().iter().filter(|o| o.0 == plugin).map(|o| unsafe { &*o.2 }).collect() }

/// Options made without `Opt`.
static BARE: MainCell<RefCell<Vec<(u32, i32)>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn made(id: i32) { listed(); BARE.borrow_mut().push((host::plugin(), id)); }
crate::listeners! {
    /// The options of a mod: name of the loader, ids.
    fn owned() -> Vec<(String, Vec<i32>)>;
}
/// The first option of this DLL tells the others that there are some.
fn listed() { static ONCE: MainCell<Cell<bool>> = MainCell::new(Cell::new(false)); if !ONCE.replace(true) { owned::add(ours); } }
fn ours() -> Vec<(String, Vec<i32>)> {
    il2::mods::loaded().into_iter().map(|(name, plugin)| (name.to_string(), ALL.borrow().iter().filter(|o| o.0 == plugin).map(|o| o.1).chain(BARE.borrow().iter().filter(|o| o.0 == plugin).map(|o| o.1)).collect())).collect()
}
/// Whose option is it, as long as everything is in Rust: The Other Roles first, then every mod that has some, by name. With mods in C# their
/// static fields have to be looked through.
pub fn owners() -> Vec<(String, Vec<i32>)> {
    let holder = il2::own::statics_of("TheOtherRoles.CustomOptionHolder").into_iter().filter(|(_, v)| v.is("TheOtherRoles.CustomOption"));
    let mut all = vec![("TheOtherRoles".to_string(), holder.map(|(_, v)| CustomOption(v).id()).collect::<Vec<_>>())];
    let mut mods: Vec<_> = owned::tell().into_iter().flatten().filter(|m| !m.1.is_empty()).collect();
    mods.sort_by_key(|m| m.0.to_lowercase());
    all.extend(mods);
    all
}

fn change(w: &With) -> Managed {
    let Some(f) = w.on_change else { return Managed::NULL };
    extern "C" fn go(f: usize) { let f: fn() = unsafe { core::mem::transmute(f) }; if let Err(e) = guard(f) { error!("option change: {e}"); } }
    host::action(go, f as usize)
}
impl Opt {
    pub const fn new() -> Self { Self { data: MainCell::new(OnceCell::new()), always: MainCell::new(Cell::new(false)) } }
    fn keep(&self, id: i32, opt: CustomOption, numbers: Vec<f32>) {
        let default = opt.defaultSelection();
        let me = host::plugin();
        let gate = GATE.get().filter(|g| g.0 == me).map(|g| g.1);
        if self.data.set(Data { opt, id, default, numbers, gate }).is_err() { error!("option {id} created twice"); }
        listed();
        ALL.borrow_mut().push((me, id, self));
    }
    pub fn on_off(&self, id: i32, kind: Kind, name: &str, default: bool, w: With) {
        let o = CustomOption::Create_Int32_CustomOptionType_String_Boolean_CustomOption_Boolean_Action_String_Boolean(id, kind, name, default, w.parent.unwrap_or(&CustomOption::NULL), w.header, &change(&w), w.heading, w.inverted);
        self.keep(id, o, Vec::new());
    }
    pub fn number(&self, id: i32, kind: Kind, name: &str, default: f32, min: f32, max: f32, step: f32, w: With) {
        let o = CustomOption::Create_Int32_CustomOptionType_String_Single_Single_Single_Single_CustomOption_Boolean_Action_String_Boolean(id, kind, name, default, min, max, step, w.parent.unwrap_or(&CustomOption::NULL), w.header, &change(&w), w.heading, w.inverted);
        // the same loop as in The Other Roles, so that the values are the same to the last bit
        let mut numbers = Vec::new();
        let mut s = min;
        while s <= max { numbers.push(s); s += step; }
        self.keep(id, o, numbers);
    }
    pub fn choice(&self, id: i32, kind: Kind, name: &str, values: &[&str], w: With) {
        let list = tor::Array_Str::of(values);
        let o = CustomOption::Create(id, kind, name, &list, w.parent.unwrap_or(&CustomOption::NULL), w.header, &change(&w), w.heading, w.inverted);
        self.keep(id, o, values.iter().map(|v| v.parse().unwrap_or(0.0)).collect());
    }
    /// `choice` with a list that The Other Roles already has (`CustomOptionHolder::rates()`).
    pub fn choice_list(&self, id: i32, kind: Kind, name: &str, list: &tor::Array_Str, w: With) {
        let o = CustomOption::Create(id, kind, name, list, w.parent.unwrap_or(&CustomOption::NULL), w.header, &change(&w), w.heading, w.inverted);
        self.keep(id, o, Vec::new());
    }
    /// `choice` that starts with another value than the first (the constructor of CustomOption, `Create` cannot do that).
    pub fn choice_from(&self, id: i32, kind: Kind, name: &str, values: &[&str], default: usize, w: With) {
        let list = tor::Array_Managed::texts(values);
        self.construct(id, kind, name, &list, &if il2::own::active() { il2::own::Value::text(Str::new(values[default])) } else { Managed::text(values[default]) }, values.iter().map(|v| v.parse().unwrap_or(0.0)).collect(), w);
    }
    /// `number` with a list of its own instead of min, max and step.
    pub fn number_from(&self, id: i32, kind: Kind, name: &str, values: &[f32], default: usize, w: With) {
        if il2::own::active() { return self.construct(id, kind, name, &tor::Array_Managed::made(values.iter().map(|v| il2::own::Value::Float(*v).object())), &il2::own::Value::Float(values[default]).object(), values.to_vec(), w); }
        let list = thunk!("new|System.Collections.Generic.List{System.Object}|" => Managed);
        for v in values { thunk!("call|System.Collections.Generic.List{System.Object}|Add" => (), &list => &Managed, &Managed::float(*v) => &Managed); }
        let list = thunk!("call|System.Collections.Generic.List{System.Object}|ToArray" => tor::Array_Managed, &list => &Managed);
        self.construct(id, kind, name, &list, &Managed::float(values[default]), values.to_vec(), w);
    }
    fn construct(&self, id: i32, kind: Kind, name: &str, list: &tor::Array_Managed, default: &Managed, numbers: Vec<f32>, w: With) {
        self.keep(id, CustomOption::new(id, kind, name, list, default, w.parent.unwrap_or(&CustomOption::NULL), w.header, &change(&w), w.heading, w.inverted), numbers);
    }
    /// Not a rule: works whatever the host has (communication, display).
    pub fn always(&self) { self.always.set(true) }
    /// Translated title, kept up to date when the language changes.
    pub fn title(&self, key: &'static str) { loc::bind_title(self.opt(), key) }
    /// Translated values: one key with a "|" list, or one key per value.
    pub fn values(&self, keys: &'static [&'static str]) { loc::bind_values(self.opt(), keys) }

    fn data(&self) -> &Data { self.data.get().expect("option used before it was created") }
    pub fn created(&self) -> bool { self.data.get().is_some() }
    /// For `With { parent }` and direct access.
    pub fn opt(&self) -> &CustomOption { &self.data().opt }
    pub fn id(&self) -> i32 { self.data().id }
    /// The chosen index; the default while the gate is closed. 0 before the option exists.
    pub fn sel(&self) -> i32 { let Some(d) = self.data.get() else { return 0 }; if self.always.get() || d.gate.is_none_or(|g| g(d.id)) { d.opt.selection() } else { d.default } }
    pub fn bool(&self) -> bool { self.sel() > 0 }
    pub fn num(&self) -> f32 { let i = self.sel(); self.data.get().and_then(|d| d.numbers.get(i as usize).copied()).unwrap_or(0.0) }
    /// getQuantity: index + 1
    pub fn qty(&self) -> i32 { self.sel() + 1 }
}
