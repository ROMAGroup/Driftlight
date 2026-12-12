//! A software pixel canvas: the game draws here, the window shows it.
//! Works without a window, so frames can be drawn and checked in tests.

use crate::font;

/// A colour as 0x00RRGGBB.
pub type Rgb = u32;

/// Makes a colour from red, green and blue.
pub const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// A grid of pixels, row by row from the top-left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<Rgb>,
}

impl Canvas {
    /// A black canvas. Width and height are at least 1.
    pub fn new(width: usize, height: usize) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        Self {
            width,
            height,
            pixels: vec![0; width * height],
        }
    }

    /// Width in pixels.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> usize {
        self.height
    }

    /// All pixels, row by row.
    pub fn pixels(&self) -> &[Rgb] {
        &self.pixels
    }

    /// One pixel; `None` outside the canvas.
    pub fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        self.index(x, y).map(|i| self.pixels[i])
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < self.width && y < self.height).then(|| y * self.width + x)
    }

    /// Fills the whole canvas.
    pub fn clear(&mut self, color: Rgb) {
        self.pixels.fill(color);
    }

    /// Fills a rectangle; parts outside the canvas are skipped, and a
    /// rectangle with no width or height draws nothing.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.clamp(0, self.width as i32);
        let y0 = y.clamp(0, self.height as i32);
        let x1 = x.saturating_add(w).clamp(0, self.width as i32);
        let y1 = y.saturating_add(h).clamp(0, self.height as i32);
        for row in y0..y1 {
            let start = row as usize * self.width;
            self.pixels[start + x0 as usize..start + x1 as usize].fill(color);
        }
    }

    /// Mixes `color` into a rectangle's existing pixels: `alpha` 0 leaves
    /// them, 255 replaces them. For dimming what is behind a panel.
    pub fn shade_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb, alpha: u8) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.clamp(0, self.width as i32) as usize;
        let y0 = y.clamp(0, self.height as i32) as usize;
        let x1 = x.saturating_add(w).clamp(0, self.width as i32) as usize;
        let y1 = y.saturating_add(h).clamp(0, self.height as i32) as usize;
        let a = u32::from(alpha);
        let mix = |under: u32, over: u32, shift: u32| {
            let (u, o) = ((under >> shift) & 0xFF, (over >> shift) & 0xFF);
            ((u * (255 - a) + o * a + 127) / 255) << shift
        };
        for row in y0..y1 {
            for p in &mut self.pixels[row * self.width + x0..row * self.width + x1] {
                *p = mix(*p, color, 16) | mix(*p, color, 8) | mix(*p, color, 0);
            }
        }
    }

    /// Draws a one-pixel rectangle outline.
    pub fn outline_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.fill_rect(x, y, w, 1, color);
        self.fill_rect(x, y + h - 1, w, 1, color);
        self.fill_rect(x, y, 1, h, color);
        self.fill_rect(x + w - 1, y, 1, h, color);
    }

    /// Draws text in the built-in 5x7 font, each font pixel `scale` pixels
    /// wide. Letters are shown in capitals; unknown characters as a box.
    /// Returns the width drawn.
    pub fn text(&mut self, x: i32, y: i32, text: &str, color: Rgb, scale: i32) -> i32 {
        let scale = scale.max(1);
        let mut cx = x;
        for c in text.chars() {
            let glyph = font::glyph(c);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..font::WIDTH {
                    if bits & (1 << (font::WIDTH - 1 - col)) != 0 {
                        self.fill_rect(
                            cx + col as i32 * scale,
                            y + row as i32 * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
            cx += (font::WIDTH as i32 + 1) * scale;
        }
        cx - x
    }

    /// Width `text` would take at `scale`.
    pub fn text_width(text: &str, scale: i32) -> i32 {
        text.chars().count() as i32 * (font::WIDTH as i32 + 1) * scale.max(1)
    }

    /// Copies this canvas into `out` (`out_w` by `out_h`), scaled by a whole
    /// number to fit and centred, with black bars. Nearest-neighbour, so
    /// pixels stay sharp.
    pub fn blit_scaled(&self, out: &mut [Rgb], out_w: usize, out_h: usize) {
        out.fill(0);
        let scale = (out_w / self.width).min(out_h / self.height).max(1);
        let (draw_w, draw_h) = (self.width * scale, self.height * scale);
        let off_x = out_w.saturating_sub(draw_w) / 2;
        let off_y = out_h.saturating_sub(draw_h) / 2;
        for oy in 0..draw_h.min(out_h) {
            let src_row = &self.pixels[(oy / scale) * self.width..][..self.width];
            let dst_row = &mut out[(oy + off_y) * out_w..][..out_w];
            for ox in 0..draw_w.min(out_w - off_x) {
                dst_row[off_x + ox] = src_row[ox / scale];
            }
        }
    }

    /// The canvas as a binary PPM image (`P6`), viewable by most image
    /// tools. For screenshots from tests and headless runs.
    pub fn to_ppm(&self) -> Vec<u8> {
        let mut out = format!("P6\n{} {}\n255\n", self.width, self.height).into_bytes();
        out.reserve(self.pixels.len() * 3);
        for p in &self.pixels {
            out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_clips_to_the_canvas() {
        let mut c = Canvas::new(4, 3);
        c.fill_rect(-2, -2, 4, 4, 7);
        assert_eq!(c.get(0, 0), Some(7));
        assert_eq!(c.get(1, 1), Some(7));
        assert_eq!(c.get(2, 2), Some(0));
        c.fill_rect(3, 2, 100, 100, 9);
        assert_eq!(c.get(3, 2), Some(9));
        c.fill_rect(i32::MAX - 1, 0, i32::MAX, 1, 1); // no overflow panic
        assert_eq!(c.get(5, 0), None);
    }

    #[test]
    fn shade_rect_mixes_and_clips() {
        let mut c = Canvas::new(4, 4);
        c.clear(rgb(200, 100, 0));
        c.shade_rect(2, 2, 10, 10, rgb(0, 0, 0), 128);
        assert_eq!(c.get(0, 0), Some(rgb(200, 100, 0)), "outside untouched");
        assert_eq!(c.get(3, 3), Some(rgb(100, 50, 0)), "half way to black");
        c.shade_rect(0, 0, 1, 1, rgb(10, 20, 30), 255);
        assert_eq!(c.get(0, 0), Some(rgb(10, 20, 30)));
        c.shade_rect(0, 0, -1, 4, rgb(0, 0, 0), 255);
        assert_eq!(c.get(1, 1), Some(rgb(200, 100, 0)));
    }

    #[test]
    fn fill_rect_with_negative_size_draws_nothing() {
        let mut c = Canvas::new(8, 4);
        c.fill_rect(5, 0, -3, 2, 7); // would cover x 2..5 if flipped
        c.fill_rect(1, 3, 2, -2, 7);
        assert!(c.pixels().iter().all(|&p| p == 0));
    }

    #[test]
    fn blit_scales_by_whole_numbers_and_centres() {
        let mut c = Canvas::new(2, 1);
        c.fill_rect(1, 0, 1, 1, 5);
        let (w, h) = (7, 3); // fits scale 3, 1 spare column
        let mut out = vec![9; w * h];
        c.blit_scaled(&mut out, w, h);
        assert_eq!(&out[..w], &[0, 0, 0, 5, 5, 5, 0]);
        assert_eq!(out[2 * w + 4], 5);
    }

    #[test]
    fn blit_into_a_smaller_window_does_not_panic() {
        let c = Canvas::new(10, 10);
        let mut out = vec![0; 3 * 2];
        c.blit_scaled(&mut out, 3, 2);
    }

    #[test]
    fn text_draws_known_glyphs_and_measures() {
        let mut c = Canvas::new(20, 8);
        let w = c.text(0, 0, "1", 3, 1);
        assert_eq!(w, Canvas::text_width("1", 1));
        assert_eq!(c.get(2, 0), Some(3), "top of the 1");
        assert_eq!(c.get(0, 0), Some(0));
    }

    #[test]
    fn ppm_has_header_and_pixels() {
        let mut c = Canvas::new(2, 1);
        c.clear(rgb(1, 2, 3));
        let ppm = c.to_ppm();
        assert!(ppm.starts_with(b"P6\n2 1\n255\n"));
        assert_eq!(&ppm[ppm.len() - 3..], &[1, 2, 3]);
    }
}
