//! Alat sekali klik (halaman Tools): jaga PC tetap menyala, teks dan QR dari area layar, bisukan
//! mikrofon, tanda mikrofon/kamera dipakai, dan kunci keyboard untuk dibersihkan. Semuanya di PC ini.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR, PWSTR};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eCapture, eConsole, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_QWORD};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_QUIT};

/// Berlaku selama thread pemanggil hidup, jadi dipanggil dari thread pemantau sistem.
pub fn keep_awake(on: bool) {
    let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS };
    unsafe { SetThreadExecutionState(flags) };
}

// ---------- Mikrofon ----------
fn microphone() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        enumerator.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// `None` = tidak ada mikrofon.
pub fn mic_muted() -> Option<bool> {
    unsafe { Some(microphone()?.GetMute().ok()?.as_bool()) }
}

pub fn set_mic_muted(muted: bool) -> Result<(), String> {
    let mic = microphone().ok_or("No microphone found")?;
    unsafe { mic.SetMute(muted, std::ptr::null()).map_err(|e| e.message()) }
}

// ---------- Mikrofon dan kamera sedang dipakai ----------
// Windows mencatat pemakaian per app di ConsentStore (sumber ikon mikrofon di taskbar):
// LastUsedTimeStop bernilai 0 selama app masih memakainya.
pub fn capture_in_use() -> (bool, bool) {
    let in_use = |device: &str| {
        let path = format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\{device}");
        any_open(&path) || any_open(&format!("{path}\\NonPackaged"))
    };
    (in_use("microphone"), in_use("webcam"))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn any_open(path: &str) -> bool {
    let path = wide(path);
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()), None, KEY_READ, &mut key).is_err() {
            return false;
        }
        let mut found = false;
        for index in 0.. {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            // Pemakaian oleh Notch sendiri (cermin kamera, tes mikrofon) tidak dihitung.
            if String::from_utf16_lossy(&name[..len as usize]).contains("cognify-notch") {
                continue;
            }
            let mut stop = 1u64;
            let mut size = 8u32;
            let read = RegGetValueW(key, PCWSTR(name.as_ptr()), w!("LastUsedTimeStop"), RRF_RT_REG_QWORD, None, Some((&mut stop as *mut u64).cast()), Some(&mut size));
            if read.is_ok() && stop == 0 {
                found = true;
                break;
            }
        }
        let _ = RegCloseKey(key);
        found
    }
}

// ---------- Potongan layar ----------
/// Hanya permintaan terakhir yang ditunggu; permintaan baru membatalkan yang lama.
static SNIP: AtomicU32 = AtomicU32::new(0);

/// Menunggu gambar baru di clipboard setelah alat potong Windows dibuka (`ms-screenclip:`).
/// `None` = dibatalkan (Esc) atau tidak ada pilihan dalam satu menit. Hasil: lebar, tinggi, RGBA.
pub fn wait_for_snip(open: impl FnOnce()) -> Option<(usize, usize, Vec<u8>)> {
    let id = SNIP.fetch_add(1, Ordering::SeqCst) + 1;
    let before = unsafe { GetClipboardSequenceNumber() };
    open();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(60) && SNIP.load(Ordering::SeqCst) == id {
        std::thread::sleep(Duration::from_millis(250));
        if unsafe { GetClipboardSequenceNumber() } == before {
            continue;
        }
        if let Some(image) = arboard::Clipboard::new().ok().and_then(|mut c| c.get_image().ok()) {
            return Some((image.width, image.height, image.bytes.into_owned()));
        }
    }
    None
}

/// Pengenalan teks bawaan Windows (di perangkat). `rgba` berukuran lebar x tinggi x 4.
pub fn recognize_text(width: usize, height: usize, rgba: &[u8]) -> Result<String, String> {
    let run = || -> windows::core::Result<String> {
        // Mesin OCR menerima BGRA; alfa dari clipboard sering nol, jadi diisi penuh.
        let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bgra)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, width as i32, height as i32)?;
        let result = OcrEngine::TryCreateFromUserProfileLanguages()?.RecognizeAsync(&bitmap)?.get()?;
        let mut lines = Vec::new();
        for line in result.Lines()? {
            lines.push(line.Text()?.to_string());
        }
        Ok(lines.join("\n"))
    };
    run().map_err(|e| format!("Windows couldn't read text here: {}", e.message()))
}

// ---------- Kunci keyboard ----------
/// Thread pemegang kait keyboard; 0 = keyboard bebas.
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn swallow(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Nilai bukan nol: tombol tidak diteruskan. Ctrl+Alt+Del ditangani Windows di luar kait ini.
    if code >= 0 {
        return LRESULT(1);
    }
    CallNextHookEx(None, code, wparam, lparam)
}

pub fn lock_keyboard() -> bool {
    if HOOK_THREAD.load(Ordering::SeqCst) != 0 {
        return true;
    }
    let (ready, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(swallow), Some(module.into()), 0) else {
            let _ = ready.send(false);
            return;
        };
        // Antrean pesan dibuat dulu supaya WM_QUIT dari `unlock_keyboard` tidak hilang.
        let mut message = MSG::default();
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        HOOK_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        let _ = ready.send(true);
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
        let _ = UnhookWindowsHookEx(hook);
    });
    wait.recv().unwrap_or(false)
}

pub fn unlock_keyboard() {
    let thread = HOOK_THREAD.swap(0, Ordering::SeqCst);
    if thread != 0 {
        unsafe {
            let _ = PostThreadMessageW(thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}
