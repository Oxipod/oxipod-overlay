# oxipod-overlay

Standalone SteamOS Quick Access-style `gpui` overlay and dormant daemon (`oxipod-overlayd`) for **Oxipod**.

## Architecture

- **`oxipod-overlayd`**: Dormant daemon listening on `overlay.sock` (`0` MB VRAM while hidden — initializes no `gpui` or Vulkan context until opened). Spawns `oxipod-overlay` on demand and terminates it cleanly on hide.
- **`oxipod-overlay`**: Controller- and keyboard-navigable `360px` right-edge `gpui` Quick Access drawer featuring:
  - **Exit Game** (`StopActiveGame` via `launcher.sock`)
  - **Audio Volume & Mute** (`sys.sock`)
  - **Display Brightness** (`sys.sock`)
  - **Live Telemetry** (`CPU`, `RAM`, `Temperature` via `sys.sock`)
  - **Wi-Fi & Bluetooth** quick controls (`sys.sock`)
  - **Power Profile** selector (`powersave` / `balanced` / `performance`)
  - **Switch to Development Mode** (`boot.sock`)
  - **Power Actions** (`Suspend`, `Reboot`, `Shutdown`)

## Internal Dependencies

- `oxipod-core`
- `oxipod-sys`

## Build & Test

Requires X11/Vulkan runtime libraries (`libxcb`, `libxkbcommon-x11`, `libfreetype`, `libvulkan`).

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

`GPL-3.0-only` — see [LICENSE](LICENSE).
