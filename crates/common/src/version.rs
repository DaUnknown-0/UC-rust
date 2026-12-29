//! Version numbers like System.Version: a missing part counts as -1 when comparing ("1.2.3" is older than "1.2.3.0").
use il2::host::{data, set_data, Managed};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Version(pub [i32; 4]);
impl Version {
    /// Two to four numbers, as in Version.TryParse. A leading "v" is accepted.
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.trim();
        let mut v = [-1; 4];
        let mut n = 0;
        for p in s.strip_prefix(['v', 'V']).unwrap_or(s).split('.') { if n == 4 || p.starts_with('+') { return None; } v[n] = p.trim().parse::<i32>().ok().filter(|x| *x >= 0)?; n += 1; }
        if n < 2 { None } else { Some(Version(v)) }
    }
    /// A test build: the fourth number is above 0.
    pub fn is_test(&self) -> bool { self.0[3] > 0 }
    fn three(&self) -> String { format!("{}.{}.{}", self.0[0], self.0[1], self.0[2].max(0)) }
    /// All that tells builds apart, whatever the player has chosen to see.
    pub fn name(&self) -> String { if self.is_test() { format!("{}.{}", self.three(), self.0[3]) } else { self.three() } }
    /// How versions are shown: the fourth number only for test builds, and only when the player wants to see it.
    pub fn show(&self) -> String { if self.is_test() && show_test_versions() { format!("{}.{}", self.three(), self.0[3]) } else { self.three() } }
    /// The same with the fourth number in orange.
    pub fn rich(&self) -> String { if self.is_test() && show_test_versions() { format!("{}<color=#FFA33F>.{}</color>", self.three(), self.0[3]) } else { self.three() } }
}
/// ToString() of System.Version: all numbers that are there.
impl std::fmt::Display for Version { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(&self.0.iter().take_while(|n| **n >= 0).map(|n| n.to_string()).collect::<Vec<_>>().join(".")) } }
/// Shared by all mods, set from the config of this one.
pub fn show_test_versions() -> bool { data("TORMods.ShowTestVersions").as_bool() }
pub fn set_show_test_versions(on: bool) { set_data("TORMods.ShowTestVersions", &Managed::bool(on)) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("1.2.3") < v("1.2.3.0") && v("1.2.3.4") < v("1.2.4") && v("v1.10.0") > v("1.9.9"));
        assert_eq!([v("1.9.0"), v("1.10.0.1")].map(|v| v.name()), ["1.9.0", "1.10.0.1"]);
        assert_eq!((v("1.2.3").to_string(), v("1.2.3.4").to_string()), ("1.2.3".into(), "1.2.3.4".into()));
        assert_eq!((Version::parse("1"), Version::parse("1.x"), Version::parse("1.2.3.4.5"), Version::parse("")), (None, None, None, None));
    }
}
