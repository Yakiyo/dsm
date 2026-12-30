/// This code is taken from Schniz/fnm. View: https://github.com/Schniz/fnm/blob/master/src/fs.rs
/// All credits go to the contributors of that file
use std::path::Path;

#[cfg(unix)]
pub fn symlink_dir<P: AsRef<Path>, U: AsRef<Path>>(from: P, to: U) -> std::io::Result<()> {
    std::os::unix::fs::symlink(from, to)?;
    Ok(())
}

#[cfg(windows)]
pub fn symlink_dir<P: AsRef<Path>, U: AsRef<Path>>(from: P, to: U) -> std::io::Result<()> {
    junction::create(from, to)?;
    Ok(())
}

/// Remove a link created by [`symlink_dir`], without ever touching what it points to.
///
/// Returns `false` if nothing exists at `path`. Links with a missing target are removed too.
/// A real directory is only removed when it is empty, anything else is left alone and is an error.
pub fn remove_link<P: AsRef<Path>>(path: P) -> std::io::Result<bool> {
    use std::io::{Error, ErrorKind};

    let path = path.as_ref();
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };

    if meta.is_symlink() {
        // on windows, directory links are removed like (empty) directories
        #[cfg(windows)]
        std::fs::remove_dir(path)?;
        #[cfg(not(windows))]
        std::fs::remove_file(path)?;
    } else if meta.is_dir() && std::fs::read_dir(path)?.next().is_none() {
        std::fs::remove_dir(path)?;
    } else {
        return Err(Error::other(format!(
            "{} is not a link created by dsm, refusing to delete it",
            path.display()
        )));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn remove_link_keeps_target() {
        let dir = tempfile::tempdir().unwrap();
        let (target, link) = (dir.path().join("target"), dir.path().join("link"));
        fs::create_dir(&target).unwrap();
        fs::write(target.join("file"), "x").unwrap();
        symlink_dir(&target, &link).unwrap();

        assert!(remove_link(&link).unwrap());
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(target.join("file").exists());
    }

    #[test]
    fn remove_link_with_missing_target() {
        let dir = tempfile::tempdir().unwrap();
        let (target, link) = (dir.path().join("target"), dir.path().join("link"));
        fs::create_dir(&target).unwrap();
        symlink_dir(&target, &link).unwrap();
        fs::remove_dir(&target).unwrap();

        assert!(remove_link(&link).unwrap());
        assert!(fs::symlink_metadata(&link).is_err());
    }

    #[test]
    fn remove_link_refuses_real_contents() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        fs::write(&file, "x").unwrap();

        assert!(remove_link(dir.path()).is_err());
        assert!(remove_link(&file).is_err());
        assert!(file.exists());
    }

    #[test]
    fn remove_link_empty_or_missing_dir() {
        let dir = tempfile::tempdir().unwrap();
        let empty = dir.path().join("empty");
        fs::create_dir(&empty).unwrap();

        assert!(remove_link(&empty).unwrap());
        assert!(!remove_link(&empty).unwrap());
    }
}
