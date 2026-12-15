# Role & Permission Matrix — Garuda CBT (CodeIgniter 3)

## 1. Daftar Peran (Roles) & Sub-Peran

Berdasarkan tabel `groups`, `users_groups`, `jabatan_guru`, dan `level_guru`:

| `group_id` | `role_name` | Sumber Profil | Sub-Peran / Kondisi Tambahan | Layout Template |
|---|---|---|---|---|
| `1` | `admin` | `users` | Administrator penuh (`is_admin()`) | `_templates/dashboard/*` (`render_view(1, ...)`) |
| `2` | `guru` | `users` ↔ `master_guru.id_user` | Sub-peran ditentukan oleh `jabatan_guru.id_jabatan` (per TP/SMT):<br>• `id_jabatan = 4` → **Wali Kelas** (`id_kelas` tertentu)<br>• Terdaftar di `cbt_pengawas.id_guru` (CSV) → **Pengawas Ujian**<br>• Pemilik `cbt_bank_soal.bank_guru_id` → **Guru Mapel Pengampu** | `members/guru/templates/*` (`render_view(2, ...)`) |
| `3` | `siswa` | `users.username` ↔ `master_siswa.username` | Wajib `users.active = 1` **dan** `buku_induk.status = 1` (Aktif). Terikat kelas (`kelas_siswa`), ruang/sesi (`cbt_sesi_siswa`), agama (`master_siswa.agama`), dan mapel pilihan (`master_siswa.mapel_pilihan`). | `members/siswa/templates/*` (`render_view(3, ...)`) |
| `0` / Guest | *(Unauthenticated)* | — | Hanya boleh mengakses `/init`, `/auth` (`/login`), `/logout`. | `_templates/auth/*` |

---

## 2. Matriks Hak Akses per Controller (Aktual di CI3 vs Target Aman di Rust)

**Legenda:** `FULL` = Akses penuh semua data | `SCOPED` = Terbatas milik sendiri/kelas/ruang binaan | `WALI` = Khusus Guru `id_jabatan=4` | `DENY` = Ditolak (403/Redirect) | `VULN` = Terbuka tanpa guard semestinya di CI3!

