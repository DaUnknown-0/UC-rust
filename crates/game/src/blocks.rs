//! Pictures packed for the graphics card in blocks of 4x4 pixels (DXT). Direct3D 11 takes them only when both sides are multiples of 4. Any other
//! picture is unpacked again by Unity and held twice: 1170 KB instead of 180 for a hat of 300x375, 1.6 GB for all hats and costumes. Here such a
//! picture gets up to three more columns on the right and rows on top, the pixels stay the same.
//! A sprite is cut with the size from before, not with that of the texture:
//! ```ignore
//! let (w, h) = (t.width(), t.height());
//! let t = blocks::pack(t, true);
//! let s = Sprite::Create(t, Rect::new(0.0, 0.0, w as f32, h as f32), ...);
//! ```
use crate::*;
use il2::prelude::guard;

fn full(n: usize) -> usize { n.next_multiple_of(4) }
fn block(f: TextureFormat) -> Option<usize> { if f == TextureFormat::DXT5 { Some(16) } else if f == TextureFormat::DXT1 { Some(8) } else { None } }
fn sizes(w: usize, h: usize, mips: bool) -> usize { if mips { w.max(h).ilog2() as usize + 1 } else { 1 } }
/// The blocks of every size for sides that are multiples of 4; those that were not there repeat their neighbour, as the edge of a picture does.
fn grown(data: &[u8], (w, h): (usize, usize), mips: bool, block: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 8);
    let mut at = 0;
    for i in 0..sizes(w, h, mips) {
        let count = |n: usize| (n >> i).max(1).div_ceil(4);
        let (bw, bh, nw, nh) = (count(w), count(h), count(full(w)), count(full(h)));
        let from = data.get(at..at + bw * bh * block)?;
        at += from.len();
        for y in 0..nh {
            let row = &from[y.min(bh - 1) * bw * block..][..bw * block];
            out.extend_from_slice(row);
            for _ in bw..nw { out.extend_from_slice(&row[(bw - 1) * block..]); }
        }
    }
    // 1023 becomes 1024 and has one size more
    for _ in sizes(w, h, mips)..sizes(full(w), full(h), mips) { out.extend_from_within(out.len() - block..); }
    (at == data.len()).then_some(out)
}
/// A picture out of blocks for `w` x `h` pixels (all sizes down to 1x1 with `mips`), without a copy in main memory. None when the amount does not fit.
pub fn upload(w: i32, h: i32, mips: bool, format: TextureFormat, data: &[u8]) -> Option<Texture2D> {
    let (uw, uh) = (usize::try_from(w).ok()?, usize::try_from(h).ok()?);
    if uw == 0 || uh == 0 { return None; }
    let grown = grown(data, (uw, uh), mips, block(format)?)?;
    let t = Texture2D::new_Int32_Int32_TextureFormat_Boolean(full(uw) as i32, full(uh) as i32, format, mips);
    if guard(|| { t.LoadRawTextureData_IntPtr_Int32(grown.as_ptr() as usize, grown.len() as i32); t.Apply_Boolean_Boolean(false, true); }).is_err() { UObject::Destroy(t); return None; }
    Some(t)
}
/// Packs a picture whose pixels can still be read and drops the copy in main memory. The one that comes back may be another one, `t` is gone then.
/// What Unity cannot pack stays as it is.
pub fn pack(t: Texture2D, good: bool) -> Texture2D { pack_with(t, good, |_| {}) }
/// `look` sees the packed one as long as it can be read, with its own size.
pub fn pack_with(t: Texture2D, good: bool, look: impl FnOnce(Texture2D)) -> Texture2D {
    if guard(|| t.Compress(good)).is_ok() { let _ = guard(|| look(t)); }
    let (w, h, mips) = (t.width(), t.height(), t.mipmapCount() > 1);
    if (w % 4, h % 4) != (0, 0) {
        if let Some(n) = guard(|| upload(w, h, mips, t.format(), t.GetRawTextureData().slice())).ok().flatten() {
            n.set_wrapMode(t.wrapMode());
            n.set_filterMode(t.filterMode());
            UObject::Destroy(t);
            return n;
        }
    }
    t.Apply_Boolean_Boolean(false, true);
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(w: usize, h: usize, mips: bool) -> usize { (0..sizes(w, h, mips)).map(|i| (w >> i).max(1).div_ceil(4) * (h >> i).max(1).div_ceil(4) * 16).sum() }
    #[test]
    fn as_much_as_the_larger_picture_needs() {
        for (w, h) in [(300, 375), (301, 376), (450, 562), (600, 750), (601, 751), (1, 1), (4, 4), (5, 3), (13, 1021), (1023, 7)] {
            for mips in [false, true] { assert_eq!(grown(&vec![1; bytes(w, h, mips)], (w, h), mips, 16).unwrap().len(), bytes(full(w), full(h), mips), "{w}x{h}"); }
        }
    }
    #[test]
    fn blocks_stay_in_place() {
        let data = |n: usize| (0..n).flat_map(|b| [b as u8; 16]).collect::<Vec<_>>();
        let names = |v: Vec<u8>| v.chunks(16).map(|b| b[0]).collect::<Vec<_>>();
        // 5x9 pixels: 2x3 blocks, then 2x4, 1x2 and 1x1 pixels of one block each. As 8x12: 2x3 blocks, 4x6 pixels are two, 2x3 and 1x1 one
        assert_eq!(names(grown(&data(9), (5, 9), true, 16).unwrap()), [0, 1, 2, 3, 4, 5, 6, 6, 7, 8]);
        // 450 wide has 113 blocks as 452 has, and one row stays one row
        assert_eq!(names(grown(&data(113), (450, 4), false, 16).unwrap()), (0..113).collect::<Vec<u8>>());
        // 3x5 has three sizes, 4x8 has four: the last one comes twice
        assert_eq!(names(grown(&data(4), (3, 5), true, 16).unwrap()), [0, 1, 2, 3, 3]);
    }
    #[test]
    fn wrong_amount() { assert_eq!((grown(&[0; 15], (4, 4), false, 16), grown(&[0; 32], (4, 4), false, 16)), (None, None)); }
}
