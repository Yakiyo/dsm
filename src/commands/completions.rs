use crate::cli::Cli;
use crate::shell::Shell;
use clap::CommandFactory;
use clap_complete::{Shell as Sh, generate};

#[derive(clap::Args, Debug, Default)]
pub struct Completions {
    shell: Shell,
}

impl super::Command for Completions {
    fn run(self, _: crate::config::Config) -> anyhow::Result<()> {
        let mut app: clap::builder::Command = Cli::command();
        let mut stdio = std::io::stdout();
        let mut print_for = move |sh: Sh| generate(sh, &mut app, "dsm", &mut stdio);
        match self.shell {
            Shell::Bash => print_for(Sh::Bash),
            Shell::Powershell => print_for(Sh::PowerShell),
            Shell::Zsh => print_for(Sh::Zsh),
            Shell::Fish => print_for(Sh::Fish),
            Shell::Cmd => anyhow::bail!("Shell completion for command prompt is not supported"),
        }
        Ok(())
    }
}
