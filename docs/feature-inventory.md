# Feature Inventory — Garuda CBT (CodeIgniter 3)

Klasifikasi status fitur lengkap untuk seluruh 56 controller, 39 model, dan 161+ view pada `C:\laragon\www\cbt`.

**Legenda Status:**
- `WORKING`: Terimplementasi lengkap di controller, model, dan view, serta konsisten secara kode.
- `PARTIAL`: Fitur utama berjalan, tetapi sebagian sub-fitur/endpoint rusak, belum lengkap, atau memiliki celah keamanan/bug.
- `UI_ONLY`: Hanya tampilan/demo/stub tanpa proses bisnis produksi.
- `BROKEN`: Tidak dapat berjalan karena view/method/tabel/konfigurasi hilang atau error fatal.
- `MISSING`: Direferensikan dari menu/view/JS tetapi tidak diimplementasikan.
- `NEEDS_REVIEW`: Ada konflik antara menu, hak akses, atau kebijakan keamanan yang membutuhkan keputusan pemilik aplikasi.

---

## 1. Autentikasi, Sesi, & Manajemen Pengguna

| Modul | Fitur | Controller / Model / View | Status | Bukti & Catatan |
|---|---|---|---|---|
| **Auth** | Login multi-role (Admin, Guru, Siswa) + throttle 3x gagal (5 menit) | `Auth::index`, `Auth::login`, `Auth_model::login/cekErrorLogin`, `views/auth/new_login.php` | **WORKING** | Cek `users.active=1` & `buku_induk.status=1` (khusus siswa), verifikasi `password_verify` (bcrypt), simpan session & `log` tipe 1. |
| **Auth** | Logout | `Auth::logout`, `Log_model::saveLog` | **WORKING** | Catat log tipe 2, `sess_destroy()`, redirect `auth`. |
| **Auth** | Registrasi publik | `Auth::register`, `views/register.php` *(missing)* | **BROKEN** | View `register.php` tidak ada; POST tanpa guard autentikasi memungkinkan pembuatan akun Admin sembarangan. |
| **Auth** | Reset password mandiri | `Reset_password::index/reset`, `views/users/forgot_password.php` | **PARTIAL** | Berfungsi mengganti hash bcrypt + plaintext `master_guru`/`master_siswa`, tetapi **CRITICAL VULN** (tidak ada autentikasi, OTP, atau sandi lama). |
| **Auth** | Ubah password lewat `Auth_model::change_password` | `Auth_model.php:423-431` | **BROKEN** | Bug: `$check = ...->result()` (array) lalu akses `$check->password`. |
| **User Admin** | CRUD Admin, edit profil, upload/hapus foto, ubah status/level/password | `Useradmin` (9 method), `Users_model`, `views/users/admin/{data,edit}.php` | **WORKING** | Server-side DataTables; proteksi `is_admin()`. |
| **User Guru** | Daftar akun guru, aktivasi/nonaktivasi tunggal & massal, sinkron `id_user`, edit login, reset login | `Userguru` (8 method), `Users_model`, `Auth_model::aktifkanGuru/aktifkanAllGuru`, `views/users/guru/{data,edit}.php` | **WORKING** | Sinkronisasi akun `master_guru` ↔ `users` + `users_groups (group_id=2)`. |
| **User Siswa** | Daftar akun siswa (paginated), aktivasi/nonaktivasi tunggal & massal chunked, ubah password, reset login, hapus user | `Usersiswa` (9 method), `Users_model`, `Auth_model::aktifkanSiswa/aktifkanAllSiswa`, `views/users/siswa/data.php` | **WORKING** | Batch update 100–200 baris per chunk untuk performa ribuan siswa. |

---

## 2. Dashboard & Pengumuman & Log

