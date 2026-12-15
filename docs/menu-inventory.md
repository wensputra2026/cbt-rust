# Menu Inventory — Garuda CBT (CodeIgniter 3)

Inventaris lengkap seluruh menu, submenu, dan rute navigasi berdasarkan inspeksi langsung file template sidebar/navbar dan seluruh 56 controller pada `C:\laragon\www\cbt`.

> **Catatan Mode Tampilan:** Pada sidebar Admin (`_templates/dashboard/sidebar.php:139-145`), aplikasi memeriksa `localStorage.getItem('garudaCBT.login') === '1'` (`isCbtMode`). Item dengan flag `cbt: '0'` disembunyikan di UI saat Mode CBT aktif, namun controller dan route tetap aktif di server.

---

## 1. Menu Administrator (`application/views/_templates/dashboard/sidebar.php`)

| Seksi | Menu Utama | Submenu | Link / Route CI3 | Flag CBT | Controller Target | Status | Bukti & Catatan |
|---|---|---|---|---|---|---|---|
| **HOME** | Dashboard | — | `dashboard` | `1` | `Dashboard::index` | **WORKING** | `views/dashboard.php`; KPI sekolah, KPI CBT, token live, jadwal hari ini, log aktivitas 2 kolom. |
| **HOME** | Master Data | Tahun Pelajaran | `datatahun` | `1` | `Datatahun::index` | **WORKING** | `views/master/tahun/data.php`; CRUD TP, aktifkan TP/Semester, hari efektif. |
| **HOME** | Master Data | Mata Pelajaran | `datamapel` | `1` | `Datamapel::index` | **WORKING** | `views/master/mapel/data.php`, `import.php`; kelompok, sub-kelompok, CRUD, urutan rapor, import. (`datamapel/edit` dead ref di JS). |
| **HOME** | Master Data | Jurusan | `datajurusan` | `1` | `Datajurusan::index` | **PARTIAL** | CRUD modal & tabel bekerja (`views/master/jurusan/data.php`), namun `Datajurusan::import` & `edit` merujuk view `master/jurusan/import.php` & `edit.php` yang **hilang (MISSING)**. |
| **HOME** | Master Data | Kelas / Rombel | `datakelas` | `1` | `Datakelas::index` | **WORKING** | `views/master/kelas/{data,add,detail,persemester,naikkelas}.php`; tambah satuan, bulk create, atur kelas per semester (salin SMT I→II), kenaikan kelas 3 mode. |
| **HOME** | Master Data | Siswa | `datasiswa` | `1` | `Datasiswa::index` | **WORKING** | `views/master/siswa/{data,add,edit,update}.php`; pagination/DataTables, CRUD, foto, import Excel, update massal, edit login, mapel pilihan. |
| **HOME** | Master Data | Ekstrakurikuler | `dataekstra` | `1` | `Dataekstra::index` | **PARTIAL** | CRUD ekstra, flag agama/gabungan, & anggota (`views/master/ekstra/{data,detail}.php`) bekerja; `Dataekstra::import` merujuk view `master/ekstra/import.php` yang **hilang (MISSING)**. |
| **HOME** | Master Data | Kelulusan / Alumni | `dataalumni` | `1` | `Dataalumni::index` | **PARTIAL** | Generate alumni, edit kelulusan, batalkan lulus, hapus (`views/master/alumni/data.php`) bekerja; `alumni/add.php` & upload foto di `edit.php` memanggil method `create`/`do_import`/`uploadfile`/`deletefoto` yang **tidak ada (BROKEN)**. |
| **HOME** | Master Data | Guru | `dataguru` | `1` | `Dataguru::index` | **WORKING** | `views/master/guru/{data,add,edit,detail,editmapel,update}.php`; CRUD, jabatan & mapel/ekstra kelas, import Excel, update massal, foto/dokumen. |
| **HOME** | Data E-Learning | Jadwal Pelajaran | `elearning/jadwal` | `0` | `Elearning::jadwal` | **WORKING** | `views/elearning/jadwalkelas.php`; atur jam KBM, istirahat, upacara, libur, mapel/ekstra per hari, salin jadwal. |
| **HOME** | Data E-Learning | Materi | `elearning/materi` | `0` | `Elearning::materi` | **WORKING** | `views/elearning/{materi,materi_add}.php`; CRUD materi, penjadwalan, lampiran, salin/aktifkan. |
| **HOME** | Data E-Learning | Tugas | `elearning/tugas` | `0` | `Elearning::tugas` | **WORKING** | Menggunakan view & alur `materi` dengan `jenis=2`. |
| **HOME** | Data E-Learning | Perpustakaan Digital | `elearning/perpustakaan` | `0` | `Elearning::perpustakaan` | **WORKING** | `views/elearning/perpustakaan.php`; tambah/hapus tautan pustaka (menggunakan `MY_Controller::get_web_info` yang rentan SSRF). |
| **HOME** | Data Ujian | Jenis Ujian | `cbtjenis` | `1` | `Cbtjenis::index` | **WORKING** | `views/cbt/jenis/data.php`; CRUD jenis penilaian (PH, PTS, PAS, PAT, US). |
| **HOME** | Data Ujian | Sesi | `cbtsesi` | `1` | `Cbtsesi::index` | **WORKING** | `views/cbt/sesi/{data,edit}.php`; CRUD sesi ujian & rentang waktu mulai/akhir. |
| **HOME** | Data Ujian | Ruang | `cbtruang` | `1` | `Cbtruang::index` | **WORKING** | `views/cbt/ruang/data.php`; CRUD ruang ujian. |
| **HOME** | Data Ujian | Nomor Peserta | `cbtnomorpeserta` | `1` | `Cbtnomorpeserta::index` | **WORKING** | `views/cbt/nomorpeserta/data.php`; generate otomatis & reset nomor peserta per kelas/TP/SMT. |
| **HOME** | Data Ujian | Atur Ruang/Sesi | `cbtsesisiswa` | `1` | `Cbtsesisiswa::index` | **WORKING** | `views/cbt/sesisiswa/data.php`; plotting ruang & sesi per kelas maupun per siswa (termasuk gabung kelas). |
| **HOME** | Data Ujian | Bank Soal | `cbtbanksoal` | `1` | `Cbtbanksoal::index` | **WORKING** | `views/cbt/banksoal/{data,add,detail,soal,import}.php`; CRUD bank soal, 5 jenis soal (PG, PGK, Menjodohkan, Isian, Esai), bobot, impor Word/Excel, salin bank soal, filter agama/mapel/guru/level. |
| **HOME** | Data Ujian | Jadwal | `cbtjadwal` | `1` | `Cbtjadwal::index` | **WORKING** | `views/cbt/jadwal/{data,add}.php`; CRUD jadwal, durasi, jarak selesai, token, acak soal/opsi, reset login, anti-cheat pelanggaran, tampil hasil, aktif/nonaktif, hapus tunggal/massal. |
| **HOME** | Data Ujian | Alokasi Waktu | `cbtalokasi` | `1` | `Cbtalokasi::index` | **WORKING** | `views/cbt/alokasi/{data,data_detail}.php`; alokasi jam-ke & jarak waktu ujian per tanggal/level. |
| **HOME** | Data Ujian | Pengawas | `cbtpengawas` | `1` | `Cbtpengawas::index` | **WORKING** | `views/cbt/pengawas/data.php`; penugasan guru pengawas per jadwal, ruang, sesi, jam-ke. |
| **HOME** | Data Ujian | Token | `cbttoken` | `1` | `Cbttoken::index` | **WORKING** | `views/cbt/token/data.php`; generate token 6 huruf manual/otomatis per interval menit. |
| **HOME** | Pengumuman | — | `pengumuman` | `1` | `Pengumuman::index` | **WORKING** | `views/pengumuman/data.php`; post pengumuman ke guru/siswa/kelas, komentar & balasan, running text ticker. |
| **HOME** | Log Aktivitas | — | `datalogs` | `1` | `Datalogs::index` | **WORKING** | `views/master/logs/data.php`; tampilan riwayat log & hapus log terpilih/semua. |
| **PELAKSANAAN** | Hasil E-Learning | Nilai Materi/Tugas | `elearning/status` | `0` | `Elearning::status` | **WORKING** | `views/elearning/siswa_status.php`; lihat pengerjaan siswa, beri nilai & catatan, minta ulangi. |
| **PELAKSANAAN** | Hasil E-Learning | Kehadiran Harian | `elearning/harian` | `0` | `Elearning::harian` | **WORKING** | `views/elearning/siswa_harian.php`; rekap absensi harian materi/tugas. |
| **PELAKSANAAN** | Hasil E-Learning | Kehadiran Bulanan | `elearning/bulanan` | `0` | `Elearning::bulanan` | **WORKING** | `views/elearning/siswa_bulanan.php`; rekap absensi bulanan per mapel/kelas. |
| **PELAKSANAAN** | Hasil E-Learning | Rekap Nilai | `elearning/nilaisemester` | `0` | `Elearning::nilaiSemester` | **WORKING** | `views/elearning/siswa_semester.php` (juga `elearning/nilai` → `siswa_nilai.php`). |
| **PELAKSANAAN** | Pelaksanaan Ujian | Cetak | `cbtcetak` | `1` | `Cbtcetak::index` | **WORKING** | `views/cbt/cetak/{data,kartu,absen,beritaacara,pesertaujian,pengawas,kop}.php`; kartu peserta, daftar hadir, berita acara, daftar peserta, jadwal pengawas, atur kop & tanda tangan. |
| **PELAKSANAAN** | Pelaksanaan Ujian | Aktivasi Peserta | `cbtactivate` | `1` | `Cbtactivate::index` | **WORKING** | `views/cbt/aktivasi/data.php`; aktif/nonaktifkan akun login siswa per ruang/sesi secara massal. |
| **PELAKSANAAN** | Pelaksanaan Ujian | Status Siswa | `cbtstatus` | `1` | `Cbtstatus::index` | **WORKING** | `views/cbt/status/data_status.php`; pantau status mengerjakan/selesai per tanggal/ruang/sesi/kelas, reset izin, reset waktu (0/lanjut), selesai paksa, ulangi ujian. |
| **PELAKSANAAN** | Pelaksanaan Ujian | Monitoring Anti-Cheat | `cbtstatus/monitoring` | `1` | `Cbtstatus::monitoring` | **WORKING** | `views/cbt/status/monitoring.php`; sakelar global anti-cheat (`setting.anti_cheat_active`) & monitor pelanggaran ringan/sedang/berat real-time. |
| **PELAKSANAAN** | Pelaksanaan Ujian | Hasil Ujian | `cbtnilai` | `1` | `Cbtnilai::index` | **WORKING** | `views/cbt/nilai/{data_nilai,koreksi,input_nilai}.php`; kalkulasi nilai 5 jenis soal, pengurangan poin pelanggaran, koreksi per butir, input nilai manual, tandai dikoreksi, konversi nilai, ekspor Excel. |
| **PELAKSANAAN** | Pelaksanaan Ujian | Analisis Hasil | `cbtanalisis` | `1` | `Cbtanalisis::index` → `cbtrekap` / `analisis` | **PARTIAL** | Menu `cbtanalisis` langsung `redirect('cbtrekap')` (`Cbtanalisis.php:28`); halaman `cbtanalisis/analisis?id_jadwal=...` bekerja **hanya jika jadwal sudah direkap** di `cbt_rekap_jadwal`. |
| **PELAKSANAAN** | Pelaksanaan Ujian | Rekap Nilai | `cbtrekap` | `1` | `Cbtrekap::index` | **WORKING** | `views/cbt/rekap/{rekap,ekspor_rekap,ekspor_all}.php`; snapshot/backup jadwal & jawaban siswa ke `cbt_rekap_jadwal` + `cbt_rekap_siswa`, koreksi dari rekap, hapus rekap, ekspor per jadwal & semua jadwal. |
| **RAPOR** | Setting Rapor | — | `rapor` | `0` | `Rapor::index` | **WORKING** | `views/setting/rapor.php`; KKM tunggal, bobot PH/PTS/PAS/Absen, tanggal rapor, opsi NIP. |
| **RAPOR** | Kumpulan Rapor | — | `bukurapor` | `0` | `Bukurapor::index` | **WORKING** | `views/rapor/arsiprapor.php`, `setting/datarapor.php`; arsip, backup/restore nilai rapor, legger, DKN. |
| **RAPOR** | Buku Induk | — | `bukuinduk` | `0` | `Bukuinduk::index` | **WORKING** | `views/setting/induk.php`; tampilan buku induk siswa per kelas. |
| **PENGATURAN** | Profile Sekolah | — | `sekolah` | `1` | `Sekolah::index` | **WORKING** | `views/setting/data.php`; profil sekolah, jenjang, kepsek, logo kiri/kanan, TTD, background login. (Duplikat fungsional dengan `Settings.php`). |
| **PENGATURAN** | Setting Rapor | — | `setting/rapor` | `0` | *(Controller tidak ada)* | **BROKEN** | `sidebar.php:117` mengarah ke `setting/rapor` yang tidak memiliki controller `Setting.php` (404 → redirect auth). Seharusnya `rapor`. |
| **PENGATURAN** | User Management | Administrator | `useradmin` | `1` | `Useradmin::index` | **WORKING** | `views/users/admin/{data,edit}.php`; CRUD admin, edit profil/foto, ubah status/level/password. |
| **PENGATURAN** | User Management | Guru | `userguru` | `1` | `Userguru::index` | **WORKING** | `views/users/guru/{data,edit}.php`; aktif/nonaktif akun guru tunggal/semua, sinkron `id_user`, edit login, reset login. |
| **PENGATURAN** | User Management | Siswa | `usersiswa` | `1` | `Usersiswa::index` | **WORKING** | `views/users/siswa/data.php`; aktif/nonaktif akun siswa tunggal/massal (chunked), ubah password, reset login, hapus user. |
| **PENGATURAN** | Database | Backup | `dbmanager` | `1` | `Dbmanager::index` | **WORKING** | `views/setting/db.php`; backup DB `.sql`, backup folder `uploads/` `.zip`, daftar & hapus file backup. |
| **PENGATURAN** | Database | Data Manager | `dbclear` | `1` | `Dbclear::index` | **WORKING** | `views/setting/manage.php`; lihat ukuran tabel & kosongkan tabel per kelompok (auto-backup sebelum truncate). |
| **PENGATURAN** | Database | Image Converter | `dbconvert` | `1` | `Dbconvert::index` | **WORKING** | `views/setting/converter.php`; konversi gambar base64 dalam `cbt_soal` / `kelas_materi` menjadi file fisik di `uploads/`. |
| — | LOGOUT | — | `logout` | `1` | `Auth::logout` | **WORKING** | Catat log logout & hancurkan sesi. |

