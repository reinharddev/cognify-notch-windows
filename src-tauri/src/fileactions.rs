//! Aksi cepat untuk file di Tray, sama dengan versi Mac: kompres gambar, ubah ke JPG, gabung PDF, dan
//! salin teks. Semuanya di komputer ini; Cognify tidak diperlukan. File asli tidak diubah: hasilnya file
//! baru di folder yang sama. Bagian yang butuh Windows (HEIC, render halaman PDF, pengenalan teks)
//! lewat `winsys`, sisanya Rust murni supaya bisa diuji di platform mana pun.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage};
use lopdf::{Document, Object, ObjectId};
use serde::Serialize;

use crate::winsys;

/// Sisi terpanjang gambar yang dikompres.
const MAX_SIDE: u32 = 2560;
/// Halaman PDF pindai yang dibaca dengan pengenalan teks.
const MAX_OCR_PAGES: usize = 20;
/// PDF dianggap punya teks asli bila isinya lebih panjang dari ini.
const MIN_PDF_TEXT: usize = 20;

#[derive(Serialize, Debug)]
pub struct ActionResult {
    /// File baru yang dibuat, bila ada.
    pub output: Option<String>,
    pub message: String,
    /// Teks yang harus disalin ke clipboard (aksi "Copy text").
    pub text: Option<String>,
}

