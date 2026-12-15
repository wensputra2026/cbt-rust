# Legacy Audit — Garuda CBT (CodeIgniter 3)

**Tanggal Audit:** 2026-12-09  
**Sumber Aplikasi (Read-Only):** `C:\laragon\www\cbt`  
**Lokasi Proyek Target:** `C:\laragon\www\cbt-rust` (belum ada kode Rust; hanya folder `docs/` yang dibuat pada Fase 0)  
**Mode Pemeriksaan:** Static Reverse Engineering + Inspeksi Skema & Berkas Read-Only (tanpa memodifikasi source code, file upload, maupun database lama).

---

## 1. Ringkasan Eksekutif & Inventaris Struktur Aplikasi

Aplikasi sumber `C:\laragon\www\cbt` adalah **Garuda CBT berbasis CodeIgniter 3 (PHP >= 7.3)** yang telah dikustomisasi untuk lingkungan sekolah (tampak string `CBT-SMANBEN` pada `members/guru/dashboard.php` dan deteksi VPS `smanben.sch.id` di `database.php`).

### Statistik Aset Kode Sumber
| Komponen | Lokasi | Jumlah | Catatan |
|---|---|---|---|
| Controllers | `application/controllers/*.php` | **56 file** | 53 extends `MY_Controller`, 3 extends `CI_Controller` (`Auth`, `Init`, `Install`). Terdapat 1 arsip sisa `Cbtsesisiswa.zip`. |
| Core Classes | `application/core/*.php` | **2 file** | `MY_Controller.php` (2.737 baris; menyimpan autentikasi global, `olah_nilai()`, koreksi CBT, analisis soal, dan `get_web_info()`) & `MY_Model.php` (2.102 baris; ORM relasional berbasis Avenirer MY_Model). |
| Models | `application/models/*.php` | **39 file** | 24 model ORM tipis (`extends MY_Model`) + 15 model bisnis besar (`Cbt_model` 85 method, `Kelas_model` 84 method, `Rapor_model` 78 method, `Master_model` 73 method, `Elearning_model` 53 method, `Dashboard_model` 37 method, `Auth_model` 31 method, `Dropdown_model` 29 method). |
| Views | `application/views/**/*.php` | **161+ file** | Template terpisah per peran: Admin (`_templates/dashboard/`), Guru (`members/guru/templates/`), Siswa (`members/siswa/templates/`), Auth (`_templates/auth/`), Installer (`install/`). |
| Helpers | `application/helpers/*.php` | **10 file** | `analisis_helper`, `csrf_helper`, `elearning_helper`, `init_helper`, `input_validation_helper`, `lisensi_helper` (stub `return true`), `my_helper`, `nilai_helper`, `proses_helper` (39 KB logika skor CBT), `serializing_helper`. Ditambah `helpers/url_helpers.php` di root. |
| Libraries | `application/libraries/` | **9 file** | `Auto_migrate.php` (19 KB, menjalankan `ALTER TABLE` runtime!), `Datatables.php` (Ignited-Datatables server-side), `Db_manager.php`, `MY_Upload.php`, `ModelDtoLoader.php`, `Uuid.php`, `recurseZip_lib.php`, `migrate_serialized_runner.php`, `ci_migrations_generator/Sqltoci.php`. |
| Hooks | `application/hooks/Db_log.php` | **1 file** | Didaftarkan pada `$hook['post_controller']` di `config/hooks.php`, tetapi **nonaktif** karena `$config['enable_hooks'] = FALSE` di `config/config.php:31`. |
| Migrations | `application/migrations/*.php` | **45 file** | Timestamp migration CI3 dari `20240802000000_add_kbm.php` s.d. `20260924000000_auto_sync_schema.php` + `migrate_serialized_to_json.php`. Versi target di `config/migration.php:73`: `20260924000000`. |
| Frontend JS Kustom | `assets/app/js/` | **70+ file** | jQuery, AdminLTE/Bootstrap, DataTables, Summernote, KaTeX, Mammoth.js (parse `.docx` di browser), ExcelJS & TableToExcel (ekspor Excel di browser), `linker-list.js` (soal menjodohkan), `mediaPlayer.js` (batas putar audio/video), `responsive-data-table.js`. |
| Uploads | `uploads/` | **1.328 file** | `bank_soal` (1.255 file), `profiles` (40), `import` (21), `settings` (5), `foto_siswa` (3), `file_siswa` (1), `materi` (1), `temp` (1), `tugas` (1). |
| Artefak Backup/Lama | Root `C:\laragon\www\cbt` | Beberapa | `cbt_database_siap_vps.sql` (421 MB), `cbt_database_siap_vps.zip`, `cbt.zip`, `main-1.6.0/`, `_backup_before_1.6.0/`, `backups/`, `repair_database.php`, `pentest-report-garudacbt-cbt.md`. |

