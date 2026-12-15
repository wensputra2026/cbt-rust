# Database Inventory — Garuda CBT (MySQL `cbt`)

## 1. Identifikasi Database & Metode Pemeriksaan

- **Sumber Konfigurasi:** `C:\laragon\www\cbt\application\config\database.php`
  - **Nama Database:** `cbt`
  - **Engine & Driver:** MySQL 8.0 (`C:\laragon\bin\mysql\mysql-8.0.30-winx64`), driver `mysqli`
  - **Charset / Collation (DDL aktual):** `utf8mb4` / `utf8mb4_general_ci`, engine `InnoDB`
  - **Versi Migrasi Aplikasi (`config/migration.php:73`):** `20260924000000` (45 file migrasi di `application/migrations/`)
- **Metode Audit Read-Only:**
  1. Inspeksi langsung direktori data MySQL lokal `C:\laragon\data\mysql-8\cbt\` (ditemukan tepat **71 file `.ibd`**).
  2. Parsing penuh DDL & pernyataan `INSERT` dari dump `C:\laragon\www\cbt\cbt_database_siap_vps.sql` (421 MB) — **100% cocok (71 tabel dari 71 tabel, 0 selisih nama tabel)** dengan file `.ibd` lokal.
  3. Audit `application/libraries/Auto_migrate.php` dan `Dashboard_model.php` untuk mendeteksi kolom tambahan yang dibuat secara runtime (`ALTER TABLE`).
- **Catatan Layanan MySQL (Diperbarui 2026-12-09 — Verifikasi Live Read-Only):** Verifikasi `SELECT COUNT(*)` langsung pada MySQL 8.0 live (`127.0.0.1:3306`, DB `cbt`) telah berhasil dilakukan secara **100% read-only**. Dikonfirmasi tepat **71 tabel**, `migrations.version = 20261201000000`, kolom `setting.anti_cheat_active tinyint(1) NOT NULL DEFAULT 1` sudah ada, TP aktif `id_tp=7 (2026/2027)`, SMT aktif `id_smt=1 (smt='Ganjil', nama_smt='I (satu)')`. Catatan penting MySQL 8.0: tabel `` `groups` `` adalah *reserved keyword* sehingga seluruh query SQLx wajib memakai backtick `` `groups` ``.

### Baseline Jumlah Baris Live MySQL (`cbt`) — Terverifikasi 2026-12-09
- `log_ujian`: **19.751** | `log`: **13.635** | `cbt_siswa`: **10.083** | `cbt_soal`: **3.823** | `cbt_rekap_siswa`: **2.931**
- `kelas_siswa`: **891** | `cbt_sesi_siswa`: **882** | `cbt_nomor_peserta`: **782** | `users`: **636** | `users_groups`: **636**
- `buku_induk`: **593** | `master_siswa`: **591** | `cbt_pengawas`: **564** | `cbt_bank_soal`: **187** | `cbt_jadwal`: **165**
- `jabatan_guru`: **76** | `master_guru`: **43** | `master_mapel`: **30** | `master_kelas`: **27** | `cbt_ruang`: **16** | `rapor_kikd`: **16**
- `master_tp`: **8** | `cbt_jenis`: **5** | `master_kelompok_mapel`: **5** | `master_ekstra`: **3** | `` `groups` ``: **3** | `master_smt`: **2** | `setting`: **1** | `cbt_sesi`: **1** | `cbt_token`: **1** | `cbt_rekap_jadwal`: **1** | `kelas_struktur`: **1** | `master_jurusan`: **1** | `login_attempts`: **1** | `migrations`: **1** | `cbt_kop_*`: **1** masing-masing | tabel E-Learning & Rapor lainnya: **0** baris.

---

## 2. Ringkasan Objek Database

| Kategori Objek | Jumlah | Keterangan |
|---|---|---|
| **Tabel (`BASE TABLE`)** | **71** | 100% `InnoDB`, `utf8mb4_general_ci` |
| **Primary Key** | **70 tabel punya PK, 1 tabel tanpa PK** | Tabel `migrations` (`version bigint NOT NULL`) tidak memiliki Primary Key! |
| **Foreign Key Constraints (`FOREIGN KEY`)** | **0** | **Tidak ada satupun constraint FK di level MySQL!** Seluruh relasi dijaga di level aplikasi (`MY_Model` `has_one`/`has_many` & query join). |
| **Secondary / Unique Indexes** | **8 index pada 6 tabel** | Mayoritas tabel (65 dari 71 tabel) **TIDAK memiliki secondary index** (termasuk `cbt_soal.bank_id`, `log_ujian.id_siswa/id_jadwal`, `kelas_siswa.id_siswa/id_kelas`, `cbt_sesi_siswa.siswa_id/ruang_id/sesi_id`, `users.username`, `master_siswa.username`). Ini adalah bottleneck performa utama untuk target 2.000 concurrent users! |
| **Triggers** | **0** | Tidak ditemukan `CREATE TRIGGER`. |
| **Views** | **0** | Tidak ditemukan `CREATE VIEW`. |
| **Stored Procedures / Functions** | **0** | Tidak ditemukan `CREATE PROCEDURE` / `FUNCTION`. |
| **Kolom Runtime Tambahan (`ALTER TABLE`)** | **1 kolom dinamis** | `setting.anti_cheat_active TINYINT(1) NOT NULL DEFAULT 1` ditambahkan otomatis oleh `Dashboard_model::ensureAntiCheatColumn()` (`Dashboard_model.php:23`) jika belum ada di tabel `setting`. |

---

## 3. Daftar Lengkap 71 Tabel, Kolom, Key, Index, & Volume Data

### A. Autentikasi, Pengguna, & Sistem (7 Tabel)
| Tabel | Jml Kolom | Primary Key | Secondary/Unique Index | FK | Baris (Dump) | Ukuran `.ibd` Lokal | Kolom Kunci & Catatan |
|---|---|---|---|---|---|---|---|
| `users` | 21 | `id` (AI) | 0 | 0 | **628** | 208 KB | `username`, `password` (bcrypt), `email`, `active`, `first_name`, `last_name`, `foto`, `jabatan`. **Butuh index di `username` (proposal non-destruktif Fase 2).** |
| `groups` | 3 | `id` (AI) | 0 | 0 | **3** | 112 KB | `1=admin`, `2=guru`, `3=siswa`. |
| `users_groups` | 3 | `id` (AI) | 0 | 0 | **628** | 128 KB | `user_id`, `group_id`. |
| `login_attempts` | 4 | `id` (AI) | 0 | 0 | **1** | 112 KB | `ip_address`, `login`, `time` (Unix timestamp). |
| `ci_sessions` | 4 | `id` | 0 | 0 | **0** | 112 KB | Tidak aktif digunakan (`sess_driver = 'files'`). |
| `migrations` | 1 | **NONE** | 0 | 0 | **1** | 112 KB | `version` (`bigint`). |
| `setting` | 31 (+1 runtime) | `id_setting` (AI) | 0 | 0 | **1** | 112 KB | Profil sekolah, `jenjang`, `kepsek`, `logo_kiri`, `logo_kanan`, `tanda_tangan`, `background`, `nama_aplikasi`, `satuan_pendidikan`, `db_versi` + runtime `anti_cheat_active`. |

### B. Master Data Sekolah (14 Tabel)
| Tabel | Jml Kolom | Primary Key | Secondary/Unique Index | FK | Baris (Dump) | Ukuran `.ibd` Lokal | Kolom Kunci & Catatan |
|---|---|---|---|---|---|---|---|
| `master_tp` | 3 | `id_tp` (AI) | 0 | 0 | **8** | 112 KB | `tahun`, `active`. |
| `master_smt` | 4 | `id_smt` (AI) | 0 | 0 | **2** | 112 KB | `smt` (`I`/`II`), `nama_smt` (`Ganjil`/`Genap`), `active`. |
| `master_hari_efektif` | 2 | `id_hari_efektif` (AI) | 0 | 0 | **0** | 112 KB | `jml_hari_efektif`. |
| `master_kelompok_mapel` | 5 | `id_kel_mapel` (AI) | 0 | 0 | **5** | 112 KB | `kode_kel_mapel`, `nama_kel_mapel`, `kategori`, `id_parent`. |
| `master_mapel` | 12 | `id_mapel` (AI) | 0 | 0 | **28** | 112 KB | `nama_mapel`, `kode`, `kelompok`, `jenjang`, `urutan`, `urutan_tampil`, `status`, `deletable`, `mapel_agama`. |
| `master_jurusan` | 6 | `id_jurusan` (AI) | 0 | 0 | **1** | 112 KB | `nama_jurusan`, `kode_jurusan`, `mapel_peminatan` (serialized/JSON), `status`, `deletable`. |
| `master_kelas` | 11 | `id_kelas` (AI) | 0 | 0 | **29** | 112 KB | `id_tp`, `id_smt`, `nama_kelas`, `kode_kelas`, `jurusan_id`, `level_id`, `guru_id`, `siswa_id` (ketua), `jumlah_siswa` (serialized/JSON), `set_siswa`. |
| `master_siswa` | 48 | `id_siswa` (AI) | 0 | 0 | **578** | 240 KB | `nisn`, `nis`, `nama`, `jenis_kelamin`, `username`, `password` (**plaintext!**), `agama`, `mapel_pilihan` (JSON), `foto`, biodata ayah/ibu/wali, `nik`, `uid`. |
| `buku_induk` | 44 | `id_siswa` | 0 | 0 | **578** | 176 KB | `id_siswa` (1:1 `master_siswa`), `status` (`1=aktif, 2=lulus, 3=pindah, 4=keluar`), `tahun_lulus`, `kelas_akhir`, `no_ijazah`, data orang tua/kesehatan. |
| `kelas_siswa` | 5 | `id_kelas_siswa` (non-AI) | 0 | 0 | **878** | 160 KB | `id_tp`, `id_smt`, `id_siswa`, `id_kelas`. PK manual (kombinasi id). |
| `master_guru` | 34 | `id_guru` (AI) | 0 | 0 | **41** | 112 KB | `id_user`, `nip`, `nama_guru`, `kode_guru`, `username`, `password` (**plaintext!**), `foto`, `dokumen` (JSON). |
| `jabatan_guru` | 8 | `id_jabatan_guru` (`varchar(50)`) | 0 | 0 | **76** | 144 KB | `id_guru`, `id_jabatan` (`4=Wali Kelas`), `id_kelas`, `mapel_kelas` (serialized/JSON), `ekstra_kelas` (serialized/JSON), `id_tp`, `id_smt`. |
| `master_ekstra` | 5 | `id_ekstra` (AI) | 0 | 0 | **3** | 112 KB | `nama_ekstra`, `kode_ekstra`, `mapel_agama`, `mapel_gabungan`. |
| `level_guru`, `level_kelas`, `hari`, `bulan` | 2 masing-masing | `id_level`/`id_hri`/`id_bln` | 0 | 0 | **5 / 12 / 7 / 12** | 112 KB ea | Tabel referensi statis (jabatan guru 1-5, tingkat kelas 1-12, hari 1-7, bulan 1-12). |

### C. Modul CBT — Ujian Berbasis Komputer (17 Tabel)
| Tabel | Jml Kolom | Primary Key | Secondary/Unique Index | FK | Baris (Dump) | Ukuran `.ibd` Lokal | Kolom Kunci & Catatan |
|---|---|---|---|---|---|---|---|
| `cbt_jenis` | 3 | `id_jenis` | `UNIQUE idx_jns(id_jenis)` | 0 | **5** | 128 KB | `nama_jenis`, `kode_jenis`. |
| `cbt_ruang` | 3 | `id_ruang` (AI) | 0 | 0 | **15** | 112 KB | `nama_ruang`, `kode_ruang`. |
| `cbt_sesi` | 7 | `id_sesi` (AI) | 0 | 0 | **1** | 112 KB | `nama_sesi`, `kode_sesi`, `waktu_mulai`, `waktu_akhir`, `istirahat`, `aktif`. |
| `cbt_nomor_peserta` | 5 | `id_nomor` | 0 | 0 | **524** | 176 KB | `id_siswa`, `id_tp`, `id_smt`, `nomor_peserta`. |
| `cbt_sesi_siswa` | 7 | `id_sesi_siswa` (AI) | 0 | 0 | **560** | 160 KB | `siswa_id`, `kelas_id`, `ruang_id`, `sesi_id`, `tp_id`, `smt_id`. |
| `cbt_bank_soal` | 33 | `id_bank` (AI) | `UNIQUE kode_bank_soal(bank_kode(100))` | 0 | **110** | 176 KB | `bank_kode`, `bank_level`, `bank_kelas` (serialized/JSON), `bank_mapel_id`, `bank_guru_id`, `opsi`, `jml_*`, `tampil_*`, `bobot_*` (5 tipe), `soal_agama`, `status_soal`. |
| `cbt_soal` | 27 | `id_soal` (AI) | **0** | 0 | **2.668** | **24.576 KB (24 MB)** | `bank_id`, `mapel_id`, `jenis` (`1=PG, 2=PGK, 3=Jodohkan, 4=Isian, 5=Esai`), `nomor_soal`, `soal`, `opsi_a..e`, `jawaban` (string/JSON/serialized), `tampilkan`, `file*`. |
| `cbt_jadwal` | 20 | `id_jadwal` (AI) | `UNIQUE idjawal_relation`, `UNIQUE id_bank_soal(id_bank)`, `KEY idx_jns_fc(id_jenis)` | 0 | **105** | 176 KB | `id_tp`, `id_smt`, `id_bank` (1:1!), `id_jenis`, `tgl_mulai`, `tgl_selesai`, `durasi_ujian`, `pelanggaran`, `acak_soal`, `acak_opsi`, `hasil_tampil`, `token`, `status`, `ulang`, `reset_login`, `rekap`, `jam_ke`, `jarak`. |
| `cbt_pengawas` | 8 | `id_pengawas` | 0 | 0 | **415** | 144 KB | `id_pengawas` (concat `tp+smt+jadwal+ruang+sesi`), `id_jadwal`, `id_ruang`, `id_sesi`, `jam_ke`, `id_guru` (CSV). |
| `cbt_token` | 5 | `id_token` (AI) | 0 | 0 | **1** | 112 KB | `token` (6 char), `auto`, `jarak` (menit), `updated`. |
| `cbt_siswa` | 14 | `id_cbt_siswa` (AI) | `KEY id_siswa_id_jadwal_id_bank(id_siswa,id_jadwal,id_bank)` | 0 | **7.787** | **188.416 KB (184 MB)** | **TABEL TERBESAR.** Menyimpan `jawaban` (JSON array seluruh soal+opsi alias+kunci+jawaban siswa), `nilai` (JSON per soal), `nilai_input` (JSON skor), `status` (`1=mengerjakan, 2=selesai`), `mulai`, `selesai`, `lama_ujian`, `reset_waktu` (`0/1/2/3`), `reset_izin` (`0/1`), `pelanggaran` (JSON `{ringan,sedang,berat}`). |
| `log_ujian` | 11 | `id_log` (AI) | **0** | 0 | **15.403** | **9.216 KB (9 MB)** | `log_time`, `id_siswa`, `id_jadwal`, `log_type` (`1=mulai, 2=selesai`), `address`, `agent`, `device`, `reset`, `finish_time`. |
| `cbt_rekap_jadwal` | 27 | `id_rekap` (AI) | `KEY id_jadwal_id_bank(id_jadwal,id_bank)` | 0 | **1** | 160 KB | Snapshot penuh jadwal, bank soal, dan seluruh soal 5 tipe (JSON). |
| `cbt_rekap_siswa` | 23 | `id_rekap_siswa` (AI) | `KEY id_siswa_id_jadwal_id_bank(id_siswa,id_jadwal,id_bank)` | 0 | **2.926** | **81.920 KB (80 MB)** | Snapshot penuh jawaban, nilai, pelanggaran, ruang/sesi peserta. |
| `cbt_kop_kartu` | 7 | `id_set_kartu` | 0 | 0 | **1** | 112 KB | `header_1..5`, `tanggal`. |
| `cbt_kop_absensi` | 8 | `id_kop` | 0 | 0 | **1** | 112 KB | `header_1..4`, `proktor`, `pengawas_1..2`. |
| `cbt_kop_berita` | 5 | `id_kop` | 0 | 0 | **1** | 112 KB | `header_1..4`. |

### D. Komunikasi, Aktivitas, Wali Kelas, & E-Learning (14 Tabel)
| Tabel | Jml Kolom | Primary Key | Baris (Dump) | Ukuran `.ibd` | Catatan |
|---|---|---|---|---|---|
| `log` | 10 | `id_log` (AI) | **103** | **8.192 KB (8 MB)** | Audit aktivitas umum (`log_type` 1..12, `id_user`, `id_group`, `address`, `agent`, `device`). |
| `post` | 7 | `id_post` (AI) | **0** | 112 KB | Pengumuman (`dari`, `dari_group`, `kepada`, `text`). |
| `post_comments` | 8 | `id_comment` (AI) | **0** | 112 KB | Komentar pengumuman/materi/tugas (`type: 1/2/3`). |
| `post_reply` | 8 | `id_reply` (AI) | **0** | 112 KB | Balasan komentar. |
| `running_text` | 2 | `id_text` (AI) | **0** | 112 KB | Ticker teks berjalan di dashboard. |
| `kelas_struktur` | 18 | `id_kelas` (AI) | **0** | 112 KB | 17 kolom jabatan siswa (`ketua` s.d. `sie_humas`). |
| `kelas_catatan_wali` | 12 | `id_catatan` (AI) | **0** | 112 KB | Catatan wali kelas (`type: 1/2`, `level: 1..4`, `reading` JSON). |
| `kelas_catatan_mapel` | 14 | `id_catatan` (AI) | **0** | 112 KB | Catatan guru mapel. |
| `kelas_ekstra` | 5 | `id_kelas_ekstra` (AI) | **0** | 112 KB | Relasi kelas ↔ ekstra (`ekstra` serialized/JSON). |
| `kelas_jadwal_kbm` | 11 | `id_kbm` (AI) | **0** | 112 KB | Pengaturan jam pelajaran, `istirahat`, `upacara`, `libur`. |
| `kelas_jadwal_mapel` | 10 | `id_jadwal` (AI) | **0** | 112 KB | Jadwal pelajaran per kelas/hari/jam-ke. |
| `kelas_materi` | 18 | `id_materi` (AI) | **0** | 112 KB | Materi (`jenis=1`) & Tugas (`jenis=2`), `materi_kelas` JSON, `file` JSON. |
| `kelas_jadwal_materi` | 8 | `id_kjm` (AI) | **0** | 112 KB | Penjadwalan materi/tugas ke kelas & tanggal. |
| `kelas_libraries` | 6 | `id` (AI) | **0** | 112 KB | Tautan Perpustakaan Digital. |
| `log_materi` | 18 | `id_log` (AI) | **0** | 112 KB | Log buka materi, pengumpulan tugas, file & nilai tugas siswa. |

### E. Modul Rapor (15 Tabel)
| Tabel | Jml Kolom | Primary Key | Baris (Dump) | Ukuran `.ibd` | Catatan |
|---|---|---|---|---|---|
| `rapor_admin_setting` | 14 | `id_setting` (AI) | **0** | 112 KB | Setting KKM, bobot, tanggal rapor, NIP. |
| `rapor_kikd` | 6 | `id_kikd` (AI) | **16** | 112 KB | Kompetensi Inti / Kompetensi Dasar per mapel-kelas. |
| `rapor_kkm` | 12 | `id_kkm` (AI) | **0** | 112 KB | KKM & bobot per mapel/ekstra/kelas. |
| `rapor_nilai_harian` | 29 | `id_nilai_harian` (AI) | **0** | 112 KB | `p1..p8`, `k1..k8`, rata-rata, predikat, deskripsi. |
| `rapor_nilai_pts` | 8 | `id_nilai_pts` (AI) | **0** | 112 KB | Nilai PTS per mapel/siswa. |
| `rapor_nilai_akhir` | 9 | `id_nilai_akhir` (AI) | **0** | 112 KB | Nilai PAS/akhir per mapel/siswa. |
| `rapor_nilai_ekstra` | 9 | `id_nilai_ekstra` (AI) | **0** | 112 KB | Nilai ekstrakurikuler rapor. |
| `rapor_data_sikap` | 7 | `id_sikap` (AI) | **0** | 112 KB | Bank deskripsi sikap (`1=spiritual, 2=sosial`). |
| `rapor_nilai_sikap` | 8 | `id_nilai_sikap` (AI) | **0** | 112 KB | Nilai sikap per siswa. |
| `rapor_data_catatan` | 8 | `id_catatan` (AI) | **0** | 112 KB | Bank deskripsi absensi/catatan/ranking. |
| `rapor_catatan_wali` | 7 | `id_catatan_wali` (AI) | **0** | 112 KB | Catatan wali rapor per siswa. |
| `rapor_data_fisik` | 7 | `id_fisik` (AI) | **0** | 112 KB | Bank deskripsi kesehatan fisik. |
| `rapor_fisik` | 8 | `id_fisik` (AI) | **0** | 112 KB | Kondisi fisik, tinggi, berat siswa. |
| `rapor_prestasi` | 13 | `id_ranking` (AI) | **0** | 112 KB | Ranking & prestasi p1..p3. |
| `rapor_naik` | 5 | `id_naik` (AI) | **0** | 112 KB | Status kenaikan kelas / kelulusan rapor. |

---

## 4. Peta Relasi Logis Utama (Tanpa FK Fisik di MySQL)

```
users (id) ──1:N── users_groups (user_id, group_id) ──N:1── groups (id: 1=admin, 2=guru, 3=siswa)
users (id) ──1:1── master_guru (id_user) ──1:N── jabatan_guru (id_guru, id_tp, id_smt, id_kelas)
users (username) ──1:1── master_siswa (username) ──1:1── buku_induk (id_siswa)
master_tp (id_tp) + master_smt (id_smt) ──1:N── master_kelas (id_kelas, level_id, jurusan_id, guru_id, siswa_id)
master_siswa (id_siswa) ──N:M── master_kelas (via kelas_siswa: id_tp, id_smt, id_siswa, id_kelas)
master_siswa (id_siswa) ──1:N── cbt_nomor_peserta (id_siswa, id_tp, id_smt)
master_siswa (id_siswa) ──1:N── cbt_sesi_siswa (siswa_id, kelas_id, ruang_id, sesi_id, tp_id, smt_id)
cbt_bank_soal (id_bank, bank_mapel_id, bank_guru_id) ──1:N── cbt_soal (bank_id)
cbt_bank_soal (id_bank) ──1:1── cbt_jadwal (id_bank, id_jenis, id_tp, id_smt)
cbt_jadwal (id_jadwal) ──1:N── cbt_pengawas (id_jadwal, id_ruang, id_sesi, id_guru CSV)
cbt_jadwal (id_jadwal) + master_siswa (id_siswa) ──1:N── cbt_siswa (id_jadwal, id_siswa, id_bank)
cbt_jadwal (id_jadwal) + master_siswa (id_siswa) ──1:N── log_ujian (id_jadwal, id_siswa, log_type)
cbt_jadwal (id_jadwal) ──1:1── cbt_rekap_jadwal ──1:N── cbt_rekap_siswa (id_jadwal, id_siswa)
```

---

## 5. Temuan Penting Database untuk Fase 2 (Non-Destruktif)

1. **Kompatibilitas Penuh Skema Lama:** Pada tahap awal Fase 2, Rust SQLx akan membaca & menulis **langsung ke ke-71 tabel yang ada tanpa menghapus tabel/kolom atau mengubah Primary Key**.
2. **Kolom Campuran PHP `serialize()` & JSON:** Pada data lama di `cbt_bank_soal.bank_kelas`, `jabatan_guru.mapel_kelas`, `cbt_soal.opsi_a`/`jawaban`, `cbt_siswa.jawaban`/`nilai`/`nilai_input`/`pelanggaran`, `cbt_rekap_*`, dsb., nilai bisa berupa PHP serialize (`a:2:{...}`) maupun JSON (`[...]`). Repository Rust wajib menyediakan parser kompatibel (`serde_json` + fallback parser PHP serialize read-only).
3. **Proposal Indeks Tambahan (Hanya dengan Persetujuan di Fase 2):** Untuk mendukung 2.000 concurrent users tanpa *full table scan*, kami akan mengajukan proposal penambahan indeks non-destruktif (`CREATE INDEX`) pada: `cbt_soal(bank_id, tampilkan)`, `log_ujian(id_siswa, id_jadwal, log_type)`, `cbt_sesi_siswa(tp_id, smt_id, siswa_id)`, `cbt_sesi_siswa(tp_id, smt_id, ruang_id, sesi_id)`, `kelas_siswa(id_tp, id_smt, id_siswa)`, `users(username)`, `master_siswa(username)`.
4. **Tabel Usang yang Masih Direferensikan Kode Lama:** `cbt_durasi_siswa`, `cbt_nilai`, `cbt_rekap`, `cbt_rekap_nilai`, `cbt_soal_siswa`, `buku_nilai`, `jurusan_mapel` sudah tidak ada di 71 tabel saat ini, tetapi masih dipanggil oleh beberapa method lama (`Cbtjadwal::get_all_norekap`, `Cbtstatus::getSiswaKelas/getSiswaRuang`, `Rapor_model`).
