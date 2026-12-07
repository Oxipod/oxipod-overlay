use crate::error::{OverlayError, Result};
use oxipod_core::{
    ActiveGame, AudioState, BluetoothDevice, BootRequest, BootResponse, IpcClient, LauncherRequest,
    LauncherResponse, PowerAction, PowerProfile, SocketKind, SysRequest, SysResponse, SystemMode,
    TelemetrySnapshot, WifiNetwork, WmRequest, WmResponse,
};
use std::time::Duration;

/// IPC backend interface used by the Quick Access overlay UI.
pub trait OverlayBackend: Send + Sync {
    fn active_game(&self) -> Option<ActiveGame>;
    fn stop_active_game(&self) -> Result<()>;
    fn audio_state(&self) -> Result<AudioState>;
    fn set_volume(&self, percent: u8) -> Result<AudioState>;
    fn set_muted(&self, muted: bool) -> Result<AudioState>;
    fn brightness(&self) -> Result<Option<u8>>;
    fn set_brightness(&self, percent: u8) -> Result<()>;
    fn telemetry(&self) -> Result<TelemetrySnapshot>;
    fn scan_wifi(&self) -> Result<Vec<WifiNetwork>>;
    fn list_bluetooth(&self) -> Result<Vec<BluetoothDevice>>;
    fn set_bluetooth_connected(&self, address: &str, connect: bool) -> Result<()>;
    fn power_profile(&self) -> Result<PowerProfile>;
    fn set_power_profile(&self, profile: PowerProfile) -> Result<()>;
    fn trigger_power_action(&self, action: PowerAction) -> Result<()>;
    fn switch_to_dev_mode(&self) -> Result<()>;
    fn notify_overlay_hidden(&self);
}

/// Real Unix-socket IPC backend communicating with `sys.sock`, `launcher.sock`, `boot.sock`, and `wm.sock`.
#[derive(Debug, Default, Clone, Copy)]
pub struct IpcOverlayBackend;

impl IpcOverlayBackend {
    fn request_sys(req: &SysRequest) -> Result<SysResponse> {
        let mut client = IpcClient::connect(SocketKind::Sys)?;
        client.set_timeout(Some(Duration::from_secs(2)))?;
        let resp: SysResponse = client.request(req)?;
        if let SysResponse::Error(msg) = resp {
            return Err(OverlayError::Ipc(msg));
        }
        Ok(resp)
    }
}

impl OverlayBackend for IpcOverlayBackend {
    fn active_game(&self) -> Option<ActiveGame> {
        let mut client = IpcClient::connect(SocketKind::Launcher).ok()?;
        let _ = client.set_timeout(Some(Duration::from_millis(500)));
        match client
            .request::<_, LauncherResponse>(&LauncherRequest::GetActiveGame)
            .ok()?
        {
            LauncherResponse::ActiveGame(game) => game,
            _ => None,
        }
    }

    fn stop_active_game(&self) -> Result<()> {
        let mut client = IpcClient::connect(SocketKind::Launcher)?;
        client.set_timeout(Some(Duration::from_secs(3)))?;
        match client.request::<_, LauncherResponse>(&LauncherRequest::StopActiveGame)? {
            LauncherResponse::Ok => Ok(()),
            LauncherResponse::Error(msg) => Err(OverlayError::Ipc(msg)),
            other => Err(OverlayError::Ipc(format!(
                "unexpected launcher reply: {other:?}"
            ))),
        }
    }

