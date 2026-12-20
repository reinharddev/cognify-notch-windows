//! Cognify Notch untuk Windows. Satu jendela transparan selebar panel terbuka, menempel di
//! tengah atas layar utama. Saat diam jendela ini tembus klik (set_ignore_cursor_events), jadi
//! tidak menghalangi app lain; Rust membaca posisi kursor dan memberi tahu antarmuka (Svelte)
//! saat kursor masuk atau keluar dari bentuk notch yang sedang tampil.
//!
//! Semua yang bicara langsung dengan Windows ada di `winsys`; file ini hanya menyambungkannya
//! ke antarmuka lewat perintah dan peristiwa.

mod fileactions;
mod link;
mod skins;
mod taskdock;
mod tools;
mod updater;
mod winsys;

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Bentuk notch yang sedang tampil, dalam piksel CSS relatif terhadap sudut kiri atas jendela.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
struct HitRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Default)]
struct Shared {
    rect: Mutex<HitRect>,
    /// Baris lirik di bawah notch: tidak menangkap klik, hanya disembunyikan saat kursor di atasnya.
    fade: Mutex<HitRect>,
    clipboard_on: AtomicBool,
    hide_fullscreen: AtomicBool,
    /// Dibuka lewat pintasan keyboard: tetap terbuka walau kursor di luar.
    pinned: AtomicBool,
    /// Disembunyikan lewat ikon tray. Hanya berlaku selama app berjalan.
    user_hidden: AtomicBool,
    /// App layar penuh sedang tampil dan "sembunyi saat layar penuh" menyala.
    covered: AtomicBool,
    /// Ada lagu yang sedang diputar (dari pemantau media). Pemantau lain bekerja lebih jarang saat tidak ada musik.
    playing: AtomicBool,
    /// Mata mengikuti kursor (pengaturan). Mati = tidak ada perhitungan arah pandang sama sekali.
    eyes_follow: AtomicBool,
    /// Layar tempat notch tampil: 0 = layar utama, 1 = layar yang sedang dipakai (tempat kursor).
    display: std::sync::atomic::AtomicU8,
    /// Kursor sedang di atas notch (atau notch disematkan).
    inside: AtomicBool,
    /// Gaya pill: jendela menutupi seluruh layar (tembus klik di luar bentuk), supaya pill bisa di mana saja.
    pill: AtomicBool,
    /// Skala panel terbuka dalam persen (pengaturan "Ukuran panel"); 0 = belum diatur, dianggap 100.
    panel_scale: std::sync::atomic::AtomicU32,
    tools: tools::Tools,
}

/// Gaya tampilan: "notch" (jendela kecil di tengah atas) atau "pill" (jendela seluas layar, bentuk bebas di dalamnya).
#[tauri::command]
fn set_layout(state: State<Shared>, window: WebviewWindow, mode: String) {
    state.pill.store(mode == "pill", Ordering::Relaxed);
    let _ = window.set_ignore_cursor_events(true);
    let _ = dock(&window);
}

/// Pengaturan "Ukuran panel" (persen, 70 sampai 150): jendela ikut membesar supaya panel tidak terpotong.
#[tauri::command]
fn set_panel_scale(state: State<Shared>, window: WebviewWindow, percent: u32) {
    state.panel_scale.store(percent.clamp(50, 200), Ordering::Relaxed);
    let _ = dock(&window);
}

/// Pengaturan "Tampil di": "main" atau "active".
#[tauri::command]
fn set_display(state: State<Shared>, window: WebviewWindow, mode: String) {
    state.display.store(if mode == "active" { 1 } else { 0 }, Ordering::Relaxed);
    let _ = dock(&window);
}

/// Cadangan data: tulis dan baca satu berkas teks yang dipilih pengguna lewat dialog.
#[tauri::command]
fn write_text_file(path: String, text: String) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[tauri::command]
fn read_text_file(path: String) -> Result<String, String> {
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > 20 * 1024 * 1024 {
        return Err("too large".into());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

/// Lama Windows menyala sejak dihidupkan, dalam hari (suasana hati teman kecil: lama tak dimatikan = lelah).
#[tauri::command]
fn uptime_days() -> f64 {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetTickCount64() -> u64;
        }
        // SAFETY: GetTickCount64 tidak punya argumen dan selalu aman dipanggil.
        let ms = unsafe { GetTickCount64() };
        ms as f64 / 86_400_000.0
    }
    #[cfg(not(windows))]
    {
        0.0
    }
}

/// Pengaturan "ikuti kursor" untuk mata.
#[tauri::command]
fn set_eyes_follow(state: State<Shared>, on: bool) {
    state.eyes_follow.store(on, Ordering::Relaxed);
}

/// Jendela notch tampil bila tidak disembunyikan pengguna dan tidak tertutup app layar penuh.
fn sync_visibility(app: &AppHandle, window: &WebviewWindow) {
    let s = app.state::<Shared>();
    let visible = !s.user_hidden.load(Ordering::Relaxed) && !s.covered.load(Ordering::Relaxed);
    let _ = if visible { window.show() } else { window.hide() };
}

