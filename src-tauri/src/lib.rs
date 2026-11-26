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

/// 自动更新：监视 %USERPROFILE%\LaimiCat-updates，出现更高版本的安装包就静默覆盖安装并重启
fn parse_ver(name: &str) -> Option<(u32, u32, u32)> {
    let v = name.strip_prefix("LaimiCat_")?.split('_').next()?;
    let mut it = v.split('.').map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

fn start_updater(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let Some(home) = std::env::var_os("USERPROFILE") else { return };
        let dir = std::path::PathBuf::from(home).join("LaimiCat-updates");
        let _ = std::fs::create_dir_all(&dir);
        let cur = parse_ver(&format!("LaimiCat_{}_", env!("CARGO_PKG_VERSION"))).unwrap_or((0, 0, 0));
        // 清理旧安装包
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if let Some(v) = parse_ver(&n) {
                    if v <= cur {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }
        loop {
            std::thread::sleep(std::time::Duration::from_secs(4));
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            let mut best: Option<((u32, u32, u32), std::path::PathBuf)> = None;
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if !n.ends_with("-setup.exe") {
                    continue;
                }
                if let Some(v) = parse_ver(&n) {
                    if v > cur && best.as_ref().map_or(true, |b| v > b.0) {
                        best = Some((v, e.path()));
                    }
                }
            }
            let Some((_, p)) = best else { continue };
            // 等文件写完（大小稳定）
            let s1 = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            std::thread::sleep(std::time::Duration::from_secs(2));
            let s2 = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            if s1 == 0 || s1 != s2 {
                continue;
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let Ok(exe) = std::env::current_exe() else { continue };
                let script = format!(
                    "/C \"ping -n 3 127.0.0.1 >nul & \"{}\" /S & start \"\" \"{}\"\"",
                    p.display(),
                    exe.display()
                );
                if std::process::Command::new("cmd")
                    .raw_arg(script)
                    .creation_flags(0x08000000)
                    .spawn()
                    .is_ok()
                {
                    app.exit(0);
                    return;
                }
            }
        }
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
            start_updater(app.handle().clone());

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
            let ver = MenuItem::with_id(app, "ver", concat!("版本 ", env!("CARGO_PKG_VERSION")), false, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[&show, &hide, &sep, &size, &top, &pass, &boot, &sep2, &demo, &pet, &ver, &quit],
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
