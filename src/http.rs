//! A module for handling http interactivity. A separate module so that
//! when needed, we can easily switch libs

use anyhow::Context;
use ureq::{Response, get};

/// Base fetch method
pub fn fetch<P: AsRef<str>>(url: P) -> anyhow::Result<Response> {
    fetch_with_query(url, &[])
}

/// Fetch with query parameters. The values get encoded
pub fn fetch_with_query<P: AsRef<str>>(url: P, query: &[(&str, &str)]) -> anyhow::Result<Response> {
    let resp = query
        .iter()
        .fold(get(url.as_ref()), |req, (name, value)| {
            req.query(name, value)
        })
        .call()
        .with_context(|| "Failed to make http request".to_string())?;
    Ok(resp)
}

/// Fetch and convert response body to bytes
pub fn fetch_bytes<P: AsRef<str>>(url: P) -> anyhow::Result<Vec<u8>> {
    let resp = fetch(url)?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .with_context(|| "Failed to read bytes from http response.")?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARCHIVE: &str = "https://storage.googleapis.com/dart-archive/channels/stable/release";

    #[test]
    fn fetch_test() {
        let body = fetch(format!("{ARCHIVE}/latest/VERSION")).unwrap();
        assert!(body.into_string().unwrap().contains("version"));
    }

    #[test]
    fn fetch_bytes_test() {
        let url = format!("{ARCHIVE}/3.0.3/sdk/dartsdk-linux-x64-release.zip.sha256sum");
        assert!(!fetch_bytes(url).unwrap().is_empty());
    }
}
