//! Windows display-off: keep the power plan's "turn off display" time in
//! step with the screensaver, but only while it still holds the value the
//! installer (or a previous Save) set.

use serde::{Deserialize, Serialize};

/// install-state.json, written by install.ps1 and read by uninstall.ps1.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct State {
    pub version: u32,
    /// Power scheme GUID whose display-off time was changed.
    pub scheme: String,
    pub prev: Prev,
    pub ours: Ours,
}

/// Values from before the install, restored on uninstall.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Prev {
    pub scrnsave: String,
    pub active: String,
    pub timeout: String,
    pub display_off_ac: u32,
    /// ScreenSaverIsSecure (lock on close); "" = not set. Kept through Save.
    #[serde(default)]
    pub secure: String,
}

/// Values the installer (or the last Save) set.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Ours {
    pub scrnsave: String,
    pub timeout: String,
    /// None when display-off was left as it was at install: not ours to sync.
    pub display_off_ac: Option<u32>,
    #[serde(default)]
    pub secure: String,
}

/// install-state.json text; Windows PowerShell may start it with a BOM.
pub fn parse_state(text: &str) -> Option<State> {
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

#[derive(Debug, PartialEq)]
pub enum Sync {
    /// Set display-off to this many seconds.
    Write(u32),
    /// Someone changed display-off since we set it: leave it.
    LeaveChanged,
    /// Not installed with install.ps1: nothing of ours to keep in step.
    NotInstalled,
}

/// AC display-off seconds from `powercfg /query <scheme> SUB_VIDEO VIDEOIDLE`.
/// Labels are translated, so without the English label the AC value is the
/// second to last hex value (AC comes before DC).
pub fn parse_ac_index(powercfg_query: &str) -> Option<u32> {
    let hex = |line: &str| {
        let v = line.trim().rsplit(' ').next()?;
        u32::from_str_radix(v.strip_prefix("0x")?, 16).ok()
    };
    if let Some(line) = powercfg_query.lines().find(|l| l.contains("Current AC Power Setting Index")) {
        return hex(line);
    }
    let values: Vec<u32> = powercfg_query.lines().filter_map(hex).collect();
    (values.len() >= 2).then(|| values[values.len() - 2])
}

/// The data of value `name` in `reg query` output.
pub fn parse_reg_value(reg_query: &str, name: &str) -> Option<String> {
    reg_query.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(name)?;
        let rest = rest.trim_start().strip_prefix("REG_")?;
        let (_kind, data) = rest.split_once(char::is_whitespace)?;
        Some(data.trim().to_string())
    })
}

/// The first power scheme GUID in `powercfg /getactivescheme` output.
pub fn parse_scheme_guid(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'))
        .find(|w| w.len() == 36 && w.split('-').map(str::len).eq([8, 4, 4, 4, 12]))
        .map(str::to_ascii_lowercase)
}

/// `active_scheme`: the power plan in use now. A different plan than the one
/// install changed is the user's choice: left alone.
pub fn decide_sync(state: Option<&State>, active_scheme: &str, current_ac: u32, target_secs: u32) -> Sync {
    match state {
        None => Sync::NotInstalled,
        Some(s) if s.ours.display_off_ac.is_none() => Sync::NotInstalled,
        Some(s) if !s.scheme.eq_ignore_ascii_case(active_scheme) => Sync::LeaveChanged,
        Some(s) if s.ours.display_off_ac != Some(current_ac) => Sync::LeaveChanged,
        Some(_) => Sync::Write(target_secs),
    }
}

