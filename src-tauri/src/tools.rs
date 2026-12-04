//! Perintah halaman Tools. Bagian yang bicara dengan Windows ada di `winsys/tools.rs`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::{winsys, Shared};

/// Keadaan alat yang dibaca thread pemantau.
#[derive(Default)]
pub struct Tools {
    pub keep_awake: AtomicBool,
    pub capture_alert: AtomicBool,
    screenshot_shelf: AtomicBool,
    /// Mikrofon dibisukan dari Notch: dibuka lagi saat Notch ditutup.
    muted_by_us: AtomicBool,
}

#[tauri::command]
pub fn tools_options(state: State<Shared>, capture_alert: bool, screenshot_shelf: bool) {
    state.tools.capture_alert.store(capture_alert, Ordering::Relaxed);
    state.tools.screenshot_shelf.store(screenshot_shelf, Ordering::Relaxed);
}

#[tauri::command]
pub fn set_keep_awake(state: State<Shared>, on: bool) {
    state.tools.keep_awake.store(on, Ordering::Relaxed);
}

#[tauri::command]
pub async fn mic_muted() -> Option<bool> {
    winsys::init_thread();
    winsys::mic_muted()
}

#[tauri::command]
pub async fn set_mic_muted(state: State<'_, Shared>, muted: bool) -> Result<(), String> {
    winsys::init_thread();
    winsys::set_mic_muted(muted)?;
    state.tools.muted_by_us.store(muted, Ordering::Relaxed);
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Snip {
    /// "text" atau "code"; `None` bila tidak ada yang terbaca.
    content: Option<String>,
}

/// Buka alat potong Windows lalu baca teks atau QR dari potongannya. `None` = dibatalkan.
#[tauri::command]
pub async fn snip(code: bool) -> Result<Option<Snip>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        winsys::init_thread();
        let Some((width, height, rgba)) = winsys::wait_for_snip(|| winsys::open_target("ms-screenclip:")) else {
            return Ok(None);
        };
        let content = if code {
            read_qr(width, height, &rgba)
        } else {
            Some(winsys::recognize_text(width, height, &rgba)?).filter(|t| !t.trim().is_empty())
        };
        Ok(Some(Snip { content }))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn read_qr(width: usize, height: usize, rgba: &[u8]) -> Option<String> {
    let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
        let p = &rgba[(y * width + x) * 4..];
        ((u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000) as u8
    });
    image.detect_grids().into_iter().find_map(|grid| grid.decode().ok().map(|(_, text)| text))
}

/// Layar hitam di tiap monitor untuk membersihkan keyboard. Keyboard baru dikunci setelah halaman
/// dengan tombol bukanya tampil (`cleaning_lock`), jadi tidak mungkin terkunci tanpa jalan keluar.
#[tauri::command]
pub async fn cleaning_start(app: AppHandle) -> Result<(), String> {
    let monitors = app.available_monitors().map_err(|e| e.to_string())?;
    for (index, monitor) in monitors.iter().enumerate() {
        let label = format!("cleaning-{index}");
        if app.get_webview_window(&label).is_some() {
            continue;
        }
        let at = monitor.position().to_logical::<f64>(monitor.scale_factor());
        WebviewWindowBuilder::new(&app, label, WebviewUrl::App("index.html".into()))
            .title("Cognify Notch")
            .position(at.x, at.y)
            .decorations(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .fullscreen(true)
            .initialization_script("window.__CN_WINDOW__ = 'cleaning';")
            .build()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn cleaning_lock() -> bool {
    winsys::lock_keyboard()
}

#[tauri::command]
pub async fn cleaning_stop(app: AppHandle) {
    stop_cleaning(&app);
}

pub fn stop_cleaning(app: &AppHandle) {
    winsys::unlock_keyboard();
    for (label, window) in app.webview_windows() {
        if label.starts_with("cleaning-") {
            let _ = window.destroy();
        }
    }
}

/// Keluar dengan cara apa pun: mikrofon yang kita bisukan dibuka lagi.
pub fn restore(app: &AppHandle) {
    if app.state::<Shared>().tools.muted_by_us.load(Ordering::Relaxed) {
        winsys::init_thread();
        let _ = winsys::set_mic_muted(false);
    }
}

/// Screenshot baru di folder Gambar\Screenshots dikirim ke rak (bawaan mati).
pub fn watch_screenshots(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(folder) = dirs::picture_dir().map(|p| p.join("Screenshots")) else { return };
        // Hanya file yang dibuat sejak fitur menyala.
        let mut since: Option<SystemTime> = None;
        let mut sent = std::collections::HashSet::new();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if !app.state::<Shared>().tools.screenshot_shelf.load(Ordering::Relaxed) {
                since = None;
                sent.clear();
                continue;
            }
            let from = *since.get_or_insert_with(SystemTime::now);
            for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
                let path = entry.path();
                let Ok(meta) = entry.metadata() else { continue };
                let png = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
                let fresh = meta.created().is_ok_and(|t| t >= from);
                if png && fresh && meta.len() > 0 && sent.insert(path.clone()) {
                    let _ = app.emit("screenshot", path.to_string_lossy().into_owned());
                }
            }
        }
    });
}
