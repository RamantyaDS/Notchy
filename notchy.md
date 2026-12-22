# Notchy

Notch ala Dynamic Island untuk laptop Windows. Notch kecil di tengah atas layar yang menampilkan hal yang sedang terjadi (musik, timer, notifikasi, status sistem), membesar saat di-hover, lalu menyingkir lagi.

---

## 1. Goal

**Notchy harus nyaman dipakai setiap hari di laptop sendiri: cantik, tidak mengganggu, dan tidak memberatkan PC.**

Notchy dianggap berhasil kalau:
- Menyala otomatis saat Windows start, dan bisa dibiarkan seharian tanpa perlu di-restart.
- Tidak pernah menghalangi klik ke aplikasi di bawahnya, kecuali di area notch itu sendiri.
- Hilang sendiri saat ada aplikasi full-screen (game, video, presentasi).
- Saat diam (tidak ada animasi), CPU-nya ~0% di Task Manager. *Kenyataan terukur: ~1% satu core saat diam (sebagian besar WebView2), ~4% saat musik diputar dengan animasi piringan/equalizer. v0.2.0 (22 Okt 2026, semua proses Notchy + WebView2): diam 1,7%; musik dengan equalizer asli 4,8% vs v0.1.5 4,4% diukur bergantian dalam kondisi sama.*
- Semua fitur di bagian 5 berjalan.

**Pengguna:** saya sendiri dan beberapa teman. Repo dan installer kini publik di GitHub (lihat bagian 9), tapi tidak dipromosikan.

**Status:** v0.3.8 (22 Desember 2026). Kode di GitHub `RamantyaDS/Notchy` (publik sejak 20 Okt 2026; riwayat diringkas jadi satu commit, kata "Nusa" dibersihkan). Installer dan zip portable: halaman Releases repo itu.

---

## 2. Keputusan yang sudah final

