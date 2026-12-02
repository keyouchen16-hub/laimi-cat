use std::sync::Mutex;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    Emitter, LogicalSize, Manager,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

const BASE_W: f64 = 620.0;
const BASE_H: f64 = 540.0;

/// 猫"出去玩"时为 true；记住打字位置，一按键就在 Rust 里立刻把窗口放回去（不等网页那边）
static AWAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static HOME_RECT: Mutex<Option<(i32, i32, u32, u32)>> = Mutex::new(None);

#[tauri::command]
fn set_away(on: bool, x: i32, y: i32, w: u32, h: u32) {
    if on && w > 0 && h > 0 && x > -20000 {
        *HOME_RECT.lock().unwrap() = Some((x, y, w, h));
    }
    AWAY.store(on, std::sync::atomic::Ordering::SeqCst);
}

fn come_home(app: &tauri::AppHandle) {
    if !AWAY.swap(false, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let rect = *HOME_RECT.lock().unwrap();
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let (Some((x, y, w, h)), Some(win)) = (rect, handle.get_webview_window("main")) {
            let _ = win.set_ignore_cursor_events(false);
            let _ = win.set_size(tauri::PhysicalSize::new(w, h));
            let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
        }
    });
}

fn start_key_listener(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        // 记录每个键上次触发的时间：防止漏掉的"松开"事件让某个键永远失效
        let pressed: Mutex<std::collections::HashMap<String, std::time::Instant>> =
            Mutex::new(std::collections::HashMap::new());
        let result = rdev::listen(move |ev| match ev.event_type {
            rdev::EventType::KeyPress(k) => {
                come_home(&app);
                let name = format!("{:?}", k);
                let now = std::time::Instant::now();
                let mut map = pressed.lock().unwrap();
                let fire = match map.get(&name) {
                    Some(t) => now.duration_since(*t) > std::time::Duration::from_millis(1200),
                    None => true,
                };
                if fire {
                    map.insert(name.clone(), now);
                    drop(map);
                    let _ = app.emit("global-key", name);
                }
            }
            rdev::EventType::KeyRelease(k) => {
                pressed.lock().unwrap().remove(&format!("{:?}", k));
            }
            _ => {}
        });
        if let Err(error) = result {
            eprintln!("Global keyboard listener failed: {error:?}. On macOS, enable LaimiCat in System Settings > Privacy & Security > Input Monitoring, then relaunch.");
        }
    });
}

