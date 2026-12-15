# Rust Migration Plan — Garuda CBT CI3 → 100% Rust

**Target Lokasi Proyek:** `C:\laragon\www\cbt-rust`  
**Status Saat Ini:** **FASE 0 SELESAI — MENUNGGU PERSETUJUAN PEMILIK APLIKASI** (belum ada source code Rust yang ditulis; folder sumber `C:\laragon\www\cbt` tidak diubah sama sekali).

---

## 1. Arsitektur Target (100% Rust — Workspace Cargo)

```
C:\laragon\www\cbt-rust\
├── Cargo.toml                 # Cargo workspace (backend, frontend, shared, cli)
├── docs\                      # Dokumentasi audit, mapping, parity, load test
├── crates\
│   ├── shared\                # DTO request/response, enum role, validasi, tipe soal (kompilasi native & wasm32)
│   ├── server\                # Axum + Tokio + Tower + SQLx (MySQL) + Redis + Tracing
│   │   ├── config\            # Typed env config (.env), secrets, feature flags
│   │   ├── db\                # SQLx MySQL pool, repository layer per domain, PHP-serialize fallback parser
│   │   ├── auth\              # Session (Redis/DB), Argon2/Bcrypt verify (kompatibel hash $2y$ CI3!), RBAC middleware, CSRF, rate limiter
│   │   ├── cbt_engine\        # Server-authoritative timer, atomic answer autosave, scoring engine (5 tipe), item analysis (KR-20/Cronbach)
│   │   ├── handlers\          # REST/JSON & SSR endpoints per modul (100% route parity)
│   │   ├── export\            # Generator Excel (.xlsx), Word (.docx), & Print/PDF-ready HTML dalam Rust murni
│   │   └── media\             # Safe upload handler, MIME magic-byte check, serving uploads/ lama tanpa migrasi path
│   ├── web\                   # Leptos (Rust + WebAssembly) responsive UI & reusable components
│   │   ├── layouts\           # Layout Admin, Guru, Siswa, Exam Fullscreen
│   │   ├── components\        # DataTable server-side, Modal, RichText/Math renderer, LinkerList (Menjodohkan), MediaPlayer, Timer
│   │   └── pages\             # Seluruh halaman sesuai menu-inventory.md
│   └── cli\                   # Utilitas CLI aman: backup-verify, row-count-baseline, index-proposal, parity-check
└── deploy\                    # Konfigurasi Nginx (HTTPS, static/uploads caching, gzip/brotli), systemd/Windows service
```

### Catatan Kompatibilitas Teknis Kritis
1. **Hash Password CI3 (`$2y$` bcrypt):** PHP `password_hash(..., PASSWORD_BCRYPT)` menghasilkan prefix `$2y$`. Crate `bcrypt` di Rust mendukung verifikasi `$2y$` secara langsung sehingga **seluruh 628 akun existing dapat langsung login tanpa reset password**.
2. **Deserialisasi Campuran PHP `serialize()` & JSON:** Modul `crates/shared/src/legacy_codec.rs` akan mem-parsing kolom JSON maupun PHP serialized (`a:...`, `O:...`, `s:...`) secara read-safe tanpa mengubah struktur data lama di database.
3. **Rich-Text Editor & Formula Matematika (KaTeX) pada Leptos WASM:**
   - Rendering soal HTML + rumus matematika KaTeX/MathML + `uploads/bank_soal/*` dijaga 100% kompatibel dengan konten HTML yang sudah tersimpan di 2.668 butir soal `cbt_soal`.
   - Jika pada editor soal guru dibutuhkan bridge tipis ke KaTeX/Canvas untuk tampilan rumus, hal tersebut akan didokumentasikan dan dimintakan persetujuan sebelum implementasi (sesuai aturan Bagian 3 Master Prompt).
4. **Redis (Opsional / Direkomendasikan untuk 2.000 VU):**
   - Session store & single-active-exam-session lock (`exam:active:{jadwal}:{siswa}`).
   - Cache read-heavy (daftar soal bank soal per jadwal, token aktif, setting sekolah & `anti_cheat_active`) untuk memangkas beban MySQL >90% saat 2.000 siswa ujian bersamaan.
   - Rate limiter login & endpoint CBT.

---

## 2. Roadmap Tahapan Migrasi (Fase 1 – Fase 6)

