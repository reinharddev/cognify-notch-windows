//! Bagian yang bicara langsung dengan Windows. Tidak bergantung pada Tauri, supaya mudah diperiksa
//! sendiri. Di platform lain semua fungsi mengembalikan nilai kosong, jadi proyek tetap bisa
//! dikompilasi di Mac untuk pemeriksaan tipe.

use serde::Serialize;

#[cfg(windows)]
mod imp;
#[cfg(not(windows))]
#[path = "stub.rs"]
mod imp;

pub use imp::*;

#[cfg(windows)]
mod tools;
#[cfg(windows)]
pub use tools::*;

#[cfg(windows)]
mod files;
#[cfg(windows)]
pub use files::*;

mod dock;
pub use dock::*;

#[derive(Clone, PartialEq, Serialize)]
pub struct Power {
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
    pub power_saver: bool,
    pub power_saver_available: bool,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Volume {
    pub volume: f32,
    pub muted: bool,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct AudioOutput {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, PartialEq, Serialize)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub app: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    /// Sampul sebagai data URL (PNG atau JPEG), bila ada.
    pub thumb: Option<String>,
    /// Acak nyala/mati; None = pemutar tidak melaporkan.
    pub shuffle: Option<bool>,
    /// Ulangi: 0 mati, 1 semua, 2 satu lagu; None = pemutar tidak melaporkan.
    pub repeat: Option<u8>,
}

#[derive(Clone, Serialize)]
pub struct ClipEvent {
    /// "text", "link", atau "image"
    pub kind: &'static str,
    pub text: String,
    pub image: Option<String>,
    pub app: Option<String>,
}

/// Jendela yang tampil di taskbar, untuk dock.
#[derive(Clone, PartialEq, Serialize)]
pub struct DockWindow {
    /// Pegangan jendela (HWND) sebagai bilangan bulat.
    pub id: i64,
    pub title: String,
    /// Jalur program, mis. `C:\\Program Files\\App\\app.exe`.
    pub exe: String,
    /// Nama tampilan dari nama berkas program.
    pub name: String,
    /// Jendela ini sedang di depan.
    pub active: bool,
}
