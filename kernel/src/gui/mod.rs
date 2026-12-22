#![allow(unused_imports)]
pub mod apps;
pub mod clipboard;
pub mod desktop;
pub mod login;
pub mod notifications;
pub mod window;
pub mod wm;

pub use clipboard::{copy_text, paste_text};
pub use desktop::{DesktopAction, DesktopShell, DESKTOP};
pub use notifications::{notify, NotifyLevel, NOTIFICATIONS};
pub use window::Window;
pub use wm::{WindowManager, WINDOW_MANAGER};
