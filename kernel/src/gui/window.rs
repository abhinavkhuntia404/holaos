#![allow(dead_code)]
//! HOLA OS Window Structure and Rendering Engine

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::Color;
use crate::graphics::font::FONT_HEIGHT;

pub const TITLEBAR_HEIGHT: usize = 28;
pub const BORDER_WIDTH: usize = 2;
pub const BTN_SIZE: usize = 14;

pub struct Window {
    pub id: u32,
    pub title: String,
    pub x: isize,
    pub y: isize,
    pub width: usize,
    pub height: usize,
    pub is_focused: bool,
    pub is_minimized: bool,
    pub is_visible: bool,
    pub is_dragging: bool,
    pub drag_offset_x: isize,
    pub drag_offset_y: isize,
    pub buffer: Vec<u32>, // Content pixel buffer (width * (height - TITLEBAR_HEIGHT))
}

impl Window {
    pub fn new(id: u32, title: &str, x: isize, y: isize, width: usize, height: usize) -> Self {
        let content_h = height.saturating_sub(TITLEBAR_HEIGHT);
        let num_pixels = width * content_h;
        let mut buffer = Vec::with_capacity(num_pixels);
        buffer.resize(num_pixels, Color::WIN_BODY_DARK.raw());

        Self {
            id,
            title: String::from(title),
            x,
            y,
            width,
            height,
            is_focused: true,
            is_minimized: false,
            is_visible: true,
            is_dragging: false,
            drag_offset_x: 0,
            drag_offset_y: 0,
            buffer,
        }
    }

    pub fn content_width(&self) -> usize {
        self.width
    }

    pub fn content_height(&self) -> usize {
        self.height.saturating_sub(TITLEBAR_HEIGHT)
    }

    pub fn content_canvas(&mut self) -> Canvas<'_> {
        let cw = self.content_width();
        let ch = self.content_height();
        Canvas::new(&mut self.buffer, cw, ch)
    }

    pub fn contains_point(&self, px: isize, py: isize) -> bool {
        if self.is_minimized || !self.is_visible {
            return false;
        }
        px >= self.x && px < (self.x + self.width as isize) &&
        py >= self.y && py < (self.y + self.height as isize)
    }

    pub fn titlebar_contains(&self, px: isize, py: isize) -> bool {
        if self.is_minimized || !self.is_visible {
            return false;
        }
        px >= self.x && px < (self.x + self.width as isize) &&
        py >= self.y && py < (self.y + TITLEBAR_HEIGHT as isize)
    }

    pub fn close_button_contains(&self, px: isize, py: isize) -> bool {
        if self.is_minimized || !self.is_visible {
            return false;
        }
        let btn_x = self.x + self.width as isize - 22;
        let btn_y = self.y + 7;
        px >= btn_x && px < (btn_x + BTN_SIZE as isize) &&
        py >= btn_y && py < (btn_y + BTN_SIZE as isize)
    }

    pub fn minimize_button_contains(&self, px: isize, py: isize) -> bool {
        if self.is_minimized || !self.is_visible {
            return false;
        }
        let btn_x = self.x + self.width as isize - 42;
        let btn_y = self.y + 7;
        px >= btn_x && px < (btn_x + BTN_SIZE as isize) &&
        py >= btn_y && py < (btn_y + BTN_SIZE as isize)
    }

    pub fn render(&self, target: &mut Canvas) {
        if self.is_minimized || !self.is_visible {
            return;
        }

        let wx = self.x;
        let wy = self.y;
        let w = self.width;
        let h = self.height;

        if wx < 0 || wy < 0 {
            // Window positioned partially offscreen
        }

        let rx = wx.max(0) as usize;
        let ry = wy.max(0) as usize;

        // 1. Window Outer Border & Drop Shadow effect
        let border_col = if self.is_focused {
            Color::WIN_BORDER_ACTIVE
        } else {
            Color::WIN_BORDER
        };
        target.draw_rect(rx, ry, w, h, border_col);

        // 2. Title Bar Gradient
        let (title_top, title_bottom) = if self.is_focused {
            (Color::WIN_TITLE_ACTIVE, Color::rgb(29, 78, 216))
        } else {
            (Color::WIN_TITLE_INACTIVE, Color::rgb(51, 65, 85))
        };
        target.draw_gradient_v(rx + 1, ry + 1, w - 2, TITLEBAR_HEIGHT - 1, title_top, title_bottom);

        // 3. Title String
        let title_y = ry + ((TITLEBAR_HEIGHT - FONT_HEIGHT) / 2);
        target.draw_string(rx + 10, title_y, &self.title, Color::TEXT_PRIMARY, None);

        // 4. Window Action Controls (Close [X] and Minimize [-])
        let close_x = rx + w - 22;
        let close_y = ry + 7;
        target.fill_rect(close_x, close_y, BTN_SIZE, BTN_SIZE, Color::BTN_CLOSE);
        // Draw crisp 'x' inside close button
        target.draw_char(close_x + 3, close_y - 1, 'x', Color::WHITE, None);

        let min_x = rx + w - 42;
        let min_y = ry + 7;
        target.fill_rect(min_x, min_y, BTN_SIZE, BTN_SIZE, Color::BTN_MINIMIZE);
        // Draw crisp '-' inside minimize button
        target.draw_char(min_x + 3, min_y - 1, '-', Color::WHITE, None);

        // 5. Blit Window Content Buffer
        let content_y = ry + TITLEBAR_HEIGHT;
        let content_h = h.saturating_sub(TITLEBAR_HEIGHT);
        target.blit(&self.buffer, w, content_h, rx, content_y);
    }
}
