//! Typed access to the game: `gen.rs` is generated from the interop assemblies, the rest is written by hand.
//! Names are the C# names. Field and property `X` is `x.X()` / `x.set_X(v)`, a static one `Type::X()`. Overloads carry the
//! parameter types as a suffix, `Type::M_Name` is the target for `patch!`.
#![allow(non_snake_case, non_upper_case_globals, non_camel_case_types, clippy::all, static_mut_refs)]

/// Enums are plain numbers with names, unknown values are fine.
#[doc(hidden)]
#[macro_export]
macro_rules! enum_type {
    ($n:ident, $u:ty) => {
        impl il2::abi::Abi for $n { type Raw = <$u as il2::abi::Abi>::Raw; #[inline(always)] fn to_raw(self) -> Self::Raw { il2::abi::Abi::to_raw(self.0) } #[inline(always)] fn from_raw(r: Self::Raw) -> Self { $n(<$u as il2::abi::Abi>::from_raw(r)) } }
        impl il2::host::Pass for $n { const SIGN: u8 = <$u as il2::host::Pass>::SIGN; type Raw = <$u as il2::abi::Abi>::Raw; #[inline(always)] fn give(&self) -> Self::Raw { il2::abi::Abi::to_raw(self.0) } #[inline(always)] fn take(r: Self::Raw) -> Self { $n(<$u as il2::abi::Abi>::from_raw(r)) } }
        /// Like ToString() in C#: the name, or the number when there is none.
        impl core::fmt::Display for $n { fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { match self.name() { Some(n) => f.write_str(n), None => write!(f, "{}", self.0) } } }
        impl core::fmt::Debug for $n { fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { core::fmt::Display::fmt(self, f) } }
    };
}

mod r#gen {
    #![allow(unused)]
    use core::mem::transmute;
    use il2::abi::Abi;
    use il2::api::{MethodInfo, Ptr};
    use il2::math::*;
    use il2::meta::{ClassRef, Field, Method, Static};
    use il2::obj::{null_reference, read, write, write_ref, Arr, Delegate, Dict, IntoStr, Is, List, Obj, Ref, Str};
    fn set_static_ref(c: &ClassRef, name: &str, v: Ptr) { unsafe { il2::api::field_static_set_value(il2::api::class_get_field_from_name(c.get(), name.as_ptr()), v) } }
    include!("gen.rs");
}
pub use r#gen::*;
mod ext;
pub use ext::*;
pub mod blocks;
