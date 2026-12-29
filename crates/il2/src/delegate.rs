//! il2cpp delegates that call Rust. The delegate object points straight at the native function, no wrapper in between.
//! Its target is a boxed IntPtr with the address of the closure: generated code hands over `method_code`, the engine `m_target`.
use crate::api::{self, MethodInfo, Ptr};
use crate::meta::{field_offset, ClassRef};
use crate::obj::{Delegate, Ref};

static C_INTPTR: ClassRef = ClassRef::new("mscorlib.dll\0", "System\0", "IntPtr\0");
/// The closure behind the target object.
unsafe fn closure<'a, F>(target: Ptr) -> &'a F { &*(*(target as *const Ptr).add(2) as *const F) }
unsafe fn build(class: &ClassRef, code: *const (), ctx: Ptr) -> Delegate {
    let c = class.get();
    let d = api::object_new(c);
    let invoke = api::class_get_method_from_name(c, "Invoke\0".as_ptr(), -1);
    let invoke = if invoke.is_null() { first_invoke(c) } else { invoke };
    let target = api::object_new(C_INTPTR.get());
    *(target as *mut Ptr).add(2) = ctx;
    let put = |name: &str, v: Ptr| *((d as *mut u8).add(field_offset(c, name)) as *mut Ptr) = v;
    api::gc_wbarrier_set_field(d, (d as *mut u8).add(field_offset(c, "m_target\0")) as *mut Ptr, target);
    put("method_ptr\0", code as Ptr);
    put("invoke_impl\0", code as Ptr);
    put("method_code\0", target);
    put("method\0", invoke as Ptr);
    Delegate::from_ptr(d)
}
unsafe fn first_invoke(c: *mut api::Class) -> *const MethodInfo {
    let mut iter: Ptr = core::ptr::null_mut();
    loop {
        let m = api::class_get_methods(c, &mut iter);
        if m.is_null() || core::ffi::CStr::from_ptr(api::method_get_name(m)).to_bytes() == b"Invoke" { return m; }
    }
}
fn caught(what: &str, r: Result<(), String>) { if let Err(e) = r { crate::log::error(&format!("callback {what}: {e}")); } }

/// Delegate without arguments and result (Action, UnityAction). The closure lives as long as the game.
pub fn action0<F: Fn() + 'static>(class: &ClassRef, f: F) -> Delegate {
    unsafe extern "C-unwind" fn go<F: Fn()>(t: Ptr, _: *const MethodInfo) { caught("0", crate::hook::guard(closure::<F>(t))); }
    unsafe { build(class, go::<F> as *const (), Box::into_raw(Box::new(f)) as Ptr) }
}
/// Delegate with one argument (Action<T>, UnityAction<T>). `class` is the closed generic class.
pub fn action1<A: crate::abi::Abi, F: Fn(A) + 'static>(class: &ClassRef, f: F) -> Delegate {
    unsafe extern "C-unwind" fn go<A: crate::abi::Abi, F: Fn(A)>(t: Ptr, a: A::Raw, _: *const MethodInfo) { let a = A::from_raw(a); caught("1", crate::hook::guard(|| closure::<F>(t)(a))); }
    unsafe { build(class, go::<A, F> as *const (), Box::into_raw(Box::new(f)) as Ptr) }
}
/// Delegate with one argument and a result (Func<T, R>).
pub fn func1<A: crate::abi::Abi, R: crate::abi::Abi, F: Fn(A) -> R + 'static>(class: &ClassRef, f: F) -> Delegate {
    unsafe extern "C-unwind" fn go<A: crate::abi::Abi, R: crate::abi::Abi, F: Fn(A) -> R>(t: Ptr, a: A::Raw, _: *const MethodInfo) -> R::Raw {
        let a = A::from_raw(a);
        match crate::hook::guard(|| closure::<F>(t)(a)) { Ok(r) => r.to_raw(), Err(e) => { caught("f1", Err(e)); core::mem::zeroed() } }
    }
    unsafe { build(class, go::<A, R, F> as *const (), Box::into_raw(Box::new(f)) as Ptr) }
}
