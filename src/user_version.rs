use crate::alias::{Alias, alias_path};
use crate::http;
use crate::version::{Channel, Version as DartVersion};
use anyhow::Context;
use std::path;

/// Represents a user version
#[derive(Debug, PartialEq)]
pub enum UserVersion {
    Version(DartVersion),
    Alias(String),
    Latest(Channel),
}

impl UserVersion {
    /// Parse string to Version
    pub fn parse<S: AsRef<str>>(s: S) -> anyhow::Result<Self> {
        let s = s.as_ref();
        let lowercased = s.to_lowercase();

        if lowercased == "latest" {
            return Ok(Self::Latest(Channel::Stable));
        } else if let Some(channel) = lowercased
            .strip_prefix("latest-")
            .or_else(|| lowercased.strip_prefix("latest/"))
        {
            return Ok(Self::Latest(channel.parse()?));
        } else if let Ok(v) = DartVersion::parse(lowercased.trim_start_matches('v')) {
            return Ok(Self::Version(v));
        }
        // aliases are stored with the case they were created with
        Ok(Self::Alias(s.to_string()))
    }

    /// Version to string
    pub fn to_str(&self) -> String {
        match self {
            UserVersion::Version(v) => format!("v{v}"),
            UserVersion::Alias(a) => a.to_string(),
            UserVersion::Latest(c) => format!("latest-{c}"),
        }
    }

    /// Convert to a version. Aliases are looked up in `aliases_dir`
    pub fn to_version<P: AsRef<path::Path>>(&self, aliases_dir: P) -> anyhow::Result<DartVersion> {
        match self {
            UserVersion::Version(a) => Ok(*a),
            UserVersion::Alias(a) => {
                let alias: Alias = alias_path(aliases_dir, a)?
                    .as_path()
                    .try_into()
                    .with_context(|| {
                        format!("`{a}` is not a valid version or an existing alias")
                    })?;
                Ok(alias.version)
            }
            UserVersion::Latest(c) => UserVersion::resolve_latest(c),
        }
    }

    /// Resolve to latest version
    pub fn resolve_latest(channel: &Channel) -> anyhow::Result<DartVersion> {
        DartVersion::parse(fetch_latest_version(channel)?).with_context(|| "Invalid version string")
    }
}

impl std::str::FromStr for UserVersion {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        UserVersion::parse(s)
    }
}

impl std::fmt::Display for UserVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_str())
    }
}

impl std::default::Default for UserVersion {
    fn default() -> Self {
        UserVersion::Alias("default".into())
    }
}

/// Fetch the latest version for the stable dart sdk
pub fn fetch_latest_version(channel: &Channel) -> anyhow::Result<String> {
    let resp = http::fetch(format!(
        "https://storage.googleapis.com/dart-archive/channels/{channel}/release/latest/VERSION"
    ))
    .with_context(|| "Failed to fetch latest version of the sdk")?;
    let json = resp
        .into_string()
        .with_context(|| "Invalid string content in response body")?;
    let json: serde_json::Value =
        serde_json::from_str(json.as_str()).with_context(|| "Invalid json string")?;

    Ok(String::from(json["version"].as_str().with_context(
        || "Received non string value for version.",
    )?))
}

pub fn list_versions<P: AsRef<path::Path>>(dir: P) -> anyhow::Result<Vec<DartVersion>> {
    let dir = dir.as_ref();
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut vec: Vec<DartVersion> = dir
        .read_dir()?
        .filter_map(Result::ok)
        .filter(|f| !f.file_name().to_str().map_or(false, |f| f.starts_with('.')))
        .filter_map(|f| f.file_name().to_str().map(str::to_string))
        .map(DartVersion::parse)
        .filter_map(Result::ok)
        .collect();
    vec.sort();
    Ok(vec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_version_test() {
        let latest = fetch_latest_version(&Channel::Stable);
        let latest = latest.unwrap();
        let version = DartVersion::parse(latest).unwrap();
        assert_eq!(version.channel(), Channel::Stable);
    }

    #[test]
    fn latest_needs_a_known_channel() {
        let parse = |s: &str| UserVersion::parse(s);
        assert_eq!(
            parse("latest").unwrap(),
            UserVersion::Latest(Channel::Stable)
        );
        assert_eq!(
            parse("latest/beta").unwrap(),
            UserVersion::Latest(Channel::Beta)
        );
        assert_eq!(
            parse("latest-dev").unwrap(),
            UserVersion::Latest(Channel::Dev)
        );
        assert!(parse("latest-foo").is_err());
    }

    #[test]
    fn alias_resolves_to_version() {
        let dir = tempfile::tempdir().unwrap();
        let (installs, aliases) = (dir.path().join("installs"), dir.path().join("aliases"));
        std::fs::create_dir_all(installs.join("3.0.3")).unwrap();
        let version = DartVersion::parse("3.0.3").unwrap();
        crate::alias::create_alias(aliases.clone(), installs, &version, "Pinned").unwrap();

        let resolve = |s: &str| UserVersion::parse(s).unwrap().to_version(&aliases);
        assert_eq!(resolve("Pinned").unwrap(), version);
        assert_eq!(resolve("v3.0.3").unwrap(), version);
        assert!(resolve("missing").is_err());
    }
}
