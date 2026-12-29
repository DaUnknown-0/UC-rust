//! Inline detours for 32-bit code: instruction lengths, relocation of the overwritten instructions, a small code pool.
use crate::api::{self, Ptr};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Plain, Rel8, Rel32, End }

/// Length of the instruction at `p` and what has to be fixed when it moves. None for encodings not needed in prologues.
unsafe fn decode(p: *const u8) -> Option<(usize, Kind)> {
    let mut i = 0usize;
    let mut wide = 4usize;
    loop {
        match *p.add(i) {
            0x66 => wide = 2,
            0xF0 | 0xF2 | 0xF3 | 0x2E | 0x36 | 0x3E | 0x26 | 0x64 | 0x65 => {}
            0x67 => return None,
            _ => break,
        }
        i += 1;
        if i > 4 { return None; }
    }
    let op = *p.add(i);
    i += 1;
    let (modrm, imm, kind) = if op == 0x0F {
        let op = *p.add(i);
        i += 1;
        match op {
            0x80..=0x8F => return Some((i + 4, Kind::Rel32)),
            0x05..=0x09 | 0x0B | 0x30..=0x37 | 0x77 | 0xA0..=0xA2 | 0xA8..=0xAA | 0xC8..=0xCF => (false, 0, Kind::Plain),
            0x70..=0x73 | 0xA4 | 0xAC | 0xBA | 0xC2 | 0xC4..=0xC6 => (true, 1, Kind::Plain),
            0x38 => { i += 1; (true, 0, Kind::Plain) }
            0x3A => { i += 1; (true, 1, Kind::Plain) }
            _ => (true, 0, Kind::Plain),
        }
    } else {
        match op {
            0x00..=0x3F => match op & 7 { 0..=3 => (true, 0, Kind::Plain), 4 => (false, 1, Kind::Plain), 5 => (false, wide, Kind::Plain), _ => (false, 0, Kind::Plain) },
            0x40..=0x61 | 0x6C..=0x6F | 0x90..=0x99 | 0x9B..=0x9F | 0xA4..=0xA7 | 0xAA..=0xAF => (false, 0, Kind::Plain),
            0x62 | 0x63 | 0x84..=0x8F | 0xD0..=0xD3 | 0xD8..=0xDF => (true, 0, Kind::Plain),
            0x68 | 0xA9 | 0xB8..=0xBF => (false, wide, Kind::Plain),
            0x69 | 0x81 | 0xC7 => (true, wide, Kind::Plain),
            0x6A | 0xA8 | 0xB0..=0xB7 | 0xCD | 0xD4 | 0xD5 | 0xE4..=0xE7 => (false, 1, Kind::Plain),
            0x6B | 0x80 | 0x82 | 0x83 | 0xC0 | 0xC1 | 0xC6 => (true, 1, Kind::Plain),
            0x70..=0x7F => return Some((i + 1, Kind::Rel8)),
            0xEB => return Some((i + 1, Kind::Rel8)),
            0xA0..=0xA3 => (false, 4, Kind::Plain),
            0xC2 => return Some((i + 2, Kind::End)),
            0xC3 | 0xCC => return Some((i, Kind::End)),
            0xC8 => (false, 3, Kind::Plain),
            0xC9 => (false, 0, Kind::Plain),
            0xE8 | 0xE9 => return Some((i + 4, Kind::Rel32)),
            0xF6 | 0xF7 => { let reg = (*p.add(i) >> 3) & 7; (true, if reg < 2 { if op == 0xF6 { 1 } else { wide } } else { 0 }, Kind::Plain) }
            0xF1 | 0xF4 | 0xF5 | 0xF8..=0xFD => (false, 0, Kind::Plain),
            0xFE => (true, 0, Kind::Plain),
            0xFF => { let reg = (*p.add(i) >> 3) & 7; if reg == 4 { return modrm_len(p, i).map(|n| (n, Kind::End)); } (true, 0, Kind::Plain) }
            _ => return None,
        }
    };
    if modrm { i = modrm_len(p, i)?; }
    Some((i + imm, kind))
}

unsafe fn modrm_len(p: *const u8, at: usize) -> Option<usize> {
    let m = *p.add(at);
    let (md, rm) = (m >> 6, m & 7);
    let mut i = at + 1;
    if md == 3 { return Some(i); }
    let mut disp = match md { 1 => 1, 2 => 4, _ => 0 };
    if rm == 4 {
        let base = *p.add(i) & 7;
        i += 1;
        if md == 0 && base == 5 { disp = 4; }
    } else if md == 0 && rm == 5 { disp = 4; }
    Some(i + disp)
}

