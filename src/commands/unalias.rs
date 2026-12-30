use anyhow::Context;
use yansi::Paint;

use crate::alias::alias_path;
use crate::config::Config;
use crate::fs::remove_link;

#[derive(clap::Args, Debug, Default)]
pub struct Unalias {
    alias: String,
}

impl super::Command for Unalias {
    fn run(self, config: Config) -> anyhow::Result<()> {
        let alias_path = alias_path(config.aliases_dir(), &self.alias)?;
        if !remove_link(alias_path).with_context(|| "Failed to remove alias")? {
            return Err(anyhow::anyhow!(
                "No alias with the name `{}` exists",
                Paint::red(&self.alias).bold()
            ));
        }
        println!("Successfully removed alias");
        Ok(())
    }
}
