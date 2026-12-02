//! Phase 1 host: a winit window driving the director and renderer.

use crate::anim::{Content, Director, Instance, Timings};
use crate::cache;
use crate::config::{self, Config};
use crate::debounce::Debounce;
use crate::grid::{convert_image, GridParams};
use crate::media::{self, MediaKind};
use crate::render::atlas::Atlas;
use crate::render::Renderer;
use crate::video::Converter;
use rand::seq::SliceRandom;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

const FONT: &[u8] = include_bytes!("../assets/DejaVuSansMono.ttf");
/// How often the folder is re-checked while nothing is playable.
const RESCAN: Duration = Duration::from_secs(1);

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

/// Everything that depends on the window size.
struct Stage {
    params: GridParams,
    director: Director,
    converter: Converter,
}

struct App {
    cfg: Config,
    gfx: Option<Gfx>,
    stage: Option<Stage>,
    start: Instant,
    last_frame: Instant,
    next_frame: Instant,
    last_item: Option<PathBuf>,
    /// Shown when nothing is playable; None while something plays.
    message: Option<String>,
    last_scan: Option<Instant>,
    /// Paths already reported, so each problem is logged once per run.
    reported: HashSet<PathBuf>,
    instances: Vec<Instance>,
    rng: rand::rngs::ThreadRng,
    first_frame_logged: bool,
    /// Grid rebuilds wait until the window size has settled.
    resize_wait: Debounce,
}

pub fn run(cfg: Config) {
    let event_loop = EventLoop::new().expect("event loop");
    let now = Instant::now();
    let mut app = App {
        cfg,
        gfx: None,
        stage: None,
        start: now,
        last_frame: now,
        next_frame: now,
        last_item: None,
        message: None,
        last_scan: None,
        reported: HashSet::new(),
        instances: Vec::new(),
        rng: rand::rng(),
        first_frame_logged: false,
        resize_wait: Debounce::new(Duration::from_millis(500)),
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        eprintln!("event loop error: {e}");
    }
}

