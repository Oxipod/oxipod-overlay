use crate::state::{IpcOverlayBackend, OverlayActionOutcome, OverlayState, QuickItem};
use gpui::{
    App, Application, Bounds, Context, FocusHandle, Focusable, KeyDownEvent, SharedString,
    TitlebarOptions, Window, WindowBounds, WindowOptions, div, point, prelude::*, px, rgb, rgba,
    size,
};
use oxipod_core::PowerProfile;
use oxipod_core::theme::{metrics, palette};

/// SteamOS-inspired Quick Access `gpui` drawer view.
pub struct QuickAccessView {
    state: OverlayState,
    focus_handle: FocusHandle,
}

impl QuickAccessView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            state: OverlayState::new(Box::new(IpcOverlayBackend)),
            focus_handle: cx.focus_handle(),
        }
    }

    fn handle_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "up" | "k" => {
                self.state.move_up();
                cx.notify();
            }
            "down" | "j" => {
                self.state.move_down();
                cx.notify();
            }
            "left" | "h" => {
                self.state.adjust(-1);
                cx.notify();
            }
            "right" | "l" => {
                self.state.adjust(1);
                cx.notify();
            }
            "enter" | "return" | "space" => {
                if self.state.activate() == OverlayActionOutcome::CloseOverlay {
                    cx.quit();
                    return;
                }
                cx.notify();
            }
            "escape" => {
                self.state.close();
                cx.quit();
            }
            _ => {}
        }
    }

    fn render_row(
        &self,
        item: QuickItem,
        label: &str,
        value: SharedString,
        accent_color: u32,
        progress: Option<u8>,
    ) -> impl IntoElement {
        let focused = self.state.focused_item() == item;
        let bg = if focused {
            rgb(palette::BG_ELEVATED)
        } else {
            rgb(palette::BG_SURFACE)
        };
        let border = if focused {
            rgb(palette::ACCENT_PRIMARY)
        } else {
            rgb(palette::BORDER_SUBTLE)
        };

        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(14.0))
            .py(px(10.0))
            .rounded(px(metrics::RADIUS_MD))
            .bg(bg)
            .border_2()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(15.0))
                            .text_color(rgb(accent_color))
                            .child(label.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgb(palette::TEXT_SECONDARY))
                            .child(value),
                    ),
            );

        if let Some(pct) = progress {
            let clamped = f32::from(pct.min(100)) / 100.0;
            let bar_w = (metrics::OVERLAY_WIDTH - 64.0) * clamped;
            card = card.child(
                div()
                    .h(px(4.0))
                    .w_full()
                    .rounded(px(2.0))
                    .bg(rgb(palette::BORDER_STRONG))
                    .child(
                        div()
                            .h(px(4.0))
                            .w(px(bar_w))
                            .rounded(px(2.0))
                            .bg(rgb(palette::ACCENT_PRIMARY)),
                    ),
            );
        }

        card
    }
}

