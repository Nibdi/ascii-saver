//! The Windows log file: every start appends to it, so a crash log survives
//! the next start (settings, the dialog's small preview). It starts over once
//! it grows past a cap.

use std::fs::{File, OpenOptions};
use std::path::Path;

/// Open `path` for appending; empty it first when it is over `cap` bytes.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn open_log(path: &Path, cap: u64) -> std::io::Result<File> {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > cap) {
        return File::create(path);
    }
    OpenOptions::new().create(true).append(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn appends_across_opens() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.log");
        writeln!(open_log(&p, 1000).unwrap(), "first").unwrap();
        writeln!(open_log(&p, 1000).unwrap(), "second").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "first\nsecond\n");
    }

    #[test]
    fn starts_over_past_the_cap() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.log");
        std::fs::write(&p, "x".repeat(50)).unwrap();
        writeln!(open_log(&p, 40).unwrap(), "new").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "new\n");
    }
}
