use crate::alias;
use crate::config::Config;
use crate::fs::remove_link;
use crate::user_version::UserVersion;
use anyhow::Context;
use yansi::Paint;

#[derive(clap::Args, Debug, Default)]
pub struct Uninstall {
    /// The version to uninstall
    version: UserVersion,
}

impl super::Command for Uninstall {
    fn run(self, config: Config) -> anyhow::Result<()> {
        if let UserVersion::Latest(_) = self.version {
            anyhow::bail!(
                "Invalid version string. latest-channel is not valid for uninstallation. Provide an alias or full semver."
            );
        }

        // never guess which one to delete
        let matches = self
            .version
            .partial_matches(&config.aliases_dir(), &config.installation_dir())?
            .unwrap_or_default();
        if matches.len() > 1 {
            let matches: Vec<_> = matches.iter().map(|v| v.to_str()).collect();
            anyhow::bail!(
                "Multiple installed versions match `{}`: {}. Provide the full version",
                self.version,
                matches.join(", ")
            );
        }

        let version = self
            .version
            .to_version(&config.aliases_dir(), &config.installation_dir())
            .with_context(|| "Unable to resolve version")?;
        let p = config.installation_dir().join(version.to_string());
        if !p.exists() {
            return Err(anyhow::anyhow!(
                "Version {} is not installed. Use the `ls` command to view all installed versions",
                Paint::cyan(&self.version)
            ));
        }

        // has to be checked before deleting, a link with a missing target has no current version
        let is_current = matches!(config.current_version(), Ok(Some(v)) if v == version);

        std::fs::remove_dir_all(p).with_context(|| {
            format!(
                "Could not delete installation dir for version {}",
                Paint::red(&self.version)
            )
        })?;

        // Clean up links that pointed to the deleted version
        if is_current {
            remove_link(config.bin_dir()).with_context(|| "Failed to remove bin link")?;
        }
        let aliases = alias::create_alias_hash(config.aliases_dir())
            .with_context(|| "Failed to fetch aliases")?
            .remove(&version.to_string())
            .unwrap_or_default();

        for alias in aliases {
            remove_link(config.aliases_dir().join(&alias))
                .with_context(|| format!("Failed to remove alias {alias}"))?;
        }

        println!(
            "Successfully uninstalled Dart SDK version {} from system",
            Paint::green(self.version.resolved_name(&version))
        );
        if is_current {
            eprintln!(
                "{}",
                Paint::yellow(format!(
                    "Warning: v{version} was the active version. Switch to another one with `dsm use <version>`"
                ))
            );
        }
        Ok(())
    }
}