| Modul | Fitur | Controller / Model / View | Status | Bukti & Catatan |
|---|---|---|---|---|
| **Dashboard** | Dashboard Admin (KPI Sekolah, KPI CBT, Token live, Jadwal Hari Ini, Log 2 kolom, Pengumuman Ticker) | `Dashboard::index`, `get_status_siswa`, `checkTokenJadwal`, `getLog`, `getLogSiswa`, `views/dashboard.php` | **WORKING** | Menjalankan `Auto_migrate` otomatis setiap Admin buka dashboard. |
| **Dashboard** | Dashboard Guru (KPI, Token, Jadwal Hari Ini, Log Guru & Siswa, Pengumuman) | `Dashboard::index`, `views/members/guru/dashboard.php` | **WORKING** | — |
| **Dashboard** | Dashboard Siswa (Info siswa + mapel pilihan + ruang/sesi/no peserta, Jadwal Hari Ini, Jadwal Sebelumnya, Tata Tertib, Ticker) | `Dashboard::index`, `Cbtsiswa::get_cbt_siswa`, `views/members/siswa/dashboard.php` | **WORKING** | Memuat jadwal ujian via AJAX `cbtsiswa/get_cbt_siswa`. |
| **Dashboard** | Demo Tabel Responsif | `Dashboard::tabel_responsif`, `views/components/responsive_table_demo.php` | **UI_ONLY** | Halaman demo komponen UI. |
| **Pengumuman** | CRUD Pengumuman (target semua/guru/siswa/kelas), Komentar & Balasan berjenjang, Running Text | `Pengumuman` (14 method), `Post_model`, `views/pengumuman/data.php` | **PARTIAL** | Fitur berjalan, namun rentan **Stored XSS** (teks tanpa sanitasi) dan **SQLi** pada `Post_model::getPostForUser`. |
| **Log Aktivitas** | Melihat & menghapus log aktivitas (terpilih / semua) | `Datalogs::index`, `Dashboard::getLog/hapusLog`, `Log_model`, `views/master/logs/data.php` | **WORKING** | Tabel `log` memiliki 103 baris pada dump (auto_increment 43.824). |

---

## 3. Master Data Sekolah

| Modul | Fitur | Controller / Model / View | Status | Bukti & Catatan |
|---|---|---|---|---|
| **Tahun Pelajaran** | CRUD TP, aktifkan TP independen, aktifkan Semester Ganjil/Genap, input hari efektif, hapus TP | `Datatahun` (8 method), `Master_model`, `views/master/tahun/data.php` | **WORKING** | 2 panel berdampingan (TP & Semester). |
| **Mata Pelajaran** | CRUD Kelompok Utama & Sub Kelompok, CRUD Mapel (kode, kelompok, urutan rapor, mapel agama, status aktif), hapus massal, import Excel/Word | `Datamapel` (12 method), `Master_model`, `views/master/mapel/{data,import}.php` | **WORKING** | `datamapel/edit` di JS tidak terpakai (edit memakai `update`). |
| **Jurusan** | CRUD Jurusan + mapel peminatan + hapus massal | `Datajurusan` (`index,add,data,save,update,delete,hapusById`), `Master_model`, `views/master/jurusan/data.php` | **WORKING** | Modal tambah/edit langsung di halaman `data.php`. |
| **Jurusan (Import/Edit terpisah)** | Halaman terpisah `datajurusan/import` & `datajurusan/edit` | `Datajurusan::import/edit/preview/previewWord/do_import` | **BROKEN** | View `views/master/jurusan/import.php` dan `edit.php` **tidak ada**. |
| **Kelas / Rombel** | CRUD Kelas, detail kelas, tambah sekaligus (`bulk_create`), Atur Kelas Semester (`manage`, salin SMT I→II beserta siswa & struktur), Kenaikan Kelas 3 mode (`Persiswa`, `Perkelas`, `Semua Kelas`) | `Datakelas` (18 method), `Kelas_model`, `Master_model`, `views/master/kelas/{data,add,detail,persemester,naikkelas}.php` | **WORKING** | Mendukung dual-listbox anggota kelas & ketua kelas. |
| **Siswa** | Daftar siswa (paginated/filter kelas/cari), tambah satuan, edit profil lengkap (48 kolom `master_siswa` + 44 kolom `buku_induk`), foto, mapel pilihan, import Excel, update massal Excel, edit login, update NIS by NISN, hapus cascade | `Datasiswa` (15 method + `uploadFile`/`deleteFile`), `Master_model`, `views/master/siswa/{data,add,edit,update}.php` | **WORKING** | Menyinkronkan `master_siswa`, `buku_induk`, `kelas_siswa`, dan `users`. |
| **Ekstrakurikuler** | CRUD Ekstrakurikuler (flag `mapel_agama`, `mapel_gabungan`), atur ekstra per kelas, anggota ekstra | `Dataekstra` (`index,create,read,update,delete,save,detail,getSiswa,ekstrakelas`), `views/master/ekstra/{data,detail}.php` | **WORKING** | Catatan: ada duplikat deklarasi/komentar `ekstrakelas` di `Dataekstra.php`. |
| **Ekstrakurikuler (Import)** | Import Ekstrakurikuler | `Dataekstra::import` | **BROKEN** | View `views/master/ekstra/import.php` **tidak ada**. |
| **Alumni / Kelulusan** | Daftar alumni (filter tahun lulus/kelas akhir), generate kelulusan kelas akhir, edit status kelulusan, batalkan kelulusan, hapus | `Dataalumni` (`index,generatealumni,batalkan,editKelulusan,edit,delete`), `views/master/alumni/{data,edit}.php` | **PARTIAL** | Fungsi inti kelulusan bekerja; namun `views/master/alumni/add.php` (memanggil `create`/`do_import`) dan upload/hapus foto di `edit.php` (`uploadfile`/`deletefoto`) **BROKEN** karena method tidak ada. |
| **Guru** | CRUD Guru (34 kolom), atur jabatan (`jabatan_guru`: mapel_kelas, ekstra_kelas, wali kelas), import Excel, update massal Excel, profil guru mandiri, upload foto & dokumen | `Dataguru` (19 method), `Guru` (2 method + upload/delete), `views/master/guru/*`, `views/members/guru/profile.php` | **WORKING** | — |

