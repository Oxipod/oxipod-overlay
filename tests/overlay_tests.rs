use oxipod_core::{
    ActiveGame, AudioState, BluetoothDevice, IpcClient, IpcServer, OverlayRequest, OverlayResponse,
    PowerAction, PowerProfile, ProviderKind, TelemetrySnapshot, WifiNetwork,
};
use oxipod_overlay::{
    OverlayActionOutcome, OverlayBackend, OverlayDaemon, OverlayState, QuickItem, Result,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time before unix epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "oxipod-overlay-test-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[derive(Clone, Default)]
struct MockOverlayBackend {
    stopped_game: Arc<AtomicBool>,
    switched_dev: Arc<AtomicBool>,
    hidden_notified: Arc<AtomicBool>,
    volume: Arc<AtomicU8>,
    muted: Arc<AtomicBool>,
    brightness: Arc<AtomicU8>,
    profile: Arc<Mutex<Option<PowerProfile>>>,
    last_power_action: Arc<Mutex<Option<PowerAction>>>,
}

impl MockOverlayBackend {
    fn new() -> Self {
        Self {
            volume: Arc::new(AtomicU8::new(60)),
            brightness: Arc::new(AtomicU8::new(75)),
            profile: Arc::new(Mutex::new(Some(PowerProfile::Balanced))),
            ..Default::default()
        }
    }
}

impl OverlayBackend for MockOverlayBackend {
    fn active_game(&self) -> Option<ActiveGame> {
        Some(ActiveGame {
            game_id: "steam:400".to_string(),
            title: "Portal".to_string(),
            provider: ProviderKind::Steam,
            pid: 9999,
            started_at_unix: 1_765_000_000,
        })
    }

    fn stop_active_game(&self) -> Result<()> {
        self.stopped_game.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn audio_state(&self) -> Result<AudioState> {
        Ok(AudioState {
            volume_percent: self.volume.load(Ordering::SeqCst),
            muted: self.muted.load(Ordering::SeqCst),
            active_sink: Some("default".to_string()),
        })
    }

    fn set_volume(&self, percent: u8) -> Result<AudioState> {
        self.volume.store(percent, Ordering::SeqCst);
        self.audio_state()
    }

    fn set_muted(&self, muted: bool) -> Result<AudioState> {
        self.muted.store(muted, Ordering::SeqCst);
        self.audio_state()
    }

    fn brightness(&self) -> Result<Option<u8>> {
        Ok(Some(self.brightness.load(Ordering::SeqCst)))
    }

    fn set_brightness(&self, percent: u8) -> Result<()> {
        self.brightness.store(percent, Ordering::SeqCst);
        Ok(())
    }

    fn telemetry(&self) -> Result<TelemetrySnapshot> {
        Ok(TelemetrySnapshot {
            cpu_usage_percent: 18.0,
            mem_used_mb: 1200,
            mem_total_mb: 8192,
            cpu_temp_c: Some(52.0),
            gpu_temp_c: None,
            battery_percent: Some(90),
            charging: Some(false),
        })
    }

    fn scan_wifi(&self) -> Result<Vec<WifiNetwork>> {
        Ok(vec![WifiNetwork {
            ssid: "OxipodLAN".to_string(),
            signal_percent: 92,
            secured: true,
            connected: true,
        }])
    }

    fn list_bluetooth(&self) -> Result<Vec<BluetoothDevice>> {
        Ok(vec![BluetoothDevice {
            address: "AA:BB:CC:DD:EE:FF".to_string(),
            name: "DualSense".to_string(),
            paired: true,
            connected: false,
            battery_percent: Some(85),
        }])
    }

    fn set_bluetooth_connected(&self, _address: &str, _connect: bool) -> Result<()> {
        Ok(())
    }

    fn power_profile(&self) -> Result<PowerProfile> {
        Ok(self
            .profile
            .lock()
            .expect("lock profile")
            .unwrap_or(PowerProfile::Balanced))
    }

    fn set_power_profile(&self, profile: PowerProfile) -> Result<()> {
        *self.profile.lock().expect("lock profile") = Some(profile);
        Ok(())
    }

    fn trigger_power_action(&self, action: PowerAction) -> Result<()> {
        *self.last_power_action.lock().expect("lock power") = Some(action);
        Ok(())
    }

    fn switch_to_dev_mode(&self) -> Result<()> {
        self.switched_dev.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn notify_overlay_hidden(&self) {
        self.hidden_notified.store(true, Ordering::SeqCst);
    }
}

#[test]
fn quick_access_state_covers_exit_audio_brightness_profile_dev_and_power() {
    let backend = MockOverlayBackend::new();
    let mut state = OverlayState::new(Box::new(backend.clone()));

    assert_eq!(state.focused_item(), QuickItem::ExitGame);
    assert_eq!(state.audio.volume_percent, 60);
    assert_eq!(state.brightness, Some(75));

    // Move to Volume and increase +5%.
    state.move_down();
    assert_eq!(state.focused_item(), QuickItem::Volume);
    state.adjust(1);
    assert_eq!(state.audio.volume_percent, 65);
    assert_eq!(state.activate(), OverlayActionOutcome::StayOpen);
    assert!(state.audio.muted);

    // Move to Brightness and decrease -5%.
    state.move_down();
    assert_eq!(state.focused_item(), QuickItem::Brightness);
    state.adjust(-1);
    assert_eq!(state.brightness, Some(70));

    // Move to PowerProfile and cycle to Performance.
    state.move_down(); // Wifi
    state.move_down(); // Bluetooth
    state.move_down(); // PowerProfile
    assert_eq!(state.focused_item(), QuickItem::PowerProfile);
    state.adjust(1);
    assert_eq!(state.power_profile, PowerProfile::Performance);

    // Move to SwitchToDevMode and activate.
    state.move_down();
    assert_eq!(state.focused_item(), QuickItem::SwitchToDevMode);
    assert_eq!(state.activate(), OverlayActionOutcome::CloseOverlay);
    assert!(backend.switched_dev.load(Ordering::SeqCst));

    // Move to Reboot: requires two-step confirmation.
    state.move_down(); // Suspend
    state.move_down(); // Reboot
    assert_eq!(state.focused_item(), QuickItem::Reboot);
    assert_eq!(state.activate(), OverlayActionOutcome::StayOpen);
    assert_eq!(state.activate(), OverlayActionOutcome::CloseOverlay);
    assert_eq!(
        *backend.last_power_action.lock().unwrap(),
        Some(PowerAction::Reboot)
    );

    // Move back to ExitGame and activate.
    state.selected_index = 0;
    assert_eq!(state.activate(), OverlayActionOutcome::CloseOverlay);
    assert!(backend.stopped_game.load(Ordering::SeqCst));
    assert!(backend.hidden_notified.load(Ordering::SeqCst));
}

#[test]
fn dormant_overlay_daemon_spawns_and_terminates_panel_over_overlay_sock() {
    let dir = unique_temp_dir("daemon");
    let sock_path = dir.join("overlay.sock");
    let server = IpcServer::bind_path(&sock_path).unwrap();

    let mut daemon = OverlayDaemon::new("/bin/sleep", vec!["30".to_string()]);
    let handle = thread::spawn(move || {
        for _ in 0..4 {
            server
                .handle_next(|req| daemon.handle_request(req))
                .expect("handle overlay request");
        }
    });

    let mut c1 = IpcClient::connect_path(&sock_path).unwrap();
    assert_eq!(
        c1.request::<_, OverlayResponse>(&OverlayRequest::GetState)
            .unwrap(),
        OverlayResponse::Visible(false)
    );

    let mut c2 = IpcClient::connect_path(&sock_path).unwrap();
    assert_eq!(
        c2.request::<_, OverlayResponse>(&OverlayRequest::Show)
            .unwrap(),
        OverlayResponse::Visible(true)
    );

    let mut c3 = IpcClient::connect_path(&sock_path).unwrap();
    assert_eq!(
        c3.request::<_, OverlayResponse>(&OverlayRequest::GetState)
            .unwrap(),
        OverlayResponse::Visible(true)
    );

    let mut c4 = IpcClient::connect_path(&sock_path).unwrap();
    assert_eq!(
        c4.request::<_, OverlayResponse>(&OverlayRequest::Toggle)
            .unwrap(),
        OverlayResponse::Visible(false)
    );

    handle.join().unwrap();
    let _ = fs::remove_dir_all(&dir);
}
