//! A desktop notification through the session bus (`busctl`, as elsewhere).

use std::process::Command;

pub fn send(summary: &str, body: &str) -> Result<(), String> {
    let out = Command::new("busctl")
        .args([
            "--user",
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
        ])
        .output()
        .map_err(|e| format!("busctl could not run: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}