---

## 4. Modul CBT (Inti Ujian Berbasis Komputer)

| Modul | Fitur | Controller / Model / View | Status | Bukti & Catatan |
|---|---|---|---|---|
| **Jenis Ujian** | CRUD Jenis Ujian (`cbt_jenis`) | `Cbtjenis` (6 method), `Cbt_model`, `views/cbt/jenis/data.php` | **WORKING** | 5 baris data aktif pada dump. |
| **Sesi Ujian** | CRUD Sesi (`cbt_sesi`: kode, nama, waktu mulai/akhir, istirahat, aktif) | `Cbtsesi` (7 method), `Cbt_model`, `views/cbt/sesi/{data,edit}.php` | **WORKING** | Waktu sesi divalidasi saat siswa masuk ujian (`validasi_jadwal`). |
| **Ruang Ujian** | CRUD Ruang (`cbt_ruang`: kode, nama) | `Cbtruang` (5 method), `Cbt_model`, `views/cbt/ruang/data.php` | **WORKING** | 15 ruang aktif pada dump. |
| **Nomor Peserta** | Generate otomatis, simpan, dan reset nomor peserta (`cbt_nomor_peserta`) per kelas/TP/SMT | `Cbtnomorpeserta` (4 method), `Cbt_model`, `views/cbt/nomorpeserta/data.php` | **WORKING** | 524 nomor peserta pada dump. |
| **Atur Ruang & Sesi** | Plotting ruang & sesi secara per kelas (gabung kelas) dan per siswa (`cbt_sesi_siswa`) | `Cbtsesisiswa` (8 method), `Cbt_model`, `views/cbt/sesisiswa/data.php` | **WORKING** | 560 plotting peserta pada dump. |
| **Bank Soal** | CRUD Bank Soal (`cbt_bank_soal`: 5 tipe soal, jumlah tampil, bobot, opsi A-E, kelas target, soal agama, status selesai), salin bank soal, hapus tunggal/massal, filter TP/SMT/Guru/Mapel/Level | `Cbtbanksoal` (26+ method), `Cbt_model`, `views/cbt/banksoal/{data,add,detail,soal,import}.php` | **WORKING** | 110 bank soal & 2.668 butir soal pada dump; 1.255 file media di `uploads/bank_soal/`. |
| **Editor & Import Soal** | Editor 5 tipe soal (PG, PG Kompleks, Menjodohkan/LinkerList, Isian Singkat, Esai) + KaTeX + media audio/video + import Word (`.docx` via Mammoth.js client-side) & upload gambar soal + pilih soal tampil (`saveSelected`) + reset nomor | `Cbtbanksoal::buatsoal/saveSoal/hapusSoal/uploadSoal/uploadSoalImage/saveSelected/resetNumber`, `assets/app/js/cbt/banksoal/{soal,import}.js` | **PARTIAL** | Berfungsi di produksi; referensi `previewword` di `import.js` sudah usang/tidak ada di controller. |
| **Jadwal Ujian** | CRUD Jadwal (`cbt_jadwal`), validasi kelengkapan jumlah soal tampil per jenis, aktif/nonaktif, acak soal/opsi, tampil hasil, wajib token, reset login, anti-cheat pelanggaran, durasi & jarak minimal selesai, hapus tunggal/massal (wajib rekap dulu jika terpakai) | `Cbtjadwal` (8 method), `Cbt_model`, `views/cbt/jadwal/{data,add}.php` | **PARTIAL** | Fungsi inti **WORKING** (105 jadwal pada dump). Method `get_all_norekap()` **BROKEN** karena query tabel lama yang sudah dihapus. |
| **Alokasi Waktu** | Pengaturan jam-ke & jarak pengerjaan per tanggal/level/jadwal | `Cbtalokasi` (5 method), `views/cbt/alokasi/{data,data_detail}.php` | **WORKING** | — |
| **Pengawas** | Penugasan multi-guru pengawas (`cbt_pengawas`, `id_guru` dipisah koma) per jadwal/ruang/sesi/jam-ke | `Cbtpengawas` (4 method), `Cbt_model`, `views/cbt/pengawas/data.php` | **WORKING** | 415 penugasan pengawas pada dump. |
| **Token Ujian** | Token 6 huruf kapital, mode manual & auto-rotate per `jarak` menit (`cbt_token`) | `Cbttoken` (3 method), `MY_Controller::getValidToken/createNewToken`, `views/cbt/token/data.php`, `members/guru/cbt/token/data.php` | **WORKING** | Menggunakan `mt_rand` (di Rust wajib CSPRNG `rand::rngs::OsRng`). |
| **Cetak Administrasi** | Cetak Kartu Peserta, Daftar Hadir, Berita Acara, Daftar Peserta Ujian, Jadwal Pengawas + Pengaturan Kop Kartu/Absen/Berita Acara + Upload Logo/TTD | `Cbtcetak` (15 method + `uploadFile`/`deleteFile`), `views/cbt/cetak/*.php` | **WORKING** | Simpan kop ke `cbt_kop_kartu`, `cbt_kop_absensi`, `cbt_kop_berita`. |
| **Aktivasi Peserta** | Aktifkan/nonaktifkan akun login siswa per ruang & sesi secara massal | `Cbtactivate` (5 method), `views/cbt/aktivasi/data.php` | **WORKING** | Bug kecil teks respons baris 188 selalu menulis "dinonaktifkan" meski aksinya "aktifkan". |
| **Pelaksanaan Ujian (Siswa)** | Daftar jadwal (hari ini & sebelumnya), Konfirmasi + cek token + cek device/IP, Inisialisasi antrean soal & acak soal/opsi, Load soal per nomor, Simpan jawaban 5 tipe, Media playback counter, Timer & batas waktu selesai (`jarak`), Selesai ujian, Anti-cheat alarm/pelanggaran | `Cbtsiswa` (17 method), `views/members/siswa/cbt/{data_jadwal,konfirmasi,ujian,nilai}.php` | **PARTIAL (CRITICAL SECURITY BUGS)** | Berjalan secara fungsional (7.787 attempt di `cbt_siswa`, 15.403 log di `log_ujian`), tetapi: (1) **bocor kunci jawaban** di `validasi_jadwal` & `loadNomorSoal`, (2) **IDOR `id_siswa`**, (3) bug IP check `$curr_address = $support_info['status']`, (4) validasi timer dikomentari di `loadNomorSoal` & tidak ada di `saveJawaban`, (5) `Cbtsiswa::index()` kosong. |
| **Status Siswa & Pengawasan** | Monitoring status peserta per tanggal/ruang/sesi/kelas, tampilan khusus Pengawas, Aksi massal: Reset Izin, Reset Waktu (dari 0 / lanjut sisa), Selesai Paksa, Ulangi Ujian (hapus `log_ujian`, `cbt_siswa`, `cbt_rekap_siswa`) | `Cbtstatus` (`index,getTglJadwalUjian,pengawas,get_status_ruang,getStatusSiswa,applyAction,resetTimer`), `views/cbt/status/data_status.php`, `views/members/guru/cbt/status/{data,pengawas}.php` | **PARTIAL** | Endpoint baru bekerja baik. Method lama `getSiswaKelas` & `getSiswaRuang` (dan view lama `cbt/status/data.php`) merujuk tabel lama `cbt_durasi_siswa` & endpoint `siswa/applyaction` yang tidak ada. |
| **Monitoring Anti-Cheat** | Sakelar global Anti-Cheat (`setting.anti_cheat_active`) & dashboard live pelanggaran ringan/sedang/berat seluruh peserta | `Cbtstatus::monitoring/toggle_anticheat/get_anticheat_global`, `views/cbt/status/monitoring.php` | **WORKING** | Admin-only; disinkronkan oleh browser siswa tiap 10 detik. |
| **Hasil Ujian & Koreksi** | Kalkulasi skor otomatis 5 jenis soal (`MY_Controller::olah_nilai` + `proses_helper.php`), koreksi manual per soal (`simpanKoreksi`), input nilai manual per tipe (`simpanNilaiInput`), tandai sudah dikoreksi (`tandaiKoreksi`, `mark_all`), pengurangan nilai akibat pelanggaran (`save_pengurangan`), konversi nilai (`ya/yb/xa/xb`), ekspor Excel | `Cbtnilai` (5 method) + `MY_Controller` (`simpanKoreksi`, `tandaiKoreksi`, `mark_all`, `simpanNilaiInput`), `views/cbt/nilai/{data_nilai,koreksi,input_nilai}.php` | **WORKING** | View lama `cbt/nilai/data.php` & `detail.php` sudah tidak dipakai. Filter mapel pilihan & agama siswa sudah terintegrasi. |
| **Rekap Nilai CBT** | Snapshot jadwal, bank soal, soal, & seluruh jawaban/nilai siswa ke `cbt_rekap_jadwal` + `cbt_rekap_siswa`, koreksi di data rekap, hapus duplikat/rekap, ekspor per jadwal & ekspor massal semua jadwal | `Cbtrekap` (17 method), `Rekap_jadwal_model`, `Rekap_siswa_model`, `views/cbt/rekap/{rekap,ekspor_rekap,ekspor_all}.php` | **WORKING** | 2.926 baris di `cbt_rekap_siswa` (~82 MB). View lama `cbt/rekap/olah.php` tidak dipakai. |
| **Analisis Butir Soal** | Analisis tingkat kesulitan ($P$), daya pembeda ($D$, 27% atas/bawah), validitas biserial ($r$), analisis distraktor (IKD), reliabilitas Alpha Cronbach & KR-20 | `Cbtanalisis::analisis`, `MY_Controller::analyzeData`, `analisis_helper.php`, `views/cbt/analisis/data_analisis.php` | **PARTIAL** | Hanya menganalisis soal PG dari jadwal yang **sudah direkap**; `Cbtanalisis::index` redirect ke `cbtrekap`. |

