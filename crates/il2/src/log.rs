//! Lines in the BepInEx log, under the mod's own name.
use crate::host;
fn put(plugin: u32, level: u32, text: &str) { if let Some(h) = host::api() { unsafe { (h.log)(plugin, level, text.as_ptr(), text.len() as i32) } } }
pub const ERROR: u32 = 2;
pub const WARNING: u32 = 4;
pub const INFO: u32 = 16;
/// `path`: the module that speaks, it decides the name of the mod in front of the line.
#[cold]
pub fn from(path: &str, level: u32, text: &str) { put(crate::mods::plugin_of(path), level, text) }
pub fn info(text: &str) { put(host::plugin(), INFO, text) }
pub fn warn(text: &str) { put(host::plugin(), WARNING, text) }
pub fn error(text: &str) { put(host::plugin(), ERROR, text) }
#[macro_export] macro_rules! info { ($($t:tt)*) => { $crate::log::from(module_path!(), $crate::log::INFO, &format!($($t)*)) } }
#[macro_export] macro_rules! warning { ($($t:tt)*) => { $crate::log::from(module_path!(), $crate::log::WARNING, &format!($($t)*)) } }
#[macro_export] macro_rules! error { ($($t:tt)*) => { $crate::log::from(module_path!(), $crate::log::ERROR, &format!($($t)*)) } }
