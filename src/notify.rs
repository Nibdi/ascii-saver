//! A desktop notification through the session bus (`busctl`, as elsewhere).

use std::process::Command;

/// The busctl arguments. `--` ends option parsing, so the `-1` timeout is
/// not read as an option.
fn args<'a>(summary: &'a str, body: &'a str) -> [&'a str; 16] {
    [
        "--user",
        "--",
        "call",
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        "susssasa{sv}i",
        "ASCII Glow",
        "0",
        "asciiglow",
        summary,
        body,
        "0",
        "0",
        "-1",
    ]
}

pub fn send(summary: &str, body: &str) -> Result<(), String> {
    let out = Command::new("busctl")
        .args(args(summary, body))
        .output()
        .map_err(|e| format!("busctl could not run: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn options_end_before_the_negative_timeout() {
        let a = super::args("s", "b");
        let end = a.iter().position(|x| *x == "--").unwrap();
        let timeout = a.iter().position(|x| *x == "-1").unwrap();
        assert!(end < timeout && a[..end].iter().all(|x| x.starts_with("--")));
        assert_eq!(a[a.len() - 1], "-1");
    }
}
