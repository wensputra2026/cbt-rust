# Panduan Deployment Produksi, Backup, Cutover, dan Rollback — CBT Rust

Dokumen ini merangkum prosedur operasional produksi **100% Rust** (`cbt_server` + Leptos WASM `dist/`) tanpa ketergantungan PHP/CodeIgniter, sambil menjaga aplikasi lama (`C:\laragon\www\cbt`) tetap utuh sampai pemilik aplikasi menyetujui cutover penuh.

---

## 1. Prasyarat Pra-Cutover (Wajib Terpenuhi)

1. **Paritas fitur disetujui** — seluruh modul pada `docs/parity-test-report.md` telah ditinjau.
2. **Backup lengkap terverifikasi** — jalankan `deploy/backup-and-verify.ps1` sebelum cutover:
   ```powershell
   powershell -ExecutionPolicy Bypass -File C:\laragon\www\cbt-rust\deploy\backup-and-verify.ps1
   ```
   Verifikasi file hasil backup:
   - `cbt_YYYYMMDD_HHMMSS.sql` (lengkap dengan `CREATE TABLE` dan `INSERT`)
   - `table_row_counts.txt` (71 tabel tercatat)
   - `rust_uploads_*.zip` & `legacy_uploads_*.zip`
   - `cbt-rust.env.bak`
   - `SHA256SUMS.txt`
3. **Uji restore backup** pada database staging terpisah (JANGAN pernah uji restore ke database produksi `cbt`!):
   ```powershell
   mysql -u root -e "CREATE DATABASE IF NOT EXISTS cbt_restore_verify CHARACTER SET utf8mb4;"
   mysql -u root cbt_restore_verify < C:\laragon\www\cbt-rust\backups\backup_YYYYMMDD_HHMMSS\cbt_YYYYMMDD_HHMMSS.sql
   mysql -u root -e "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema='cbt_restore_verify';"
   ```
4. **Konfigurasi produksi `.env`**:
   - Ganti `SESSION_SECRET` dengan 64 karakter acak kriptografis.
   - Set `COOKIE_SECURE=true` apabila sudah berada di belakang Nginx HTTPS.
   - Pastikan `DATABASE_URL=mysql://root:@127.0.0.1:3306/cbt` dan `REDIS_URL=redis://127.0.0.1:6379`.
   - Sesuaikan `DB_MAX_CONNECTIONS=64` (atau `100` bila `max_connections` MySQL >= 200 untuk beban 1000–2000 peserta bersamaan).

---

## 2. Build Release & Layanan Otomatis

1. **Build Frontend WASM + Backend Release**:
   ```powershell
   cd C:\laragon\www\cbt-rust\crates\web
   trunk build --release --dist C:\laragon\www\cbt-rust\dist
   cd C:\laragon\www\cbt-rust
   cargo build --release -p cbt_server
   ```
2. **Daftarkan Auto-Start Windows (Scheduled Task)**:
   ```powershell
   powershell -ExecutionPolicy Bypass -File C:\laragon\www\cbt-rust\deploy\install-windows-service.ps1
   Start-ScheduledTask -TaskName CBTRustServer
   ```
3. **Verifikasi Health Check**:
   ```powershell
   Invoke-RestMethod http://127.0.0.1:8090/api/v1/health
   ```
   Pastikan `database: "up"`, `tables: 71`, `redis: "up"`.
4. **Reverse Proxy HTTPS dengan Nginx**:
   - Gunakan template `deploy/nginx-cbt-rust.conf`, sesuaikan `server_name`, `ssl_certificate`, dan `ssl_certificate_key`.
   - Jalankan `nginx -t` lalu `nginx -s reload`.

---

## 3. Strategi Cutover Zero-Downtime

1. Jalankan backup penuh (`backup-and-verify.ps1`).
2. Pastikan CBT Rust (`http://127.0.0.1:8090`) telah berjalan sehat (`health = ok`), MySQL `3306` aktif, dan Redis `6379` aktif.
3. Arahkan virtual host / port Nginx publik ke upstream `127.0.0.1:8090` (aplikasi CI3 lama tetap dipertahankan pada folder `C:\laragon\www\cbt` dan tidak dihapus).
4. Uji login 3 peran (Admin, Guru, Siswa), verifikasi favicon/logo, dan uji 1 jadwal simulasi.
5. Pantau `GET /api/v1/health`, log `cbt_server`, koneksi MySQL (`SHOW PROCESSLIST`), dan penggunaan memori Redis.

---

## 4. Rencana Rollback Cepat (< 2 Menit)

Karena CBT Rust mempertahankan **100% struktur skema database lama `cbt` secara non-destruktif** (tanpa menghapus tabel/kolom):

1. **Rollback Routing**: Arahkan kembali virtual host Nginx / Apache ke document root aplikasi CI3 lama (`C:\laragon\www\cbt`).
2. **Hentikan sementara layanan Rust** (opsional):
   ```powershell
   Stop-ScheduledTask -TaskName CBTRustServer
   ```
3. **Sinkronisasi Upload Baru (bila ada)**: Salin file gambar baru dari `C:\laragon\www\cbt-rust\uploads\` ke `C:\laragon\www\cbt\uploads\` hanya jika diperlukan setelah rollback.
4. **Data Ujian Tetap Utuh**: Seluruh jawaban, durasi, dan nilai yang tercatat selama CBT Rust aktif sudah tersimpan dalam format kompatibel pada tabel `cbt_siswa`, `cbt_soal_siswa`, dan `cbt_durasi_siswa`.
5. **Apabila dibutuhkan restore penuh DB**: hanya lakukan atas persetujuan eksplisit pemilik aplikasi menggunakan arsip SQL terverifikasi SHA-256 dari `backups/`.
