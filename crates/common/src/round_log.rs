//! Log lines that would tell a secret (roles, who just died) wait until the round is over. Freeplay counts as "no round".
use super::now;
use il2::log;
use il2::prelude::*;

const LIMIT: usize = 3000;
static KEPT: MainCell<RefCell<(Vec<(&'static str, String)>, u32)>> = MainCell::new(RefCell::new((Vec::new(), 0)));

/// `rlog!("...")`: like `info!`, but held back while a round runs.
#[macro_export]
macro_rules! rlog { ($($a:tt)*) => { $crate::round_log::info(module_path!(), format!($($a)*)) }; }
pub fn info(path: &'static str, text: String) {
    if !(now::started() && !now::free_play()) { flush(); log::from(path, log::INFO, &text); return; }
    let mut k = KEPT.borrow_mut();
    if k.0.len() >= LIMIT { k.1 += 1; return; }
    let at = kit::Clock::now().time();
    k.0.push((path, format!("({at}) {text}")));
}
crate::listeners! { fn ends(); }
il2::on_load! { ends::add(flush); }
/// The round is over: every mod writes what it kept.
pub fn over() { ends::tell(); }
/// Writes what was kept. The next line outside a round does it as well.
pub fn flush() {
    let (lines, lost) = KEPT.take();
    for (path, l) in lines { log::from(path, log::INFO, &l); }
    if lost > 0 { info!("({lost} more lines of the last round were not kept)"); }
}