---

## 2. Konfigurasi Inti & Routing

### 2.1 Konfigurasi Database (`application/config/database.php`)
- Memeriksa keberadaan `application/config/database_local.php` terlebih dahulu (tidak ditemukan pada instalasi lokal saat ini).
- Nama database aktif: **`cbt`** (`dbdriver: mysqli`, `dbprefix: ''`, `char_set: utf8`, `dbcollat: utf8_general_ci`).
- Lingkungan lokal: `hostname: 127.0.0.1`, `username: root`, `password: ''`.
- **Temuan Keamanan:** Kredensial VPS (`username: cbt`, password plaintext) di-hardcode langsung pada baris 17–19 `application/config/database.php`.

### 2.2 Konfigurasi Aplikasi (`application/config/config.php`)
- **Timezone:** `Asia/Jakarta` (`config.php:4`).
- **Session:** Driver `files` ke `application/cache/sessions` (fallback `sys_get_temp_dir()`), cookie `ci_session`, masa berlaku `86400` detik (24 jam), `sess_match_ip = FALSE` (mendukung Cloudflare/mobile), `sess_regenerate_destroy = FALSE` (menghindari putus sesi saat concurrent AJAX CBT).
- **CSRF:** `csrf_protection = TRUE`, `csrf_token_name = 'csrf_token'`, `csrf_cookie_name = 'csrf_cookie'`, `csrf_expire = 108000` detik (30 jam), `csrf_regenerate = FALSE`, `csrf_exclude_uris = []` (pengecualian lama `kelasmateri/*` sudah dikomentari).
- **Encryption Key:** Hardcoded `'498f8140edc311eb94b9c83dd4416dc8'` (`config.php:60`).
- **Reverse Proxy:** Daftar CIDR IP Cloudflare di-whitelist pada `$config['proxy_ips']` (`config.php:288`).
- **Cookie Security:** `cookie_httponly = FALSE` (`config.php:151`), `cookie_secure = $is_https`.
- **Hooks:** `enable_hooks = FALSE` (`config.php:31`).

### 2.3 Routing (`application/config/routes.php`)
```php
$route['default_controller'] = 'init';
$route['login']              = 'Auth/index';
$route['logout']             = 'Auth/logout';
$route['404_override']       = 'auth';
$route['translate_uri_dashes'] = FALSE;
```
Seluruh routing lain menggunakan **auto-routing CI3** (`/controller/method/arg1/arg2`), sehingga **setiap method `public` (termasuk method tanpa modifier eksplisit di PHP dan seluruh method `public` pada `MY_Controller`) otomatis terekspos sebagai endpoint HTTP!**

---

## 3. Proses Background, Cron Jobs, & API Eksternal

