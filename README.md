# CBT Rust — Sistem Ujian Berbasis Komputer (100% Rust)

Aplikasi **Computer Based Test (CBT)** modern dengan arsitektur **100% Rust** (Backend **Axum + Tokio + SQLx + Redis** & Frontend **Leptos WebAssembly**), kompatibel penuh dan non-destruktif terhadap skema database MySQL/MariaDB eksisting (`71` tabel legacy + `7` tabel aditif Kurikulum Merdeka, AI, dan Sinkronisasi).

## Arsitektur & Teknologi
- **Backend (`crates/server`)**: Rust stable, Axum 0.8, Tokio, Tower-HTTP, SQLx 0.8 (MySQL/MariaDB, connection pool + prepared statements + transaksi atomik), Redis session store (dengan fallback in-memory), Argon2 / bcrypt `$2y$` compatible, CSRF token, rate limiting.
- **Frontend (`crates/web`)**: Leptos 0.7 (CSR WebAssembly via Trunk), 100% offline-ready, font lokal **Poppins**, komponen dropdown pencarian (`SearchSelect` / `MultiSearchSelect`), dukungan rumus **HTML5 MathML** (`<math>`, `<sup>`, `<sub>`).
- **Shared DTO (`crates/shared`)**: Tipe data, validasi, dan codec bersama antara backend & frontend.
- **Performa**: Teruji beban hingga **2.000 Virtual Users (k6)** (`129.126` request, `0.00%` error rate, median `4.83 ms`, p95 `905.77 ms` — lihat `docs/performance-test-report.md`).

---

## Fitur Utama

### 1. Master Data & Manajemen Pengguna
- **Master Data**: Tahun Pelajaran & Semester, Mata Pelajaran (+ import `.xlsx`/`.docx`), Jurusan, Ekstrakurikuler, Kelas / Rombel (+ kenaikan kelas & salin semester), Siswa (+ foto, import/export `.xlsx`), Kelulusan / Alumni, dan Guru (+ penugasan jabatan multi-mapel/wali kelas/ekskul).
- **User Management**: Administrator, Guru, dan Siswa (aktivasi satuan/massal, reset login/password, reset percobaan login, serta filter **Status Induk** dan **Status Akun Aktif / Tidak Aktif** di `/usersiswa`).

### 2. Setup CBT, Bank Soal & Engine Ujian
- **Setup CBT**: Jenis Ujian, Sesi, Ruang, Nomor Peserta otomatis, Atur Ruang/Sesi, Alokasi Waktu, Pengawas Ruang, Token CSPRNG rotasi otomatis.
- **Bank Soal & Editor Soal**:
  - Mendukung 6 format asesmen: **Pilihan Ganda**, **PG Kompleks**, **Benar/Salah Majemuk**, **Menjodohkan**, **Isian Singkat** (dengan variasi sinonim `|`), dan **Esai / Uraian**.
  - Import & Export **Word (`.docx`)** beserta gambar tersemat dan rumus.
- **Hardened CBT Exam Engine**: Timer *server-authoritative*, 1 sesi aktif per attempt, autosave & reconnect aman, proteksi kunci jawaban (tidak pernah dikirim ke klien), pencatatan pelanggaran *anti-cheat*, dan pencegahan pengiriman ganda.
- **Monitoring, Evaluasi & Cetak**: Status Siswa real-time, Monitoring Anti-Cheat, Hasil Ujian & Koreksi, Analisis Butir Soal (tingkat kesukaran, daya pembeda, KR-20), Rekap Nilai + Export `.xlsx`/`.csv`, Pusat Cetak A4 (Kartu Peserta, Absensi, Berita Acara), serta Backup SQL pure-Rust.

### 3. Kurikulum Merdeka & Rekap e-Rapor
- **Master Tujuan Pembelajaran (`/kurmertp`)**: Pemetaan TP per Mapel, Tingkat/Fase, dan KKTP minimum.
- **Scoring Engine Adil**:
  - **Benar/Salah Majemuk (`bs_per_row`)**: dinilai proporsional per pernyataan tanpa penalti ganda (`3/4 = 75%`), tetap memblokir kecurangan centang ganda.
  - **PG Kompleks**: pilihan mode `partial_penalty` (default), `partial_proportional`, dan `all_or_nothing`.
  - **Skor Maksimal per Butir** opsional pada `cbt_soal_kurmer_meta`.
