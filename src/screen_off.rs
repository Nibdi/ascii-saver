//! COSMIC's screen-off time: take it over on install, keep it in step with the
//! screensaver's minutes, and restore the original on uninstall.

use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Changed { from_ms: u64, to_ms: u64 },
    Unchanged(String),
}

/// COSMIC's screen-off setting file.
pub fn cosmic_file() -> PathBuf {
    home().join(".config/cosmic/com.system76.CosmicIdle/v1/screen_off_time")
}

/// Where the original value is kept until uninstall.
pub fn orig_file() -> PathBuf {
    home().join(".local/share/ascii-saver/screen_off_time.orig")
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// `Some(300000)` -> Some(Some(300000)), `None` -> Some(None), anything else -> None.
pub fn parse(text: &str) -> Option<Option<u64>> {
    let t = text.trim();
    if t == "None" {
        return Some(None);
    }
    t.strip_prefix("Some(")?.strip_suffix(')')?.trim().parse().ok().map(Some)
}

fn read(file: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(file) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn write_ms(file: &Path, ms: u64) -> io::Result<()> {
    std::fs::write(file, format!("Some({ms})"))
}

/// Save the original (once) and set screen-off to `ms`.
pub fn take_over(file: &Path, orig: &Path, ms: u64) -> io::Result<Outcome> {
    let Some(text) = read(file)? else {
        return Ok(Outcome::Unchanged(not_cosmic_note(ms)));
    };
    let from_ms = match parse(&text) {
        Some(Some(v)) => v,
        Some(None) => return Ok(Outcome::Unchanged("COSMIC screen-off is set to never; left as it is.".into())),
        None => return Ok(Outcome::Unchanged(format!("COSMIC screen-off has an unknown value ({}); not changed.", text.trim()))),
    };
    if !orig.exists() {
        if let Some(dir) = orig.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(orig, text.trim())?;
    }
    if from_ms == ms {
        return Ok(Outcome::Unchanged(format!("COSMIC screen-off is already {}.", minutes(ms))));
    }
    write_ms(file, ms)?;
    Ok(Outcome::Changed { from_ms, to_ms: ms })
}

/// Put the original back and forget it.
pub fn restore(file: &Path, orig: &Path) -> io::Result<Outcome> {
    let Some(text) = read(orig)? else {
        return Ok(Outcome::Unchanged("No saved COSMIC screen-off value; screen-off left as it is.".into()));
    };
    let from_ms = read(file)?.and_then(|t| parse(&t)).flatten().unwrap_or(0);
    std::fs::write(file, text.trim())?;
    std::fs::remove_file(orig)?;
    match parse(&text) {
        Some(Some(to_ms)) => Ok(Outcome::Changed { from_ms, to_ms }),
        _ => Ok(Outcome::Unchanged(format!("COSMIC screen-off restored to {}.", text.trim()))),
    }
}

/// After install, keep screen-off in step with new minutes. Returns whether it wrote.
pub fn sync(file: &Path, orig: &Path, ms: u64) -> io::Result<bool> {
    if !orig.exists() || read(file)?.is_none() {
        return Ok(false);
    }
    write_ms(file, ms)?;
    Ok(true)
}

/// For desktops other than COSMIC, where the screen-off time is not ours to set.
pub fn not_cosmic_note(ms: u64) -> String {
    format!(
        "Set your desktop's screen-off (and auto-lock, if any) to at least {} so it does not cut the screensaver short.",
        minutes(ms)
    )
}

fn minutes(ms: u64) -> String {
    let m = ms as f64 / 60_000.0;
    if m.fract() == 0.0 { format!("{m:.0} min") } else { format!("{m:.1} min") }
}

/// One line for the install or uninstall output.
pub fn describe(o: &Outcome) -> String {
    match o {
        Outcome::Changed { from_ms, to_ms } => format!(
            "COSMIC screen-off changed from {} to {}.",
            minutes(*from_ms),
            minutes(*to_ms)
        ),
        Outcome::Unchanged(why) => why.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn setup(text: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("screen_off_time");
        fs::write(&f, text).unwrap();
        let o = d.path().join("share/orig");
        (d, f, o)
    }

    #[test]
    fn parse_forms() {
        assert_eq!(parse("Some(300000)"), Some(Some(300000)));
        assert_eq!(parse(" None\n"), Some(None));
        assert_eq!(parse("junk"), None);
    }

    #[test]
    fn take_over_saves_and_writes() {
        let (_d, f, o) = setup("Some(300000)");
        let out = take_over(&f, &o, 2_100_000).unwrap();
        assert_eq!(out, Outcome::Changed { from_ms: 300_000, to_ms: 2_100_000 });
        assert_eq!(fs::read_to_string(&f).unwrap(), "Some(2100000)");
        assert_eq!(fs::read_to_string(&o).unwrap(), "Some(300000)");
    }

    #[test]
    fn second_take_over_keeps_original() {
        let (_d, f, o) = setup("Some(300000)");
        take_over(&f, &o, 2_100_000).unwrap();
        take_over(&f, &o, 2_400_000).unwrap();
        assert_eq!(fs::read_to_string(&o).unwrap(), "Some(300000)");
        assert_eq!(fs::read_to_string(&f).unwrap(), "Some(2400000)");
    }

    #[test]
    fn never_left_alone() {
        let (_d, f, o) = setup("None");
        assert!(matches!(take_over(&f, &o, 2_100_000).unwrap(), Outcome::Unchanged(_)));
        assert_eq!(fs::read_to_string(&f).unwrap(), "None");
        assert!(!o.exists());
    }

    #[test]
    fn missing_file_unchanged() {
        let d = tempfile::tempdir().unwrap();
        let out = take_over(&d.path().join("nope"), &d.path().join("o"), 35 * 60_000).unwrap();
        let text = describe(&out);
        assert!(!text.contains("COSMIC"), "{text}");
        assert!(text.contains("at least 35 min"), "{text}");
    }

    #[test]
    fn restore_puts_back() {
        let (_d, f, o) = setup("Some(300000)");
        take_over(&f, &o, 2_100_000).unwrap();
        let out = restore(&f, &o).unwrap();
        assert_eq!(out, Outcome::Changed { from_ms: 2_100_000, to_ms: 300_000 });
        assert_eq!(fs::read_to_string(&f).unwrap(), "Some(300000)");
        assert!(!o.exists());
    }

    #[test]
    fn restore_without_orig_unchanged() {
        let (_d, f, o) = setup("Some(300000)");
        assert!(matches!(restore(&f, &o).unwrap(), Outcome::Unchanged(_)));
    }

    #[test]
    fn sync_only_when_taken_over() {
        let (_d, f, o) = setup("Some(300000)");
        assert!(!sync(&f, &o, 2_400_000).unwrap());
        assert_eq!(fs::read_to_string(&f).unwrap(), "Some(300000)");
        take_over(&f, &o, 2_100_000).unwrap();
        assert!(sync(&f, &o, 2_400_000).unwrap());
        assert_eq!(fs::read_to_string(&f).unwrap(), "Some(2400000)");
    }

    #[test]
    fn same_value_is_unchanged() {
        let (_d, f, o) = setup("Some(2100000)");
        let out = take_over(&f, &o, 2_100_000).unwrap();
        assert_eq!(describe(&out), "COSMIC screen-off is already 35 min.");
    }

    #[test]
    fn describe_change() {
        let s = describe(&Outcome::Changed { from_ms: 300_000, to_ms: 2_100_000 });
        assert!(s.contains("from 5 min to 35 min"), "{s}");
    }
}