/// A C function with `args` words that calls `code(ctx, args..)`.
pub(crate) fn bound(code: usize, ctx: usize, args: usize) -> Result<usize, String> {
    let mut b: Vec<u8> = Vec::with_capacity(48);
    for _ in 0..args { b.extend([0xFF, 0x74, 0x24, 4 * args as u8]); } // push [esp + 4 * args]: each push moves the next one there
    b.push(0x68); b.extend((ctx as u32).to_le_bytes());                  // push ctx
    b.push(0xB8); b.extend((code as u32).to_le_bytes());                 // mov eax, code
    b.extend([0xFF, 0xD0, 0x83, 0xC4, 4 * (args as u8 + 1), 0xC3]);      // call eax; add esp, ..; ret
    unsafe { let p = pool(b.len().next_multiple_of(16)); if p.is_null() { return Err("no memory for code".into()); } core::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); Ok(p as usize) }
}

const POOL: usize = 0x10000;
static mut POOL_AT: *mut u8 = core::ptr::null_mut();
static mut POOL_LEFT: usize = 0;

unsafe fn pool(size: usize) -> *mut u8 {
    if POOL_LEFT < size {
        POOL_AT = api::VirtualAlloc(core::ptr::null_mut(), POOL, 0x3000, 0x40) as *mut u8;
        POOL_LEFT = if POOL_AT.is_null() { 0 } else { POOL };
        if POOL_AT.is_null() { return POOL_AT; }
    }
    let p = POOL_AT;
    POOL_AT = POOL_AT.add(size);
    POOL_LEFT -= size;
    p
}

unsafe fn rel(from_end: *const u8, to: *const u8) -> [u8; 4] { ((to as i32).wrapping_sub(from_end as i32)).to_le_bytes() }

/// Copies whole instructions from `target` until at least 5 bytes are free, then jumps back.
unsafe fn trampoline(target: *const u8) -> Result<*mut u8, String> {
    let out = pool(64); // a multiple of 4, like every piece taken from the pool
    if out.is_null() { return Err("no memory for code".into()); }
    let (mut from, mut to) = (0usize, 0usize);
    while from < 5 {
        let p = target.add(from);
        let Some((n, kind)) = decode(p) else { return Err(format!("unknown instruction {:02X?}", core::slice::from_raw_parts(p, 8))); };
        let o = out.add(to);
        match kind {
            Kind::Plain => { core::ptr::copy_nonoverlapping(p, o, n); to += n; }
            Kind::End => return Err("the method is too short to patch".into()),
            Kind::Rel32 => {
                let goal = p.add(n).offset((p.add(n - 4) as *const i32).read_unaligned() as isize);
                core::ptr::copy_nonoverlapping(p, o, n - 4);
                core::ptr::copy_nonoverlapping(rel(o.add(n), goal).as_ptr(), o.add(n - 4), 4);
                to += n;
                if *p == 0xE9 { return Ok(out); }   // an earlier detour: everything goes there, nothing falls through
            }
            Kind::Rel8 => {
                let goal = p.add(n).offset(*(p.add(n - 1) as *const i8) as isize);
                let op = *p.add(n - 2);
                let size = if op == 0xEB { *o = 0xE9; 5 } else { *o = 0x0F; *o.add(1) = 0x80 | (op & 15); 6 };
                core::ptr::copy_nonoverlapping(rel(o.add(size), goal).as_ptr(), o.add(size - 4), 4);
                to += size;
                if op == 0xEB { return Ok(out); }
            }
        }
        from += n;
    }
    let o = out.add(to);
    *o = 0xE9;
    core::ptr::copy_nonoverlapping(rel(o.add(5), target.add(from)).as_ptr(), o.add(1), 4);
    Ok(out)
}

/// A jump whose goal can be changed later without touching code. `below` is the code its goal goes on to: with it another of our DLLs
/// can see who is in the line before it.
#[repr(C)]
pub struct Gate { jump: [u8; 6], pad: [u8; 2], pub to: usize, mark: [u8; 8], below: usize }
const MARK: [u8; 8] = *b"RMPGATE1";
/// Is `gate` in the line that starts at `from`? Code of other origin ends the line.
pub unsafe fn passes(from: usize, gate: *const Gate) -> bool {
    let mut at = from;
    for _ in 0..64 {
        if at == gate as usize && at != 0 { return true; }
        let g = at as *const Gate;
        if at < 0x10000 || (at as *const u16).read_unaligned() != 0x25FF || ((at + 2) as *const u32).read_unaligned() as usize != at + core::mem::offset_of!(Gate, to) { return false; }
        if (&raw const (*g).mark).read_unaligned() != MARK { return false; }
        at = (*g).below;
    }
    false
}
/// Where the jump at the start of `target` goes, 0 without one.
pub unsafe fn goal(target: *const u8) -> usize { if *target == 0xE9 { (target as usize).wrapping_add(5).wrapping_add((target.add(1) as *const i32).read_unaligned() as usize) } else { 0 } }
/// `below`: the code that `to` goes on to when it is done with its own part.
pub unsafe fn gate(to: usize, below: usize) -> Result<*mut Gate, String> {
    let g = pool(core::mem::size_of::<Gate>()) as *mut Gate;
    if g.is_null() { return Err("no memory for code".into()); }
    let at = (&raw const (*g).to as usize as u32).to_le_bytes();
    g.write(Gate { jump: [0xFF, 0x25, at[0], at[1], at[2], at[3]], pad: [0xCC; 2], to, mark: MARK, below });
    Ok(g)
}

