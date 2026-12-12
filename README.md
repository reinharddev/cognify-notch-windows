# Cognify Notch untuk Windows (Beta)

> **Catatan (2026-12-13):** Cognify kini bagian dari Nusaforma Technologies ([cognify.nusaforma.com](https://cognify.nusaforma.com)). Kode sumber versi sampai 0.5.0 berlisensi AGPL-3.0 dan tetap tersedia di repo ini beserta tag rilisnya. **Versi berikutnya tidak dipublikasikan kodenya.** Repo ini tetap menjadi tempat rilis dan pembaruan app. Versi yang sudah dirilis tidak berubah lisensinya.
>
> **Note:** Source code up to version 0.5.0 is licensed under AGPL-3.0 and stays available in this repository and its release tags. **Later versions are not published as source.** This repository remains the home of releases and app updates; the license of versions already released does not change.

Notch di tengah atas layar Windows: pil kecil yang membesar menjadi panel saat kursor mendekat.
Ini versi Windows dari Cognify Notch (macOS). Semua fitur yang bisa dipindah sudah ditulis, tetapi
belum pernah dijalankan di Windows; status tiap fitur ada di [docs/FITUR.md](docs/FITUR.md).

## Teknologi

Tauri 2 (Rust) dan Svelte 5. Jendela transparan selebar panel terbuka, selalu di atas, dan tembus
klik saat notch diam. Rust membaca posisi kursor dan memberi tahu antarmuka saat kursor masuk atau
keluar dari bentuk notch.

## Menjalankan

Di Windows (butuh Node 22 dan Rust):

```bash
npm install
npm run tauri -- dev
```

Hanya tampilan, di browser biasa (hover memakai pointer, tanpa Rust):

```bash
npm run dev
```

## Membangun installer

Installer dibuat [Velopack](https://velopack.io) oleh GitHub Actions di server Windows
(`.github/workflows/build.yml`; salinan acuannya ada di `ci/build.yml`). Hasilnya: `Setup.exe` satu klik,
paket pembaruan, dan `releases.win.json`. Semua file itu diunggah ke rilis GitHub yang ditandai Latest.
App yang terpasang memeriksa rilis Latest itu dan memperbarui dirinya sendiri.

Installer belum ditandatangani, jadi Windows menampilkan peringatan SmartScreen: klik More info,
lalu Run anyway.

## Lisensi

[AGPL-3.0](LICENSE).

## Language

The interface is English only.