---

## 2. Menu Guru (`application/views/members/guru/templates/sidebar.php`)

| Menu Utama | Submenu | Link / Route CI3 | Syarat Tambahan | Controller Target | Status | Catatan |
|---|---|---|---|---|---|---|
| Beranda | — | `dashboard` | Semua Guru | `Dashboard::index` | **WORKING** | `views/members/guru/dashboard.php`; KPI, token, jadwal ujian hari ini, log aktivitas. |
| Profile | — | `guru` | Semua Guru | `Guru::index` | **WORKING** | `views/members/guru/profile.php`; edit biodata, foto, dokumen guru. |
| Pengumuman | — | `pengumuman` | Semua Guru | `Pengumuman::index` | **WORKING** | Buat/lihat pengumuman & komentar/balasan. |
| Ulangan / Ujian | Bank Soal | `cbtbanksoal` | Semua Guru | `Cbtbanksoal::index` | **WORKING** | Dibatasi bank soal milik guru tersebut (`bank_guru_id`). |
| Ulangan / Ujian | Jadwal | `cbtjadwal` | Semua Guru | `Cbtjadwal::index` | **WORKING** | Jadwal dari bank soal milik guru; otomatis mengisi guru ke `cbt_pengawas`. |
| Ulangan / Ujian | Status Siswa | `cbtstatus` | Semua Guru / Pengawas | `Cbtstatus::index`, `pengawas` | **WORKING** | `views/members/guru/cbt/status/{data,pengawas}.php`; monitoring peserta & aksi pengawas. |
| Ulangan / Ujian | Hasil Ujian | `cbtnilai` | Semua Guru | `Cbtnilai::index` | **WORKING** | Nilai & koreksi untuk bank soal milik guru. |
| Ulangan / Ujian | Analisis Hasil | `cbtanalisis` | Semua Guru | `Cbtanalisis::index` → `cbtrekap` | **PARTIAL** | Redirect ke `cbtrekap`; analisis butuh rekap terlebih dahulu. |
| Ulangan / Ujian | Rekap Nilai | `cbtrekap` | Semua Guru | `Cbtrekap::index` | **WORKING** | Rekap & ekspor nilai untuk bank soal milik guru. |
| Wali Kelas | Siswa | `walisiswa` | `id_jabatan == '4'` | `Walisiswa::index` | **WORKING** | `views/members/guru/wali/{kelas,edit}.php`; daftar & edit siswa kelas perwalian. |
| Wali Kelas | Struktur | `walistruktur` | `id_jabatan == '4'` | `Walistruktur::index` | **WORKING** | `views/members/guru/wali/struktur.php`; 18 jabatan struktur kelas. |
| Wali Kelas | Catatan | `walicatatan` | `id_jabatan == '4'` | `Walicatatan::index` | **WORKING** | `views/members/guru/wali/{catatan,persiswa}.php`; catatan kelas & per siswa. |
| Log Aktivitas | — | `datalogs` | Semua Guru | `Datalogs::index` | **WORKING** | Melihat log aktivitas. |
| LOGOUT | — | `logout` | Semua Guru | `Auth::logout` | **WORKING** | — |

