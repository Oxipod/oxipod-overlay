use oxipod_core::{IpcServer, SocketKind, init_logging};
use oxipod_overlay::OverlayDaemon;
use std::path::PathBuf;
use std::process::ExitCode;
use tracing::{error, info, warn};

fn resolve_panel_binary() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("oxipod-overlay");
        if sibling.is_file() {
            return sibling;
        }
    }
    PathBuf::from("oxipod-overlay")
}

fn main() -> ExitCode {
    init_logging("oxipod_overlay=info,oxipod_overlayd=info");

    let server = match IpcServer::bind(SocketKind::Overlay) {
        Ok(srv) => srv,
        Err(err) => {
            error!("failed to bind overlay.sock: {err}");
            return ExitCode::FAILURE;
        }
    };

    let panel_bin = resolve_panel_binary();
    info!(
        "oxipod-overlayd dormant on {} (panel: {})",
        server.path().display(),
        panel_bin.display()
    );

    let mut daemon = OverlayDaemon::new(panel_bin, Vec::new());

    loop {
        if let Err(err) = server.handle_next(|req| daemon.handle_request(req)) {
            warn!("IPC error on overlay.sock: {err}");
        }
    }
}