/// Buka jendela Pengaturan (atau bawa ke depan bila sudah terbuka). Pengaturan ada di jendela sendiri,
/// bukan di dalam notch, karena notch sempit dan hilang saat kursor menjauh.
///
/// Harus `async`: di Windows, membuat jendela dari perintah sinkron atau penangan event membuat seluruh app
/// macet (deadlock WebView2, lihat dokumentasi `WebviewWindowBuilder::build`). Perintah async berjalan di
/// thread lain, dan dari penangan event (menu tray) dipanggil lewat `tauri::async_runtime::spawn`.
#[tauri::command]
async fn open_settings(app: AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("index.html".into()))
        .title("Cognify Notch Settings")
        .inner_size(640.0, 740.0)
        .min_inner_size(520.0, 480.0)
        .center()
        .initialization_script("window.__CN_WINDOW__ = 'settings';")
        .build();
}

/// Antarmuka melaporkan ukuran notch tiap kali bentuknya berubah.
#[tauri::command]
fn set_hit_rect(state: State<Shared>, rect: HitRect) {
    *state.rect.lock().unwrap() = rect;
}

#[tauri::command]
fn set_fade_rect(state: State<Shared>, rect: HitRect) {
    *state.fade.lock().unwrap() = rect;
}

#[tauri::command]
fn set_pinned(state: State<Shared>, window: WebviewWindow, on: bool) {
    state.pinned.store(on, Ordering::Relaxed);
    let _ = window.set_ignore_cursor_events(!on);
    if on {
        let _ = window.set_focus();
    }
}

/// Pintasan keyboard global untuk membuka notch. `choice` kosong atau tidak dikenal = mati.
#[tauri::command]
fn set_hotkey(app: AppHandle, choice: String) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let (mods, code) = match choice.as_str() {
        "ctrl_alt_n" => (Modifiers::CONTROL | Modifiers::ALT, Code::KeyN),
        "ctrl_alt_space" => (Modifiers::CONTROL | Modifiers::ALT, Code::Space),
        "alt_space" => (Modifiers::ALT, Code::Space),
        "ctrl_shift_n" => (Modifiers::CONTROL | Modifiers::SHIFT, Code::KeyN),
        _ => return,
    };
    let result = gs.on_shortcut(Shortcut::new(Some(mods), code), |app, _, event| {
        if event.state() == ShortcutState::Pressed {
            let _ = app.emit("hotkey", ());
        }
    });
    let _ = result;
}

