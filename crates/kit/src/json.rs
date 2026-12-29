//! JSON as a value. Reading missing things gives Null, so chains need no checks: `j["files"][0]["url"].str()`.
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Json { #[default] Null, Bool(bool), Num(f64), Str(String), List(Vec<Json>), Map(Vec<(String, Json)>) }
static NULL: Json = Json::Null;

impl Json {
    pub fn parse(text: &str) -> Result<Json, String> {
        let mut r = Reader { s: text.trim_start_matches('\u{feff}').as_bytes(), i: 0 };
        let v = r.value(0)?;
        if r.space() != 0 { return Err(format!("text after the end at byte {}", r.i)); }
        Ok(v)
    }
    pub fn str(&self) -> &str { if let Json::Str(s) = self { s } else { "" } }
    pub fn text(&self) -> Option<&str> { if let Json::Str(s) = self { Some(s) } else { None } }
    pub fn num(&self) -> f64 { if let Json::Num(n) = self { *n } else { 0.0 } }
    pub fn int(&self) -> i64 { self.num() as i64 }
    pub fn bool(&self) -> bool { matches!(self, Json::Bool(true)) }
    pub fn is_null(&self) -> bool { matches!(self, Json::Null) }
    pub fn list(&self) -> &[Json] { if let Json::List(l) = self { l } else { &[] } }
    pub fn map(&self) -> &[(String, Json)] { if let Json::Map(m) = self { m } else { &[] } }
    pub fn has(&self, key: &str) -> bool { self.map().iter().any(|(k, _)| k == key) }
    /// Sets a member of an object (makes one out of Null).
    pub fn set(&mut self, key: &str, v: impl Into<Json>) {
        if !matches!(self, Json::Map(_)) { *self = Json::Map(Vec::new()); }
        if let Json::Map(m) = self { let v = v.into(); match m.iter_mut().find(|(k, _)| k == key) { Some(e) => e.1 = v, None => m.push((key.into(), v)) } }
    }
    /// The bytes System.Text.Json writes: `< > & " ' + `` and everything outside ASCII as \uXXXX. `indent`: WriteIndented, with \r\n.
    pub fn write(&self, indent: bool) -> String { let mut o = String::new(); self.put(&mut o, indent, 0); o }
    fn put(&self, o: &mut String, indent: bool, depth: usize) {
        let line = |o: &mut String, d: usize| if indent { o.push_str("\r\n"); for _ in 0..d { o.push_str("  "); } };
        match self {
            Json::Null => o.push_str("null"),
            Json::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => { let _ = write!(o, "{n}"); }
            Json::Str(s) => quote(s, o),
            Json::List(l) if l.is_empty() => o.push_str("[]"),
            Json::Map(m) if m.is_empty() => o.push_str("{}"),
            Json::List(l) => { o.push('['); for (i, v) in l.iter().enumerate() { if i > 0 { o.push(','); } line(o, depth + 1); v.put(o, indent, depth + 1); } line(o, depth); o.push(']'); }
            Json::Map(m) => { o.push('{'); for (i, (k, v)) in m.iter().enumerate() { if i > 0 { o.push(','); } line(o, depth + 1); quote(k, o); o.push_str(if indent { ": " } else { ":" }); v.put(o, indent, depth + 1); } line(o, depth); o.push('}'); }
        }
    }
}
fn quote(s: &str, o: &mut String) {
    o.push('"');
    for u in s.encode_utf16() {
        match u {
            0x5c => o.push_str("\\\\"), 0x0a => o.push_str("\\n"), 0x0d => o.push_str("\\r"), 0x09 => o.push_str("\\t"), 0x08 => o.push_str("\\b"), 0x0c => o.push_str("\\f"),
            0x20..=0x7e if !matches!(u as u8, b'<' | b'>' | b'&' | b'"' | b'\'' | b'+' | b'`') => o.push(u as u8 as char),
            _ => { let _ = write!(o, "\\u{u:04X}"); }
        }
    }
    o.push('"');
}
impl core::ops::Index<&str> for Json { type Output = Json; fn index(&self, k: &str) -> &Json { self.map().iter().find(|(n, _)| n == k).map_or(&NULL, |(_, v)| v) } }
impl core::ops::Index<usize> for Json { type Output = Json; fn index(&self, i: usize) -> &Json { self.list().get(i).unwrap_or(&NULL) } }
impl From<&str> for Json { fn from(s: &str) -> Json { Json::Str(s.into()) } }
impl From<String> for Json { fn from(s: String) -> Json { Json::Str(s) } }
impl From<bool> for Json { fn from(b: bool) -> Json { Json::Bool(b) } }
impl From<f64> for Json { fn from(n: f64) -> Json { Json::Num(n) } }
impl From<f32> for Json { fn from(n: f32) -> Json { Json::Num(n.to_string().parse().unwrap_or(n as f64)) } }
impl From<i32> for Json { fn from(n: i32) -> Json { Json::Num(n as f64) } }
impl From<i64> for Json { fn from(n: i64) -> Json { Json::Num(n as f64) } }
impl From<Vec<Json>> for Json { fn from(l: Vec<Json>) -> Json { Json::List(l) } }
impl<T: Into<Json>> From<Option<T>> for Json { fn from(o: Option<T>) -> Json { o.map_or(Json::Null, Into::into) } }

struct Reader<'a> { s: &'a [u8], i: usize }
type Res<T> = Result<T, String>;
impl Reader<'_> {
    fn space(&mut self) -> u8 { while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) { self.i += 1; } self.s.get(self.i).copied().unwrap_or(0) }
    fn expect(&mut self, c: u8) -> Res<()> { if self.space() == c { self.i += 1; Ok(()) } else { Err(format!("'{}' expected at byte {}", c as char, self.i)) } }
    fn value(&mut self, depth: usize) -> Res<Json> {
        if depth > 64 { return Err("nested too deep".into()); }
        match self.space() {
            b'"' => self.string().map(Json::Str),
            b'{' => {
                self.i += 1;
                let mut m: Vec<(String, Json)> = Vec::new();
                if self.space() == b'}' { self.i += 1; return Ok(Json::Map(m)); }
                loop {
                    self.space();
                    let k = self.string()?;
                    self.expect(b':')?;
                    let v = self.value(depth + 1)?;
                    match m.iter_mut().find(|e| e.0 == k) { Some(e) => e.1 = v, None => m.push((k, v)) }
                    if self.space() == b',' { self.i += 1; continue; }
                    return self.expect(b'}').map(|_| Json::Map(m));
                }
            }
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                if self.space() == b']' { self.i += 1; return Ok(Json::List(l)); }
                loop { l.push(self.value(depth + 1)?); if self.space() == b',' { self.i += 1; continue; } return self.expect(b']').map(|_| Json::List(l)); }
            }
            _ => {
                let from = self.i;
                while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric() || b"+-.".contains(c)) { self.i += 1; }
                match core::str::from_utf8(&self.s[from..self.i]).unwrap_or("") {
                    "true" => Ok(Json::Bool(true)), "false" => Ok(Json::Bool(false)), "null" => Ok(Json::Null),
                    w => w.parse().map(Json::Num).map_err(|_| format!("value expected at byte {from}")),
                }
            }
        }
    }
    fn hex(&mut self) -> Res<u32> {
        let h = self.s.get(self.i..self.i + 4).and_then(|h| core::str::from_utf8(h).ok()).and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or("bad \\u")?;
        self.i += 4;
        Ok(h)
    }
    fn string(&mut self) -> Res<String> {
        self.expect(b'"')?;
        let mut out = Vec::new();
        loop {
            let c = *self.s.get(self.i).ok_or("text without end")?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).map_err(|e| e.to_string()),
                b'\\' => {
                    let e = *self.s.get(self.i).ok_or("text without end")?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\u{8}', b'f' => '\u{c}',
                        b'u' => {
                            let mut u = self.hex()?;
                            if (0xD800..0xDC00).contains(&u) && self.s.get(self.i..self.i + 2) == Some(b"\\u") { self.i += 2; let low = self.hex()?; u = 0x10000 + ((u - 0xD800) << 10) + (low.wrapping_sub(0xDC00) & 0x3FF); }
                            char::from_u32(u).unwrap_or('\u{fffd}')
                        }
                        c => c as char,
                    };
                    out.extend(ch.encode_utf8(&mut [0; 4]).bytes());
                }
                c => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let j = Json::parse(" {\"a\": [1, 2.5, -3e2, true, null], \"b\\u0041\": \"x\\n\\ud83d\\ude00\", \"c\": {}} ").unwrap();
        assert_eq!((j["a"][1].num(), j["a"][2].int(), j["a"][3].bool(), j["bA"].str(), j["nope"][7]["x"].is_null()), (2.5, -300, true, "x\n😀", true));
        assert_eq!(Json::parse(&j.write(true)).unwrap(), j);
        assert_eq!(j["a"].write(false), "[1,2.5,-300,true,null]");
        let mut m = Json::Null;
        m.set("k", "a<ä");
        m.set("n", 0.1f32);
        assert_eq!(m.write(true), "{\r\n  \"k\": \"a\\u003C\\u00E4\",\r\n  \"n\": 0.1\r\n}");
        assert!(Json::parse("{\"a\":1} x").is_err() && Json::parse("[1,").is_err());
    }
}
