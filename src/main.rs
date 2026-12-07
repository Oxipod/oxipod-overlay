use oxipod_core::init_logging;
use oxipod_overlay::run_overlay_ui;

fn main() {
    init_logging("oxipod_overlay=info");
    run_overlay_ui();
}
