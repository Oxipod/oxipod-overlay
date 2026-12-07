use thiserror::Error;

/// Errors returned by `oxipod-overlay` and `oxipod-overlayd`.
#[derive(Debug, Error)]
pub enum OverlayError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("core error: {0}")]
    Core(#[from] oxipod_core::CoreError),

    #[error("IPC request failed: {0}")]
    Ipc(String),
}

pub type Result<T> = std::result::Result<T, OverlayError>;
