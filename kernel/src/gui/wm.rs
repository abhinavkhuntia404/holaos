//! HOLA OS Window Manager (WM)
//! Manages Z-ordered windows, mouse dragging, focusing, minimize, and closing

extern crate alloc;
use alloc::vec::Vec;
use spin::Mutex;
use super::window::Window;
use crate::graphics::canvas::Canvas;
use crate::graphics::{SCREEN_WIDTH, SCREEN_HEIGHT};
use crate::mouse::MouseEvent;

pub struct WindowManager {
    pub windows: Vec<Window>,
    next_id: u32,
    active_drag_id: Option<u32>,
}

impl WindowManager {
    pub const fn new() -> Self {
        Self {
            windows: Vec::new(),
            next_id: 1,
            active_drag_id: None,
        }
    }

    pub fn create_window(&mut self, title: &str, x: isize, y: isize, width: usize, height: usize) -> u32 {
        let id = self.next_id;
        self.next_id += 1;

        // Unfocus previous windows
        for w in &mut self.windows {
            w.is_focused = false;
        }

        let win = Window::new(id, title, x, y, width, height);
        self.windows.push(win);
        id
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
            self.windows.push(win); // Top of Z-stack
        }
    }

    pub fn close_window(&mut self, id: u32) {
        self.windows.retain(|w| w.id != id);
        // Focus the new top window if available
        if let Some(top) = self.windows.last_mut() {
            top.is_focused = true;
        }
    }

    pub fn minimize_window(&mut self, id: u32) {
        if let Some(w) = self.windows.iter_mut().find(|w| w.id == id) {
            w.is_minimized = true;
            w.is_focused = false;
        }
        // Focus next visible top window
        for w in self.windows.iter_mut().rev() {
            if !w.is_minimized && w.is_visible {
                w.is_focused = true;
                break;
            }
        }
    }

    pub fn handle_mouse_event(&mut self, ev: &MouseEvent) {
        let mx = ev.x as isize;
        let my = ev.y as isize;

        // 1. Mouse Dragging Update
        if ev.left_pressed {
            if let Some(drag_id) = self.active_drag_id {
                if let Some(win) = self.get_window_mut(drag_id) {
                    let new_x = mx - win.drag_offset_x;
                    let new_y = my - win.drag_offset_y;
                    // Clamp to visible desktop area (above taskbar)
                    win.x = new_x.clamp(-((win.width as isize) - 50), (SCREEN_WIDTH - 50) as isize);
                    win.y = new_y.clamp(0, (SCREEN_HEIGHT - 70) as isize);
                }
                return;
            }
        } else {
            // Left button released: end dragging
            self.active_drag_id = None;
            for w in &mut self.windows {
                w.is_dragging = false;
            }
        }

        // 2. Mouse Press / Click Inspection (Top to Bottom Z-Order)
        if ev.left_pressed && self.active_drag_id.is_none() {
            let mut clicked_win_id = None;
            let mut clicked_close = false;
            let mut clicked_minimize = false;
            let mut clicked_titlebar = false;

            for win in self.windows.iter().rev() {
                if !win.is_visible || win.is_minimized {
                    continue;
                }

                if win.close_button_contains(mx, my) {
                    clicked_win_id = Some(win.id);
                    clicked_close = true;
                    break;
                } else if win.minimize_button_contains(mx, my) {
                    clicked_win_id = Some(win.id);
                    clicked_minimize = true;
                    break;
                } else if win.titlebar_contains(mx, my) {
                    clicked_win_id = Some(win.id);
                    clicked_titlebar = true;
                    break;
                } else if win.contains_point(mx, my) {
                    clicked_win_id = Some(win.id);
                    break;
                }
            }

            if let Some(id) = clicked_win_id {
                if clicked_close {
                    self.close_window(id);
                } else if clicked_minimize {
                    self.minimize_window(id);
                } else {
                    self.focus_window(id);
                    if clicked_titlebar {
                        if let Some(w) = self.get_window_mut(id) {
                            w.is_dragging = true;
                            w.drag_offset_x = mx - w.x;
                            w.drag_offset_y = my - w.y;
                            self.active_drag_id = Some(id);
                        }
                    }
                }
            }
        }
    }

    pub fn render_windows(&self, target: &mut Canvas) {
        for win in &self.windows {
            win.render(target);
        }
    }
}

pub static WINDOW_MANAGER: Mutex<WindowManager> = Mutex::new(WindowManager::new());