| Mekanisme | Status | Bukti File | Keterangan |
|---|---|---|---|
| Cron job OS/CLI | **MISSING** | Tidak ditemukan skrip cron/CLI | Rotasi token otomatis (`getValidToken()`) & auto-migrate berjalan secara **lazy pada HTTP request** (`Init::index`, `Dashboard::index`, `Cbttoken::loadToken`), bukan lewat cron. |
| Auto Migration Runtime | **WORKING (Berisiko)** | `application/libraries/Auto_migrate.php`, dipanggil di `Init.php:18-19` & `Dashboard.php:147-148` | Setiap Admin membuka `/dashboard`, `Auto_migrate::run_migration()` mengeksekusi pengecekan skema & `ALTER TABLE` runtime. Demikian juga `Dashboard_model::ensureAntiCheatColumn()` (`ALTER TABLE setting ADD COLUMN anti_cheat_active`), `Datamapel.php:49`, `Rapor.php:43`, `Sekolah.php:69`. Di Rust, hal ini wajib diganti migrasi terkontrol (non-destruktif). |
| External HTTP Fetch (OG Scraper) | **WORKING (Rentan SSRF)** | `application/core/MY_Controller.php:2587-2736` (`get_web_info()`) | Mengambil metadata Open Graph via `curl_init()` untuk fitur Perpustakaan Digital (`Elearning::perpustakaan`). Tidak ada validasi IP privat/localhost & `CURLOPT_SSL_VERIFYPEER = false`. |
| License Server | **UI_ONLY / Stub** | `application/helpers/lisensi_helper.php:1-5` | `check_license_server()` hanya mengembalikan `true`; tidak ada panggilan API eksternal. |
| Polling AJAX Real-Time | **WORKING** | `views/members/siswa/cbt/ujian.php:298-305`, `views/dashboard.php`, `views/cbt/status/monitoring.php` | Siswa mem-poll `cbtsiswa/status_anticheat` setiap 10 detik; Admin mem-poll token, status ujian, dan log aktivitas via `setInterval`. |

---

## 4. Audit Keamanan & Kerentanan Kritis (Terverifikasi dari Source Code)

Selain temuan yang tercatat di `pentest-report-garudacbt-cbt.md`, audit kode sumber langsung mengungkap **kerentanan kritis tambahan** yang wajib dituntaskan pada arsitektur Rust:

