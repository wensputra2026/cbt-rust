# Fase 2 — Proposal Penambahan Indeks Non-Destruktif (MySQL `cbt`)

> **PENTING:** Dokumen ini adalah **proposal migrasi indeks non-destruktif** sesuai Bagian 6 Master Prompt. **TIDAK ADA perubahan skema yang dijalankan secara otomatis** pada database `cbt` tanpa persetujuan eksplisit pemilik aplikasi. Aplikasi Rust tetap berjalan 100% kompatibel dengan skema 71 tabel asli tanpa mengubah tabel, kolom, maupun Primary Key.

---

## 1. Latar Belakang & Dampak Performa (Target 2.000 Virtual Users)

Dari hasil audit Fase 0 ([database-inventory.md](file:///C:/laragon/www/cbt-rust/docs/database-inventory.md)), 65 dari 71 tabel pada database `cbt` tidak memiliki *secondary index*, menyebabkan *full table scan* pada query yang dieksekusi ribuan kali per menit saat ujian berlangsung:

| Tabel | Volume Data Saat Ini | Query Kritis (Hot Path CBT) | Dampak Tanpa Index |
|---|---|---|---|
| `users` | 628 baris | `WHERE username = ?` (Login 2.000 siswa bersamaan) | Full scan 628 baris per login |
| `users_groups` | 628 baris | `JOIN ON user_id = users.id` | Full scan per login |
| `master_siswa` | 578 baris | `WHERE username = ?` | Full scan per halaman siswa |
| `kelas_siswa` | 878 baris | `WHERE id_tp = ? AND id_smt = ? AND id_siswa = ?` | Full scan per dashboard/CBT |
| `cbt_sesi_siswa` | 560 baris | `WHERE tp_id = ? AND smt_id = ? AND siswa_id = ?` & `ruang_id, sesi_id` | Full scan per konfirmasi/status |
| `cbt_soal` | 2.668 baris (24 MB) | `WHERE bank_id = ? AND tampilkan = 1` | **Full table scan 24 MB** tiap load soal! |
| `log_ujian` | 15.403 baris (9 MB) | `WHERE id_siswa = ? AND id_jadwal = ? AND log_type = 1` | **Full table scan 15.403 baris** tiap pindah soal! |
| `cbt_pengawas` | 415 baris | `WHERE id_jadwal = ? AND id_ruang = ? AND id_sesi = ?` | Full scan per konfirmasi/monitoring |
| `cbt_nomor_peserta` | 524 baris | `WHERE id_siswa = ? AND id_tp = ? AND id_smt = ?` | Full scan per dashboard/cetak |
| `login_attempts` | Dinamis | `WHERE login = ?` | Full scan saat login |

---

## 2. Daftar DDL Usulan (100% Non-Destruktif, Online `ALGORITHM=INPLACE, LOCK=NONE`)

```sql
-- HANYA DIJALANKAN SETELAH BACKUP TERVERIFIKASI & PERSETUJUAN PEMILIK APLIKASI
CREATE INDEX idx_users_username          ON users (username);
CREATE INDEX idx_users_groups_user_id    ON users_groups (user_id, group_id);
CREATE INDEX idx_master_siswa_username   ON master_siswa (username);
CREATE INDEX idx_kelas_siswa_lookup      ON kelas_siswa (id_tp, id_smt, id_siswa, id_kelas);
CREATE INDEX idx_cbt_sesi_siswa_student  ON cbt_sesi_siswa (tp_id, smt_id, siswa_id);
CREATE INDEX idx_cbt_sesi_siswa_room     ON cbt_sesi_siswa (tp_id, smt_id, ruang_id, sesi_id);
CREATE INDEX idx_cbt_soal_bank_tampil    ON cbt_soal (bank_id, tampilkan, jenis, nomor_soal);
CREATE INDEX idx_log_ujian_lookup        ON log_ujian (id_siswa, id_jadwal, log_type);
CREATE INDEX idx_cbt_pengawas_lookup     ON cbt_pengawas (id_jadwal, id_ruang, id_sesi);
CREATE INDEX idx_cbt_nopes_lookup        ON cbt_nomor_peserta (id_tp, id_smt, id_siswa);
CREATE INDEX idx_login_attempts_login    ON login_attempts (login, time);
CREATE INDEX idx_cbt_jadwal_tp_smt_tgl   ON cbt_jadwal (id_tp, id_smt, status, tgl_mulai, tgl_selesai);
```

---

## 3. Analisis Dampak & Rollback Plan

- **Kompatibilitas dengan CI3:** **100% aman** — CodeIgniter 3 tidak terpengaruh oleh penambahan *secondary index* dan justru ikut menikmati percepatan query.
- **Risiko Kehilangan Data:** **Nol** — tidak ada `DROP TABLE`, `DROP COLUMN`, `ALTER COLUMN`, maupun modifikasi baris data.
- **Rollback Plan (Instan):**
```sql
DROP INDEX idx_users_username         ON users;
DROP INDEX idx_users_groups_user_id   ON users_groups;
DROP INDEX idx_master_siswa_username  ON master_siswa;
DROP INDEX idx_kelas_siswa_lookup     ON kelas_siswa;
DROP INDEX idx_cbt_sesi_siswa_student ON cbt_sesi_siswa;
DROP INDEX idx_cbt_sesi_siswa_room    ON cbt_sesi_siswa;
DROP INDEX idx_cbt_soal_bank_tampil   ON cbt_soal;
DROP INDEX idx_log_ujian_lookup       ON log_ujian;
DROP INDEX idx_cbt_pengawas_lookup    ON cbt_pengawas;
DROP INDEX idx_cbt_nopes_lookup       ON cbt_nomor_peserta;
DROP INDEX idx_login_attempts_login   ON login_attempts;
DROP INDEX idx_cbt_jadwal_tp_smt_tgl  ON cbt_jadwal;
```
