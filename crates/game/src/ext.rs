//! What C# writes with generics (`GetComponent<T>()`), and engine reads without a detour over managed code.
use crate::*;
use il2::meta::Field;
use il2::obj::{type_of, Arr, Is, Ref, Typed};

static CACHED: Field = Field::new(&C_UObject, "m_CachedPtr\0");

/// Unity objects: a destroyed object is "null" for the engine although the reference is still there.
pub trait Alive: Ref {
    /// `x != null` of C#
    #[inline(always)]
    fn alive(self) -> bool { !self.is_null() && unsafe { *((self.ptr() as *const u8).add(CACHED.offset()) as *const usize) != 0 } }
    /// None for null and destroyed objects: `x?.` that respects destroyed objects.
    #[inline(always)]
    fn live(self) -> Option<Self> { if self.alive() { Some(self) } else { None } }
}
impl<T: Is<UObject>> Alive for T {}

fn typed<T: Typed>(o: impl Ref) -> T { T::from_ptr(o.ptr()) }
/// An array of components as an array of their real type.
fn typed_all<T: Typed>(a: impl Ref) -> Arr<T> { Arr::<T>::from_ptr(a.ptr()) }

impl GameObject {
    pub fn get<T: Typed>(self) -> T { typed(self.GetComponent(type_of::<T>())) }
    pub fn add<T: Typed>(self) -> T { typed(self.AddComponent(type_of::<T>())) }
    pub fn get_in_children<T: Typed>(self, inactive: bool) -> T { typed(self.GetComponentInChildren_Type_Boolean(type_of::<T>(), inactive)) }
    pub fn all_in_children<T: Typed>(self, inactive: bool) -> Arr<T> { typed_all(self.GetComponentsInChildren_Type_Boolean(type_of::<T>(), inactive)) }
    pub fn named(name: &str) -> GameObject { GameObject::new_String(name) }
}
impl Component {
    pub fn get<T: Typed>(self) -> T { self.gameObject().get() }
    pub fn get_in_children<T: Typed>(self, inactive: bool) -> T { self.gameObject().get_in_children(inactive) }
    pub fn all_in_children<T: Typed>(self, inactive: bool) -> Arr<T> { self.gameObject().all_in_children(inactive) }
}
impl UObject {
    pub fn find<T: Typed>(inactive: bool) -> T { typed(UObject::FindObjectOfType_Type_Boolean(type_of::<T>(), inactive)) }
    pub fn find_all<T: Typed>(inactive: bool) -> Arr<T> { typed_all(UObject::FindObjectsOfType_Type_Boolean(type_of::<T>(), inactive)) }
}
/// `Object.Instantiate(original, parent)`
pub fn instantiate<T: Typed + Is<UObject>>(original: T, parent: impl Is<Transform>) -> T { typed(UObject::Instantiate_Object_Transform(original, parent)) }
pub fn instantiate_free<T: Typed + Is<UObject>>(original: T) -> T { typed(UObject::Instantiate(original)) }

