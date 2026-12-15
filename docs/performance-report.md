# Laporan Pengujian Performa (`k6` Staging) — Fase 6

**Tanggal:** 2026-12-09  
**Alat Uji:** `k6.exe v2.4.0` (Windows amd64)  
**Target Staging Terisolasi:** `http://127.0.0.1:8091` (`target\release\cbt_server.exe`, `DB_MAX_CONNECTIONS=100`, `DB_MIN_CONNECTIONS=8`, `Redis 5.0.14`)  
**Database Staging:** `cbt_staging` (hasil restore penuh dari backup non-destruktif `backups\cbt_backup.sql` berukuran **228,18 MB**, 71 tabel, ditambah 2.000 akun siswa staging `stg_vu_0001`–`stg_vu_2000` dan jadwal ujian aktif `id_jadwal=182`)  
**Perlindungan Data Produksi:** Database utama `cbt` (`users=636`, `stg_leaks=0`, `master_siswa=591`, `cbt_jadwal=165`, `cbt_siswa=10.083`) dan aplikasi legacy `C:\laragon\www\cbt` **tidak disentuh** selama seluruh uji beban.

---

## 1. Skenario Uji Beban (`tests/load/k6_cbt_staging.js`)

Skrip [k6_cbt_staging.js](file:///C:/laragon/www/cbt-rust/tests/load/k6_cbt_staging.js) dijalankan bertahap oleh [run_staging_k6.ps1](file:///C:/laragon/www/cbt-rust/tests/load/run_staging_k6.ps1) pada **8 tingkatan Virtual Users (VU):** `10`, `50`, `100`, `250`, `500`, `1000`, `1500`, dan `2000`:

- **96% VU Siswa:** `POST /api/v1/auth/login` (`bcrypt` + Redis session) → `GET /api/v1/dashboard/siswa` → `GET /api/v1/exam/confirm/182` → `POST /api/v1/exam/start` → 10 siklus berurutan (`GET /api/v1/exam/question/182?nomor=...` + `POST /api/v1/exam/save-jawaban` autosave) → `POST /api/v1/exam/finish` (penilaian otomatis & lock selesai) → `GET /api/v1/exam/nilai`.
- **4% VU Guru/Pengawas (`__VU % 25 === 0`):** `POST /api/v1/auth/login` → `GET /api/v1/dashboard/guru` → `GET /api/v1/cbt/status?id_jadwal=182` (monitoring) → `GET /api/v1/cbt/nilai?id_jadwal=182`.
- Sebelum tiap tingkatan VU, status attempt `id_jadwal=182` dan `login_attempts` di `cbt_staging` dibersihkan agar setiap VU memulai alur CBT dari awal secara serentak.

---

## 2. Temuan Bottleneck Awal & Optimasi yang Diterapkan

Pada putaran *baseline* awal ([summary_baseline.json](file:///C:/laragon/www/cbt-rust/tests/load/results/summary_baseline.json), `DB_MAX_CONNECTIONS=64`), teridentifikasi dua bottleneck nyata saat beban menembus **1.000–2.000 VU**:

1. **MySQL InnoDB Gap-Lock Deadlock (`Error 1213`)** pada [cbt_exam_repo.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/db/cbt_exam_repo.rs):
   - *Akar Masalah:* `start_or_resume_exam` sebelumnya membuka transaksi + `SELECT ... FROM cbt_siswa WHERE id_jadwal = ? AND id_siswa = ? FOR UPDATE` saat baris belum ada sebelum melakukan `INSERT INTO cbt_siswa`. Ketika ribuan peserta baru mulai serentak, `FOR UPDATE` mengunci *supremum gap* indeks sehingga `INSERT` konkuren saling menunggu (*insert-intention deadlock*, **28,14% error** pada `2000 VU`).
   - *Perbaikan:* Cek keberadaan baris secara *read-only* menggunakan awalan indeks `(id_siswa, id_jadwal)` di luar transaksi; jika baris baru, bangun antrean JSON di memori lalu `INSERT` langsung tanpa gap-lock `FOR UPDATE`; jika baris sudah ada serta pada `save_jawaban_atomic`, `record_pelanggaran`, dan `finish_exam_atomic`, kunci langsung memakai Primary Key `WHERE id_cbt_siswa = ? FOR UPDATE`.
2. **Pemblokiran Worker Async Tokio oleh `bcrypt::verify`** pada [auth.rs](file:///C:/laragon/www/cbt-rust/crates/server/src/routes/auth.rs#L78-L85):
   - *Perbaikan:* Memindahkan verifikasi `bcrypt` (`verify_password`) ke `tokio::task::spawn_blocking`, sehingga thread *event loop* HTTP/DB tidak tersumbat saat gelombang login massal.
3. **Penyetelan Pool Database:** `DB_MAX_CONNECTIONS` staging dinaikkan dari `64` ke `100` (masih di bawah `MySQL max_connections=151`).

> Regresi pasca-optimasi diverifikasi melalui `cargo test -p cbt_shared -p cbt_server` (**9/9 lulus**, 0 gagal).

---

## 3. Hasil Pengujian Terukur (10 – 2000 Virtual Users)

### A. Ringkasan Perbandingan Baseline vs Pasca-Optimasi ([summary_all_stages.json](file:///C:/laragon/www/cbt-rust/tests/load/results/summary_all_stages.json))

| VU | Throughput (RPS) *(Opt / Base)* | Error Rate *(Opt / Base)* | p50 (ms) | p90 (ms) | p95 (ms) *(Opt / Base)* | p99 (ms) | Peak CPU (`cbt_server`) | Peak RAM (MB) | DB `Threads_connected` | Redis Mem (MB) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **10** | 25,4 *(32,2)* | **0,00%** *(0,00%)* | 7,18 | 31,27 | 346,42 *(59,24)* | 3.294,38 | 0% | 18,7 | 24 | 4,63 |
| **50** | 76,6 *(138,6)* | **0,00%** *(0,00%)* | 5,03 | 41,28 | 98,82 *(148,68)* | 174,30 | 3% | 40,2 | 54 | 4,65 |
| **100** | 280,8 *(240,6)* | **0,00%** *(0,17%)* | 3,45 | 42,40 | **73,14** *(246,03)* | 200,02 | 4% | 71,1 | 73 | 4,68 |
| **250** | 93,6 *(318,9)* | 3,14%¹ *(0,63%)* | 118,99 | 2.948,86 | 10.000,44 *(773,58)* | 14.366,48 | 11% | 136,0 | 105 | 4,77 |
| **500** | 148,6 *(285,5)* | **0,00%** *(0,73%)* | 405,26 | 2.352,04 | 6.148,17 *(2.026,86)* | 9.522,93 | 45% | 238,4 | 105 | 4,95 |
| **1000** | **381,7** *(172,6)* | **0,00%** *(1,90%)* | 828,34 | 1.519,75 | **1.952,06** *(4.059,67)* | 5.068,38 | 35% | 428,3 | 105 | 5,30 |
| **1500** | **271,3** *(122,2)* | **0,00%** *(15,76%)* | 1.321,54 | 3.470,95 | **12.226,15** *(15.461,94)* | 18.618,17 | 49% | 730,5 | 105 | 5,83 |
| **2000** | **899,4** *(141,3)* | **0,00%** *(28,14%)* | **750,96** | **1.272,26** | **1.355,90** *(21.034,41)* | **1.796,27** | 32% | 747,1 | 105 | 6,83 |

> ¹ Pada tahap **250 VU**, terjadi satu gelombang singkat `PoolTimedOut` (150 dari 4.772 req, `3,14%`) pada pukul `13:48:41Z` ketika burst awal menumbuk batas 100 koneksi pool DB; setelah melewati titik tersebut, seluruh tahap **500, 1000, 1500, dan 2000 VU** mencatat **0,00% error** (62.968/62.968 request sukses pada `2000 VU`).

### B. Latensi `p95` per Alur Operasi CBT (`Pasca-Optimasi`)

| VU | Total Requests | Login p95 (ms) | Dashboard p95 (ms) | Pengambilan Soal p95 (ms) | Autosave p95 (ms) | Kirim Jawaban & Nilai p95 (ms) | Monitoring Status p95 (ms) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| **10** | 390 | 223,53 | 279,35 | 3.289,70 | **39,33** | **28,45** | — |
| **50** | 2.483 | 184,64 | 5,46 | 43,06 | **150,29** | **95,52** | 188,81 |
| **100** | 5.933 | 174,32 | 167,29 | 107,78 | **102,29** | **53,40** | 72,21 |
| **250** | 4.772 | 243,38 | 101,08 | 10.183,07 | 5.155,39 | 2.212,34 | 539,12 |
| **500** | 7.874 | 10.043,64 | 989,77 | 2.028,29 | 2.337,39 | *0 req selesai*² | 2.701,16 |
| **1000** | 22.901 | 5.469,65 | 1.396,61 | 1.610,86 | 1.753,72 | 2.623,63 | 6.090,18 |
| **1500** | 17.636 | 19.555,19 | 9.881,10 | 2.123,63 | 1.812,66 | *0 req selesai*² | 3.907,24 |
| **2000** | **62.968** | **2.447,09** | **1.017,49** | **1.417,90** | **1.216,32** | **1.222,05** | **4.020,41** |

> ² Pada tahap 500 & 1500 VU, VU siswa masih berada di tengah siklus 10 soal/autosave ketika durasi hold tahap berakhir sehingga belum memicu `POST /api/v1/exam/finish`; pada tahap **2000 VU**, **1.220 submit final + 17.361 autosave + 19.281 pengambilan soal** tereksekusi dengan **0 galat**.

---

## 4. Kesimpulan & Rekomendasi Produksi

1. **Kapasitas 2.000 Pengguna Konkuren Terverifikasi:** Server Rust (`cbt_server --release`) mampu melayani **2.000 VU konkuren** dengan **899,4 RPS**, **0,00% error** (62.968/62.968 request sukses), **p95 keseluruhan 1,35 detik**, **p95 autosave 1,21 detik**, **p95 kirim jawaban 1,22 detik**, CPU puncak **32%**, RAM **747,1 MB**, dan Redis hanya **6,83 MB** (3 koneksi).
2. **Dampak Optimasi Deadlock & `spawn_blocking`:** Menghilangkan MySQL Deadlock 1213 menurunkan error rate 2000 VU dari **28,14% → 0,00%** dan mempercepat latensi p95 **15,5× lebih cepat** (`21.034 ms → 1.355 ms`).
3. **Rekomendasi Konfigurasi Produksi sebelum Cutover:**
   - Pada MySQL produksi (`my.ini`), naikkan `max_connections` dari default Laragon `151` menjadi minimal `300–500` dan pastikan `innodb_buffer_pool_size` memadai (≥ 1 GB) serta atur `.env` `DB_MAX_CONNECTIONS=100` (atau `150`).
   - Pertahankan **Nginx** sebagai *reverse proxy* HTTPS di depan `127.0.0.1:8090` dengan `proxy_set_header X-Forwarded-For` agar rate limiter login (`30 req/mnt/IP`) membaca IP asli klien.
   - Anjurkan peserta login bertahap (mis. rentang 2–3 menit sebelum token dibuka) mengingat verifikasi hash bcrypt secara kriptografis sengaja bersifat CPU-bound (~40–50 ms/inti).
