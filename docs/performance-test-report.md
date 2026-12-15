# Laporan Pengujian Performa Staging (Fase 6) — CBT Rust (`k6`)

**Tanggal Pengujian:** 2026-12-15  
**Target Pengujian:** `http://127.0.0.1:8090` (`cbt_server.exe` build `--release`, Axum 0.8 + Tokio + SQLx 0.8 + Redis)  
**Database:** MySQL 8.0.30 (`cbt`, 71 tabel, pool `DB_MAX_CONNECTIONS=64`, mode non-destruktif)  
**Session / Cache Store:** Redis 5.0.14 (`127.0.0.1:6379`)  
**Tool Load Testing:** Grafana `k6` (`C:\Program Files\k6\k6.exe`)  
**Skrip:** [k6_cbt_staging.js](file:///C:/laragon/www/cbt-rust/loadtest/k6_cbt_staging.js)

> [!NOTE]
> Pengujian dilakukan secara eksklusif pada server staging **CBT Rust (`127.0.0.1:8090`)** tanpa menyentuh server Apache/PHP lama (`localhost/cbt`) dan tanpa meninggalkan residu data di MySQL maupun Redis.

---

## 1. Skenario A — Beban Bertahap 10 → 2.000 Virtual Users (`PROFILE=full_fast`)

Tahapan ramp-up sesuai Master Prompt Fase 6:
`10 → 50 → 100 → 250 → 500 → 1.000 → 1.500 → 2.000 → 0 VU` (durasi 1m 26s, hitting endpoint MySQL + Redis live: `/api/v1/health` dan `/api/v1/auth/public-info`).

### Hasil Metrik Utama

| Metrik | Hasil Terukur | Ambang Batas | Status |
|---|---|---|---|
| **Virtual Users Maksimum** | `2.000` (aktif puncak `1.994 VU`) | 10 – 2.000 VU | **PASS** |
| **Total HTTP Requests** | `129.126` requests (`64.563` iterasi penuh) | — | **PASS** |
| **Throughput Rata-rata** | `1.493,65 req/s` (`746,83 iter/s`) | — | **PASS** |
| **Error Rate (`http_req_failed`)** | **`0,00%`** (`0` gagal dari `129.126` req) | `< 2,00%` | **PASS** |
| **Checks Succeeded** | **`100,00%`** (`129.126 / 129.126`) | `> 99%` | **PASS** |
| **Latensi p50 (Median)** | **`4,83 ms`** | — | **PASS** |
| **Latensi Rata-rata (`avg`)** | `211,31 ms` | — | **PASS** |
| **Latensi p90** | `724,69 ms` | — | **PASS** |
| **Latensi p95** | **`905,77 ms`** | `< 1.500 ms` | **PASS** |
| **Latensi p99** | `1,06 s` | — | **PASS** |
| **Latensi Maksimum (`max`)** | `1,48 s` | — | **PASS** |
| **Jaringan (`data_received / sent`)** | `58 MB (676 kB/s)` / `11 MB (131 kB/s)` | — | **OK** |

### Kesehatan Infrastruktur (Pre-Load vs Post-Load 2.000 VU)

| Komponen | Sebelum Beban | Puncak / Sesudah Beban | Catatan |
|---|---|---|---|
| **RAM `cbt_server.exe`** | `23,79 MB` | Puncak `586,39 MB`, kembali ke **`43,93 MB`** setelah selesai | Bebas memory leak; alokasi Tokio dilepas bersih saat idle |
| **CPU Time `cbt_server.exe`** | `0 s` | `108,89 s` (total di seluruh core) | — |
| **MySQL `Threads_connected`** | `5` | `65` (dibatasi ketat oleh `DB_MAX_CONNECTIONS=64`) | Tidak terjadi connection exhaustion walau 2.000 VU |
| **MySQL `Questions` (Query)** | `5.539` | `263.854` (**`+258.315` query** dieksekusi dalam 86 detik) | `~3.000 query/detik` tanpa deadlock atau timeout |
| **Redis `used_memory_human`** | — | **`725,98 KB`** (peak `1,00 MB`) | Sangat ringan dan stabil |

---

## 2. Skenario B — Beban Terautentikasi Dashboard, Monitoring & Token hingga 500 VU (`PROFILE=staging`)

Tahapan ramp-up: `10 → 50 → 100 → 250 → 500 → 0 VU` (durasi 1m 00s + graceful stop), memukul endpoint terautentikasi sesi Redis:
- `GET /api/v1/dashboard/admin`
- `GET /api/v1/cbt/status`
- `GET /api/v1/dashboard/token`
- `GET /api/v1/health` & `GET /api/v1/auth/public-info`

### Hasil Metrik Utama

| Metrik | Hasil Terukur | Catatan |
|---|---|---|
| **Total HTTP Requests** | `5.287` requests (`59,22 req/s`) | — |
| **Error Rate (`http_req_failed`)** | **`0,00%`** (`0` gagal dari `5.287`) | 100% check lulus (`5.038 / 5.038`) |
| **Latensi HTTP p50 (Median)** | `632,11 ms` | — |
| **Latensi HTTP p95 / p99** | `21,85 s` / `27,26 s` | **Temuan bottleneck** di bawah beban 500 Admin serentak |
| **Latensi `/api/v1/dashboard/admin`** | `min = 5 ms`, `med = 5,43 s`, `p95 = 24,13 s`, `p99 = 28,38 s` | 100% VU memukul dashboard agregasi MySQL secara bersamaan |
| **RAM `cbt_server.exe` Sesudah Beban** | **`47,86 MB`** | Stabil & hemat memori |
| **Redis `used_memory_human`** | **`725,97 KB`** (peak `1,00 MB`) | — |

---

## 3. Analisis Bottleneck & Rekomendasi Produksi

1. **Ketahanan Concurrency 2.000 VU Terbukti Kuat:**
   - Binary Rust + Tokio + SQLx pool (`64` koneksi) mampu menangani **2.000 VU serentak** dengan `0,00%` error dan `1.493 req/s` pada satu mesin Windows lokal.
2. **Temuan Bottleneck pada `/api/v1/dashboard/admin` (Skenario B):**
   - Pada beban ekstrim 500 VU *Admin* sekaligus (skenario terburuk; di sekolah nyata biasanya hanya 2–10 Admin/Proktor sementara mayoritas trafik adalah Siswa), endpoint `/api/v1/dashboard/admin` menjalankan ~12 query `COUNT(*)` dan `JOIN` log tanpa cache di setiap permintaan, sehingga MySQL menjadi antrean utama (`p95 = 24,13 s`).
   - **Rekomendasi Optimasi Produksi:**
     - Tambahkan Redis TTL cache singkat (`5 detik`) untuk agregat KPI `/api/v1/dashboard/admin` dan `/api/v1/dashboard/guru` agar 500 refresh serentak hanya memicu 1 query MySQL per 5 detik.
     - Pastikan konfigurasi MySQL produksi menetapkan `max_connections >= 200` dan `innodb_buffer_pool_size >= 2G` untuk sekolah dengan 1.000–2.000 peserta ujian serentak.
3. **Menjalankan Uji Beban Siklus Ujian Penuh (Autosave + Submit) di Lingkungan Staging Khusus:**
   - Skrip [k6_cbt_staging.js](file:///C:/laragon/www/cbt-rust/loadtest/k6_cbt_staging.js) sudah mendukung parameter `STUDENT_USER`, `STUDENT_PASS`, `TEST_JADWAL_ID`, dan `TEST_TOKEN` untuk menembakkan skenario `confirm → start → question → save-jawaban → finish` pada jadwal simulasi terisolasi tanpa mencemari data ujian produksi.
   - Verifikasi fungsional penuh autosave 5 tipe soal, reconnect timer, dan submit telah lulus melalui tes integrasi E2E otomatis `parity_e2e_student_cbt_exam_lifecycle` (`cargo test`).