/// 自动更新：监视 %USERPROFILE%\LaimiCat-updates，出现更高版本的安装包就静默覆盖安装并重启
#[cfg(windows)]
fn parse_ver(name: &str) -> Option<(u32, u32, u32)> {
    let v = name.strip_prefix("LaimiCat_")?.split('_').next()?;
    let mut it = v.split('.').map(|x| x.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

#[cfg(windows)]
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

/* ---------- 躲猫猫：窗口几何 / 光标 / 计时 ---------- */
#[derive(serde::Serialize)]
struct Rect {
    x: i32,
    y: i32,
    w: u32,
    h: u32,
}

#[tauri::command]
fn get_rect(window: tauri::WebviewWindow) -> Rect {
    let p = window.outer_position().unwrap_or_default();
    let s = window.outer_size().unwrap_or_default();
    Rect { x: p.x, y: p.y, w: s.width, h: s.height }
}

#[tauri::command]
fn set_rect(window: tauri::WebviewWindow, x: i32, y: i32, w: u32, h: u32) {
    let _ = window.set_size(tauri::PhysicalSize::new(w, h));
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
}

#[tauri::command]
fn set_pos(window: tauri::WebviewWindow, x: i32, y: i32) {
    let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
}

#[tauri::command]
fn work_area(window: tauri::WebviewWindow) -> (Rect, f64) {
    let m = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    match m {
        Some(m) => {
            let wa = m.work_area();
            (
                Rect { x: wa.position.x, y: wa.position.y, w: wa.size.width, h: wa.size.height },
                m.scale_factor(),
            )
        }
        None => (Rect { x: 0, y: 0, w: 1920, h: 1080 }, 1.0),
    }
}

#[tauri::command]
fn cursor(app: tauri::AppHandle) -> (f64, f64) {
    app.cursor_position().map(|p| (p.x, p.y)).unwrap_or((-1e6, -1e6))
}

#[tauri::command]
fn passthrough(window: tauri::WebviewWindow, on: bool) {
    let _ = window.set_ignore_cursor_events(on);
}

#[tauri::command]
fn log(app: tauri::AppHandle, msg: String) {
    use std::io::Write;
    let Ok(dir) = app.path().app_log_dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("laimi.log");
    if std::fs::metadata(&path).map(|m| m.len() > 200_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "{} {}", t, msg);
    }
}

#[tauri::command]
fn peek_timer(app: tauri::AppHandle, ms: u64, token: u32) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        let _ = app.emit("peek-now", token);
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
        .invoke_handler(tauri::generate_handler![get_rect, set_rect, set_pos, work_area, cursor, passthrough, peek_timer, log, set_away])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            unsafe {
                // Ask the OS to show its input-monitoring authorization prompt.
                #[link(name = "CoreGraphics", kind = "framework")]
                extern "C" { fn CGRequestListenEventAccess() -> bool; }
                CGRequestListenEventAccess();
            }
            start_key_listener(app.handle().clone());
            #[cfg(windows)]
            start_updater(app.handle().clone());
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let s1 = MenuItem::with_id(app, "s40", "迷你", true, None::<&str>)?;
            let s2 = MenuItem::with_id(app, "s50", "小", true, None::<&str>)?;
            let s3 = MenuItem::with_id(app, "s70", "中", true, None::<&str>)?;
            let s4 = MenuItem::with_id(app, "s100", "大", true, None::<&str>)?;
            let size = Submenu::with_items(app, "大小", true, &[&s1, &s2, &s3, &s4])?;
            let top = CheckMenuItem::with_id(app, "top", "总在最前", true, true, None::<&str>)?;
            let pass = CheckMenuItem::with_id(app, "pass", "鼠标穿透（不挡点击）", true, false, None::<&str>)?;
            // 第一次运行：默认开机自启
            if let Ok(dir) = app.path().app_data_dir() {
                let mark = dir.join("first_run_done");
                if !mark.exists() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = app.autolaunch().enable();
                    let _ = std::fs::write(&mark, b"1");
                }
            }
            let auto_on = app.autolaunch().is_enabled().unwrap_or(false);
            let boot = CheckMenuItem::with_id(app, "boot", "开机自动启动", true, auto_on, None::<&str>)?;
            let demo = MenuItem::with_id(app, "auto", "自动打字演示 开/关", true, None::<&str>)?;
            let pet = MenuItem::with_id(app, "pet", "摸摸头", true, None::<&str>)?;
            let naughty = CheckMenuItem::with_id(app, "naughty", "调皮模式（闲着时自己跑、躲、偷看）", true, true, None::<&str>)?;
            let runnow = MenuItem::with_id(app, "runnow", "去屏幕上跑一圈", true, None::<&str>)?;
            let show = MenuItem::with_id(app, "show", "出来吧（回到键盘）", true, None::<&str>)?;
            let hide = MenuItem::with_id(app, "hide", "躲猫猫（藏起来偷看你）", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let ver = MenuItem::with_id(app, "ver", concat!("版本 ", env!("CARGO_PKG_VERSION")), false, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[&show, &hide, &runnow, &naughty, &sep, &size, &top, &pass, &boot, &sep2, &demo, &pet, &ver, &quit],
            )?;

            let (top_c, pass_c, boot_c, naughty_c) = (top.clone(), pass.clone(), boot.clone(), naughty.clone());
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("LaimiCat")
                .menu(&menu)
                .on_menu_event(move |app, e| {
                    let Some(w) = app.get_webview_window("main") else { return };
                    let scale = |k: f64| {
                        let _ = w.set_size(LogicalSize::new(BASE_W * k, BASE_H * k));
                    };
                    match e.id.as_ref() {
                        "s40" => scale(0.3),
                        "s50" => scale(0.42),
                        "s70" => scale(0.6),
                        "s100" => scale(0.85),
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
                        "naughty" => {
                            let _ = app.emit("mischief", naughty_c.is_checked().unwrap_or(true));
                        }
                        "runnow" => {
                            let _ = app.emit("run-now", ());
                        }
                        "auto" => {
                            let _ = app.emit("toggle-auto", ());
                        }
                        "pet" => {
                            let _ = app.emit("pet", ());
                        }
                        "show" => {
                            let _ = w.show();
                            let _ = app.emit("exit-hide", ());
                        }
                        "hide" => {
                            let _ = app.emit("enter-hide", ());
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

