//! Text that a method of the game writes into a StringBuilder (`AppendTaskText`).
use il2::prelude::*;

static C_BUILDER: il2::meta::ClassRef = il2::meta::ClassRef::new("mscorlib.dll\0", "System.Text\0", "StringBuilder\0");
pub fn written(f: impl FnOnce(Obj)) -> String {
    static NEW: il2::meta::Method = il2::meta::Method::named(&C_BUILDER, ".ctor\0", 0);
    let b = Obj(unsafe { il2::api::object_new(C_BUILDER.get()) });
    unsafe { let m = NEW.get(); core::mem::transmute::<_, unsafe extern "C-unwind" fn(Obj, *const il2::api::MethodInfo)>((*m).ptr)(b, m) }
    f(b);
    b.show()
}
fn call(b: Obj, m: &'static il2::meta::Method, n: usize) { unsafe { let m = m.get(); core::mem::transmute::<_, unsafe extern "C-unwind" fn(Obj, usize, *const il2::api::MethodInfo) -> Obj>((*m).ptr)(b, n, m); } }
/// How many characters are in the builder.
pub fn length(b: Obj) -> i32 { static LENGTH: il2::meta::Method = il2::meta::Method::named(&C_BUILDER, "get_Length\0", 0); unsafe { let m = LENGTH.get(); core::mem::transmute::<_, unsafe extern "C-unwind" fn(Obj, *const il2::api::MethodInfo) -> i32>((*m).ptr)(b, m) } }
pub fn append_line(b: Obj, line: &str) { static LINE: il2::meta::Method = il2::meta::Method::named(&C_BUILDER, "AppendLine\0", 1); call(b, &LINE, Str::new(line).0 as usize) }
/// Changes what was written since `from`; `f` gets it without the last line break. None leaves it as it is.
pub fn rewrite(b: Obj, from: i32, f: impl FnOnce(&str) -> Option<String>) {
    static CUT: il2::meta::Method = il2::meta::Method::named(&C_BUILDER, "set_Length\0", 1);
    if from < 0 || length(b) <= from { return; }
    let all: Vec<u16> = b.show().encode_utf16().skip(from as usize).collect();
    let text = String::from_utf16_lossy(&all);
    if let Some(new) = f(text.trim_end_matches(['\r', '\n'])) { call(b, &CUT, from as usize); append_line(b, &new); }
}
