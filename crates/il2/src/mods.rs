//! Which mods this DLL holds. Usually several: they share the detours, the windows and the texts, and call each other directly. Every mod still
//! has a loader, a config file and a name in the log of its own; what belongs to whom goes by the name of the crate.
use crate::host;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

/// `name`: the assembly of the loader. `own`: how the names of its crates begin, "" = everything. `load` calls `hook::install_all()`.
pub struct Mod { pub name: &'static str, pub own: &'static [&'static str], pub load: fn() }
impl Mod { fn owns(&self, path: &str) -> bool { self.own.iter().any(|p| path.starts_with(p)) } }

static TABLE: OnceLock<&'static [Mod]> = OnceLock::new();
/// The number BepInEx' side knows a mod by, plus one. 0: not installed or not loaded yet.
static NUMBER: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
/// `rustmod!` names nobody: then the loader says who it is.
static ALONE: OnceLock<String> = OnceLock::new();

pub(crate) fn begin(table: &'static [Mod], name: &str, plugin: u32) -> Result<&'static Mod, String> {
    let table = *TABLE.get_or_init(|| table);
    let i = table.iter().position(|m| m.name.is_empty() || m.name == name).ok_or_else(|| format!("no mod named {name} in here"))?;
    if table[i].name.is_empty() { let _ = ALONE.set(name.into()); }
    NUMBER[i].store(plugin + 1, Relaxed);
    host::set_plugin(plugin);
    Ok(&table[i])
}
/// The mods of this DLL that are loaded: the assembly of the loader and the number.
pub fn loaded() -> Vec<(&'static str, u32)> { TABLE.get().map_or(Vec::new(), |t| t.iter().enumerate().filter_map(|(i, m)| Some((if m.name.is_empty() { ALONE.get().map_or("", String::as_str) } else { m.name }, NUMBER[i].load(Relaxed).checked_sub(1)?))).collect()) }
fn owner(path: &str) -> Option<usize> { TABLE.get()?.iter().position(|m| m.owns(path)) }
/// Is this mod in this DLL, whether it is loaded or not? Without a table (unit tests) every mod is.
pub fn holds(name: &str) -> bool { TABLE.get().is_none_or(|t| t.iter().any(|m| m.name == name)) }
/// Used by several mods, or by none in particular.
pub(crate) fn shared(path: &str) -> bool { owner(path).is_none() }
pub(crate) fn belongs(path: &str, to: &Mod) -> bool { to.owns(path) }
/// The mod a piece of code belongs to; for shared code the one that is loading right now, later the first one.
pub fn plugin_of(path: &str) -> u32 { owner(path).and_then(|i| NUMBER[i].load(Relaxed).checked_sub(1)).unwrap_or_else(host::plugin) }
/// After the start shared code speaks for this mod: the first one that is loaded, The Other Roles only when it is alone.
pub(crate) fn speaker() -> u32 { loaded().iter().filter(|m| m.0 != "TheOtherRoles").map(|m| m.1).min().unwrap_or_else(first) }
/// The smallest number.
pub(crate) fn first() -> u32 { NUMBER.iter().filter_map(|n| n.load(Relaxed).checked_sub(1)).min().unwrap_or(0) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owners() {
        static T: [Mod; 2] = [Mod { name: "A", own: &["aa_", "aux"], load: || () }, Mod { name: "B", own: &["b_"], load: || () }];
        assert!(begin(&T, "C", 4).is_err());
        begin(&T, "B", 5).unwrap();
        // A is not loaded: its code speaks for whoever is there
        assert_eq!((plugin_of("b_base::x"), plugin_of("aa_x::y"), first()), (5, 5, 5));
        begin(&T, "A", 7).unwrap();
        assert_eq!((plugin_of("b_base::x"), plugin_of("aux::y"), plugin_of("common::x"), first()), (5, 7, 7, 5));
        assert!(shared("common::x") && !shared("b_x") && belongs("b_x", &T[1]));
    }
}
