//! Index of all available sdk versions.
//!
//! Google keeps every sdk in a public storage bucket, which can be listed without an account.
//! The result is cached in a file, as it takes multiple requests to get all of it.

use crate::config::EnsurePath;
use crate::http;
use crate::user_version::UserVersion;
use crate::version::{Channel, PartialVersion, Version};
use anyhow::Context;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

/// Lists objects in the bucket. See https://cloud.google.com/storage/docs/json_api/v1/objects/list
const BUCKET_URL: &str = "https://storage.googleapis.com/storage/v1/b/dart-archive/o";

/// How long the cached index is used before fetching it again
const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60); // 1 day

/// Name of a channel to its versions
type Index = BTreeMap<String, Vec<String>>;

/// Get all available versions, oldest first.
///
/// With `no_update` an existing cache is used no matter how old it is.
pub fn available_versions(file: &Path, no_update: bool) -> anyhow::Result<Vec<Version>> {
    // a file that cannot be read or parsed is the same as a missing one
    let cached = fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Index>(&bytes).ok());

    let index = match cached {
        Some(index) if no_update || is_fresh(file) => index,
        cached => {
            log::debug!("Missing or old index file. Fetching a new one");
            match (fetch_index(), cached) {
                (Ok(index), _) => {
                    // not being able to cache should not stop the list from being shown
                    if let Err(e) = write_index(file, &index) {
                        log::warn!("Could not save index file. {e:?}");
                    }
                    index
                }
                (Err(e), Some(old)) => {
                    log::debug!("{e:?}");
                    eprintln!(
                        "{}",
                        yansi::Paint::yellow(
                            "Could not update the list of versions, it might be outdated"
                        )
                    );
                    old
                }
                (Err(e), None) => return Err(e),
            }
        }
    };

    let mut versions: Vec<Version> = Channel::ALL
        .into_iter()
        .flat_map(|channel| {
            let names = index.get(channel.to_str()).map_or(&[][..], Vec::as_slice);
            parse_versions(names, channel)
        })
        .collect();
    versions.sort();
    Ok(versions)
}

/// Get the newest available version that matches. Does not use the cache, as that could miss a
/// version released today
pub fn newest_matching(partial: &PartialVersion) -> anyhow::Result<Version> {
    let names = fetch_channel(Channel::Stable).context("Failed to fetch available versions")?;
    partial
        .matching(parse_versions(&names, Channel::Stable))
        .pop()
        .with_context(|| format!("There is no stable version matching `{partial}`"))
}

/// Get the newest version in the saved index that `version` can stand for. The index is only
/// fetched if there is no saved one
pub fn newest_saved(file: &Path, version: &UserVersion) -> anyhow::Result<Version> {
    let versions = available_versions(file, true)?;
    match version {
        UserVersion::Version(v) => Some(*v),
        UserVersion::Partial(partial, _) => partial.matching(versions).pop(),
        UserVersion::Latest(channel) => versions.into_iter().rfind(|v| v.channel() == *channel),
        UserVersion::Alias(_) => None,
    }
    .with_context(|| {
        format!(
            "The saved list has no version matching `{version}`. Try again without `--no-update`"
        )
    })
}

/// Parse the versions of a channel, skipping other entries like `latest` or `29803`.
///
/// Some stable versions are also listed in beta and dev. Those are skipped as well, since they
/// are downloaded from the stable channel.
fn parse_versions(names: &[String], channel: Channel) -> Vec<Version> {
    names
        .iter()
        .filter_map(|name| Version::parse(name).ok())
        .filter(|version| version.channel() == channel)
        .collect()
}

fn is_fresh(file: &Path) -> bool {
    fs::metadata(file)
        .and_then(|meta| meta.modified())
        .is_ok_and(|time| time.elapsed().is_ok_and(|age| age < MAX_AGE))
}

/// Write to a temporary file first, so that an interrupted write cannot leave a broken index
fn write_index(file: &Path, index: &Index) -> anyhow::Result<()> {
    let dir = file.parent().context("Index file has no parent dir")?;
    dir.ensure_path()?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, index)?;
    tmp.persist(file)?;
    Ok(())
}

