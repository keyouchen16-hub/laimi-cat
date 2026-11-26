use std::collections::HashSet;
use std::sync::Mutex;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    Emitter, LogicalSize, Manager,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const BASE_W: f64 = 620.0;
const BASE_H: f64 = 540.0;

fn start_key_listener(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let pressed: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
        let _ = rdev::listen(move |ev| match ev.event_type {
            rdev::EventType::KeyPress(k) => {
                let name = format!("{:?}", k);
                if pressed.lock().unwrap().insert(name.clone()) {
                    let _ = app.emit("global-key", name);
                }
            }
            rdev::EventType::KeyRelease(k) => {
                pressed.lock().unwrap().remove(&format!("{:?}", k));
            }
            _ => {}
        });
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(tauri_plugin_window_state::StateFlags::POSITION)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        .setup(|app| {
            start_key_listener(app.handle().clone());

            let s1 = MenuItem::with_id(app, "s40", "小", true, None::<&str>)?;
            let s2 = MenuItem::with_id(app, "s50", "中", true, None::<&str>)?;
            let s3 = MenuItem::with_id(app, "s70", "大", true, None::<&str>)?;
            let s4 = MenuItem::with_id(app, "s100", "特大", true, None::<&str>)?;
            let size = Submenu::with_items(app, "大小", true, &[&s1, &s2, &s3, &s4])?;
            let top = CheckMenuItem::with_id(app, "top", "总在最前", true, true, None::<&str>)?;
            let pass = CheckMenuItem::with_id(app, "pass", "鼠标穿透（不挡点击）", true, false, None::<&str>)?;
            let auto_on = app.autolaunch().is_enabled().unwrap_or(false);
            let boot = CheckMenuItem::with_id(app, "boot", "开机自动启动", true, auto_on, None::<&str>)?;
            let demo = MenuItem::with_id(app, "auto", "自动打字演示 开/关", true, None::<&str>)?;
            let pet = MenuItem::with_id(app, "pet", "摸摸头", true, None::<&str>)?;
            let show = MenuItem::with_id(app, "show", "显示猫咪", true, None::<&str>)?;
            let hide = MenuItem::with_id(app, "hide", "藏起来", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[&show, &hide, &sep, &size, &top, &pass, &boot, &sep2, &demo, &pet, &quit],
            )?;

            let (top_c, pass_c, boot_c) = (top.clone(), pass.clone(), boot.clone());
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("来咪打字猫")
                .menu(&menu)
                .on_menu_event(move |app, e| {
                    let Some(w) = app.get_webview_window("main") else { return };
                    let scale = |k: f64| {
                        let _ = w.set_size(LogicalSize::new(BASE_W * k, BASE_H * k));
                    };
                    match e.id.as_ref() {
                        "s40" => scale(0.45),
                        "s50" => scale(0.6),
                        "s70" => scale(0.8),
                        "s100" => scale(1.0),
                        "top" => {
                            let _ = w.set_always_on_top(top_c.is_checked().unwrap_or(true));
                        }
                        "pass" => {
                            let _ = w.set_ignore_cursor_events(pass_c.is_checked().unwrap_or(false));
                        }
                        "boot" => {
                            let al = app.autolaunch();
                            if boot_c.is_checked().unwrap_or(false) {
                                let _ = al.enable();
                            } else {
                                let _ = al.disable();
                            }
                        }
                        "auto" => {
                            let _ = app.emit("toggle-auto", ());
                        }
                        "pet" => {
                            let _ = app.emit("pet", ());
                        }
                        "show" => {
                            let _ = w.show();
                        }
                        "hide" => {
                            let _ = w.hide();
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    }
                })
                .build(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running laimi-cat");
}
