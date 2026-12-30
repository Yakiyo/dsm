use crate::alias;
use crate::config::Config;
use crate::user_version::UserVersion;
use yansi::Paint;

#[derive(clap::Args, Debug, Default)]
pub struct Alias {
    /// The installed version to create an alias for. Partial versions like `3.0` use the newest
    /// matching one
    version: UserVersion,

    /// Name of the alias
    name: String,
}

impl super::Command for Alias {
    fn run(self, config: Config) -> anyhow::Result<()> {
        if alias::alias_path(config.aliases_dir(), &self.name)?.exists() {
            log::warn!("Alias with that name already exists. Overwriting it.");
        }
        let version = self
            .version
            .to_version(&config.aliases_dir(), &config.installation_dir())?;
        alias::create_alias(
            config.aliases_dir(),
            config.installation_dir(),
            &version,
            &self.name,
        )?;
        println!(
            "Created alias for {} with name {}",
            Paint::blue(format!("v{version}")),
            Paint::blue(self.name)
        );
        Ok(())
    }
}