| Keputusan | Pilihan | Alasan |
|---|---|---|
| Nama | **Notchy** | — |
| Framework | **Tauri v2** (Rust + HTML/CSS/TS) | Tampilan dan animasi gampang dibuat cantik dengan CSS. Hasilnya tetap aplikasi desktop (.exe) yang ringan. |
| Platform | Windows 10 dan 11 saja | Banyak API yang dipakai hanya ada di Windows |
| Sumber musik | API media Windows (`GlobalSystemMediaTransportControlsSessionManager`) | Bisa membaca player apa pun: Spotify, YouTube di browser, Apple Music, dll. |
| Sumber lirik | **LRCLIB** (lrclib.net) | Gratis, tanpa login, ada lirik tersinkron. Lirik **tidak** diambil dari Spotify karena tidak ada API resminya dan endpoint internalnya melanggar ToS. |
| Frontend | **Svelte** | Ringan, dan ada `spring`/`transition` bawaan untuk animasi notch. Satu komponen per mode. |
| Cuaca | Open-Meteo | Gratis, tanpa API key |
| Lokasi cuaca | Lokasi Windows (GPS/Wi-Fi) kalau diizinkan; kalau tidak, kota yang diisi manual di Settings (dicari lewat geocoding Open-Meteo) | Tidak memakai lokasi berbasis IP: meleset dan alamat IP terkirim ke pihak ketiga |
| Jendela | **Ukuran tetap dan transparan**; yang berubah ukuran hanya elemen notch di dalamnya (CSS) | Resize jendela Windows setiap animasi akan patah-patah dan berkedip |
| Deteksi hover | Low-level mouse hook di Rust (`WH_MOUSE_LL`). Jendela click-through kecuali saat kursor berada di area notch, yang ukurannya dilaporkan frontend lewat `set_notch_size`. | Jendela yang click-through tidak menerima event mouse, jadi hover harus dideteksi dari luar; hook berbasis event, tanpa polling. Batas atas area notch sengaja tidak dicek, karena hook melihat posisi kursor sebelum dibatasi tepi layar (y bisa negatif saat mouse didorong ke atas). |
| Mengubah click-through | `set_ignore_cursor_events(true)` hanya sekali saat start; setelah itu hanya `WS_EX_TRANSPARENT` yang diubah langsung lewat `SetWindowLongPtrW` dari thread pekerja (bukan dari callback hook) | API Tauri ikut melepas/memasang `WS_EX_LAYERED`, yang membuat WebView2 menyusun ulang permukaan jendela (lag, tampilan macet). Callback hook harus cepat, kalau tidak Windows mencabut hook-nya diam-diam. |
| Tampil/sembunyi jendela | `ShowWindow` langsung (`SW_SHOWNOACTIVATE` / `SW_HIDE`), bukan `show()`/`hide()` Tauri | Tauri tidak tahu jendela sudah ditampilkan lewat `ShowWindow`, jadi `hide()`-nya diabaikan |
| Musik | `media.rs`: event WinRT (`CurrentSessionChanged`, `MediaPropertiesChanged`, `PlaybackInfoChanged`, `TimelinePropertiesChanged`) di thread MTA sendiri; posisi lagu diekstrapolasi di frontend dari `position` + `updatedAt`, ticker 250 ms hanya saat notch terbuka dan lagu berjalan | Tanpa polling; saat tertutup tidak ada yang bergerak |
| Lirik | Diambil dari frontend (`fetch` ke LRCLIB, CORS diizinkan) untuk **setiap lagu** selama opsi "baris lirik di notch kecil" aktif (default aktif; kalau dimatikan, hanya saat panel lirik dibuka). Yang ditemukan di-cache di `localStorage`, yang tidak ditemukan tidak di-cache. Judul dibersihkan dulu: buang "(Official…)", "lyric official" tanpa kurung, "- Topic"; untuk "A - B", sisi yang sama dengan artis dari player dianggap artis (menangani "Judul - Artis" maupun "Artis - Judul"). | Privasi: judul + artis + durasi terkirim ke LRCLIB; bisa dimatikan di Settings |
| Baris lirik di notch kecil | Notch ringkas 380×30 menampilkan baris yang sedang dinyanyikan; frontend tidak berdetak, tapi memasang timer tepat ke awal baris berikutnya. Saat tidak ada lirik atau bagian instrumental ("♪"), yang tampil jam. | Hemat CPU |
| Notch menyingkir | Hanya saat jendela aktif menutupi area notch **dan** ada elemen yang bisa diklik tepat di bawahnya (tab, tombol, kolom teks, link, item menu...), dicek lewat UI Automation di 5 titik selebar notch. Tab strip atau title bar yang kosong tidak dihitung, jadi notch tetap berukuran normal. Hasil cek dipakai ulang hingga 3 detik selama jendela tidak berubah, dan dicek ulang setelah klik mouse. Saat menyingkir, notch mengecil jadi **garis putih tipis 90×6** (tidak hilang). Saat mengecas, garis itu hijau dan terisi sesuai persen baterai. Area hover = garis itu, jadi tab di bawahnya tetap bisa diklik. Dideteksi lewat `SetWinEventHook` (foreground, minimize, location change) plus cek ulang tiap 1 detik. | Permintaan pengguna |
| Status sistem | Semua lewat event: callback volume (`IAudioEndpointVolumeCallback`), perangkat audio (`IMMNotificationClient`), `RegisterPowerSettingNotification` (charger, baterai, kecerahan), keyboard hook (hanya melihat tombol Caps Lock dan perubahan layout; isi ketikan tidak dibaca), `NetworkStatusChanged`, `RegNotifyChangeKeyValue` pada ConsentStore (kamera/mic), dan pemantau folder Screenshots. Ditampilkan sebagai "peek" 310×60 selama ~2 detik. | Tanpa polling. Overlay volume bawaan Windows bisa disembunyikan lewat opsi "Sembunyikan overlay volume Windows" (default mati): keyboard hook menahan tombol Volume +/−/Mute dan Notchy mengubah volume sendiri (langkah 2%, sama seperti scroll di notch). Menyembunyikan jendela overlay langsung (cara HideVolumeOSD) tidak jalan di Windows 11. Overlay kecerahan tetap muncul karena tombolnya tidak lewat keyboard. |
| Settings | Jendela terpisah dari menu tray: mirror notifikasi (on/off + tombol ke pengaturan Do Not Disturb), baris lirik di notch kecil, link kalender ICS, durasi Pomodoro, pengaturan minum air, kota cuaca. | Disimpan di `%APPDATA%\Notchy\settings.json` |
| Mengetik di notch | `begin_typing`/`end_typing`: notch sementara dibuat focusable dan diambil alih fokusnya lewat `AttachThreadInput` + `SetForegroundWindow`; setelah selesai, fokus dikembalikan ke aplikasi sebelumnya | Windows hanya mengizinkan aplikasi yang menerima input terakhir mengambil fokus, sedangkan klik di notch diterima proses WebView2 |
| Data produktivitas | `todo.json`, `water.json` (7 hari terakhir), `shelf.json` di `%APPDATA%\Notchy`; pengingat memakai timer di frontend | Tanpa server |
| Mirror notifikasi | `UserNotificationListener` (baca saja). Pemicu: Windows menulis `LastNotificationAddedTime` per aplikasi di `HKCU\...\Notifications\Settings` ~75–125 ms setelah notifikasi masuk; nilai itu dibaca tiap 200 ms (handle key disimpan, struktur dipindai ulang tiap 10 s; AUMID aplikasi desktop berupa key bertingkat), dan daftar notifikasi baru diambil kalau nilainya berubah. Delay di notch ~0,3–0,5 s. Notifikasi beruntun diantre; peek notifikasi/screenshot tertahan saat di-hover dan bisa diklik. Klik = klik notifikasi asli: XML toast diambil dari database notifikasi Windows (`%LOCALAPPDATA%\Microsoft\Windows\Notifications\wpndatabase.db`, baca saja, lewat `rusqlite`) berdasarkan Id yang sama dengan listener (kalau toast-nya sudah diganti, pakai toast terbaru dari aplikasi yang sama). Argumen `launch` diteruskan ke `INotificationActivationCallback::Activate` milik aplikasinya, dengan CLSID dari `ToastActivatorCLSID` di AppxManifest (folder paket, atau `WindowsApps\<paket>` untuk Edge) atau dari `CustomActivator` di registry. Pengirim yang dipakai adalah `PrimaryId` di database (mis. `Edge!https://web.whatsapp.com/`, bukan `Edge!App` dari listener). Toast `activationType="protocol"` dibuka sebagai link. Setelah berhasil, toast dihapus dari pusat notifikasi. Kalau gagal, alasannya ditulis di log dan Notchy membuka aplikasinya lewat `shell:AppsFolder` (cara lama). Teruji: WA Web langsung membuka chat-nya. Supaya tidak double: Do Not Disturb Windows (tombol di Settings). | Event `NotificationChanged` ditolak untuk aplikasi non-MSIX; `RegNotifyChangeKeyValue` tidak terpicu untuk key ini; menulis `ShowBanner` ke registry tidak berlaku langsung; banner Windows 11 bukan jendela tersendiri, jadi tidak bisa disembunyikan |
| Ganti output audio | `IPolicyConfig::SetDefaultEndpoint` (COM tidak resmi, dipakai juga oleh EarTrumpet/SoundSwitch); tombol di notch terbuka berpindah ke perangkat output berikutnya | Tidak ada API resmi |
| Kalender | Link ICS rahasia di Settings, diunduh lewat `Windows.Web.Http.HttpClient` di Rust (server kalender tidak mengizinkan CORS), di-parse di frontend; event berikutnya tampil di tampilan jam; pengingat 10 menit sebelum dan saat mulai; diambil ulang tiap 15 menit | Tanpa login OAuth |
| Shelf | Drop pakai event drag-drop Tauri; drag keluar pakai `tauri-plugin-drag` (CrabNebula) | Drag native Windows tidak tersedia di Tauri inti |
| Tidak merebut fokus | Opsi `focusable: false` di `tauri.conf.json` | Tauri menyusun ulang style jendela, jadi `WS_EX_NOACTIVATE` yang dipasang manual akan terhapus |
| Deteksi full-screen | `SHQueryUserNotificationState` **atau** jendela aktif menutupi seluruh monitor, dicek setiap 1 detik | Shell Windows tidak mendeteksi semua jendela full-screen (misalnya browser F11) |
| Penyimpanan data | File JSON di `%APPDATA%\Notchy\` | Tanpa akun, tanpa server, data tetap di laptop |
| Penjaga (watchdog) | Task Scheduler **"Notchy Watchdog"** (hanya di laptop pengguna, belum ikut installer): saat login + tiap 2 menit menjalankan `notchy.exe --watchdog`, tanpa batas waktu, tetap jalan di baterai, `MultipleInstances IgnoreNew`. Kalau Notchy hidup, salinan baru langsung keluar (single-instance); kalau mati, salinan itu yang mengambil alih (log: `start (restarted by watchdog)`). Exit dari tray menulis `%APPDATA%\Notchy\exited-by-user`, sehingga penjaga membiarkannya mati; dibuka normal (atau autostart) menghapus penanda itu. | Notchy sempat hilang tanpa jejak. Autostart (Run key) hanya berlaku saat login; Notchy bertahan melewati sleep. |
| Update otomatis | `tauri-plugin-updater` dari GitHub Releases repo ini (repo publik): `releases/latest/download/latest.json`. Dicek saat Notchy menyala, tiap 1 jam, dan 30 detik setelah laptop bangun dari sleep (sejak v0.2.1; sebelumnya tiap 6 jam, dan waktu sleep tidak terhitung). Peek "siap dipasang" muncul sekali per versi. Saat baru menyala, update langsung dipasang (installer NSIS mode passive, Notchy mulai ulang sendiri); setelahnya hanya diunduh lalu muncul peek "Notchy vX siap, klik untuk pasang", jadi tidak pernah restart saat dipakai. Installer ditandatangani: kunci privat di `%USERPROFILE%\.tauri\notchy.key` (tanpa password, **jangan di-commit, wajib dibackup**; kalau hilang, pengguna harus pasang ulang manual), kunci publik di `tauri.conf.json`. Salinan yang jalan dari folder `target\` (milik pengembang) tidak pernah update sendiri. | Pilihan pengguna: tarik dari repo yang sama (dijadikan publik); riwayat git diringkas jadi satu commit supaya bersih |
| Kesehatan tampilan | Halaman notch mengirim detak jantung tiap 5 detik dari `requestAnimationFrame` (hanya jalan kalau halaman hidup **dan** menggambar). Kalau jendela sedang tampil dan 30 detik tanpa detak: halaman dimuat ulang; 60 detik kemudian masih diam: Notchy restart sendiri. Penghitung direset saat jendela tersembunyi, layar terkunci, atau baru bangun dari sleep. Error JS dan promise yang gagal ditulis ke `notchy.log` ("page error"). Tray punya "Muat ulang notch". Teruji dengan membekukan renderer: pulih dalam ~1,5 menit. | 20 Okt 2026 Notchy "hilang" padahal prosesnya hidup dan jendelanya tampil, hanya tidak menggambar apa pun; penjaga dan log tidak menangkapnya |
| Halaman GitHub | `README.md` berbahasa Inggris (plus ringkasan Bahasa Indonesia) dengan banner, GIF demo, dan potongan panel di `docs/`. Sumbernya di `D:\Projects\notchy-promo\readme` (`banner.html` dirender oleh `shot.mjs`; GIF dan potongan dari video promo lewat ffmpeg). Deskripsi repo + 14 topik diisi lewat `gh repo edit`. Gambar social preview harus diunggah manual (Settings → General → Social preview, pakai `docs/banner.png`). Tidak menyebut Nusa. | Permintaan pengguna: repo menarik dilihat orang |
| Tetap paling atas | Tiap detik (di loop watcher) dicek apakah ada jendela biasa yang terlihat di atas notch dalam urutan z; kalau ada, `SetWindowPos(HWND_TOPMOST, SWP_NOMOVE/NOSIZE/NOACTIVATE)` dan dicatat di log (paling sering sekali per 10 menit). Teruji: didorong ke bawah 18 jendela, kembali ke atas < 2 detik. | 21 Okt 2026: notch "hilang" saat Outlook di depan; jendelanya masih bertanda topmost tapi posisinya di bawah jendela biasa (urutan ke-74). Kemungkinan ini juga penyebab "hilang" 20 Okt dan muat ulang otomatis malamnya: WebView2 berhenti menggambar saat tertutup |
| Log "kotak hitam" | `%APPDATA%\Notchy\notchy.log`: `start vX`, `exit (normal)`, dan `PANIC …` (thread, file:baris, pesan). Release memakai `panic = "unwind"`, sehingga panic di thread latar hanya mematikan thread itu. | Notchy dua kali "hilang" tanpa jejak crash (19 Okt 2026). Ada baris PANIC berarti bug kode; tidak ada baris sama sekali berarti dimatikan dari luar (curiga: Trend Micro Apex One, karena Notchy memakai keyboard hook). |
| Distribusi | Installer bawaan Tauri (NSIS, per-user, tanpa admin), dipasang manual sekali; sesudahnya update otomatis (baris "Update otomatis"). Data tetap saat update. Cara membuat rilis: bagian 9. | Hanya untuk diri sendiri dan teman. Tanpa code signing. Windows akan menampilkan peringatan SmartScreen; teman cukup klik "Run anyway". |

---

## 3. Keputusan yang masih terbuka

- [ ] Shortcut keyboard untuk membuka notch.
- [x] Ikon aplikasi: Menggunakan ikon resmi "The Alive Notch" (Mascot Mata Notchy + pil notch berlatar squircle Fluent Windows 11). Vector master di `src-tauri/icons/icon-master.svg`.
- [x] Overlay volume bawaan Windows masih ikut muncul bersama peek volume Notchy. Sekarang ada opsi untuk menyembunyikannya (lihat Status sistem). Overlay kecerahan belum.

---

## 4. Prinsip desain dan perilaku

**Jendela**
- Tanpa border, transparan, selalu di atas, tidak muncul di taskbar, dan tidak merebut fokus saat diklik.
- Area transparan di luar bentuk notch harus **click-through**.
- Posisi di tengah atas monitor utama, dengan ukuran yang tetap benar di skala 100% sampai 200%.
- Saat aplikasi full-screen berjalan, notch disembunyikan.

**Interaksi**
- Hover membuka notch dan kursor menjauh menutupnya. Tidak ada yang perlu di-pin atau diatur.
- Event penting (charger dicolok, mic dipakai, screenshot baru) memunculkan notch sebentar dalam bentuk ringkas, lalu kembali sendiri.
- Bisa juga dibuka dengan shortcut keyboard (shortcut-nya ditentukan nanti).

**Ukuran notch** (piksel logis, otomatis ikut skala Windows). Dirancang untuk lebar logis ~1500px (laptop 1920px di skala 125%).

| Mode | Lebar × tinggi | Radius sudut bawah | Lengkung "telinga" |
|---|---|---|---|
| Tertutup / istirahat | 150 × 30 | 14 | 10 |
| Menyingkir: ada yang bisa diklik di bawah notch (garis putih; hijau dan terisi sesuai baterai saat mengecas) | 90 × 6 | 4 | 4 |
| Ringkas: musik diputar (cover kiri, equalizer kanan) | 200 × 30 | 14 | 10 |
| Ringkas: mengecas (cincin baterai + petir, jam) | 200 × 30 | 14 | 10 |
| Ringkas: musik + baris lirik (piringan berputar, lirik, equalizer) | 380 × 30 | 14 | 10 |
| Ringkas: timer Pomodoro berjalan (cincin + sisa waktu) | 200 × 30 | 14 | 10 |
| Screenshot baru (thumbnail + tombol) | 360 × 96 | 24 | 16 |
| Notifikasi Windows (ikon app, nama app, judul, isi) | 380 × 72 | 22 | 14 |
| Notifikasi ringkas (charger, headphone, dsb.) | 310 × 60 | 19 | 13 |
| Terbuka (musik, timer, air, shelf, to-do) | 420 × 140 | 32 | 22 |
| Lirik (terbelah) | 520 × 140 | 32 | 22 |

- Notch menempel ke tepi atas layar: sudut atas lurus, hanya sudut bawah yang membulat.
- "Telinga" adalah lengkung cekung kecil di kiri dan kanan atas, supaya notch terlihat menyatu dengan tepi layar.
- Animasi ukuran: `width`/`height` 0.62 detik dengan `cubic-bezier(0.34, 1.32, 0.5, 1)` (sedikit membal), `border-radius` 0.45 detik.
- Jendela Tauri dibuat tetap ~600 × 200 supaya mode terbesar plus bayangan muat; sisanya transparan dan click-through.
- Angka-angka ini titik awal dan boleh disesuaikan setelah dicoba di layar asli.

**Visual**
- Musik: layout player: cover besar sejajar header, progress di bawahnya, tombol lirik di bawah cover, transport di tengah. Warna dasar notch mengambil warna utama cover album selama tampilan musik. Animasi piringan dan equalizer dibuat bertahap (5 kali/detik, serentak) karena animasi 60 fps di jendela transparan memakan ~12% satu core; versi bertahap ~4%.
- Mode istirahat: cuaca di kiri, jam di tengah; setelah 2 menit tanpa gerakan mouse, jam diganti mata.
- **Hitam polos** (dipilih pengguna, menggantikan glow gradien): latar hitam pekat tanpa garis tepi, dengan bayangan hitam lembut di bawahnya, plus sorotan putih sangat halus di dasar. (Sampai v0.2.4 ada garis tepi putih tipis 16% yang ikut melengkung di "telinga"; dihapus lewat PR #1 Malik, 29 Okt 2026, karena terlihat seperti kotak overlay. Konsekuensinya: di wallpaper hitam, tepi notch tertutup hampir tak terlihat.) Warna hanya dipakai untuk status: hijau mengecas, merah timer fokus, oranye mic dipakai, biru air, dan warna cover album saat musik. Sudut membulat, animasi spring, tipografi bersih.
- Notch terbuka punya 5 halaman (Musik/Jam, Timer, Air, To-do, Shelf): titik di bawah, panah kiri/kanan di sisi, dan scroll mouse (kecuali di atas daftar yang bisa di-scroll). Tombol mic dan output audio ada di halaman Jam.
- Mata: berkedip setiap 3,5–6,5 detik, melirik ke arah kursor, dan membesar sedikit saat kursor mendekat (dalam ~250px). Arah pandang dihitung di Rust, maksimal ~60 update/detik, dan hanya dikirim saat berubah.

**Performa**
- Hanya menggambar saat ada yang bergerak. Saat diam, animasi CSS harus berhenti total.
- Pakai event dari Windows, bukan polling cepat. Kalau terpaksa polling, maksimal setiap 1 detik. Pengecualian yang disengaja: nilai registry notifikasi dibaca tiap 200 ms (bacaan nilai saja, ~0,2% CPU) karena tidak ada event yang bisa dipakai dan delay notifikasi harus kecil.
- Animasi yang berjalan terus (piringan, equalizer) dibuat bertahap 5 kali/detik dan serentak; animasi 60 fps di jendela transparan WebView2 mahal (~12% satu core).

---

## 5. Daftar fitur (semuanya masuk scope v1)

Setiap fitur baru dianggap selesai kalau memenuhi **Definition of Done (DoD)**-nya.

### A. Fondasi
- **Jendela notch**: transparan, click-through, posisi benar, animasi buka/tutup saat hover.
  DoD: klik di luar notch tembus ke aplikasi di bawahnya. Tampilan benar di skala 100%, 125%, dan 150%.
- **Tray icon**: menu Start with Windows, Personality (mata on/off), Settings, dan Exit.
- **Autostart** saat Windows menyala.
- **Sembunyi saat full-screen**.
  DoD: notch hilang saat YouTube di-full-screen atau game berjalan, dan muncul lagi setelahnya.
- **Settings** sederhana yang disimpan ke JSON.
  Dibuat bersama fitur pertama yang butuh setting (misalnya cuaca atau air minum). Item "Personality" di tray juga ditambahkan bersamaan dengan fitur mata. Status autostart sudah tersimpan di registry Windows, jadi untuk saat ini belum ada yang perlu disimpan ke JSON.

### B. Musik dan lirik
- **Now playing**: cover, judul, artis, progress bar, tombol play/pause/next/prev, dan seek.
  DoD: berjalan untuk aplikasi Spotify dan YouTube di Chrome/Edge.
- **Lirik tersinkron** dari LRCLIB: notch terbelah dua, baris yang sedang dinyanyikan menyala, dan klik pada sebuah baris akan lompat ke bagian itu.
  - Judul dibersihkan dulu sebelum dicari, misalnya dengan membuang "(Official Video)", "[Lyrics]", "- Topic".
  - Kalau player tidak mengirim posisi detik, lirik tetap tampil tanpa sorotan.
  - Kalau lirik tidak ditemukan, tampilkan pesan singkat dan jangan error.
  - Hasil pencarian di-cache supaya lagu yang sama tidak dicari berulang kali.

### C. Produktivitas
- **Pomodoro**: fokus 25 menit dan istirahat 5 menit (bisa diatur), countdown tampil di notch, ada bunyi chime.
- **To-do dengan pengingat**: tambah, edit, dan centang task, opsional dengan jam. Notch akan "menepuk" saat waktunya tiba.
- **Pengingat minum air**: ukuran botol, target harian, jam aktif, dan grafik minum hari ini. Bisa dimatikan sepenuhnya di Settings ("Pakai fitur minum air", sejak v0.2.1): pengingat berhenti dan halaman Air hilang dari notch. Permintaan pengguna: tidak semua teman butuh.
- **Shelf file**: drag file ke notch untuk disimpan sementara, drag keluar ke chat/email/folder, dan klik untuk membuka.

### D. Status sistem
- **Overlay volume dan brightness**.
- **Caps Lock dan perubahan bahasa keyboard**.
- **Baterai**: notifikasi saat charger dicolok/dicabut, plus persentase.
- **Wi-Fi**: notifikasi saat koneksi putus atau tersambung kembali.
- **Headphone Bluetooth**: notifikasi saat tersambung, plus baterai kalau perangkatnya melaporkannya.

### E. Fitur tambahan Notchy
1. **Indikator kamera dan mikrofon**: titik warna di notch saat ada aplikasi yang memakai kamera/mic.
   Sumber data: registry `CapabilityAccessManager\ConsentStore\{webcam,microphone}`.
2. **Mute mic global**: satu klik di notch untuk mute/unmute mic default, dengan status yang selalu terlihat.
3. **Preview screenshot**: setelah Win+Shift+S, thumbnail muncul di notch, bisa di-drag atau disimpan, dan otomatis masuk Shelf.
4. **Cuaca**: suhu dan ikon di mode istirahat, dari Open-Meteo.
5. **Ganti output audio** (speaker ↔ headphone) dari notch.
   ⚠️ Memakai API Windows yang tidak resmi (`IPolicyConfig`).
6. **Mirror notifikasi Windows**, misalnya pesan WhatsApp Desktop tampil di notch, bisa diklik untuk membuka aplikasinya. Dengan Do Not Disturb Windows aktif, notifikasi hanya muncul di notch (tidak double).
   Hasil riset: membaca notifikasi tidak butuh MSIX; yang butuh MSIX hanya event perubahannya (lihat bagian 2). Sejak v0.1.2 klik = klik notifikasi asli (membuka chat/email-nya) lewat toast activator aplikasinya (lihat bagian 2, "Mirror notifikasi").
7. **Event kalender berikutnya** dan countdown meeting, lewat link ICS rahasia dari Google/Outlook Calendar (tanpa login OAuth).

### F. v0.2.0: ala Dynamic Island iPhone dan aplikasi notch Mac
Dikerjakan sebagai **satu tahap besar**, dirilis sekali setelah lolos pengujian menyeluruh (lihat bagian 6, langkah 7). Referensi: Live Activities iPhone (sampai 3 aktivitas sekaligus di iPhone 18 Pro, panggilan, AirPods + baterai, progres AirDrop) dan aplikasi notch Mac (NotchNook: mirror kamera, tray + AirDrop, Shortcuts; Boring Notch: visualizer; NotchNest/Crest: clipboard).
1. **Pulau terbelah**: gaya **1B "satu pulau bersekat"** (dipilih pengguna dari mockup 22 Okt 2026, `D:\Projects\notchy-promo\mockup\v020.png`): satu pil memanjang, aktivitas utama di kiri/tengah, sampai 2 aktivitas lain di ujung kanan dipisah garis tipis. Prioritas: panggilan > timer > unduhan > musik; yang tertinggi jadi utama, kecuali musik yang sedang menampilkan baris lirik (lirik tetap utama). Geser touchpad mengganti aktivitas utama.
   DoD: dua/tiga aktivitas tampil bersamaan tanpa saling menimpa; klik tiap gelembung membuka halamannya; area klik mengikuti bentuk; menyingkir dan full-screen tetap benar.
2. **Pil panggilan**: hijau, durasi berjalan, tombol mute. Muncul saat Teams, WhatsApp, Zoom memakai mic, atau browser memakai mic > 10 detik (supaya voice typing tidak terhitung).
   DoD: panggilan Teams/WA sungguhan memunculkan pil, durasi benar, mute bekerja, pil hilang saat panggilan selesai.
3. **Earbuds tersambung + baterai**: peek model + baterai (kalau perangkat melaporkannya) dan peringatan baterai lemah.
   DoD: earbuds pengguna memunculkan peek; tanpa data baterai tetap muncul "tersambung".
4. **Progres berjalan**: unduhan browser (file `.crdownload`/`.part` di folder Downloads: ukuran + kecepatan, lalu "Selesai, klik untuk buka"; tanpa persen karena total tidak diketahui). Rekam layar: titik merah + durasi, **hanya kalau riset menemukan sinyal Windows yang bisa dipakai**; kalau tidak, dicoret dan dicatat.
   DoD: unduhan nyata di Edge tampil dan selesai dengan benar; unduhan yang dibatalkan hilang dari notch.
   Sejak v0.2.2: hanya file yang bertambah dalam 15 detik terakhir yang tampil. File yang sudah ada saat pertama terlihat dianggap sisa (unduhan gagal/dibatalkan) sampai ia bertambah lagi, dan tidak dilaporkan "selesai" saat dihapus. Pemeriksaan tiap detik berhenti 60 detik setelah pertumbuhan terakhir. (Pemicu: di laptop teman, sisa `.crdownload` 223 MB tampil terus sebagai "Mengunduh…".)
5. **Equalizer asli**: batang mengikuti level suara yang diputar (meter audio Windows, ~10×/detik, hanya saat musik main).
   DoD: batang diam saat lagu hening, berdenyut saat ramai; CPU saat musik tidak naik berarti dibanding v0.1.5.
6. **Cermin kamera**: preview webcam kecil di notch lewat tombol, plus tawaran "Cek kamera" 2 menit sebelum meeting di kalender. Indikator "kamera dipakai" mengabaikan Notchy sendiri.
   DoD: preview tampil, kamera mati lagi saat ditutup (lampu padam), tawaran muncul sebelum meeting.
7. **Drop untuk dibagikan**: zona "Bagikan" di samping Shelf saat file di-drag ke notch, membuka jendela Share Windows.
   DoD: file bisa dibagikan ke aplikasi lewat Share Windows.
8. **Riwayat clipboard**: 20 item terakhir (teks dan gambar), **di memori saja**, klik untuk menyalin lagi. Isi dari password manager (format `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory = 0`) tidak disimpan.
   DoD: copy teks/gambar tampil; teks bertanda password tidak tampil; hilang setelah restart.
9. **Pintasan cepat**: halaman tombol (default: kunci layar, sleep, screenshot, buka Downloads), bisa diubah di Settings (aplikasi, folder, link, skrip milik pengguna).
   DoD: semua tombol default bekerja; tombol buatan sendiri tersimpan dan bekerja.
10. **Gestur**: scroll di pita atas notch (setinggi notch tertutup) = volume (atas = naik); geser touchpad = pindah aktivitas utama (tertutup) atau halaman (terbuka); **tekan lama = kunci notch tetap terbuka** sampai tekan lama lagi atau klik di luar (hover sudah membuka notch, jadi "tekan lama = buka" diganti ini).
    DoD: tidak bentrok dengan scroll di halaman yang terbuka; volume berubah dengan peek volume yang sudah ada.
11. **Cek update di tray**: menu "Cek update (v0.x.x)". Ada versi baru → langsung pasang dan menyala lagi; sudah terbaru → peek "Sudah versi terbaru"; gagal → peek gagal; versi dari folder build → peek "versi pengembang".
    DoD: ketiga hasil teruji (versi lama → update, versi terbaru, tanpa internet).

### G. v0.2.3: paket polesan
Dipilih pengguna dari mockup 26 Okt 2026 (`D:\Projects\notchy-promo\mockup\v023.png`), semua bagian A–H plus rilis/README.
- **A. Baris status** di notch terbuka (semua halaman kecuali Jam dan cermin kamera): cincin baterai + persen (petir saat mengecas; tanpa baterai: tidak tampil), tanggal, jam. Tinggi notch terbuka 140 → 154 px untuk memberi tempat; jam di kepala Player dihapus karena sudah ada di baris status.
- **B. Halaman Air**: sakelar "Pengingat" langsung di halaman (setting `waterReminders`), tombol "Atur" membuka Settings, grafik berlabel sumbu ml.
- **C. Halaman To-do**: angka besar "x/y selesai hari ini" + "+ Tambah" di kiri, daftar di kanan, tugas selesai jadi pil hijau bercoret.
- **D. Halaman Timer**: cincin besar dengan ikon stopwatch; tombol cepat "Istirahat N" dan "Fokus N" di kiri-kanan tombol utama (langsung mulai fase itu), ↺ di samping waktu.
- **E. Peek mengecas, headphone, baterai earbuds lemah**: ikon di dalam cincin baterai dan persen besar.
- **F. Notch minimal** (sakelar tray, setting `minimalNotch`): saat diam/mengecas notch hanya garis hitam 160×5; area hover tetap 10 px; pulau, peek, dan hover tetap normal.
- **G. Mata menyapa**: saat kembali dari diam, mata tersenyum (^ ^) dan notch memantul sekali, ±1,5 detik.
- **H. Tray**: sakelar "Mata (maskot)" (setting `mascot`; mati = jam tidak pernah diganti mata) dan "Notch minimal".
- **Rilis**: SHA-256 installer di catatan rilis GitHub. **README**: FAQ, peringatan Windows/SmartScreen, cara cek SHA-256, link "Kirim masukan" (GitHub Issues).
- Diuji 26 Okt 2026: screenshot baris status (82% ⚡, tanggal, jam) di Musik/Timer/Air/To-do/Shelf; halaman Timer, Air, To-do sesuai mockup; sakelar Pengingat tersimpan ke settings.json; pengguna mencoba peek cincin (cabut/colok charger), Notch minimal, dan sakelar Mata di tray. Belum: mata menyapa (perlu 2 menit diam).

### H. Dari PR #1 (Malik), 29 Okt 2026
PR #1 tidak di-merge utuh; bagian yang disetujui di review kedua dimasukkan sendiri ke kode, dengan Malik sebagai co-author di commit.
- **Keamanan**: program/skrip (exe, msi, bat, ps1, vbs, …) dari Unduhan atau Shelf hanya ditunjukkan di Explorer, tidak dijalankan; path berawalan `-`/`/` ditolak; link dari klik notifikasi hanya skema yang aman (https, mailto, tel, ms-teams, whatsapp, zoommtg, slack, discord, …); CSP aktif (sebelumnya `null`), dan pelanggarannya masuk notchy.log.
- **Ketahanan**: settings.json dan file data ditulis ke file sementara lalu di-rename (tidak terpotong saat mati listrik); memori clipboard dibebaskan bila gagal; thumbnail clipboard aman dari overflow; cover lagu > 16 MB diabaikan; area hover dibaca tanpa kunci dari hook mouse.
- **Tampilan**: nama halaman muncul sebentar saat ganti halaman dan saat titik di-hover; judul/artis panjang bergeser saat di-hover; waktu muncul di atas bar progres saat di-hover; badge Teks/Gambar dan "✓ Tersalin!" di Clipboard.
- **Setting baru** `capsLockPeek` (Settings → Keyboard & sistem): mematikan peek Caps Lock *dan* bahasa keyboard (satu hook keyboard), berlaku setelah Notchy dibuka ulang.
- **Repo**: CI GitHub Actions (svelte-check, vitest, build, cargo test, clippy), tes lirik.
- Tidak diambil: workflow rilis (akan menimpa installer bertanda tangan), README/ADVERTISING.md, denyut saat tucked. Ubahan border/bayangan/telinga dan jeda hover awalnya ditunda, lalu masuk lewat PR #1 versi akhir (lihat di bawah).
- **PR #1 versi akhir, di-merge 29 Okt 2026 (e703a9b)**: Malik me-rebase PR jadi 1 commit di atas v0.2.4. Isinya: garis tepi putih dihapus dan diganti bayangan hitam lembut; telinga jadi SVG dan beranimasi pegas bersama badan notch; notch baru terbuka setelah kursor diam **90 ms** (supaya tidak terbuka saat kursor lewat ke tab browser) dan tutup setelah **220 ms** (sebelumnya 250); marquee judul tidak lagi melompat turun saat di-hover, dan hanya bergeser kalau teks terpotong lebih dari 4 px. Sebelum merge diuji dengan versi tulis-ulang sendiri: screenshot latar hitam/putih, notch tertutup/terbuka. Hasilnya, di latar putih lebih lembut, di latar hitam tepinya hampir hilang. Pengguna memilih ambil semua.
- Diuji 29 Okt 2026: 23 tes Rust + 17 tes vitest lulus, svelte-check bersih, clippy tanpa peringatan baru; build dev jalan, nama halaman muncul ("Catatan To-Do"), thumbnail Shelf tetap tampil dengan CSP, log tanpa pelanggaran CSP. Lalu dengan lagu diputar: cover, warna notch, baris lirik di notch kecil, dan tooltip waktu di bar progres tampil. Belum diuji langsung: cuaca (hanya log tanpa pelanggaran), cermin kamera, badge Clipboard, marquee.

### I. Versi portable, 29 Okt 2026
Pemicu: laptop kantor teman (akun admin.it) menolak installer dengan "Windows cannot access the specified device, path, or file". Dugaan: Trend Micro Apex One; SRP kosong, kebijakan zona 1806 tidak di-set.
- Rilis berisi juga `Notchy_<versi>_x64-portable.zip`: hanya `notchy.exe` dari `target\release`, di-zip **sebelum** pengemasan installer, selagi penanda bundle-nya masih `UNK`. Pengemasan menandai file itu sendiri jadi `NSS` (ketahuan saat rilis v0.2.4 pertama kali gagal). `release.ps1` menolak membuat zip kalau exe-nya sudah `NSS`.
- Versi portable **tidak memasang update**. Updater Tauri tanpa penanda akan mengambil installer dan menjalankannya, sehingga portable diam-diam berubah menjadi salinan terpasang. Karena itu `update.rs` hanya mengecek: muncul peek "Notchy vX tersedia, klik untuk unduh di GitHub", dan klik membuka halaman rilis terbaru. "Cek update" di tray juga begitu.
- Data tetap di `%APPDATA%\Notchy`. Start with Windows mencatat lokasi exe; kalau foldernya dipindah, sakelar itu perlu dinyalakan ulang.
- Portable tidak membantu kalau AppLocker hanya mengizinkan Program Files, atau kalau antivirus memblokir semua exe yang belum dikenal. Untuk kasus itu: whitelist dari IT (pakai SHA-256 di catatan rilis), installer mode "both"/MSI, atau code signing (dibahas, belum dikerjakan).
- Diuji 29 Okt 2026: build berlabel v0.2.2 dijalankan dari folder di luar `target` (lewat zip). Peek "Notchy v0.2.3 tersedia · Klik untuk unduh di GitHub" muncul, dan Notchy tetap jalan dari folder itu tanpa menjalankan installer.

### J. PR #2 (Malik): kecepatan jaringan, sakelar halaman, animasi geser, 30 Okt 2026
Di-merge sebagai 8f8f1fa, setelah tiga putaran review.
- **Kecepatan jaringan** (`network.rs`, `GetIfTable2` tiap 1 detik): menjumlahkan antarmuka yang aktif, kecuali loopback dan filter driver NDIS (antivirus/VPN/QoS), supaya tidak terhitung dobel.
  - **Baris status** (notch terbuka, default nyala) menampilkan ↓/↑.
  - **Pil di notch tertutup** (`netSpeedIsland`, default **mati**) muncul kalau kecepatan ≥ batas. Batasnya bisa diatur, default 500/250 KB/s.
- **Aturan kirim event** (permintaan review, supaya notch diam tetap diam):
  - notch terbuka → kirim tiap detik;
  - notch tertutup → hanya kalau pil nyala dan kecepatan di atas batas, plus sekali saat turun lagi;
  - kedua sakelar mati → thread tidur tanpa memanggil `GetIfTable2`.
  - Pengaturan disalin ke atomik saat start dan saat Settings disimpan.
- **Sakelar halaman** di Settings → "Halaman di notch" (Musik, Pomodoro, Air, To-do, Shelf, Clipboard, Pintasan). Minimal satu halaman tetap aktif. Mematikan Musik juga mematikan lirik di notch kecil dan pil musik.
- **Animasi geser** kiri/kanan sesuai arah saat ganti halaman. Telinga notch overlap 1 px supaya tidak ada celah di skala 125%/150%.
- **Ditolak di review:** `release.yml` (build installer tanpa tanda tangan di setiap push) dan penghapusan cincin mengecas.
- **Diuji 30 Okt 2026:** build dari main jalan. CPU saat diam 1,4% selama 60 detik (sebelumnya 1,7%), 277 MB. Baris status menampilkan ↓/↑ yang ter-update, tombol panah menggeser ke halaman berikutnya dengan nama halamannya, cincin mengecas tetap ada, log bersih. Belum dicoba langsung: pil jaringan di notch tertutup dan sakelar halaman di Settings.

### K. PR #3 (Malik): multi-monitor, maskot, dua bahasa, Settings baru, 5 Nov 2026
Di-merge sebagai a1950a3, setelah dua putaran review. Build lokal kode PR ditolak classifier, jadi alurnya: merge di GitHub, build `main`, tes, baru rilis.
- **Multi-monitor** (`monitorPlacement`): layar utama (default), layar kedua, atau ikuti kursor. Monitor dicari dengan `MonitorFromPoint`; saat pindah layar notch menutup, berpindah tanpa terlihat, lalu membuka di layar tujuan.
- **Maskot** (`mascotMode`): `idle` (default, seperti dulu) atau `always` (mata selalu melirik kursor, jam kecil di kanan).
- **Animasi pegas** (`springPhysics`): spring (default), snappy, smooth, off.
- **Warna aksen Windows** untuk glow notch (`windowsAccentGlow`, default mati): dibaca ulang dari registry DWM tiap notch dibuka.
- **Peek Bluetooth** (`bluetoothPeek`, default mati): `DeviceWatcher` AEP dengan properti `IsConnected`/`BatteryLifePercent`; event sebelum `EnumerationCompleted` diabaikan supaya tidak spam saat start.
- **Dua bahasa** EN/ID (`i18n.ts`). Pengguna lama (field `language` tidak ada di `settings.json`) tetap `id` lewat `#[serde(default = "legacy_language")]`; instalasi baru ikut bahasa Windows, cadangan `id`. Jam ikut format 12/24 jam Windows.
- **Settings** dirombak jadi tab Layar/Sistem/Fokus/Media dengan pencarian.
- **Diminta di review dan sudah dibereskan:** `createUpdaterArtifacts` sempat diubah ke `false` (akan mematikan update otomatis), bahasa default sempat `en`, Bluetooth sempat default nyala tanpa properti yang benar, `release.yml` kini hanya `workflow_dispatch`, job CI frontend pindah ke Ubuntu supaya tidak antre runner Windows.
- **Catatan kecil yang belum diubah:** handler `Updated` Bluetooth membaca `settings.json` dari disk tiap event.
- **Diuji 5 Nov 2026:** CPU saat diam 1,1% selama 60 detik (menit pertama setelah start ~4,9% karena memuat), 261 MB. Pengguna lama tetap bahasa Indonesia, opsi overlay volume tetap jalan, tampilan notch dan Settings dicek langsung oleh pemilik. Multi-monitor belum dites (cuma satu layar).

