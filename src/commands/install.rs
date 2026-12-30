use crate::arch::Arch;
use crate::config::{Config, EnsurePath};
use crate::http::fetch_bytes;
use crate::index;
use crate::platform::platform_name;
use crate::user_version::UserVersion;
use crate::version::Version;
use anyhow::Context;
use indicatif::{ProgressBar, ProgressStyle};
use std::fs::File;
use std::io::Write;
use std::path::Path;
use yansi::Paint;
use zip::read::ZipArchive;

#[derive(clap::Args, Debug, Default)]
pub struct Install {
    /// The version to install. Partial versions like `3.0` install the newest matching one
    pub version: UserVersion,

    /// Install without verifying the checksum of the downloaded file
    #[clap(long = "ignore-checksum")]
    pub ignore_checksum: bool,

    /// Look up partial and latest versions in the saved list instead of asking google, even if
    /// it is old. Does not apply if there is none
    #[clap(long = "no-update")]
    pub no_update: bool,
}

impl super::Command for Install {
    fn run(self, config: Config) -> anyhow::Result<()> {
        let version = match self.version {
            UserVersion::Version(v) => v,
            UserVersion::Alias(_) => {
                anyhow::bail!("Invalid version string provided. Must be a valid semver")
            }
            version if self.no_update => {
                let index_file = config.root_with_default().join("index.json");
                index::newest_saved(&index_file, &version)?
            }
            UserVersion::Partial(p, _) => index::newest_matching(&p)?,
            UserVersion::Latest(c) => UserVersion::resolve_latest(&c)?,
        };

        config
            .installation_dir()
            .ensure_path()
            .with_context(|| "Failed to setup dsm dirs")?;

        install_dart_sdk(&version, &config, self.ignore_checksum)?;
        println!(
            "Successfully installed Dart SDK {}",
            Paint::green(format!("v{}", version))
        );

        Ok(())
    }
}

/// Install dart sdk
fn install_dart_sdk(
    version: &Version,
    config: &Config,
    ignore_checksum: bool,
) -> anyhow::Result<()> {
    let p = config.installation_dir().join(version.to_str());
    if p.exists() {
        return Err(anyhow::anyhow!(
            "Version {version} is already installed. For reinstalling, please uninstall first then install again."
        ));
    }

    println!("Downloading Dart SDK {}", Paint::cyan(version));

    let url = archive_url(version, &config.arch);
    let archive = fetch_bytes(&url)
        .with_context(|| "No Dart SDK available with provided arch type or version.")?;

    if ignore_checksum {
        eprintln!(
            "{}",
            Paint::yellow("Warning: Not verifying the checksum of the downloaded file")
        );
    } else {
        fetch_bytes(format!("{url}.sha256sum"))
            .with_context(|| "Could not download the checksum")
            .and_then(|checksum| verify_checksum(&archive, &checksum))
            .with_context(
                || "Failed to verify the downloaded file. Try again, or use `--ignore-checksum` to install it anyway",
            )?;
    }

    let mut tmp = tempfile::tempfile().with_context(|| "Failed to create temporary file")?;
    let tmp_dir = tempfile::tempdir_in(config.installation_dir())
        .with_context(|| "Could not create tmp dir")?;

    tmp.write_all(&archive)
        .with_context(|| "Failed to write contents to temp file")?;

    extract(&tmp, tmp_dir.path())?;

    std::fs::rename(tmp_dir.path().join("dart-sdk"), p)
        .with_context(|| "Failed to copy extracted files to installation dir.")?;

    if let Err(e) = tmp_dir.close() {
        log::warn!("Could not close temp dir. Please remove it manually\n{e}");
    }
    Ok(())
}

/// Check the archive against the contents of its checksum file, which is `<sha256> *<filename>`
fn verify_checksum(archive: &[u8], checksum: &[u8]) -> anyhow::Result<()> {
    use sha2::{Digest, Sha256};

    let expected = std::str::from_utf8(checksum)
        .ok()
        .and_then(|s| s.split_whitespace().next())
        .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
        .context("Received an invalid checksum file")?;
    let actual = format!("{:x}", Sha256::digest(archive));
    anyhow::ensure!(
        actual.eq_ignore_ascii_case(expected),
        "Checksum does not match. Expected {expected}, got {actual}"
    );
    Ok(())
}

fn extract(zipfile: &File, dest: &Path) -> anyhow::Result<()> {
    let mut zip = ZipArchive::new(zipfile).context("Downloaded file is not a valid zip")?;
    if !dest.exists() {
        std::fs::create_dir_all(dest)
            .with_context(|| "Unable to create temp dir for extracting files")?;
    }
    let pb = ProgressBar::new(zip.len().try_into().unwrap());
    pb.set_style(
        ProgressStyle::with_template("[{bar:60.cyan/blue}] {pos}/{len} ({percent}%)")
            .unwrap()
            .progress_chars("#>-"),
    );
    pb.println("Extracting files");

    for i in 0..zip.len() {
        let mut file = zip.by_index(i).context("Cannot read file in archive")?;
        let path = match file.enclosed_name() {
            Some(p) => dest.join(p),
            None => continue,
        };
        if file.name().ends_with('/') {
            std::fs::create_dir_all(path).unwrap();
            continue;
        }
        if let Some(p) = path.parent() {
            if !p.exists() {
                std::fs::create_dir_all(p).unwrap();
            }
        }
        let mut outfile = std::fs::File::create(&path)
            .context("Failed to create output file while extracting")?;
        std::io::copy(&mut file, &mut outfile)
            .context("Failed to copy file from archive to disk")?;

        // the dart executables cant run without the permissions stored in the archive
        #[cfg(unix)]
        if let Some(mode) = file.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode & 0o777))
                .context("Failed to set file permissions while extracting")?;
        }
        pb.inc(1);
    }
    pb.finish();
    Ok(())
}

/// Generate sdk archive url
fn archive_url(version: &Version, arch: &Arch) -> String {
    format!(
        "https://storage.googleapis.com/dart-archive/channels/{}/release/{}/sdk/dartsdk-{}-{}-release.zip",
        version.channel(),
        version,
        platform_name(),
        arch
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn verifies_checksum() {
        let verify = |sum: &str| super::verify_checksum(b"dart", sum.as_bytes());
        // sha256 of `dart`
        let sum = "b775a2a2139069969e0cc3ed738cfc464b386fba2fc68d8c1a7e8fddf07b34b7";
        assert!(verify(&format!("{sum} *dartsdk-linux-x64-release.zip\n")).is_ok());
        assert!(verify(&sum.to_uppercase()).is_ok());
        assert!(verify(&sum.replace('a', "b")).is_err());
        assert!(verify("").is_err());
        assert!(verify("<html>not a checksum</html>").is_err());
        assert!(super::verify_checksum(b"tard", sum.as_bytes()).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn extract_keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        use zip::write::{FileOptions, ZipWriter};

        let file = tempfile::tempfile().unwrap();
        let mut zip = ZipWriter::new(&file);
        for (name, mode) in [("dart-sdk/bin/dart", 0o755), ("dart-sdk/LICENSE", 0o644)] {
            zip.start_file(name, FileOptions::default().unix_permissions(mode))
                .unwrap();
        }
        zip.finish().unwrap();
        drop(zip);

        let dir = tempfile::tempdir().unwrap();
        super::extract(&file, dir.path()).unwrap();
        let mode = |p: &str| dir.path().join(p).metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode("dart-sdk/bin/dart"), 0o755);
        assert_eq!(mode("dart-sdk/LICENSE"), 0o644);
    }
}
