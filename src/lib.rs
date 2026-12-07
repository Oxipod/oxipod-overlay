//! Dormant Quick Access overlay daemon and on-demand `gpui` UI for Oxipod.

pub mod daemon;
pub mod error;
pub mod state;
pub mod ui;

pub use daemon::OverlayDaemon;
pub use error::{OverlayError, Result};
pub use state::{IpcOverlayBackend, OverlayActionOutcome, OverlayBackend, OverlayState, QuickItem};
pub use ui::run_overlay_ui;
