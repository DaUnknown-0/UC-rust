//! Reading zip archives and gzip data.
use miniz_oxide::inflate::decompress_to_vec_with_limit;

pub struct Entry { pub name: String, method: u16, packed: usize, pub size: usize, at: usize }
pub struct Zip { data: Vec<u8>, pub entries: Vec<Entry> }

fn n16(d: &[u8], i: usize) -> usize { d.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize) }
fn n32(d: &[u8], i: usize) -> usize { d.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) }

impl Zip {
    pub fn open(data: Vec<u8>) -> Result<Zip, String> {
        let end = (0..=data.len().saturating_sub(22)).rev().take(66000).find(|i| data[*i..].starts_with(b"PK\x05\x06")).ok_or("not a zip file")?;
        let (count, mut at) = (n16(&data, end + 10), n32(&data, end + 16));
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            if !data.get(at..).is_some_and(|d| d.starts_with(b"PK\x01\x02")) { return Err("damaged zip file".into()); }
            let (name, extra, note) = (n16(&data, at + 28), n16(&data, at + 30), n16(&data, at + 32));
            let text = data.get(at + 46..at + 46 + name).ok_or("damaged zip file")?;
            entries.push(Entry { name: String::from_utf8_lossy(text).into_owned(), method: n16(&data, at + 10) as u16, packed: n32(&data, at + 20), size: n32(&data, at + 24), at: n32(&data, at + 42) });
            at += 46 + name + extra + note;
        }
        Ok(Zip { data, entries })
    }
    pub fn read(&self, e: &Entry) -> Result<Vec<u8>, String> {
        let from = e.at + 30 + n16(&self.data, e.at + 26) + n16(&self.data, e.at + 28);
        let raw = self.data.get(from..from + e.packed).ok_or("damaged zip file")?;
        match e.method { 0 => Ok(raw.to_vec()), 8 => decompress_to_vec_with_limit(raw, e.size).map_err(|x| format!("{}: {x}", e.name)), m => Err(format!("{}: packing method {m}", e.name)) }
    }
    pub fn get(&self, name: &str) -> Option<Vec<u8>> { self.entries.iter().find(|e| e.name == name).and_then(|e| self.read(e).ok()) }
}

/// Unpacks raw deflate data that is `size` bytes long.
pub fn inflate(d: &[u8], size: usize) -> Result<Vec<u8>, String> { decompress_to_vec_with_limit(d, size).map_err(|e| e.to_string()).and_then(|v| if v.len() == size { Ok(v) } else { Err("wrong length".into()) }) }

/// Unpacks gzip data; anything else comes back as it is.
pub fn gunzip(d: &[u8]) -> Result<Vec<u8>, String> {
    if d.len() < 18 || d[..2] != [0x1f, 0x8b] { return Ok(d.to_vec()); }
    let flags = d[3];
    let mut i = 10;
    if flags & 4 != 0 { i += 2 + n16(d, i); }
    for bit in [8, 16] { if flags & bit != 0 { while *d.get(i).ok_or("damaged gzip data")? != 0 { i += 1; } i += 1; } }
    if flags & 2 != 0 { i += 2; }
    miniz_oxide::inflate::decompress_to_vec(d.get(i..d.len() - 8).ok_or("damaged gzip data")?).map_err(|e| e.to_string())
}