---

## 5. Modul Wali Kelas, E-Learning, & Rapor (Tersedia di Codebase)

| Modul | Fitur | Controller / Model / View | Status | Bukti & Catatan |
|---|---|---|---|---|
| **Wali Kelas** | Kelola siswa perwalian, Struktur Organisasi Kelas (18 jabatan), Catatan Wali Kelas (per kelas & per siswa) | `Walisiswa` (6 method), `Walistruktur` (2 method), `Walicatatan` (6 method), `views/members/guru/wali/*` | **WORKING** | Tampil di sidebar Guru khusus `id_jabatan == '4'`. |
| **Catatan Mapel** | Catatan guru mapel untuk kelas & per siswa | `Kelascatatan` (6 method), `views/members/guru/kelas/catatan/*` | **WORKING** | Tidak ada di sidebar guru saat ini, tetapi controller & view lengkap. |
| **E-Learning (Admin/Guru)** | Jadwal KBM & Mapel, Materi & Tugas (umum/agama/ekstra gabungan), Perpustakaan Digital, Penilaian Materi/Tugas, Kehadiran Harian & Bulanan, Rekap Nilai Semester | `Elearning` (38 method + upload/delete), `Elearning_model`, `views/elearning/*` | **WORKING** | Tersembunyi saat Mode CBT (`cbt: '0'`). Data tabel E-Learning di dump saat ini 0 baris. |
| **E-Learning & Profil (Siswa)** | Profil siswa, jadwal KBM, buka materi/tugas & unggah jawaban, absensi, nilai e-learning, arsip materi, perpustakaan, catatan | `Kbm` (23 method + upload/delete), `Siswa` (12 method), `views/members/siswa/*` | **PARTIAL** | Mayoritas bekerja; `arsip.php` memanggil `kbm/buka` (seharusnya `bukaMateri`/`bukaTugas`). `Siswa::getPost` rentan SQLi. |
| **Rapor & Buku Rapor & Buku Induk** | Setting Rapor, KKM, KI/KD, Nilai Harian/PTS/PAS/Ekstra (+ import Excel), Sikap Spiritual/Sosial, Prestasi, Catatan Wali, Fisik, Kenaikan Kelas, Cetak PTS & Rapor Akhir, Legger, DKN, Arsip & Backup/Restore Rapor, Buku Induk | `Rapor` (52 method), `Bukurapor` (7 method), `Bukuinduk` (1 method), `Rapor_model` (78 method), `views/members/guru/rapor/*`, `views/rapor/*`, `views/setting/{rapor,datarapor,induk}.php` | **PARTIAL** | Tersembunyi saat Mode CBT. 3 endpoint view rusak (`downloadtemplateharian`, `uploadsosial`, `uploadspiritual`), link sidebar `setting/rapor` rusak, dan `Bukurapor` rentan SQLi (`tp`/`smt`). |

