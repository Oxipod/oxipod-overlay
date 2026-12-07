use crate::error::Result;
use oxipod_core::{IpcClient, OverlayRequest, OverlayResponse, SocketKind, WmRequest, WmResponse};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;
use tracing::{info, warn};

/// Dormant daemon managing the on-demand `oxipod-overlay` UI process.
///
/// While hidden, `OverlayDaemon` holds zero `gpui` windows and zero Vulkan/VRAM allocations.
pub struct OverlayDaemon {
    panel_bin: PathBuf,
    panel_args: Vec<String>,
    child: Option<Child>,
}

impl OverlayDaemon {
    /// Creates a daemon that spawns `panel_bin` when the overlay is shown.
    pub fn new(panel_bin: impl Into<PathBuf>, panel_args: Vec<String>) -> Self {
        Self {
            panel_bin: panel_bin.into(),
            panel_args,
            child: None,
        }
    }

    /// Reaps any exited child process and returns whether the overlay is currently visible.
    pub fn is_visible(&mut self) -> bool {
        if let Some(child) = self.child.as_mut() {
            match child.try_wait() {
                Ok(Some(_)) | Err(_) => {
                    self.child = None;
                    false
                }
                Ok(None) => true,
            }
        } else {
            false
        }
    }

    /// Spawns the `gpui` panel process if it is not already running.
    pub fn show(&mut self) -> Result<bool> {
        if self.is_visible() {
            return Ok(true);
        }
        let child = Command::new(&self.panel_bin)
            .args(&self.panel_args)
            .spawn()?;
        info!(
            "spawned overlay UI process pid={} ({})",
            child.id(),
            self.panel_bin.display()
        );
        self.child = Some(child);
        Ok(true)
    }

    /// Cleanly closes the overlay process (`SIGTERM` -> `SIGKILL` fallback) so all VRAM is freed.
    pub fn hide(&mut self) -> Result<bool> {
        if let Some(mut child) = self.child.take() {
            let pid = child.id() as libc::pid_t;
            // SAFETY: `pid` is an active child process owned by `OverlayDaemon` and not yet waited on.
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
            for _ in 0..10 {
                if child.try_wait()?.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            if child.try_wait()?.is_none() {
                warn!("overlay UI pid={pid} did not exit on SIGTERM; sending SIGKILL");
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        if let Ok(mut client) = IpcClient::connect(SocketKind::Wm) {
            let _ = client.set_timeout(Some(Duration::from_millis(300)));
            let _ = client.request::<_, WmResponse>(&WmRequest::HideOverlay);
        }
        Ok(false)
    }

    /// Handles a single [`OverlayRequest`] received over `overlay.sock`.
    pub fn handle_request(&mut self, request: OverlayRequest) -> OverlayResponse {
        match request {
            OverlayRequest::Show => match self.show() {
                Ok(v) => OverlayResponse::Visible(v),
                Err(err) => OverlayResponse::Error(err.to_string()),
            },
            OverlayRequest::Hide => match self.hide() {
                Ok(v) => OverlayResponse::Visible(v),
                Err(err) => OverlayResponse::Error(err.to_string()),
            },
            OverlayRequest::Toggle => {
                let res = if self.is_visible() {
                    self.hide()
                } else {
                    self.show()
                };
                match res {
                    Ok(v) => OverlayResponse::Visible(v),
                    Err(err) => OverlayResponse::Error(err.to_string()),
                }
            }
            OverlayRequest::GetState => OverlayResponse::Visible(self.is_visible()),
        }
    }
}

impl Drop for OverlayDaemon {
    fn drop(&mut self) {
        let _ = self.hide();
    }
}
