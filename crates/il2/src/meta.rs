//! Lazily resolved classes, fields and methods. Each lookup happens once, later uses are one load and one compare.
use crate::api::{self, Class, FieldInfo, MethodInfo, Ptr};
use core::ffi::CStr;
use core::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering::Relaxed};

/// Name of a class. All strings end with \0, they go straight to il2cpp.
pub enum Path {
    Top { image: &'static str, ns: &'static str, name: &'static str },
    Nested { outer: &'static ClassRef, name: &'static str },
}

pub struct ClassRef {
    path: Path,
    cell: AtomicPtr<Class>,
}

impl ClassRef {
    pub const fn new(image: &'static str, ns: &'static str, name: &'static str) -> Self {
        Self { path: Path::Top { image, ns, name }, cell: AtomicPtr::new(core::ptr::null_mut()) }
    }
    pub const fn nested(outer: &'static ClassRef, name: &'static str) -> Self {
        Self { path: Path::Nested { outer, name }, cell: AtomicPtr::new(core::ptr::null_mut()) }
    }
    #[inline(always)]
    pub fn get(&self) -> *mut Class {
        let c = self.cell.load(Relaxed);
        if !c.is_null() { c } else { self.find() }
    }
    /// System.Type of the class.
    pub fn object(&self) -> Ptr { unsafe { api::type_get_object(api::class_get_type(self.get())) } }
    pub fn name(&self) -> &'static str {
        match self.path { Path::Top { name, .. } | Path::Nested { name, .. } => name.trim_end_matches('\0') }
    }
    #[cold]
    #[inline(never)]
    fn find(&self) -> *mut Class {
        unsafe {
            let c = match &self.path {
                Path::Top { image, ns, name } => class(image, ns, name),
                Path::Nested { outer, name } => {
                    let mut iter: Ptr = core::ptr::null_mut();
                    loop {
                        let n = api::class_get_nested_types(outer.get(), &mut iter);
                        if n.is_null() || CStr::from_ptr(api::class_get_name(n)).to_bytes_with_nul() == name.as_bytes() { break n; }
                    }
                }
            };
            if c.is_null() { panic!("il2cpp class not found: {}", self.name()); }
            api::runtime_class_init(c);
            self.cell.store(c, Relaxed);
            c
        }
    }
}

unsafe fn class(image: &str, ns: &str, name: &str) -> *mut Class {
    let mut n = 0usize;
    let list = api::domain_get_assemblies(api::domain_get(), &mut n);
    for i in 0..n {
        let img = api::assembly_get_image(*list.add(i));
        if CStr::from_ptr(api::image_get_name(img)).to_bytes_with_nul() == image.as_bytes() {
            return api::class_from_name(img, ns.as_ptr(), name.as_ptr());
        }
    }
    core::ptr::null_mut()
}

/// Instance field: the offset inside the object.
pub struct Field {
    class: &'static ClassRef,
    name: &'static str,
    at: AtomicU32,
}

impl Field {
    pub const fn new(class: &'static ClassRef, name: &'static str) -> Self { Self { class, name, at: AtomicU32::new(0) } }
    #[inline(always)]
    pub fn offset(&self) -> usize {
        let o = self.at.load(Relaxed);
        if o != 0 { o as usize } else { self.find() }
    }
    #[cold]
    #[inline(never)]
    fn find(&self) -> usize {
        let o = field_offset(self.class.get(), self.name);
        self.at.store(o as u32, Relaxed);
        o
    }
}

fn field(class: *mut Class, name: &str) -> *mut FieldInfo {
    let f = unsafe { api::class_get_field_from_name(class, name.as_ptr()) };
    if f.is_null() { panic!("il2cpp field not found: {}", name.trim_end_matches('\0')); }
    f
}

/// `name` ends with \0.
pub fn field_offset(class: *mut Class, name: &str) -> usize { unsafe { api::field_get_offset(field(class, name)) } }

/// Static field: its address. The block of statics is allocated once per class and never moves.
pub struct Static {
    class: &'static ClassRef,
    name: &'static str,
    at: AtomicUsize,
    /// Look at the parent class instead (DestroyableSingleton<T> keeps `_instance` there).
    parent: bool,
}

impl Static {
    pub const fn new(class: &'static ClassRef, name: &'static str) -> Self { Self { class, name, at: AtomicUsize::new(0), parent: false } }
    pub const fn of_parent(class: &'static ClassRef, name: &'static str) -> Self { Self { class, name, at: AtomicUsize::new(0), parent: true } }
    #[inline(always)]
    pub fn addr(&self) -> *mut u8 {
        let a = self.at.load(Relaxed);
        if a != 0 { a as *mut u8 } else { self.find() }
    }
    #[cold]
    #[inline(never)]
    fn find(&self) -> *mut u8 {
        unsafe {
            let mut c = self.class.get();
            if self.parent { c = api::class_get_parent(c); api::runtime_class_init(c); }
            let f = field(c, self.name);
            // A class that the game has not touched yet has no statics: looking for a method makes il2cpp set it up.
            if api::class_get_static_field_data(c).is_null() { api::class_get_method_from_name(c, c".ctor".as_ptr() as _, 0); }
            let block = api::class_get_static_field_data(c);
            if block.is_null() { panic!("il2cpp class without statics: {}", self.name.trim_end_matches('\0')); }
            let a = block.add(api::field_get_offset(f));
            self.at.store(a as usize, Relaxed);
            a
        }
    }
}

