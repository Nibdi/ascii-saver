//! The ASCII Glow icon for windows that show in the taskbar.

const PNG: &[u8] = include_bytes!("../assets/icon/asciiglow-256.png");

/// The icon as a winit window icon, or None if it cannot be decoded.
pub fn window_icon() -> Option<winit::window::Icon> {
    let img = image::load_from_memory(PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    winit::window::Icon::from_rgba(img.into_raw(), w, h).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_icon_decodes() {
        assert!(window_icon().is_some());
    }
}
