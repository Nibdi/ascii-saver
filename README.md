# ASCII Saver

A glowing ASCII-art screensaver for Linux on the COSMIC desktop (Wayland).
It turns pictures and short videos, ideally a subject on a black background,
into coloured letters with a soft glow, and plays them as a screensaver.

- Starts after a set time without input; playing videos and games hold it off.
- Animates the monitors you tick, blacks out the rest, hides the mouse pointer.
- Closes on any key, click, scroll or real mouse movement.
- Optional lock when it closes (uses COSMIC's own lock screen).
- Settings window with a live preview and a one-line explanation per setting.

Written in Rust with wgpu (GPU rendering, glow), smithay-client-toolkit (layer
shell surfaces) and egui (settings). Videos are converted once with ffmpeg and
cached.

## Requirements

- COSMIC desktop (cosmic-comp: `ext_idle_notifier_v1`, `zwlr_layer_shell_v1`)
- Rust toolchain (rustup), ffmpeg, systemd's `busctl`

## Install

```sh
./install.sh
```

Builds the program, copies it to `~/.local/bin/ascii-saver`, adds
"ASCII Saver Settings" to the app menu, starts the idle watcher and adds it to
autostart. It also moves COSMIC's screen-off time to start delay plus run time
(for example 5 + 30 = 35 min) so screen-off does not cut the screensaver short,
and says so while installing.

Put pictures and videos in `~/Pictures/Screensaver` (the folder is a setting).

## Uninstall

```sh
./uninstall.sh
```

Stops it, removes the program and both menu entries, and puts COSMIC's
screen-off time back to what it was before install. Settings
(`~/.config/ascii-saver`) and the video cache (`~/.cache/ascii-saver`) are kept.

## Commands

| command | what it does |
|---|---|
| `ascii-saver` | plays the folder in a normal window (F fullscreen, Space skip, Esc quit) |
| `ascii-saver --settings` | settings window with live preview |
| `ascii-saver --saver` | starts the screensaver now |
| `ascii-saver --daemon` | the idle watcher (started at login) |

Logs from the watcher: `~/.cache/ascii-saver/daemon.log`.

## Credits

- Example clip in the settings preview: video by Ross Harrison, Pexels
  (see `assets/CREDITS.md`).
- Font: DejaVu Sans Mono (`assets/DejaVu-LICENSE`).

## Licence

The code is released into the public domain under the Unlicense (see
`LICENSE`). The bundled example clip and font keep their own licences,
listed under Credits.