enum Key { Token(u32), Name(&'static str, i32), ParentName(&'static str, i32) }

pub struct Method {
    class: &'static ClassRef,
    key: Key,
    label: &'static str,
    cell: AtomicPtr<MethodInfo>,
}

impl Method {
    pub const fn new(class: &'static ClassRef, token: u32, label: &'static str) -> Self {
        Self { class, key: Key::Token(token), label, cell: AtomicPtr::new(core::ptr::null_mut()) }
    }
    /// By name (ends with \0) and parameter count, for classes without generated bindings.
    pub const fn named(class: &'static ClassRef, name: &'static str, args: i32) -> Self {
        Self { class, key: Key::Name(name, args), label: name, cell: AtomicPtr::new(core::ptr::null_mut()) }
    }
    /// By name on the parent class: members of a generic base such as DestroyableSingleton<T>.
    pub const fn of_parent(class: &'static ClassRef, name: &'static str, args: i32) -> Self {
        Self { class, key: Key::ParentName(name, args), label: name, cell: AtomicPtr::new(core::ptr::null_mut()) }
    }
    #[inline(always)]
    pub fn get(&self) -> *const MethodInfo {
        let m = self.cell.load(Relaxed);
        if !m.is_null() { m } else { self.find(true) }
    }
    /// The method the object's own class has in this slot. The declaration may be abstract or
    /// belong to an interface, then it has no code of its own.
    #[inline]
    pub fn virt(&self, object: Ptr) -> *const MethodInfo {
        let m = self.cell.load(Relaxed);
        let m = if !m.is_null() { m as *const MethodInfo } else { self.find(false) };
        unsafe { api::object_get_virtual_method(object, m) }
    }
    pub fn label(&self) -> String { format!("{}.{}", self.class.name(), self.label.trim_end_matches('\0')) }
    #[cold]
    #[inline(never)]
    fn find(&self, code: bool) -> *const MethodInfo {
        unsafe {
            let c = self.class.get();
            let m = match self.key {
                Key::Name(name, args) => api::class_get_method_from_name(c, name.as_ptr(), args),
                Key::ParentName(name, args) => {
                    let p = api::class_get_parent(c);
                    api::runtime_class_init(p);
                    api::class_get_method_from_name(p, name.as_ptr(), args)
                }
                Key::Token(token) => {
                    let mut iter: Ptr = core::ptr::null_mut();
                    loop {
                        let m = api::class_get_methods(c, &mut iter);
                        if m.is_null() || api::method_get_token(m) == token { break m; }
                    }
                }
            };
            if m.is_null() || (code && (*m).ptr.is_null()) { panic!("il2cpp method not found: {}", self.label()); }
            self.cell.store(m as *mut _, Relaxed);
            m
        }
    }
}

/// An engine function (internal call). Null when the engine does not have it.
pub struct Icall {
    name: &'static str,
    cell: AtomicUsize,
}

impl Icall {
    pub const fn new(name: &'static str) -> Self { Self { name, cell: AtomicUsize::new(1) } }
    #[inline(always)]
    pub fn get(&self) -> usize {
        let p = self.cell.load(Relaxed);
        if p != 1 { return p; }
        let p = unsafe { api::resolve_icall(self.name.as_ptr()) } as usize;
        if p == 0 { panic!("engine function not found: {}", self.name.trim_end_matches('\0')); }
        self.cell.store(p, Relaxed);
        p
    }
}

/// `icall!(static NAME: "UnityEngine.Time::get_time" = fn() -> f32);` defines a callable `NAME()`.
#[macro_export]
macro_rules! icall {
    ($v:vis fn $name:ident($($a:ident : $t:ty),*) $(-> $r:ty)? = $engine:literal) => {
        #[inline]
        $v fn $name($($a: $t),*) $(-> $r)? {
            static F: $crate::meta::Icall = $crate::meta::Icall::new(concat!($engine, "\0"));
            type R = $crate::or_unit!($($r)?);
            unsafe {
                let f: unsafe extern "C-unwind" fn($(<$t as $crate::abi::Abi>::Raw),*) -> <R as $crate::abi::Abi>::Raw = core::mem::transmute(F.get());
                <R as $crate::abi::Abi>::from_raw(f($($crate::abi::Abi::to_raw($a)),*))
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! or_unit { () => { () }; ($r:ty) => { $r }; }
