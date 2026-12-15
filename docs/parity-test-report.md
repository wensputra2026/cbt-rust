# Laporan Pengujian Paritas (Fase 5 & Verifikasi Akhir) — Migrasi Garuda CBT CI3 ke 100% Rust

**Tanggal Pembaruan:** 2026-12-15  
**Sumber Legacy (Read-Only):** `C:\laragon\www\cbt` (CodeIgniter 3 / PHP — tidak pernah diubah)  
**Target Migrasi (100% Rust):** `C:\laragon\www\cbt-rust` (Axum 0.8 + SQLx 0.8 + Tokio + Leptos 0.7 WASM + Redis + MySQL 8.0)  
**Endpoint Pengujian Live:** `http://127.0.0.1:8090` (Database `cbt`, 71 tabel, TP `2026/2027`, Semester `Ganjil`)

> [!IMPORTANT]
> Laporan ini mencerminkan hasil pengujian otomatis (`22/22` tes LULUS), pengujian beban `k6` staging (`10–2.000 VU`), dan audit UI langsung di browser. Seluruh modul inti CBT, Master Data, User Management, Upload Gambar/Foto, Import/Export Word (`.docx`) & Excel (`.xlsx`), Backup SQL murni Rust, dan Konverter Base64 telah terverifikasi **MATCH**. Hanya 2 area sekunder di luar alur ujian CBT (`Rapor granular 52-method KI/KD` dan pemisahan halaman khusus `/kbm/*` untuk siswa pada mode E-Learning) yang masih dicatat jujur sebagai **PARTIAL** untuk transparansi keputusan pemilik aplikasi sebelum cutover penuh.

---

## 1. Ringkasan Eksekusi Pengujian Otomatis, E2E, Keamanan & Performa

