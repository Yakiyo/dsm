use anyhow::Context;
use std::collections::BTreeMap;

use crate::shell::{AVAILABLE_SHELLS, Shell};

#[derive(clap::Args, Debug, Default)]
pub struct Env {
    /// The shell syntax to use
    #[clap(possible_values = AVAILABLE_SHELLS)]
    shell: Option<Shell>,

    /// Print as json
    #[clap(long, conflicts_with = "shell")]
    json: bool,
}

impl super::Command for Env {
    fn run(self, config: crate::config::Config) -> anyhow::Result<()> {
        let mut env_vars = BTreeMap::from([
            ("DSM_ARCH", config.arch.to_string()),
            ("DSM_NO_COLORS", config.disable_colors.to_string()),
            (
                "DSM_DIR",
                format!("{}", config.root_with_default().display()),
            ),
        ]);
        // without a custom one, the bin dir depends on DSM_DIR
        if let Some(bin) = &config.bin {
            env_vars.insert("DSM_BIN", format!("{}", bin.display()));
        }

        if self.json {
            println!("{}", serde_json::to_string_pretty(&env_vars).unwrap());
            return Ok(());
        }

        let shell = self.shell.with_context(|| "Missing argument for <SHELL>")?;
        println!("{}", shell.path(&config.bin_dir())?);
        for (name, value) in env_vars {
            println!("{}", shell.env_var(name, &value));
        }
        Ok(())
    }
}
