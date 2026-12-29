//! Strict reading of a message from another client: everything that does not fit is an error, never a guess.
use game::MessageReader;
use il2::prelude::*;

pub struct Payload { bytes: Vec<u8>, at: usize }
pub type Res<T> = Result<T, &'static str>;
impl Payload {
    pub fn new(bytes: &[u8]) -> Payload { Payload { bytes: bytes.to_vec(), at: 0 } }
    /// The rest of the message. The reader itself stays where it is.
    pub fn peek(r: MessageReader) -> Res<Payload> {
        if r.is_null() || r.Buffer().is_null() || r.Offset() < 0 || r.Position() < 0 || r.Length() < r.Position() { return Err("bad reader"); }
        let (from, n) = (r.Offset() as usize + r.Position() as usize, (r.Length() - r.Position()) as usize);
        if n > 8192 { return Err("message too long"); }
        Ok(Payload { bytes: r.Buffer().slice().get(from..from + n).ok_or("message too long")?.to_vec(), at: 0 })
    }
    pub fn remaining(&self) -> usize { self.bytes.len() - self.at }
    /// What has not been read yet.
    pub fn rest(&self) -> &[u8] { &self.bytes[self.at..] }
    fn take(&mut self, n: usize) -> Res<&[u8]> { let b = self.bytes.get(self.at..self.at + n).ok_or("message cut off")?; self.at += n; Ok(b) }
    pub fn byte(&mut self) -> Res<u8> { Ok(self.take(1)?[0]) }
    pub fn bool(&mut self) -> Res<bool> { match self.byte()? { 0 => Ok(false), 1 => Ok(true), _ => Err("not a yes or no") } }
    pub fn ushort(&mut self) -> Res<u16> { let b = self.take(2)?; Ok(u16::from_le_bytes([b[0], b[1]])) }
    pub fn packed(&mut self) -> Res<u32> {
        let mut v = 0u32;
        for shift in (0..35).step_by(7) {
            let b = self.byte()?;
            if shift == 28 && b > 15 { return Err("number too large"); }
            v |= ((b & 127) as u32) << shift;
            if b & 128 == 0 { return Ok(v); }
        }
        Err("bad number")
    }
    pub fn float(&mut self) -> Res<f32> { let b = self.take(4)?; let v = f32::from_le_bytes([b[0], b[1], b[2], b[3]]); if v.is_finite() { Ok(v) } else { Err("not a finite number") } }
    /// The C# mod allows 512 bytes unless something else is said.
    pub fn string(&mut self, limit: usize) -> Res<String> {
        let n = self.packed()? as usize;
        if n > limit || n > self.remaining() { return Err("bad text length"); }
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "text is not UTF-8")
    }
    pub fn skip(&mut self, n: usize) -> Res<()> { self.take(n).map(|_| ()) }
    /// An old build wrote a number in 4 bytes instead of 1: only these three zeros are accepted.
    pub fn optional_zero_padding(&mut self) -> Res<()> { if self.remaining() == 0 { return Ok(()); } if self.remaining() == 3 && self.take(3)? == [0, 0, 0] { Ok(()) } else { Err("bad padding") } }
    pub fn end(&self) -> Res<()> { if self.remaining() == 0 { Ok(()) } else { Err("bytes left over") } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read() {
        let mut p = Payload::new(&[1, 0xAC, 2, 2, b'h', b'i', 0, 0, 0x80, 0x3F, 0, 0, 0]);
        assert_eq!((p.bool(), p.packed(), p.string(9), p.float()), (Ok(true), Ok(300), Ok("hi".into()), Ok(1.0)));
        assert!(p.end().is_err());
        assert_eq!((p.optional_zero_padding(), p.end()), (Ok(()), Ok(())));
        assert!(p.byte().is_err() && Payload::new(&[2]).bool().is_err() && Payload::new(&[9, b'x']).string(20).is_err());
    }
}
