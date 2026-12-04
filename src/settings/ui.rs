//! The settings controls, each with a one-line explanation.

use super::outputs::toggle;
use crate::config::{Config, DEFAULT_RAMP};
use crate::monitor::Monitor;
use egui::{RichText, Slider, TextStyle, Ui};
use std::path::PathBuf;

const RAMP_MEDIUM: &str = " .:-=+*%#@&$WM8B";
const RAMP_LONG: &str = " .'`^\",:;Il!i><~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$";

fn help(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
    ui.add_space(6.0);
}

/// Room kept right of the rail for the value box and the gap before it.
const VALUE_BOX: f32 = 110.0;

/// The setting name on its own line, then the slider across the full column
/// with its value box at the end, then the help text.
fn row(ui: &mut Ui, label: &str, text: &str, widget: impl FnOnce(&mut Ui)) {
    ui.label(label);
    ui.scope(|ui| {
        let rail = (ui.available_width() - VALUE_BOX).max(100.0);
        ui.spacing_mut().slider_width = rail;
        widget(ui);
    });
    help(ui, text);
}

fn slider(ui: &mut Ui, label: &str, text: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str) {
    row(ui, label, text, |ui| {
        ui.add(Slider::new(v, range).suffix(suffix));
    });
}

fn percent(ui: &mut Ui, label: &str, text: &str, v: &mut f32, max: f32) {
    row(ui, label, text, |ui| {
        ui.add(
            Slider::new(v, 0.0..=max)
                .custom_formatter(|n, _| format!("{:.0}%", n * 100.0))
                .custom_parser(|s| s.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|n| n / 100.0)),
        );
    });
}

fn whole(ui: &mut Ui, label: &str, text: &str, v: &mut u32, range: std::ops::RangeInclusive<u32>, suffix: &str) {
    row(ui, label, text, |ui| {
        ui.add(Slider::new(v, range).suffix(suffix));
    });
}

/// Which system the settings are for: Windows sets wait time and lock itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Platform {
    #[cfg_attr(windows, allow(dead_code))]
    Linux,
    #[cfg_attr(not(windows), allow(dead_code))]
    Windows,
}

impl Platform {
    pub fn current() -> Platform {
        if cfg!(windows) { Platform::Windows } else { Platform::Linux }
    }
}

/// Buttons pressed this frame.
#[derive(Default)]
pub struct UiActions {
    pub test: bool,
    pub open_windows_settings: bool,
    pub browse_folder: bool,
}

/// Accent red, used for the selected tab, filled sliders and the Save button.
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(212, 32, 63);

/// The settings window's text sizes and colours. Call once at start-up.
pub fn apply_style(ctx: &egui::Context) {
    // The sidebar colours are dark-only. A fixed preference also makes egui
    // ignore the OS theme, including later ThemeChanged events.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|style| {
        for (text_style, size) in [
            (TextStyle::Body, 17.0),
            (TextStyle::Button, 17.0),
            (TextStyle::Small, 14.0),
            (TextStyle::Heading, 28.0),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text_style) {
                font.size = size;
            }
        }
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.slider_trailing_fill = true;
        style.spacing.item_spacing.y = 8.0;
    });
}

/// The five pages of the settings window, one per sidebar tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    #[default]
    Look,
    Motion,
    Framing,
    Screensaver,
    Advanced,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Look, Tab::Motion, Tab::Framing, Tab::Screensaver, Tab::Advanced];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Look => "Look",
            Tab::Motion => "Motion",
            Tab::Framing => "Framing",
            Tab::Screensaver => "Screensaver",
            Tab::Advanced => "Advanced",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Tab::Look => "How the letters and glow look.",
            Tab::Motion => "Transitions between items and movement while they play.",
            Tab::Framing => "How items are sized and placed on the screen.",
            Tab::Screensaver => "When it starts and where it shows. Not shown in the preview.",
            Tab::Advanced => "Files, timing and performance. Not shown in the preview, except video frame rate.",
        }
    }
}

