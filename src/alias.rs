use crate::config::EnsurePath;
use crate::fs::{remove_link, symlink_dir};
use crate::version::Version;
use anyhow::Context;
use std::collections::HashMap;
use std::path;

/// Represents an alias with name `name` pointing to `version`
#[derive(Debug)]
pub struct Alias {
    pub name: String,
    pub version: Version,
}

impl Alias {
    /// Inner version's string format
    pub fn v_str(&self) -> String {
        (self.version).to_string()
    }
}

impl std::convert::TryInto<Alias> for &std::path::Path {
    type Error = anyhow::Error;

    fn try_into(self) -> Result<Alias, Self::Error> {
        let name = &self
            .file_name()
            .with_context(|| "Unable to read path")?
            .to_str()
            .with_context(|| "Invalid dir name as alias")?;
        let link = std::fs::read_link(self)?;
        let link = link
            .file_name()
            .with_context(|| "Unable to read file name for version directory")?
            .to_str()
            .with_context(|| "Could not convert file name to string")?;
        Ok(Alias {
            name: name.to_string(),
            version: Version::parse(link).context("Invalid version string")?,
        })
    }
}

/// List all aliases. The aliases dir only exists once an alias has been created
pub fn list_aliases<P: AsRef<path::Path>>(alias_dir: P) -> anyhow::Result<Vec<Alias>> {
    let alias_dir = alias_dir.as_ref();
    if !alias_dir.exists() {
        return Ok(vec![]);
    }
    let aliases: Vec<Alias> = std::fs::read_dir(alias_dir)?
        .filter_map(Result::ok)
        .filter_map(|x| TryInto::<Alias>::try_into(x.path().as_path()).ok())
        .collect();
    Ok(aliases)
}

/// Path to the alias called `name`. Fails if the name could point outside of the aliases dir
pub fn alias_path<P: AsRef<path::Path>>(alias_dir: P, name: &str) -> anyhow::Result<path::PathBuf> {
    // windows drops trailing dots and spaces from paths, so `...` would be the aliases dir itself
    let invalid = name.is_empty()
        || name.ends_with(['.', ' '])
        || name.contains(['/', '\\', ':'])
        || name.contains(char::is_control);
    if invalid {
        anyhow::bail!(
            "Invalid alias name `{name}`. It cannot be empty, contain / \\ : or end with a dot or space"
        );
    }
    Ok(alias_dir.as_ref().join(name))
}

/// Create an alias to a version
pub fn create_alias(
    alias_dir: path::PathBuf,
    version_dir: path::PathBuf,
    version: &Version,
    name: &str,
) -> anyhow::Result<Alias> {
    let alias_path = alias_path(&alias_dir, name)?;
    alias_dir.ensure_path()?;
    let version_dir = version_dir.join(version.to_str());
    if !version_dir.exists() {
        return Err(anyhow::anyhow!("Version v{version} is not installed"));
    }

    remove_link(&alias_path).with_context(|| "Failed to replace existing alias")?;
    symlink_dir(version_dir, alias_path).with_context(|| "Failed to create alias symlink")?;
    Ok(Alias {
        name: name.to_string(),
        version: *version,
    })
}

/// Generate hashmap of aliases
pub fn create_alias_hash<P: AsRef<path::Path>>(
    alias_dir: P,
) -> anyhow::Result<HashMap<String, Vec<String>>> {
    let mut aliases = list_aliases(alias_dir.as_ref())?;
    let mut hashmap: HashMap<String, Vec<String>> = HashMap::with_capacity(aliases.len());
    for alias in aliases.drain(..) {
        if let Some(value) = hashmap.get_mut(&alias.version.to_str()) {
            value.push(alias.name);
        } else {
            hashmap.insert(alias.version.to_str(), vec![alias.name]);
        }
    }
    Ok(hashmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_aliases_without_alias_dir() {
        let dir = tempfile::tempdir().unwrap();
        assert!(list_aliases(dir.path().join("aliases")).unwrap().is_empty());
    }

    #[test]
    fn alias_path_stays_in_alias_dir() {
        let dir = path::Path::new("aliases");
        for name in [
            "", ".", "..", "...", ".. ", " ", "../x", "a/b", "a\\b", "/abs", "C:", "C:\\x",
        ] {
            assert!(alias_path(dir, name).is_err(), "`{name}` was accepted");
        }
        for name in ["pinned", "my-app_2", "v3.x", "my app"] {
            assert_eq!(alias_path(dir, name).unwrap(), dir.join(name));
        }
    }
}