### Route Guru Aktif di Backend namun Tidak Ada di Sidebar Guru (Tersembunyi)
| Modul | Route CI3 | Controller Target | Status | Catatan |
|---|---|---|---|---|
| E-Learning Guru | `elearning/*` | `Elearning` | **WORKING** | Controller mengizinkan `in_group('guru')` & merender layout guru (`render_view(2, ...)`). |
| Catatan Mapel Guru | `kelascatatan` | `Kelascatatan` | **WORKING** | `views/members/guru/kelas/catatan/{data,persiswa}.php`. |
| Rapor Guru & Wali Kelas | `rapor/*` (KKM, KI/KD, Nilai Harian/PTS/PAS/Ekstra, Sikap, Prestasi, Catatan, Fisik, Naik, Cetak PTS/Akhir, Legger, DKN) | `Rapor` (52 method) | **PARTIAL** | Mayoritas bekerja, kecuali 3 endpoint rusak (`downloadtemplateharian`, `uploadsosial`, `uploadspiritual`). |
| Buku Rapor | `bukurapor` | `Bukurapor` | **WORKING** | Mengizinkan guru (`render_view(2, ...)`). |
| CBT Token Guru | `cbttoken` | `Cbttoken` | **WORKING** | `views/members/guru/cbt/token/data.php`. |
| CBT Lainnya yang diizinkan di Controller untuk Guru | `cbtactivate`, `cbtalokasi`, `cbtcetak`, `cbtnomorpeserta`, `cbtsesisiswa`, `datasiswa`, `userguru/edit` | Controller terkait | **NEEDS_REVIEW** | Controller mengizinkan `in_group('guru')` meski tidak tampil di sidebar Guru; perlu klarifikasi apakah Guru memang boleh mengaksesnya di Rust. |