---

## 6. Pengaturan, Database Manager, & Utilitas Sistem

| Modul | Fitur | Controller / Model / View | Status | Bukti & Catatan |
|---|---|---|---|---|
| **Profile Sekolah** | Edit identitas sekolah, jenjang, kepsek, NIP, upload logo kiri/kanan/TTD/background | `Sekolah` (3 method + upload/delete), `Settings` (4 method), `Settings_model`, `views/setting/data.php` | **WORKING** | `Sekolah.php` & `Settings.php` duplikat; `Settings::sync_database` sinkronisasi skema tambahan. |
| **Database Backup** | Backup DB `.sql`, backup media `uploads/` `.zip`, daftar & hapus backup | `Dbmanager` (7 method), `views/setting/db.php` | **WORKING** | Perlu sanitasi `basename()` pada `hapusBackup` di Rust. |
| **Database Cleaner** | Lihat ukuran tiap tabel & kosongkan tabel tertentu (auto-backup sebelum truncate) | `Dbclear` (3 method), `views/setting/manage.php` | **WORKING** | Wajib proteksi konfirmasi ganda + audit log ketat di Rust. |
| **Image Converter** | Ekstrak gambar base64 inline dalam `cbt_soal` / `kelas_materi` menjadi file fisik di `uploads/` | `Dbconvert` (2 method), `views/setting/converter.php` | **WORKING** | Penting untuk mencegah payload soal membengkak. |
| **Installer / Updater / Migrasi** | Instalasi awal, cek/update DB, migrasi v1→v2, migrasi `serialize`→JSON, compare DB | `Init`, `Install`, `Update`, `Migrate`, `Migrate_data`, `Compare`, `Welcome` | **NEEDS_REVIEW** | `Install`, `Update`, `Migrate` memiliki celah keamanan kritis; `Compare` BROKEN; `Welcome` UI_ONLY. Di Rust, migrasi skema & installer harus dipisah ke CLI/setup terkunci. |
