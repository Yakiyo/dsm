//! Versions of the dart sdk. Every published version has one of these formats:
//!
//! - `3.0.3`
//! - `3.1.0-63.1.beta` and `3.1.0-63.0.dev`
//! - `1.11.0-dev.3.0`, used by dev versions before 2.8

use std::cmp::Ordering;
use std::str::FromStr;

/// Release channels of the dart sdk
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    Dev,
    Beta,
    Stable,
}

impl Channel {
    pub const ALL: [Channel; 3] = [Channel::Stable, Channel::Beta, Channel::Dev];

    pub fn to_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
            Channel::Dev => "dev",
        }
    }
}

impl FromStr for Channel {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Channel::ALL
            .into_iter()
            .find(|c| c.to_str() == s)
            .ok_or_else(|| anyhow::anyhow!("Unknown channel `{s}`. Must be stable, beta or dev"))
    }
}

impl std::fmt::Display for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_str())
    }
}

/// The part after the `-` in a version
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prerelease {
    Beta(u32, u32),
    Dev(u32, u32),
    /// `dev.3.0` instead of `3.0.dev`
    OldDev(u32, u32),
}

/// An exact version of the dart sdk
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
    prerelease: Option<Prerelease>,
}

impl Version {
    /// Parse a version. Anything that is not exactly in one of the known formats is an error
    pub fn parse<S: AsRef<str>>(s: S) -> anyhow::Result<Self> {
        let s = s.as_ref();
        Self::parse_parts(s)
            // numbers like `03` or `+3` parse too, but would turn into a different version
            .filter(|v| v.to_string() == s)
            .ok_or_else(|| anyhow::anyhow!("Invalid version `{s}`"))
    }

    fn parse_parts(s: &str) -> Option<Self> {
        let (numbers, prerelease) = match s.split_once('-') {
            Some((numbers, prerelease)) => (numbers, Some(prerelease)),
            None => (s, None),
        };
        let [major, minor, patch] = split_dots(numbers)?;
        let prerelease = match prerelease {
            None => None,
            Some(p) => Some(match split_dots(p)? {
                ["dev", a, b] => Prerelease::OldDev(a.parse().ok()?, b.parse().ok()?),
                [a, b, "dev"] => Prerelease::Dev(a.parse().ok()?, b.parse().ok()?),
                [a, b, "beta"] => Prerelease::Beta(a.parse().ok()?, b.parse().ok()?),
                _ => return None,
            }),
        };
        Some(Self {
            major: major.parse().ok()?,
            minor: minor.parse().ok()?,
            patch: patch.parse().ok()?,
            prerelease,
        })
    }

    /// Channel the version is released in
    pub fn channel(&self) -> Channel {
        match self.prerelease {
            None => Channel::Stable,
            Some(Prerelease::Beta(..)) => Channel::Beta,
            Some(Prerelease::Dev(..) | Prerelease::OldDev(..)) => Channel::Dev,
        }
    }

    pub fn to_str(self) -> String {
        self.to_string()
    }
}

/// A version without the patch or minor part, like `3.0` or `3`. Only matches stable versions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartialVersion {
    major: u32,
    minor: Option<u32>,
}

impl PartialVersion {
    pub fn parse(s: &str) -> Option<Self> {
        let (major, minor) = match s.split_once('.') {
            Some((major, minor)) => (major, Some(minor.parse().ok()?)),
            None => (s, None),
        };
        let partial = Self {
            major: major.parse().ok()?,
            minor,
        };
        // same as for full versions, `03` or `+3` are not valid
        (partial.to_string() == s).then_some(partial)
    }

    /// All stable versions that match, oldest first
    pub fn matching(&self, versions: impl IntoIterator<Item = Version>) -> Vec<Version> {
        let mut versions: Vec<Version> = versions
            .into_iter()
            .filter(|v| v.channel() == Channel::Stable)
            .filter(|v| v.major == self.major && self.minor.is_none_or(|minor| v.minor == minor))
            .collect();
        versions.sort();
        versions
    }
}

