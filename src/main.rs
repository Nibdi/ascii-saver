mod anim;
mod app;
mod cache;
mod config;
mod debounce;
mod example;
mod grid;
mod media;
mod render;
mod settings;
mod video;

fn main() {
    if std::env::args().any(|a| a == "--settings") {
        settings::run(config::default_config_path());
        return;
    }
    let cfg = config::load_or_create(&config::default_config_path());
    app::run(cfg);
}
