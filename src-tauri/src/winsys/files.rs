//! Membaca gambar HEIC dan merender halaman PDF lewat komponen bawaan Windows (WinRT), untuk aksi
//! cepat file di Tray. Hasilnya piksel RGBA mentah; sisanya diurus `fileactions`.

use windows::core::{Interface, HSTRING};
use windows::Data::Pdf::PdfDocument;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStream, InMemoryRandomAccessStream};
use windows::Storage::{FileAccessMode, StorageFile};

/// Piksel RGBA dari decoder, dengan orientasi EXIF diterapkan.
fn pixels(decoder: &BitmapDecoder) -> windows::core::Result<(u32, u32, Vec<u8>)> {
    let bitmap = decoder
        .GetSoftwareBitmapTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Straight,
            &BitmapTransform::new()?,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .get()?;
    let (width, height) = (bitmap.PixelWidth()? as u32, bitmap.PixelHeight()? as u32);
    let buffer = windows::Storage::Streams::Buffer::Create(width * height * 4)?;
    bitmap.CopyToBuffer(&buffer)?;
    let mut bgra = vec![0u8; buffer.Length()? as usize];
    DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bgra)?;
    for p in bgra.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Ok((width, height, bgra))
}

/// Gambar apa pun yang dikenali Windows (HEIC butuh ekstensi "HEIF Image Extensions" dari Microsoft Store).
pub fn decode_image(path: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let run = || -> windows::core::Result<(u32, u32, Vec<u8>)> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?;
        let stream = file.OpenAsync(FileAccessMode::Read)?.get()?;
        let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
        pixels(&decoder)
    };
    run().map_err(|e| {
        format!("Windows couldn't read this photo. For HEIC, install “HEIF Image Extensions” from the Microsoft Store ({})", e.message())
    })
}

/// Tiap halaman PDF (sampai `max`) sebagai piksel RGBA, untuk dibaca dengan pengenalan teks.
pub fn pdf_pages(path: &str, max: usize) -> Result<Vec<(usize, usize, Vec<u8>)>, String> {
    let run = || -> windows::core::Result<Vec<(usize, usize, Vec<u8>)>> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?;
        let document = PdfDocument::LoadFromFileAsync(&file)?.get()?;
        let mut out = Vec::new();
        for index in 0..document.PageCount()?.min(max as u32) {
            let page = document.GetPage(index)?;
            let options = windows::Data::Pdf::PdfPageRenderOptions::new()?;
            options.SetDestinationWidth((page.Size()?.Width * 2.0) as u32)?;
            let stream = InMemoryRandomAccessStream::new()?;
            page.RenderWithOptionsToStreamAsync(&stream, &options)?.get()?;
            let stream: IRandomAccessStream = stream.cast()?;
            let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
            let (width, height, rgba) = pixels(&decoder)?;
            out.push((width as usize, height as usize, rgba));
        }
        Ok(out)
    };
    run().map_err(|e| format!("Windows couldn't read this PDF: {}", e.message()))
}