impl std::fmt::Display for PartialVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.minor {
            Some(minor) => write!(f, "{}.{minor}", self.major),
            None => write!(f, "{}", self.major),
        }
    }
}

/// Split into exactly 3 parts
fn split_dots(s: &str) -> Option<[&str; 3]> {
    s.split('.').collect::<Vec<_>>().try_into().ok()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let key = |v: &Self| {
            let (old, a, b) = match v.prerelease {
                None => (false, 0, 0),
                Some(Prerelease::Beta(a, b) | Prerelease::Dev(a, b)) => (false, a, b),
                Some(Prerelease::OldDev(a, b)) => (true, a, b),
            };
            // prereleases come before the stable version with the same numbers
            let stable = v.prerelease.is_none();
            (v.major, v.minor, v.patch, stable, old, a, b, v.channel())
        };
        key(self).cmp(&key(other))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl FromStr for Version {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Version::parse(s)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        match self.prerelease {
            None => Ok(()),
            Some(Prerelease::Beta(a, b)) => write!(f, "-{a}.{b}.beta"),
            Some(Prerelease::Dev(a, b)) => write!(f, "-{a}.{b}.dev"),
            Some(Prerelease::OldDev(a, b)) => write!(f, "-dev.{a}.{b}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_format() {
        for (s, channel) in [
            ("3.0.3", Channel::Stable),
            ("3.1.0-63.1.beta", Channel::Beta),
            ("3.1.0-63.0.dev", Channel::Dev),
            ("1.11.0-dev.3.0", Channel::Dev),
        ] {
            let version = Version::parse(s).unwrap();
            assert_eq!(version.to_string(), s);
            assert_eq!(version.channel(), channel);
        }
    }

    #[test]
    fn rejects_everything_else() {
        for s in [
            "",
            "3",
            "3.0",
            "3.0.3.1",
            "3.0.3 ",
            "3.0.3foo",
            "3.0.3-",
            "3.0.3-rc.1",
            "3.0.3-1.2.nightly",
            "3.0.3-dev.1",
            "3.0.3-beta.1.2",
            "3.0.3-1.2.dev-x",
            "03.0.3",
            "+3.0.3",
            "29803",
            "latest",
            "99999999999.0.0",
        ] {
            assert!(Version::parse(s).is_err(), "`{s}` was accepted");
        }
    }

    #[test]
    fn parses_partial_versions() {
        for s in ["3", "3.0", "2.19", "0.8"] {
            assert_eq!(PartialVersion::parse(s).unwrap().to_string(), s);
        }
        for s in [
            "", ".", "3.", ".3", "3.0.3", "03", "3.00", "+3", "3.x", "3 ", "3-dev", "v3",
        ] {
            assert!(PartialVersion::parse(s).is_none(), "`{s}` was accepted");
        }
    }

    #[test]
    fn partial_versions_match_stable_versions() {
        let versions = [
            "3.10.0",
            "3.1.9",
            "3.1.10",
            "3.1.0-63.1.beta",
            "3.11.0-1.0.dev",
            "2.19.6",
        ]
        .map(|s| Version::parse(s).unwrap());
        let matching = |s: &str| {
            let versions = PartialVersion::parse(s).unwrap().matching(versions);
            versions.iter().map(Version::to_string).collect::<Vec<_>>()
        };
        assert_eq!(matching("3.1"), ["3.1.9", "3.1.10"]);
        assert_eq!(matching("3"), ["3.1.9", "3.1.10", "3.10.0"]);
        assert_eq!(matching("2"), ["2.19.6"]);
        assert!(matching("3.11").is_empty());
        assert!(matching("1").is_empty());
    }

    #[test]
    fn sorts_by_release_order() {
        let sorted = [
            "1.11.0-dev.3.0",
            "1.11.0-dev.10.0",
            "1.11.0",
            "3.9.0-63.0.dev",
            "3.9.0-333.0.dev",
            "3.9.0-333.2.beta",
            "3.9.0",
            "3.10.0",
        ];
        let mut versions = sorted.map(|s| Version::parse(s).unwrap());
        versions.reverse();
        versions.sort();
        assert_eq!(versions.map(|v| v.to_string()), sorted);
    }
}