| Controller | Guest | Admin (`1`) | Guru (`2`) | Siswa (`3`) | Mekanisme Guard Aktual di CI3 | Status Audit & Catatan Keamanan |
|---|---|---|---|---|---|---|
| `Init` | `FULL` | `FULL` | `FULL` | `FULL` | Tidak ada guard (`extends CI_Controller`) | **WORKING** (hanya cek migrasi lalu redirect `auth`). |
| `Auth` (`index`, `login`, `logout`) | `FULL` | `FULL` | `FULL` | `FULL` | Publik + throttle `login_attempts` (3x / 5 mnt) | **WORKING**. |
| `Auth::register` | `VULN` | `VULN` | `VULN` | `VULN` | **TIDAK ADA GUARD** (`Auth.php:162-176`) | **BROKEN / CRITICAL VULN** — POST publik bisa buat Admin! Di Rust: **HAPUS**. |
| `Reset_password` | `VULN` | `VULN` | `VULN` | `VULN` | **DIKECUALIKAN dari auth** di `MY_Controller.php:42` | **CRITICAL VULN** — Siapa pun dapat mereset sandi Admin. Di Rust: wajib token/OTP/admin reset. |
| `Install` | `VULN` | `VULN` | `VULN` | `VULN` | **TIDAK ADA GUARD** pada `createAdmin/createSetting/checkDatabase` | **CRITICAL VULN** — Installer tidak dikunci. Di Rust: **DENY** setelah terpasang. |
| `Update` | `DENY` | `FULL` | `VULN` | `VULN` | Hanya `MY_Controller` (login saja; **tidak cek `is_admin()`!**) | **CRITICAL VULN** — Siswa yang login dapat mengeksekusi SQL via `Update`. Di Rust: hapus endpoint web SQL. |
| `Migrate` | `VULN` | `VULN` | `VULN` | `VULN` | **DIKECUALIKAN dari auth** di `MY_Controller.php:42`! | **CRITICAL VULN** — `get_table`/`empty_table`/`resetMigration` terbuka publik! Di Rust: CLI/Admin only. |
| `Migrate_data` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Compare` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **BROKEN** (DB group tidak ada). |
| `Welcome` | `DENY` | `FULL` | `FULL` | `FULL` | Hanya login `MY_Controller` | **UI_ONLY** (boilerplate CI3). |
| `Dashboard` | `DENY` | `FULL` | `SCOPED` | `SCOPED` | Cabang per role di `index()`; namun `hapusLog`/`gantiTahun`/`gantiSemester` perlu guard ketat `is_admin()` | **PARTIAL** — di Rust setiap mutasi dashboard wajib cek role eksplisit. |
| `Datatahun` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Datamapel` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Datajurusan` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **PARTIAL** (`import`/`edit` view hilang). |
| `Datakelas` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Dataekstra` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **PARTIAL** (`import` view hilang). |
| `Dataalumni` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **PARTIAL** (`add`/foto broken). |
| `Dataguru` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Datasiswa` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **NEEDS_REVIEW** — Guru (Wali Kelas) dapat mengakses untuk edit siswa binaannya; di Rust pastikan scope ketat pada kelas perwalian. |
| `Datalogs` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin()` → view 1, selainnya → view 2 (tidak menolak siswa secara eksplisit di controller!) | **PARTIAL** — Di Rust tolak `siswa` (403). |
| `Pengumuman` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING** (Siswa baca/komentar via `Siswa::getPost/saveKomentar`). |
| `Cbtjenis` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Cbtsesi` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Cbtruang` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Cbtpengawas` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Cbtnomorpeserta` | `DENY` | `FULL` | `FULL` | `DENY` | `is_admin() \|\| in_group('guru')` | **NEEDS_REVIEW** — Diizinkan untuk Guru di CI3 meski tidak ada di sidebar Guru. |
| `Cbtsesisiswa` | `DENY` | `FULL` | `FULL` | `DENY` | `is_admin() \|\| in_group('guru')` | **NEEDS_REVIEW** — Diizinkan untuk Guru di CI3 meski tidak ada di sidebar Guru. |
| `Cbtalokasi` | `DENY` | `FULL` | `FULL` | `DENY` | `is_admin() \|\| in_group('guru')` | **NEEDS_REVIEW** — Diizinkan untuk Guru di CI3 meski tidak ada di sidebar Guru. |
| `Cbtcetak` | `DENY` | `FULL` | `FULL` | `DENY` | `is_admin() \|\| in_group('guru')` | **NEEDS_REVIEW** — Diizinkan untuk Guru di CI3 meski tidak ada di sidebar Guru. |
| `Cbtactivate` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **NEEDS_REVIEW** — Guru pengawas dapat aktivasi peserta di ruang/sesi binaannya. |
| `Cbttoken` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING** — Di Rust: hanya Admin yang boleh `generateToken(force=1)`; Guru hanya `loadToken` (read-only). |
| `Cbtbanksoal` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING** — Di Rust wajib ownership check `bank_guru_id == guru.id_guru` pada `edit/save/delete/soal`! |
| `Cbtjadwal` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING** — Di Rust wajib ownership check bank soal pada `save/aktifkan/delete`. |
| `Cbtstatus` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')`; `monitoring`/`toggle_anticheat`/`get_anticheat_global` khusus `is_admin()` | **WORKING** — Guru hanya melihat jadwal miliknya atau ruang yang diawasinya. |
| `Cbtnilai` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING** — Di Rust wajib verifikasi kepemilikan jadwal sebelum `koreksi`/`simpanKoreksi`/`save_pengurangan`. |
| `Cbtanalisis` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **PARTIAL** (wajib jadwal sudah direkap). |
| `Cbtrekap` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING**. |
| `Cbtsiswa` | `DENY` | `DENY`* | `DENY`* | `SCOPED` | Hanya cek `logged_in()`! Tidak ada `in_group('siswa')` pada `validasi_siswa`, `saveJawaban`, `selesaiUjian`, `leavecbt`, `hitung_pelanggaran`, `get_cbt_siswa`! | **CRITICAL VULN (IDOR)** — Di Rust wajib `role == siswa` **dan** `siswa_id` diambil 100% dari session, BUKAN parameter request. |
| `Guru` | `DENY` | `DENY` | `SCOPED` | `DENY` | Hanya `MY_Controller` (render_view 2) | **PARTIAL** — Di Rust tambahkan guard eksplisit `role == guru`. |
| `Walisiswa`, `Walistruktur`, `Walicatatan` | `DENY` | `FULL` | `WALI` | `DENY` | `is_admin() \|\| in_group('guru')` (UI filter `id_jabatan == 4`) | **WORKING** — Di Rust validasi `jabatan_guru.id_jabatan == 4` di backend. |
| `Kelascatatan` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING**. |
| `Elearning` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING**. |
| `Kbm` | `DENY` | `DENY` | `DENY` | `SCOPED` | Hanya `MY_Controller` (render_view 3) | **PARTIAL** — Di Rust guard eksplisit `role == siswa`. |
| `Siswa` | `DENY` | `DENY` | `DENY` | `SCOPED` | Hanya `MY_Controller` (render_view 3) | **PARTIAL** — Di Rust guard eksplisit `role == siswa`. |
| `Rapor` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **PARTIAL**. |
| `Bukurapor` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING** (perlu fix SQLi). |
| `Bukuinduk` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` | **WORKING**. |
| `Sekolah`, `Settings` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Useradmin`, `Usersiswa` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `Userguru` | `DENY` | `FULL` | `SCOPED` | `DENY` | `is_admin() \|\| in_group('guru')` (`edit`/`editLogin` sendiri) | **WORKING** — Di Rust pastikan Guru hanya bisa `editLogin` akun miliknya sendiri! |
| `Dbmanager`, `Dbclear`, `Dbconvert` | `DENY` | `FULL` | `DENY` | `DENY` | `is_admin()` | **WORKING**. |
| `MY_Controller` public methods (`simpanKoreksi`, `tandaiKoreksi`, `mark_all`, `simpanNilaiInput`, `get_web_info`) | `VULN`* | `FULL` | `FULL` | `VULN` | **TIDAK ADA ROLE GUARD DI `MY_Controller`!** Karena diwarisi semua controller (termasuk `Siswa`, `Cbtsiswa`, `Migrate`), siswa bisa memanggil `/siswa/simpanNilaiInput` atau `/siswa/get_web_info`! | **CRITICAL VULN** — Di Rust setiap handler terdaftar eksplisit pada router dengan middleware RBAC spesifik. |

---

## 3. Prinsip Desain RBAC pada Implementasi Rust

1. **Explicit Route-Level Middleware (Zero Auto-Routing):** Axum router hanya mendaftarkan endpoint yang sah dengan layer extractor peran (`RequireAdmin`, `RequireAdminOrGuru`, `RequireWaliKelas`, `RequireSiswa`).
2. **Server-Derived Identity:** Tidak ada endpoint siswa/guru yang memercayai `id_siswa` atau `id_guru` dari body/query untuk operasi milik sendiri — selalu berasal dari `AuthenticatedUser` di session server.
3. **Resource Ownership Verification:** Guru yang mengakses Bank Soal, Jadwal, Status, Nilai, Koreksi, atau Rekap wajib diverifikasi bahwa `bank_guru_id == guru.id_guru` atau ia tercatat di `cbt_pengawas` untuk jadwal/ruang/sesi tersebut.
