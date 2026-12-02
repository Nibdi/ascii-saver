//! Glyph atlas: printable ASCII rasterised once into an R8 texture.

pub const FIRST: u32 = 32;
pub const LAST: u32 = 126;
pub const ATLAS_COLS: u32 = 16;

pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub cell_w: u32,
    pub cell_h: u32,
}

impl Atlas {
    /// Rasterise printable ASCII into a 16-column grid of `cell_w` x `cell_h`
    /// cells, each glyph centred horizontally on a shared baseline.
    pub fn build(font_bytes: &[u8], cell_w: u32, cell_h: u32) -> Atlas {
        let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default())
            .expect("bundled font parses");
        let count = LAST - FIRST + 1;
        let rows = count.div_ceil(ATLAS_COLS);
        let (width, height) = (ATLAS_COLS * cell_w, rows * cell_h);
        let mut pixels = vec![0u8; (width * height) as usize];

        // Largest size whose advance fits the cell width and height fits 85%.
        let mut px = cell_h as f32 * 0.85;
        let adv = font.metrics('M', px).advance_width;
        if adv > cell_w as f32 * 0.95 {
            px *= cell_w as f32 * 0.95 / adv;
        }
        let lm = font.horizontal_line_metrics(px);
        let (ascent, descent) = lm.map(|l| (l.ascent, l.descent)).unwrap_or((px * 0.8, -px * 0.2));
        let baseline = ((cell_h as f32 - (ascent - descent)) / 2.0 + ascent).round() as i32;

        for code in FIRST..=LAST {
            let ch = char::from_u32(code).unwrap();
            let (m, bitmap) = font.rasterize(ch, px);
            let i = code - FIRST;
            let ox = ((i % ATLAS_COLS) * cell_w) as i32;
            let oy = ((i / ATLAS_COLS) * cell_h) as i32;
            let gx = ((cell_w as f32 - m.advance_width) / 2.0).round() as i32 + m.xmin;
            let gy = baseline - (m.height as i32 + m.ymin);
            for y in 0..m.height as i32 {
                for x in 0..m.width as i32 {
                    let (cx, cy) = (gx + x, gy + y);
                    if cx < 0 || cy < 0 || cx >= cell_w as i32 || cy >= cell_h as i32 {
                        continue;
                    }
                    let v = bitmap[(y * m.width as i32 + x) as usize];
                    let idx = ((oy + cy) as u32 * width + (ox + cx) as u32) as usize;
                    pixels[idx] = v;
                }
            }
        }
        Atlas { width, height, pixels, cell_w, cell_h }
    }

    /// (x0, y0, x1, y1) in 0..1. Glyphs outside 32..=126 map to '?'.
    pub fn uv(&self, glyph: u32) -> [f32; 4] {
        let g = if (FIRST..=LAST).contains(&glyph) { glyph } else { b'?' as u32 };
        let i = g - FIRST;
        let x0 = ((i % ATLAS_COLS) * self.cell_w) as f32 / self.width as f32;
        let y0 = ((i / ATLAS_COLS) * self.cell_h) as f32 / self.height as f32;
        [x0, y0, x0 + self.cell_w as f32 / self.width as f32, y0 + self.cell_h as f32 / self.height as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const FONT: &[u8] = include_bytes!("../../assets/DejaVuSansMono.ttf");

    fn region_max(a: &Atlas, g: u32) -> u8 {
        let [x0, y0, x1, y1] = a.uv(g);
        let (px0, py0) = ((x0 * a.width as f32) as u32, (y0 * a.height as f32) as u32);
        let (px1, py1) = ((x1 * a.width as f32) as u32, (y1 * a.height as f32) as u32);
        let mut m = 0;
        for y in py0..py1 {
            for x in px0..px1 {
                m = m.max(a.pixels[(y * a.width + x) as usize]);
            }
        }
        m
    }

    #[test]
    fn atlas_has_all_printable_ascii() {
        let a = Atlas::build(FONT, 12, 20);
        assert_eq!((a.width, a.height), (16 * 12, 6 * 20));
        assert_ne!(a.uv(b'@' as u32), a.uv(b'#' as u32));
    }

    #[test]
    fn atlas_glyph_has_ink() {
        let a = Atlas::build(FONT, 12, 20);
        assert!(region_max(&a, b'@' as u32) > 128);
        assert!(region_max(&a, b' ' as u32) < 10);
    }

    #[test]
    fn out_of_range_glyph_maps_to_question() {
        let a = Atlas::build(FONT, 12, 20);
        assert_eq!(a.uv(7), a.uv(b'?' as u32));
    }
}
