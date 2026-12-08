# CBT Garuda — Sistem Ujian Berbasis Komputer Berkinerja Tinggi

**CBT Garuda** adalah aplikasi *Computer Based Test* (CBT) modern khusus **Mode CBT** (fokus penuh pada manajemen data master sekolah, bank soal, jadwal, pelaksanaan ujian, pengawasan *anti-cheat*, koreksi, analisis butir soal, dan rekap nilai — tanpa modul E-Learning/Rapor).

Aplikasi ini dibangun dengan arsitektur *compiled native binary* berkinerja tinggi (`Axum` + `Tokio` + `SQLx` + `Moka RAM Cache` + `DashMap`), antarmuka SPA ringan tanpa ketergantungan CDN eksternal (*100% offline-ready*), font **Poppins lokal**, tabel data responsif ramah mobile (*5 prinsip desain mobile* + **pagination universal**), serta dirancang mampu melayani **2.000+ siswa ujian bersamaan** pada spesifikasi server sekolah yang hemat sumber daya.

---

## Fitur Utama (100% Mode CBT)

### 1. Master Data Sekolah
- **Tahun Pelajaran & Semester**: Tambah, edit, aktifkan tahun/semester, hapus.
- **Mata Pelajaran**: Kelompok mapel, KKM, aksi massal, ekspor Excel (`.xlsx`).
- **Jurusan / Peminatan**: CRUD lengkap + hapus massal.
- **Kelas / Rombel**: Tambah satuan & sekaligus (`+ Sekaligus`), editor anggota *dual-listbox*, Ketua Kelas, Struktur Organisasi Kelas (18 jabatan), serta Kenaikan Kelas / Kelola Rombel.
- **Siswa**: Profil siswa lengkap, filter kelas/pencarian, aksi massal (Lulus, Pindah, Keluar, Aktif, Nonaktif, Hapus), ekspor Excel (`.xlsx`).
- **Ekstrakurikuler**: CRUD + kelola anggota ekstrakurikuler.
- **Kelulusan / Alumni**: Luluskan kelas massal, kelola status alumni/pindah/keluar, batalkan kelulusan, ekspor Excel (`.xlsx`).
- **Guru / GTK**: Profil guru, pengaturan jabatan & penugasan mengajar multi-mapel/wali kelas/pembina ekskul, ekspor Excel (`.xlsx`).

### 2. Data Ujian
- **Jenis Ujian, Sesi Waktu & Ruang Ujian**: CRUD lengkap + hapus massal.
- **Nomor Peserta**: Generator otomatis format resmi, edit satuan, reset, ekspor Excel (`.xlsx`).
- **Atur Ruang & Sesi Siswa**: Penempatan massal per kelas maupun satuan per siswa + reset.
- **Bank Soal & Editor Soal**:
  - Mendukung Pilihan Ganda, Pilihan Ganda Kompleks, Menjodohkan, Isian Singkat, dan Esai.
  - **Impor Soal Word (`.docx`)** termasuk rumus/simbol kimia & matematika + **Template Word siap unduh**.
  - Salin/duplikat bank soal & ekspor Excel (`.xlsx`).
- **Jadwal Ujian**: Pengaturan durasi, acak soal/opsi, batas pelanggaran *anti-cheat*, tampilkan nilai, status terjadwal/berlangsung/selesai.
- **Alokasi Waktu & Pengawas Ruang**: Penjadwalan jam ke-N dan penugasan pengawas ruang manual maupun otomatis dari guru pengampu.
- **Token Ujian**: Generator token instan (`GENERATE NEW TOKEN`), mode rotasi otomatis dengan *countdown* live (`HH : MM : SS`), dan sinkronisasi otomatis ke seluruh jadwal aktif.

### 3. Pelaksanaan & Hasil Ujian
- **Pusat Cetak A4 (6 Tab Resmi)**:
  1. Kartu Peserta Ujian
  2. Daftar Hadir / Absensi (kolom tanda tangan zig-zag)
  3. Berita Acara Pelaksanaan Ujian
  4. Daftar Peserta per Ruang & Sesi
  5. Jadwal Pengawas Ruang
  6. Pengaturan Kop Surat & Judul Ujian
