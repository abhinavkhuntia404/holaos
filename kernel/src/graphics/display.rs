//! Hardware Display & Double Buffering Subsystem

use spin::Mutex;
use super::canvas::Canvas;
use super::color::Color;
use crate::arch::x86_64::bga::{self, FramebufferConfig, FRAMEBUFFER_INFO};

pub const SCREEN_WIDTH: usize = 1024;
pub const SCREEN_HEIGHT: usize = 768;
pub const TOTAL_PIXELS: usize = SCREEN_WIDTH * SCREEN_HEIGHT;

// Dedicated physical memory address for the 3.14 MiB back buffer (32 MiB boundary)
pub const BACK_BUFFER_PHYS_ADDR: usize = 0x0200_0000;

pub struct DisplayManager {
    pub is_initialized: bool,
    pub config: FramebufferConfig,
}

impl DisplayManager {
    pub const fn new() -> Self {
        Self {
            is_initialized: false,
            config: FramebufferConfig {
                base_address: 0xFD00_0000,
                width: SCREEN_WIDTH,
                height: SCREEN_HEIGHT,
                bpp: 32,
                pitch: SCREEN_WIDTH * 4,
            },
        }
    }

    pub fn init(&mut self) -> Result<(), &'static str> {
        let cfg = bga::init_framebuffer(SCREEN_WIDTH, SCREEN_HEIGHT, 32)?;
        self.config = cfg;
        self.is_initialized = true;

        // Clear the backbuffer to a deep dark blue
        let slice = self.backbuffer_slice_mut();
        slice.fill(Color::DESKTOP_BG_DARK.raw());

        // Initial present
        self.present();

        Ok(())
    }

    #[inline]
    pub fn backbuffer_slice_mut(&mut self) -> &'static mut [u32] {
        unsafe {
            core::slice::from_raw_parts_mut(BACK_BUFFER_PHYS_ADDR as *mut u32, TOTAL_PIXELS)
        }
    }

    pub fn canvas(&mut self) -> Canvas<'static> {
        let slice = self.backbuffer_slice_mut();
        Canvas::new(slice, SCREEN_WIDTH, SCREEN_HEIGHT)
    }

    /// Present the back buffer to the physical hardware Linear Frame Buffer (LFB)
    /// Performs a high-speed memory copy using fast 64-bit quadword block transfers
    pub fn present(&self) {
        if !self.is_initialized {
            return;
        }

        let fb_addr = unsafe { FRAMEBUFFER_INFO.base_address };
        if fb_addr == 0 {
            return;
        }

        unsafe {
            let src = BACK_BUFFER_PHYS_ADDR as *const u64;
            let dst = fb_addr as *mut u64;
            // 786,432 u32 pixels = 393,216 u64 quadwords
            let quadwords = TOTAL_PIXELS / 2;
            core::ptr::copy_nonoverlapping(src, dst, quadwords);
        }
    }
}

pub static DISPLAY: Mutex<DisplayManager> = Mutex::new(DisplayManager::new());

pub fn init_display() -> Result<(), &'static str> {
    DISPLAY.lock().init()
}
