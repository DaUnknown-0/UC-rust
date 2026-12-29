//! Functions that one package of a mod needs from another, see `ports.rs` in ff-base and uc-base. Inside one DLL, with any type; what one mod
//! asks another goes through `wire.rs`.
#[macro_export]
macro_rules! ports { ($($(#[$m:meta])* fn $n:ident($($a:ident : $t:ty),*) $(-> $r:ty)? = $d:expr;)*) => {
    #[doc(hidden)]
    #[allow(non_upper_case_globals)]
    pub mod slot { use super::*; $(pub static $n: MainCell<Cell<Option<fn($($t),*) $(-> $r)?>>> = MainCell::new(Cell::new(None));)* }
    $($(#[$m])* #[allow(clippy::unused_unit)] pub fn $n($($a: $t),*) $(-> $r)? { match slot::$n.get() { Some(f) => f($($a),*), None => { $(let _ = &$a;)* $d } } })*
}; }
