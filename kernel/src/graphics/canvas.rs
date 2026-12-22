//! 2D Graphics Drawing Engine & Canvas Operations
//! Implements HOLA OS Design System 1.0 geometry, rounded rectangles, gradients, and font blitting.

#![allow(dead_code)]
use super::color::Color;
use super::font::{get_glyph, FONT_WIDTH, FONT_HEIGHT};

pub struct Canvas<'a> {
    pub buffer: &'a mut [u32],
    pub width: usize,
    pub height: usize,
}

impl<'a> Canvas<'a> {
    pub fn new(buffer: &'a mut [u32], width: usize, height: usize) -> Self {
        Self { buffer, width, height }
    }

    #[inline]
    pub fn draw_pixel(&mut self, x: usize, y: usize, color: Color) {
        if x < self.width && y < self.height {
            self.buffer[y * self.width + x] = color.raw();
        }
    }

    #[inline]
    pub fn get_pixel(&self, x: usize, y: usize) -> Color {
        if x < self.width && y < self.height {
            Color(self.buffer[y * self.width + x])
        } else {
            Color::BLACK
        }
    }

    pub fn clear(&mut self, color: Color) {
        let val = color.raw();
        self.buffer.fill(val);
    }

    pub fn fill_rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: Color) {
        if x >= self.width || y >= self.height || w == 0 || h == 0 {
            return;
        }

        let max_x = (x + w).min(self.width);
        let max_y = (y + h).min(self.height);
        let fill_w = max_x - x;
        let val = color.raw();

        for row in y..max_y {
            let start = row * self.width + x;
            self.buffer[start..start + fill_w].fill(val);
        }
    }

    pub fn draw_rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: Color) {
        if w == 0 || h == 0 {
            return;
        }
        self.fill_rect(x, y, w, 1, color);
        self.fill_rect(x, y + h.saturating_sub(1), w, 1, color);
        self.fill_rect(x, y, 1, h, color);
        self.fill_rect(x + w.saturating_sub(1), y, 1, h, color);
    }

    /// Fill a rounded rectangle (e.g. 6px or 8px corner radius)
    pub fn fill_rounded_rect(&mut self, x: usize, y: usize, w: usize, h: usize, r: usize, color: Color) {
        if x >= self.width || y >= self.height || w == 0 || h == 0 {
            return;
        }

        let r = r.min(w / 2).min(h / 2);
        if r == 0 {
            self.fill_rect(x, y, w, h, color);
            return;
        }

        let r_sq = (r * r) as isize;

        // Middle vertical body
        self.fill_rect(x + r, y, w - 2 * r, h, color);
        // Left and right side strips
        self.fill_rect(x, y + r, r, h - 2 * r, color);
        self.fill_rect(x + w - r, y + r, r, h - 2 * r, color);

        // 4 Corner Arcs
        // Top-Left corner
        let tl_cx = (x + r) as isize;
        let tl_cy = (y + r) as isize;
        // Top-Right corner
        let tr_cx = (x + w - r - 1) as isize;
        let tr_cy = (y + r) as isize;
        // Bottom-Left corner
        let bl_cx = (x + r) as isize;
        let bl_cy = (y + h - r - 1) as isize;
        // Bottom-Right corner
        let br_cx = (x + w - r - 1) as isize;
        let br_cy = (y + h - r - 1) as isize;

        for dy in 0..=r as isize {
            for dx in 0..=r as isize {
                let dist_sq = (r as isize - dx) * (r as isize - dx) + (r as isize - dy) * (r as isize - dy);
                if dist_sq <= r_sq {
                    // Top-Left
                    self.draw_pixel((tl_cx - dx) as usize, (tl_cy - dy) as usize, color);
                    // Top-Right
                    self.draw_pixel((tr_cx + dx) as usize, (tr_cy - dy) as usize, color);
                    // Bottom-Left
                    self.draw_pixel((bl_cx - dx) as usize, (bl_cy + dy) as usize, color);
                    // Bottom-Right
                    self.draw_pixel((br_cx + dx) as usize, (br_cy + dy) as usize, color);
                }
            }
        }
    }

    /// Draw a rounded rectangle 1px border
    pub fn draw_rounded_rect(&mut self, x: usize, y: usize, w: usize, h: usize, r: usize, color: Color) {
        if w <= 2 * r || h <= 2 * r {
            self.draw_rect(x, y, w, h, color);
            return;
        }

        // 4 Straight edges
        self.fill_rect(x + r, y, w - 2 * r, 1, color);
        self.fill_rect(x + r, y + h - 1, w - 2 * r, 1, color);
        self.fill_rect(x, y + r, 1, h - 2 * r, color);
        self.fill_rect(x + w - 1, y + r, 1, h - 2 * r, color);

        // Corner outlines
        let r_inner = if r > 1 { ((r - 1) * (r - 1)) as isize } else { 0 };
        let r_outer = (r * r) as isize;

        let tl_cx = (x + r) as isize;
        let tl_cy = (y + r) as isize;
        let tr_cx = (x + w - r - 1) as isize;
        let tr_cy = (y + r) as isize;
        let bl_cx = (x + r) as isize;
        let bl_cy = (y + h - r - 1) as isize;
        let br_cx = (x + w - r - 1) as isize;
        let br_cy = (y + h - r - 1) as isize;

        for dy in 0..=r as isize {
            for dx in 0..=r as isize {
                let dist_sq = (r as isize - dx) * (r as isize - dx) + (r as isize - dy) * (r as isize - dy);
                if dist_sq <= r_outer && dist_sq >= r_inner {
                    self.draw_pixel((tl_cx - dx) as usize, (tl_cy - dy) as usize, color);
                    self.draw_pixel((tr_cx + dx) as usize, (tr_cy - dy) as usize, color);
                    self.draw_pixel((bl_cx - dx) as usize, (bl_cy + dy) as usize, color);
                    self.draw_pixel((br_cx + dx) as usize, (br_cy + dy) as usize, color);
                }
            }
        }
    }

    /// Draw a small filled circle (e.g. for dock activity indicator dot)
    pub fn fill_circle(&mut self, cx: usize, cy: usize, radius: usize, color: Color) {
        let r = radius as isize;
        let r_sq = r * r;

        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy <= r_sq {
                    let px = cx as isize + dx;
                    let py = cy as isize + dy;
                    if px >= 0 && py >= 0 {
                        self.draw_pixel(px as usize, py as usize, color);
                    }
                }
            }
        }
    }

    pub fn draw_line(&mut self, mut x0: isize, mut y0: isize, x1: isize, y1: isize, color: Color) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            if x0 >= 0 && y0 >= 0 && (x0 as usize) < self.width && (y0 as usize) < self.height {
                self.draw_pixel(x0 as usize, y0 as usize, color);
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    pub fn draw_gradient_v(&mut self, x: usize, y: usize, w: usize, h: usize, top: Color, bottom: Color) {
        if x >= self.width || y >= self.height || w == 0 || h == 0 {
            return;
        }

        let max_x = (x + w).min(self.width);
        let max_y = (y + h).min(self.height);
        let fill_w = max_x - x;

        let r1 = ((top.raw() >> 16) & 0xFF) as i32;
        let g1 = ((top.raw() >> 8) & 0xFF) as i32;
        let b1 = (top.raw() & 0xFF) as i32;

        let r2 = ((bottom.raw() >> 16) & 0xFF) as i32;
        let g2 = ((bottom.raw() >> 8) & 0xFF) as i32;
        let b2 = (bottom.raw() & 0xFF) as i32;

        for (i, row) in (y..max_y).enumerate() {
            let factor = if h > 1 { (i as i32 * 256) / (h as i32 - 1) } else { 0 };
            let r = (r1 + ((r2 - r1) * factor) / 256) as u8;
            let g = (g1 + ((g2 - g1) * factor) / 256) as u8;
            let b = (b1 + ((b2 - b1) * factor) / 256) as u8;
            let color = Color::rgb(r, g, b).raw();

            let start = row * self.width + x;
            self.buffer[start..start + fill_w].fill(color);
        }
    }

    pub fn draw_char(&mut self, x: usize, y: usize, c: char, fg: Color, bg: Option<Color>) {
        if x + FONT_WIDTH > self.width || y + FONT_HEIGHT > self.height {
            return;
        }

        let glyph = get_glyph(c);
        for row in 0..FONT_HEIGHT {
            let row_byte = glyph[row];
            for col in 0..FONT_WIDTH {
                let px = x + col;
                let py = y + row;
                if (row_byte & (0x80 >> col)) != 0 {
                    self.draw_pixel(px, py, fg);
                } else if let Some(bg_color) = bg {
                    self.draw_pixel(px, py, bg_color);
                }
            }
        }
    }

    pub fn draw_string(&mut self, mut x: usize, y: usize, text: &str, fg: Color, bg: Option<Color>) {
        for c in text.chars() {
            if c == '\n' {
                break;
            }
            self.draw_char(x, y, c, fg, bg);
            x += FONT_WIDTH;
            if x + FONT_WIDTH > self.width {
                break;
            }
        }
    }

    pub fn blit(&mut self, src: &[u32], src_w: usize, src_h: usize, dst_x: usize, dst_y: usize) {
        if dst_x >= self.width || dst_y >= self.height {
            return;
        }

        let copy_w = (self.width - dst_x).min(src_w);
        let copy_h = (self.height - dst_y).min(src_h);

        for row in 0..copy_h {
            let src_start = row * src_w;
            let dst_start = (dst_y + row) * self.width + dst_x;
            if src_start + copy_w <= src.len() && dst_start + copy_w <= self.buffer.len() {
                self.buffer[dst_start..dst_start + copy_w].copy_from_slice(&src[src_start..src_start + copy_w]);
            }
        }
    }
}
