# Peta fitur: Mac ke Windows

Sumber: versi Mac di `notch/`.

Arti status:
- **selesai di browser**: logika dan tampilan sudah dicoba di browser (`npm run dev`); tidak butuh Windows.
- **ditulis**: kodenya ada dan lolos pemeriksaan tipe (kode Windows diperiksa untuk target `x86_64-pc-windows-msvc`), tetapi belum pernah dijalankan di Windows. Dianggap belum terbukti sampai dicoba di Windows 11.
- **belum**: belum dikerjakan.

Catatan teknis: "Equalizer" mengikuti keras suara keluar (peak meter Windows), bukan spektrum per frekuensi seperti di Mac.
Sinkron Pengingat Apple dan Siri Shortcuts tidak ada di Windows: Daftar tugas hanya lokal, Pintasan dibuat sendiri.

| Fitur | Cara di Windows | Catatan | Status |
|---|---|---|---|
| Notch, hover, 11 halaman | Jendela Tauri transparan, kursor dibaca Rust | Windows tidak punya notch fisik, jadi bentuknya pil di tengah atas | ditulis |
| Musik dan sampul | Windows media session (SMTC), lewat crate `windows` | Spotify, browser, VLC, dan lainnya terbaca | teruji di Windows 11 (Spotify) |
| Lirik tersinkron | LRCLIB, sama dengan Mac | Hanya butuh internet | ditulis |
| Equalizer mengikuti suara | WASAPI loopback | Tanpa izin tambahan | ditulis |
| Agenda dan tombol Gabung | Kalender ICS (tautan rahasia Google Calendar atau Outlook, atau file .ics); tombol Gabung 10 menit sebelum acara; pengingat 5 menit sebelumnya | Windows tidak punya Calendar API bersama. Permintaan internet hanya ke tautan yang kamu ketik, tiap 15 menit. Pengulangan sederhana saja (harian, mingguan, bulanan, tahunan) | ditulis |
| Catatan cepat, kalkulator, konversi | Portabel (TypeScript) | Port `Calc.swift` | selesai di browser |
| Rekam suara jadi catatan | Tidak dikerjakan | Pengenalan ucapan bawaan Windows mengirim suara ke server Microsoft. Versi Mac sengaja hanya di perangkat; tanpa model offline yang bisa dibundel, fitur ini ditunda daripada melanggar prinsip itu | ditunda |
| Pomodoro, Stopwatch, Timer | Portabel | Port `Timers.swift` | selesai di browser |
| Pengingat Minum | Portabel, notifikasi Windows |  | selesai di browser |
| Daftar tugas | Portabel | Sinkron ke Pengingat Apple tidak ada di Windows | selesai di browser |
| Clipboard | Pendengar clipboard Windows | Lewati isi pengelola kata sandi (format clipboard yang dikecualikan) | ditulis |
| Tray file | Tempel file dari File Explorer (Ctrl+C lalu Ctrl+V) dan pemilih file; seret file belum jalan | Windows menolak drop di jendela notch (kursor tanda larangan); sebab belum ditemukan | tempel dan pilih file teruji di Windows 11; seret belum jalan |
| Cermin | `getUserMedia` di webview | Izin kamera Windows | ditulis |
| Pintasan keyboard membuka notch | Ctrl+Alt+N bawaan (bisa diganti di Pengaturan); tekan lagi atau Esc untuk menutup, panah untuk ganti halaman | Pintasan global lewat plugin Tauri | ditulis |
| Pintasan | Tidak ada padanan Siri Shortcuts | Usulan: pintasan yang ditentukan pengguna (buka app, tautan) | ditulis |
| Kabar: charger dan baterai | Windows power status |  | ditulis |
| Kabar: AirPods dan headphone | Hanya nama perangkat Bluetooth | Baterai belum tentu terbaca | ditulis (nama perangkat suara) |
| Kabar: unduhan | Pantau folder Downloads |  | ditulis |
| Kabar: Caps Lock, bahasa keyboard | Hook keyboard Windows |  | ditulis |
| Kabar: internet putus | Status jaringan Windows |  | ditulis |
| Volume dan kecerahan | Volume lewat WASAPI, kecerahan lewat WMI (laptop); perubahan tampil sebagai kabar di pil | Di PC desktop tidak ada kabar kecerahan | ditulis |
| Sembunyi saat layar penuh | Deteksi jendela layar penuh |  | ditulis |
| Cuaca | Open-Meteo, sama dengan Mac | Mati bawaan | selesai di browser |
| Buka saat Windows dinyalakan | Registry Run (build GitHub) atau StartupTask (build Store) |  | ditulis |
| Update otomatis | Pengecek versi dari Releases (build GitHub); tidak ada di build Store |  | ditulis (cek versi, buka halaman unduh) |
| Output suara | Tombol Output di halaman Musik membuka pengaturan suara Windows | API pengganti output tidak resmi (kebijakan Store 10.2.8) | selesai |
| Kartu kabar dan HUD ala Mac | Kartu (ikon bulat berwarna, judul, keterangan, nilai) untuk charger tersambung/dicabut/penuh, baterai lemah (20% dan 10%), output suara baru, unduhan selesai, Caps Lock, bahasa keyboard, internet; HUD volume dan kecerahan dengan garis level 46x5 di sayap kanan, tampil 1,6 detik | Windows tidak melaporkan "terputus" untuk perangkat suara, hanya output baru yang jadi default | diuji di browser dengan data tiruan |
| Mata | Gaya Mac (kedip acak 5 sampai 10 detik, tidur dengan "z" setelah 2,5 menit tanpa gerak kursor, menyapa saat bangun). Pengaturan: tampilkan atau sembunyikan mata, gerak "berkedip" atau "ikuti kursor" (dibulatkan ke beberapa langkah, dikirim hanya saat berubah) | Ikuti kursor sedikit lebih boros daya; ada catatan di Pengaturan | diuji di browser; sisi Rust hanya lolos kompilasi |
| Pomodoro | Susunan sama dengan Mac: cincin, pilihan mode, durasi, preset, titik sesi, tombol main bulat besar | | diuji di browser |
| Pengaturan | Jendela sendiri (bukan di dalam notch): tampilan, umum, fitur, kota dan kalender, pembaruan; terbuka dari tombol gigi atau menu tray | Notch sempit dan menutup saat kursor menjauh. Perubahan dibagikan ke jendela notch lewat penyimpanan bersama dan peristiwa `prefs-changed` | diuji di browser (`?w=settings`); jendela Tauri belum diuji di Windows |
| Lebar notch saat tertutup | Slider 70 sampai 200 px (bawaan 130); sayap musik selalu 80 px lebih lebar; panel terbuka tidak berubah | Windows tidak punya poni, jadi pil lebar menutupi tab browser | diuji di browser |
| Tinggi notch saat tertutup | Slider 24 sampai 56 px (bawaan 36), terpisah dari lebar; sayap musik, HUD, dan kartu ikut bergeser sebesar selisihnya. Hanya gaya notch (pill tetap 36) | Seperti ukuran notch di Mac | belum diuji di Windows |
| Potong gambar latar | Di Latar panel > Gambar: seret bingkai di atas gambar utuh untuk memilih bagian yang tampil (atas, bawah, kiri, kanan), plus zoom 100 sampai 300% (penggeser, tombol plus/minus, atau gulir), dan Atur ulang; panah keyboard juga bisa | Sebelumnya gambar selalu terpotong di tengah | belum diuji di Windows |
| Notch diam ikut latar | Warna, gradien, atau gambar latar dipakai juga di notch tertutup (bukan hanya panel terbuka dan pill); mode Gambar memakai gambarnya di notch diam. Pilihan di Pengaturan > Tampilan > Latar panel; mati = notch tertutup hitam | Bawaan nyala | diuji di browser |
| Latar jendela Pengaturan | Mengikuti tema: warna, gradien, atau gambar (dengan potongan, buram, dan peredam), serta warna aksen; Bawaan memakai latar ungu lama. Saklar "Pakai juga di Pengaturan" (bawaan nyala) mematikan gambar di jendela ini saja | | belum diuji di Windows |
| Latar sampul di Musik | Cahaya warna sampul di belakang lirik memudar ke semua sisi lewat mask radial (bukan `clip-path`, yang memotong blur jadi kotak) | | diuji di browser |
| Ikon tray | Klik kiri menyembunyikan atau menampilkan notch; menu klik kanan: sembunyikan/tampilkan, Pengaturan, Keluar | Status sembunyi tidak disimpan; setelah app dibuka ulang notch tampil lagi. Bersama "sembunyi saat layar penuh": tampil hanya bila keduanya tidak menyembunyikan | cek kompilasi lolos; belum diuji di Windows |
| Dock dan taskbar kustom | Bilah modular di tepi bawah: aplikasi (klik, klik kanan, klik tengah, menu "+N") digabung widget yang dipilih di Pengaturan > Dock & taskbar: pemutar, lirik, cuaca, timer cepat (preset), 3 salinan terakhir, pintasan tautan, baterai, volume, pengaturan cepat, jam. Bentuk melayang atau menempel di bawah. Latar: ikut notch, kaca (tembus pandang), warna, atau gradien custom; tulisan otomatis gelap atau terang. Satu baris dan tidak pernah melewati layar: menambah modul ditolak bila penuh, dan modul dari kanan gugur bila tidak muat. Taskbar Windows bisa disembunyikan dengan pemulihan berlapis | Ikon tray app lain tidak ditanam (ada tombol tampilkan taskbar sebentar). Lihat docs/notch/dock-taskbar-windows.md | ditulis, belum diuji di Windows |
| Mode hemat daya | Tombol daun di header panel (hanya laptop dengan Windows 11): mengubah mode daya Windows ke Efisiensi terbaik atau Seimbang untuk **sumber daya yang sedang dipakai** (charger atau baterai), karena Windows menyimpan keduanya terpisah | Tooltip menyebut sumber yang berlaku; kegagalan tampil sebagai kartu kabar | ditulis, belum diuji di Windows |
| Halaman Tools | Jaga tetap menyala (30 menit, 1 jam, sampai dimatikan), teks dan QR dari area layar (alat potong Windows lalu OCR bawaan / rqrr; potongannya ikut masuk clipboard), pengambil warna (EyeDropper WebView2, tombol hilang bila tidak ada), bisukan mikrofon, bersih-bersih keyboard (kait keyboard dipasang setelah layar buka tampil; buka dengan menahan tombol, tanpa batas waktu; Ctrl+Alt+Del tetap jalan), tanda mikrofon/kamera dipakai (ConsentStore), screenshot ke rak (bawaan mati, folder Gambar\Screenshots) | Padanan halaman Tools di Mac | cek tipe lolos; belum diuji di Windows |

Dua build dari kode yang sama: build GitHub (installer NSIS, ada updater, tanpa signing atau
SignPath) dan build Store (MSIX, tanpa updater, startup lewat StartupTask).