/// Redirects `target` to `detour`. Returns the code that behaves like the old `target`.
pub unsafe fn detour(target: *const u8, detour: *const u8) -> Result<*const u8, String> { detour_with(target, detour, |_| ()) }
/// `known` gets the old code before the first call can arrive at the detour.
pub unsafe fn detour_with(target: *const u8, detour: *const u8, known: impl FnOnce(*const u8)) -> Result<*const u8, String> {
    let old = trampoline(target)?;
    known(old);
    write_jump(target, detour)?;
    Ok(old)
}

unsafe fn write_jump(target: *const u8, to: *const u8) -> Result<(), String> {
    let mut before = 0u32;
    let t = target as *mut u8;
    if api::VirtualProtect(t as Ptr, 8, 0x40, &mut before) == 0 { return Err("the code page cannot be written".into()); }
    let r = rel(target.add(5), to);
    // A thread that arrives in between spins on the two-byte jump until the rest is written.
    (t as *mut u16).write_volatile(0xFEEB);
    for i in 1..4 { t.add(1 + i).write_volatile(r[i]); }
    (t as *mut u16).write_volatile(u16::from_le_bytes([0xE9, r[0]]));
    api::VirtualProtect(t as Ptr, 8, before, &mut before);
    api::FlushInstructionCache(api::GetCurrentProcess(), target as *const _, 8);
    Ok(())
}

/// Is `target` still redirected to `detour`? (Harmony writes the old bytes back when it patches a method again.)
pub unsafe fn points_to(target: *const u8, detour: *const u8) -> bool { *target == 0xE9 && rel(target.add(5), detour) == *(target.add(1) as *const [u8; 4]) }

#[cfg(test)]
mod tests {
    use super::*;
    fn len(b: &[u8]) -> usize { let mut v = b.to_vec(); v.extend([0x90; 16]); unsafe { decode(v.as_ptr()).unwrap().0 } }
    #[test]
    fn lengths() {
        for (code, n) in [
            (&[0x55][..], 1), (&[0x8B, 0xEC], 2), (&[0x83, 0xEC, 0x10], 3), (&[0x81, 0xEC, 0, 1, 0, 0], 6), (&[0x80, 0x3D, 1, 2, 3, 4, 0], 7),
            (&[0x68, 1, 2, 3, 4], 5), (&[0x6A, 0xFF], 2), (&[0x64, 0xA1, 0, 0, 0, 0], 6), (&[0xF3, 0x0F, 0x10, 0x45, 8], 5), (&[0x8B, 0x44, 0x24, 4], 4),
            (&[0x8B, 0x04, 0x85, 1, 2, 3, 4], 7), (&[0xA1, 1, 2, 3, 4], 5), (&[0xF7, 0x45, 8, 1, 0, 0, 0], 7), (&[0xF7, 0xD8], 2), (&[0x66, 0xC7, 0x45, 8, 1, 0], 6),
            (&[0x0F, 0xB6, 0x45, 8], 4), (&[0xFF, 0x75, 8], 3), (&[0xC7, 0x05, 1, 2, 3, 4, 5, 6, 7, 8], 10),
        ] { assert_eq!(len(code), n, "{code:02X?}"); }
    }
    #[inline(never)]
    extern "C" fn plus(a: i32, b: i32) -> i32 { std::hint::black_box(a) * 3 + std::hint::black_box(b) }
    static mut OLD: usize = 0;
    extern "C" fn twice(a: i32, b: i32) -> i32 { unsafe { let f: extern "C" fn(i32, i32) -> i32 = core::mem::transmute(OLD); f(a, b) * 2 } }
    static mut OLD2: usize = 0;
    extern "C" fn more(a: i32, b: i32) -> i32 { unsafe { let f: extern "C" fn(i32, i32) -> i32 = core::mem::transmute(OLD2); f(a, b) + 1 } }
    #[test]
    fn two_detours_on_one_function() {
        unsafe {
            let f: extern "C" fn(i32, i32) -> i32 = std::hint::black_box(plus);
            assert_eq!(f(2, 1), 7);
            OLD = detour(f as *const u8, twice as *const u8).unwrap() as usize;
            assert_eq!(f(2, 1), 14);
            OLD2 = detour(f as *const u8, more as *const u8).unwrap() as usize;
            assert_eq!(f(2, 1), 15);
            assert!(points_to(f as *const u8, more as *const u8));
        }
    }
    #[test]
    fn a_line_of_gates() {
        unsafe {
            let game = twice as *const () as usize;
            let a = gate(1, game).unwrap();
            let b = gate(2, a as usize).unwrap();
            assert!(passes(b as usize, a) && passes(b as usize, b) && passes(a as usize, a));
            assert!(!passes(a as usize, b) && !passes(game, a) && !passes(0, a));
        }
    }
}