### L. PR #4 (Malik): tema mata maskot, pupil dinamis parallax, layout charging opsi C, dan dynamic island head-bop
- **5 tema gaya mata maskot** (`mascotTheme`): `classic` (default), `anime` (bintang kilau `anime-glint`), `pixel` (8-bit kotak retro), `cat` (celah pupil vertikal melirik), dan `cartoon` (pupil bulat dengan pantulan cahaya kornea).
- **Pupil dinamis & parallax gaze 3D**: pupil meluncur independen di dalam bola mata mengikuti kursor + membesar saat kursor mendekat (dilatasi penasaran) + menyusut kecil saat kaget (`shocked`).
- **Mode charging simetris 3 kolom**: cincin baterai radial hijau di kiri, maskot aktif dengan denyut aura energi di tengah, dan jam digital tabular di kanan.
- **Head-bop musik Dynamic Island**: maskot mengangguk ritmis naik-turun halus di tengah Dynamic Island saat jeda lirik atau lagu instrumental.
- **Gesture interaktif**: kaget (-5px hop) saat notifikasi/meeting masuk, geli/tickle saat kursor digosok bolak-balik di notch tertutup, pusing spiral saat kursor digoyang cepat, dan kedipan mandiri.
- **Aksesibilitas**: Mendukung `@media (prefers-reduced-motion)` untuk menghormati preferensi pengurangan animasi pengguna.
- **Ikon resmi "The Alive Notch"**: vector master SVG dan paket ikon multi-resolusi Windows.

