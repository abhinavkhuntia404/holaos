//! HOLA OS Design System 1.0 — Native System Monitor Application
//! Live kernel telemetry: CPU ticks, physical PMM memory pools, 16MB heap, and active scheduler task table.

#![allow(dead_code)]
extern crate alloc;
use alloc::format;
use crate::graphics::canvas::Canvas;
use crate::graphics::color::current_theme;
use crate::graphics::font::FONT_HEIGHT;
use crate::memory::pmm::{PMM, PAGE_SIZE};
use crate::task::{SCHEDULER, ProcessState, ExecutionRing};
use crate::arch::x86_64::idt;
use super::super::window::TITLEBAR_HEIGHT;

pub struct SystemMonitorApp {
    pub window_id: u32,
}

impl SystemMonitorApp {
    pub fn new(window_id: u32) -> Self {
        Self { window_id }
    }

    pub fn render_to_buffer(&self, buffer: &mut [u32], win_w: usize, win_h: usize) {
        let content_h = win_h.saturating_sub(TITLEBAR_HEIGHT);
        let mut canvas = Canvas::new(buffer, win_w, content_h);
        let theme = current_theme();

        canvas.clear(theme.primary_surface);

        let mut y = 14;

        // Title Header
        canvas.draw_string(16, y, "HOLA System Performance & Resource Monitor", theme.primary_text, None);
        y += FONT_HEIGHT + 8;
        canvas.fill_rect(16, y, win_w - 32, 1, theme.borders);
        y += 12;

        // 1. Memory Pool Telemetry (PMM + Heap)
        let pmm = PMM.lock();
        let total_frames = pmm.total_frames();
        let alloc_frames = pmm.allocated_frames();
        let free_frames = pmm.free_frames();
        drop(pmm);

        let free_mb = (free_frames * PAGE_SIZE) / (1024 * 1024);
        let alloc_mb = (alloc_frames * PAGE_SIZE) / (1024 * 1024);

        canvas.draw_string(16, y, "[ Physical Memory Pools ]", theme.accent, None);
        y += FONT_HEIGHT + 4;

        let mem_line = format!("Physical RAM: 127 MiB ({} frames)  |  PMM: {} MiB Used, {} MiB Free", total_frames, alloc_mb, free_mb);
        canvas.draw_string(24, y, &mem_line, theme.primary_text, None);
        y += FONT_HEIGHT + 4;

        let heap_line = format!("Kernel Heap: 16 MiB Allocated  |  Base: 0x{:08X}", crate::memory::HEAP_START);
        canvas.draw_string(24, y, &heap_line, theme.secondary_text, None);
        y += FONT_HEIGHT + 8;

        // Visual Memory Usage Bar
        let bar_w = win_w - 48;
        let bar_h = 14;
        canvas.fill_rounded_rect(24, y, bar_w, bar_h, 4, theme.secondary_surface);
        canvas.draw_rounded_rect(24, y, bar_w, bar_h, 4, theme.borders);

        // Fill proportion (16MB out of 127MB = ~12%)
        let used_w = (bar_w * 16) / 127;
        canvas.fill_rounded_rect(24, y, used_w.max(6), bar_h, 4, theme.accent);
        y += bar_h + 16;

        // 2. CPU & Scheduler Task Table
        canvas.fill_rect(16, y, win_w - 32, 1, theme.borders);
        y += 10;

        let ticks = unsafe { idt::TIMER_TICKS };
        let cpu_line = format!("[ CPU Scheduling — Intel 8254 PIT @ 100 Hz (Cumulative Ticks: {}) ]", ticks);
        canvas.draw_string(16, y, &cpu_line, theme.accent, None);
        y += FONT_HEIGHT + 8;

        // Table Header
        canvas.fill_rounded_rect(16, y, win_w - 32, 24, 4, theme.secondary_surface);
        canvas.draw_string(24, y + 4, "PID   RING    STATE       PRIO     TICKS   COMMAND", theme.secondary_text, None);
        y += 28;

        let sched = SCHEDULER.lock();
        let procs = sched.list_processes();
        drop(sched);

        for (pid, name, state, ring, prio, runtime) in procs {
            let ring_str = match ring {
                ExecutionRing::Ring0Kernel => "Ring0",
                ExecutionRing::Ring3User => "Ring3",
            };
            let state_str = match state {
                ProcessState::Created => "Created  ",
                ProcessState::Ready => "Ready    ",
                ProcessState::Running => "Running  ",
                ProcessState::Blocked(_) => "Blocked  ",
                ProcessState::Terminated => "Complete ",
            };

            let row_line = format!("{:>3}   {}   {}   {:>4}   {:>7}   [{}]", pid, ring_str, state_str, prio, runtime, name);
            canvas.draw_string(24, y, &row_line, theme.primary_text, None);
            y += FONT_HEIGHT + 4;
        }
    }
}
