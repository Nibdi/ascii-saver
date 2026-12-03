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
mod media;
mod monitor;
mod platform;
mod render;
#[cfg(target_os = "linux")]
mod saver;
#[cfg(target_os = "linux")]
mod screen_off;
mod settings;
mod show;
mod video;
#[cfg(target_os = "linux")]
mod wl;

fn main() {
    #[cfg(target_os = "linux")]
    if linux_flags() {
        return;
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
        match wl::check_desktop() {
            Ok(()) => println!("This desktop is supported."),
            Err(reason) => {
                eprintln!("{}", wl::unsupported_message(&reason));
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--install-screen-off") {
        let cfg = config::load_or_create(&config::default_config_path());
        match screen_off::take_over(&screen_off::cosmic_file(), &screen_off::orig_file(), cfg.screen_off_ms()) {
            Ok(o @ screen_off::Outcome::Changed { .. }) => println!(
                "{} This keeps it from cutting the screensaver short. uninstall.sh puts it back.",
                screen_off::describe(&o)
            ),
            Ok(o) => println!("{}", screen_off::describe(&o)),
            Err(e) => {
                eprintln!("could not change COSMIC screen-off: {e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--restore-screen-off") {
        match screen_off::restore(&screen_off::cosmic_file(), &screen_off::orig_file()) {
            Ok(o) => println!("{}", screen_off::describe(&o).replace("changed from", "set back from")),
            Err(e) => {
                eprintln!("could not restore COSMIC screen-off: {e}");
                std::process::exit(1);
            }
        }
        return true;
    }
    if std::env::args().any(|a| a == "--daemon") {
        std::process::exit(daemon::run());
    }
    if std::env::args().any(|a| a == "--saver") {
        let cfg = config::load_or_create(&config::default_config_path());
        let from_daemon = std::env::args().any(|a| a == "--from-daemon");
        std::process::exit(saver::run(cfg, from_daemon));
    }
    false
}