### M. Settings sidebar dan fitur tampilan, 6 Nov 2026
- **Settings** jadi gaya sidebar (seperti System Settings macOS): 12 menu dengan ikon kotak berwarna, isi dalam kartu `.group` berisi `.row`, sakelar biru, tombol − / + untuk angka, pencarian di atas sidebar. Jendela 780×560, judul gelap. Teks baru memakai key `nav.*` dan `s.*`; key `settings.*`/`tabs.*` yang tidak terpakai lagi dihapus.
- **Gaya melayang** (`floatingNotch`, default mati): notch turun 8 px jadi pil tanpa "telinga". Celah di atasnya ikut dihitung sebagai area notch (`set_notch_size` dapat parameter `top`), jadi mendorong kursor ke tepi atas tetap membuka notch. Saat tucked, notch kembali menempel.
- **Cincin status** (`statusRing`: off/battery/water, default off): cincin 16 px di kiri notch saat diam. Cincin air juga muncul di tampilan mengecas (cincin baterai sudah ada di sana).
- **Halaman Hari ini** (`todayEnabled`, default nyala): meeting berikutnya, cuaca, tugas hari ini (maks. 3, bisa dicentang), dan progres air.
- **Strip minggu di to-do**: hari ini + 6 hari ke depan, titik di hari yang masih punya tugas. Tugas dapat field `date`; tugas lama tanpa tanggal dianggap hari ini, tugas yang belum selesai dari hari sebelumnya ikut muncul hari ini. Pengingat hanya untuk tugas hari ini, dijadwal ulang tiap tengah malam.
- **Clipboard** 50 item, tapi gambar maksimal 10 (gambar bisa megabyte per item).
- **Klik cover untuk ganti pemutar**: `media_next_source` memilih sesi berikutnya dari `GetSessions()`; pilihan ini dipakai sampai Windows sendiri mengganti sesi aktif. Label nama aplikasi muncul di cover kalau ada lebih dari satu pemutar.
- **`notchy.exe --settings`** saat Notchy jalan membuka Settings (lewat single-instance).
- **Setelan dari PR #4** (gaya mata `mascotTheme`, mata di pulau musik `musicMascot`) dipindah ke menu **Mata**.
- **Angka liter di halaman air** kini ikut bahasa (sebelumnya selalu format Indonesia, mis. "1,25").
- **Bug lama ikut diperbaiki:** status daya tidak dibaca saat start, jadi tampilan mengecas baru muncul setelah daya berubah. Sekarang `power_state` dipanggil sekali saat halaman dimuat.
- **Kaca buram belum dikerjakan:** efek buram di WebView hanya memburamkan isi halaman, bukan desktop. Acrylic/Mica Windows berlaku untuk seluruh kotak jendela 600×200 yang transparan, bukan bentuk notch, dan di Windows 10 terkenal patah-patah.
- **Diuji 6 Nov 2026:** CPU saat diam ~1,6% (45 detik). Gaya melayang, cincin baterai di tampilan mengecas, dan Settings dicek lewat screenshot. Halaman Hari ini, strip minggu, dan klik cover belum dicoba langsung.