impl App {
    fn frame_period(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.cfg.fps_cap as f64)
    }

    fn init_gfx(&mut self, el: &ActiveEventLoop) -> Gfx {
        let attrs = Window::default_attributes()
            .with_title("ASCII Saver")
            .with_inner_size(winit::dpi::LogicalSize::new(1600.0, 900.0));
        let window = Arc::new(el.create_window(attrs).expect("create window"));
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).expect("create surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("no GPU adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("request device");
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .expect("surface not supported by adapter");
        let caps = surface.get_capabilities(&adapter);
        if let Some(f) = caps.formats.iter().find(|f| f.is_srgb()) {
            config.format = *f;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&device, &config);
        let atlas = Atlas::build(FONT, self.cfg.cell_width, self.cfg.cell_height);
        let renderer = Renderer::new(
            &device,
            &queue,
            config.format,
            config.width,
            config.height,
            &atlas,
            self.cfg.bloom_strength,
        );
        Gfx { window, surface, device, queue, config, renderer }
    }

    /// (Re)build the size-dependent state: grid, director, converter.
    fn build_stage(&mut self, w: u32, h: u32) {
        let params = GridParams::from_config(&self.cfg, w, h);
        eprintln!("window {w}x{h}: grid {}x{}", params.cols, params.rows);
        let timings = Timings {
            assemble: self.cfg.assemble_secs,
            scatter: self.cfg.scatter_secs,
            hold: self.cfg.hold_secs,
            fade: self.cfg.fade(),
            glyph_hold: self.cfg.glyph_hold_secs,
            glyph_jitter: self.cfg.glyph_hold_jitter,
        };
        let director = Director::new(
            self.cfg.cell_width as f32,
            self.cfg.cell_height as f32,
            params.cols,
            params.rows,
            timings,
            rand::random(),
        );
        let converter = Converter::spawn(
            config::cache_dir(),
            params.clone(),
            self.cfg.max_video_secs,
            self.cfg.video_fps,
            self.cfg.cache_max_mb * 1024 * 1024,
        );
        self.stage = Some(Stage { params, director, converter });
        self.last_scan = None;
    }

    /// Pick and load the next playable item, or set the waiting message.
    fn pick_next(&mut self) {
        if self.message.is_some() && self.last_scan.is_some_and(|t| t.elapsed() < RESCAN) {
            return;
        }
        self.last_scan = Some(Instant::now());
        let Some(stage) = self.stage.as_mut() else { return };
        let items = media::scan(&self.cfg.folder);
        let videos: Vec<&media::MediaItem> = items.iter().filter(|i| i.kind == MediaKind::Video).collect();
        for v in &videos {
            stage.converter.request(v.path.clone());
        }
        let mut playable: Vec<&media::MediaItem> = items
            .iter()
            .filter(|i| match i.kind {
                MediaKind::Image => !self.reported.contains(&i.path),
                MediaKind::Video => stage.converter.is_ready(&i.path),
            })
            .collect();
        playable.shuffle(&mut self.rng);
        if playable.len() >= 2 {
            if let Some(last) = &self.last_item {
                playable.retain(|i| &i.path != last);
            }
        }

        let p_hash = cache::params_hash(&stage.params, self.cfg.max_video_secs, self.cfg.video_fps);
        for item in playable {
            let content = match item.kind {
                MediaKind::Image => match media::load_image(&item.path) {
                    Ok(img) => {
                        let (grid, too_big) = convert_image(&img, &stage.params);
                        if too_big && self.reported.insert(item.path.with_extension("too-big")) {
                            eprintln!("too big, scaled with edge fade: {}", item.path.display());
                        }
                        if grid.is_empty() {
                            if self.reported.insert(item.path.clone()) {
                                eprintln!("skipping {}: nothing above the brightness threshold", item.path.display());
                            }
                            continue;
                        }
                        Content::Still(grid)
                    }
                    Err(e) => {
                        if self.reported.insert(item.path.clone()) {
                            eprintln!("skipping image {}: {}", item.path.display(), e);
                        }
                        continue;
                    }
                },
                MediaKind::Video => {
                    let loaded = cache::key_for_file(&item.path, p_hash)
                        .ok()
                        .and_then(|k| cache::load(&config::cache_dir(), &k));
                    match loaded {
                        Some(v) => {
                            if v.too_big && self.reported.insert(item.path.with_extension("too-big")) {
                                eprintln!("too big, scaled with edge fade: {}", item.path.display());
                            }
                            if v.zoomed && self.reported.insert(item.path.with_extension("zoomed")) {
                                eprintln!("zoomed to fill: {}", item.path.display());
                            }
                            Content::Video(v)
                        }
                        None => {
                            // Cache entry gone (evicted or corrupt): convert again.
                            stage.converter.invalidate(&item.path);
                            continue;
                        }
                    }
                }
            };
            stage.director.set_next(content);
            if !stage.director.wants_next() {
                self.last_item = Some(item.path.clone());
                self.message = None;
                return;
            }
        }

        let pending = videos
            .iter()
            .filter(|v| !stage.converter.is_ready(&v.path) && !stage.converter.failed(&v.path))
            .count();
        self.message = Some(if pending > 0 {
            format!("preparing videos: {} of {} ready", videos.len() - pending, videos.len())
        } else {
            format!("drop pictures or videos in {}", self.cfg.folder.display())
        });
    }

    fn push_message(&mut self) {
        let (Some(msg), Some(stage)) = (&self.message, &self.stage) else { return };
        let (cols, rows) = (stage.params.cols as usize, stage.params.rows);
        let text: Vec<u8> = msg.bytes().take(cols).collect();
        let col0 = (cols - text.len()) / 2;
        let y = (rows / 2) as f32 * self.cfg.cell_height as f32;
        for (i, ch) in text.into_iter().enumerate() {
            self.instances.push(Instance {
                pos: [(col0 + i) as f32 * self.cfg.cell_width as f32, y],
                color: [0.55, 0.55, 0.55, 1.0],
                glyph: ch as u32,
                _pad: [0; 3],
            });
        }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        if let Some((w, h)) = self.resize_wait.poll(now) {
            let same = self.stage.as_ref().is_some_and(|s| GridParams::from_config(&self.cfg, w, h) == s.params);
            if !same {
                self.build_stage(w, h);
            }
        }
        if self.stage.as_ref().is_some_and(|s| s.director.wants_next()) {
            self.pick_next();
        }
        let Some(stage) = self.stage.as_mut() else { return };
        stage.director.update(dt);
        self.instances.clear();
        stage.director.instances(&mut self.instances);
        self.push_message();

        let Some(stage) = self.stage.as_ref() else { return };
        let Some(gfx) = self.gfx.as_mut() else { return };
        // Centre the grid in the window, then add the slow OLED drift.
        let t = (now - self.start).as_secs_f32();
        let used_w = (stage.params.cols * self.cfg.cell_width) as f32;
        let used_h = (stage.params.rows * self.cfg.cell_height) as f32;
        let offset = [
            (gfx.config.width as f32 - used_w) / 2.0 + self.cfg.drift_px * (t / 170.0).sin(),
            (gfx.config.height as f32 - used_h) / 2.0 + self.cfg.drift_px * (t / 230.0).sin(),
        ];
        let frame = match gfx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => {
                gfx.surface.configure(&gfx.device, &gfx.config);
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        gfx.renderer.render(&gfx.device, &gfx.queue, &view, &self.instances, offset);
        gfx.window.pre_present_notify();
        gfx.queue.present(frame);
        if !self.first_frame_logged {
            self.first_frame_logged = true;
            eprintln!("first frame after {} ms", self.start.elapsed().as_millis());
        }
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.config.width = w;
            gfx.config.height = h;
            gfx.surface.configure(&gfx.device, &gfx.config);
            gfx.renderer.resize(&gfx.device, w, h);
        }
        self.resize_wait.push(Instant::now(), (w, h));
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        let gfx = self.init_gfx(el);
        let (w, h) = (gfx.config.width, gfx.config.height);
        self.gfx = Some(gfx);
        self.build_stage(w, h);
        self.next_frame = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => self.resize(size.width, size.height),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, .. } => {
                match logical_key.as_ref() {
                    Key::Named(NamedKey::Escape) | Key::Character("q") | Key::Character("Q") => el.exit(),
                    Key::Named(NamedKey::F11) | Key::Character("f") | Key::Character("F") => {
                        if let Some(gfx) = &self.gfx {
                            let fs = if gfx.window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) };
                            gfx.window.set_fullscreen(fs);
                        }
                    }
                    Key::Named(NamedKey::Space) => {
                        if let Some(stage) = self.stage.as_mut() {
                            stage.director.skip();
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => self.frame(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_frame {
            if let Some(gfx) = &self.gfx {
                gfx.window.request_redraw();
            }
            self.next_frame += self.frame_period();
            if self.next_frame < now {
                self.next_frame = now + self.frame_period();
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}
