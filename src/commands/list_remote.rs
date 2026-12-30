use crate::index;
use std::io::Write;

#[derive(clap::Args, Debug, Default)]
pub struct ListRemote {
    /// Use the saved list of versions even if it is old. Does not apply if there is none
    #[clap(long = "no-update")]
    no_update: bool,
}

impl super::Command for ListRemote {
    fn run(self, config: crate::config::Config) -> anyhow::Result<()> {
        let index_file = config.root_with_default().join("index.json");
        let versions = index::available_versions(&index_file, self.no_update)?;
        let mut stdout = std::io::stdout().lock();
        for version in versions {
            // fails when piped to something that stops reading early, like `head`
            if writeln!(stdout, "{version}").is_err() {
                break;
            }
        }
        Ok(())
    }
}