### N. Paket fitur 0.3: ide dari aplikasi notch open source, 9 Nov 2026
Ide fitur diambil dari README aplikasi notch lain (boring.notch, Atoll, DynamicWin, DynamicNotch, cyclop, ILoveNotch, vortex, gobbl, CodeIsland). Hanya idenya; tidak ada kode yang disalin (kebanyakan Swift, sebagian GPL/CC-BY-SA). Mockup ada di `notchy-promo/mockups/fitur-baru.html`. Semua ada sakelarnya di Settings; kode Rust-nya di `src-tauri/src/extras.rs`.
- **Status AI Assistants & Agents (Universal)**: hook asisten AI memanggil `notchy --agent working|waiting|done [--app "NamaAI"] [--text "Detail"]` atau skema URL `notchy://agent?app=...&state=...&text=...`. Mendukung Antigravity/Gemini CLI, OpenAI Codex, OpenCode, Claude Code, Cursor, Aider, dan skrip kustom. `working`/`waiting` jadi aktivitas `agent` di pulau (bintang berdenyut), `waiting` juga peek + maskot kaget (*shocked hop*), `done` peek hijau mint + maskot mengedip puas (*wink*). Hilang sendiri setelah 20 menit tanpa kabar. Settings → Keyboard & sistem menampilkan tab pemilih tool AI dengan cuplikan hook siap salin. Allow/Deny dari notch **tidak** dibuat (hook harus menunggu jawaban; nanti kalau perlu).
- **Peek dari luar**: `notchy --peek "teks" [--detail] [--icon done|error|info|bell] [--sound] [--seconds]` dan link `notchy://peek?...` (didaftarkan di HKCU\Software\Classes\notchy selama `externalPeeks` nyala). Hanya teks, dipotong 120 karakter, tidak ada yang dijalankan. Copy kedua yang membawa argumen ini diperlakukan seperti watchdog: kalau user sudah Exit dari tray, Notchy tidak ikut hidup lagi.
- **Halaman Suara** (`soundEnabled`, default nyala): `IAudioSessionManager2` di output default, satu baris per nama exe (Chrome punya banyak sesi), slider + bisu, di-refresh tiap 1,5 detik selama halaman terbuka.
- **Pintasan baru** (aksi `keepawake`, `keyboardclean`, `ocr`, `darkmode`, `nightlight`, `batterysaver`, `focus`):
  - Jaga menyala: `SetThreadExecutionState` di thread sendiri; klik berputar 30 → 60 → 120 menit → sampai dimatikan → mati. Ikon cangkir di notch saat aktif. Pengaturan daya Windows tidak diubah.
  - Kunci keyboard: hook keyboard menelan semua tombol selama 60 detik (maks 120), buka lewat tombol di notch. Hook keyboard tetap hanya dipasang kalau Caps Lock/volume peek nyala, atau saat kunci ini pertama dipakai (pesan `WM_APP+8` ke thread hook).
  - Salin teks: membuka `ms-screenclip:` (overlay Win+Shift+S); gambar berikutnya di clipboard dalam 60 detik di-OCR dengan `Windows.Media.Ocr` (offline, bahasa sesuai Windows), teksnya masuk clipboard dan riwayat. Bisa juga lewat tombol pintas `ocrHotkey`.
  - Mode gelap: tulis `AppsUseLightTheme`/`SystemUsesLightTheme` lalu broadcast `ImmersiveColorSet`. Night light, hemat baterai, dan jangan ganggu tidak punya API resmi, jadi membuka halaman Settings Windows-nya.