- **Aktivasi Peserta**: Aktivasi massal per kelas/semua siswa + manajemen peserta aktif pada jadwal.
- **Status & Pengawasan Siswa**: Pantau status real-time (*Belum Mulai, Mengerjakan, Selesai, Diblokir*), aksi satuan & massal (*Buka Blokir, Paksa Selesai, Reset Ulang*).
- **Monitoring Anti-Cheat Live**: Jejak pelanggaran pindah tab / keluar *fullscreen* real-time + tombol langsung buka blokir / reset pelanggaran.
- **Hasil Ujian & Koreksi**: Ringkasan nilai (rata-rata, tertinggi, terendah), input nilai esai langsung, lembar jawaban detail per siswa + koreksi skor esai per butir, dan ekspor Excel (`.xlsx`).
- **Analisis Butir Soal**: Statistik jumlah dijawab, benar, salah, persentase benar, tingkat kesukaran (*Mudah / Sedang / Sukar*), dan ekspor Excel (`.xlsx`).
- **Rekap Nilai Gabungan**: Rekap rata-rata seluruh ujian per siswa/kelas + ekspor Excel (`.xlsx`).

### 4. Mesin Ujian Siswa (Siap 2.000+ Simultan)
- **Moka RAM Cache** untuk paket soal (nol beban `SELECT` berulang ke MySQL saat ribuan siswa membuka soal bersamaan).
- **Autosave Batch Worker** (`mpsc` channel) menyimpan jawaban secara *non-blocking* (< 2 ms respons HTTP).
- **Anti-Cheat Terintegrasi**: Deteksi pindah tab, keluar *fullscreen*, dan kunci otomatis bila melebihi batas pelanggaran.

### 5. Integrasi, Manajemen & Keamanan
- **Sinkronisasi Data Center & SSO GTK**: Tarik data Profil & Logo Sekolah, Semester/Mapel/Kelas, Guru + Mapel Ampu, Siswa Aktif, serta akun **SSO GTK** (`GET /api/v1/sso/gtk`) dengan dukungan hash kata sandi `bcrypt`.
- **Manajemen Pengguna & Database**: Administrator, Proktor, Guru, Siswa, Pengumuman, Log Aktivitas, Backup SQL, Bersihkan Cache, Pembersihan Data, dan Konversi DB.
- **UI Modern & Mobile-First**:
  - 100% *offline* (tanpa CDN), navigasi SPA cepat, *searchable select* otomatis pada dropdown data besar, *footer fixed*, notifikasi toast tunggal anti-dobel.
  - Tabel data responsif (*sticky identity column* di desktop, otomatis menjadi kartu *accordion* 0px *horizontal scroll* di HP dengan target sentuh ≥ 44px) + **Pagination universal** (`10 / 25 / 50 / 100 / Semua`).

---

## Spesifikasi Teknis & Rekomendasi Server

| Komponen | Spesifikasi Minimum (≤ 300 Siswa) | Spesifikasi Rekomendasi (500 – 2.000+ Siswa Simultan) |
|---|---|---|
| **CPU** | 2 vCPU (x86_64) | 4 – 8 vCPU (x86_64) |
| **RAM** | 2 GB | 4 – 8 GB |
| **Penyimpanan** | 10 GB SSD | 20 – 40 GB NVMe / SSD |
| **Database** | MySQL 8.0+ / MariaDB 10.6+ | MySQL 8.0+ / MariaDB 10.11+ (`max_connections >= 250`) |
| **Sistem Operasi** | Windows 10/11 / Server / Ubuntu 22.04+ | Ubuntu 22.04 / 24.04 LTS / Debian 12 / Windows Server |
| **Toolchain Build** | Rust 1.85+ (Edition 2024) | Rust stable terbaru (`rustup`) |
| **Jaringan LAN/WAN** | 100 Mbps | 1 Gbps (untuk ujian massal 1.000+ perangkat) |

> **Catatan Efisiensi**: Binary rilis CBT Garuda hanya membutuhkan sekitar **25–80 MB RAM** saat melayani ratusan hingga ribuan koneksi aktif karena seluruh aset HTML/CSS/JS/font sudah tertanam langsung di dalam binary (`rust-embed`).

---

## Panduan Instalasi Lengkap