- **Rekap Capaian per TP (`/cbtrekaptp`)**: Matriks Siswa × Kode TP, draf deskripsi capaian e-Rapor otomatis, dan **Unduh Excel e-Rapor (`.xlsx`)**.

### 4. AI Generator Bank Soal & AI Auto-Grading Esai
Mendukung multi-provider melalui `.env`: **Google Gemini API** (default `gemini-3.5-flash` dengan Structured Outputs & `thinkingBudget`), **OpenAI-compatible**, maupun **Ollama lokal** (offline LAN sekolah).
- **AI Generator Bank Soal (Wajib Persetujuan Guru)**:
  - Mode Batch di Detail Bank Soal (`/cbtbanksoal/detail/:id`): seluruh soal masuk staging `ai_question_drafts` (`pending_review`) — **tidak pernah** langsung masuk `cbt_soal` sebelum guru meninjau, mengedit, dan klik **Setujui & Simpan**.
  - Mode Asisten Langsung di Editor (`/cbtbanksoal/buatsoal/:id`): tombol **`✨ Buat dengan AI`** untuk seluruh 6 jenis soal mengisi form editor terlebih dahulu sebelum guru klik **`Simpan Soal`**.
- **AI Auto-Grading Esai Asinkron**:
  - Worker latar belakang (`tokio::spawn` + `Semaphore` + pemulihan otomatis saat restart) langsung menilai soal esai berbasis rubrik segera setelah siswa selesai ujian.
  - Jawaban kosong dinilai `0` tanpa memanggil API LLM; jawaban ber-keyakinan rendah (`confidence < AI_CONFIDENCE_REVIEW_THRESHOLD`) ditandai badge **Perlu Tinjau Guru**.
  - Mendukung **Teacher Manual Override** (`is_manual_override = 1`) yang mengunci skor guru agar tidak pernah ditimpa AI.

### 5. Sinkronisasi Pusat Idempoten Anti-Dobel (`/dbsync`)
- Endpoint feed `GET /api/v1/sync/export` (`X-Sync-Token` / Admin) dan klien penarik `POST /api/v1/sync/preview` (**Dry-Run**) & `POST /api/v1/sync/pull` (**Commit**).
- Mendukung mode **CBT Rust Sync API**, **Legacy CI3**, dan **JSON Snapshot (Offline)**.
- Pencocokan lewat `sync_external_map` + kunci natural + hash **SHA-256** (data identik di-*skip*), urutan topologis FK bebas Error 1062, delta download media `/uploads/`, dan proteksi penuh terhadap hasil ujian lokal (`cbt_siswa`).

---

## Instalasi & Menjalankan Secara Lokal

### Prasyarat
- Rust stable (`rustup target add wasm32-unknown-unknown`)
- Trunk (`cargo install trunk`)
- MySQL 8 / MariaDB (database `cbt`)
- Redis (opsional; fallback in-memory otomatis jika tidak aktif)

### 1. Konfigurasi Lingkungan
Salin `.env.example` menjadi `.env` lalu sesuaikan kredensial database, `SESSION_SECRET`, `AI_API_KEY` (opsional), dan `SYNC_API_TOKEN` (opsional):
```bash
cp .env.example .env
```

### 2. Migrasi Aditif (Non-Destruktif)
Tabel aditif (`migrations/001_kurmer_ai_sync_additive.sql`) diterapkan otomatis saat server berjalan pertama kali (`CREATE TABLE IF NOT EXISTS`) tanpa mengubah tabel legacy yang sudah ada.

### 3. Build Rilis Frontend & Backend
```bash
cd crates/web
trunk build --release --dist ../../dist
cd ../..
cargo build --release -p cbt_server
```

### 4. Jalankan Server
```bash
./target/release/cbt_server
```
Aplikasi aktif di `http://127.0.0.1:8090` (sesuai `APP_HOST` & `APP_PORT` di `.env`).

### 5. Menjalankan Pengujian
```bash
cargo check -p cbt_web --target wasm32-unknown-unknown
cargo test -p cbt_shared -p cbt_server -- --nocapture --test-threads=1
```

## Dokumentasi Lengkap
- `docs/parity-test-report.md` — Laporan pengujian paritas fungsional
- `docs/performance-test-report.md` — Laporan load test k6 hingga 2.000 VU
- `docs/deployment-and-rollback.md` — Panduan produksi (Nginx, systemd, rollback)
- `docs/cbt-workflow.md` & `docs/database-inventory.md` — Audit arsitektur & database
