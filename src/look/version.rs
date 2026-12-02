//! Versions and version ranges of looks: `X.Y.Z`, compared as numbers.

use std::cmp::Ordering;
use std::fmt;

/// `X.Y.Z`; a pre-release suffix (`-dev`, `-rc.1`) is read and ignored, so
/// a development build of 0.3.0 counts as 0.3.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// `X.Y.Z` (or `X.Y`, read as `X.Y.0`, when `short` is allowed).
    pub fn parse(s: &str, short: bool) -> Result<Version, String> {
        let bad = || format!("\"{s}\" is not a version like 1.2.3");
        let core = s.trim();
        let core = core.split_once('-').map_or(core, |(c, _)| c);
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 && !(short && parts.len() == 2) {
            return Err(bad());
        }
        let mut n = [0u32; 3];
        for (i, p) in parts.iter().enumerate() {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) || (p.len() > 1 && p.starts_with('0')) {
                return Err(bad());
            }
            n[i] = p.parse().map_err(|_| bad())?;
        }
        Ok(Version(n[0], n[1], n[2]))
    }

    /// VictiDE's own version, as this crate was built (every crate carries
    /// VictiDE's: victi-session's dev/README.md, "One version").
    pub fn victide() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION"), false).unwrap_or(Version(0, 0, 0))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// A scene language level, `A.B`: two whole numbers (0.10 comes after 0.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Level(pub u32, pub u32);

impl Level {
    pub fn parse(s: &str) -> Result<Level, String> {
        let bad = || format!("\"{s}\" is not a language level like 0.9");
        let (a, b) = s.trim().split_once('.').ok_or_else(bad)?;
        let num = |p: &str| {
            if p.is_empty() || !p.bytes().all(|c| c.is_ascii_digit()) {
                Err(bad())
            } else {
                p.parse::<u32>().map_err(|_| bad())
            }
        };
        Ok(Level(num(a)?, num(b)?))
    }

    /// The level `scaena --version` says: `… · language 0.9`.
    pub fn from_version_line(line: &str) -> Option<Level> {
        let at = line.find("language ")?;
        let rest = &line[at + "language ".len()..];
        let word: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        Level::parse(&word).ok()
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.0, self.1)
    }
}

/// `>=0.3.0, <0.4.0`: every comparison must hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range(pub Vec<(Op, Version)>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Ge,
    Gt,
    Le,
    Lt,
    Eq,
}

impl Range {
    pub fn parse(s: &str) -> Result<Range, String> {
        let mut out = Vec::new();
        for part in s.split(',') {
            let p = part.trim();
            let (op, rest) = if let Some(r) = p.strip_prefix(">=") {
                (Op::Ge, r)
            } else if let Some(r) = p.strip_prefix("<=") {
                (Op::Le, r)
            } else if let Some(r) = p.strip_prefix('>') {
                (Op::Gt, r)
            } else if let Some(r) = p.strip_prefix('<') {
                (Op::Lt, r)
            } else if let Some(r) = p.strip_prefix('=') {
                (Op::Eq, r)
            } else {
                (Op::Ge, p)
            };
            out.push((
                op,
                Version::parse(rest, true).map_err(|e| format!("requires.victide: {e}"))?,
            ));
        }
        if out.is_empty() {
            return Err("requires.victide is empty".into());
        }
        Ok(Range(out))
    }

    pub fn holds(&self, v: Version) -> bool {
        self.0.iter().all(|(op, w)| {
            let c = v.cmp(w);
            match op {
                Op::Ge => c != Ordering::Less,
                Op::Gt => c == Ordering::Greater,
                Op::Le => c != Ordering::Greater,
                Op::Lt => c == Ordering::Less,
                Op::Eq => c == Ordering::Equal,
            }
        })
    }

    /// The lowest version the range asks for, if it has one (`>=` or `>`),
    /// for "needs VictiDE 0.4.0 or newer".
    pub fn lowest(&self) -> Option<Version> {
        self.0
            .iter()
            .filter(|(op, _)| matches!(op, Op::Ge | Op::Gt | Op::Eq))
            .map(|(_, v)| *v)
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(Version::parse("0.10.0", false).unwrap() > Version::parse("0.9.9", false).unwrap());
        assert_eq!(Version::parse("0.3.0-dev", false).unwrap(), Version(0, 3, 0));
        assert!(Version::parse("1.2", false).is_err());
        assert_eq!(Version::parse("1.2", true).unwrap(), Version(1, 2, 0));
        assert!(Version::parse("01.2.3", false).is_err());
        assert!(Version::parse("1.2.x", false).is_err());
    }

    #[test]
    fn ranges_hold_or_not() {
        let r = Range::parse(">=0.3.0, <0.4").unwrap();
        assert!(r.holds(Version(0, 3, 0)));
        assert!(r.holds(Version(0, 3, 9)));
        assert!(!r.holds(Version(0, 4, 0)));
        assert!(!r.holds(Version(0, 2, 4)));
        assert_eq!(r.lowest(), Some(Version(0, 3, 0)));
        assert!(Range::parse(">=0.x").is_err());
        assert!(Range::parse("0.3.0").unwrap().holds(Version(1, 0, 0)));
    }

    #[test]
    fn levels_are_two_whole_numbers() {
        assert!(Level::parse("0.10").unwrap() > Level::parse("0.9").unwrap());
        assert_eq!(
            Level::from_version_line("scaena 0.3.0 (VictiDE 0.3.0, abc) · pleamar-compatible 0.7.31 · language 0.9"),
            Some(Level(0, 9))
        );
        assert_eq!(Level::from_version_line("scaena 0.3.0"), None);
    }
}
