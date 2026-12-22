//! HOLA OS Design System 1.0 — Window Manager Engine
//! Multi-window Z-order management, 40px titlebar drag, maximize/restore, minimize, and closing.

extern crate alloc;
use alloc::vec::Vec;
use spin::Mutex;
use super::window::Window;
use crate::graphics::canvas::Canvas;
use crate::graphics::{SCREEN_WIDTH, SCREEN_HEIGHT};
use crate::mouse::MouseEvent;

pub const TOP_BAR_HEIGHT: usize = 28;
pub const DOCK_SAFE_MARGIN: usize = 70;

pub struct WindowManager {
    pub windows: Vec<Window>,
    pub active_workspace: usize,
    next_id: u32,
    active_drag_id: Option<u32>,
    active_resize_id: Option<u32>,
}

impl WindowManager {
    pub const fn new() -> Self {
        Self {
            windows: Vec::new(),
            active_workspace: 1,
            next_id: 1,
            active_drag_id: None,
            active_resize_id: None,
        }
    }

    pub fn create_window(&mut self, title: &str, x: isize, y: isize, width: usize, height: usize) -> u32 {
        let id = self.next_id;
        self.next_id += 1;

        for w in &mut self.windows {
            w.is_focused = false;
        }

        let mut win = Window::new(id, title, x, y, width, height);
        win.workspace = self.active_workspace;
        self.windows.push(win);
        id
    }

    pub fn switch_workspace(&mut self, ws: usize) {
        let target = ws.clamp(1, 4);
        self.active_workspace = target;
        for w in &mut self.windows {
            w.is_focused = false;
        }
        for w in self.windows.iter_mut().rev() {
            if w.workspace == target && !w.is_minimized && w.is_visible {
                w.is_focused = true;
                break;
            }
        }
    }

    pub fn get_window_mut(&mut self, id: u32) -> Option<&mut Window> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    pub fn focus_window(&mut self, id: u32) {
        if let Some(pos) = self.windows.iter().position(|w| w.id == id) {
            let mut win = self.windows.remove(pos);
            for w in &mut self.windows {
                w.is_focused = false;
            }
            win.is_focused = true;
            win.is_minimized = false;
            win.is_visible = true;
            self.windows.push(win);
        }
    }

    pub fn close_window(&mut self, id: u32) {
        self.windows.retain(|w| w.id != id);
        if let Some(top) = self.windows.last_mut() {
            top.is_focused = true;
        }
    }

    pub fn focus_next_window(&mut self) {
        let ws = self.active_workspace;
        let visible_ids: Vec<u32> = self
            .windows
            .iter()
            .filter(|w| w.workspace == ws && w.is_visible && !w.is_minimized)
            .map(|w| w.id)
            .collect();
        if visible_ids.len() > 1 {
            let next_id = visible_ids[0];
            self.focus_window(next_id);
        }
    }

    pub fn close_focused_window(&mut self) {
        let ws = self.active_workspace;
        if let Some(id) = self
            .windows
            .iter()
            .rev()
            .find(|w| w.is_focused && w.workspace == ws)
            .map(|w| w.id)
        {
            self.close_window(id);
        }
    }