/// Draw one tab's page. Edits go straight into `c`.
pub fn page(ui: &mut Ui, tab: Tab, c: &mut Config, monitors: &Result<Vec<Monitor>, String>, platform: Platform) -> UiActions {
    ui.heading(tab.title());
    ui.label(RichText::new(tab.subtitle()).weak());
    ui.add_space(18.0);
    let mut actions = UiActions::default();
    match tab {
        Tab::Look => look(ui, c),
        Tab::Motion => motion(ui, c),
        Tab::Framing => framing(ui, c),
        Tab::Screensaver => actions = screensaver(ui, c, monitors, platform),
        Tab::Advanced => actions = advanced(ui, c),
    }
    actions
}

fn look(ui: &mut Ui, c: &mut Config) {
    ui.label("Characters (thin to dense)");
    ui.add(egui::TextEdit::singleline(&mut c.ramp).desired_width(f32::INFINITY));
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
}

fn motion(ui: &mut Ui, c: &mut Config) {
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
}

fn framing(ui: &mut Ui, c: &mut Config) {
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
}

fn advanced(ui: &mut Ui, c: &mut Config) -> UiActions {
    let mut actions = UiActions::default();
    let mut folder = c.folder.to_string_lossy().to_string();
    ui.horizontal(|ui| {
        ui.label("Media folder");
        if ui.text_edit_singleline(&mut folder).changed() {
            c.folder = PathBuf::from(&folder);
        }
        actions.browse_folder = ui.button("Browse...").clicked();
    });
    help(ui, "Pictures and videos the screensaver plays.");
    slider(ui, "Picture hold", "Pictures only: seconds each picture stays up.", &mut c.hold_secs, 1.0..=60.0, " s");
    slider(ui, "Max video length", "Longer videos are cut to this many seconds.", &mut c.max_video_secs, 5.0..=300.0, " s");
    whole(ui, "Video frame rate", "Frames per second taken from videos. Lower uses less memory.", &mut c.video_fps, 5..=60, " fps");
    whole(ui, "Frame rate cap", "How often the screen is redrawn.", &mut c.fps_cap, 15..=175, " fps");
    let mut mb = c.cache_max_mb as u32;
    whole(ui, "Cache size", "Disk space for prepared videos before the oldest are removed.", &mut mb, 100..=20000, " MB");
    c.cache_max_mb = mb as u64;
    actions
}

