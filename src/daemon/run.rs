//! The idle watcher process: idle notice from the compositor, D-Bus
//! inhibitors, and the saver child process.

use super::watch::{Action, Event, Watch, NORMAL_CLOSE};
use crate::config::{self, Config};
use std::process::{Child, Command};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{self, ExtIdleNotificationV1};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

const TICK: Duration = Duration::from_millis(250);
const RELOAD_EVERY: Duration = Duration::from_secs(30);

#[derive(Default)]
struct State {
    events: Vec<Event>,
}

pub fn run() -> i32 {
    let cache = config::cache_dir();
    let _ = std::fs::create_dir_all(&cache);
    let lock = match std::fs::File::create(cache.join("daemon.lock")) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("daemon: cannot create lock file: {e}");
            return 1;
        }
    };
    if lock.try_lock().is_err() {
        eprintln!("daemon: already running");
        return 0;
    }
    let _ = std::fs::write(cache.join("daemon.pid"), std::process::id().to_string());

    let cfg_path = config::default_config_path();
    let mut cfg = config::load_or_create(&cfg_path);
    let mut cfg_mtime = mtime(&cfg_path);

    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("daemon: no Wayland display: {e}");
            return 1;
        }
    };
    let (globals, mut queue) = match registry_queue_init::<State>(&conn) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("daemon: {e}");
            return 1;
        }
    };
    let qh = queue.handle();
    let notifier: ExtIdleNotifierV1 = match globals.bind(&qh, 1..=1, ()) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("daemon: the compositor has no idle notifier: {e}");
            return 1;
        }
    };
    let seat: wl_seat::WlSeat = match globals.bind(&qh, 1..=1, ()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("daemon: no seat: {e}");
            return 1;
        }
    };
    let idle_ms = |c: &Config| (c.idle_minutes * 60_000.0).round() as u32;
    let mut notification = notifier.get_idle_notification(idle_ms(&cfg), &seat, &qh, ());
    eprintln!("daemon: saver starts after {} min idle", cfg.idle_minutes);

    let (tx, rx) = mpsc::channel();
    super::dbus::spawn_watch(tx);

    let mut state = State::default();
    let mut watch = Watch::new(cfg.lock_on_close, false);
    let mut child: Option<Child> = None;
    let mut last_reload = Instant::now();

    loop {
        // Wayland: flush, wait up to one tick for events, dispatch.
        if let Err(e) = queue.flush() {
            eprintln!("daemon: Wayland error: {e}");
            return 1;
        }
        if let Some(guard) = queue.prepare_read() {
            if wait_readable(&guard, TICK) {
                let _ = guard.read();
            }
        }
        if let Err(e) = queue.dispatch_pending(&mut state) {
            eprintln!("daemon: Wayland error: {e}");
            return 1;
        }

        let now = Instant::now();
        let mut events = std::mem::take(&mut state.events);
        while let Ok(on) = rx.try_recv() {
            events.push(Event::InhibitChanged(on));
        }
        if let Some(c) = child.as_mut() {
            if let Ok(Some(status)) = c.try_wait() {
                let normal = status.code() == Some(NORMAL_CLOSE);
                if !normal {
                    eprintln!("daemon: saver ended abnormally ({status})");
                }
                events.push(Event::SaverExited { normal });
                child = None;
            }
        }
        events.push(Event::Tick);

        for ev in events {
            for action in watch.handle(now, ev) {
                match action {
                    Action::StartSaver => match spawn_saver() {
                        Ok(c) => {
                            eprintln!("daemon: idle, starting the screensaver");
                            child = Some(c);
                        }
                        Err(e) => {
                            eprintln!("daemon: cannot start the screensaver: {e}");
                            watch.handle(now, Event::SaverExited { normal: true });
                        }
                    },
                    Action::StopSaver => {
                        if let Some(c) = child.as_ref() {
                            // Safety: plain syscall on the pid of our own live child.
                            unsafe { kill(c.id() as i32, SIGTERM) };
                        }
                    }
                    Action::KillSaver => {
                        eprintln!("daemon: screensaver did not close on input, killing it");
                        if let Some(c) = child.as_mut() {
                            // SIGKILL: counts as abnormal, so the lock backup applies.
                            let _ = c.kill();
                        }
                    }
                    Action::Lock => {
                        eprintln!("daemon: locking the session");
                        if let Err(e) = Command::new("loginctl").arg("lock-session").status() {
                            eprintln!("daemon: loginctl lock-session failed: {e}");
                        }
                    }
                }
            }
        }

        if now - last_reload >= RELOAD_EVERY {
            last_reload = now;
            let m = mtime(&cfg_path);
            if m != cfg_mtime {
                cfg_mtime = m;
                let new = config::load_or_create(&cfg_path);
                if idle_ms(&new) != idle_ms(&cfg) {
                    notification.destroy();
                    notification = notifier.get_idle_notification(idle_ms(&new), &seat, &qh, ());
                    eprintln!("daemon: saver now starts after {} min idle", new.idle_minutes);
                }
                watch.set_lock(new.lock_on_close);
                cfg = new;
            }
        }
    }
}

fn spawn_saver() -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?).args(["--saver", "--from-daemon"]).spawn()
}

fn mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Wait until the Wayland socket has data or `timeout` passes.
fn wait_readable(guard: &wayland_client::backend::ReadEventsGuard, timeout: Duration) -> bool {
    use std::os::fd::AsRawFd;
    let mut fds = [libc_pollfd(guard.connection_fd().as_raw_fd())];
    // Safety: one valid pollfd for the duration of the call.
    let n = unsafe { poll(fds.as_mut_ptr(), 1, timeout.as_millis() as i32) };
    n > 0
}

#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

fn libc_pollfd(fd: i32) -> PollFd {
    PollFd { fd, events: 1 /* POLLIN */, revents: 0 }
}

const SIGTERM: i32 = 15;

unsafe extern "C" {
    fn poll(fds: *mut PollFd, nfds: u64, timeout: i32) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(_: &mut Self, _: &wl_seat::WlSeat, _: wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ExtIdleNotifierV1, ()> for State {
    fn event(_: &mut Self, _: &ExtIdleNotifierV1, _: <ExtIdleNotifierV1 as wayland_client::Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ExtIdleNotificationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_idle_notification_v1::Event::Idled => state.events.push(Event::Idle),
            ext_idle_notification_v1::Event::Resumed => state.events.push(Event::Active),
            _ => {}
        }
    }
}