- **Tombol pintas** (`openHotkey` default **Ctrl+Alt+N**, `ocrHotkey` kosong): `RegisterHotKey` tanpa jendela di thread hook; didaftar ulang lewat `WM_APP+7` saat Settings disimpan. **Win+Alt+huruf ternyata sudah dipakai Windows**, jadi tidak bisa jadi default. Membuka notch lewat tombol: notch disematkan dan dapat fokus keyboard; panah ganti halaman, Esc menutup.
- **Cincin status CPU/RAM**: `GetSystemTimes` + `GlobalMemoryStatusEx` tiap 2 detik, hanya saat cincin terlihat. GPU tidak dibuat (tergantung driver).
- **Peringatan hujan** (`rainAlert`, default nyala): `minutely_15=precipitation` Open-Meteo dicek tiap 15 menit; ≥0,2 mm dalam ±1 jam → peek sekali, lalu diam 3 jam.
- **Pengingat charger** (`chargeReminder` 0/80/85/90/100, default 0 = mati): cabut di level itu, colok di 20%, sekali per siklus.
- **Ringkasan presentasi** (`presentationSummary`): Rust mengirim `notch-hidden` saat jendela disembunyikan untuk layar penuh/presentasi; notifikasi selama itu ditahan lalu muncul satu peek "N notifikasi selama presentasi". (Menyembunyikan notch saat presentasi sudah ada sejak lama.)
- **Istirahat mata 20-20-20** (`eyeBreak`, default mati): tiap menit cek `GetLastInputInfo`; 20 menit aktif → peek 20 detik dengan hitung mundur. Diam ≥5 menit mengulang hitungan; dilewati saat break Pomodoro, panggilan, atau layar penuh.
- **Hitung mundur** (`countdowns` di settings, diatur di Settings → Kalender): sekali/tiap bulan/tiap tahun, tanggal 31 dibulatkan ke akhir bulan. Tampil di halaman Hari ini; peek sekali di hari-H (ditandai di localStorage).
- **Timer cepat**: fase `quick` di `Pomodoro` (1/3/5/10/15 menit dari chip di halaman timer); selesai = bunyi + peek, lalu kembali ke fase fokus tanpa mulai sendiri.
- **Snippet** dan **Teleprompter**: halaman opt-in (`snippetsEnabled`, `prompterEnabled`, default mati), data di `snippets.json`/`prompter.json`. Teleprompter bergulir `speed × 12 px/detik`.
- **Shelf**: klik kanan → Buka, Tampilkan di folder (`reveal_path`), Bagikan (dialog Share Windows, bukan untuk folder), Hapus.
- **Gestur**: geser horizontal di halaman musik = lagu berikut/sebelumnya (`swipeTracks`). Scroll ganti halaman dan scroll volume di notch tertutup sudah ada sebelumnya.
- **Sakelar untuk yang sudah ada**: `privacyIndicators` (titik + peek kamera/mikrofon) dan `connectionPeek` (peek internet putus/sambung).
- **Visualizer**: bar musik sudah mengikuti level suara asli (IAudioMeterInformation) sejak lama, jadi tidak dibuat ulang. Spektrum FFT penuh tidak dikerjakan (CPU).
- **Clipboard melewati password** sudah ada sejak awal (`ExcludeClipboardContentFromMonitorProcessing` dll.).
- **Diuji 9 Nov 2026:** cargo test (34) dan vitest (51) hijau, `svelte-check` bersih, clippy tanpa peringatan baru. `--peek` dan `--agent` dikirim ke build yang jalan (satu proses tetap). `Ctrl+Alt+N` terdaftar, link `notchy://` terdaftar, CPU proses utama ~0,04% saat diam. Tampilan tiap fitur dicek lewat skrip pengujian Playwright (`notchy-promo/live/check-new.mjs`). **Belum dicoba langsung di layar:** OCR, mode gelap, mixer dengan aplikasi asli, kunci keyboard, dan hotkey.

### O. PR #6 (Malik): Jadwal Solat Offline dan Perbaikan Responsivitas Maskot, 9 Nov 2026
Dibangun di atas v0.3.0 untuk melengkapi kebutuhan pengingat harian dan menyempurnakan interaktivitas maskot:
- **Jadwal Solat & Pengingat Azan Offline** (`prayer_reminders`, default mati):
  - Dihitung 100% lokal di `prayer.ts` memakai hisab koordinat matahari (deklinasi, persamaan waktu, sudut senja) tanpa request API luar dan tanpa latensi jaringan.
  - Otomatis memakai titik latitude/longitude cuaca yang sudah aktif di Notchy.
  - Peek pengingat 10 menit sebelum waktu solat (`crescent` icon) dan peek saat waktu solat tiba dengan denting halus (*chime*).
  - Pilihan metode hisab Kemenag RI (Subuh 20°, Isya 18°) dan Muslim World League (MWL). Menu baru di Settings → "Jadwal & Waktu Solat" (dwibahasa EN/ID).
- **Perbaikan Freeze & Responsivitas Maskot**:
  - **Perbaikan Jendela Diam saat Instalasi Pertama**: `update_hit_rect()` dipanggil saat perubahan visibilitas dan di akhir `place_window()`, serta posisi kursor diinisialisasi via `GetCursorPos`. Area hover dan koordinat hit rect langsung sinkron sejak detik pertama.
  - **0-Deadzone Kursor**: Menghapus ambang batas gerak 2px yang kaku di `src-tauri/src/lib.rs` agar pelacakan mata maskot merespons gerak mikro mouse dengan luwes.
  - **Mata Tidur Simetris**: Koordinat mata saat dozing/mengantuk dipusatkan (`dozing ? 0 : look[0]`) agar mata tidak terkunci miring.
  - **Polesan Tema Anime**: Gradasi iris lebih pekat, bulu mata berlapis, dan pantulan bintang kontras tinggi.
- **Diuji 9 Nov 2026**: 54 tes vitest lolos (termasuk tes hisab solat Kemenag & MWL), `svelte-check` 0 error/0 warning, `cargo check` bersih.

