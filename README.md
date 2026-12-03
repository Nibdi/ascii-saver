# ASCII Saver

A glowing ASCII-art screensaver for Linux Wayland desktops (COSMIC, KDE Plasma,
Sway, Hyprland, niri and others; not GNOME or X11) and Windows 10/11.
It turns pictures and short videos, ideally a subject on a black background,
into coloured letters with a soft glow, and plays them as a screensaver.

- Starts after a set time without input; playing videos and games hold it off.
- Animates the monitors you tick, blacks out the rest, hides the mouse pointer.
- Closes on any key, click, scroll or real mouse movement.
- Optional lock when it closes (uses the desktop's own lock screen).
- Settings window with a live preview and a one-line explanation per setting.

Written in Rust with wgpu (GPU rendering, glow), smithay-client-toolkit (layer
shell surfaces) and egui (settings). Videos are converted once with ffmpeg and
cached.

## Requirements

- A Wayland desktop whose compositor has layer shell (`zwlr_layer_shell_v1`)
  and idle notify (`ext_idle_notifier_v1`). `install.sh` checks this first and
  stops on desktops without them; `ascii-saver --check` does the same check.
- Rust toolchain (rustup), ffmpeg, systemd's `busctl`

## Supported desktops

| desktop | status |
|---|---|
| COSMIC | tested, daily use |
| Sway 1.9 | tested (nested session): support check, idle start, saver covers the screen |
| KDE Plasma 6, Hyprland, niri, other wlroots desktops | should work, untested |
| GNOME | not supported (no layer shell or idle notify) |
| X11 sessions (Xfce, Cinnamon, MATE, i3) | not supported |
| Windows 11 | tested: install/uninstall, three monitors with mixed scaling (100% and 300%), idle start, lock (see [Windows](#windows)); Windows 10 untested |

Notes for desktops other than COSMIC:

- **Screen-off and auto-lock:** only COSMIC's screen-off time is changed
  automatically. Elsewhere, set your desktop's screen-off (and auto-lock, if
  any) to at least start delay plus run time (35 min with the defaults), or it
  cuts the screensaver short.
- **Start at login:** Sway, Hyprland and niri do not run autostart entries.
  Add the watcher to your config instead:
  - Sway: `exec ~/.local/bin/ascii-saver --daemon`
  - Hyprland: `exec-once = ~/.local/bin/ascii-saver --daemon`
  - niri: `spawn-at-startup "sh" "-c" "~/.local/bin/ascii-saver --daemon"`
- **Lock on close** runs `loginctl lock-session`. On Sway, Hyprland and niri
  this only locks if your idle tool (swayidle, hypridle) has a lock command for
  that event, e.g. `swayidle lock 'swaylock -f'`.

## Install

```sh
./install.sh
```

Builds the program, copies it to `~/.local/bin/ascii-saver`, adds
"ASCII Saver Settings" to the app menu, starts the idle watcher and adds it to
autostart. On COSMIC it also moves the screen-off time to start delay plus run
time (for example 5 + 30 = 35 min) so screen-off does not cut the screensaver
short, and says so while installing.

Put pictures and videos in `~/Pictures/Screensaver` (the folder is a setting).

## Uninstall

```sh
./uninstall.sh
```

Stops it, removes the program and both menu entries, and on COSMIC puts the
screen-off time back to what it was before install. Settings
(`~/.config/ascii-saver`) and the video cache (`~/.cache/ascii-saver`) are kept.

## Windows

On Windows it is a normal Windows screensaver (`.scr`): Windows decides when
it starts, holds it off for videos and games, and handles the lock.

**Install**

1. Download `ascii-saver-windows.zip` from Releases and unzip it.
2. Run `install.cmd`. If SmartScreen warns about an unknown app, click
   "More info", then "Run anyway" (the program is not code-signed).
3. Answer the prompts:
   - **ffmpeg:** needed for videos, pictures work without it. If it is
     missing, the installer offers to install it with winget. Saying no
     continues the install; videos are skipped until ffmpeg is there.
   - **Screensaver wait time:** minutes without input before it starts
     (suggested 5).
   - **Display off:** minutes before the display turns off (suggested wait
     time + 30 min of screensaver). Saving in ASCII Saver Settings later keeps
     this in step with "Blank after", unless you change it yourself in Windows.
   - **Lock screen:** whether closing the screensaver shows the lock screen
     (Enter keeps what you have now).

   For the times: Enter keeps the suggestion, a number sets it, 0 leaves it as is.
   The installer shows the current values first and lists every change at the
   end.

It installs to `%LOCALAPPDATA%\Programs\ascii-saver`, sets ASCII Saver as
your screensaver and adds "ASCII Saver Settings" to the Start menu. Put
pictures and videos in `%USERPROFILE%\Pictures\Screensaver` (created by the
installer; until it has files, the built-in example plays). Wait time and lock
can be changed later in Windows' own screensaver settings; the settings window
has a button that opens that page.

**Uninstall:** run `uninstall.cmd`. It puts back the screensaver, wait time,
display-off time and lock setting from before install, but leaves any of them you changed
yourself since. Settings (`%APPDATA%\ascii-saver`) and the cache and log
(`%LOCALAPPDATA%\ascii-saver`) are kept.

**Build from source:** with Rust installed, `cargo build --release`, then run
`windows\install.cmd` (it picks up `target\release\ascii-saver.exe`).

## Commands

| command | what it does |
|---|---|
| `ascii-saver` | plays the folder in a normal window (F fullscreen, Space skip, Esc quit) |
| `ascii-saver --settings` | settings window with live preview |
| `ascii-saver --saver` | starts the screensaver now |
| `ascii-saver --daemon` | the idle watcher (started at login) |
| `ascii-saver --check` | says whether this desktop can run the screensaver |

Logs from the watcher: `~/.cache/ascii-saver/daemon.log`.

## Credits

- Example clip in the settings preview: video by Ross Harrison, Pexels
  (see `assets/CREDITS.md`).
- Font: DejaVu Sans Mono (`assets/DejaVu-LICENSE`).

## Licence

The code is released into the public domain under the Unlicense (see
`LICENSE`). The bundled example clip and font keep their own licences,
listed under Credits.
