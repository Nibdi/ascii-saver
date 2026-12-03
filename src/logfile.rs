//! The Windows log file: every start appends to it, so a crash log survives
//! the next start (settings, the dialog's small preview). It starts over once
//! it grows past a cap.

use std::fs::{File, OpenOptions};
use std::path::Path;

/// "YYYY-MM-DD hh:mm:ss" for the start line.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn stamp(y: u16, mo: u16, d: u16, h: u16, mi: u16, s: u16) -> String {
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// Local time now (Windows).
#[cfg(windows)]
pub fn local_stamp() -> String {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: GetLocalTime fills the struct it is given.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    stamp(t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

static PROCESS_START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// Call first thing in main; later calls keep the first time.
pub fn mark_start() {
    PROCESS_START.get_or_init(std::time::Instant::now);
}

/// Milliseconds since `mark_start`.
pub fn ms_since_start() -> u128 {
    PROCESS_START.get_or_init(std::time::Instant::now).elapsed().as_millis()
}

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

    #[test]
    fn stamp_format() {
        assert_eq!(stamp(2026, 12, 4, 9, 5, 7), "2026-12-04 09:05:07");
    }
}
