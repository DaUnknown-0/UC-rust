//! How a value travels through a C call on 32-bit Windows. Small integers go through u32: MSVC leaves garbage in the upper
//! bytes of a pushed bool, and Rust would be allowed to rely on them being zero.
use crate::obj::{Arr, Delegate, Dict, List, Obj, Str};

pub trait Abi: Copy {
    type Raw: Copy;
    fn to_raw(self) -> Self::Raw;
    fn from_raw(r: Self::Raw) -> Self;
}

macro_rules! same { ($($t:ty),*) => { $(impl Abi for $t { type Raw = $t; #[inline(always)] fn to_raw(self) -> $t { self } #[inline(always)] fn from_raw(r: $t) -> $t { r } })* } }
macro_rules! small { ($($t:ty),*) => { $(impl Abi for $t { type Raw = u32; #[inline(always)] fn to_raw(self) -> u32 { self as u32 } #[inline(always)] fn from_raw(r: u32) -> $t { r as $t } })* } }
same!(i32, u32, i64, u64, f32, f64, isize, usize, Obj, Str, Delegate, ());
small!(u8, i8, u16, i16);

impl Abi for bool {
    type Raw = u32;
    #[inline(always)]
    fn to_raw(self) -> u32 { self as u32 }
    #[inline(always)]
    fn from_raw(r: u32) -> bool { r as u8 != 0 }
}
impl<T> Abi for *mut T { type Raw = *mut T; #[inline(always)] fn to_raw(self) -> *mut T { self } #[inline(always)] fn from_raw(r: *mut T) -> Self { r } }
impl<T> Abi for *const T { type Raw = *const T; #[inline(always)] fn to_raw(self) -> *const T { self } #[inline(always)] fn from_raw(r: *const T) -> Self { r } }
impl<T: Copy> Abi for List<T> { type Raw = Self; #[inline(always)] fn to_raw(self) -> Self { self } #[inline(always)] fn from_raw(r: Self) -> Self { r } }
impl<T: Copy> Abi for Arr<T> { type Raw = Self; #[inline(always)] fn to_raw(self) -> Self { self } #[inline(always)] fn from_raw(r: Self) -> Self { r } }
impl<K: Copy, V: Copy> Abi for Dict<K, V> { type Raw = Self; #[inline(always)] fn to_raw(self) -> Self { self } #[inline(always)] fn from_raw(r: Self) -> Self { r } }

/// For #[repr(C)] / #[repr(transparent)] types that are passed as they are.
#[macro_export]
macro_rules! abi_same { ($($t:ty),* $(,)?) => { $(impl $crate::abi::Abi for $t { type Raw = $t; #[inline(always)] fn to_raw(self) -> $t { self } #[inline(always)] fn from_raw(r: $t) -> $t { r } })* } }