### Prasyarat
1. **Git** terpasang.
2. **MySQL 8.0+** atau **MariaDB 10.6+** berjalan (bisa menggunakan Laragon/XAMPP di Windows atau `mysql-server`/`mariadb-server` di Linux).
3. **Rust Toolchain** (`cargo` & `rustc` versi 1.85+ / Edition 2024):
   - Windows: Unduh & jalankan `rustup-init.exe` dari [https://rustup.rs](https://rustup.rs) (pastikan *Visual Studio C++ Build Tools* terpasang).
   - Linux / Ubuntu / Debian:
     ```bash
     sudo apt update && sudo apt install -y build-essential pkg-config libssl-dev git
     curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
     source "$HOME/.cargo/env"
     ```

---

### Langkah 1: Clone Repository
```bash
git clone https://github.com/wensputra2026/cbt-rust.git
cd cbt-rust
```

### Langkah 2: Buat Database MySQL / MariaDB
Masuk ke MySQL/phpMyAdmin/HeidiSQL lalu buat database kosong (skema tabel & data awal akan dibuat otomatis saat aplikasi pertama kali dijalankan):
```sql
CREATE DATABASE cbt_garuda CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
```

### Langkah 3: Konfigurasi Berkas `.env`
Salin `.env.example` menjadi `.env`:
- **Windows (PowerShell)**:
  ```powershell
  Copy-Item .env.example .env
  ```
- **Linux**:
  ```bash
  cp .env.example .env
  ```

Edit `.env` sesuai konfigurasi database & port sekolah Anda:
```env
APP_HOST=0.0.0.0
APP_PORT=8086
DATABASE_URL=mysql://root:password_mysql_anda@127.0.0.1:3306/cbt_garuda
DB_MAX_CONNECTIONS=64
DB_MIN_CONNECTIONS=8
COOKIE_SECURE=false
RUST_LOG=cbt_garuda_rust=info
```
> Jika menggunakan HTTPS (melalui Nginx/Caddy/Cloudflare), ubah `COOKIE_SECURE=true`.

### Langkah 4: Kompilasi (Build Release)
- **Linux**:
  ```bash
  cargo build --release
  ```
  Binary hasil kompilasi berada di `target/release/cbt_garuda_rust`.

- **Windows (PowerShell)**:
  ```powershell
  cargo rustc --release -j 1 -- -C opt-level=2 -C codegen-units=16
  Copy-Item target\release\cbt_garuda_rust.exe cbt_garuda_rust.exe -Force
  ```

### Langkah 5: Jalankan Aplikasi
- **Windows**:
  ```powershell
  .\cbt_garuda_rust.exe
  ```
- **Linux**:
  ```bash
  ./target/release/cbt_garuda_rust
  ```

Saat pertama kali dijalankan, aplikasi otomatis:
1. Menjalankan seluruh migrasi skema tabel (`migrations/001_skema_awal.sql`).
2. Mengisi data awal default (tahun pelajaran, jenis ujian, sesi, ruang, dan akun bawaan).
3. Membuka layanan HTTP di `http://127.0.0.1:8086` (atau `http://IP-SERVER:8086`).

---

## Akun Bawaan Instalasi Baru

| Peran | Username | Kata Sandi Bawaan |
|---|---|---|
| **Administrator** | `admin` | `GarudaAdmin2026!` |
| **Proktor** | `proktor` | `GarudaProktor2026!` |
| **Guru (Contoh)** | `guru.matematika` | `GarudaGuru2026!` |
| **Siswa (Contoh)** | `siswa.001` | `GarudaSiswa2026!` |

> **Penting untuk Keamanan**: Segera ubah kata sandi `admin` dan `proktor` setelah login pertama melalui menu **Profil** atau **User Management**, lalu lengkapi identitas & logo sekolah di menu **Profile Sekolah**.

---

## Menjalankan di Server Produksi (Linux `systemd` + Nginx)

### 1. Service `systemd` (`/etc/systemd/system/cbt-garuda.service`)
```ini
[Unit]
Description=CBT Garuda Server
After=network.target mysql.service

[Service]
Type=simple
WorkingDirectory=/var/www/cbt-rust
ExecStart=/var/www/cbt-rust/target/release/cbt_garuda_rust
Restart=always
RestartSec=3
LimitNOFILE=65535

[Install]
WantedBy=multi-user.target
```
Aktifkan service:
```bash
sudo systemctl daemon-reload
sudo systemctl enable --now cbt-garuda
sudo systemctl status cbt-garuda
```

### 2. Reverse Proxy Nginx (Contoh Domain `cbt.sekolah.sch.id`)
```nginx
server {
    listen 80;
    server_name cbt.sekolah.sch.id;
    client_max_body_size 25M;

    location / {
        proxy_pass http://127.0.0.1:8086;
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```
Pasang SSL gratis dengan Certbot:
```bash
sudo certbot --nginx -d cbt.sekolah.sch.id
```
Lalu set `COOKIE_SECURE=true` di `.env` dan jalankan `sudo systemctl restart cbt-garuda`.

### 3. Tuning MySQL untuk 1.000 – 2.000+ Siswa Simultan
Tambahkan pada `/etc/mysql/mysql.conf.d/mysqld.cnf` (atau `my.ini` di Windows):
```ini
[mysqld]
max_connections = 300
innodb_buffer_pool_size = 1G
innodb_flush_log_at_trx_commit = 2
```

---

## Panduan Integrasi Sinkronisasi Server & SSO GTK (Opsional)

Jika sekolah Anda memiliki server pusat data (mis. API Data Center Sekolah yang kompatibel):
1. Buka menu **Sinkronisasi Server** (`/sinkronisasi`).
2. Masukkan **URL Server Data Center** dan **API Bearer Token** (pastikan token memiliki scope `sso:gtk` untuk penarikan akun SSO GTK).
3. Klik **Simpan Konfigurasi** lalu **Uji Koneksi API**.
4. Pilih **Tarik Semua Data Aktif** atau tarik parsial:
   - `1. Profil & Logo`
   - `2. Semester, Mapel, Kelas`
   - `3. Guru + Mapel Ampu`
   - `4. Siswa Aktif`
   - `5. Tarik Akun SSO GTK` (`/api/v1/sso/gtk`)
5. Setelah data resmi masuk, klik **Arsipkan Data Contoh Bawaan** bila ingin menonaktifkan akun contoh.

---

## Panduan Pembaruan (Update dari GitHub)

```bash
git pull origin main
cargo build --release
# Restart layanan (Linux):
sudo systemctl restart cbt-garuda
```

---

## Struktur Proyek

```text
cbt-rust/
├── migrations/
│   └── 001_skema_awal.sql        # Skema MySQL/MariaDB lengkap & idempoten
├── src/
│   ├── main.rs                   # Router Axum & bootstrap server
│   ├── config.rs                 # Loader konfigurasi .env
│   ├── db.rs                     # Pool koneksi, auto-migrasi & seed awal
│   ├── auth.rs                   # Autentikasi, sesi, CSRF, profil
│   ├── security.rs               # Hashing bcrypt, sanitasi HTML, utilitas aman
│   ├── state.rs                  # Moka RAM cache, DashMap live, autosave batch worker
│   ├── templates.rs              # MiniJinja + rust-embed aset statis
│   ├── excel.rs                  # Ekspor Excel (.xlsx) native
│   ├── docx_chem.rs              # Parser impor soal Word (.docx) + rumus kimia/matematika
│   ├── handlers_home.rs          # Dashboard, Pengumuman, Log, Profil Sekolah, User, DB
│   ├── handlers_master.rs        # Master Data utama
│   ├── handlers_master_ext.rs    # Master Data lanjutan (edit, jabatan, aksi massal)
│   ├── handlers_cbt_setup.rs     # Data Ujian utama (Jenis, Sesi, Ruang, Bank, Jadwal, Token)
│   ├── handlers_cbt_setup_ext.rs # Data Ujian lanjutan & rotasi token otomatis
│   ├── handlers_exam_ops.rs      # Mesin ujian siswa & 7 modul Pelaksanaan Ujian
│   └── handlers_sync.rs          # Sinkronisasi Data Center & SSO GTK
├── static/
│   ├── css/app.css               # Desain Emerald-Slate, Fixed Footer, Mobile Card & Pagination
│   ├── fonts/                    # Font Poppins lokal (100% offline)
│   └── js/
│       ├── app.js                # SPA HTMX, Toast, Modal, Searchable Select, Editor Kimia
│       └── responsive_table.js   # Tabel Responsif 5 Prinsip Mobile + Pagination Universal
├── templates/
│   ├── layouts/base.html         # Kerangka SPA & Sidebar Accordion Mode CBT
│   └── pages/                    # Seluruh halaman CBT Garuda
├── uploads/.gitkeep              # Direktori unggahan logo & gambar soal
├── .env.example                  # Contoh konfigurasi lingkungan
├── .gitignore                    # Aturan pengecualian Git
└── Cargo.toml                    # Dependensi Rust
```

---

## Lisensi

Proyek ini dibagikan secara terbuka untuk mendukung digitalisasi asesmen sekolah di Indonesia. Silakan *clone*, sesuaikan, dan gunakan untuk kebutuhan sekolah Anda.