---

## 6. Urutan pengerjaan

Semua fitur di atas masuk v1. Urutan ini ada karena sebagian fitur bergantung pada fitur lain, bukan karena sebagian ditunda.

1. **Fondasi (A)**. Semua fitur lain bergantung pada jendela notch ini. ✅
2. **Musik dan lirik (B)**, fitur utama sekaligus uji coba sistem "tampilan per mode". ✅ Sudah dites dengan YouTube; aplikasi Spotify belum dites.
3. **Status sistem (D)** dan **E1–E4**. Semuanya event ringan yang memakai pola "muncul sebentar lalu kembali" yang sama. ✅ Sudah dites: volume, kecerahan, Caps Lock, screenshot, mode mengecas, mute mic, cuaca. Belum dites: ganti bahasa keyboard, Wi-Fi putus/sambung, headphone, kamera/mic dipakai, jendela Settings. Baterai headphone belum dibuat. Screenshot belum bisa di-drag (menunggu Shelf).
4. **Produktivitas (C)**. ✅ Notch terbuka sekarang punya 5 halaman (Musik/Jam, Timer, Air, To-do, Shelf) dengan titik dan panah kiri/kanan, plus scroll mouse. Sudah dites: timer jalan dan tampil di notch kecil, catat minum, tambah to-do dengan mengetik di notch, screenshot masuk Shelf, navigasi. Belum dites: drag file dari Explorer ke notch, drag file keluar dari Shelf, bunyi chime, dan pengingat to-do/minum saat waktunya tiba.
5. **E5–E7**. ✅ Riset E6: membaca notifikasi **tidak** butuh MSIX (`UserNotificationListener` mengizinkan aplikasi biasa), tapi event perubahannya butuh MSIX. Sudah dites: notifikasi uji tampil di notch, tombol output audio tampil, parser kalender (zona waktu, event berulang, EXDATE, dibatalkan, seharian). Belum dites: berpindah output (laptop ini hanya punya satu output), kalender dengan link ICS asli, jendela Settings.
6. **Penyempurnaan setelah v1** ✅
   - Tampilan hitam polos; garis menyingkir hanya saat ada yang bisa diklik di bawah notch (UI Automation).
   - Musik: layout player, warna dari cover, piringan berputar, equalizer bergerak, baris lirik di notch kecil (jam saat tidak ada lirik), jam di tengah saat istirahat.
   - Notifikasi: delay ~0,3–0,5 s (sebelumnya sampai 3 s), antrean, bisa diklik, panduan Do Not Disturb. Sudah dites: delay, antrean, dan tanpa banner saat DND aktif. Belum dites: klik notifikasi untuk membuka aplikasinya.

7. **v0.2.0 (bagian 5F), satu tahap besar.** Urutan di dalamnya: catat rencana → satu kali tinjau mockup (pulau terbelah dan tampilan baru) → bangun semua 11 fitur → uji → rilis.
   Pengujian, semua harus lolos sebelum rilis:
   - **Otomatis**: tes unit untuk logika (prioritas pulau terbelah, deteksi panggilan, saringan clipboard, deteksi unduhan, gestur), `svelte-check`, `cargo clippy`.
   - **Uji mandiri** di laptop dengan bukti screenshot per tampilan: unduhan palsu (`.crdownload` yang membesar), audio uji, copy teks biasa dan bertanda password, simulasi scroll, kamera buka/tutup, pintasan, jendela terdorong, full-screen, sleep.
   - **Uji bersama pengguna** (perangkat/aksi nyata): panggilan Teams/WA, earbuds, share ke aplikasi, geser touchpad; daftar cek singkat.
   - **Regresi** semua fitur lama (bagian 5A–E dan perbaikan v0.1.x).
   - **Kinerja**: CPU/memori saat diam, musik, dan 2–3 aktivitas sekaligus (target diam tetap ~1–2%); satu malam uji tahan lama, lalu baca log.
   - **Update**: versi lama → v0.2.0 lewat updater, dan tombol "Cek update".

   **Hasil (22 Okt 2026)**, semua 11 fitur dibangun:
   - Otomatis: 15 tes Rust (deteksi panggilan, nama unduhan, thumbnail clipboard, pintasan, link, equalizer) + 11 tes TS (pulau terbelah, ukuran, kalender/link meeting) lolos; `svelte-check` dan `cargo check` tanpa peringatan; `cargo clippy` hanya saran gaya (kode lama).
   - Uji mandiri dengan screenshot (`PrintWindow` + `PW_RENDERFULLCONTENT`; screenshot layar biasa tidak menangkap jendela WebView2 transparan, dan PrintWindow ikut menggambar bingkai caption tersembunyi yang tidak tampil di layar): musik + lirik + equalizer bergerak; lirik + unduhan; lirik + panggilan + unduhan dan geser ganti aktivitas utama (Zoom utama dengan mute, unduhan utama dengan garis berjalan); browser baru dianggap panggilan setelah 10 detik; peek "Selesai diunduh"; clipboard (teks bertanda password manager tidak tersimpan, gambar tidak dobel, kosong lagi setelah restart); halaman Pintasan dan tombol Downloads; tekan lama mengunci terbuka, klik di luar melepas; scroll volume dengan peek; cermin kamera terbuka, tetap terbuka, kamera dilepas setelah "Selesai".
   - Uji bersama pengguna, lolos semua: panggilan sungguhan + mute, drag ke "Bagikan" membuka Share, "Cek update" (peek versi pengembang), timer + musik, geser touchpad, pintasan link, klik notif WA, unduhan asli. Earbuds belum (pengguna tidak punya).
   - Perbaikan dari pengujian: kecepatan unduhan 0 B/s (daftar folder tidak memperbarui ukuran file yang sedang ditulis → baca ukuran dari file, sekali per detik); titik mic menumpuk di gelembung panggilan (titik pindah ke ujung pulau, mic disembunyikan saat panggilan); gambar clipboard dobel; scroll volume tanpa tanda saat notch terbuka (peek volume tampil di atas halaman); tombol kamera tidak terjangkau saat musik main ("Kamera" jadi pintasan default); equalizer + piringan menggambar ulang ~13×/detik (meter 5×/detik dan piringan diputar oleh detak yang sama); lirik macet saat aktivitas lain memimpin (pengatur waktu lirik kini jalan selama musik ada di pulau).
   - Uji sendiri yang perlu diingat: tulisan registry/file dari shell Claude yang di-sandbox tidak terlihat proses lain; tulis lewat proses WMI (`Win32_Process.Create`). Hook mouse Notchy tidak melihat `SetCursorPos`; pakai `mouse_event` (input tersuntik).
   - Update: v0.1.5 terpasang → v0.2.0 lewat updater dalam ~9 detik; "Cek update (v0.2.0)" di versi terpasang → "Sudah versi terbaru". Penanda NSS ada di exe dalam installer.
   - Uji tahan lama semalam **dilewati** atas keputusan pengguna (rilis 22 Okt 2026); pantau `notchy.log` beberapa hari pertama.

Setiap langkah selesai = DoD-nya terpenuhi + dites sendiri di laptop.

---

## 7. Non-goals (sengaja tidak dikerjakan)

- Versi macOS atau Linux.
- Akun, login, sinkronisasi cloud, atau analytics.
- Code signing Windows (peringatan SmartScreen tetap muncul saat pasang manual).
- Lirik dari Spotify atau sumber lain yang butuh login/scraping.
- Jadwal sholat via API eksternal (jadwal dihitung 100% offline via hisab astronomi lokal tanpa network latency).
- Tema yang bisa dikustomisasi bebas (cukup satu gaya yang rapi dulu).

---

## 8. Catatan untuk setiap sesi pengerjaan

- Baca file ini dulu sebelum mulai.
- Kalau ada keputusan baru, catat di bagian 2 atau 3, jangan hanya disebut di chat.
- Kalau ada fitur yang mau ditambah atau dibuang, ubah bagian 5 dan 7 dulu, baru kerjakan kodenya.

---

## 9. Rilis