    pub fn minimize_window(&mut self, id: u32) {
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            w.is_minimized = true;
            w.is_focused = false;
        }
        for w in self.windows.iter_mut().rev() {
            if !w.is_minimized && w.is_visible {
                w.is_focused = true;
                break;
            }
        }
    }

    pub fn toggle_maximize(&mut self, id: u32) {
        if let Some(w) = self.get_window_mut(id) {
            if w.is_maximized {
                // Restore
                w.x = w.saved_rect.0;
                w.y = w.saved_rect.1;
                w.width = w.saved_rect.2;
                w.height = w.saved_rect.3;
                w.is_maximized = false;
            } else {
                // Maximize within desktop safe area (between Top Bar and Dock)
                w.saved_rect = (w.x, w.y, w.width, w.height);
                w.x = 8;
                w.y = (TOP_BAR_HEIGHT + 4) as isize;
                w.width = SCREEN_WIDTH - 16;
                w.height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - DOCK_SAFE_MARGIN;
                w.is_maximized = true;
            }
            let content_h = w.height.saturating_sub(super::window::TITLEBAR_HEIGHT);
            let new_len = w.width * content_h;
            let fill_col = crate::graphics::color::current_theme().primary_surface.raw();
            w.buffer.resize(new_len, fill_col);
        }
    }

    pub fn handle_mouse_event(&mut self, ev: &MouseEvent) {
        let mx = ev.x as isize;
        let my = ev.y as isize;
        let active_ws = self.active_workspace;

        // 1. Live Window Resizing
        if ev.left_pressed {
            if let Some(res_id) = self.active_resize_id {
                if let Some(win) = self.get_window_mut(res_id) {
                    let new_w = ((mx - win.x).max(260) as usize).min(SCREEN_WIDTH - (win.x.max(0) as usize) - 8);
                    let new_h = ((my - win.y).max(180) as usize).min(SCREEN_HEIGHT - (win.y.max(0) as usize) - DOCK_SAFE_MARGIN);
                    if new_w != win.width || new_h != win.height {
                        win.width = new_w;
                        win.height = new_h;
                        let ch = new_h.saturating_sub(super::window::TITLEBAR_HEIGHT);
                        let fill = crate::graphics::color::current_theme().primary_surface.raw();
                        win.buffer.resize(new_w * ch, fill);
                    }
                }
                return;
            }
            if let Some(drag_id) = self.active_drag_id {
                if let Some(win) = self.get_window_mut(drag_id) {
                    if !win.is_maximized {
                        // Left/Right edge snapping
                        if mx < 16 {
                            win.x = 8;
                            win.y = (TOP_BAR_HEIGHT + 4) as isize;
                            win.width = (SCREEN_WIDTH / 2) - 12;
                            win.height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - DOCK_SAFE_MARGIN;
                            let ch = win.height.saturating_sub(super::window::TITLEBAR_HEIGHT);
                            let fill = crate::graphics::color::current_theme().primary_surface.raw();
                            win.buffer.resize(win.width * ch, fill);
                        } else if mx > (SCREEN_WIDTH as isize - 16) {
                            win.x = (SCREEN_WIDTH / 2 + 4) as isize;
                            win.y = (TOP_BAR_HEIGHT + 4) as isize;
                            win.width = (SCREEN_WIDTH / 2) - 12;
                            win.height = SCREEN_HEIGHT - TOP_BAR_HEIGHT - DOCK_SAFE_MARGIN;
                            let ch = win.height.saturating_sub(super::window::TITLEBAR_HEIGHT);
                            let fill = crate::graphics::color::current_theme().primary_surface.raw();
                            win.buffer.resize(win.width * ch, fill);
                        } else {
                            let new_x = mx - win.drag_offset_x;
                            let new_y = my - win.drag_offset_y;
                            win.x = new_x.clamp(0, (SCREEN_WIDTH - 80) as isize);
                            win.y = new_y.clamp(TOP_BAR_HEIGHT as isize, (SCREEN_HEIGHT - DOCK_SAFE_MARGIN) as isize);
                        }
                    }
                }
                return;
            }
        } else {
            self.active_drag_id = None;
            self.active_resize_id = None;
            for w in &mut self.windows {
                w.is_dragging = false;
            }
        }

        // 2. Mouse Press on Windows (Top-to-Bottom Z-Order, active workspace only)
        if ev.left_pressed && self.active_drag_id.is_none() && self.active_resize_id.is_none() {
            let mut action = None;

            for win in self.windows.iter().rev() {
                if !win.is_visible || win.is_minimized || win.workspace != active_ws {
                    continue;
                }

                if win.close_button_contains(mx, my) {
                    action = Some((win.id, "close"));
                    break;
                } else if win.maximize_button_contains(mx, my) {
                    action = Some((win.id, "maximize"));
                    break;
                } else if win.minimize_button_contains(mx, my) {
                    action = Some((win.id, "minimize"));
                    break;
                } else if win.resize_handle_contains(mx, my) {
                    action = Some((win.id, "resize"));
                    break;
                } else if win.titlebar_contains(mx, my) {
                    action = Some((win.id, "drag"));
                    break;
                } else if win.contains_point(mx, my) {
                    action = Some((win.id, "focus"));
                    break;
                }
            }

            if let Some((id, act)) = action {
                match act {
                    "close" => self.close_window(id),
                    "maximize" => self.toggle_maximize(id),
                    "minimize" => self.minimize_window(id),
                    "resize" => {
                        self.focus_window(id);
                        self.active_resize_id = Some(id);
                    }
                    "drag" => {
                        self.focus_window(id);
                        if let Some(w) = self.get_window_mut(id) {
                            w.is_dragging = true;
                            w.drag_offset_x = mx - w.x;
                            w.drag_offset_y = my - w.y;
                            self.active_drag_id = Some(id);
                        }
                    }
                    "focus" => self.focus_window(id),
                    _ => {}
                }
            }
        }
    }

    pub fn render_windows(&self, target: &mut Canvas) {
        for win in &self.windows {
            if win.workspace == self.active_workspace {
                win.render(target);
            }
        }
    }
}

pub static WINDOW_MANAGER: Mutex<WindowManager> = Mutex::new(WindowManager::new());
