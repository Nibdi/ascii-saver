//! The built-in example clip used by the settings preview.

use std::io;
use std::path::{Path, PathBuf};

/// Pexels video 11396868 by Ross Harrison, re-encoded (see assets/CREDITS.md).
pub const EXAMPLE: &[u8] = include_bytes!("../assets/example.mp4");

/// Write the example to `dir/example.mp4` unless an identical-size copy is there.
pub fn ensure_example(dir: &Path) -> io::Result<PathBuf> {
    let path = dir.join("example.mp4");
    let same = std::fs::metadata(&path).map(|m| m.len() as usize == EXAMPLE.len()).unwrap_or(false);
    if !same {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join("example.mp4.tmp");
        std::fs::write(&tmp, EXAMPLE)?;
        std::fs::rename(&tmp, &path)?;
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{Duration, SystemTime};

    #[test]
    fn writes_when_missing() {
        let d = tempfile::tempdir().unwrap();
        let p = ensure_example(&d.path().join("sub")).unwrap();
        assert_eq!(fs::metadata(&p).unwrap().len() as usize, EXAMPLE.len());
    }

    #[test]
    fn rewrites_when_size_differs() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("example.mp4"), "x").unwrap();
        let p = ensure_example(d.path()).unwrap();
        assert_eq!(fs::metadata(&p).unwrap().len() as usize, EXAMPLE.len());
    }

    #[test]
    fn keeps_when_same_size() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("example.mp4");
        fs::write(&f, EXAMPLE).unwrap();
        let old = SystemTime::now() - Duration::from_secs(1000);
        fs::File::options().write(true).open(&f).unwrap().set_modified(old).unwrap();
        ensure_example(d.path()).unwrap();
        assert_eq!(fs::metadata(&f).unwrap().modified().unwrap(), old);
    }
}