    fn audio_state(&self) -> Result<AudioState> {
        match Self::request_sys(&SysRequest::GetAudio)? {
            SysResponse::Audio(state) => Ok(state),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn set_volume(&self, percent: u8) -> Result<AudioState> {
        match Self::request_sys(&SysRequest::SetVolume {
            volume_percent: percent.min(100),
        })? {
            SysResponse::Audio(state) => Ok(state),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn set_muted(&self, muted: bool) -> Result<AudioState> {
        match Self::request_sys(&SysRequest::SetMuted { muted })? {
            SysResponse::Audio(state) => Ok(state),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn brightness(&self) -> Result<Option<u8>> {
        match Self::request_sys(&SysRequest::GetBrightness)? {
            SysResponse::Brightness(val) => Ok(val),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn set_brightness(&self, percent: u8) -> Result<()> {
        match Self::request_sys(&SysRequest::SetBrightness {
            percent: percent.min(100),
        })? {
            SysResponse::Ok => Ok(()),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn telemetry(&self) -> Result<TelemetrySnapshot> {
        match Self::request_sys(&SysRequest::GetTelemetry)? {
            SysResponse::Telemetry(snapshot) => Ok(snapshot),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn scan_wifi(&self) -> Result<Vec<WifiNetwork>> {
        match Self::request_sys(&SysRequest::ScanWifi)? {
            SysResponse::WifiNetworks(nets) => Ok(nets),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn list_bluetooth(&self) -> Result<Vec<BluetoothDevice>> {
        match Self::request_sys(&SysRequest::ListBluetooth)? {
            SysResponse::BluetoothDevices(devs) => Ok(devs),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn set_bluetooth_connected(&self, address: &str, connect: bool) -> Result<()> {
        let req = if connect {
            SysRequest::ConnectBluetooth {
                address: address.to_string(),
            }
        } else {
            SysRequest::DisconnectBluetooth {
                address: address.to_string(),
            }
        };
        match Self::request_sys(&req)? {
            SysResponse::Ok => Ok(()),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn power_profile(&self) -> Result<PowerProfile> {
        match Self::request_sys(&SysRequest::GetPowerProfile)? {
            SysResponse::PowerProfile(profile) => Ok(profile),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn set_power_profile(&self, profile: PowerProfile) -> Result<()> {
        match Self::request_sys(&SysRequest::SetPowerProfile { profile })? {
            SysResponse::Ok => Ok(()),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn trigger_power_action(&self, action: PowerAction) -> Result<()> {
        match Self::request_sys(&SysRequest::TriggerPowerAction { action })? {
            SysResponse::Ok => Ok(()),
            other => Err(OverlayError::Ipc(format!(
                "unexpected sys reply: {other:?}"
            ))),
        }
    }

    fn switch_to_dev_mode(&self) -> Result<()> {
        let mut client = IpcClient::connect(SocketKind::Boot)?;
        client.set_timeout(Some(Duration::from_secs(5)))?;
        match client.request::<_, BootResponse>(&BootRequest::SwitchMode {
            mode: SystemMode::Development,
        })? {
            BootResponse::Mode(_) | BootResponse::Ok => Ok(()),
            BootResponse::Error(msg) => Err(OverlayError::Ipc(msg)),
            other => Err(OverlayError::Ipc(format!(
                "unexpected boot reply: {other:?}"
            ))),
        }
    }

    fn notify_overlay_hidden(&self) {
        if let Ok(mut client) = IpcClient::connect(SocketKind::Wm) {
            let _ = client.set_timeout(Some(Duration::from_millis(400)));
            let _ = client.request::<_, WmResponse>(&WmRequest::HideOverlay);
        }
    }
}

/// Interactive items inside the SteamOS-inspired Quick Access drawer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickItem {
    ExitGame,
    Volume,
    Brightness,
    Wifi,
    Bluetooth,
    PowerProfile,
    SwitchToDevMode,
    Suspend,
    Reboot,
    Shutdown,
}

impl QuickItem {
    pub const ALL: [QuickItem; 10] = [
        QuickItem::ExitGame,
        QuickItem::Volume,
        QuickItem::Brightness,
        QuickItem::Wifi,
        QuickItem::Bluetooth,
        QuickItem::PowerProfile,
        QuickItem::SwitchToDevMode,
        QuickItem::Suspend,
        QuickItem::Reboot,
        QuickItem::Shutdown,
    ];
}

/// Outcome of executing an action in [`OverlayState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayActionOutcome {
    StayOpen,
    CloseOverlay,
}

/// Pure, testable controller state for the Quick Access overlay.
pub struct OverlayState {
    backend: Box<dyn OverlayBackend>,
    pub selected_index: usize,
    pub active_game: Option<ActiveGame>,
    pub audio: AudioState,
    pub brightness: Option<u8>,
    pub telemetry: Option<TelemetrySnapshot>,
    pub wifi_networks: Vec<WifiNetwork>,
    pub bluetooth_devices: Vec<BluetoothDevice>,
    pub power_profile: PowerProfile,
    pub confirm_power: Option<PowerAction>,
    pub status_message: Option<String>,
}

impl OverlayState {
    /// Creates an [`OverlayState`] and performs a best-effort initial refresh.
    pub fn new(backend: Box<dyn OverlayBackend>) -> Self {
        let mut state = Self {
            backend,
            selected_index: 0,
            active_game: None,
            audio: AudioState {
                volume_percent: 50,
                muted: false,
                active_sink: None,
            },
            brightness: None,
            telemetry: None,
            wifi_networks: Vec::new(),
            bluetooth_devices: Vec::new(),
            power_profile: PowerProfile::Balanced,
            confirm_power: None,
            status_message: None,
        };
        state.refresh();
        state
    }

    /// Refreshes audio, brightness, telemetry, Wi-Fi, Bluetooth, active game, and power profile.
    pub fn refresh(&mut self) {
        self.active_game = self.backend.active_game();
        if let Ok(audio) = self.backend.audio_state() {
            self.audio = audio;
        }
        if let Ok(bright) = self.backend.brightness() {
            self.brightness = bright;
        }
        if let Ok(tel) = self.backend.telemetry() {
            self.telemetry = Some(tel);
        }
        if let Ok(wifi) = self.backend.scan_wifi() {
            self.wifi_networks = wifi;
        }
        if let Ok(bt) = self.backend.list_bluetooth() {
            self.bluetooth_devices = bt;
        }
        if let Ok(profile) = self.backend.power_profile() {
            self.power_profile = profile;
        }
    }

    /// Returns the currently focused [`QuickItem`].
    pub fn focused_item(&self) -> QuickItem {
        QuickItem::ALL[self.selected_index]
    }

    /// Moves vertical selection up, wrapping around.
    pub fn move_up(&mut self) {
        self.confirm_power = None;
        let len = QuickItem::ALL.len();
        self.selected_index = if self.selected_index == 0 {
            len - 1
        } else {
            self.selected_index - 1
        };
    }

    /// Moves vertical selection down, wrapping around.
    pub fn move_down(&mut self) {
        self.confirm_power = None;
        self.selected_index = (self.selected_index + 1) % QuickItem::ALL.len();
    }

    /// Adjusts the focused slider/selector (`delta` is `-1` or `+1`).
    pub fn adjust(&mut self, delta: i8) {
        match self.focused_item() {
            QuickItem::Volume => {
                let next = (i16::from(self.audio.volume_percent) + i16::from(delta) * 5)
                    .clamp(0, 100) as u8;
                match self.backend.set_volume(next) {
                    Ok(state) => self.audio = state,
                    Err(err) => self.status_message = Some(err.to_string()),
                }
            }
            QuickItem::Brightness => {
                let current = self.brightness.unwrap_or(80);
                let next = (i16::from(current) + i16::from(delta) * 5).clamp(5, 100) as u8;
                match self.backend.set_brightness(next) {
                    Ok(()) => self.brightness = Some(next),
                    Err(err) => self.status_message = Some(err.to_string()),
                }
            }
            QuickItem::PowerProfile => {
                let next = cycle_power_profile(self.power_profile, delta >= 0);
                match self.backend.set_power_profile(next) {
                    Ok(()) => self.power_profile = next,
                    Err(err) => self.status_message = Some(err.to_string()),
                }
            }
            _ => {}
        }
    }

    /// Activates the focused item (Enter / Gamepad A).
    pub fn activate(&mut self) -> OverlayActionOutcome {
        match self.focused_item() {
            QuickItem::ExitGame => {
                if let Err(err) = self.backend.stop_active_game() {
                    self.status_message = Some(err.to_string());
                    OverlayActionOutcome::StayOpen
                } else {
                    self.backend.notify_overlay_hidden();
                    OverlayActionOutcome::CloseOverlay
                }
            }
            QuickItem::Volume => match self.backend.set_muted(!self.audio.muted) {
                Ok(state) => {
                    self.audio = state;
                    OverlayActionOutcome::StayOpen
                }
                Err(err) => {
                    self.status_message = Some(err.to_string());
                    OverlayActionOutcome::StayOpen
                }
            },
            QuickItem::Brightness => {
                self.adjust(1);
                OverlayActionOutcome::StayOpen
            }
            QuickItem::Wifi => {
                match self.backend.scan_wifi() {
                    Ok(nets) => {
                        self.wifi_networks = nets;
                        let connected = self
                            .wifi_networks
                            .iter()
                            .find(|n| n.connected)
                            .map(|n| n.ssid.clone())
                            .unwrap_or_else(|| "Disconnected".to_string());
                        self.status_message = Some(format!("Wi-Fi: {connected}"));
                    }
                    Err(err) => self.status_message = Some(err.to_string()),
                }
                OverlayActionOutcome::StayOpen
            }
            QuickItem::Bluetooth => {
                if let Some(dev) = self.bluetooth_devices.first().cloned() {
                    let target = !dev.connected;
                    if let Err(err) = self.backend.set_bluetooth_connected(&dev.address, target) {
                        self.status_message = Some(err.to_string());
                    } else if let Ok(devs) = self.backend.list_bluetooth() {
                        self.bluetooth_devices = devs;
                    }
                } else if let Ok(devs) = self.backend.list_bluetooth() {
                    self.bluetooth_devices = devs;
                }
                OverlayActionOutcome::StayOpen
            }
            QuickItem::PowerProfile => {
                self.adjust(1);
                OverlayActionOutcome::StayOpen
            }
            QuickItem::SwitchToDevMode => match self.backend.switch_to_dev_mode() {
                Ok(()) => {
                    self.backend.notify_overlay_hidden();
                    OverlayActionOutcome::CloseOverlay
                }
                Err(err) => {
                    self.status_message = Some(err.to_string());
                    OverlayActionOutcome::StayOpen
                }
            },
            QuickItem::Suspend => self.handle_power_confirm(PowerAction::Suspend),
            QuickItem::Reboot => self.handle_power_confirm(PowerAction::Reboot),
            QuickItem::Shutdown => self.handle_power_confirm(PowerAction::Shutdown),
        }
    }

    /// Notifies `oxipod-wm` that the overlay is closing so focus returns to the game.
    pub fn close(&self) {
        self.backend.notify_overlay_hidden();
    }

    fn handle_power_confirm(&mut self, action: PowerAction) -> OverlayActionOutcome {
        if self.confirm_power != Some(action) {
            self.confirm_power = Some(action);
            self.status_message = Some("Press Enter again to confirm".to_string());
            return OverlayActionOutcome::StayOpen;
        }
        self.confirm_power = None;
        match self.backend.trigger_power_action(action) {
            Ok(()) => {
                self.backend.notify_overlay_hidden();
                OverlayActionOutcome::CloseOverlay
            }
            Err(err) => {
                self.status_message = Some(err.to_string());
                OverlayActionOutcome::StayOpen
            }
        }
    }
}

fn cycle_power_profile(current: PowerProfile, forward: bool) -> PowerProfile {
    match (current, forward) {
        (PowerProfile::PowerSave, true) | (PowerProfile::Performance, false) => {
            PowerProfile::Balanced
        }
        (PowerProfile::Balanced, true) | (PowerProfile::PowerSave, false) => {
            PowerProfile::Performance
        }
        (PowerProfile::Performance, true) | (PowerProfile::Balanced, false) => {
            PowerProfile::PowerSave
        }
    }
}