static SPRITES: Field = Field::new(&C_Selectable, "m_SpriteState\0");
impl Selectable {
    /// `spriteState = new SpriteState { highlightedSprite, pressedSprite, selectedSprite, disabledSprite }`
    pub fn set_sprite_state(self, highlighted: Sprite, pressed: Sprite, selected: Sprite, disabled: Sprite) {
        for (i, s) in [highlighted, pressed, selected, disabled].into_iter().enumerate() { il2::obj::write_ref(self.0, SPRITES.offset() + 4 * i, s.0, "Selectable.spriteState"); }
    }
}
static C_UNITY_ACTION: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine.Events\0", "UnityAction\0");
/// A UnityAction out of a closure: `button.onClick().AddListener(unity_action(move || ..))`
pub fn unity_action(f: impl Fn() + 'static) -> il2::obj::Delegate { il2::delegate::action0(&C_UNITY_ACTION, f) }
/// All loaded objects of a type, also inactive ones and assets (Resources.FindObjectsOfTypeAll).
pub fn find_loaded<T: Typed>() -> Arr<T> { typed_all(Resources::FindObjectsOfTypeAll(type_of::<T>())) }

/// Engine functions that C# reaches through a managed wrapper. Called directly: a plain C call, nothing on the heap.
pub mod engine {
    use il2::math::*;
    use il2::obj::Obj;
    il2::icall! { pub fn time() -> f32 = "UnityEngine.Time::get_time" }
    il2::icall! { pub fn delta_time() -> f32 = "UnityEngine.Time::get_deltaTime" }
    il2::icall! { pub fn fixed_delta_time() -> f32 = "UnityEngine.Time::get_fixedDeltaTime" }
    il2::icall! { pub fn unscaled_delta_time() -> f32 = "UnityEngine.Time::get_unscaledDeltaTime" }
    il2::icall! { pub fn unscaled_time() -> f32 = "UnityEngine.Time::get_unscaledTime" }
    il2::icall! { pub fn real_time() -> f32 = "UnityEngine.Time::get_realtimeSinceStartup" }
    il2::icall! { pub fn frame_count() -> i32 = "UnityEngine.Time::get_frameCount" }
    il2::icall! { pub fn main_camera() -> Obj = "UnityEngine.Camera::get_main" }
    il2::icall! { fn ortho_size(camera: Obj) -> f32 = "UnityEngine.Camera::get_orthographicSize" }
    il2::icall! { fn aspect(camera: Obj) -> f32 = "UnityEngine.Camera::get_aspect" }
    il2::icall! { fn active_self_raw(o: Obj) -> bool = "UnityEngine.GameObject::get_activeSelf" }
    /// False for destroyed objects.
    pub fn active_self(o: crate::GameObject) -> bool { use crate::Alive; o.alive() && active_self_raw(Obj(o.0)) }
    /// Half height and half width of what the main camera shows (3 and 5.33 without a camera).
    pub fn camera_half() -> (f32, f32) { use crate::Alive; let c = main_camera(); if !crate::UObject(c.0).alive() { return (3.0, 5.33); } let h = ortho_size(c); (h, h * aspect(c)) }
    il2::icall! { fn get_position(t: Obj, out: *mut Vector3) = "UnityEngine.Transform::get_position_Injected" }
    il2::icall! { fn get_local_position(t: Obj, out: *mut Vector3) = "UnityEngine.Transform::get_localPosition_Injected" }
    pub fn position(t: Obj) -> Vector3 { let mut v = Vector3::ZERO; get_position(t, &mut v); v }
    pub fn local_position(t: Obj) -> Vector3 { let mut v = Vector3::ZERO; get_local_position(t, &mut v); v }
}

/// A sprite from the bytes of a png or jpg. It survives scene changes; the copy of the pixels in main memory is dropped.
pub fn sprite(png: &[u8], pixels_per_unit: f32) -> Sprite {
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(2, 2, TextureFormat::ARGB32, false);
    if !ImageConversion::LoadImage_Texture2D_Array_Boolean(t, bytes(png), false) { return Sprite::NULL; }
    keep(t);
    let (w, h) = (t.width() as f32, t.height() as f32);
    let s = Sprite::Create_Texture2D_Rect_Vector2_Single(t, il2::math::Rect::new(0.0, 0.0, w, h), il2::math::Vector2::new(0.5, 0.5), pixels_per_unit);
    keep(s);
    t.Apply_Boolean_Boolean(false, true);
    s
}
/// Not unloaded with a scene and not by Resources.UnloadUnusedAssets.
pub fn keep(o: impl Is<UObject>) { let o = o.up(); o.set_hideFlags(HideFlags(o.hideFlags().0 | HideFlags::HideAndDontSave.0)); }
static C_BYTE: il2::meta::ClassRef = il2::meta::ClassRef::new("mscorlib.dll\0", "System\0", "Byte\0");
pub fn bytes(data: &[u8]) -> Arr<u8> { Arr::values(C_BYTE.get(), data) }
static C_SINGLE: il2::meta::ClassRef = il2::meta::ClassRef::new("mscorlib.dll\0", "System\0", "Single\0");
pub fn floats(data: &[f32]) -> Arr<f32> { Arr::values(C_SINGLE.get(), data) }
/// A key in the .cfg file: a real ConfigEntry<KeyCode>.
impl il2::host::CfgValue for KeyCode {
    const KIND: i32 = 4;
    type Const = KeyCode;
    fn of(c: KeyCode) -> KeyCode { c }
    fn show(&self) -> String { self.0.to_string() }
    fn read(s: &str) -> Option<Self> { s.trim().parse().ok().map(KeyCode) }
}

use il2::obj::Obj;
/// A coroutine for the game that asks `ready` once per frame and ends when it says true.
pub fn wait_until(ready: impl Fn() -> bool + 'static) -> Obj {
    // Func<bool> has no arguments: the first one here is the MethodInfo that il2cpp always hands over. The class of the delegate is
    // not looked at when it is called, so the one of UnityAction does.
    let f = il2::delegate::func1(&C_UNITY_ACTION, move |_: Obj| -> bool { ready() });
    Obj(WaitUntil::new(f).0)
}
static C_ENUMERATOR: il2::meta::ClassRef = il2::meta::ClassRef::new("mscorlib.dll\0", "System.Collections\0", "IEnumerator\0");
/// One coroutine out of several, one after the other: a postfix that lets a coroutine of the game go on.
pub fn in_turn(all: &[Obj]) -> Obj {
    let a = Arr::<Obj>::from_ptr(unsafe { il2::api::array_new(C_ENUMERATOR.get(), all.len()) });
    for (i, c) in all.iter().enumerate() { unsafe { il2::api::gc_wbarrier_set_field(a.ptr(), a.data().add(i) as _, c.0) } }
    Effects::Sequence(a)
}
/// Calls a delegate of the game whose arguments are all objects.
pub fn call(d: il2::obj::Delegate, args: &[Obj]) { invoke(d, args.as_ptr() as _, args.len()) }
/// The same with the addresses of numbers.
pub fn invoke_raw(d: il2::obj::Delegate, args: &[*const core::ffi::c_void]) { invoke(d, args.as_ptr() as _, args.len()) }
fn invoke(d: il2::obj::Delegate, args: *mut *mut core::ffi::c_void, n: usize) {
    if d.0.is_null() { return; }
    unsafe {
        let m = il2::api::class_get_method_from_name(Obj(d.0).class(), c"Invoke".as_ptr() as _, n as i32);
        if m.is_null() { return; }
        let mut thrown = core::ptr::null_mut();
        il2::api::runtime_invoke(m, d.0, args, &mut thrown);
        if !thrown.is_null() { il2::error!("callback: {}", Obj(thrown).show()); }
    }
}
static C_VOTER: il2::meta::ClassRef = il2::meta::ClassRef::nested(&crate::C_MeetingHud, "VoterState\0");
pub fn votes(data: &[crate::MeetingHud_VoterState]) -> Arr<crate::MeetingHud_VoterState> { Arr::values(C_VOTER.get(), data) }
/// What a Mesh is made of.
static C_VECTOR3: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Vector3\0");
pub fn vectors3(data: &[il2::math::Vector3]) -> Arr<il2::math::Vector3> { Arr::values(C_VECTOR3.get(), data) }
static C_VECTOR2: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Vector2\0");
pub fn vectors2(data: &[il2::math::Vector2]) -> Arr<il2::math::Vector2> { Arr::values(C_VECTOR2.get(), data) }
static C_COLOR32: il2::meta::ClassRef = il2::meta::ClassRef::new("UnityEngine.CoreModule.dll\0", "UnityEngine\0", "Color32\0");
pub fn colors32(data: &[il2::math::Color32]) -> Arr<il2::math::Color32> { Arr::values(C_COLOR32.get(), data) }
static C_INT32: il2::meta::ClassRef = il2::meta::ClassRef::new("mscorlib.dll\0", "System\0", "Int32\0");
pub fn ints(data: &[i32]) -> Arr<i32> { Arr::values(C_INT32.get(), data) }
/// A prefab of the game that is not loaded: the map of another round. Loaded through a reference of our own, because the one of the game holds one load only.
pub struct Prefab { by: il2::obj::Gc<crate::AssetReference>, load: il2::obj::Gc<Obj> }
static C_PREFAB: il2::meta::ClassRef = il2::meta::ClassRef::new("Unity.Addressables.dll\0", "UnityEngine.AddressableAssets\0", "AssetReferenceGameObject\0");
static M_PREFAB: [il2::meta::Method; 3] = [il2::meta::Method::named(&C_PREFAB, ".ctor\0", 1), il2::meta::Method::of_parent(&C_PREFAB, "LoadAssetAsync\0", 0), il2::meta::Method::named(&C_PREFAB, "ReleaseAsset\0", 0)];
impl Prefab {
    /// `key`: `AssetReference.RuntimeKey` of the game.
    pub fn load(key: il2::obj::Str) -> Prefab {
        use il2::api::{MethodInfo, Ptr};
        /// AsyncOperationHandle, comes back through memory of the caller; the operation is its first field
        #[repr(C)]
        struct Handle([usize; 6]);
        unsafe {
            let by = il2::obj::Gc::new(crate::AssetReference(il2::api::object_new(C_PREFAB.get())));
            let new: unsafe extern "C-unwind" fn(Ptr, il2::obj::Str, *const MethodInfo) = core::mem::transmute((*M_PREFAB[0].get()).ptr);
            new(by.0, key, M_PREFAB[0].get());
            let load: unsafe extern "C-unwind" fn(Ptr, *const MethodInfo) -> Handle = core::mem::transmute((*M_PREFAB[1].get()).ptr);
            let h = load(by.0, M_PREFAB[1].get());
            Prefab { by, load: il2::obj::Gc::new(Obj(h.0[0] as Ptr)) }
        }
    }
    pub fn done(&self) -> bool { self.by.IsDone() }
    /// Halts the game until it is there. NULL when it could not be loaded.
    pub fn wait(&self) -> GameObject {
        let o = self.load.get();
        if !self.done() && !o.is_null() {
            unsafe {
                let m = il2::api::class_get_method_from_name(o.class(), c"WaitForCompletion".as_ptr() as _, 0);
                if !m.is_null() { let f: unsafe extern "C-unwind" fn(Obj, *const il2::api::MethodInfo) = core::mem::transmute((*m).ptr); f(o, m); }
            }
        }
        typed(self.by.Asset())
    }
    pub fn release(self) { unsafe { let f: unsafe extern "C-unwind" fn(il2::api::Ptr, *const il2::api::MethodInfo) = core::mem::transmute((*M_PREFAB[2].get()).ptr); f(self.by.0, M_PREFAB[2].get()) } }
}
impl GameObject {
    /// `GetComponents<T>()`
    pub fn all<T: Typed>(self) -> Arr<T> { typed_all(self.GetComponents(type_of::<T>())) }
}

il2::icall! { fn root_count(handle: i32) -> i32 = "UnityEngine.SceneManagement.Scene::GetRootCountInternal" }
il2::icall! { fn root_objects(handle: i32, into: il2::obj::List<GameObject>) = "UnityEngine.SceneManagement.Scene::GetRootGameObjectsInternal" }
il2::icall! { fn active_scene(into: *mut Scene) = "UnityEngine.SceneManagement.SceneManager::GetActiveScene_Injected" }
pub fn scene_now() -> Scene { let mut s = Scene { m_Handle: 0 }; active_scene(&mut s); s }
/// How many objects lie at the root of the active scene: cheap enough for every frame.
pub fn scene_root_count() -> i32 { root_count(scene_now().m_Handle) }
/// `Scene.GetRootGameObjects()`: the game comes without it, the engine still has it.
pub fn scene_roots(scene: Scene) -> Vec<GameObject> {
    let n = root_count(scene.m_Handle);
    if n <= 0 { return Vec::new(); }
    unsafe {
        // the type of the list, from a field that has it
        let field = il2::api::class_get_field_from_name(C_PointerEventData.get(), c"hovered".as_ptr() as _) as *const il2::api::Ptr;
        assert!(!field.is_null(), "no list of objects");
        let class = il2::api::class_from_type(*field.add(1));
        let list = il2::obj::Gc::new(il2::obj::List::<GameObject>::from_ptr(il2::api::object_new(class)));
        let method = |name: &core::ffi::CStr, args| { let m = il2::api::class_get_method_from_name(class, name.as_ptr() as _, args); assert!(!m.is_null(), "list without {name:?}"); m };
        let (new, room) = (method(c".ctor", 0), method(c"set_Capacity", 1));
        core::mem::transmute::<*const core::ffi::c_void, unsafe extern "C-unwind" fn(il2::api::Ptr, *const il2::api::MethodInfo)>((*new).ptr)(list.0, new);
        core::mem::transmute::<*const core::ffi::c_void, unsafe extern "C-unwind" fn(il2::api::Ptr, i32, *const il2::api::MethodInfo)>((*room).ptr)(list.0, n, room);
        root_objects(scene.m_Handle, *list);
        list.copy()
    }
}