fn ext(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn is_heic(path: &Path) -> bool {
    matches!(ext(path).as_str(), "heic" | "heif")
}

fn is_pdf(path: &Path) -> bool {
    ext(path) == "pdf"
}

/// Nama yang belum dipakai di folder yang sama: "foto compressed.jpg", lalu "foto compressed 2.jpg".
fn free_path(dir: &Path, base: &str, extension: &str) -> PathBuf {
    let mut path = dir.join(format!("{base}.{extension}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} {n}.{extension}"));
        n += 1;
    }
    path
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

fn human(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1_048_576.0 {
        format!("{:.1} MB", b / 1_048_576.0)
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn stem(path: &Path) -> String {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("file").to_string()
}

fn folder(path: &Path) -> PathBuf {
    path.parent().map(Path::to_path_buf).unwrap_or_default()
}

// ---------- Gambar ----------

/// Gambar dengan orientasi benar. HEIC dibaca lewat Windows (butuh ekstensi HEIF dari Microsoft Store).
fn load_image(path: &Path) -> Result<DynamicImage, String> {
    if is_heic(path) {
        let (width, height, rgba) = winsys::decode_image(&path.to_string_lossy())?;
        return image::RgbaImage::from_raw(width, height, rgba)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(|| "Couldn't read this file".to_string());
    }
    let mut decoder = ImageReader::open(path)
        .map_err(|_| "Couldn't read this file".to_string())?
        .with_guessed_format()
        .map_err(|_| "Couldn't read this file".to_string())?
        .into_decoder()
        .map_err(|_| "Couldn't read this file".to_string())?;
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| "Couldn't read this file".to_string())?;
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

/// RGB di atas latar putih (JPEG tidak punya transparansi).
fn flatten(image: &DynamicImage) -> RgbImage {
    let rgba = image.to_rgba8();
    let mut out = RgbImage::new(rgba.width(), rgba.height());
    for (x, y, p) in rgba.enumerate_pixels() {
        let a = u32::from(p[3]);
        let mix = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
        out.put_pixel(x, y, image::Rgb([mix(p[0]), mix(p[1]), mix(p[2])]));
    }
    out
}

fn write_jpeg(image: &RgbImage, path: &Path, quality: u8) -> Result<(), String> {
    let file = fs::File::create(path).map_err(|e| e.to_string())?;
    JpegEncoder::new_with_quality(std::io::BufWriter::new(file), quality)
        .encode_image(image)
        .map_err(|e| {
            let _ = fs::remove_file(path);
            e.to_string()
        })
}

pub fn compress_image(path: &Path) -> Result<ActionResult, String> {
    let mut image = load_image(path)?;
    if image.width().max(image.height()) > MAX_SIDE {
        image = image.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Lanczos3);
    }
    let out = free_path(&folder(path), &format!("{} compressed", stem(path)), "jpg");
    write_jpeg(&flatten(&image), &out, 72)?;
    let (before, after) = (size(path), size(&out));
    if after >= before {
        let _ = fs::remove_file(&out);
        return Err("This image is already small".into());
    }
    Ok(ActionResult { output: Some(out.to_string_lossy().into()), message: format!("{} to {}", human(before), human(after)), text: None })
}

pub fn convert_to_jpg(path: &Path) -> Result<ActionResult, String> {
    let image = load_image(path)?;
    let out = free_path(&folder(path), &stem(path), "jpg");
    write_jpeg(&flatten(&image), &out, 92)?;
    Ok(ActionResult { output: Some(out.to_string_lossy().into()), message: "Saved as JPG".into(), text: None })
}

// ---------- PDF ----------

/// Nilai atribut halaman, naik lewat `Parent` bila halamannya sendiri tidak punya.
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut id = page;
    for _ in 0..32 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(value) = dict.get(key) {
            return Some(value.clone());
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// Gabungkan PDF sesuai urutan `paths`. Hasilnya di folder file pertama.
pub fn merge_pdfs(paths: &[PathBuf]) -> Result<ActionResult, String> {
    if paths.len() < 2 {
        return Err("Put at least two PDFs on the shelf".into());
    }
    let mut max_id = 1;
    let mut pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut merged = Document::with_version("1.5");

    for path in paths {
        let mut doc = Document::load(path).map_err(|_| "Couldn't read this file".to_string())?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        for (_, id) in doc.get_pages() {
            // Ukuran halaman, rotasi, dan resource sering diwarisi dari node Pages asal; salin ke halamannya
            // karena hasil gabungan memakai satu node Pages.
            let inherited: Vec<(&[u8], Object)> =
                [&b"MediaBox"[..], b"CropBox", b"Rotate", b"Resources"].into_iter().filter_map(|key| inherited(&doc, id, key).map(|v| (key, v))).collect();
            if let Ok(Object::Dictionary(dict)) = doc.get_object(id).map(|o| o.to_owned()) {
                let mut dict = dict;
                for (key, value) in inherited {
                    if !dict.has(key) {
                        dict.set(key, value);
                    }
                }
                pages.insert(id, Object::Dictionary(dict));
            }
        }
        objects.extend(doc.objects);
    }

    let mut catalog: Option<(ObjectId, Object)> = None;
    let mut pages_root: Option<(ObjectId, Object)> = None;
    for (id, object) in &objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => catalog = Some((catalog.as_ref().map_or(*id, |c| c.0), object.clone())),
            b"Pages" => {
                if let Ok(dict) = object.as_dict() {
                    let mut dict = dict.clone();
                    if let Some((_, old)) = &pages_root {
                        if let Ok(old) = old.as_dict() {
                            dict.extend(old);
                        }
                    }
                    pages_root = Some((pages_root.as_ref().map_or(*id, |p| p.0), Object::Dictionary(dict)));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(*id, object.clone());
            }
        }
    }
    let (Some((catalog_id, catalog_object)), Some((pages_id, pages_object))) = (catalog, pages_root) else {
        return Err("Couldn't read this file".into());
    };

    for (id, object) in &pages {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", pages_id);
            merged.objects.insert(*id, Object::Dictionary(dict));
        }
    }
    let count = pages.len() as u32;
    if let Ok(dict) = pages_object.as_dict() {
        let mut dict = dict.clone();
        dict.set("Count", count);
        dict.set("Kids", pages.keys().map(|id| Object::Reference(*id)).collect::<Vec<_>>());
        merged.objects.insert(pages_id, Object::Dictionary(dict));
    }
    if let Ok(dict) = catalog_object.as_dict() {
        let mut dict = dict.clone();
        dict.set("Pages", pages_id);
        dict.remove(b"Outlines");
        merged.objects.insert(catalog_id, Object::Dictionary(dict));
    }
    merged.trailer.set("Root", catalog_id);
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.adjust_zero_pages();
    merged.compress();

    let out = free_path(&folder(&paths[0]), "Merged", "pdf");
    merged.save(&out).map_err(|e| e.to_string())?;
    Ok(ActionResult {
        output: Some(out.to_string_lossy().into()),
        message: format!("{} PDFs merged, {} pages", paths.len(), count),
        text: None,
    })
}

// ---------- Teks ----------

/// Teks asli PDF; kosong bila PDF ini pindaian atau tidak bisa diurai.
fn pdf_text(path: &Path) -> String {
    let Ok(doc) = Document::load(path) else { return String::new() };
    let numbers: Vec<u32> = doc.get_pages().keys().copied().collect();
    doc.extract_text(&numbers).unwrap_or_default().trim().to_string()
}

fn ocr(width: usize, height: usize, rgba: &[u8]) -> Result<String, String> {
    winsys::recognize_text(width, height, rgba)
}

/// Teks gambar (dikenali di komputer ini) atau PDF (teks aslinya; PDF pindai dibaca halaman demi halaman).
pub fn extract_text(path: &Path) -> Result<ActionResult, String> {
    let text;
    if is_pdf(path) {
        let mut found = pdf_text(path);
        if found.chars().filter(|c| !c.is_whitespace()).count() < MIN_PDF_TEXT {
            let mut pages = Vec::new();
            for (width, height, rgba) in winsys::pdf_pages(&path.to_string_lossy(), MAX_OCR_PAGES)? {
                pages.push(ocr(width, height, &rgba)?);
            }
            found = pages.join("\n\n").trim().to_string();
        }
        text = found;
    } else {
        let rgba = load_image(path)?.to_rgba8();
        text = ocr(rgba.width() as usize, rgba.height() as usize, rgba.as_raw())?.trim().to_string();
    }
    if text.is_empty() {
        return Err("No text found in this file".into());
    }
    Ok(ActionResult { output: None, message: "Text copied".into(), text: Some(text) })
}

/// Satu pintu untuk perintah Tauri. `paths` dipakai aksi gabung (urutan = urutan gabung).
pub fn run(action: &str, path: &str, paths: &[String]) -> Result<ActionResult, String> {
    let path = Path::new(path);
    if !path.exists() {
        return Err("This file is gone".into());
    }
    match action {
        "compress" => compress_image(path),
        "jpg" => convert_to_jpg(path),
        "merge" => merge_pdfs(&paths.iter().map(PathBuf::from).collect::<Vec<_>>()),
        "text" => extract_text(path),
        _ => Err("Unknown action".into()),
    }
}
