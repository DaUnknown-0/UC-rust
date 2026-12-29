//! What the .NET library did for the C# mods: JSON, HTTP, zip, hashes, sound files, background work, the clock.
pub mod http;
pub mod json;
pub mod sound;
pub mod zip;
pub use json::Json;
pub use regex_lite::Regex;

use core::task::Poll;
use std::sync::{Arc, Mutex};

/// `await Task.Run(f)` in a task of the main thread: `f` runs on its own thread, the task goes on in the frame after it is done.
/// Err with the text of a panic. The closure must not touch game objects.
pub fn work<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> impl core::future::Future<Output = Result<R, String>> {
    let slot = Arc::new(Mutex::new(None));
    let to = slot.clone();
    std::thread::spawn(move || {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|p| p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into()));
        *to.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
    });
    core::future::poll_fn(move |_| match slot.lock().unwrap_or_else(|e| e.into_inner()).take() { Some(r) => Poll::Ready(r), None => Poll::Pending })
}

pub fn sha256(data: &[u8]) -> [u8; 32] { use sha2::Digest; sha2::Sha256::digest(data).into() }
/// SHA-256 of data that comes in pieces.
#[derive(Default)]
pub struct Hash(sha2::Sha256);
impl Hash { pub fn new() -> Hash { Hash::default() } pub fn add(&mut self, d: &[u8]) { sha2::Digest::update(&mut self.0, d) } pub fn done(self) -> [u8; 32] { sha2::Digest::finalize(self.0).into() } }
/// Lower case hex.
pub fn hex(data: &[u8]) -> String { data.iter().map(|b| format!("{b:02x}")).collect() }

/// Local time of the PC, for `DateTime.Now`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Clock { pub year: u16, pub month: u16, pub day: u16, pub hour: u16, pub minute: u16, pub second: u16, pub milli: u16 }
#[repr(C)] #[derive(Default)] struct SystemTime { year: u16, month: u16, weekday: u16, day: u16, hour: u16, minute: u16, second: u16, milli: u16 }
#[link(name = "kernel32")]
extern "system" { fn GetLocalTime(t: *mut SystemTime); fn GetSystemTime(t: *mut SystemTime); }
impl Clock {
    fn of(f: unsafe extern "system" fn(*mut SystemTime)) -> Clock { let mut t = SystemTime::default(); unsafe { f(&mut t) }; Clock { year: t.year, month: t.month, day: t.day, hour: t.hour, minute: t.minute, second: t.second, milli: t.milli } }
    pub fn now() -> Clock { Self::of(GetLocalTime) }
    pub fn utc() -> Clock { Self::of(GetSystemTime) }
    /// yyyy-MM-dd
    pub fn date(&self) -> String { format!("{:04}-{:02}-{:02}", self.year, self.month, self.day) }
    /// HH:mm:ss
    pub fn time(&self) -> String { format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second) }
    /// Seconds since 1970-01-01 of this wall clock.
    pub fn seconds(&self) -> i64 {
        let (y, m) = if self.month <= 2 { (self.year as i64 - 1, self.month as i64 + 9) } else { (self.year as i64, self.month as i64 - 3) };
        let days = 365 * y + y / 4 - y / 100 + y / 400 + (m * 306 + 5) / 10 + self.day as i64 - 1 - 719468;
        days * 86400 + self.hour as i64 * 3600 + self.minute as i64 * 60 + self.second as i64
    }
    /// The other way round.
    pub fn at(seconds: i64) -> Clock {
        let (days, rest) = (seconds.div_euclid(86400) + 719468, seconds.rem_euclid(86400));
        let era = days.div_euclid(146097);
        let doe = days.rem_euclid(146097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        Clock { year: (yoe + era * 400 + (month <= 2) as i64) as u16, month: month as u16, day: (doy - (153 * mp + 2) / 5 + 1) as u16, hour: (rest / 3600) as u16, minute: (rest / 60 % 60) as u16, second: (rest % 60) as u16, milli: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock() {
        let c = Clock { year: 2026, month: 12, day: 27, hour: 13, minute: 5, second: 9, milli: 0 };
        assert_eq!(Clock::at(c.seconds()), c);
        assert_eq!(Clock::at(0), Clock { year: 1970, month: 1, day: 1, hour: 0, minute: 0, second: 0, milli: 0 });
        assert_eq!(Clock::at(951_782_400).date(), "2000-02-29");
        assert_eq!(hex(&sha256(b"abc"))[..16], *"ba7816bf8f01cfea");
    }
}
