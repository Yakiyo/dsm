use crate::platform::platform_name;
use anyhow::Context;
use std::path::Path;

#[cfg(windows)]
pub const AVAILABLE_SHELLS: &[&str; 5] = &["cmd", "powershell", "bash", "zsh", "fish"];

#[cfg(unix)]
pub const AVAILABLE_SHELLS: &[&str; 4] = &["bash", "zsh", "fish", "powershell"];

/// Enums of Shells
#[derive(Debug)]
pub enum Shell {
    Cmd,
    Powershell,
    Bash,
    Zsh,
    Fish,
}

impl Default for Shell {
    fn default() -> Self {
        match platform_name() {
            "linux" | "macos" => Self::Bash,
            "windows" => Self::Powershell,
            platform => {
                log::error!("Unknown platform {platform} received");
                std::process::exit(1);
            }
        }
    }
}

impl std::str::FromStr for Shell {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.to_lowercase();
        let s = s.as_str();
        if !AVAILABLE_SHELLS.contains(&s) {
            return Err(anyhow::anyhow!(
                "{s} is not a valid shell value. Must be one of ${}",
                AVAILABLE_SHELLS.join(", ")
            ));
        }
        let shell = match s {
            "cmd" => Shell::Cmd,
            "powershell" => Shell::Powershell,
            "bash" => Shell::Bash,
            "zsh" => Shell::Zsh,
            "fish" => Shell::Fish,
            _ => unreachable!(),
        };
        Ok(shell)
    }
}

impl Shell {
    /// Convert to string
    fn as_str(&self) -> &'static str {
        match self {
            Shell::Bash => "bash",
            Shell::Cmd => "cmd",
            Shell::Fish => "fish",
            Shell::Powershell => "powershell",
            Shell::Zsh => "zsh",
        }
    }
}

impl std::fmt::Display for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl Shell {
    /// Command to add the bin dir to the start of path
    pub fn path(&self, bin_dir: &Path) -> anyhow::Result<String> {
        let bin = bin_dir
            .to_str()
            .context("Unable to convert bin dir path to str")?;
        let s = match self {
            Shell::Bash | Shell::Zsh => {
                format!("export PATH={}:\"$PATH\";", self.quote(&unix_path(bin)))
            }
            Shell::Fish => format!("set -gx PATH {} $PATH;", self.quote(&unix_path(bin))),
            Shell::Powershell => {
                let separator = if cfg!(windows) { ";" } else { ":" };
                let bin = self.quote(&format!("{bin}{separator}"));
                format!("$env:PATH = {bin} + $env:PATH")
            }
            Shell::Cmd => {
                let current_path =
                    std::env::var_os("PATH").with_context(|| "Failed to read current path")?;
                let paths = std::iter::once(bin_dir.to_path_buf())
                    .chain(std::env::split_paths(&current_path));
                let new_path = std::env::join_paths(paths)
                    .map_err(|e| anyhow::anyhow!("Can't join paths. Source: {}", e))?;
                self.env_var("PATH", &new_path.to_string_lossy())
            }
        };
        Ok(s)
    }

    /// Command to set an environment variable
    pub fn env_var(&self, name: &str, value: &str) -> String {
        match self {
            Shell::Bash | Shell::Zsh => format!("export {name}={};", self.quote(value)),
            Shell::Fish => format!("set -gx {name} {};", self.quote(value)),
            Shell::Powershell => format!("$env:{name} = {}", self.quote(value)),
            // the quotes have to be around the name too, else they end up in the value
            Shell::Cmd => format!("SET \"{name}={value}\""),
        }
    }

    /// Quote a value so that the shell uses it exactly as it is
    fn quote(&self, value: &str) -> String {
        let escaped = match self {
            Shell::Bash | Shell::Zsh => value.replace('\'', r"'\''"),
            Shell::Fish => value.replace('\\', r"\\").replace('\'', r"\'"),
            // powershell treats curly quotes the same as straight ones
            Shell::Powershell => value
                .chars()
                .flat_map(|c| {
                    let is_quote = matches!(c, '\'' | '\u{2018}'..='\u{201B}');
                    std::iter::repeat_n(c, if is_quote { 2 } else { 1 })
                })
                .collect(),
            Shell::Cmd => return format!("\"{value}\""),
        };
        format!("'{escaped}'")
    }
}

#[cfg(not(windows))]
fn unix_path(p: &str) -> String {
    p.to_string()
}

/// Convert a windows path for use in the `PATH` of a unix shell. There, entries are separated by
/// colons, so the one in `C:\Users` would split the path into two
#[cfg(windows)]
fn unix_path(p: &str) -> String {
    use std::process::Command;

    // comes with git bash, msys2 and cygwin. Knows where drives are mounted
    match Command::new("cygpath").args(["-u", p]).output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => drive_to_unix(p),
    }
}

/// `C:\Users\User` to `/c/Users/User`
#[cfg(windows)]
fn drive_to_unix(p: &str) -> String {
    let p = p.replace('\\', "/");
    match p.split_once(':') {
        Some((drive, rest)) if drive.len() == 1 => format!("/{}{rest}", drive.to_lowercase()),
        _ => p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_special_characters() {
        let value = r"/a b/$HOME/it's\x";
        for (shell, expected) in [
            (Shell::Bash, r"export X='/a b/$HOME/it'\''s\x';"),
            (Shell::Zsh, r"export X='/a b/$HOME/it'\''s\x';"),
            (Shell::Fish, r"set -gx X '/a b/$HOME/it\'s\\x';"),
            (Shell::Powershell, r"$env:X = '/a b/$HOME/it''s\x'"),
            (Shell::Cmd, r#"SET "X=/a b/$HOME/it's\x""#),
        ] {
            assert_eq!(shell.env_var("X", value), expected);
        }
    }

    #[cfg(windows)]
    #[test]
    fn converts_drive_paths() {
        assert_eq!(drive_to_unix(r"C:\Users\Me\.dsm"), "/c/Users/Me/.dsm");
        assert_eq!(drive_to_unix("D:/dsm"), "/d/dsm");
        assert_eq!(drive_to_unix(r"\\server\share"), "//server/share");
    }

    #[cfg(unix)]
    #[test]
    fn path_is_added_first() {
        let path = Shell::Bash.path(Path::new("/home/me/.dsm/bin")).unwrap();
        assert_eq!(path, "export PATH='/home/me/.dsm/bin':\"$PATH\";");
    }
}
