//! Downloading a file: into `<path>.part`, checked, then moved to its place. Blocks: call it inside `kit::work(..)`.
use kit::http::{Progress, Request};
use std::{fs, io::Write, path::Path, sync::atomic::Ordering::Relaxed};

/// Trying again in this session makes no sense.
pub fn pointless(error: &str) -> bool { matches!(error, "HTTP 401" | "HTTP 403" | "HTTP 404") }
/// Seconds before the next try, after `tries` failed ones.
pub fn retry(tries: u32) -> f32 { match tries { 0 | 1 => 10.0, 2 => 30.0, 3 => 90.0, _ => 300.0 } }
/// `size` 0 and `sha256` "": not checked. `progress` counts the bytes and can stop the download. 45 s without data is an error.
pub fn to_file(url: &str, path: &Path, size: u64, sha256: &str, agent: &str, progress: Option<&Progress>) -> Result<(), String> {
    let part = std::path::PathBuf::from(format!("{}.part", path.display()));
    let done = fetch(url, &part, size, sha256, agent, progress).and_then(|()| fs::rename(&part, path).map_err(|e| e.to_string()));
    if done.is_err() { let _ = fs::remove_file(&part); }
    if progress.is_some_and(|p| p.stop.load(Relaxed)) { return done.map_err(|_| "cancelled".into()); }
    done
}
fn fetch(url: &str, part: &Path, size: u64, sha256: &str, agent: &str, progress: Option<&Progress>) -> Result<(), String> {
    if let Some(d) = part.parent() { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let mut file = fs::File::create(part).map_err(|e| e.to_string())?;
    let (mut got, mut hash) = (0u64, kit::Hash::new());
    let r = Request { url, agent, silence: 45, progress, ..Default::default() }.stream(&mut |d| {
        got += d.len() as u64;
        if size > 0 && got > size { return Err(format!("more than the expected {size} bytes")); }
        hash.add(d);
        file.write_all(d).map_err(|e| e.to_string())
    })?;
    if !r.ok() { return Err(format!("HTTP {}", r.status)); }
    let want = if size > 0 { Some(size) } else { r.header("Content-Length").and_then(|v| v.parse().ok()) };
    if want.is_some_and(|w| w != got) { return Err(format!("size {got} instead of {}", want.unwrap())); }
    if !sha256.is_empty() && !kit::hex(&hash.done()).eq_ignore_ascii_case(sha256.trim()) { return Err("checksum does not match".into()); }
    Ok(())
}
/// UTSModCatalog.IsTrustedAssetUrl: https, and either `github.com/<owner>/<repo>/releases/download/..` or the storage GitHub sends
/// its downloads to. For addresses that came over the network; build your own ones instead.
pub fn trusted_asset_url(owner: &str, repo: &str, url: &str) -> bool {
    if owner.is_empty() || repo.is_empty() || !url.is_ascii() || url.contains(['\\', '@', ' ']) { return false; }
    let Some(rest) = url.get(..8).filter(|s| s.eq_ignore_ascii_case("https://")).map(|_| &url[8..]) else { return false };
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let path = path.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    match host.to_ascii_lowercase().as_str() {
        "github.com" => path.starts_with(&format!("/{owner}/{repo}/releases/download/").to_ascii_lowercase()) && !path.replace("%2e", ".").split('/').any(|p| p == "." || p == ".."),
        "objects.githubusercontent.com" | "release-assets.githubusercontent.com" => true,
        _ => false,
    }
}
/// "How far are the downloads" in the menu and the lobby: bytes that are there, of all this mod still wants. Only what the player waits for.
pub fn report(name: &str, done: u64, total: u64) { il2::thunk!("call|TorRust.Box|Download" => (), il2::obj::Str::new(name) => il2::obj::Str, done as i64 => i64, total as i64 => i64) }
/// Finished or given up.
pub fn finished(name: &str) { report(name, 0, 0) }
/// A file name as a part of an address.
pub fn escape(name: &str) -> String { name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

#[cfg(test)]
mod tests {
    #[test]
    fn trusted() {
        let ok = |u| super::trusted_asset_url("Own", "Repo", u);
        assert!(ok("https://github.com/own/repo/releases/download/v1/a.dll") && ok("https://objects.githubusercontent.com/x?y=1"));
        for bad in ["http://github.com/own/repo/releases/download/v1/a.dll", "https://github.com.evil.tld/own/repo/releases/download/v1/a", "https://evil.tld/?x=https://github.com/own/repo/releases/download/a",
            "https://github.com/own/other/releases/download/a", "https://github.com/own/repo/releases/download/../../../../x/a.dll", "https://github.com@evil.tld/own/repo/releases/download/a", ""] { assert!(!ok(bad), "{bad}"); }
    }
}
