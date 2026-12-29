//! The il2cpp runtime API, taken from the exports of GameAssembly.dll once at start.
#![allow(clippy::missing_safety_doc)]
use core::ffi::{c_char, c_void};

pub type Ptr = *mut c_void;

#[repr(C)]
pub struct Class {
    _p: [u8; 0],
}
#[repr(C)]
pub struct FieldInfo {
    _p: [u8; 0],
}
/// Head of il2cpp's MethodInfo (metadata version 29 and later): only the parts read here.
#[repr(C)]
pub struct MethodInfo {
    pub ptr: *const c_void,
    pub virtual_ptr: *const c_void,
    pub invoker: *const c_void,
    pub name: *const c_char,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleA(name: *const u8) -> Ptr;
    pub fn GetProcAddress(module: Ptr, name: *const u8) -> *const c_void;
    pub fn VirtualAlloc(at: Ptr, size: usize, kind: u32, protect: u32) -> Ptr;
    pub fn VirtualProtect(at: Ptr, size: usize, protect: u32, old: *mut u32) -> i32;
    pub fn FlushInstructionCache(process: Ptr, at: *const c_void, size: usize) -> i32;
    pub fn GetCurrentProcess() -> Ptr;
    pub fn GetCurrentThreadId() -> u32;
}

macro_rules! api {
    ($($name:ident ( $($a:ident : $t:ty),* ) $(-> $r:ty)? ;)*) => {
        #[allow(non_snake_case)]
        struct Table { $($name: unsafe extern "C-unwind" fn($($t),*) $(-> $r)?,)* }
        static mut TABLE: core::mem::MaybeUninit<Table> = core::mem::MaybeUninit::uninit();
        /// Reads every export. The name of the first missing one is returned as the error.
        pub unsafe fn load() -> Result<(), &'static str> {
            let module = GetModuleHandleA(b"GameAssembly.dll\0".as_ptr());
            if module.is_null() { return Err("GameAssembly.dll"); }
            let t = (&raw mut TABLE) as *mut Table;
            $(
                let p = GetProcAddress(module, concat!("il2cpp_", stringify!($name), "\0").as_ptr());
                if p.is_null() { return Err(concat!("il2cpp_", stringify!($name))); }
                (&raw mut (*t).$name).write(core::mem::transmute::<*const c_void, unsafe extern "C-unwind" fn($($t),*) $(-> $r)?>(p));
            )*
            Ok(())
        }
        $(#[inline(always)] pub unsafe fn $name($($a: $t),*) $(-> $r)? { ((*((&raw const TABLE) as *const Table)).$name)($($a),*) })*
    };
}

api! {
    domain_get() -> Ptr;
    domain_get_assemblies(domain: Ptr, count: *mut usize) -> *const Ptr;
    assembly_get_image(assembly: Ptr) -> Ptr;
    image_get_name(image: Ptr) -> *const c_char;
    class_from_name(image: Ptr, ns: *const u8, name: *const u8) -> *mut Class;
    class_get_nested_types(class: *mut Class, iter: *mut Ptr) -> *mut Class;
    class_get_name(class: *mut Class) -> *const c_char;
    class_get_namespace(class: *mut Class) -> *const c_char;
    class_get_parent(class: *mut Class) -> *mut Class;
    class_get_methods(class: *mut Class, iter: *mut Ptr) -> *const MethodInfo;
    class_get_method_from_name(class: *mut Class, name: *const u8, args: i32) -> *const MethodInfo;
    class_get_field_from_name(class: *mut Class, name: *const u8) -> *mut FieldInfo;
    class_from_type(ty: Ptr) -> *mut Class;
    class_get_type(class: *mut Class) -> Ptr;
    class_get_static_field_data(class: *mut Class) -> *mut u8;
    class_is_assignable_from(class: *mut Class, other: *mut Class) -> u32;
    class_instance_size(class: *mut Class) -> i32;
    array_class_get(element: *mut Class, rank: u32) -> *mut Class;
    runtime_class_init(class: *mut Class);
    field_get_offset(field: *mut FieldInfo) -> usize;
    field_static_get_value(field: *mut FieldInfo, value: Ptr);
    field_static_set_value(field: *mut FieldInfo, value: Ptr);
    method_get_token(method: *const MethodInfo) -> u32;
    method_get_param_count(method: *const MethodInfo) -> u32;
    method_is_instance(method: *const MethodInfo) -> bool;
    method_get_return_type(method: *const MethodInfo) -> Ptr;
    type_get_type(ty: Ptr) -> i32;
    method_get_name(method: *const MethodInfo) -> *const c_char;
    object_new(class: *mut Class) -> Ptr;
    object_get_class(object: Ptr) -> *mut Class;
    object_get_virtual_method(object: Ptr, method: *const MethodInfo) -> *const MethodInfo;
    object_unbox(object: Ptr) -> Ptr;
    value_box(class: *mut Class, value: Ptr) -> Ptr;
    runtime_object_init(object: Ptr);
    runtime_invoke(method: *const MethodInfo, object: Ptr, args: *const Ptr, exc: *mut Ptr) -> Ptr;
    array_new(element: *mut Class, length: usize) -> Ptr;
    array_length(array: Ptr) -> u32;
    string_new_len(text: *const u8, length: u32) -> Ptr;
    string_new_utf16(text: *const u16, length: i32) -> Ptr;
    string_length(string: Ptr) -> i32;
    string_chars(string: Ptr) -> *const u16;
    type_get_object(ty: Ptr) -> Ptr;
    gchandle_new(object: Ptr, pinned: u32) -> u32;
    gchandle_new_weakref(object: Ptr, track: u32) -> u32;
    gchandle_get_target(handle: u32) -> Ptr;
    gchandle_free(handle: u32);
    gc_wbarrier_set_field(object: Ptr, field: *mut Ptr, value: Ptr);
    gc_get_used_size() -> i64;
    gc_get_heap_size() -> i64;
    gc_collect(generation: i32);
    resolve_icall(name: *const u8) -> *const c_void;
    format_exception(exc: Ptr, text: *mut u8, size: i32);
    thread_attach(domain: Ptr) -> Ptr;
    thread_current() -> Ptr;
}
