//! D-Bus inhibitors: `busctl --user monitor` (systemd) prints matching bus
//! messages as JSON lines; Inhibit/UnInhibit calls and departed senders are
//! turned into `Inhibitors` updates.

/// One message the watcher cares about.
#[derive(Debug, PartialEq)]
pub enum BusEvent {
    Inhibit { sender: String, app: String },
    UnInhibit { sender: String },
    NameLost { name: String },
}

/// Parse one `busctl --json=short monitor` line.
pub fn parse_line(line: &str) -> Option<BusEvent> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let data = v.get("payload")?.get("data")?.as_array()?;
    let text = |i: usize| data.get(i).and_then(|d| d.as_str()).map(str::to_string);
    let sender = || v.get("sender").and_then(|s| s.as_str()).map(str::to_string);
    match (v.get("type")?.as_str()?, v.get("member")?.as_str()?) {
        ("method_call", "Inhibit") => Some(BusEvent::Inhibit { sender: sender()?, app: text(0).unwrap_or_default() }),
        ("method_call", "UnInhibit") => Some(BusEvent::UnInhibit { sender: sender()? }),
        // [name, old_owner, new_owner]: an empty new owner means the name is gone.
        ("signal", "NameOwnerChanged") if text(2)?.is_empty() => Some(BusEvent::NameLost { name: text(0)? }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("busctl_sample.jsonl");

    #[test]
    fn parses_captured_inhibit_pair() {
        let ev: Vec<BusEvent> = SAMPLE.lines().filter_map(parse_line).collect();
        assert_eq!(
            ev,
            vec![
                BusEvent::Inhibit { sender: ":1.549".into(), app: "test-app".into() },
                BusEvent::NameLost { name: ":1.549".into() },
                BusEvent::UnInhibit { sender: ":1.550".into() },
                BusEvent::NameLost { name: ":1.550".into() },
            ]
        );
    }

    #[test]
    fn ignores_junk() {
        assert_eq!(parse_line("not json"), None);
        assert_eq!(parse_line("{}"), None);
    }
}

/// Watch D-Bus inhibitors in a thread; sends `true`/`false` whenever the
/// "some app is inhibiting" state flips. Without busctl, logs and sends nothing.
pub fn spawn_watch(tx: std::sync::mpsc::Sender<bool>) {
    use std::io::BufRead;
    std::thread::spawn(move || {
        let child = std::process::Command::new("busctl")
            .args([
                "--user",
                "monitor",
                "--json=short",
                "--match=interface='org.freedesktop.ScreenSaver'",
                "--match=type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged'",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                eprintln!("daemon: cannot watch D-Bus inhibitors (busctl: {e}); only Wayland inhibitors count");
                return;
            }
        };
        eprintln!("daemon: watching D-Bus inhibitors");
        let Some(out) = child.stdout.take() else { return };
        let mut inhibitors = super::inhibit::Inhibitors::default();
        let mut was = false;
        for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            match parse_line(&line) {
                Some(BusEvent::Inhibit { sender, app }) => inhibitors.inhibit(&sender, &app),
                Some(BusEvent::UnInhibit { sender }) => inhibitors.uninhibit(&sender),
                Some(BusEvent::NameLost { name }) => inhibitors.name_lost(&name),
                None => continue,
            }
            let now = inhibitors.active();
            if now != was {
                was = now;
                if now {
                    eprintln!("daemon: held off by {}", inhibitors.apps().join(", "));
                } else {
                    eprintln!("daemon: no D-Bus inhibitors");
                }
                if tx.send(now).is_err() {
                    break;
                }
            }
        }
        let _ = child.kill();
        eprintln!("daemon: D-Bus inhibitor watch ended");
    });
}