fn screensaver(ui: &mut Ui, c: &mut Config, monitors: &Result<Vec<Monitor>, String>, platform: Platform) -> UiActions {
    let mut actions = UiActions::default();
    if platform == Platform::Linux {
        slider(ui, "Start after", "Minutes without input before the screensaver starts. Playing videos and games hold it off.", &mut c.idle_minutes, 1.0..=60.0, " min");
    }
    slider(ui, "Blank after", "Minutes the screensaver draws before it goes black and the screens can turn off.", &mut c.saver_minutes, 5.0..=120.0, " min");
    match platform {
        Platform::Linux => {
            ui.checkbox(&mut c.lock_on_close, "Lock when the screensaver closes");
            help(ui, "Closing it then shows the lock screen and needs your password.");
        }
        Platform::Windows => {
            actions.open_windows_settings = ui.button("Open Windows screensaver settings").clicked();
            help(ui, "Wait time and lock are set there.");
        }
    }
    ui.checkbox(&mut c.blank_other_outputs, "Black out monitors without the screensaver");
    help(ui, "Off leaves those monitors showing the desktop.");

    ui.label("Monitors");
    match monitors {
        Err(e) => {
            ui.label(RichText::new(format!("Could not list monitors: {e}")).weak());
        }
        Ok(list) => {
            let connected: Vec<String> = list.iter().map(|m| m.id.clone()).collect();
            for m in list {
                ui.horizontal(|ui| {
                    ui.label(&m.id);
                    ui.label(RichText::new(format!("{} {}x{}", m.connector, m.width, m.height)).small().weak());
                });
                let mut on = c.animates(&m.id);
                if ui.checkbox(&mut on, "Show screensaver").changed() {
                    c.saver_outputs = toggle(&c.saver_outputs, &connected, &m.id, on);
                }
                ui.add_space(4.0);
            }
            let missing: Vec<String> = c
                .saver_outputs
                .iter()
                .filter(|id| !connected.iter().any(|k| k.eq_ignore_ascii_case(id)))
                .cloned()
                .collect();
            for id in missing {
                ui.label(format!("{id} (not connected)"));
                let mut on = true;
                if ui.checkbox(&mut on, "Show screensaver").changed() {
                    c.saver_outputs = toggle(&c.saver_outputs, &connected, &id, on);
                }
                ui.add_space(4.0);
            }
        }
    }
    help(ui, "Ticked monitors show the screensaver. With every monitor ticked, monitors added later show it too.");
    actions.test = ui.button("Test screensaver").clicked();
    help(ui, "Starts it now. Move the mouse or press a key to close it. Never locks.");
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: &str, conn: &str) -> Monitor {
        Monitor { id: id.into(), connector: conn.into(), width: 1920, height: 1080 }
    }

    /// Lay the settings out in a tall virtual screen; return all drawn text.
    fn draw(c: &mut Config, monitors: &Result<Vec<Monitor>, String>, tab: Tab) -> (Vec<String>, ()) {
        draw_on(c, monitors, tab, Platform::Linux)
    }

    fn draw_on(c: &mut Config, monitors: &Result<Vec<Monitor>, String>, tab: Tab, platform: Platform) -> (Vec<String>, ()) {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 6000.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            page(ui, tab, c, monitors, platform);
        });
        out.textures_delta.clear();
        let mut texts = Vec::new();
        for s in out.shapes {
            collect(&s.shape, &mut texts);
        }
        (texts, ())
    }

    fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
            _ => {}
        }
    }

    #[test]
    fn slider_labels_are_drawn_and_fit_a_narrow_column() {
        let ctx = egui::Context::default();
        apply_style(&ctx);
        let width = 640.0;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 6000.0))),
            ..Default::default()
        };
        let mut c = Config::default();
        let mons = Ok(Vec::new());
        let mut shapes = Vec::new();
        for tab in [Tab::Look, Tab::Motion, Tab::Framing, Tab::Advanced] {
            let mut out = ctx.run_ui(input.clone(), |ui| {
                egui::CentralPanel::default_margins().show(ui, |ui| {
                    page(ui, tab, &mut c, &mons, Platform::Linux);
                });
            });
            out.textures_delta.clear();
            shapes.extend(out.shapes);
        }
        let mut texts = Vec::new();
        for s in &shapes {
            collect(&s.shape, &mut texts);
        }
        for label in ["Brightness threshold", "Glow", "Cell width", "Video frame rate", "Cache size"] {
            assert!(texts.iter().any(|t| t == label), "missing {label}: {texts:?}");
        }
        for s in &shapes {
            assert_fits(&s.shape, width);
        }
    }

    fn assert_fits(shape: &egui::Shape, width: f32) {
        match shape {
            egui::Shape::Text(t) if !t.galley.text().is_empty() => {
                let r = shape.visual_bounding_rect();
                assert!(r.max.x <= width, "text {:?} reaches {} of {width}", t.galley.text(), r.max.x);
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| assert_fits(s, width)),
            _ => {}
        }
    }

    #[test]
    fn screensaver_section_lists_monitors() {
        let mut c = Config::default();
        c.saver_outputs = vec!["Microstep MAG 341C OLED".into(), "Gone Monitor".into()];
        let mons = Ok(vec![monitor("Microstep MAG 341C OLED", "DP-4"), monitor("PNP(BNQ) BenQ G2450H", "DP-3")]);
        let (texts, _) = draw(&mut c, &mons, Tab::Screensaver);
        let has = |s: &str| texts.iter().any(|t| t.contains(s));
        assert!(has("Screensaver"), "{texts:?}");
        assert!(has("Microstep MAG 341C OLED") && has("PNP(BNQ) BenQ G2450H"));
        assert!(has("Gone Monitor (not connected)"));
        assert_eq!(texts.iter().filter(|t| t.as_str() == "Show screensaver").count(), 3);
        assert!(has("Test screensaver"));
    }

    #[test]
    fn listing_error_is_shown() {
        let mut c = Config::default();
        let (texts, _) = draw(&mut c, &Err("no Wayland display".into()), Tab::Screensaver);
        assert!(texts.iter().any(|t| t.contains("Could not list monitors: no Wayland display")));
    }

    #[test]
    fn windows_section_hides_start_and_lock() {
        let mut c = Config::default();
        let (texts, _) = draw_on(&mut c, &Ok(vec![monitor("Display1", "Display1")]), Tab::Screensaver, Platform::Windows);
        let has = |s: &str| texts.iter().any(|t| t.contains(s));
        assert!(!has("Start after"), "{texts:?}");
        assert!(!has("Lock when the screensaver closes"));
        assert!(has("Blank after") && has("Test screensaver"));
    }

    #[test]
    fn windows_section_has_settings_button() {
        let mut c = Config::default();
        let (texts, _) = draw_on(&mut c, &Ok(vec![]), Tab::Screensaver, Platform::Windows);
        assert!(texts.iter().any(|t| t == "Open Windows screensaver settings"), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("Wait time and lock are set there.")));
    }

    #[test]
    fn linux_section_unchanged() {
        let mut c = Config::default();
        let (texts, _) = draw(&mut c, &Ok(vec![]), Tab::Screensaver);
        let has = |s: &str| texts.iter().any(|t| t.contains(s));
        assert!(has("Start after") && has("Blank after") && has("Lock when the screensaver closes"), "{texts:?}");
        assert!(!has("Open Windows screensaver settings"));
    }

    #[test]
    fn media_folder_has_browse_button() {
        let mut c = Config::default();
        let (texts, _) = draw(&mut c, &Ok(vec![]), Tab::Advanced);
        assert!(texts.iter().any(|t| t == "Browse..."), "{texts:?}");
    }

    #[test]
    fn each_tab_shows_title_and_subtitle() {
        for tab in Tab::ALL {
            let mut c = Config::default();
            let (texts, _) = draw(&mut c, &Ok(vec![]), tab);
            assert!(texts.iter().any(|t| t == tab.title()), "{tab:?} {texts:?}");
            assert!(texts.iter().any(|t| t == tab.subtitle()), "{tab:?}");
        }
    }

    #[test]
    fn pages_only_show_their_own_settings() {
        let has = |tab, s: &str| {
            let mut c = Config::default();
            draw(&mut c, &Ok(vec![]), tab).0.iter().any(|t| t.contains(s))
        };
        assert!(has(Tab::Look, "Glow") && !has(Tab::Look, "Fade length"));
        assert!(has(Tab::Motion, "Fade length") && !has(Tab::Motion, "Zoom to fill"));
        assert!(has(Tab::Framing, "Edge fade") && !has(Tab::Framing, "Blank after"));
        assert!(has(Tab::Screensaver, "Blank after") && !has(Tab::Screensaver, "Browse..."));
        assert!(has(Tab::Advanced, "Cache size") && !has(Tab::Advanced, "Glow"));
    }

    #[test]
    fn apply_style_sets_sizes() {
        let ctx = egui::Context::default();
        apply_style(&ctx);
        let s = ctx.global_style();
        assert_eq!(s.text_styles[&egui::TextStyle::Body].size, 17.0);
        assert_eq!(s.text_styles[&egui::TextStyle::Small].size, 14.0);
        assert_eq!(s.text_styles[&egui::TextStyle::Heading].size, 28.0);
        assert_eq!(s.text_styles[&egui::TextStyle::Button].size, 17.0);
    }

    #[test]
    fn apply_style_forces_dark_even_when_system_is_light() {
        let ctx = egui::Context::default();
        apply_style(&ctx);
        let light = egui::RawInput { system_theme: Some(egui::Theme::Light), ..Default::default() };
        ctx.run_ui(light, |_| {}).textures_delta.clear();
        assert!(ctx.global_style().visuals.dark_mode);
    }
}