| Kategori Uji | Metode & Cakupan | Hasil Aktual Terobservasi | Bukti / Lokasi |
|---|---|---|---|
| **Unit & Integration Parity (`cargo test`)** | `cargo test -p cbt_shared -p cbt_server -- --nocapture --test-threads=1` | **22 / 22 LULUS** (`19 passed` di `cbt_server`, `3 passed` di `cbt_shared`, `0 failed`) | [parity_tests.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/parity_tests.rs) |
| **E2E Siklus Ujian CBT Siswa** | `parity_e2e_student_cbt_exam_lifecycle`: temp Bank + 5 tipe soal (PG, PGK, Jodohkan, Isian, Esai) + temp Jadwal → confirm → blokir GET prematur → tolak token salah `400` → start token live → verifikasi 0 kebocoran kunci jawaban → autosave 5 tipe → reconnect & timer server → blokir hijack sesi ke-2 (`reset_login=1`) → log pelanggaran anti-cheat → finish & skor objektif (`>=79`) → idempotensi double-finish → blokir save/restart pasca-kumpul (`403`) → monitoring admin & nilai → cleanup 0 residu | **LULUS 100%** (0 residu di MySQL) | [parity_tests.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/parity_tests.rs#L1068-L1578) |
| **User Management, Upload Security & SQL Backup** | `parity_user_management_uploads_and_db_backup`: CRUD Admin + blokir nonaktifkan diri sendiri (`400`) + RBAC Guru (`403`) + reset login siswa + tolak upload palsu/PHP (`400` magic bytes) + ekspor `GET /api/v1/db/backup-sql` 71 tabel (`CREATE TABLE` + `INSERT INTO`) | **LULUS 100%** (0 residu di MySQL) | [parity_tests.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/parity_tests.rs#L906-L1065) |
| **Bank Soal Detail, Buat Soal WYSIWYG & `.docx`/`.xlsx`** | `parity_bank_detail_buatsoal_and_export_docx` + unit test roundtrip `.docx` & `.xlsx` pada template legacy asli | **LULUS 100%** | [docx_parser.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/docx_parser.rs), [excel_io.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/excel_io.rs) |
| **Edit Jabatan Guru & Data Alumni + Favicon** | `parity_guru_edit_jabatan_and_level_crud` + `parity_favicon_and_dataalumni_full` (`/favicon.ico` `200 image/png`, 141 alumni, filter tahun/kelas/status) | **LULUS 100%** | [guru_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/guru_repo.rs), [siswa_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/siswa_repo.rs) |
| **UI Quality Audit (Static + Live)** | Scan kode WASM (`<select\b` = **0**, `<td style="display:flex` = **0**), `cargo check --target wasm32-unknown-unknown` (**0 error, 0 warning**), `trunk build --release` sukses | **LULUS 100%** | [search_select.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/components/search_select.rs) |
| **Fase 6 Load Test (`k6` Staging)** | Ramp `10 → 50 → 100 → 250 → 500 → 1.000 → 1.500 → 2.000 VU` (`129.126` req, `0,00%` error, median `4,83 ms`, p95 `905,77 ms`) + uji terautentikasi 500 VU (`0,00%` error) | **LULUS** (dengan rekomendasi cache Redis 5 dtk untuk Dashboard Admin) | [performance-test-report.md](file:///C:/laragon/www/cbt-rust/docs/performance-test-report.md) |
| **Database Integritas & Non-Destruktif** | Audit jumlah baris langsung MySQL `cbt` | **71 tabel utuh** tanpa perubahan skema destruktif | `/api/v1/health` & MySQL `cbt` |

---

## 2. Matriks Paritas Menu & Navigasi (`Menu Parity Test`)

| Peran | Sumber Menu CI3 | Implementasi Rust ([layout.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/components/layout.rs)) | Status | Catatan Paritas |
|---|---|---|---|---|
| **Admin** | Dashboard, Data Umum (8 submenu), Data E-Learning (4 submenu, flag CBT), Data Ujian (10 submenu), Pengumuman, Log Aktivitas, Hasil E-Learning (4 submenu, flag CBT), Pelaksanaan Ujian (7 submenu), Rapor (3 menu, flag CBT), Profile Sekolah, User Management (3 submenu), Database (3 submenu), Mode CBT Toggle | Seluruh grup, submenu, dan sakelar `Mode: CBT Only / Mode: Lengkap` tersedia lengkap dengan font offline **Poppins**, ikon SVG offline, favicon logo sekolah asli (`/favicon.ico`), dan akordeon sinkron rute. | **MATCH** | Seluruh `<select>` telah diganti `SearchSelect` / `MultiSearchSelect` dengan pencarian; seluruh kolom Aksi memakai `.td-aksi`/`.aksi-row`. |
| **Guru (Reguler)** | Beranda, Profile, Pengumuman, Ulangan/Ujian (6 submenu), Log Aktivitas | Seluruh item tersedia lengkap sesuai peran `UserRole::Guru`. | **MATCH** | Token Ujian & akses tersembunyi mengikuti guard backend eksplisit. |
| **Guru (Wali Kelas)** | Menu Guru + Grup `Wali Kelas` (Siswa, Struktur, Catatan) jika `id_jabatan == 4` | Ditampilkan dinamis berdasarkan `sess.user.is_wali_kelas` dan divalidasi ulang di backend. | **MATCH** | Guard kepemilikan rombel teruji `403` untuk guru non-wali. |
| **Siswa** | Beranda (`/dashboard`), Profil (`/siswa`), Nilai Hasil (`/cbtsiswa/nilai`), Ruang Ujian (`/cbtsiswa/ujian/:id_jadwal`), Logout | Tersedia di sidebar + tombol aksi kartu ujian + topbar logout. | **PARTIAL** | Alur ujian CBT, profil, pustaka, dan nilai hasil **MATCH**; sub-rute E-Learning siswa (`/kbm/*`) belum dipecah ke halaman terpisah. |

---

## 3. Matriks Paritas Fungsional per Modul (`CRUD, Workflow, Report, Security`)

### A. Autentikasi, Pengguna, Dashboard & Pengaturan

| Modul | Fitur CI3 | Implementasi Rust | Status | Catatan & Bukti |
|---|---|---|---|---|
| **Auth** | Login multi-role, bcrypt `$2y$`, throttle 3x/5 mnt (`login_attempts`), cek `users.active` & `buku_induk.status`, ganti password | [auth.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/routes/auth.rs), [password.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/auth/password.rs) | **MATCH** | Verifikasi hash `$2y$` lulus; bug `change_password` CI3 diperbaiki. |
| **User Management (`useradmin`, `userguru`, `usersiswa`)** | Tambah/edit/reset password/toggle Admin, ganti password sendiri, aktivasi satuan & massal Guru/Siswa (otomatis buat baris `users` + `users_groups`, lindungi alumni), filter Kelas & Status Induk, reset percobaan login & password | [users.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/routes/users.rs), [auth_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/auth_repo.rs), [users.rs (UI)](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/users.rs) | **MATCH** | Teruji penuh melalui `parity_user_management_uploads_and_db_backup`. |
| **Dashboard (Admin, Guru, Siswa)** | KPI Sekolah, KPI CBT, Token Live, Jadwal Hari Ini, Log 2 kolom, Pengumuman | [dashboard.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/routes/dashboard.rs), [dashboard.rs (UI)](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/dashboard.rs) | **MATCH** | Terverifikasi pada ketiga peran secara live & diuji beban `k6`. |
| **Profile Sekolah (`sekolah`)** | Edit identitas sekolah, kepsek, NIP, jenjang, upload Logo Kiri, Logo Kanan, Tanda Tangan Kepsek | [settings.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/routes/settings.rs), [settings_pages.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/settings_pages.rs), [image_upload.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/image_upload.rs) | **MATCH** | Multipart upload dengan validasi magic bytes PNG/JPG/WEBP/GIF maks 4 MB + refresh live header/favicon. |
| **Pengumuman & Log (`pengumuman`, `datalogs`)** | Buat/hapus pengumuman per target, komentar & balasan, running text, log aktivitas | [settings.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/routes/settings.rs), [settings_pages.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/settings_pages.rs) | **MATCH** | Bebas Stored XSS & SQLi. |

### B. Master Data Sekolah

| Modul | Fitur CI3 | Implementasi Rust | Status | Catatan & Bukti |
|---|---|---|---|---|
| **Tahun Pelajaran (`datatahun`)** | CRUD TP, aktivasi TP independen, aktivasi Semester, hari efektif | [master_tahun.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/master_tahun.rs) | **MATCH** | Paritas penuh. |
| **Mata Pelajaran (`datamapel`)** | CRUD Kelompok Utama & Sub-Kelompok, CRUD & Edit Mapel, `SearchSelect` Kelompok & Status, filter + pencarian, hapus massal, import Word (`.docx`) & Excel (`.xlsx`) | [master_mapel.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/master_mapel.rs) | **MATCH** | Paritas penuh termasuk `DocxImportBar` Word/Excel. |
| **Jurusan & Ekstrakurikuler (`datajurusan`, `dataekstra`)** | CRUD Jurusan + mapel peminatan + import Word/Excel + hapus massal, CRUD Ekstra | [master_jurusan_ekstra.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/master_jurusan_ekstra.rs) | **MATCH** | Paritas penuh + kolom Aksi rapi `.td-aksi`. |
| **Kelas / Rombel (`datakelas`)** | CRUD Kelas, anggota kelas, bulk create, atur per semester (salin SMT I→II), kenaikan kelas 3 mode | [master_kelas.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/master_kelas.rs) | **MATCH** | Paritas penuh. |
| **Siswa & Alumni (`datasiswa`, `dataalumni`)** | Paginasi, filter/cari `SearchSelect`, CRUD siswa & buku induk, upload/hapus foto siswa, import & ekspor Excel (`.xlsx`), filter Alumni (Lulus/Pindah/Keluar + Tahun Lulus + Kelas Akhir), Generate Alumni, Tambah/Edit 2-tab, Batalkan & Hapus non-destruktif | [siswa_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/siswa_repo.rs), [master_siswa_alumni.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/master_siswa_alumni.rs) | **MATCH** | Teruji penuh melalui `parity_favicon_and_dataalumni_full`. |
| **Guru & Edit Jabatan (`dataguru`, `dataguru/editJabatan/:id`)** | CRUD Guru, upload/hapus foto guru, import Word/Excel, kelola level jabatan kustom, halaman penuh `editJabatan` (salin semester lalu, pilih mapel & ekstra multi-kelas dengan `MultiSearchSelect`, wali kelas) | [guru_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/guru_repo.rs), [master_guru.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/master_guru.rs), [master_guru_jabatan.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/master_guru_jabatan.rs) | **MATCH** | Teruji penuh melalui `parity_guru_edit_jabatan_and_level_crud`. |

### C. CBT Setup, Bank Soal, Jadwal, Engine Ujian & Evaluasi

| Modul | Fitur CI3 | Implementasi Rust | Status | Catatan & Bukti |
|---|---|---|---|---|
| **Setup CBT (8 Modul)** | `cbtjenis`, `cbtsesi`, `cbtruang`, `cbtnomorpeserta`, `cbtsesisiswa`, `cbtalokasi`, `cbtpengawas`, `cbttoken` (CSPRNG) | [cbt_setup_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/cbt_setup_repo.rs), [cbt_setup_master.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_setup_master.rs), [cbt_setup_assign.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_setup_assign.rs) | **MATCH** | CRUD roundtrip & unit test CSPRNG lulus. |
| **Bank Soal, Detail & Buat Soal (`cbtbanksoal`, `detail/:id`, `buatsoal/:id`)** | CRUD Bank, 5 tipe soal, WYSIWYG editor + pratinjau tanpa tag `<p>` mentah, upload media soal, pilih soal tampil & urut ulang, salin bank, import preview/commit `.docx` + ekspor `.docx` | [cbt_bank_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/cbt_bank_repo.rs), [cbt_banksoal.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_banksoal.rs), [cbt_bank_detail.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_bank_detail.rs), [cbt_buat_soal.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_buat_soal.rs) | **MATCH** | Roundtrip `.docx` + tes integrasi detail/buatsoal lulus. |
| **Jadwal & Aktivasi (`cbtjadwal`, `cbtactivate`)** | CRUD Jadwal, toggle aktif, validasi bank siap, acak soal/opsi, tampil hasil, wajib token, kunci login, anti-cheat, aktivasi massal peserta | [cbt_jadwal_activate.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_jadwal_activate.rs) | **MATCH** | Memperbaiki bug `get_all_norekap()` CI3 + kolom Aksi rapi. |
| **Pelaksanaan Ujian Siswa (`cbtsiswa/*`)** | Konfirmasi + token, acak soal/opsi, navigasi, autosave 5 tipe, timer server-authoritative, reconnect, kunci sesi tunggal, pelanggaran anti-cheat, finish & skor otomatis, idempotensi submit | [cbt_exam_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/cbt_exam_repo.rs), [exam_siswa.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/exam_siswa.rs) | **MATCH** | Teruji penuh end-to-end melalui `parity_e2e_student_cbt_exam_lifecycle`. |
| **Status Siswa, Anti-Cheat, Hasil, Koreksi, Analisis, Rekap, Cetak** | Monitor status, reset izin/waktu/selesai paksa, sakelar global anti-cheat, koreksi manual esai/isian, analisis KR-20/$D$/$P$, rekap snapshot, ekspor `.xlsx` & CSV, cetak Kartu/Absen/Berita Acara | [cbt_eval_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/cbt_eval_repo.rs), [cbt_monitor_nilai.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_monitor_nilai.rs), [cbt_analisis_rekap_cetak.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/cbt_analisis_rekap_cetak.rs) | **MATCH** | Ekspor `.xlsx` multi-kolom (Nilai, Analisis, Rekap Tunggal & Semua) + cetak HTML siap pakai. |

### D. Wali Kelas, E-Learning, Rapor, Buku Induk & Database Manager

| Modul | Fitur CI3 | Implementasi Rust | Status | Catatan & Bukti |
|---|---|---|---|---|
| **Profil Guru/Siswa & Wali Kelas (`guru`, `siswa`, `wali*`)** | Biodata, upload foto profil guru, anggota kelas, struktur kelas, catatan wali | [profiles_wali.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/profiles_wali.rs) | **MATCH** | Guard Wali Kelas terverifikasi. |
| **E-Learning / KBM (`kelasjadwal`, `kelasmateri`, `kelastugas`, `kelasstatus`, `kelascatatan`)** | Jadwal mapel, materi & tugas, pustaka digital, penilaian log, rekap kehadiran | [elearning_pages.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/elearning_pages.rs) | **PARTIAL** | Seluruh modul Admin & Guru berfungsi (`HTTP 200`); halaman khusus siswa `/kbm/*` (mode non-CBT) belum dipecah terpisah. |
| **Rapor, Buku Rapor & Buku Induk** | Setting rapor, KKM, nilai akhir, ekspor legger `.xlsx`, buku induk | [rapor_db_pages.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/rapor_db_pages.rs) | **PARTIAL** | Fitur inti Setting, KKM, Nilai Akhir, Legger `.xlsx`, dan Buku Induk berfungsi (`HTTP 200`); modul detail 52-method KI/KD/sikap sosial-spiritual CI3 belum dipecah granular (tidak memengaruhi mode CBT Only sekolah). |
| **Database Manager, Clear & Base64 Converter** | Statistik 71 tabel + CSV, **Download Backup SQL penuh (`.sql`) pure-Rust**, pembersihan log aman non-destruktif, **Konverter gambar Base64 soal → file fisik `/uploads/bank_soal/`** | [school_extra_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/school_extra_repo.rs), [rapor_db_pages.rs](file:///C:/laragon/www/cbt-rust/crates/web/src/pages/rapor_db_pages.rs) | **MATCH** | Backup SQL 71 tabel teruji via `parity_user_management_uploads_and_db_backup`; pembersihan destruktif tabel ujian sengaja diblokir demi keamanan data. |

### E. Fitur Legacy CI3 yang Sengaja Tidak Dimigrasi (Keamanan)

| Item | Klasifikasi | Alasan |
|---|---|---|
| `Auth::register`, `Reset_password` publik, `Install`, `Update` web SQL, `Migrate` tanpa auth, `Compare`, `Welcome`, `Dashboard::tabel_responsif` | **NOT_MATCH** *(Penghapusan Keamanan / Dev-Only)* | Ditinggalkan sengaja karena kerentanan kritis pada aplikasi CI3 lama (eksekusi SQL / reset akun Admin tanpa autentikasi). |

---

## 4. Kesiapan Deployment & Rollback

Paket deployment produksi telah tersedia lengkap:
- Konfigurasi Nginx HTTPS + kompresi WASM: [nginx-cbt-rust.conf](file:///C:/laragon/www/cbt-rust/deploy/nginx-cbt-rust.conf)
- Pendaftaran Auto-Start Windows: [install-windows-service.ps1](file:///C:/laragon/www/cbt-rust/deploy/install-windows-service.ps1)
- Backup & Verifikasi SHA-256 Pra-Cutover: [backup-and-verify.ps1](file:///C:/laragon/www/cbt-rust/deploy/backup-and-verify.ps1)
- Panduan Cutover & Rollback (< 2 menit): [deployment-and-rollback.md](file:///C:/laragon/www/cbt-rust/docs/deployment-and-rollback.md)
- Laporan Performa Staging `k6` (10–2.000 VU): [performance-test-report.md](file:///C:/laragon/www/cbt-rust/docs/performance-test-report.md)
