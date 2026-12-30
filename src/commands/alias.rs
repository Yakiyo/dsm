use crate::alias;
use crate::config::Config;
use crate::version::Version;
use yansi::Paint;

#[derive(clap::Args, Debug, Default)]
pub struct Alias {
    version: Version,
    name: String,
}

impl super::Command for Alias {
    fn run(self, config: Config) -> anyhow::Result<()> {
        if alias::alias_path(config.aliases_dir(), &self.name)?.exists() {
            log::warn!("Alias with that name already exists. Overwriting it.");
        }
        alias::create_alias(
            config.aliases_dir(),
            config.installation_dir(),
            &self.version,
            &self.name,
        )?;
        println!(
            "Created alias for {} with name {}",
            Paint::blue(format!("v{}", self.version)),
            Paint::blue(self.name)
        );
        Ok(())
    }
}