---

## 3. Menu Siswa (`application/views/members/siswa/templates/sidebar.php` & `navbar.php`)

| Menu | Link / Route CI3 | Controller Target | Status | Catatan |
|---|---|---|---|---|
| Beranda | `dashboard` | `Dashboard::index` | **WORKING** | `views/members/siswa/dashboard.php`; pengumuman running text, jadwal ujian hari ini, jadwal sebelumnya, info siswa & no peserta/ruang/sesi, tata tertib. |
| Profil | `siswa` | `Siswa::index` | **WORKING** | `views/members/siswa/profile.php`; melihat biodata siswa. |
| Nilai Hasil | `cbtsiswa/nilai` | `Cbtsiswa::nilai` | **WORKING** | `views/members/siswa/cbt/nilai.php`; daftar nilai ujian selesai yang `hasil_tampil = 1`. |
| Daftar Jadwal Ujian | `cbtsiswa/cbt` | `Cbtsiswa::cbt` | **WORKING** | `views/members/siswa/cbt/data_jadwal.php`; halaman jadwal ujian siswa. |
| Konfirmasi Ujian | `cbtsiswa/konfirmasi/{id_jadwal}` | `Cbtsiswa::konfirmasi` | **WORKING** | Validasi perangkat/reset izin, input token, info pengawas. |
| Ruang Ujian | `cbtsiswa/penilaian/{id_jadwal}` | `Cbtsiswa::penilaian` | **WORKING (Rentan Keamanan)** | Pengerjaan 5 jenis soal, timer, navigasi, media player, anti-cheat. (Ada kebocoran kunci jawaban & IDOR di backend). |
| KELUAR / Logout | `logout` | `Auth::logout` | **WORKING** | Tombol di sidebar & top navbar. |

