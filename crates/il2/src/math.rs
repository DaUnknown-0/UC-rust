//! Unity's plain structs.
use core::ops::{Add, Div, Mul, Neg, Sub};

macro_rules! vector {
    ($name:ident { $($f:ident),* }) => {
        #[repr(C)]
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $name { $(pub $f: f32),* }
        impl $name {
            #[inline] pub const fn new($($f: f32),*) -> Self { Self { $($f),* } }
            #[inline] pub fn dot(self, o: Self) -> f32 { 0.0 $(+ self.$f * o.$f)* }
            #[inline] pub fn sqr_magnitude(self) -> f32 { self.dot(self) }
            #[inline] pub fn magnitude(self) -> f32 { self.dot(self).sqrt() }
            pub fn normalized(self) -> Self { let m = self.magnitude(); if m > 1e-5 { self / m } else { Self::ZERO } }
            #[inline] pub fn distance(self, o: Self) -> f32 { (self - o).magnitude() }
            #[inline] pub fn lerp(self, to: Self, t: f32) -> Self { let t = t.clamp(0.0, 1.0); self + (to - self) * t }
            pub fn move_towards(self, to: Self, step: f32) -> Self { let d = to - self; let m = d.magnitude(); if m <= step || m == 0.0 { to } else { self + d / m * step } }
        }
        impl Add for $name { type Output = Self; #[inline] fn add(self, o: Self) -> Self { Self { $($f: self.$f + o.$f),* } } }
        impl Sub for $name { type Output = Self; #[inline] fn sub(self, o: Self) -> Self { Self { $($f: self.$f - o.$f),* } } }
        impl Mul<f32> for $name { type Output = Self; #[inline] fn mul(self, k: f32) -> Self { Self { $($f: self.$f * k),* } } }
        impl Div<f32> for $name { type Output = Self; #[inline] fn div(self, k: f32) -> Self { Self { $($f: self.$f / k),* } } }
        impl Neg for $name { type Output = Self; #[inline] fn neg(self) -> Self { Self { $($f: -self.$f),* } } }
        $crate::abi_same!($name);
    };
}
vector!(Vector2 { x, y });
vector!(Vector3 { x, y, z });
vector!(Vector4 { x, y, z, w });
pub const fn v2(x: f32, y: f32) -> Vector2 { Vector2::new(x, y) }
pub const fn v3(x: f32, y: f32, z: f32) -> Vector3 { Vector3::new(x, y, z) }
impl Vector2 { pub const ZERO: Self = Self::new(0.0, 0.0); pub const ONE: Self = Self::new(1.0, 1.0); #[inline] pub const fn xy0(self) -> Vector3 { Vector3::new(self.x, self.y, 0.0) } }
impl Vector3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0);
    #[inline] pub const fn xy(self) -> Vector2 { Vector2::new(self.x, self.y) }
    #[inline] pub const fn with_z(self, z: f32) -> Self { Self::new(self.x, self.y, z) }
}
impl Vector4 { pub const ZERO: Self = Self::new(0.0, 0.0, 0.0, 0.0); }
impl From<Vector3> for Vector2 { fn from(v: Vector3) -> Self { v.xy() } }
impl From<Vector2> for Vector3 { fn from(v: Vector2) -> Self { v.xy0() } }

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quaternion { pub x: f32, pub y: f32, pub z: f32, pub w: f32 }
impl Quaternion {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
    /// Quaternion.Euler(0, 0, degrees)
    pub fn euler_z(degrees: f32) -> Self { let h = degrees.to_radians() * 0.5; Self { x: 0.0, y: 0.0, z: h.sin(), w: h.cos() } }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color { pub r: f32, pub g: f32, pub b: f32, pub a: f32 }
impl Color {
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const CLEAR: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const RED: Self = Self::new(1.0, 0.0, 0.0, 1.0);
    pub const GREEN: Self = Self::new(0.0, 1.0, 0.0, 1.0);
    pub const BLUE: Self = Self::new(0.0, 0.0, 1.0, 1.0);
    pub const YELLOW: Self = Self::new(1.0, 0.921_568_63, 0.015_686_275, 1.0);
    pub const GRAY: Self = Self::new(0.5, 0.5, 0.5, 1.0);
    #[inline] pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self { Self { r, g, b, a } }
    #[inline] pub const fn rgb(r: f32, g: f32, b: f32) -> Self { Self { r, g, b, a: 1.0 } }
    #[inline] pub const fn alpha(self, a: f32) -> Self { Self { a, ..self } }
    pub fn lerp(self, to: Self, t: f32) -> Self { let t = t.clamp(0.0, 1.0); let f = |a: f32, b: f32| a + (b - a) * t; Self::new(f(self.r, to.r), f(self.g, to.g), f(self.b, to.b), f(self.a, to.a)) }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color32 { pub r: u8, pub g: u8, pub b: u8, pub a: u8 }
impl From<Color32> for Color { fn from(c: Color32) -> Self { let f = |v: u8| v as f32 / 255.0; Color::new(f(c.r), f(c.g), f(c.b), f(c.a)) } }
impl From<Color> for Color32 { fn from(c: Color) -> Self { let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8; Color32 { r: f(c.r), g: f(c.g), b: f(c.b), a: f(c.a) } } }

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }
impl Rect { pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self { Self { x, y, width, height } } }
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds { pub center: Vector3, pub extents: Vector3 }
crate::abi_same!(Quaternion, Color, Color32, Rect, Bounds);
