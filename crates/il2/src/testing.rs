//! Commands for test games, by the word `do` in a plan (tools/plans): `do uc role beacon 0`, or `do tormods ...` for every mod that knows it. They are only in FAST builds
//! (debug assertions), a released DLL answers nothing.
//! ```ignore
//! il2::on_test! { "beacon_radius" => |a| format!("{}", RADIUS.num()); }      // at top level; a: the words after the name
//! ```
use crate::MainCell;
use core::cell::RefCell;

pub type Command = fn(&[&str]) -> String;
static ALL: MainCell<RefCell<Vec<(&'static str, Command, &'static str)>>> = MainCell::new(RefCell::new(Vec::new()));
static ONLY: MainCell<RefCell<Vec<(&'static str, fn() -> bool)>>> = MainCell::new(RefCell::new(Vec::new()));
pub fn add(name: &'static str, f: Command, module: &'static str) { ALL.borrow_mut().push((name, f, module)) }
/// The commands of these crates (`atlas_`) only while `here` holds: a crate that is in several DLLs answers from the one it is at work in.
pub fn only(crates: &'static str, here: fn() -> bool) { ONLY.borrow_mut().push((crates, here)) }
pub fn run(line: &str) -> String {
    let words: Vec<&str> = line.split_whitespace().collect();
    let Some((name, rest)) = words.split_first() else { return "nothing asked".into() };
    let f = ALL.borrow().iter().find(|c| c.0 == *name).map(|c| (c.1, c.2));
    if f.is_some_and(|f| ONLY.borrow().iter().any(|o| f.1.starts_with(o.0) && !(o.1)())) { return "not here".into(); }
    match f { None => format!("no command {name}, there are: {}", ALL.borrow().iter().map(|c| c.0).collect::<Vec<_>>().join(" ")), Some((f, _)) => crate::hook::guard(|| f(rest)).unwrap_or_else(|e| format!("FAILED: {e}")) }
}
#[macro_export]
macro_rules! on_test { ($($name:literal => $f:expr;)*) => { #[cfg(debug_assertions)] $crate::on_load! { $($crate::testing::add($name, $f, module_path!());)* } }; }