### Route Siswa Aktif di Backend namun Tidak Ada di Sidebar Siswa (Tersembunyi)
| Modul | Route CI3 | Controller Target | Status | Catatan |
|---|---|---|---|---|
| E-Learning Siswa | `kbm/jadwal_pelajaran`, `kbm/materi`, `kbm/tugas`, `kbm/kehadiran`, `kbm/hasil`, `kbm/arsip` | `Kbm` (23 method) | **PARTIAL** | Mayoritas bekerja; `arsip.php` memanggil `kbm/buka` yang tidak ada. |
| Perpustakaan & Catatan Siswa | `siswa/perpus`, `siswa/catatan`, `siswa/seminggu` | `Siswa` (12 method) | **WORKING** | View tersedia di `views/members/siswa/{elearning/perpus,catatan/data}.php`. |

---

## 4. Route Sistem, Auth, & Utilitas Non-Sidebar

| Route CI3 | Controller Target | Status | Catatan |
|---|---|---|---|
| `/` (`default_controller`) | `Init::index` | **WORKING** | Cek koneksi DB, jalankan `Auto_migrate`, lalu redirect `auth`. |
| `/login`, `/auth` | `Auth::index`, `Auth::login` | **WORKING** | Login + rate limit 3 gagal/5 menit (`login_attempts`). |
| `/auth/register` | `Auth::register` | **BROKEN / CRITICAL VULN** | View `register.php` hilang; POST terbuka tanpa autentikasi. |
| `/reset_password` | `Reset_password::index`, `reset` | **WORKING / CRITICAL VULN** | Berfungsi secara teknis, tetapi **tanpa autentikasi & tanpa verifikasi** (bisa mereset akun Admin!). |
| `/install/*` | `Install` (7 method) | **WORKING / CRITICAL VULN** | Wizard instalasi tidak terkunci setelah terpasang. |
| `/update/*` | `Update` (7 method) | **PARTIAL / CRITICAL VULN** | Cek & alter skema via `database.json`; tidak ada guard admin. |
| `/migrate/*` | `Migrate` (29 method) | **PARTIAL / CRITICAL VULN** | Migrasi data v1→v2; bebas autentikasi di `MY_Controller.php:42`! |
| `/migrate_data/*` | `Migrate_data` (3 method) | **WORKING** | Admin-only; migrasi `serialize` → JSON. |
| `/settings/*` | `Settings` (4 method) | **WORKING** | Duplikat `Sekolah.php` + endpoint `sync_database`. |
| `/compare` | `Compare` | **BROKEN** | Dev-only; DB group `main_garuda`/`live` tidak ada. |
| `/welcome` | `Welcome::index` | **UI_ONLY** | Boilerplate bawaan CodeIgniter 3. |
| `/dashboard/tabel_responsif` | `Dashboard::tabel_responsif` | **UI_ONLY** | Halaman demo komponen tabel responsif (`components/responsive_table_demo.php`). |
