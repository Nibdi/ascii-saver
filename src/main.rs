// Windows: a GUI program (no console window when the screensaver starts).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod anim;
mod app;
mod cache;
mod config;
#[cfg(target_os = "linux")]
mod daemon;
mod debounce;
mod dismiss;
mod example;
mod grid;
mod icon;
mod logfile;
mod media;
mod monitor;
#[cfg(target_os = "linux")]
mod notify;
mod platform;
mod render;
#[cfg(target_os = "linux")]
mod saver;
#[cfg(target_os = "linux")]
mod screen_off;
#[cfg_attr(not(windows), allow(dead_code))]
mod scr;
mod settings;
mod show;
mod update;
mod video;
#[cfg(target_os = "linux")]
mod wl;
#[cfg_attr(not(windows), allow(dead_code))]
mod win;

fn main() {
    logfile::mark_start();
    #[cfg(windows)]
    log_to_file();
    #[cfg(target_os = "linux")]
    if linux_flags() {
        return;
    }
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match scr::parse_scr_args(&args) {
            Some(scr::ScrMode::Run) => std::process::exit(windows_saver()),
            Some(scr::ScrMode::Configure) => {
                settings::run(config::default_config_path());
                return;
            }
            // The small preview in Windows' dialog is not drawn (yet).
            Some(scr::ScrMode::Preview) => return,
            None if args.iter().any(|a| a == "--saver") => std::process::exit(windows_saver()),
            None => {}
        }
    }
    if std::env::args().any(|a| a == "--settings") {
        settings::run(config::default_config_path());
        return;
    }
    let cfg = config::load_or_create(&config::default_config_path());
    app::run(cfg);
}

/// Linux-only modes. True when one ran (and main should return).
#[cfg(target_os = "linux")]
fn linux_flags() -> bool {
    if std::env::args().any(|a| a == "--check") {
        match wl::desktop_mode() {
            Ok(wl::Mode::LayerShell) => println!("Supported (layer shell)."),
            Ok(wl::Mode::Gnome) => {
                println!("Supported (GNOME mode).");
                let cfg = config::load_or_create(&config::default_config_path());
                if let Some(w) = screen_off::gnome_suspend_warning(cfg.screen_off_ms()) {
                    println!("{w}");
                }
            }
            Err(reason) => {
                eprintln!("{}", wl::unsupported_message(&reason));
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--install-screen-off") {
        let cfg = config::load_or_create(&config::default_config_path());
        let installed = screen_off::install(cfg.screen_off_ms());
        if installed.is_ok()
            && let Err(e) = screen_off::write_marker(&screen_off::setup_marker())
        {
            eprintln!("note: could not record the screen-off setup: {e}");
        }
        match installed {
            Ok((b, o @ screen_off::Outcome::Changed { .. })) => {
                println!(
                    "{} This keeps it from cutting the screensaver short. uninstall.sh puts it back.",
                    screen_off::describe_for(b, &o)
                );
                if b == screen_off::Backend::Gnome {
                    println!(
                        "GNOME locks the screen when it blanks, so its automatic lock now also waits until then. \
                         Keep \"Lock when the screensaver closes\" on in the settings."
                    );
                }
            }
            Ok((b, o)) => println!("{}", screen_off::describe_for(b, &o)),
            Err(e) => {
                eprintln!("could not change screen-off: {e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--restore-screen-off") {
        match screen_off::uninstall() {
            Ok((b, o)) => println!("{}", screen_off::describe_for(b, &o).replace("changed from", "set back from")),
            Err(e) => {
                eprintln!("could not restore screen-off: {e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--daemon") {
        std::process::exit(daemon::run());
    }
    if std::env::args().any(|a| a == "--saver") {
        // The daemon starts the saver via /proc/self/exe, which names the
        // process "exe"; name it back so process lists show asciiglow.
        #[cfg(target_os = "linux")]
        let _ = std::fs::write("/proc/self/comm", "asciiglow");
        let cfg = config::load_or_create(&config::default_config_path());
        let from_daemon = std::env::args().any(|a| a == "--from-daemon");
        std::process::exit(saver::run(cfg, from_daemon));
    }
    false
}

/// Windows: there is no console, so messages go to
/// %LOCALAPPDATA%\asciiglow\asciiglow.log (started fresh each run).
#[cfg(windows)]
fn log_to_file() {
    use std::os::windows::io::IntoRawHandle;
    use windows_sys::Win32::System::Console::{SetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE};
    let dir = config::cache_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = logfile::open_log(&dir.join("asciiglow.log"), 1024 * 1024) {
        use std::io::Write;
        let args: Vec<String> = std::env::args().skip(1).collect();
        let _ = writeln!(f, "--- {} start: {} (pid {})", logfile::local_stamp(), args.join(" "), std::process::id());
        let h = f.into_raw_handle();
        // SAFETY: h is a valid file handle that stays open for the process.
        unsafe {
            SetStdHandle(STD_ERROR_HANDLE, h);
            SetStdHandle(STD_OUTPUT_HANDLE, h);
        }
    }
}

/// Windows: run the screensaver.
#[cfg(windows)]
fn windows_saver() -> i32 {
    let cfg = config::load_or_create(&config::default_config_path());
    let code = win::saver::run(cfg);
    eprintln!("saver: exiting with {code}");
    code
}
