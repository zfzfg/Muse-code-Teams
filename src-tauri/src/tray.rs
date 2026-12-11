//! Windows system-tray integration: status tooltip, show window,
//! MCP master toggle and quit.

use crate::{AppState, MCP_STATUS_EVENT};
use anyhow::Result;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub const TRAY_ID: &str = "main-tray";
pub const MENU_SHOW: &str = "tray-show";
pub const MENU_TOGGLE_MCP: &str = "tray-toggle-mcp";
pub const MENU_QUIT: &str = "tray-quit";

struct TrayLabels {
    show: &'static str,
    pause_mcp: &'static str,
    enable_mcp: &'static str,
    quit: &'static str,
    mcp_active: &'static str,
    mcp_paused: &'static str,
}

fn labels_for(language: &str) -> TrayLabels {
    if language == "en" {
        TrayLabels {
            show: "Open window",
            pause_mcp: "Pause MCP",
            enable_mcp: "Enable MCP",
            quit: "Quit",
            mcp_active: "active",
            mcp_paused: "paused",
        }
    } else {
        TrayLabels {
            show: "Fenster öffnen",
            pause_mcp: "MCP pausieren",
            enable_mcp: "MCP aktivieren",
            quit: "Beenden",
            mcp_active: "aktiv",
            mcp_paused: "pausiert",
        }
    }
}

fn build_menu(app: &AppHandle, mcp_enabled: bool) -> Result<Menu<tauri::Wry>> {
    let labels = labels_for(&app.state::<AppState>().current_settings().language);
    let toggle_label = if mcp_enabled {
        labels.pause_mcp
    } else {
        labels.enable_mcp
    };
    let show_item = MenuItem::with_id(app, MENU_SHOW, labels.show, true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(app, MENU_TOGGLE_MCP, toggle_label, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, labels.quit, true, None::<&str>)?;
    Ok(Menu::with_items(
        app,
        &[
            &show_item,
            &toggle_item,
            &PredefinedMenuItem::separator(app)?,
            &quit_item,
        ],
    )?)
}

pub fn setup_tray(app: &AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let menu = build_menu(app, state.is_mcp_enabled())?;

    let icon = app.default_window_icon().cloned();
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip(tray_tooltip(app.state::<AppState>().inner()))
        .on_menu_event(|app, event| match event.id.as_ref() {
            MENU_SHOW => show_main_window(app),
            MENU_TOGGLE_MCP => {
                let state = app.state::<AppState>();
                let next = !state.is_mcp_enabled();
                match state.set_mcp_enabled(next) {
                    Ok(_) => {
                        refresh_tray(app);
                        let _ = app.emit(
                            MCP_STATUS_EVENT,
                            serde_json::json!({
                                "enabled": next,
                                "port": state.mcp_port(),
                            }),
                        );
                    }
                    Err(err) => tracing::error!(error = %err, "tray MCP toggle failed"),
                }
            }
            MENU_QUIT => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = icon {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

pub fn tray_tooltip(state: &AppState) -> String {
    let settings = state.current_settings();
    let labels = labels_for(&settings.language);
    let status = if state.is_mcp_enabled() {
        labels.mcp_active
    } else {
        labels.mcp_paused
    };
    let active = state.manager.active_count();
    let pending = state.manager.approvals.pending_count();
    let base = if settings.language == "en" {
        if active == 1 {
            format!("Muse-Code-Teams – MCP {status} · {active} agent")
        } else {
            format!("Muse-Code-Teams – MCP {status} · {active} agents")
        }
    } else if active == 1 {
        format!("Muse-Code-Teams – MCP {status} · {active} Agent")
    } else {
        format!("Muse-Code-Teams – MCP {status} · {active} Agenten")
    };
    if pending == 0 {
        base
    } else if settings.language == "en" {
        if pending == 1 {
            format!("{base} · {pending} approval open")
        } else {
            format!("{base} · {pending} approvals open")
        }
    } else if pending == 1 {
        format!("{base} · {pending} Freigabe offen")
    } else {
        format!("{base} · {pending} Freigaben offen")
    }
}

fn tray_icon(app: &AppHandle, pending_approvals: usize) -> Option<tauri::image::Image<'static>> {
    let base = app.default_window_icon()?;
    let (width, height) = (base.width(), base.height());
    let mut rgba = base.rgba().to_vec();
    if pending_approvals > 0 {
        // Amber badge dot at bottom-right (AP-14).
        let radius = 6i32;
        let (cx, cy) = (width as i32 - radius - 2, height as i32 - radius - 2);
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= radius * radius {
                    let idx = ((y as u32 * width + x as u32) * 4) as usize;
                    if idx + 3 < rgba.len() {
                        rgba[idx] = 245;
                        rgba[idx + 1] = 158;
                        rgba[idx + 2] = 11;
                        rgba[idx + 3] = 255;
                    }
                }
            }
        }
    }
    Some(tauri::image::Image::new_owned(rgba, width, height))
}

pub fn refresh_tray(app: &AppHandle) {
    let state = app.state::<AppState>();
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(tray_tooltip(state.inner())));
        let _ = tray.set_icon(tray_icon(app, state.manager.approvals.pending_count()));
        if let Ok(menu) = build_menu(app, state.is_mcp_enabled()) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