/// Save on Windows: set display-off to wait + "Blank after" if it is still
/// ours. Returns the note for the settings window.
#[cfg(windows)]
pub fn sync_on_save(cfg: &crate::config::Config) -> String {
    let path = crate::config::cache_dir().join("install-state.json");
    let Some(mut state) = std::fs::read_to_string(&path).ok().and_then(|t| parse_state(&t)) else {
        return "Saved.".into();
    };
    match try_sync(cfg, &mut state) {
        Ok(None) => "Saved. Display-off (or the power plan) was changed outside ASCII Saver, left as it is.".into(),
        Ok(Some(secs)) => match serde_json::to_string_pretty(&state).map_err(|e| e.to_string()).and_then(|t| std::fs::write(&path, t).map_err(|e| e.to_string())) {
            Ok(()) => format!("Saved. Display-off set to {} min.", secs / 60),
            Err(e) => format!("Saved. Display-off set to {} min, but {} could not be updated: {e}", secs / 60, path.display()),
        },
        Err(e) => format!("Saved, but display-off could not be updated: {e}"),
    }
}

/// Some(seconds) when written, None when left alone.
#[cfg(windows)]
fn try_sync(cfg: &crate::config::Config, state: &mut State) -> Result<Option<u32>, String> {
    let reg = run("reg", &["query", r"HKCU\Control Panel\Desktop", "/v", "ScreenSaveTimeOut"])?;
    let wait: u32 = parse_reg_value(&reg, "ScreenSaveTimeOut")
        .and_then(|v| v.parse().ok())
        .ok_or("no screensaver wait time in the registry")?;
    let target = wait + (cfg.saver_minutes * 60.0).round() as u32;
    let active = parse_scheme_guid(&run("powercfg", &["/getactivescheme"])?).ok_or("could not find the active power plan")?;
    // Only query the saved plan while it is the one in use (it may be deleted).
    let current = if state.scheme.eq_ignore_ascii_case(&active) {
        let query = run("powercfg", &["/query", &state.scheme, "SUB_VIDEO", "VIDEOIDLE"])?;
        parse_ac_index(&query).ok_or("could not read the display-off time")?
    } else {
        0
    };
    match decide_sync(Some(state), &active, current, target) {
        Sync::Write(secs) => {
            run("powercfg", &["/setacvalueindex", &state.scheme, "SUB_VIDEO", "VIDEOIDLE", &secs.to_string()])?;
            // Re-apply the active scheme so a change to it takes effect now.
            run("powercfg", &["/setactive", "SCHEME_CURRENT"])?;
            state.ours.display_off_ac = Some(secs);
            Ok(Some(secs))
        }
        _ => Ok(None),
    }
}

/// Run a console tool without flashing a console window; its stdout.
#[cfg(windows)]
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("{program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {} failed: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

    const QUERY: &str = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)
  Subgroup GUID: 7516b95f-f776-4464-8c53-06167f40cc99  (Display)
    Power Setting GUID: 3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e  (Turn off display after)
      Minimum Possible Setting: 0x00000000
      Maximum Possible Setting: 0xffffffff
      Possible Settings increment: 0x00000001
      Possible Settings units: Seconds
    Current AC Power Setting Index: 0x00000834
    Current DC Power Setting Index: 0x00000258