fn fetch_index() -> anyhow::Result<Index> {
    std::thread::scope(|scope| {
        Channel::ALL
            .map(|channel| (channel, scope.spawn(move || fetch_channel(channel))))
            .into_iter()
            .map(|(channel, thread)| {
                let versions = thread
                    .join()
                    .map_err(|_| anyhow::anyhow!("Fetching thread panicked"))?
                    .with_context(|| {
                        format!("Failed to fetch versions of the {channel} channel")
                    })?;
                Ok((channel.to_string(), versions))
            })
            .collect()
    })
}

/// Fetch the names of all versions in a channel
fn fetch_channel(channel: Channel) -> anyhow::Result<Vec<String>> {
    let prefix = format!("channels/{channel}/release/");
    let mut versions = Vec::new();
    let mut page_token = String::new();
    // a page has at most 1000 entries
    loop {
        let mut query = vec![
            ("prefix", prefix.as_str()),
            ("delimiter", "/"),
            ("fields", "prefixes,nextPageToken"),
        ];
        if !page_token.is_empty() {
            query.push(("pageToken", page_token.as_str()));
        }
        let page: serde_json::Value =
            serde_json::from_reader(http::fetch_with_query(BUCKET_URL, &query)?.into_reader())
                .context("Received invalid json")?;

        let names = parse_page(&page, &prefix);
        versions.extend(
            parse_versions(&names, channel)
                .iter()
                .map(Version::to_string),
        );
        match page["nextPageToken"].as_str() {
            Some(token) => page_token = token.to_string(),
            None => break,
        }
    }
    // never replace a good index with an empty one
    anyhow::ensure!(!versions.is_empty(), "Received no versions");
    Ok(versions)
}

/// Entries look like `channels/stable/release/3.0.3/`
fn parse_page(page: &serde_json::Value, prefix: &str) -> Vec<String> {
    page["prefixes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.as_str()?.strip_prefix(prefix)?.strip_suffix('/'))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_listing_page() {
        let page = serde_json::json!({ "prefixes": [
            "channels/beta/release/29803/",
            "channels/beta/release/2.8.1/",
            "channels/beta/release/3.1.0-63.1.beta/",
            "channels/beta/release/latest/",
        ]});
        let names = parse_page(&page, "channels/beta/release/");
        assert_eq!(names, ["29803", "2.8.1", "3.1.0-63.1.beta", "latest"]);
        assert_eq!(
            parse_versions(&names, Channel::Beta),
            [Version::parse("3.1.0-63.1.beta").unwrap()]
        );
        assert!(parse_page(&serde_json::json!({}), "x").is_empty());
    }

    #[test]
    fn resolves_from_saved_index() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("index.json");
        let index = Index::from([
            (
                "stable".into(),
                vec!["3.0.2".into(), "3.0.1".into(), "3.1.0".into()],
            ),
            ("dev".into(), vec!["3.2.0-1.0.dev".into()]),
        ]);
        write_index(&file, &index).unwrap();

        let resolve = |s: &str| {
            let version = UserVersion::parse(s).unwrap();
            newest_saved(&file, &version).map(|v| v.to_string())
        };
        assert_eq!(resolve("3.0").unwrap(), "3.0.2");
        assert_eq!(resolve("3").unwrap(), "3.1.0");
        assert_eq!(resolve("latest").unwrap(), "3.1.0");
        assert_eq!(resolve("latest-dev").unwrap(), "3.2.0-1.0.dev");
        assert!(resolve("latest-beta").is_err());
        assert!(resolve("3.2").is_err());
    }

    #[test]
    fn reads_cached_index_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("dsm").join("index.json");
        let index = Index::from([
            ("stable".into(), vec!["3.10.0".into(), "3.9.0".into()]),
            ("beta".into(), vec!["3.9.0".into()]),
            ("dev".into(), vec!["3.9.0-1.0.dev".into()]),
        ]);
        write_index(&file, &index).unwrap();

        let versions = available_versions(&file, true).unwrap();
        let versions: Vec<_> = versions.iter().map(Version::to_string).collect();
        assert_eq!(versions, ["3.9.0-1.0.dev", "3.9.0", "3.10.0"]);
    }
}