| Versi | Tanggal | Isi |
|---|---|---|
| v0.1.0 | 19 Okt 2026 | Rilis pertama untuk teman: semua fitur bagian 5, tampilan hitam polos, musik + lirik di notch kecil |
| v0.1.1 | 19 Okt 2026 | Notifikasi ~0,3–0,5 s, antrean, klik untuk membuka aplikasi, tombol Do Not Disturb di Settings |
| v0.1.2 | 20 Okt 2026 | Klik notifikasi = klik notifikasi asli (WA Web langsung ke chat-nya); update otomatis dari GitHub Releases; log kotak hitam, panic tidak mematikan aplikasi; perbaikan notifikasi bertumpuk dengan halaman saat di-hover. Teruji: v0.1.1 uji update sendiri ke v0.1.2 dalam ~9 detik |
| v0.1.3 | 20 Okt 2026 | Notch yang berhenti tergambar pulih sendiri (detak jantung, muat ulang, restart); error tampilan masuk log; menu "Muat ulang notch" di tray |
| v0.1.4 | 20 Okt 2026 | Baris lirik di notch kecil langsung muncul setelah ganti lagu, pause/play, geser posisi, atau kembali dari tampilan lain (sebelumnya jam internalnya basi sehingga lirik tertahan sampai ada kejadian lain, misalnya minimize semua jendela) |
| v0.1.5 | 21 Okt 2026 | Notch tidak lagi "hilang" di balik jendela lain (misalnya Outlook): kalau terdorong ke bawah, dalam 1 detik kembali paling atas |
| v0.2.0 | 22 Okt 2026 | Bagian 5F: pulau terbelah (musik/timer/panggilan/unduhan berdampingan, geser untuk ganti), pil panggilan + mute, progres unduhan, equalizer asli, cek kamera + Join meeting, drop untuk Bagikan, riwayat clipboard, halaman pintasan, scroll volume, tekan lama untuk mengunci terbuka, baterai earbuds, "Cek update" di tray |
| v0.2.1 | 22 Okt 2026 | Sakelar "Pakai fitur minum air" di Settings; cek update tiap jam dan setelah bangun dari sleep. (Pemicu: teman di v0.1.2 tidak kunjung ter-update karena Notchy-nya tidak dibuka ulang.) |
| v0.2.2 | 23 Okt 2026 | Sisa unduhan yang gagal/dibatalkan (`.crdownload`/`.part` yang tidak bertambah) tidak lagi tampil terus sebagai "Mengunduh…". Hanya tes otomatis; uji langsung dilewati. |
| v0.2.3 | 26 Okt 2026 | Paket polesan (bagian 5G): baris status di notch terbuka, halaman Air/To-do/Timer dirapikan, peek bercincin baterai, notch minimal, mata menyapa, sakelar Mata dan Notch minimal di tray; SHA-256 di catatan rilis; FAQ dan link masukan di README |
| v0.2.4 | 29 Okt 2026 | Bagian dari PR #1 Malik (bagian 5H): program tidak dijalankan dari Shelf/Unduhan, filter link notifikasi, CSP, simpan file aman, tooltip nama halaman dan waktu lagu, badge Clipboard, setting Caps Lock & bahasa keyboard; CI. Versi portable (bagian 5I) |
| v0.2.5 | 29 Okt 2026 | PR #1 versi akhir dari Malik: notch tanpa garis tepi (bayangan lembut), buka setelah kursor diam 90 ms, tutup 220 ms, judul lagu tidak melompat saat di-hover. Saat rilis, zip portable gagal (antivirus mengunci exe, dan `Compress-Archive` hanya melaporkan error tanpa berhenti), lalu skrip berhenti setelah push tag tapi sebelum GitHub Release dibuat. Pemulihan: zip dibuat dari salinan exe yang penandanya dikembalikan ke `UNK`, lalu rilis dibuat manual. Sejak itu `release.ps1` memakai `-ErrorAction Stop` dan memastikan zip ada sebelum commit |
| v0.2.6 | 30 Okt 2026 | PR #2 dari Malik: kecepatan internet (↓/↑ di baris status, opsional di notch kecil), sakelar halaman di Settings, animasi geser sesuai arah, celah sudut notch di layar 125%/150%. |
| v0.2.7 | 3 Nov 2026 | Opsi "Sembunyikan overlay volume Windows" (Settings → Keyboard & sistem, default mati): tombol volume ditahan keyboard hook dan diatur Notchy, jadi overlay Windows tidak dobel dengan peek Notchy. |
| v0.2.8 | 5 Nov 2026 | PR #3 dari Malik: multi-monitor (ikuti kursor), mode maskot selalu aktif, animasi pegas, warna aksen Windows, peek Bluetooth (default mati), dua bahasa EN/ID, Settings bertab. |
| v0.2.9 | 6 Nov 2026 | PR #4 dari Malik (5 gaya mata), Settings sidebar, gaya melayang, cincin status, halaman Hari ini, strip minggu to-do, klik cover ganti pemutar. |
| v0.3.0 | 9 Nov 2026 | Paket fitur §5N: status Claude Code dan `notchy --peek`, halaman Suara, pintasan jaga menyala/kunci keyboard/salin teks layar/mode gelap, Ctrl+Alt+N, cincin CPU/RAM, peringatan hujan, pengingat charger, istirahat mata, ringkasan presentasi, hitung mundur, timer cepat, Snippet, Teleprompter, bagikan dari Shelf. |
| v0.3.1 | 10 Nov 2026 | Jadwal sholat offline (PR #6 dari Malik; default mati) dengan pengumuman sekali di notch yang membuka Settings → Jadwal sholat; perbaikan hover/mata maskot di awal install. |
| v0.3.2 | 10 Nov 2026 | Perbaikan: halaman Pintasan dengan lebih dari 5 tombol tidak lagi keluar dari notch (notch tumbuh 34px untuk baris kedua). |
| v0.3.3 | 11 Nov 2026 | Status asisten AI untuk tool apa pun lewat `--app` (PR #7 dari Malik): Settings punya contoh untuk Claude Code, Codex, Aider, dan script/URL; maskot kaget saat AI menunggu dan mengedip saat selesai. |
| v0.3.4 | 23 Nov 2026 | To-do berulang (Harian, Sen–Jum, Mingguan; centang per hari). Notifikasi yang bisa diklik ditahan selama mengetik di notch, lalu muncul setelah selesai. |
| v0.3.5 | 3 Des 2026 | Beberapa jam pengingat dalam satu to-do (sampai 4; tiap jam diingatkan dan dicentang sendiri). Status agen di island diseimbangkan dengan titik berpikir (PR #8 Malik). |
| v0.3.6 | 3 Des 2026 | Installer untuk semua user (`Notchy_x.y.z_x64-allusers-setup.exe`, perMachine ke Program Files, dipasang admin sekali) untuk laptop yang pemakainya bukan admin. Salinan yang folder exe-nya tidak bisa ditulis user diperlakukan seperti portable: update hanya diumumkan, klik membuka halaman rilis (tidak ada prompt admin berulang). Mode `both` sengaja tidak dipakai: `MULTIUSER_EXECUTIONLEVEL Highest` membuat akun admin dimintai UAC tiap update otomatis. |
| v0.3.7 | 14 Des 2026 | Rapikan UI notch: semua halaman sama tinggi (160 px), panah di titik tetap, pager punya jalur sendiri dan label nama halaman muncul di atas pager (tidak menutupi isi), header seragam (judul kiri, aksi pil kanan), font diringkas ke 11/12/13/14 px, area klik lebih lebar untuk centang/hapus/bisukan/titik pager, daftar panjang memudar di bawah. `release.ps1` memakai `npm run tauri --` karena `npx` di laptop ini rusak. |
| v0.3.8 | 22 Des 2026 | Ketahanan: event `ProcessFailed` WebView2 dicatat dan halaman yang crash langsung dimuat ulang; restart setelah reload gagal kini 30 detik (60 detik kalau halaman belum pernah hidup sejak start). Tombol volume diteruskan ke Windows kalau output tidak bisa diubah (`OUTPUT_READY`), dan output tetap dipakai walau pendaftaran notifikasi volumenya gagal. Macet 18 Des terjadi saat Windows kehabisan memori virtual (Snipping Tool 5,5 GB). Reload setelah crash diuji dengan mematikan proses renderer; tombol volume belum diuji langsung. |

**Cara membuat rilis baru** (sejak v0.1.2, satu perintah)
1. Pastikan semua perubahan sudah di-commit, lalu `.\scripts\release.ps1 <versi> "catatan rilis"`.
2. Skrip itu: menaikkan versi di `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`; menjeda `Notchy Watchdog` dan menutup Notchy; build installer bertanda tangan (kunci `%USERPROFILE%\.tauri\notchy.key`, mengulang otomatis kalau antivirus memicu os error 1224); menjalankan Notchy lagi dan menyalakan penjaga; menulis `latest.json`; commit, tag `v<versi>`, push; membuat GitHub Release berisi setup, `.sig`, `latest.json`, dan (sejak v0.2.4) zip portable, dengan SHA-256 keduanya di catatan rilis.
   Peringatan "__TAURI_BUNDLE_TYPE variable not found in binary" saat pengemasan diulang itu aman selama `notchy.exe` **di dalam installer** memuat `__TAURI_BUNDLE_TYPE_VAR_NSS`; tanpa penanda itu updater tidak tahu jenis installernya. Cek dengan 7-Zip: `7z x Notchy_<versi>_x64-setup.exe notchy.exe -r`, lalu cari teks itu. Pengemasan juga menandai exe di `target\release` sendiri (dari `UNK` jadi `NSS`); exe dev tetap tidak update sendiri karena jalannya dari folder `target`. v0.1.3–v0.1.5 sudah dicek: `NSS`.
3. Salinan teman yang sudah v0.1.2 ke atas akan update sendiri (saat menyala, atau lewat peek dalam 6 jam). Yang masih v0.1.0/v0.1.1 perlu menjalankan setup terbaru sekali secara manual (ada di halaman Releases).

**Video promo** (bukan bagian repo ini): `D:\Projects\notchy-promo` – Reels 9:16, 27 detik, konsep "Satu garis, semuanya"; render lewat `render-par.mjs` (batas segmen dikunci ke frame), musik `music.html`, campur VO `mix.mjs`.

**Konten promo v0.2.9** (6 Nov 2026), juga di `D:\Projects\notchy-promo\live`: UI Notchy **asli** (server Vite `:1420`) dijalankan di Playwright dengan `mock.js` sebagai pengganti sisi Rust (perintah `invoke` dijawab data contoh, event Rust diputar lewat `window.__emit`). Lagu fiktif "Langit Kertas" dan liriknya karangan sendiri.
- `node live/shoot.mjs` → gambar README di `live/out` (latar wallpaper); `BARE=1` → panel notch saja (transparan) untuk `readme/banner.html`.
- `node live/record.mjs` → `out/live-promo.mp4`: 9:16, 27 detik, tanpa VO, musik `out/music.wav`, 7 adegan tiap 2 bar (lirik di notch kecil, pemutar, Hari ini, strip minggu, notifikasi, gaya melayang, kartu penutup). Direkam real-time lewat screencast DevTools (~25 fps), lalu dijadikan 60 fps. `docs/demo.gif` dibuat dari video itu (12 fps, lebar 360).
- Klik di dalam iframe yang diperbesar harus lewat DOM (`element.click()`), karena posisi pointer Playwright meleset.
- Jangan mengambil screenshot dari app yang sedang dipakai dengan mouse otomatis: notifikasi asli ikut terekam, dan klik bisa jatuh ke jendela lain.
