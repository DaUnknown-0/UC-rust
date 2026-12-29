//! A picture that is drawn anew all the time, and the dice for it.
use uc_base::prelude::*;

/// Stretched over the canvas it hangs in. The first row is the lowest.
pub struct Pixels { pub w: usize, pub h: usize, pub px: Vec<Color32>, tex: Gc<Texture2D> }
impl Pixels {
    pub fn new(parent: GameObject, w: usize, h: usize) -> Pixels {
        let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(w as i32, h as i32, TextureFormat::RGBA32, false);
        t.set_filterMode(FilterMode::Point);
        t.set_wrapMode(TextureWrapMode::Clamp);
        game::keep(t);
        let i = ui::child(parent, "Pixels").add::<RawImage>();
        ui::stretch(i.gameObject());
        i.set_raycastTarget(false);
        i.set_texture(t);
        let p = Pixels { w, h, px: vec![Color32::default(); w * h], tex: Gc::new(t) };
        p.show();
        p
    }
    pub fn show(&self) {
        let Some(t) = self.tex.get().live() else { return };
        t.LoadRawTextureData_IntPtr_Int32(self.px.as_ptr() as usize, (self.px.len() * 4) as i32);
        t.Apply_Boolean_Boolean(false, false);
    }
}
impl Drop for Pixels { fn drop(&mut self) { if let Some(t) = self.tex.get().live() { UObject::Destroy(t); } } }

/// Quick random numbers: a picture needs thousands of them.
pub struct Dice(Cell<u32>);
impl Dice {
    pub const fn new() -> Dice { Dice(Cell::new(0x9E37_79B9)) }
    /// Once before the first use: otherwise every session would see the same.
    pub fn stir(&self) { self.0.set((self.0.get() ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos())) | 1); }
    fn next(&self) -> u32 { let mut x = self.0.get(); x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.0.set(x); x }
    /// From 0 to n-1.
    pub fn below(&self, n: usize) -> usize { ((self.next() as u64 * n as u64) >> 32) as usize }
    /// `to` never comes, `from` does also when nothing lies between them.
    pub fn from(&self, from: i32, to: i32) -> i32 { from + self.below((to - from).max(1) as usize) as i32 }
    pub fn unit(&self) -> f32 { (self.next() >> 8) as f32 / (1 << 24) as f32 }
    pub fn between(&self, from: f32, to: f32) -> f32 { from + (to - from) * self.unit() }
    pub fn chance(&self, p: f32) -> bool { self.unit() < p }
    pub fn of<T: Copy>(&self, list: &[T]) -> T { list[self.below(list.len())] }
}
#[cfg(test)]
mod tests {
    use super::Dice;
    #[test]
    fn stays_within() {
        let d = Dice::new();
        d.stir();
        for _ in 0..20_000 { assert!(d.below(7) < 7 && (-3..4).contains(&d.from(-3, 4)) && d.from(5, 5) == 5 && (0.0..1.0).contains(&d.unit())); }
        let mut seen = [false; 7];
        for _ in 0..500 { seen[d.below(7)] = true; }
        assert_eq!(seen, [true; 7]);
    }
}