impl Focusable for QuickAccessView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for QuickAccessView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let exit_label = match &self.state.active_game {
            Some(game) => format!("Exit {}", game.title),
            None => "Exit Game".to_string(),
        };
        let audio_val: SharedString = if self.state.audio.muted {
            format!("Muted ({}%)", self.state.audio.volume_percent).into()
        } else {
            format!("{}%", self.state.audio.volume_percent).into()
        };
        let bright_val: SharedString = match self.state.brightness {
            Some(pct) => format!("{pct}%").into(),
            None => "N/A".into(),
        };
        let wifi_val: SharedString = self
            .state
            .wifi_networks
            .iter()
            .find(|n| n.connected)
            .map(|n| n.ssid.clone().into())
            .unwrap_or_else(|| format!("{} nearby", self.state.wifi_networks.len()).into());
        let bt_connected = self
            .state
            .bluetooth_devices
            .iter()
            .filter(|d| d.connected)
            .count();
        let bt_val: SharedString = if bt_connected > 0 {
            format!("{bt_connected} connected").into()
        } else {
            format!("{} paired", self.state.bluetooth_devices.len()).into()
        };
        let profile_val: SharedString = match self.state.power_profile {
            PowerProfile::PowerSave => "Power Save".into(),
            PowerProfile::Balanced => "Balanced".into(),
            PowerProfile::Performance => "Performance".into(),
        };
        let telemetry_line = match &self.state.telemetry {
            Some(t) => {
                let temp = t
                    .cpu_temp_c
                    .map(|c| format!(" · {:.0}°C", c))
                    .unwrap_or_default();
                format!(
                    "CPU {:.0}% · RAM {:.1}/{:.1} GB{}",
                    t.cpu_usage_percent,
                    t.mem_used_mb as f32 / 1024.0,
                    t.mem_total_mb as f32 / 1024.0,
                    temp
                )
            }
            None => "Telemetry unavailable".to_string(),
        };

        div()
            .id("oxipod-overlay-root")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key))
            .flex()
            .flex_col()
            .size_full()
            .bg(rgba(palette::BG_OVERLAY_RGBA))
            .border_l_1()
            .border_color(rgb(palette::BORDER_SUBTLE))
            .p(px(metrics::SPACE_MD))
            .gap(px(metrics::SPACE_SM))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pb(px(metrics::SPACE_SM))
                    .border_b_1()
                    .border_color(rgb(palette::BORDER_SUBTLE))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(10.0))
                                    .h(px(10.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(palette::ACCENT_PRIMARY)),
                            )
                            .child(
                                div()
                                    .text_size(px(18.0))
                                    .text_color(rgb(palette::TEXT_PRIMARY))
                                    .child("Quick Access"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(palette::TEXT_MUTED))
                            .child("ESC Close"),
                    ),
            )
            .child(self.render_row(
                QuickItem::ExitGame,
                &exit_label,
                "Enter".into(),
                palette::TEXT_PRIMARY,
                None,
            ))
            .child(self.render_row(
                QuickItem::Volume,
                "Volume",
                audio_val,
                palette::TEXT_PRIMARY,
                Some(self.state.audio.volume_percent),
            ))
            .child(self.render_row(
                QuickItem::Brightness,
                "Brightness",
                bright_val,
                palette::TEXT_PRIMARY,
                self.state.brightness,
            ))
            .child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(rgb(palette::BG_BASE))
                    .border_1()
                    .border_color(rgb(palette::BORDER_SUBTLE))
                    .text_size(px(13.0))
                    .text_color(rgb(palette::TEXT_SECONDARY))
                    .child(telemetry_line),
            )
            .child(self.render_row(
                QuickItem::Wifi,
                "Wi-Fi",
                wifi_val,
                palette::TEXT_PRIMARY,
                None,
            ))
            .child(self.render_row(
                QuickItem::Bluetooth,
                "Bluetooth",
                bt_val,
                palette::TEXT_PRIMARY,
                None,
            ))
            .child(self.render_row(
                QuickItem::PowerProfile,
                "Power Profile",
                profile_val,
                palette::TEXT_PRIMARY,
                None,
            ))
            .child(self.render_row(
                QuickItem::SwitchToDevMode,
                "Switch to Development Mode",
                "Headless".into(),
                palette::STATUS_DEV,
                None,
            ))
            .child(self.render_row(
                QuickItem::Suspend,
                "Suspend",
                "".into(),
                palette::TEXT_PRIMARY,
                None,
            ))
            .child(self.render_row(
                QuickItem::Reboot,
                "Reboot",
                "".into(),
                palette::STATUS_WARNING,
                None,
            ))
            .child(self.render_row(
                QuickItem::Shutdown,
                "Shutdown",
                "".into(),
                palette::STATUS_DANGER,
                None,
            ))
            .when_some(self.state.status_message.clone(), |this, msg| {
                this.child(
                    div()
                        .pt(px(4.0))
                        .text_size(px(12.0))
                        .text_color(rgb(palette::ACCENT_PRIMARY))
                        .child(msg),
                )
            })
    }
}

/// Opens the standalone `gpui` Quick Access drawer window and runs until closed.
pub fn run_overlay_ui() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(metrics::OVERLAY_WIDTH), px(720.0)),
        );
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("oxipod-overlay".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    app_id: Some("oxipod-overlay".to_string()),
                    focus: true,
                    show: true,
                    ..Default::default()
                },
                |_, cx| cx.new(QuickAccessView::new),
            )
            .expect("open oxipod-overlay gpui window");

        let _ = window.update(cx, |view, window, cx| {
            window.focus(&view.focus_handle(cx));
            cx.activate(true);
        });
    });
}