| Fase | Aktivitas Utama | Output & Gerbang Persetujuan |
|---|---|---|
| **Fase 0 (Selesai)** | Audit & Reverse Engineering penuh `C:\laragon\www\cbt` (read-only) | 8 dokumen di `C:\laragon\www\cbt-rust\docs\` → **BERHENTI & TUNGGU PERSETUJUAN** |
| **Fase 1** | Pemetaan kompatibilitas detail (field, tombol, validasi, query, hak akses) + verifikasi baseline jumlah baris live MySQL `cbt` (read-only) + penyelesaian 5 keputusan terbuka | Matriks final `docs/migration-mapping.md` + baseline checksum/row-count DB |
| **Fase 2** | Desain arsitektur & repository SQLx untuk ke-71 tabel lama (zero destructive DDL) + proposal terpisah penambahan indeks non-destruktif (`CREATE INDEX`) beserta rollback plan | Proposal indeks disetujui + integration test read/write pada clone DB staging |
| **Fase 3** | Fondasi Rust: Cargo workspace, Axum + Leptos WASM build pipeline, SQLx pool, Redis session/cache, Bcrypt `$2y$` auth, RBAC middleware, CSRF, rate limiter, audit log, health check, error handling | Fondasi lolos unit & security test (menutup seluruh SEC-01 s.d. SEC-11) |
| **Fase 4** | Migrasi modul bertahap (urutan 14 domain sesuai Bagian 8 Master Prompt):<br>1. Auth & User Management<br>2. Dashboard<br>3. Master Data (TP, Mapel, Jurusan, Kelas, Siswa, Ekstra, Alumni, Guru)<br>4. Pengaturan Sekolah, Pengumuman, Log, DB Manager/Converter<br>5. Setup CBT (Jenis, Sesi, Ruang, Nopes, SesiSiswa, Alokasi, Pengawas, Token, Aktivasi)<br>6. Bank Soal & Import Word/Excel<br>7. Jadwal Ujian<br>8. **CBT Engine Siswa** (hardened: no answer-key leak, server timer, atomic autosave, reconnect, anti-cheat)<br>9. Monitoring & Pengawasan (`Cbtstatus`)<br>10. Penilaian, Koreksi, Input Manual, Pengurangan Pelanggaran (`Cbtnilai`)<br>11. Rekap Nilai & Analisis Butir Soal (`Cbtrekap`, `Cbtanalisis`)<br>12. Cetak Administrasi (`Cbtcetak`)<br>13. Wali Kelas & Catatan Mapel<br>14. E-Learning (`Elearning`, `Kbm`, `Siswa`) & Rapor (`Rapor`, `Bukurapor`, `Bukuinduk`) | Setiap modul disertai unit test, API test, dan verifikasi UI Leptos sebelum lanjut ke modul berikutnya |
| **Fase 5** | Pengujian Paritas menyeluruh CI3 vs Rust (Menu, Route, Permission, CRUD, Workflow, DB, Report/Export, CBT E2E, Regression, Security Test) | `docs/parity-test-report.md` (target 100% `MATCH`, 0 `NOT_MATCH`) |
| **Fase 6** | Pengujian Performa staging menggunakan **k6** (tahapan 10, 50, 100, 250, 500, 1000, 1500, 2000 VU) pada clone database staging (bukan produksi) | Laporan p50/p90/p95/p99, error rate, CPU/RAM/DB/Redis, rencana cutover & rollback |

---

## 3. Strategi Perlindungan Data & Rollback

1. **Sebelum Menulis Data Apapun (Pra-Fase 2):**
   - Buat dump penuh database `cbt` (`mysqldump --single-transaction --routines --triggers cbt`) dan uji restore ke database staging terpisah (mis. `cbt_staging`).
   - Backup penuh direktori `C:\laragon\www\cbt\uploads\` (1.328 file) dan `application/config/`.
   - Catat `SELECT COUNT(*)` untuk seluruh 71 tabel dan checksum sampel tabel kritis (`users`, `master_siswa`, `cbt_soal`, `cbt_siswa`, `cbt_rekap_siswa`).
2. **Isolasi Pengembangan:**
   - Aplikasi CI3 (`C:\laragon\www\cbt`) tetap utuh dan berjalan berdampingan (port terpisah) sampai seluruh Fase 5 & Fase 6 lulus dan pemilik aplikasi menyetujui cutover.
3. **Rollback Plan Cutover:**
   - Karena aplikasi Rust mempertahankan skema 71 tabel MySQL lama secara non-destruktif, rollback instan cukup mengalihkan upstream Nginx dari port Rust kembali ke PHP-FPM/Apache CI3 tanpa kehilangan data ujian.
