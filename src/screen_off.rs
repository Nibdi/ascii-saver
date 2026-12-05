//! The desktop's screen-off time: take it over on install, keep it in step with
//! the screensaver's minutes, and restore the original on uninstall. COSMIC uses
//! its settings file; GNOME uses gsettings (idle-delay). Also warns when GNOME
//! would suspend before the screensaver ends.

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
    home().join(".local/share/asciiglow/screen_off_time.orig")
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
/// A screen-off the user set to "never" after install is left alone.
pub fn sync(file: &Path, orig: &Path, ms: u64) -> io::Result<bool> {
    if !orig.exists() {
        return Ok(false);
    }
    match read(file)?.as_deref().map(parse) {
        None | Some(Some(None)) => return Ok(false),
        _ => {}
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

// ---- GNOME (gsettings) ----

/// Which desktop's screen-off setting we manage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Backend {
    Cosmic,
    Gnome,
    /// Neither: nothing of ours to set.
    Other,
}

/// COSMIC if its file exists (no desktop check), else GNOME in GNOME mode, else neither.
pub fn backend() -> Backend {
    if cosmic_file().exists() {
        Backend::Cosmic
    } else if matches!(crate::wl::desktop_mode(), Ok(crate::wl::Mode::Gnome)) {
        Backend::Gnome
    } else {
        Backend::Other
    }
}

/// Where GNOME's original idle-delay (seconds) is kept until uninstall.
pub fn gnome_orig_file() -> PathBuf {
    home().join(".local/share/asciiglow/gnome-idle-delay.orig")
}

/// `uint32 300` -> Some(300). Anything else -> None.
pub fn parse_idle_delay(out: &str) -> Option<u64> {
    out.trim().strip_prefix("uint32")?.trim().parse().ok()
}

/// Read a gsettings value; the error is a readable reason.
fn gsettings_get(schema: &str, key: &str) -> Result<String, String> {
    let out = std::process::Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .map_err(|e| format!("gsettings could not run: {e}"))?;
    if !out.status.success() {
        return Err(format!("gsettings get {key} failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn gsettings_set_idle_delay(secs: u64) -> Result<(), String> {
    let out = std::process::Command::new("gsettings")
        .args(["set", IDLE_SCHEMA, IDLE_KEY, &secs.to_string()])
        .output()
        .map_err(|e| format!("gsettings could not run: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("gsettings set failed: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

const IDLE_SCHEMA: &str = "org.gnome.desktop.session";
const IDLE_KEY: &str = "idle-delay";
const POWER_SCHEMA: &str = "org.gnome.settings-daemon.plugins.power";

fn gnome_get_idle() -> Result<String, String> {
    gsettings_get(IDLE_SCHEMA, IDLE_KEY)
}

fn secs_up(ms: u64) -> u64 {
    ms.div_ceil(1000)
}

/// GNOME take over with gsettings behind `get` / `set` (tests pass fakes).
fn gnome_take_over_with(
    orig: &Path,
    ms: u64,
    get: &dyn Fn() -> Result<String, String>,
    set: &dyn Fn(u64) -> Result<(), String>,
) -> io::Result<Outcome> {
    let text = match get() {
        Ok(t) => t,
        Err(e) => return Ok(Outcome::Unchanged(format!("GNOME screen-off could not be read ({e}); left as it is."))),
    };
    let from = match parse_idle_delay(&text) {
        Some(0) => return Ok(Outcome::Unchanged("GNOME screen-off is set to never; left as it is.".into())),
        Some(v) => v,
        None => return Ok(Outcome::Unchanged(format!("GNOME screen-off has an unknown value ({}); not changed.", text.trim()))),
    };
    let to = secs_up(ms);
    let created = !orig.exists();
    if created {
        if let Some(dir) = orig.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(orig, from.to_string())?;
    }
    if from == to {
        return Ok(Outcome::Unchanged(format!("GNOME screen-off is already {}.", minutes(ms))));
    }
    if let Err(e) = set(to) {
        if created {
            let _ = std::fs::remove_file(orig);
        }
        return Ok(Outcome::Unchanged(format!("GNOME screen-off could not be changed ({e}); left as it is.")));
    }
    Ok(Outcome::Changed { from_ms: from * 1000, to_ms: to * 1000 })
}

/// GNOME restore with gsettings behind `get` / `set`.
fn gnome_restore_with(
    orig: &Path,
    get: &dyn Fn() -> Result<String, String>,
    set: &dyn Fn(u64) -> Result<(), String>,
) -> io::Result<Outcome> {
    let Some(text) = read(orig)? else {
        return Ok(Outcome::Unchanged("No saved GNOME screen-off value; screen-off left as it is.".into()));
    };
    let Ok(to) = text.trim().parse::<u64>() else {
        return Ok(Outcome::Unchanged(format!("Saved GNOME screen-off value is unreadable ({}); left as it is.", text.trim())));
    };
    let from = get().ok().and_then(|t| parse_idle_delay(&t)).unwrap_or(0);
    if let Err(e) = set(to) {
        return Ok(Outcome::Unchanged(format!("GNOME screen-off could not be restored ({e}); left as it is.")));
    }
    std::fs::remove_file(orig)?;
    Ok(Outcome::Changed { from_ms: from * 1000, to_ms: to * 1000 })
}

/// GNOME sync with gsettings behind `get` / `set`. Returns whether it wrote.
/// A screen-off the user set to "never" (0) after install, or one that cannot
/// be read, is left alone.
fn gnome_sync_with(
    orig: &Path,
    ms: u64,
    get: &dyn Fn() -> Result<String, String>,
    set: &dyn Fn(u64) -> Result<(), String>,
) -> io::Result<bool> {
    if !orig.exists() {
        return Ok(false);
    }
    match get().ok().and_then(|t| parse_idle_delay(&t)) {
        None | Some(0) => return Ok(false),
        Some(_) => {}
    }
    set(secs_up(ms)).map_err(io::Error::other)?;
    Ok(true)
}

pub fn gnome_take_over(ms: u64) -> io::Result<Outcome> {
    gnome_take_over_with(&gnome_orig_file(), ms, &gnome_get_idle, &gsettings_set_idle_delay)
}

pub fn gnome_restore() -> io::Result<Outcome> {
    gnome_restore_with(&gnome_orig_file(), &gnome_get_idle, &gsettings_set_idle_delay)
}

pub fn gnome_sync(ms: u64) -> io::Result<bool> {
    gnome_sync_with(&gnome_orig_file(), ms, &gnome_get_idle, &gsettings_set_idle_delay)
}

/// True when GNOME's idle-delay is ours to keep in step (taken over, not yet restored).
pub fn gnome_taken_over() -> bool {
    gnome_orig_file().exists()
}

/// The last word of a gsettings number: `900` or `uint32 900`.
fn parse_secs(out: &str) -> Option<u64> {
    out.split_whitespace().last()?.parse().ok()
}

/// Warn when GNOME would suspend before the screensaver ends. `ac` and `battery` are
/// the raw sleep-inactive type text (`'suspend'`, `'nothing'`) and timeout in seconds.
/// The battery setting only matters on a machine that has a battery.
pub fn suspend_warning(ac: (&str, u64), battery: (&str, u64), has_battery: bool, screen_off_ms: u64) -> Option<String> {
    let early = |(kind, secs): (&str, u64)| kind.trim() != "'nothing'" && secs > 0 && secs * 1000 < screen_off_ms;
    let (secs, power) = if early(ac) {
        (ac.1, "mains power")
    } else if has_battery && early(battery) {
        (battery.1, "battery")
    } else {
        return None;
    };
    Some(format!(
        "GNOME suspends after {} min idle (on {power}), before the screensaver ends. \
         Raise it in Settings > Power, or set a shorter screensaver run time.",
        secs.div_ceil(60)
    ))
}

/// Read GNOME's suspend settings and warn if needed. None when fine or unreadable.
pub fn gnome_suspend_warning(screen_off_ms: u64) -> Option<String> {
    let power = |kind: &str, timeout: &str| -> Option<(String, u64)> {
        Some((gsettings_get(POWER_SCHEMA, kind).ok()?, parse_secs(&gsettings_get(POWER_SCHEMA, timeout).ok()?)?))
    };
    let ac = power("sleep-inactive-ac-type", "sleep-inactive-ac-timeout")?;
    let bat = power("sleep-inactive-battery-type", "sleep-inactive-battery-timeout")?;
    suspend_warning((&ac.0, ac.1), (&bat.0, bat.1), has_battery(Path::new("/sys/class/power_supply")), screen_off_ms)
}

/// True when the machine runs on a battery (a laptop), not counting the
/// batteries of mice and other devices (scope "Device").
fn has_battery(power_supply: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(power_supply) else { return false };
    rd.flatten().any(|e| {
        let read = |f: &str| std::fs::read_to_string(e.path().join(f)).unwrap_or_default();
        read("type").trim() == "Battery" && read("scope").trim() != "Device"
    })
}

/// One line for GNOME's install or uninstall output.
pub fn describe_gnome(o: &Outcome) -> String {
    match o {
        Outcome::Changed { from_ms, to_ms } => {
            format!("GNOME screen-off changed from {} to {}.", minutes(*from_ms), minutes(*to_ms))
        }
        Outcome::Unchanged(why) => why.clone(),
    }
}

/// `describe` for whichever desktop the outcome came from.
pub fn describe_for(b: Backend, o: &Outcome) -> String {
    if b == Backend::Gnome { describe_gnome(o) } else { describe(o) }
}

/// Install: take over the screen-off time of the desktop we are on.
pub fn install(ms: u64) -> io::Result<(Backend, Outcome)> {
    let b = backend();
    let o = if b == Backend::Gnome { gnome_take_over(ms)? } else { take_over(&cosmic_file(), &orig_file(), ms)? };
    Ok((b, o))
}

/// Uninstall: put back whatever we took over (a saved GNOME value needs no desktop check).
pub fn uninstall() -> io::Result<(Backend, Outcome)> {
    if !cosmic_file().exists() && gnome_taken_over() {
        return Ok((Backend::Gnome, gnome_restore()?));
    }
    Ok((Backend::Cosmic, restore(&cosmic_file(), &orig_file())?))
}

/// Set once the first-run take-over has been done (by `--install-screen-off` or
/// the watcher). Uninstall leaves it, so a user who restored is not taken over again.
pub fn setup_marker() -> PathBuf {
    home().join(".local/share/asciiglow/screen-off-setup-done")
}

pub fn write_marker(marker: &Path) -> io::Result<()> {
    if let Some(dir) = marker.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(marker, "")
}

/// Run `take` unless `marker` exists. The marker is written only when `take`
/// succeeded (any outcome), so a failure is retried at the next start.
pub fn setup_once(
    marker: &Path,
    take: impl FnOnce() -> io::Result<(Backend, Outcome)>,
) -> Option<io::Result<(Backend, Outcome)>> {
    if marker.exists() {
        return None;
    }
    let r = take();
    if r.is_ok()
        && let Err(e) = write_marker(marker)
    {
        eprintln!("screen-off: cannot write {}: {e}", marker.display());
    }
    Some(r)
}

/// True when we hold a saved original for COSMIC or GNOME (taken over, not restored).
#[allow(dead_code)] // used by the settings screen in a later task
pub fn taken_over() -> bool {
    orig_file().exists() || gnome_taken_over()
}

/// The notification shown after the watcher changed screen-off on first run.
pub fn notify_text(to_ms: u64) -> String {
    format!(
        "ASCII Glow set screen-off to {} so it does not cut the screensaver short. Change it in ASCII Glow Settings.",
        minutes(to_ms)
    )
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
    fn sync_leaves_never_alone() {
        let (_d, f, o) = setup("Some(300000)");
        take_over(&f, &o, 2_100_000).unwrap();
        fs::write(&f, "None").unwrap();
        assert!(!sync(&f, &o, 2_400_000).unwrap());
        assert_eq!(fs::read_to_string(&f).unwrap(), "None");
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

    // ---- GNOME ----

    use std::cell::RefCell;

    fn gsetup() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let o = d.path().join("share/gnome.orig");
        (d, o)
    }

    #[test]
    fn idle_delay_parse() {
        assert_eq!(parse_idle_delay("uint32 300\n"), Some(300));
        assert_eq!(parse_idle_delay("uint32 0"), Some(0));
        assert_eq!(parse_idle_delay("garbage"), None);
        assert_eq!(parse_idle_delay("uint32 x"), None);
        assert_eq!(parse_idle_delay(""), None);
    }

    #[test]
    fn gnome_take_over_saves_and_sets() {
        let (_d, o) = gsetup();
        let set_to = RefCell::new(None);
        let out = gnome_take_over_with(&o, 35 * 60_000 + 1, &|| Ok("uint32 300".into()), &|s| {
            *set_to.borrow_mut() = Some(s);
            Ok(())
        })
        .unwrap();
        assert_eq!(*set_to.borrow(), Some(2101)); // rounded up
        assert_eq!(out, Outcome::Changed { from_ms: 300_000, to_ms: 2_101_000 });
        assert_eq!(fs::read_to_string(&o).unwrap(), "300");
        assert!(describe_gnome(&out).starts_with("GNOME screen-off changed from 5 min"));
    }

    #[test]
    fn gnome_second_take_over_keeps_original() {
        let (_d, o) = gsetup();
        gnome_take_over_with(&o, 2_100_000, &|| Ok("uint32 300".into()), &|_| Ok(())).unwrap();
        gnome_take_over_with(&o, 2_400_000, &|| Ok("uint32 2100".into()), &|_| Ok(())).unwrap();
        assert_eq!(fs::read_to_string(&o).unwrap(), "300");
    }

    #[test]
    fn gnome_never_unknown_and_failure_left_alone() {
        let (_d, o) = gsetup();
        let set = |_| -> Result<(), String> { panic!("must not set") };
        for got in [Ok("uint32 0".to_string()), Ok("weird".into()), Err("no gsettings".into())] {
            let out = gnome_take_over_with(&o, 2_100_000, &|| got.clone(), &set).unwrap();
            assert!(matches!(out, Outcome::Unchanged(_)));
            assert!(describe_gnome(&out).contains("GNOME"));
            assert!(!o.exists());
        }
    }

    #[test]
    fn gnome_set_failure_forgets_new_original() {
        let (_d, o) = gsetup();
        let out = gnome_take_over_with(&o, 2_100_000, &|| Ok("uint32 300".into()), &|_| Err("boom".into())).unwrap();
        assert!(matches!(out, Outcome::Unchanged(_)));
        assert!(!o.exists());
    }

    #[test]
    fn gnome_same_value_unchanged() {
        let (_d, o) = gsetup();
        let out = gnome_take_over_with(&o, 2_100_000, &|| Ok("uint32 2100".into()), &|_| panic!("no set")).unwrap();
        assert_eq!(describe_gnome(&out), "GNOME screen-off is already 35 min.");
    }

    #[test]
    fn gnome_restore_puts_back() {
        let (_d, o) = gsetup();
        gnome_take_over_with(&o, 2_100_000, &|| Ok("uint32 300".into()), &|_| Ok(())).unwrap();
        let set_to = RefCell::new(None);
        let out = gnome_restore_with(&o, &|| Ok("uint32 2100".into()), &|s| {
            *set_to.borrow_mut() = Some(s);
            Ok(())
        })
        .unwrap();
        assert_eq!(*set_to.borrow(), Some(300));
        assert_eq!(out, Outcome::Changed { from_ms: 2_100_000, to_ms: 300_000 });
        assert!(!o.exists());
    }

    #[test]
    fn gnome_restore_without_orig_or_on_failure_unchanged() {
        let (_d, o) = gsetup();
        assert!(matches!(gnome_restore_with(&o, &|| Ok("uint32 1".into()), &|_| Ok(())).unwrap(), Outcome::Unchanged(_)));
        fs::create_dir_all(o.parent().unwrap()).unwrap();
        fs::write(&o, "300").unwrap();
        let out = gnome_restore_with(&o, &|| Ok("uint32 1".into()), &|_| Err("boom".into())).unwrap();
        assert!(matches!(out, Outcome::Unchanged(_)));
        assert!(o.exists(), "kept so a later restore can retry");
    }

    #[test]
    fn gnome_sync_only_when_taken_over() {
        let (_d, o) = gsetup();
        let set_to = RefCell::new(None);
        let set = |s| {
            *set_to.borrow_mut() = Some(s);
            Ok(())
        };
        let get = || Ok("uint32 2100".to_string());
        assert!(!gnome_sync_with(&o, 2_400_000, &get, &set).unwrap());
        assert_eq!(*set_to.borrow(), None);
        gnome_take_over_with(&o, 2_100_000, &|| Ok("uint32 300".into()), &|_| Ok(())).unwrap();
        assert!(gnome_sync_with(&o, 2_400_000, &get, &set).unwrap());
        assert_eq!(*set_to.borrow(), Some(2400));
    }

    #[test]
    fn gnome_sync_leaves_never_and_unreadable_alone() {
        let (_d, o) = gsetup();
        gnome_take_over_with(&o, 2_100_000, &|| Ok("uint32 300".into()), &|_| Ok(())).unwrap();
        let set = |_| -> Result<(), String> { panic!("must not write") };
        assert!(!gnome_sync_with(&o, 2_400_000, &|| Ok("uint32 0".into()), &set).unwrap());
        assert!(!gnome_sync_with(&o, 2_400_000, &|| Err("no gsettings".into()), &set).unwrap());
    }

    #[test]
    fn suspend_warning_cases() {
        let off = 35 * 60_000;
        let w = suspend_warning(("'suspend'", 900), ("'nothing'", 0), true, off).unwrap();
        assert!(w.contains("15 min") && w.contains("mains power"), "{w}");
        assert_eq!(
            w,
            "GNOME suspends after 15 min idle (on mains power), before the screensaver ends. Raise it in Settings > Power, or set a shorter screensaver run time."
        );
        assert_eq!(suspend_warning(("'nothing'", 900), ("'nothing'", 900), true, off), None);
        assert_eq!(suspend_warning(("'suspend'", 0), ("'suspend'", 0), true, off), None);
        assert_eq!(suspend_warning(("'suspend'", 3600), ("'suspend'", 3600), true, off), None);
        let b = suspend_warning(("'nothing'", 900), ("'suspend'", 600), true, off).unwrap();
        assert!(b.contains("10 min") && b.contains("battery"), "{b}");
        // A desktop PC: the battery setting never applies.
        assert_eq!(suspend_warning(("'nothing'", 900), ("'suspend'", 600), false, off), None);
    }

    #[test]
    fn battery_detection() {
        let d = tempfile::tempdir().unwrap();
        let add = |name: &str, kind: &str, scope: Option<&str>| {
            let p = d.path().join(name);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("type"), format!("{kind}\n")).unwrap();
            if let Some(s) = scope {
                std::fs::write(p.join("scope"), format!("{s}\n")).unwrap();
            }
        };
        assert!(!has_battery(&d.path().join("missing")));
        add("AC", "Mains", None);
        add("hidpp_battery_0", "Battery", Some("Device"));
        assert!(!has_battery(d.path()), "mains and a mouse battery are not a laptop battery");
        add("BAT0", "Battery", Some("System"));
        assert!(has_battery(d.path()));
    }

    #[test]
    fn parse_secs_forms() {
        assert_eq!(parse_secs("900"), Some(900));
        assert_eq!(parse_secs("uint32 900"), Some(900));
        assert_eq!(parse_secs("x"), None);
    }

    // ---- first-run take-over ----

    #[test]
    fn setup_once_runs_once_and_writes_marker() {
        let d = tempfile::tempdir().unwrap();
        let m = d.path().join("share/asciiglow/screen-off-setup-done");
        let r = setup_once(&m, || Ok((Backend::Cosmic, Outcome::Changed { from_ms: 300_000, to_ms: 2_100_000 })));
        assert!(matches!(r, Some(Ok((_, Outcome::Changed { .. })))));
        assert!(m.exists());
        let mut called = false;
        assert!(setup_once(&m, || {
            called = true;
            Ok((Backend::Cosmic, Outcome::Unchanged(String::new())))
        })
        .is_none());
        assert!(!called);
    }

    #[test]
    fn setup_once_marks_unchanged_outcomes() {
        let d = tempfile::tempdir().unwrap();
        let m = d.path().join("done");
        let r = setup_once(&m, || Ok((Backend::Cosmic, Outcome::Unchanged(not_cosmic_note(2_100_000)))));
        assert!(matches!(r, Some(Ok((_, Outcome::Unchanged(_))))));
        assert!(m.exists());
    }

    #[test]
    fn setup_once_error_leaves_no_marker() {
        let d = tempfile::tempdir().unwrap();
        let m = d.path().join("done");
        let r = setup_once(&m, || Err(io::Error::other("gsettings failed")));
        assert!(matches!(r, Some(Err(_))));
        assert!(!m.exists());
    }

    #[test]
    fn restore_keeps_marker() {
        let (d, f, o) = setup("300000\n");
        let m = d.path().join("done");
        write_marker(&m).unwrap();
        take_over(&f, &o, 2_100_000).unwrap();
        restore(&f, &o).unwrap();
        assert!(m.exists());
        assert!(setup_once(&m, || unreachable!()).is_none());
    }

    #[test]
    fn notify_text_exact() {
        assert_eq!(
            notify_text(2_100_000),
            "ASCII Glow set screen-off to 35 min so it does not cut the screensaver short. Change it in ASCII Glow Settings."
        );
    }
}