| ID | Kerentanan | Severity | Lokasi Bukti | Dampak & Tindakan Wajib di Rust |
|---|---|---|---|---|
| **SEC-01** | **Unauthenticated Arbitrary Password Reset (semua akun termasuk Admin)** | **Critical** | `MY_Controller.php:42` (`$url !== 'reset_password'`), `controllers/Reset_password.php:17-66` | Siapa pun tanpa login dapat `POST /reset_password/reset` dengan `username=admin` untuk mengganti sandi Admin tanpa verifikasi sandi lama/token. Di Rust: wajib token reset bertanda tangan + batas waktu + verifikasi admin/OTP. |
| **SEC-02** | **Unauthenticated Public Registration ke Role Admin** | **Critical** | `controllers/Auth.php:162-176` (`Auth::register()`) | `POST /auth/register` dengan `role=1` mendaftarkan akun baru sebagai Admin tanpa autentikasi. (GET gagal karena view `register.php` hilang). Di Rust: hapus endpoint registrasi publik; pembuatan user hanya melalui Admin. |
| **SEC-03** | **Unauthenticated Database Dump & Destructive Migration** | **Critical** | `MY_Controller.php:42` (`$url !== 'migrate'`), `controllers/Migrate.php:87-124` (`get_table`), `empty_table`, `resetMigration` | Tanpa login, `GET /migrate/get_table?table=users` atau `cbt_soal` membocorkan seluruh isi tabel termasuk hash sandi & kunci jawaban, serta memungkinkan pengosongan tabel. Di Rust: migrasi hanya via CLI/Admin terautentikasi. |
| **SEC-04** | **Unauthenticated Installer & RCE via `database.php`** | **Critical** | `controllers/Install.php:106-146, 192-316` (`checkDatabase`, `createAdmin`, `createSetting`) | Installer tidak dikunci setelah terpasang; siapa pun dapat membuat Admin baru atau menulis kode PHP ke `database.php`. Di Rust: konfigurasi lewat `.env` & lock instalasi permanen. |
| **SEC-05** | **Unauthenticated Arbitrary SQL via Hardcoded Encryption Key** | **Critical** | `controllers/Update.php`, `config/config.php:60` | `Update` tidak memeriksa `is_admin()`, hanya `MY_Controller` (login siswa biasa cukup untuk mengaksesnya!) dan memakai `encryption_key` hardcoded. Di Rust: hapus endpoint eksekusi SQL mentah dari web. |
| **SEC-06** | **Kebocoran Kunci Jawaban CBT ke Browser Siswa** | **Critical** | `controllers/Cbtsiswa.php:1212, 1215, 1571` | `POST /cbtsiswa/validasi_jadwal` mengirim `queue` (berisi `jawaban_benar` tiap soal) dan `bank->soal` (berisi kolom `jawaban`) dalam respons JSON ke browser siswa! `loadNomorSoal` juga mengirim `tabel` kunci menjodohkan. Di Rust: **answer key dilarang keras keluar dari server**. |
| **SEC-07** | **CBT IDOR + Bypass IP Lock + Bypass Timer** | **Critical** | `controllers/Cbtsiswa.php:126, 240, 300, 534, 1280, 1286, 1380-1390, 1766, 1840` | Endpoint `Cbtsiswa` mengambil `id_siswa` dari POST/GET bukan dari sesi login (IDOR). Baris 1286 salah assign `$curr_address = $support_info['status']` (boolean `true` yang lolos `==` terhadap IP apa pun). Validasi habis waktu di `loadNomorSoal` dikomentari, dan `saveJawaban` tidak cek timer maupun status selesai (`status=2`). Di Rust: derive `siswa_id` 100% dari sesi + server-authoritative timer + row locking transaksi. |
| **SEC-08** | **SSRF via `MY_Controller::get_web_info()`** | **High** | `core/MY_Controller.php:2587-2736` | Method `public` pada base controller otomatis terekspos di semua controller (termasuk `/migrate/get_web_info` tanpa login). Mengakses URL sembarangan via cURL. Di Rust: batasi hanya Admin/Guru dengan validasi domain/blokir IP privat (RFC 1918 / loopback / metadata). |
| **SEC-09** | **SQL Injection (String Concatenation)** | **High** | `Post_model.php`, `Dashboard_model.php`, `Cbt_model.php`, `Dropdown_model.php`, `Elearning_model.php`, `Master_model.php` | Penggabungan string langsung pada `where()` / `get_where()` (terkonfirmasi pada `pentest-report-garudacbt-cbt.md` GBT-004 & GBT-005). Di Rust: 100% SQLx parameterized queries. |
| **SEC-10** | **Penyimpanan Password Plaintext di `master_siswa` & `master_guru`** | **High** | `master_siswa.password`, `master_guru.password`, `Auth_model.php:142, 292`, `Reset_password.php:42, 45` | Password siswa & guru disimpan plaintext di tabel master untuk cetak kartu ujian (selain bcrypt di `users`). Perlu keputusan pemilik aplikasi pada Fase 1 apakah fitur cetak password kartu peserta dipertahankan via enkripsi reversibel (AES-256-GCM dengan kunci server) atau diganti PIN sekali pakai. |
| **SEC-11** | **Stored XSS & `cookie_httponly = FALSE`** | **Medium** | `Pengumuman.php`, `views/pengumuman/data.php`, `config/config.php:151` | Konten pengumuman/komentar dirender tanpa sanitasi HTML, dan `input->post(..., false)` dipakai luas. Di Rust: `HttpOnly` cookie + sanitasi HTML (Ammonia) untuk konten rich-text. |

---

## 5. Anomali, Fitur Rusak, & Artefak Mati yang Ditemukan

