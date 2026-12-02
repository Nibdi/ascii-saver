//! The settings controls, each with a one-line explanation.

use crate::config::{Config, DEFAULT_RAMP};
use egui::{RichText, Slider, Ui};
use std::path::PathBuf;

const RAMP_MEDIUM: &str = " .:-=+*%#@&$WM8B";
const RAMP_LONG: &str = " .'`^\",:;Il!i><~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$";

fn help(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
    ui.add_space(6.0);
}

fn slider(ui: &mut Ui, label: &str, text: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str) {
    ui.add(Slider::new(v, range).text(label).suffix(suffix));
    help(ui, text);
}

fn percent(ui: &mut Ui, label: &str, text: &str, v: &mut f32, max: f32) {
    ui.add(
        Slider::new(v, 0.0..=max)
            .text(label)
            .custom_formatter(|n, _| format!("{:.0}%", n * 100.0))
            .custom_parser(|s| s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|n| n / 100.0)),
    );
    help(ui, text);
}

fn whole(ui: &mut Ui, label: &str, text: &str, v: &mut u32, range: std::ops::RangeInclusive<u32>, suffix: &str) {
    ui.add(Slider::new(v, range).text(label).suffix(suffix));
    help(ui, text);
}

/// Draw every setting. Edits go straight into `c`.
pub fn settings(ui: &mut Ui, c: &mut Config) {
    ui.heading("Look");
    ui.label("Characters (thin to dense)");
    ui.text_edit_singleline(&mut c.ramp);
    ui.horizontal(|ui| {
        if ui.button("Short (10)").clicked() {
            c.ramp = DEFAULT_RAMP.to_string();
        }
        if ui.button("Medium (16)").clicked() {
            c.ramp = RAMP_MEDIUM.to_string();
        }
        if ui.button("Long (70)").clicked() {
            c.ramp = RAMP_LONG.to_string();
        }
    });
    help(ui, "Dark spots use the first characters, bright spots the last. More characters give finer shading but busier letters.");
    slider(ui, "Brightness threshold", "Anything darker than this stays empty. Raise it to hide dim background and leaves.", &mut c.threshold, 0.0..=0.5, "");
    slider(ui, "Glow", "How much light bleeds around bright letters. 0 is crisp text.", &mut c.bloom_strength, 0.0..=2.0, "");
    whole(ui, "Cell width", "Width of one letter cell in pixels. Smaller cells mean more, smaller letters.", &mut c.cell_width, 6..=32, " px");
    whole(ui, "Cell height", "Height of one letter cell in pixels.", &mut c.cell_height, 8..=48, " px");

    ui.separator();
    ui.heading("Motion");
    ui.horizontal(|ui| {
        ui.label("Transition");
        ui.radio_value(&mut c.transition, "fade".to_string(), "Fade");
        ui.radio_value(&mut c.transition, "swarm".to_string(), "Swarm");
    });
    help(ui, "Fade: each item fades in and out in place. Swarm: letters fly in to build it and scatter away after.");
    let swarm = c.transition.eq_ignore_ascii_case("swarm");
    ui.add_enabled_ui(!swarm, |ui| {
        slider(ui, "Fade length", "Seconds for each fade in and fade out.", &mut c.fade_secs, 0.05..=3.0, " s");
    });
    ui.add_enabled_ui(swarm, |ui| {
        slider(ui, "Assemble time", "Swarm only: seconds for the letters to fly in.", &mut c.assemble_secs, 0.5..=10.0, " s");
        slider(ui, "Scatter time", "Swarm only: seconds for the letters to drift away.", &mut c.scatter_secs, 0.5..=10.0, " s");
    });
    slider(ui, "Letter hold", "Videos: the least time a letter stays at its spot before it may change. 0 changes every frame.", &mut c.glyph_hold_secs, 0.0..=3.0, " s");
    percent(ui, "Letter hold variation", "Each spot's hold is randomly this much shorter or longer, so changes don't line up.", &mut c.glyph_hold_jitter, 1.0);
    slider(ui, "Drift", "The whole picture wanders this far over minutes, so nothing sits still on the OLED.", &mut c.drift_px, 0.0..=30.0, " px");

    ui.separator();
    ui.heading("Framing");
    ui.horizontal(|ui| {
        ui.label("Zoom to fill");
        ui.radio_value(&mut c.zoom_fill, "auto".to_string(), "Auto");
        ui.radio_value(&mut c.zoom_fill, "always".to_string(), "Always");
        ui.radio_value(&mut c.zoom_fill, "off".to_string(), "Off");
    });
    help(ui, "Videos narrower than the screen. Auto zooms only those whose content touches a side edge; zooming trims top and bottom.");
    percent(ui, "Zoom edge share", "Auto zoom kicks in when this much of a side edge is covered. Lower zooms more clips.", &mut c.zoom_edge, 1.0);
    percent(ui, "Too-big limit", "Items covering more of the screen than this get the too-big treatment below.", &mut c.coverage_limit, 1.0);
    percent(ui, "Too-big scale", "Too-big items are shrunk to this size. 100% leaves them as they are.", &mut c.too_big_scale, 1.0);
    percent(ui, "Edge margin", "Too-big items: blank border at the screen edge. 0 for none.", &mut c.edge_margin, 0.4);
    percent(ui, "Edge fade", "Too-big items: how far in from the margin the fade reaches. 0 for a hard edge.", &mut c.fade_width, 0.5);

    ui.separator();
    ui.heading("Advanced");
    ui.label(RichText::new("Not shown in the preview, except video frame rate.").small().weak());
    let mut folder = c.folder.to_string_lossy().to_string();
    ui.horizontal(|ui| {
        ui.label("Media folder");
        if ui.text_edit_singleline(&mut folder).changed() {
            c.folder = PathBuf::from(&folder);
        }
    });
    help(ui, "Pictures and videos the screensaver plays.");
    slider(ui, "Picture hold", "Pictures only: seconds each picture stays up.", &mut c.hold_secs, 1.0..=60.0, " s");
    slider(ui, "Max video length", "Longer videos are cut to this many seconds.", &mut c.max_video_secs, 5.0..=300.0, " s");
    whole(ui, "Video frame rate", "Frames per second taken from videos. Lower uses less memory.", &mut c.video_fps, 5..=60, " fps");
    whole(ui, "Frame rate cap", "How often the screen is redrawn.", &mut c.fps_cap, 15..=175, " fps");
    let mut mb = c.cache_max_mb as u32;
    whole(ui, "Cache size", "Disk space for prepared videos before the oldest are removed.", &mut mb, 100..=20000, " MB");
    c.cache_max_mb = mb as u64;
}
