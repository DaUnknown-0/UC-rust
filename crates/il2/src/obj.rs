//! References to il2cpp objects. A reference is a bare pointer (Copy). The collector scans the stack of the main thread, so
//! locals are safe; anything kept in a static or a struct on the Rust heap must be a `Gc<T>`.
use crate::api::{self, Class, Ptr};
use crate::meta::ClassRef;
use core::marker::PhantomData;

#[cold]
#[inline(never)]
pub fn null_reference(what: &str) -> ! { panic!("null reference: {}", what.trim_end_matches('\0')) }

/// Every reference type. `#[repr(transparent)]` over the pointer is required.
pub trait Ref: Copy + 'static {
    fn ptr(self) -> Ptr;
    fn from_ptr(p: Ptr) -> Self;
    #[inline(always)]
    fn is_null(self) -> bool { self.ptr().is_null() }
    #[inline(always)]
    fn obj(self) -> Obj { Obj(self.ptr()) }
    /// None for null, for chains with `?`.
    #[inline(always)]
    fn some(self) -> Option<Self> { if self.is_null() { None } else { Some(self) } }
    #[inline(always)]
    fn same(self, other: impl Ref) -> bool { self.ptr() == other.ptr() }
}
/// A type with a known il2cpp class.
pub trait Typed: Ref { const CLASS: &'static ClassRef; }
/// `Self` is a `T` (the class itself or one of its ancestors). Used for parameters.
pub trait Is<T: Ref>: Ref { #[inline(always)] fn up(self) -> T { T::from_ptr(self.ptr()) } }

#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Obj(pub Ptr);
unsafe impl Send for Obj {}
unsafe impl Sync for Obj {}

impl Ref for Obj { #[inline(always)] fn ptr(self) -> Ptr { self.0 } #[inline(always)] fn from_ptr(p: Ptr) -> Self { Obj(p) } }
impl<T: Ref> Is<Obj> for T {}

impl Obj {
    pub const NULL: Obj = Obj(core::ptr::null_mut());
    #[inline]
    pub fn class(self) -> *mut Class { unsafe { *(self.0 as *const *mut Class) } }
    /// `as T` of C#: null when the object is something else.
    pub fn cast<T: Typed>(self) -> T {
        if self.0.is_null() || !is_a(self.class(), T::CLASS.get()) { T::from_ptr(core::ptr::null_mut()) } else { T::from_ptr(self.0) }
    }
    pub fn is<T: Typed>(self) -> bool { !self.0.is_null() && is_a(self.class(), T::CLASS.get()) }
    /// ToString()
    pub fn show(self) -> String {
        static M: crate::meta::Method = crate::meta::Method::named(&C_OBJECT, "ToString\0", 0);
        if self.0.is_null() { return String::new(); }
        unsafe { let m = M.virt(self.0); let f: unsafe extern "C-unwind" fn(Ptr, *const crate::api::MethodInfo) -> Str = core::mem::transmute((*m).ptr); f(self.0, m).to_string() }
    }
    pub fn class_name(self) -> String { if self.0.is_null() { "null".into() } else { class_name(self.class()) } }
}

static C_OBJECT: ClassRef = ClassRef::new("mscorlib.dll\0", "System\0", "Object\0");
pub fn class_name(c: *mut Class) -> String { unsafe { core::ffi::CStr::from_ptr(api::class_get_name(c)).to_string_lossy().into_owned() } }
#[inline]
pub fn is_a(class: *mut Class, base: *mut Class) -> bool { class == base || unsafe { api::class_is_assignable_from(base, class) as u8 != 0 } }

/// Reads or writes a value inside an object (`at` from the object start). Null panics like C# throws.
#[inline(always)]
pub fn read<T: Copy>(o: Ptr, at: usize, what: &'static str) -> T {
    if o.is_null() { null_reference(what) }
    unsafe { ((o as *const u8).add(at) as *const T).read_unaligned() }
}
#[inline(always)]
pub fn write<T: Copy>(o: Ptr, at: usize, value: T, what: &'static str) {
    if o.is_null() { null_reference(what) }
    unsafe { ((o as *mut u8).add(at) as *mut T).write_unaligned(value) }
}
/// Reference write with the barrier the incremental collector needs.
#[inline]
pub fn write_ref(o: Ptr, at: usize, value: Ptr, what: &'static str) {
    if o.is_null() { null_reference(what) }
    unsafe { api::gc_wbarrier_set_field(o, (o as *mut u8).add(at) as *mut Ptr, value) }
}

/// Creates an object without running a constructor.
pub fn alloc<T: Typed>() -> T { T::from_ptr(unsafe { api::object_new(T::CLASS.get()) }) }

/// System.Type of a class, for GetComponent(Type) and friends.
pub fn type_of<T: Typed>() -> Obj { unsafe { Obj(api::type_get_object(api::class_get_type(T::CLASS.get()))) } }

// ---------------------------------------------------------------------------------------------- strong references

/// Keeps an il2cpp object alive. The collector does not move objects, so reading it costs nothing. Whatever is kept longer than one
/// call needs it, scene objects too: Unity holds the wrapper of a GameObject, Transform, Renderer or Material only weakly, so it can be
/// collected while the object is still on screen, and then the pointer leads to somebody else's memory.
/// Use it like the object itself: `row.object.alive()`, `f(*row.object)`.
#[repr(C)] // the pointer first: `own` reads it there
pub struct Gc<T: Ref> { value: T, handle: u32 }
impl<T: Ref> Gc<T> {
    pub const fn empty(null: T) -> Self { Self { value: null, handle: 0 } }
    pub fn new(value: T) -> Self {
        let handle = if value.is_null() { 0 } else { unsafe { api::gchandle_new(value.ptr(), 0) } };
        Self { value, handle }
    }
    #[inline(always)]
    pub fn get(&self) -> T { self.value }
    pub fn set(&mut self, value: T) { if !self.value.same(value) { *self = Self::new(value); } }
}
impl<T: Ref> core::ops::Deref for Gc<T> { type Target = T; #[inline(always)] fn deref(&self) -> &T { &self.value } }
impl<T: Ref + PartialEq> PartialEq<T> for Gc<T> { #[inline(always)] fn eq(&self, o: &T) -> bool { self.value == *o } }
impl<T: Ref> From<T> for Gc<T> { fn from(v: T) -> Self { Gc::new(v) } }
impl<T: Ref> Clone for Gc<T> { fn clone(&self) -> Self { Gc::new(self.value) } }
/// A `Cell` for an object that is kept.
pub struct Held<T: Ref>(core::cell::Cell<Gc<T>>);
impl<T: Ref> Held<T> {
    /// `Held::new(GameObject::NULL)`
    pub const fn new(null: T) -> Self { Held(core::cell::Cell::new(Gc::empty(null))) }
    #[inline(always)]
    pub fn get(&self) -> T { unsafe { (*self.0.as_ptr()).value } }
    pub fn set(&self, x: T) { if !self.get().same(x) { self.0.set(Gc::new(x)); } }
    pub fn replace(&self, x: T) -> T { let old = self.get(); self.set(x); old }
    /// The object, no longer kept
    pub fn take(&self) -> T { self.0.take().value }
}
impl<T: Ref> Default for Held<T> { fn default() -> Self { Held(core::cell::Cell::default()) } }
impl<T: Ref> Drop for Gc<T> { fn drop(&mut self) { if self.handle != 0 { unsafe { api::gchandle_free(self.handle) } } } }
impl<T: Ref> Default for Gc<T> { fn default() -> Self { Self { value: T::from_ptr(core::ptr::null_mut()), handle: 0 } } }
unsafe impl<T: Ref> Send for Gc<T> {}
unsafe impl<T: Ref> Sync for Gc<T> {}

// ---------------------------------------------------------------------------------------------- strings

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Str(pub Ptr);
impl Ref for Str { #[inline(always)] fn ptr(self) -> Ptr { self.0 } #[inline(always)] fn from_ptr(p: Ptr) -> Self { Str(p) } }
static C_STRING: ClassRef = ClassRef::new("mscorlib.dll\0", "System\0", "String\0");
/// For arrays: `Arr::refs(&[Str::new("a")])`.
impl Typed for Str { const CLASS: &'static ClassRef = &C_STRING; }
impl Str {
    pub const NULL: Str = Str(core::ptr::null_mut());
    pub fn new(text: &str) -> Str { unsafe { Str(api::string_new_len(text.as_ptr(), text.len() as u32)) } }
    #[inline]
    pub fn units(&self) -> &[u16] {
        if self.0.is_null() { return &[]; }
        unsafe { core::slice::from_raw_parts(api::string_chars(self.0), api::string_length(self.0) as usize) }
    }
    pub fn is_empty(&self) -> bool { self.units().is_empty() }
    /// Compares without allocating.
    pub fn is(&self, text: &str) -> bool { !self.0.is_null() && self.units().iter().copied().eq(text.encode_utf16()) }
}
impl core::fmt::Display for Str {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        use core::fmt::Write;
        for c in char::decode_utf16(self.units().iter().copied()) { f.write_char(c.unwrap_or('\u{fffd}'))?; }
        Ok(())
    }
}
/// Accepted wherever a C# string goes in.
pub trait IntoStr { fn into_str(self) -> Str; }
impl IntoStr for Str { #[inline(always)] fn into_str(self) -> Str { self } }
impl IntoStr for &str { fn into_str(self) -> Str { Str::new(self) } }
impl IntoStr for &String { fn into_str(self) -> Str { Str::new(self) } }
impl IntoStr for String { fn into_str(self) -> Str { Str::new(&self) } }

// ---------------------------------------------------------------------------------------------- arrays and collections

pub const HEAD: usize = 2 * core::mem::size_of::<usize>(); // class + monitor
const ARRAY_DATA: usize = HEAD + 2 * core::mem::size_of::<usize>(); // bounds + length

#[repr(transparent)]
pub struct Arr<T>(pub Ptr, PhantomData<T>);
impl<T> Clone for Arr<T> { fn clone(&self) -> Self { *self } }
impl<T> Copy for Arr<T> {}
impl<T: Copy + 'static> Ref for Arr<T> { #[inline(always)] fn ptr(self) -> Ptr { self.0 } #[inline(always)] fn from_ptr(p: Ptr) -> Self { Arr(p, PhantomData) } }
impl<T: Copy> Arr<T> {
    pub const NULL: Self = Arr(core::ptr::null_mut(), PhantomData);
    #[inline]
    pub fn len(&self) -> usize { if self.0.is_null() { 0 } else { unsafe { *((self.0 as *const u8).add(HEAD + core::mem::size_of::<usize>()) as *const usize) } } }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    #[inline]
    pub fn slice(&self) -> &[T] { if self.0.is_null() { return &[]; } unsafe { core::slice::from_raw_parts(self.data(), self.len()) } }
    #[inline]
    pub fn data(&self) -> *mut T { unsafe { (self.0 as *mut u8).add(ARRAY_DATA) as *mut T } }
    #[inline]
    pub fn get(&self, i: usize) -> T { self.slice()[i] }
    pub fn iter(&self) -> core::iter::Copied<core::slice::Iter<'_, T>> { self.slice().iter().copied() }
}
impl<T: Copy + 'static> Arr<T> {
    /// Array of plain values (numbers, structs). `element` is the il2cpp class of the element.
    pub fn values(element: *mut Class, data: &[T]) -> Self {
        unsafe {
            let a = Arr::<T>(api::array_new(element, data.len()), PhantomData);
            core::ptr::copy_nonoverlapping(data.as_ptr(), a.data(), data.len());
            a
        }
    }
    #[inline]
    /// Overwrites the first `data.len()` plain values.
    pub fn fill(&self, data: &[T]) { assert!(data.len() <= self.len()); unsafe { core::ptr::copy_nonoverlapping(data.as_ptr(), self.data(), data.len()) } }
    pub fn put(&self, i: usize, v: T) { assert!(i < self.len()); unsafe { self.data().add(i).write(v) } }
}
impl<T: Typed> Arr<T> {
    pub fn refs(data: &[T]) -> Self {
        let a = Arr::<T>(unsafe { api::array_new(T::CLASS.get(), data.len()) }, PhantomData);
        for (i, v) in data.iter().enumerate() { a.put_ref(i, *v); }
        a
    }
    pub fn put_ref(&self, i: usize, v: T) { assert!(i < self.len()); unsafe { api::gc_wbarrier_set_field(self.0, self.data().add(i) as *mut Ptr, v.ptr()) } }
}

/// System.Collections.Generic.List<T>: header, _items, _size, _version.
#[repr(transparent)]
pub struct List<T>(pub Ptr, PhantomData<T>);
impl<T> Clone for List<T> { fn clone(&self) -> Self { *self } }
impl<T> Copy for List<T> {}
impl<T: Copy + 'static> Ref for List<T> { #[inline(always)] fn ptr(self) -> Ptr { self.0 } #[inline(always)] fn from_ptr(p: Ptr) -> Self { List(p, PhantomData) } }
impl<T: Copy> List<T> {
    pub const NULL: Self = List(core::ptr::null_mut(), PhantomData);
    #[inline]
    pub fn len(&self) -> usize { if self.0.is_null() { 0 } else { unsafe { *((self.0 as *const u8).add(HEAD + core::mem::size_of::<usize>()) as *const i32) as usize } } }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    /// The elements right now. Do not keep the slice across a call that may change the list: use `copy()` there.
    #[inline]
    pub fn slice(&self) -> &[T] {
        if self.0.is_null() { return &[]; }
        let items = Arr::<T>(unsafe { *((self.0 as *const u8).add(HEAD) as *const Ptr) }, PhantomData);
        let n = self.len().min(items.len());
        if n == 0 { return &[]; }
        unsafe { core::slice::from_raw_parts(items.data(), n) }
    }
    pub fn iter(&self) -> core::iter::Copied<core::slice::Iter<'_, T>> { self.slice().iter().copied() }
    pub fn get(&self, i: usize) -> T { self.slice()[i] }
    pub fn copy(&self) -> Vec<T> { self.slice().to_vec() }
}
impl<T: Copy> List<T> {
    unsafe fn call(&self, name: &'static str, args: i32) -> *const api::MethodInfo {
        let m = api::class_get_method_from_name(Obj(self.0).class(), name.as_ptr(), args);
        if m.is_null() { panic!("List method not found: {name}"); }
        m
    }
    /// An empty list of the same type.
    pub fn another(&self) -> List<T> { assert!(!self.0.is_null(), "null reference: list"); unsafe { let l = List::<T>(api::object_new(Obj(self.0).class()), PhantomData); let m = l.call(".ctor\0", 0); let f: unsafe extern "C-unwind" fn(Ptr, *const api::MethodInfo) = core::mem::transmute((*m).ptr); f(l.0, m); l } }
    pub fn clear(&self) { unsafe { let m = self.call("Clear\0", 0); let f: unsafe extern "C-unwind" fn(Ptr, *const api::MethodInfo) = core::mem::transmute((*m).ptr); f(self.0, m) } }
    pub fn remove_at(&self, i: usize) { unsafe { let m = self.call("RemoveAt\0", 1); let f: unsafe extern "C-unwind" fn(Ptr, i32, *const api::MethodInfo) = core::mem::transmute((*m).ptr); f(self.0, i as i32, m) } }
}
impl<T: Copy + crate::abi::Abi> List<T> {
    pub fn add(&self, v: T) { unsafe { let m = self.call("Add\0", 1); let f: unsafe extern "C-unwind" fn(Ptr, T::Raw, *const api::MethodInfo) = core::mem::transmute((*m).ptr); f(self.0, v.to_raw(), m) } }
    pub fn insert(&self, i: usize, v: T) { unsafe { let m = self.call("Insert\0", 2); let f: unsafe extern "C-unwind" fn(Ptr, i32, T::Raw, *const api::MethodInfo) = core::mem::transmute((*m).ptr); f(self.0, i as i32, v.to_raw(), m) } }
}

/// System.Collections.Generic.Dictionary<K, V>, read only: walks the entries array.
#[repr(transparent)]
pub struct Dict<K, V>(pub Ptr, PhantomData<(K, V)>);
impl<K, V> Clone for Dict<K, V> { fn clone(&self) -> Self { *self } }
impl<K, V> Copy for Dict<K, V> {}
impl<K: Copy + 'static, V: Copy + 'static> Ref for Dict<K, V> { #[inline(always)] fn ptr(self) -> Ptr { self.0 } #[inline(always)] fn from_ptr(p: Ptr) -> Self { Dict(p, PhantomData) } }
#[repr(C)]
#[derive(Clone, Copy)]
struct Entry<K, V> { hash: i32, next: i32, key: K, value: V }
impl<K: Copy + 'static, V: Copy + 'static> Dict<K, V> {
    pub fn get(&self, key: K) -> Option<V> where K: PartialEq { self.iter().find(|x| x.0 == key).map(|x| x.1) }
    pub fn iter(&self) -> impl Iterator<Item = (K, V)> + '_ {
        let word = core::mem::size_of::<usize>();
        let (entries, count) = if self.0.is_null() { (Arr::<Entry<K, V>>::NULL, 0) } else {
            unsafe { (Arr::<Entry<K, V>>::from_ptr(*((self.0 as *const u8).add(HEAD + word) as *const Ptr)), *((self.0 as *const u8).add(HEAD + 2 * word) as *const i32) as usize) }
        };
        (0..count.min(entries.len())).filter_map(move |i| { let e = unsafe { *entries.data().add(i) }; (e.hash >= 0).then_some((e.key, e.value)) })
    }
}

/// System.Collections.Generic.HashSet<T> of objects: header, _buckets, _slots, _count, _lastIndex.
#[repr(transparent)]
pub struct Set<T>(pub Ptr, PhantomData<T>);
impl<T> Clone for Set<T> { fn clone(&self) -> Self { *self } }
impl<T> Copy for Set<T> {}
impl<T: Copy + 'static> Ref for Set<T> { #[inline(always)] fn ptr(self) -> Ptr { self.0 } #[inline(always)] fn from_ptr(p: Ptr) -> Self { Set(p, PhantomData) } }
impl<T: Ref> Set<T> {
    pub fn copy(&self) -> Vec<T> {
        if self.0.is_null() { return vec![]; }
        let (slots, last) = unsafe {
            let at = (self.0 as *const u8).add(HEAD + core::mem::size_of::<usize>());
            (Arr::<Entry<Ptr, ()>>::from_ptr(*(at as *const Ptr)), *(at.add(2 * core::mem::size_of::<usize>()) as *const i32) as usize)
        };
        (0..last.min(slots.len())).filter_map(|i| { let e = unsafe { *slots.data().add(i) }; (e.hash >= 0).then(|| T::from_ptr(e.key)) }).collect()
    }
    pub fn remove(&self, v: T) -> bool {
        let m = unsafe { api::class_get_method_from_name(Obj(self.0).class(), "Remove\0".as_ptr(), 1) };
        assert!(!m.is_null(), "HashSet.Remove not found");
        unsafe { let f: unsafe extern "C-unwind" fn(Ptr, Ptr, *const api::MethodInfo) -> u8 = core::mem::transmute((*m).ptr); f(self.0, v.ptr(), m) != 0 }
    }
}

/// Any il2cpp delegate object. Made from Rust closures in `delegate.rs`.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Delegate(pub Ptr);
impl Delegate { pub const NULL: Delegate = Delegate(core::ptr::null_mut()); }
impl Ref for Delegate { #[inline(always)] fn ptr(self) -> Ptr { self.0 } #[inline(always)] fn from_ptr(p: Ptr) -> Self { Delegate(p) } }

/// Defines a reference type: `reftype!(pub PlayerControl: InnerNetObject = CLASS_REF_STATIC);`
#[macro_export]
macro_rules! reftype {
    ($(#[$m:meta])* $v:vis $name:ident : $base:ty = $class:expr) => {
        $(#[$m])*
        #[repr(transparent)]
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        $v struct $name(pub $crate::api::Ptr);
        unsafe impl Send for $name {}
        unsafe impl Sync for $name {}
        impl $crate::obj::Ref for $name { #[inline(always)] fn ptr(self) -> $crate::api::Ptr { self.0 } #[inline(always)] fn from_ptr(p: $crate::api::Ptr) -> Self { $name(p) } }
        impl $crate::obj::Typed for $name { const CLASS: &'static $crate::meta::ClassRef = $class; }
        impl $crate::abi::Abi for $name { type Raw = Self; #[inline(always)] fn to_raw(self) -> Self { self } #[inline(always)] fn from_raw(r: Self) -> Self { r } }
        impl core::ops::Deref for $name { type Target = $base; #[inline(always)] fn deref(&self) -> &$base { unsafe { &*(self as *const Self as *const $base) } } }
        impl $crate::obj::Is<$name> for $name {}
        impl $name { pub const NULL: $name = $name(core::ptr::null_mut()); }
    };
}

impl<K: Copy + crate::abi::Abi + 'static, V: Copy + crate::abi::Abi + 'static> Dict<K, V> {
    fn method(&self, name: &'static str, args: i32) -> *const api::MethodInfo { let m = unsafe { api::class_get_method_from_name(Obj(self.0).class(), name.as_ptr(), args) }; assert!(!m.is_null(), "Dictionary method not found: {name}"); m }
    pub fn clear(&self) { let m = self.method("Clear\0", 0); unsafe { let f: unsafe extern "C-unwind" fn(Ptr, *const api::MethodInfo) = core::mem::transmute((*m).ptr); f(self.0, m) } }
    /// `d[k] = v`
    pub fn set(&self, k: K, v: V) { let m = self.method("set_Item\0", 2); unsafe { let f: unsafe extern "C-unwind" fn(Ptr, K::Raw, V::Raw, *const api::MethodInfo) = core::mem::transmute((*m).ptr); f(self.0, k.to_raw(), v.to_raw(), m) } }
}