1. **Mode Ganda (Full Mode vs CBT-Only Mode):** Sidebar Admin memakai `localStorage.getItem('garudaCBT.login') === '1'` untuk menyembunyikan menu `Data E-Learning`, `Hasil E-Learning`, `Rapor`, dan `Setting Rapor`. Namun **backend controller untuk seluruh modul tersebut tetap aktif**. Sidebar Guru & Siswa pada versi kustom ini bahkan sudah menghapus link E-Learning & Rapor dari menu, tetapi controller `Elearning`, `Kbm`, `Rapor`, `Bukurapor`, `Bukuinduk`, `Kelascatatan`, dan `Siswa` masih ada dan dapat diakses lewat URL.
   > **Konflik yang perlu keputusan Pemilik Aplikasi:** Apakah pada migrasi Rust seluruh modul E-Learning & Rapor tetap dimigrasikan penuh dengan toggle Mode CBT / Full Mode, atau dibekukan sesuai tampilan sidebar saat ini? Sesuai aturan Fase 0, seluruh modul tetap dipetakan dan **tidak ada yang dihilangkan** tanpa persetujuan.
2. **Broken Link & Missing Views Terverifikasi:**
   - Sidebar Admin `_templates/dashboard/sidebar.php:117` mengarah ke `setting/rapor` → controller `Setting` **tidak ada** (seharusnya `rapor`).
   - `Auth::register()` merender view `register` → file `views/register.php` **tidak ada**.
   - `Dataekstra::import()` merender `master/ekstra/import` → file **tidak ada**.
   - `Datajurusan::import()` merender `master/jurusan/import` → file **tidak ada**.
   - `Dataalumni`: view `master/alumni/add.php` dan `edit.php` memanggil `dataalumni/create`, `dataalumni/do_import`, `dataalumni/uploadfile`, `dataalumni/deletefoto` → **semua method tidak ada** di `Dataalumni.php`.
   - `Rapor`: view `harian.php` memanggil `rapor/downloadtemplateharian` (nama method asli: `downloadNilaiHarian`); view `sosial.php` & `spiritual.php` memanggil `rapor/uploadsosial` & `rapor/uploadspiritual` (**method tidak ada**).
   - `Kbm`: view `arsip.php` memanggil `kbm/buka` (nama method asli: `bukaMateri` / `bukaTugas`).
   - `Auth_model::change_password()` (`Auth_model.php:423-431`): **BUG** — memanggil `->result()` (mengembalikan array) lalu mengakses `$check->password`.
   - `Cbtjadwal::get_all_norekap()` (`Cbtjadwal.php:484-529`): **BROKEN** — melakukan JOIN ke tabel lama (`cbt_rekap_nilai`, `cbt_nilai`, `cbt_durasi_siswa`, `cbt_soal_siswa`) yang sudah dihapus pada migrasi 2024.
   - `Compare.php`: **BROKEN** — memanggil DB group `main_garuda` & `live` yang tidak didefinisikan di `database.php`.
   - `Cbtbanksoal`: method `previewword` di view/JS tidak ada di controller (digantikan Mammoth.js client-side).
   - `Cbtstatus::getSiswaKelas()` & `getSiswaRuang()`: memanggil `cbt->getDurasiSiswaByJadwal()` yang mengarah ke tabel lama `cbt_durasi_siswa` (sudah digantikan `getStatusSiswa()` & `get_status_ruang()`).
3. **Arsitektur Data Ter-serialisasi Campuran (PHP `serialize` + JSON):** Banyak kolom (`bank_kelas`, `mapel_kelas`, `ekstra_kelas`, `jawaban`, `nilai`, `nilai_input`, `pelanggaran`, `opsi_a`, `materi_kelas`, `istirahat`, `jumlah_siswa`) membaca format campuran PHP `serialize()` lama dan JSON baru melalui `MY_Controller::maybe_unserialize()`. Di Rust, lapisan deserialisasi **wajib mendukung keduanya (atau memigrasikan secara aman non-destruktif)** agar 100% data lama terbaca tanpa kehilangan data.
