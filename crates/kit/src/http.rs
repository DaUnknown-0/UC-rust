//! HTTP through WinHTTP: the TLS, the certificates and the proxy of Windows. Blocking, for background threads (`kit::work`).
use core::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

type H = *mut c_void;
#[repr(C)]
struct Url { size: u32, scheme: *mut u16, scheme_len: u32, kind: i32, host: *mut u16, host_len: u32, port: u16, user: *mut u16, user_len: u32, pass: *mut u16, pass_len: u32, path: *mut u16, path_len: u32, extra: *mut u16, extra_len: u32 }
#[link(name = "winhttp", kind = "raw-dylib", import_name_type = "undecorated")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> H;
    fn WinHttpSetTimeouts(h: H, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpCrackUrl(url: *const u16, len: u32, flags: u32, out: *mut Url) -> i32;
    fn WinHttpConnect(h: H, host: *const u16, port: u16, zero: u32) -> H;
    fn WinHttpOpenRequest(h: H, verb: *const u16, path: *const u16, version: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32) -> H;
    fn WinHttpSendRequest(h: H, headers: *const u16, len: u32, body: *const u8, body_len: u32, total: u32, ctx: usize) -> i32;
    fn WinHttpReceiveResponse(h: H, zero: H) -> i32;
    fn WinHttpQueryHeaders(h: H, what: u32, name: *const u16, buf: *mut u8, len: *mut u32, index: *mut u32) -> i32;
    fn WinHttpReadData(h: H, buf: *mut u8, len: u32, got: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: H) -> i32;
}
struct Handle(H);
impl Drop for Handle { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn os(what: &str) -> String { let e = std::io::Error::last_os_error(); format!("{what}: {e}") }

/// Progress of a download, readable from the main thread. `stop` ends it.
#[derive(Default)]
pub struct Progress { pub done: AtomicU64, pub total: AtomicU64, pub stop: AtomicBool }
pub struct Response { pub status: u16, pub body: Vec<u8>, headers: String }
impl Response {
    pub fn ok(&self) -> bool { (200..300).contains(&self.status) }
    pub fn text(&self) -> String { String::from_utf8_lossy(&self.body).trim_start_matches('\u{feff}').to_string() }
    pub fn header(&self, name: &str) -> Option<&str> { self.headers.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()) }
}
pub struct Request<'a> { pub method: &'a str, pub url: &'a str, pub headers: &'a [(&'a str, &'a str)], pub body: &'a [u8], pub agent: &'a str,
    /// Longest silence of the server in seconds: a stream that keeps coming may take as long as it wants.
    pub silence: u32, pub limit: usize, pub progress: Option<&'a Progress> }
impl Default for Request<'_> { fn default() -> Self { Request { method: "GET", url: "", headers: &[], body: &[], agent: "Mozilla/5.0", silence: 30, limit: 512 << 20, progress: None } } }

pub fn get(url: &str, agent: &str) -> Result<Response, String> { Request { url, agent, ..Default::default() }.send() }

impl Request<'_> {
    pub fn send(&self) -> Result<Response, String> { let mut body = Vec::new(); let r = self.stream(&mut |d| { body.extend_from_slice(d); Ok(()) })?; Ok(Response { body, ..r }) }
    /// Hands the body over in pieces instead of keeping it in memory.
    pub fn stream(&self, to: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<Response, String> {
        unsafe {
            let url = wide(self.url);
            let mut u: Url = core::mem::zeroed();
            u.size = core::mem::size_of::<Url>() as u32;
            (u.host_len, u.path_len, u.extra_len) = (!0, !0, !0);
            if WinHttpCrackUrl(url.as_ptr(), 0, 0, &mut u) == 0 { return Err(os("address")); }
            let part = |p: *mut u16, n: u32| if p.is_null() { Vec::new() } else { core::slice::from_raw_parts(p, n as usize).to_vec() };
            let host: Vec<u16> = part(u.host, u.host_len).into_iter().chain([0]).collect();
            let mut path = part(u.path, u.path_len);
            path.extend(part(u.extra, u.extra_len).into_iter().take_while(|c| *c != b'#' as u16));
            path.push(0);
            let session = Handle(WinHttpOpen(wide(self.agent).as_ptr(), 4, core::ptr::null(), core::ptr::null(), 0)); // 4: the proxy settings of Windows
            if session.0.is_null() { return Err(os("WinHTTP")); }
            let ms = self.silence as i32 * 1000;
            WinHttpSetTimeouts(session.0, 15000, 15000, ms, ms);
            let connection = Handle(WinHttpConnect(session.0, host.as_ptr(), u.port, 0));
            if connection.0.is_null() { return Err(os("connection")); }
            let request = Handle(WinHttpOpenRequest(connection.0, wide(self.method).as_ptr(), path.as_ptr(), core::ptr::null(), core::ptr::null(), core::ptr::null(), if u.kind == 2 { 0x0080_0000 } else { 0 }));
            if request.0.is_null() { return Err(os("request")); }
            let headers = wide(&self.headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect::<String>());
            if WinHttpSendRequest(request.0, headers.as_ptr(), headers.len() as u32 - 1, self.body.as_ptr(), self.body.len() as u32, self.body.len() as u32, 0) == 0 { return Err(os("request")); }
            if WinHttpReceiveResponse(request.0, core::ptr::null_mut()) == 0 { return Err(os("answer")); }
            let (mut status, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(request.0, 19 | 0x2000_0000, core::ptr::null(), &raw mut status as *mut u8, &mut n, core::ptr::null_mut());
            let mut raw = vec![0u16; 16384];
            let mut n = raw.len() as u32 * 2;
            let headers = if WinHttpQueryHeaders(request.0, 22, core::ptr::null(), raw.as_mut_ptr() as *mut u8, &mut n, core::ptr::null_mut()) != 0 { String::from_utf16_lossy(&raw[..n as usize / 2]) } else { String::new() };
            let r = Response { status: status as u16, body: Vec::new(), headers };
            if let Some(p) = self.progress { p.done.store(0, Relaxed); p.total.store(r.header("Content-Length").and_then(|l| l.parse().ok()).unwrap_or(0), Relaxed); }
            let mut buf = vec![0u8; 65536];
            let mut all = 0usize;
            loop {
                let mut got = 0u32;
                if WinHttpReadData(request.0, buf.as_mut_ptr(), buf.len() as u32, &mut got) == 0 { return Err(os("download")); }
                if got == 0 { break; }
                all += got as usize;
                if all > self.limit { return Err("the answer is too large".into()); }
                to(&buf[..got as usize])?;
                if let Some(p) = self.progress { p.done.store(all as u64, Relaxed); if p.stop.load(Relaxed) { return Err("stopped".into()); } }
            }
            if let Some(want) = r.header("Content-Length").and_then(|l| l.parse::<usize>().ok()) { if want != all && r.header("Content-Encoding").is_none() { return Err(format!("the connection broke off ({all} of {want} bytes)")); } }
            Ok(r)
        }
    }
}