/// Isi kalender dari tautan ICS (Google Calendar, Outlook, dan lainnya). Hanya https, dan hanya
/// tautan yang diketik pengguna; tidak ada yang dikirim selain permintaan itu sendiri.
#[tauri::command]
async fn fetch_text(url: String) -> Result<String, String> {
    let url = url.trim().replacen("webcal://", "https://", 1);
    if !url.starts_with("https://") {
        return Err("Tautan harus diawali https://".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into();
        agent
            .get(&url)
            .call()
            .map_err(|e| e.to_string())?
            .body_mut()
            .with_config()
            .limit(3_000_000)
            .read_to_string()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Kurs mata uang dari Yahoo Finance (chart quote), mis. USDIDR=X.
#[tauri::command]
async fn currency_rate(from: String, to: String) -> Result<f64, String> {
    let from = from.trim().to_ascii_uppercase();
    let to = to.trim().to_ascii_uppercase();
    let valid = |code: &str| code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase());
    if !valid(&from) || !valid(&to) || from == to {
        return Err("Invalid currency pair".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let url = format!("https://query1.finance.yahoo.com/v8/finance/chart/{from}{to}=X?range=1d&interval=1d");
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).build().into();
        let body = agent.get(&url).header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131 Safari/537.36").call().map_err(|e| e.to_string())?.body_mut().with_config().limit(1_000_000).read_to_string().map_err(|e| e.to_string())?;
        let json: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        let rate = json["chart"]["result"][0]["meta"]["regularMarketPrice"].as_f64()
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or_else(|| "Yahoo Finance has no rate for this pair".to_string())?;
        Ok(rate)
    }).await.map_err(|e| e.to_string())?
}

/// Membaca file kalender .ics yang dipilih pengguna.
#[tauri::command]
fn read_ics_file(path: String) -> Result<String, String> {
    if !path.to_lowercase().ends_with(".ics") {
        return Err("Choose an .ics file".into());
    }
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if meta.len() > 3_000_000 {
        return Err("File is too large".into());
    }
    std::fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn play_chime(soft: bool) {
    std::thread::spawn(move || winsys::play_chime(soft));
}

#[tauri::command]
fn open_target(target: String) {
    winsys::open_target(&target);
}

#[tauri::command]
fn reveal(path: String) {
    winsys::reveal(&path);
}

/// Dari daftar letak file, yang masih ada.
#[tauri::command]
fn existing_paths(paths: Vec<String>) -> Vec<String> {
    paths.into_iter().filter(|p| Path::new(p).exists()).collect()
}

/// Aksi cepat file di Tray (compress, jpg, merge, text). Berjalan di thread terpisah supaya notch tetap lancar.
#[tauri::command]
async fn file_action(action: String, path: String, paths: Vec<String>) -> Result<fileactions::ActionResult, String> {
    tauri::async_runtime::spawn_blocking(move || fileactions::run(&action, &path, &paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn set_clipboard_watch(state: State<Shared>, on: bool) {
    state.clipboard_on.store(on, Ordering::Relaxed);
}

#[tauri::command]
fn set_hide_fullscreen(state: State<Shared>, on: bool) {
    state.hide_fullscreen.store(on, Ordering::Relaxed);
}

#[tauri::command]
fn clip_files() -> Vec<String> {
    winsys::clipboard_files()
}

#[tauri::command]
fn clip_set_text(text: String) {
    winsys::clipboard_set_text(&text);
}

#[tauri::command]
fn clip_set_image(data: String) {
    winsys::clipboard_set_image(&data);
}

#[tauri::command]
fn media_cmd(action: String) {
    std::thread::spawn(move || {
        winsys::init_thread();
        winsys::media_command(&action);
    });
}

#[tauri::command]
fn media_seek(seconds: f64) {
    std::thread::spawn(move || {
        winsys::init_thread();
        winsys::media_seek(seconds);
    });
}

#[tauri::command]
fn set_volume(value: f32) {
    std::thread::spawn(move || {
        winsys::init_thread();
        winsys::set_volume(value);
    });
}

#[tauri::command]
fn set_power_saver(enabled: bool) -> Result<bool, String> {
    winsys::set_power_saver(enabled)
}

#[tauri::command]
async fn audio_outputs() -> Result<Vec<winsys::AudioOutput>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        winsys::init_thread();
        winsys::audio_outputs()
    }).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_audio_output(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        winsys::init_thread();
        winsys::set_default_output(&id)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn update_supported() -> bool {
    updater::supported()
}

#[tauri::command]
async fn update_check(state: State<'_, updater::Pending>) -> Result<Option<String>, String> {
    let pending = state.inner().clone_handle();
    tauri::async_runtime::spawn_blocking(move || updater::check(&pending)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn update_download(state: State<'_, updater::Pending>) -> Result<(), String> {
    let pending = state.inner().clone_handle();
    tauri::async_runtime::spawn_blocking(move || updater::download(&pending)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn update_apply(state: State<'_, updater::Pending>) -> Result<(), String> {
    let pending = state.inner().clone_handle();
    tauri::async_runtime::spawn_blocking(move || updater::apply(&pending)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn autostart_get(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn autostart_set(app: AppHandle, on: bool) {
    let launcher = app.autolaunch();
    let _ = if on { launcher.enable() } else { launcher.disable() };
}

/// Ukuran jendela notch dalam piksel CSS (sama dengan tauri.conf.json dan WINDOW di notch.svelte.ts).
const WIN_W: f64 = 800.0;
const WIN_H: f64 = 330.0;

/// Ukuran dan tempat jendela seharusnya: 720 x 300 piksel CSS dikalikan skala layar utama (di 150% itu 1080 x 450
/// piksel fisik), menempel di tengah atas. Menghitung dengan angka 720 mentah membuat jendela bergeser ke kanan
/// di skala di atas 100%, dan di layar sempit bagian kanannya keluar dari tepi layar.
fn dock_target(window: &WebviewWindow) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    let monitor = target_monitor(window)?;
    if window.app_handle().state::<Shared>().pill.load(Ordering::Relaxed) {
        // Gaya pill: seluruh layar. Bagian di luar bentuk pill tetap tembus klik (lihat `watch_cursor`).
        // Dua piksel lebih kecil dari layar: jendela yang persis menutupi layar dianggap app layar penuh oleh Windows
        // (fitur "Sembunyi saat layar penuh" dan mode fokus), dan jendela pun berkedip hilang-muncul.
        let size = monitor.size();
        return Some((*monitor.position(), PhysicalSize::new(size.width.saturating_sub(2), size.height.saturating_sub(2))));
    }
    let scale = monitor.scale_factor();
    // Panel terbuka 620 x 244 dikalikan skala pilihan; jendela minimal 800 x 330 dan tidak lebih lebar dari layar.
    let pct = window.app_handle().state::<Shared>().panel_scale.load(Ordering::Relaxed).max(1) as f64 / 100.0;
    let win_w = WIN_W.max(620.0 * pct + 40.0);
    let win_h = WIN_H.max(244.0 * pct + 70.0);
    let size = PhysicalSize::new(((win_w * scale).round() as u32).min(monitor.size().width), (win_h * scale).round() as u32);
    let origin = monitor.position();
    let x = origin.x + (monitor.size().width as i32 - size.width as i32) / 2;
    Some((PhysicalPosition::new(x, origin.y), size))
}

/// Layar tujuan menurut pilihan "Tampil di": layar utama, atau layar tempat kursor berada.
fn target_monitor(window: &WebviewWindow) -> Option<tauri::Monitor> {
    let primary = window.primary_monitor().ok()?;
    let active = window.app_handle().state::<Shared>().display.load(Ordering::Relaxed) == 1;
    if active {
        if let (Ok(cursor), Ok(all)) = (window.cursor_position(), window.available_monitors()) {
            let hit = all.into_iter().find(|m| {
                let (p, s) = (m.position(), m.size());
                cursor.x >= p.x as f64 && cursor.x < (p.x + s.width as i32) as f64 && cursor.y >= p.y as f64 && cursor.y < (p.y + s.height as i32) as f64
            });
            if hit.is_some() {
                return hit;
            }
        }
    }
    primary
}

/// Letakkan jendela di tengah atas layar tujuan.
fn dock(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = target_monitor(window) else { return Ok(()) };
    let origin = *monitor.position();
    // Pindah dulu ke layar utama supaya skala jendela mengikuti layar itu, baru ukuran dan posisi akhirnya.
    window.set_position(origin)?;
    if let Some((pos, size)) = dock_target(window) {
        window.set_size(size)?;
        window.set_position(pos)?;
    }
    Ok(())
}

/// Dipanggil berkala: bila ukuran atau posisi jendela tidak sama dengan yang seharusnya (skala tampilan diganti,
/// resolusi berubah, monitor dicolok atau dicabut, laptop di-dock), jendela dipasang ulang.
fn ensure_docked(window: &WebviewWindow) {
    // Pada "layar yang sedang dipakai", notch hanya pindah saat sedang tertutup dan tidak disentuh.
    let shared = window.app_handle().state::<Shared>();
    if shared.display.load(Ordering::Relaxed) == 1 && (shared.inside.load(Ordering::Relaxed) || shared.pinned.load(Ordering::Relaxed)) {
        return;
    }
    let Some((pos, size)) = dock_target(window) else { return };
    let (Ok(cur_pos), Ok(cur_size)) = (window.outer_position(), window.outer_size()) else { return };
    // Toleransi 2 piksel: Windows kadang membulatkan ukuran, dan tanpa toleransi jendela dipasang ulang terus-menerus.
    let off = (cur_pos.x - pos.x).abs() > 2 || (cur_pos.y - pos.y).abs() > 2
        || (cur_size.width as i32 - size.width as i32).abs() > 2 || (cur_size.height as i32 - size.height as i32).abs() > 2;
    if off {
        let _ = dock(window);
    }
}

/// Memeriksa posisi kursor. Seberapa sering bergantung pada jaraknya ke notch: jauh = 20 kali per detik,
/// dekat (±120 px di sekitar notch) atau di dalamnya = 125 kali per detik supaya notch bereaksi hampir
/// seketika, dan saat notch disembunyikan = 4 kali per detik. Hanya saat status masuk/keluar berubah,
/// jendela diubah antara tembus klik dan menerima klik, dan antarmuka diberi tahu.
fn watch_cursor(app: AppHandle, window: WebviewWindow) {
    std::thread::spawn(move || {
        let mut inside = false;
        let mut faded = false;
        let mut wait = 50u64;
        // Untuk mata: tidur setelah 2,5 menit tanpa gerakan kursor, bangun saat bergerak lagi, dan (bila
        // diminta) arah pandang kontinu, dikirim saat gerakannya cukup terasa.
        let mut last_pos = (i32::MIN, i32::MIN);
        let mut last_move = Instant::now();
        let mut asleep = false;
        let mut look = (0.0f64, 0.0f64);
        loop {
            std::thread::sleep(Duration::from_millis(wait));
            let shared = app.state::<Shared>();
            if shared.user_hidden.load(Ordering::Relaxed) || shared.covered.load(Ordering::Relaxed) {
                wait = 250;
                continue;
            }
            let (Ok(cursor), Ok(origin), Ok(scale)) =
                (window.cursor_position(), window.outer_position(), window.scale_factor())
            else {
                continue;
            };
            let rect = *shared.rect.lock().unwrap();
            let x = (cursor.x - origin.x as f64) / scale;
            let y = (cursor.y - origin.y as f64) / scale;
            let pos = (cursor.x as i32, cursor.y as i32);
            if pos != last_pos {
                last_pos = pos;
                last_move = Instant::now();
                if asleep {
                    asleep = false;
                    let _ = app.emit("eyes-wake", ());
                }
            } else if !asleep && last_move.elapsed() > Duration::from_secs(150) {
                asleep = true;
                let _ = app.emit("eyes-sleep", ());
            }
            let want = if shared.eyes_follow.load(Ordering::Relaxed) && rect.w > 0.0 {
                let cx = x - (rect.x + rect.w / 2.0);
                let cy = y - (rect.y + 18.0);
                ((cx / 90.0).clamp(-2.4, 2.4), (cy / 70.0).clamp(-1.6, 1.6))
            } else {
                (0.0, 0.0)
            };
            // Emit smaller gaze changes so the face responds to subtle cursor motion instead of snapping between steps.
            if (want.0 - look.0).abs() > 0.025 || (want.1 - look.1).abs() > 0.025 {
                look = want;
                let _ = app.emit("eye-look", [look.0, look.1]);
            }
            let pinned = shared.pinned.load(Ordering::Relaxed);
            let now = pinned || rect.w > 0.0 && x >= rect.x && x <= rect.x + rect.w && y >= rect.y && y <= rect.y + rect.h;
            let near = now || (rect.w > 0.0 && x >= rect.x - 120.0 && x <= rect.x + rect.w + 120.0 && y >= rect.y - 120.0 && y <= rect.y + rect.h + 120.0);
            wait = if near { 8 } else { 50 };
            shared.inside.store(now, Ordering::Relaxed);
            let fade = *shared.fade.lock().unwrap();
            let over = fade.w > 0.0 && x >= fade.x && x <= fade.x + fade.w && y >= fade.y && y <= fade.y + fade.h;
            if over != faded {
                faded = over;
                let _ = app.emit("lyric-hover", over);
            }
            if now != inside {
                inside = now;
                let _ = window.set_ignore_cursor_events(!now);
                let _ = app.emit("notch-hover", now);
            }
        }
    });
}

/// Keadaan perangkat: suara, baterai, keyboard, internet, layar penuh. Hanya mengirim saat berubah.
/// Tiap jenis dibaca menurut jadwalnya sendiri, dan putaran dasarnya melambat saat tidak ada musik
/// (pengukur keras suara hanya berguna untuk equalizer).
fn watch_system(app: AppHandle, window: WebviewWindow) {
    std::thread::spawn(move || {
        winsys::init_thread();
        let (mut level, mut volume, mut power, mut caps, mut layout, mut output) = (0.0f32, None, None, false, None, None);
        let (mut online, mut covered) = (true, false);
        let (mut awake, mut capture) = (false, (false, false, false));
        let mut brightness = (winsys::BrightnessReader::new(), None::<u8>);
        let start = Instant::now();
        let (mut next_keys, mut next_bright, mut next_slow) = (start, start, start);
        let mut bright_fast_until = start;
        let mut bright_misses = 0u32;
        loop {
            let playing = app.state::<Shared>().playing.load(Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(if playing { 100 } else { 250 }));
            let now_t = Instant::now();

            // Jaga tetap menyala harus dipasang dari thread yang hidup terus.
            let want_awake = app.state::<Shared>().tools.keep_awake.load(Ordering::Relaxed);
            if want_awake != awake {
                awake = want_awake;
                winsys::keep_awake(awake);
            }

            if playing {
                let now = winsys::peak();
                if (now - level).abs() > 0.03 || (now == 0.0 && level != 0.0) {
                    level = now;
                    let _ = app.emit("level", now);
                }
            } else if level != 0.0 {
                level = 0.0;
                let _ = app.emit("level", 0.0f32);
            }

            if now_t >= next_keys {
                next_keys = now_t + Duration::from_millis(500);
                let v = winsys::volume();
                if v != volume {
                    if let Some(v) = &v {
                        let _ = app.emit("volume", v);
                    }
                    volume = v;
                }
                let c = winsys::caps_lock();
                if c != caps {
                    caps = c;
                    let _ = app.emit("caps", c);
                }
                let l = winsys::keyboard_lang();
                if l != layout {
                    if let Some(l) = &l {
                        let _ = app.emit("layout", l);
                    }
                    layout = l;
                }
            }

            // Kecerahan lewat WMI itu mahal. Diam: tiap 1,5 detik; 3 detik setelah berubah: tiap 0,3 detik
            // supaya bar mengikuti tombol; PC tanpa layar yang bisa diatur (desktop): tiap 20 detik.
            if now_t >= next_bright {
                let b = brightness.0.read();
                let mut fast = now_t < bright_fast_until;
                if b != brightness.1 {
                    if brightness.1.is_some() {
                        bright_fast_until = now_t + Duration::from_secs(3);
                        fast = true;
                    }
                    if let Some(b) = b {
                        let _ = app.emit("brightness", b);
                    }
                    brightness.1 = b;
                }
                bright_misses = if b.is_none() { (bright_misses + 1).min(5) } else { 0 };
                next_bright = now_t + Duration::from_millis(if bright_misses >= 5 { 20_000 } else if fast { 300 } else { 1500 });
            }

            if now_t >= next_slow {
                next_slow = now_t + Duration::from_secs(2);
                ensure_docked(&window);
                let p = winsys::power();
                if p != power {
                    if let Some(p) = &p {
                        let _ = app.emit("power", p);
                    }
                    power = p;
                }
                let o = winsys::output_name();
                if o != output {
                    if let Some(o) = &o {
                        let _ = app.emit("output", o);
                    }
                    output = o;
                }
                let used = if app.state::<Shared>().tools.capture_alert.load(Ordering::Relaxed) {
                    let (mic, camera) = winsys::capture_in_use();
                    (mic, camera, winsys::mic_muted() == Some(true))
                } else {
                    (false, false, false)
                };
                if used != capture {
                    capture = used;
                    let _ = app.emit("capture", serde_json::json!({ "mic": used.0, "camera": used.1, "muted": used.2 }));
                }
                let n = winsys::online();
                if n != online {
                    online = n;
                    let _ = app.emit("online", n);
                }
                let busy = winsys::fullscreen_busy() && app.state::<Shared>().hide_fullscreen.load(Ordering::Relaxed);
                if busy != covered {
                    covered = busy;
                    app.state::<Shared>().covered.store(busy, Ordering::Relaxed);
                    sync_visibility(&app, &window);
                    let _ = app.emit("fullscreen", busy);
                }
            }
        }
    });
}

/// Lagu yang sedang diputar (Spotify, browser, VLC, dan lainnya). Antarmuka menghitung posisi
/// sendiri di antara dua kiriman, jadi cukup mengirim saat ada perubahan atau posisi melompat.
fn watch_media(app: AppHandle) {
    std::thread::spawn(move || {
        winsys::init_thread();
        let mut poller = winsys::MediaPoller::new();
        let mut last: Option<(winsys::Media, Instant)> = None;
        loop {
            // Setengah detik saat musik diputar; lebih jarang bila tidak ada apa-apa yang diputar.
            let playing_now = app.state::<Shared>().playing.load(Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(if playing_now { 500 } else { 1000 }));
            let now = poller.poll();
            app.state::<Shared>().playing.store(now.as_ref().map(|m| m.playing).unwrap_or(false), Ordering::Relaxed);
            let changed = match (&now, &last) {
                (None, None) => false,
                (Some(n), Some((l, at))) => {
                    let predicted = l.position + if l.playing { at.elapsed().as_secs_f64() } else { 0.0 };
                    let mut a = n.clone();
                    let mut b = l.clone();
                    a.position = 0.0;
                    b.position = 0.0;
                    a != b || (n.position - predicted).abs() > 1.5
                }
                _ => true,
            };
            if changed {
                let _ = app.emit("media", &now);
                last = now.map(|m| (m, Instant::now()));
            }
        }
    });
}

/// Riwayat clipboard, hanya saat dinyalakan di pengaturan.
fn watch_clipboard(app: AppHandle) {
    std::thread::spawn(move || {
        winsys::init_thread();
        let mut seq = 0u32;
        let mut was_on = false;
        loop {
            let on = app.state::<Shared>().clipboard_on.load(Ordering::Relaxed);
            // Mati: cukup melihat saklarnya tiap 2 detik.
            std::thread::sleep(Duration::from_millis(if on { 700 } else { 2000 }));
            let on = app.state::<Shared>().clipboard_on.load(Ordering::Relaxed);
            if !on {
                was_on = false;
                continue;
            }
            let event = winsys::clipboard_poll(&mut seq);
            // Yang disalin sebelum fitur dinyalakan tidak dicatat.
            if !was_on {
                was_on = true;
                continue;
            }
            if let Some(event) = event {
                let _ = app.emit("clip", event);
            }
        }
    });
}

/// Unduhan selesai: file baru di folder Downloads yang ukurannya sudah berhenti bertambah.
fn watch_downloads(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(dir) = dirs::download_dir() else { return };
        let snapshot = |dir: &Path| -> HashMap<String, u64> {
            std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), e.metadata().ok()?)))
                .filter(|(_, m)| m.is_file())
                .map(|(n, m)| (n, m.len()))
                .collect()
        };
        let temp = |name: &str| {
            let l = name.to_lowercase();
            [".crdownload", ".part", ".tmp", ".download", ".opdownload"].iter().any(|x| l.ends_with(x)) || l.starts_with('.')
        };
        let mut known = snapshot(&dir);
        let mut pending: HashMap<String, u64> = HashMap::new();
        // Memeriksa semua file (satu panggilan sistem per file) mahal bila foldernya besar. Waktu ubah folder
        // berubah tiap ada file baru, dihapus, atau diganti nama (browser mengganti nama .crdownload saat selesai),
        // jadi isi folder hanya dibaca bila waktu itu berubah atau masih ada unduhan yang ditunggu.
        let stamp = |dir: &Path| std::fs::metadata(dir).and_then(|m| m.modified()).ok();
        let mut last_stamp = stamp(&dir);
        // Unduhan yang sedang berjalan (file sementara browser): ukuran terakhir, kapan terakhir bertambah, dan
        // apakah sudah dilaporkan gagal. Dipakai untuk progres di sayap dan untuk membedakan selesai, gagal, dibatalkan.
        let mut running: HashMap<String, (u64, Instant, bool)> = HashMap::new();
        // Unduhan yang file sementaranya hilang tapi belum jelas nasibnya: browser (Chrome/Edge) menamai file
        // sementara "Unconfirmed 123.crdownload" lalu menggantinya dengan nama asli, jadi file akhir baru
        // terlihat satu-dua putaran kemudian. "Dibatalkan" baru dilaporkan bila tidak ada file baru dalam jendela ini.
        let mut maybe_canceled: Vec<(String, Instant)> = Vec::new();
        let clean = |name: &str| -> String {
            let l = name.to_lowercase();
            for x in [".crdownload", ".part", ".opdownload", ".download"] {
                if l.ends_with(x) {
                    return name[..name.len() - x.len()].to_string();
                }
            }
            name.to_string()
        };
        loop {
            std::thread::sleep(Duration::from_secs(if running.is_empty() { 2 } else { 1 }));
            let current = stamp(&dir);
            if pending.is_empty() && running.is_empty() && maybe_canceled.is_empty() && current.is_some() && current == last_stamp {
                continue;
            }
            last_stamp = current;
            let now = snapshot(&dir);
            // Progres: file sementara yang ukurannya bertambah.
            let mut latest: Option<(String, u64, Instant)> = None;
            for (name, size) in &now {
                let l = name.to_lowercase();
                if ![".crdownload", ".part", ".opdownload"].iter().any(|x| l.ends_with(x)) {
                    continue;
                }
                let entry = running.entry(name.clone()).or_insert((0, Instant::now(), false));
                if *size > entry.0 {
                    *entry = (*size, Instant::now(), false);
                }
                // Yang sudah dilaporkan gagal tidak lagi ditampilkan sebagai unduhan berjalan (status macet).
                if !entry.2 && latest.as_ref().map_or(true, |(_, _, t)| entry.1 >= *t) {
                    latest = Some((name.clone(), *size, entry.1));
                }
                if !entry.2 && entry.1.elapsed() > Duration::from_secs(10) {
                    entry.2 = true; // berhenti bertambah dan file sementara masih ada: gagal (mis. internet putus)
                    let _ = app.emit("download-result", serde_json::json!({ "kind": "failed", "name": clean(name) }));
                }
            }
            let gone: Vec<String> = running.keys().filter(|n| !now.contains_key(*n)).cloned().collect();
            for name in gone {
                let (_, _, failed) = running.remove(&name).unwrap();
                // Selesai bila file akhir ada (peristiwa "download" dikirim di bawah); selain itu dibatalkan.
                if !failed && !now.contains_key(&clean(&name)) {
                    maybe_canceled.push((clean(&name), Instant::now()));
                }
            }
            maybe_canceled.retain(|(name, since)| {
                if since.elapsed() < Duration::from_secs(6) {
                    return true;
                }
                let _ = app.emit("download-result", serde_json::json!({ "kind": "canceled", "name": name }));
                false
            });
            let _ = app.emit(
                "download-progress",
                latest.map(|(n, bytes, _)| serde_json::json!({ "name": clean(&n), "bytes": bytes })),
            );
            for (name, size) in &now {
                if known.contains_key(name) || temp(name) {
                    continue;
                }
                if pending.get(name) == Some(size) && *size > 0 {
                    known.insert(name.clone(), *size);
                    pending.remove(name);
                    maybe_canceled.clear(); // file akhir muncul: itu pergantian nama, bukan pembatalan
                    let _ = app.emit("download", name);
                } else {
                    pending.insert(name.clone(), *size);
                }
            }
            pending.retain(|n, _| now.contains_key(n));
            known.retain(|n, _| now.contains_key(n));
        }
    });
}

pub fn run() {
    tauri::Builder::default()
        // Wajib didaftarkan paling awal. Peluncuran kedua langsung berhenti, dan Notch yang sudah berjalan membuka Pengaturan
        // sebagai tanda bahwa ia sudah ada (alih-alih membuka notch kedua yang menumpuk di atasnya).
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { open_settings(app).await });
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, None))
        // Skin desktop (sama dengan Skins.swift di Mac): skema skin:// untuk halaman skin, dan status skin.
        .register_uri_scheme_protocol("skin", |ctx, request| skins::protocol(ctx.app_handle(), request))
        .manage(skins::Skins::new())
        .manage(Shared::default())
        .manage(taskdock::TaskDock::default())
        .manage(updater::Pending::default())
        .invoke_handler(tauri::generate_handler![
            file_action,
            tools::tools_options,
            tools::set_keep_awake,
            tools::mic_muted,
            tools::set_mic_muted,
            tools::snip,
            tools::cleaning_start,
            tools::cleaning_lock,
            tools::cleaning_stop,
            skins::skins_state,
            skins::skins_set_enabled,
            skins::skins_set_option,
            skins::skins_set_scale,
            skins::skins_save_lyrics,
            skins::skins_set_arranging,
            skins::skins_reset_positions,
            skins::skins_reveal,
            skins::skins_reload,
            skins::skins_save_mimik,
            skins::skins_save_presets,
            skins::skins_react,
            skins::skins_push,
            skins::skins_audio,
            skins::skins_hover,
            skins::skins_notice,
            set_hit_rect,
            set_fade_rect,
            open_settings,
            set_eyes_follow,
            uptime_days,
            set_pinned,
            set_display,
            set_panel_scale,
            set_layout,
            write_text_file,
            read_text_file,
            play_chime,
            set_hotkey,
            fetch_text,
            currency_rate,
            link::link_consent,
            link::link_write,
            link::link_clear,
            link::link_read_agenda,
            link::link_read_hub,
            link::link_send,
            link::link_take_result,
            read_ics_file,
            open_target,
            reveal,
            existing_paths,
            set_clipboard_watch,
            set_hide_fullscreen,
            clip_files,
            clip_set_text,
            clip_set_image,
            media_cmd,
            media_seek,
            set_volume,
            audio_outputs,
            set_audio_output,
            set_power_saver,
            update_supported,
            update_check,
            update_download,
            update_apply,
            autostart_get,
            autostart_set,
            taskdock::taskdock_open,
            taskdock::taskdock_close,
            taskdock::taskdock_resize,
            taskdock::taskdock_snapshot,
            taskdock::taskdock_activate,
            taskdock::taskdock_toggle,
            taskdock::taskdock_close_window,
            taskdock::taskdock_icon,
            taskdock::taskdock_keys,
            taskdock::taskbar_hide,
            taskdock::taskbar_peek
        ])
        .on_window_event(|window, event| {
            // Layar bersih-bersih ditutup dengan cara apa pun: keyboard dibuka.
            if window.label().starts_with("cleaning-") && matches!(event, WindowEvent::Destroyed) {
                tools::stop_cleaning(window.app_handle());
            }
            // File yang dijatuhkan ke notch masuk Tray (bukan yang dijatuhkan ke jendela lain).
            if window.label() != "notch" {
                return;
            }
            if let WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) = event {
                let list: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
                let _ = window.emit("files-dropped", list);
            }
        })
        .setup(|app| {
            // Taskbar Windows yang tertinggal tersembunyi oleh app yang macet dikembalikan sebelum apa pun.
            taskdock::recover(app.handle());
            skins::start(app.handle());
            let window = app.get_webview_window("notch").expect("notch window missing");
            dock(&window)?;
            window.set_ignore_cursor_events(true)?;
            window.show()?;

            // Ikon di area ikon tersembunyi taskbar: klik kiri menyembunyikan atau menampilkan notch,
            // klik kanan membuka menu.
            let toggle = MenuItem::with_id(app, "toggle", "Hide notch", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "Settings…", true, None::<&str>)?;
            let taskbar = MenuItem::with_id(app, "taskbar", "Restore Windows taskbar", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle, &settings, &taskbar, &PredefinedMenuItem::separator(app)?, &quit])?;
            let toggle_label = toggle.clone();
            let flip = move |app: &AppHandle| {
                let s = app.state::<Shared>();
                let hidden = !s.user_hidden.load(Ordering::Relaxed);
                s.user_hidden.store(hidden, Ordering::Relaxed);
                let _ = toggle_label.set_text(if hidden { "Show notch" } else { "Hide notch" });
                if let Some(w) = app.get_webview_window("notch") {
                    sync_visibility(app, &w);
                }
            };
            let flip_menu = flip.clone();
            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().expect("icon missing"))
                .tooltip("Cognify Notch")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "toggle" => flip_menu(app),
                    "settings" => {
                        let app = app.clone();
                        tauri::async_runtime::spawn(async move { open_settings(app).await });
                    }
                    // Jalan keluar bila dock bermasalah: taskbar Windows kembali apa pun keadaannya.
                    "taskbar" => {
                        let _ = taskdock::taskbar_hide(app.clone(), false);
                        let _ = app.emit("taskdock-restored", ());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(move |tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        flip(tray.app_handle());
                    }
                })
                .build(app)?;

            watch_system(app.handle().clone(), window.clone());
            watch_media(app.handle().clone());
            watch_clipboard(app.handle().clone());
            watch_downloads(app.handle().clone());
            tools::watch_screenshots(app.handle().clone());
            watch_cursor(app.handle().clone(), window);
            taskdock::watch(app.handle().clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Cognify Notch gagal dibangun")
        .run(|app, event| {
            // Keluar dengan cara apa pun: taskbar Windows yang kita sembunyikan dikembalikan.
            if let tauri::RunEvent::Exit = event {
                taskdock::restore(app);
                tools::restore(app);
            }
        });
}