";

    fn state(ours_ac: u32) -> State {
        State {
            version: 1,
            scheme: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
            prev: Prev { scrnsave: String::new(), active: "1".into(), timeout: "600".into(), display_off_ac: 600, secure: String::new() },
            ours: Ours { scrnsave: r"C:\x\ascii-saver.scr".into(), timeout: "300".into(), display_off_ac: Some(ours_ac), secure: String::new() },
        }
    }

    #[test]
    fn parses_powercfg_ac() {
        assert_eq!(parse_ac_index(QUERY), Some(0x834));
    }

    #[test]
    fn parses_powercfg_ac_in_another_language() {
        // Labels are translated; the AC line is the second to last value.
        let sv = QUERY
            .replace("Current AC Power Setting Index", "Aktuellt index for natstrom")
            .replace("Current DC Power Setting Index", "Aktuellt index for batteri");
        assert_eq!(parse_ac_index(&sv), Some(0x834));
        assert_eq!(parse_ac_index("nothing here"), None);
    }

    #[test]
    fn parses_reg_sz() {
        let out = "\r\nHKEY_CURRENT_USER\\Control Panel\\Desktop\r\n    ScreenSaveTimeOut    REG_SZ    300\r\n\r\n";
        assert_eq!(parse_reg_value(out, "ScreenSaveTimeOut").as_deref(), Some("300"));
        assert_eq!(parse_reg_value(out, "SCRNSAVE.EXE"), None);
        let path = "    SCRNSAVE.EXE    REG_SZ    C:\\Program Files\\x y\\a.scr\r\n";
        assert_eq!(parse_reg_value(path, "SCRNSAVE.EXE").as_deref(), Some("C:\\Program Files\\x y\\a.scr"));
    }

    #[test]
    fn no_state_not_installed() {
        assert_eq!(decide_sync(None, G, 2100, 3900), Sync::NotInstalled);
    }

    #[test]
    fn changed_by_user_left_alone() {
        assert_eq!(decide_sync(Some(&state(2100)), G, 900, 3900), Sync::LeaveChanged);
    }

    #[test]
    fn ours_gets_written() {
        assert_eq!(decide_sync(Some(&state(2100)), G, 2100, 3900), Sync::Write(3900));
    }

    #[test]
    fn state_round_trips_as_json() {
        let json = r#"{"version":1,"scheme":"g","prev":{"scrnsave":"","active":"1","timeout":"600","display_off_ac":600},"ours":{"scrnsave":"C:\\a.scr","timeout":"300","display_off_ac":2100}}"#;
        let s: State = serde_json::from_str(json).unwrap();
        assert_eq!(s.ours.display_off_ac, Some(2100));
        let back: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn display_off_left_at_install_is_not_synced() {
        let mut s = state(2100);
        s.ours.display_off_ac = None;
        assert_eq!(decide_sync(Some(&s), G, 2100, 3900), Sync::NotInstalled);
    }

    #[test]
    fn state_with_bom_and_null_display_off_parses() {
        let json = "\u{feff}{\"version\":1,\"scheme\":\"g\",\"prev\":{\"scrnsave\":\"\",\"active\":\"\",\"timeout\":\"\",\"display_off_ac\":600},\"ours\":{\"scrnsave\":\"a\",\"timeout\":\"300\",\"display_off_ac\":null}}";
        let s = parse_state(json).expect("parses");
        assert_eq!(s.ours.display_off_ac, None);
        assert!(parse_state("not json").is_none());
    }

    #[test]
    fn other_active_plan_is_left_alone() {
        let other = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
        assert_eq!(decide_sync(Some(&state(2100)), other, 2100, 3900), Sync::LeaveChanged);
        assert_eq!(decide_sync(Some(&state(2100)), &G.to_uppercase(), 2100, 3900), Sync::Write(3900));
    }

    #[test]
    fn parses_active_scheme_guid() {
        let out = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\r\n";
        assert_eq!(parse_scheme_guid(out).as_deref(), Some(G));
        assert_eq!(parse_scheme_guid("Energischema-GUID: (none)"), None);
    }

    #[test]
    fn lock_choice_survives_a_save() {
        let json = r#"{"version":1,"scheme":"g","prev":{"scrnsave":"","active":"1","timeout":"","display_off_ac":300,"secure":"0"},"ours":{"scrnsave":"a","timeout":"180","display_off_ac":1980,"secure":"1"}}"#;
        let s = parse_state(json).unwrap();
        let back = serde_json::to_string(&s).unwrap();
        assert!(back.contains(r#""secure":"0""#) && back.contains(r#""secure":"1""#), "{back}");
        // Files written before the lock prompt existed still parse.
        let old = r#"{"version":1,"scheme":"g","prev":{"scrnsave":"","active":"1","timeout":"","display_off_ac":300},"ours":{"scrnsave":"a","timeout":"180","display_off_ac":1980}}"#;
        assert_eq!(parse_state(old).unwrap().ours.secure, "");
    }
}
