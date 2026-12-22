//! HOLA OS Design System 1.0 — Window Structure and Rendering
//! Implements 40px titlebars, 8px corner radii, 1px borders, and clean commercial window controls.

#![allow(dead_code)]
extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::{current_theme, Color};
use crate::graphics::font::FONT_HEIGHT;

pub const TITLEBAR_HEIGHT: usize = 40;
pub const WINDOW_RADIUS: usize = 8;
pub const BORDER_WIDTH: usize = 1;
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
    pub is_maximized: bool,
    pub is_visible: bool,
    pub is_dragging: bool,
    pub drag_offset_x: isize,
    pub drag_offset_y: isize,
    pub saved_rect: (isize, isize, usize, usize), // For restore from maximize
    pub workspace: usize, // 1..=4
    pub buffer: Vec<u32>, // Content pixel buffer (width * (height - TITLEBAR_HEIGHT))
}

impl Window {
    pub fn new(id: u32, title: &str, x: isize, y: isize, width: usize, height: usize) -> Self {
        let content_h = height.saturating_sub(TITLEBAR_HEIGHT);
        let num_pixels = width * content_h;
        let mut buffer = Vec::with_capacity(num_pixels);
        let theme = current_theme();
        buffer.resize(num_pixels, theme.primary_surface.raw());

        Self {
            id,
            title: String::from(title),
            x,
            y,
            width,
            height,
            is_focused: true,
            is_minimized: false,
            is_maximized: false,
            is_visible: true,
            is_dragging: false,
            drag_offset_x: 0,
            drag_offset_y: 0,
            saved_rect: (x, y, width, height),
            workspace: 1,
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
        let btn_x = self.x + self.width as isize - 28;
        let btn_y = self.y + 13;
        px >= btn_x && px < (btn_x + BTN_SIZE as isize) &&
        py >= btn_y && py < (btn_y + BTN_SIZE as isize)
    }

    pub fn minimize_button_contains(&self, px: isize, py: isize) -> bool {
        if self.is_minimized || !self.is_visible {
            return false;
        }
        let btn_x = self.x + self.width as isize - 72;
        let btn_y = self.y + 13;
        px >= btn_x && px < (btn_x + BTN_SIZE as isize) &&
        py >= btn_y && py < (btn_y + BTN_SIZE as isize)
    }

    pub fn maximize_button_contains(&self, px: isize, py: isize) -> bool {
        if self.is_minimized || !self.is_visible {
            return false;
        }
        let btn_x = self.x + self.width as isize - 50;
        let btn_y = self.y + 13;
        px >= btn_x && px < (btn_x + BTN_SIZE as isize) &&
        py >= btn_y && py < (btn_y + BTN_SIZE as isize)
    }

    pub fn resize_handle_contains(&self, px: isize, py: isize) -> bool {
        if self.is_minimized || !self.is_visible || self.is_maximized {
            return false;
        }
        let rx = self.x + self.width as isize - 16;
        let ry = self.y + self.height as isize - 16;
        px >= rx && px < (self.x + self.width as isize) &&
        py >= ry && py < (self.y + self.height as isize)
    }

    pub fn render(&self, target: &mut Canvas) {
        if self.is_minimized || !self.is_visible {
            return;
        }

        let theme = current_theme();
        let rx = self.x.max(0) as usize;
        let ry = self.y.max(0) as usize;
        let w = self.width;
        let h = self.height;

        // 1. Window Base Card with 8px radius
        target.fill_rounded_rect(rx, ry, w, h, WINDOW_RADIUS, theme.primary_surface);

        // 2. Window Titlebar (40px)
        let titlebar_bg = if self.is_focused {
            theme.secondary_surface
        } else {
            theme.primary_surface
        };
        // Top rounded slice for titlebar
        target.fill_rounded_rect(rx, ry, w, TITLEBAR_HEIGHT, WINDOW_RADIUS, titlebar_bg);
        // Fill square lower part of titlebar to seamlessly meet content
        target.fill_rect(rx, ry + WINDOW_RADIUS, w, TITLEBAR_HEIGHT - WINDOW_RADIUS, titlebar_bg);

        // Subtle 1px separator line under title bar
        target.fill_rect(rx, ry + TITLEBAR_HEIGHT - 1, w, 1, theme.borders);

        // 3. Window 1px Outer Border with 8px radius
        let border_color = if self.is_focused {
            theme.accent
        } else {
            theme.borders
        };
        target.draw_rounded_rect(rx, ry, w, h, WINDOW_RADIUS, border_color);

        // 4. Window Title Text (Centered vertically in 40px bar)
        let text_color = if self.is_focused {
            theme.primary_text
        } else {
            theme.secondary_text
        };
        let title_y = ry + ((TITLEBAR_HEIGHT - FONT_HEIGHT) / 2);
        target.draw_string(rx + 16, title_y, &self.title, text_color, None);

        // 5. Restrained Commercial Window Controls (Close, Max, Min)
        // Close Button [X]
        let close_x = rx + w - 28;
        let close_y = ry + 13;
        target.fill_rounded_rect(close_x, close_y, BTN_SIZE, BTN_SIZE, 3, theme.error);
        target.draw_char(close_x + 3, close_y - 1, 'x', Color::WHITE, None);

        // Maximize Button [+]
        let max_x = rx + w - 50;
        let max_y = ry + 13;
        target.fill_rounded_rect(max_x, max_y, BTN_SIZE, BTN_SIZE, 3, theme.secondary_surface);
        target.draw_rounded_rect(max_x, max_y, BTN_SIZE, BTN_SIZE, 3, theme.borders);
        target.draw_char(max_x + 3, max_y - 1, '+', theme.primary_text, None);

        // Minimize Button [-]
        let min_x = rx + w - 72;
        let min_y = ry + 13;
        target.fill_rounded_rect(min_x, min_y, BTN_SIZE, BTN_SIZE, 3, theme.secondary_surface);
        target.draw_rounded_rect(min_x, min_y, BTN_SIZE, BTN_SIZE, 3, theme.borders);
        target.draw_char(min_x + 3, min_y - 1, '-', theme.primary_text, None);

        // 6. Blit Window Content Buffer below titlebar
        let content_y = ry + TITLEBAR_HEIGHT;
        let content_h = h.saturating_sub(TITLEBAR_HEIGHT);
        target.blit(&self.buffer, w, content_h, rx, content_y);

        // 7. Subtle bottom-right resize grip when not maximized
        if !self.is_maximized {
            let gx = rx + w.saturating_sub(10);
            let gy = ry + h.saturating_sub(10);
            target.draw_line(gx as isize, (gy + 6) as isize, (gx + 6) as isize, gy as isize, theme.borders);
            target.draw_line((gx + 3) as isize, (gy + 6) as isize, (gx + 6) as isize, (gy + 3) as isize, theme.secondary_text);
        }
    }
}
