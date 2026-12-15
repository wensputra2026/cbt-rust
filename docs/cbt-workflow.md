# CBT Workflow & Engine Specification — Garuda CBT (CodeIgniter 3)

Dokumentasi lengkap alur bisnis CBT end-to-end berdasarkan audit langsung atas `Cbtsiswa.php` (1.856 baris), `Cbtstatus.php` (1.152 baris), `Cbtjadwal.php`, `Cbtbanksoal.php`, `Cbtnilai.php`, `Cbtrekap.php`, `Cbtanalisis.php`, `MY_Controller.php`, `proses_helper.php`, `analisis_helper.php`, serta `views/members/siswa/cbt/{konfirmasi,ujian}.php`.

---

## 1. Alur Persiapan Ujian (Admin & Guru)

```
[1. Jenis Ujian] -> [2. Ruang & Sesi] -> [3. Nomor Peserta] -> [4. Atur Ruang/Sesi Siswa]
        |                                                                  |
        v                                                                  v
[5. Bank Soal + 5 Jenis Soal] -> [6. Jadwal Ujian] -> [7. Alokasi Waktu & Pengawas] -> [8. Token & Aktivasi Peserta]
```

### Detail Aturan Bisnis Persiapan:
1. **Bank Soal (`cbt_bank_soal` & `cbt_soal`):**
   - Mendukung **5 jenis soal**: `1 = Pilihan Ganda (2..5 opsi A-E)`, `2 = Pilihan Ganda Kompleks (checkbox, multi-benar)`, `3 = Menjodohkan (tabel/linker-list matriks)`, `4 = Isian Singkat`, `5 = Esai / Uraian`.
   - Masing-masing jenis memiliki `jml_*` (target jumlah), `tampil_*` (jumlah soal `tampilkan=1` yang dikeluarkan saat ujian), dan `bobot_*` (total bobot 0–100).
   - **Filter Peserta di Bank Soal:**
     - `bank_kelas`: daftar `kelas_id` (serialized/JSON).
     - `bank_level`: tingkat kelas (`level_id`).
     - `soal_agama`: `'-'` atau `'0'` = umum; selain itu (mis. `'Islam'`, `'Kristen'`, `'Katolik'`) = hanya siswa dengan `master_siswa.agama` yang sama.
     - `status_soal = 1`: bank soal siap dijadwalkan.
2. **Jadwal Ujian (`cbt_jadwal`):**
   - Relasi **1:1 dengan `cbt_bank_soal`** (`UNIQUE KEY id_bank_soal (id_bank)`).
   - Syarat pembuatan jadwal (`Cbtjadwal::getBankMapel:262-281`): jumlah soal `tampilkan=1` untuk tiap jenis (`1..5`) **harus sama persis** dengan `tampil_pg`, `tampil_kompleks`, `tampil_jodohkan`, `tampil_isian`, `tampil_esai`.
   - Flag kebijakan jadwal: `tgl_mulai`, `tgl_selesai`, `durasi_ujian` (menit), `jarak` (minimal menit sebelum tombol Selesai aktif), `jam_ke`, `acak_soal`, `acak_opsi`, `token` (wajib token), `reset_login` (kunci perangkat/IP), `pelanggaran` (aktifkan pencatatan pelanggaran), `hasil_tampil` (tampilkan nilai ke siswa), `status` (aktif/nonaktif), `ulang`, `rekap`.
   - Jika Guru menyimpan jadwal, sistem otomatis menambahkan guru ke `cbt_pengawas` untuk ruang & sesi yang memiliki peserta kelas tersebut (`Cbtjadwal.php:298-372`).
   - **Proteksi Hapus Jadwal:** Jadwal yang sudah dikerjakan siswa (`cbt_siswa` > 0) **tidak boleh dihapus** sebelum direkap ke `cbt_rekap_jadwal` (`Cbtjadwal.php:413-418`).
3. **Token Ujian (`cbt_token`):**
   - Panjang **6 huruf kapital A–Z**.
   - Jika `auto = 1`, token otomatis diperbarui saat `selisih_menit(updated, now) >= jarak` **dan** terdapat jadwal ujian hari ini (`$ada_ujian > 0`).

---

## 2. Alur Pengerjaan Ujian Siswa (State Machine)

### Tahap A — Daftar Jadwal Siswa (`GET /cbtsiswa/get_cbt_siswa`)
- Memuat siswa + `cbt_sesi_siswa` (ruang, sesi, nomor peserta) + `cbt_siswa` (riwayat pengerjaan).
- Filter jadwal aktif (`cbt_jadwal.status = 1`, `cbt_bank_soal.status_soal = 1`, `bank_level == kelas.level_id`, `kelas_id IN bank_kelas`, serta cocok `soal_agama`).
- Pengelompokan: `today == tgl_mulai` → `jadwal_today`; `today > tgl_mulai && today <= tgl_selesai` → `jadwal_before`.

### Tahap B — Halaman Konfirmasi (`GET /cbtsiswa/konfirmasi/{id_jadwal}` & `POST /cbtsiswa/validasi_siswa`)
1. Mengecek browser/platform (`user_agent`).
2. Jika `jadwal.reset_login == 1`:
   - Memeriksa `log_ujian (log_type=1)` milik siswa pada jadwal tersebut.
   - Jika `cbt_siswa.reset_izin == 1` (baru diizinkan proktor), sistem memperbarui `log_ujian.{address, agent, device}` ke perangkat saat ini lalu mengembalikan `reset_izin = 0`.
   - Jika perangkat (`address`, `agent`, `device`) tidak cocok dan `reset_izin == 0` → tolak ("Harus meminta reset izin ke pengawas").
3. Pada `POST /cbtsiswa/validasi_siswa`:
   - Verifikasi **Token** (jika `jadwal.token == 1`, bandingkan dengan `cbt_token.token` dan simpan ke session).
   - Verifikasi **Reset Izin / Perangkat**.
   - Verifikasi **Sisa Waktu**: jika `reset_waktu == 0`, hitung `minutes = diff(cbt_siswa.mulai, now)` dan pastikan `minutes < jadwal.durasi_ujian`. Jika `reset_waktu` bernilai `1`, `2`, atau `3`, izinkan masuk.
   - Verifikasi **Ketersediaan Soal** (`COUNT(tampilkan=1) > 0`).

### Tahap C — Inisialisasi Ujian (`GET /cbtsiswa/penilaian/{id_jadwal}` → `POST /cbtsiswa/validasi_jadwal`)
1. Validasi ulang: perangkat, keberadaan jadwal, token session, `jadwal.status == 1`, rentang tanggal (`tgl_mulai <= today <= tgl_selesai`), keberadaan bank & soal, kecocokan kelas & agama, **rentang jam sesi** (`sesi.waktu_mulai <= now <= sesi.waktu_akhir`, mendukung sesi lewat tengah malam), izin login, sisa waktu, dan belum selesai (`cbt_siswa.selesai == ''`).
2. Jika `reset_waktu` aktif:
   - `1` atau `3` → reset `lama_ujian = '00:00:00'`, `mulai = NOW()`, `reset_waktu = 0`.
   - `2` (lanjut dari sisa waktu) → mundurkan `mulai = NOW() - lama_ujian`, `reset_waktu = 0`.
3. **Inisialisasi Antrean Soal (`createQueueNumber()`):**
   - Filter soal `tampilkan = 1`, urutkan per `(jenis, nomor_soal)`.
   - Jika `jadwal.acak_soal == 1`, acak `no_soal_alias` (`1..N`).
   - Untuk soal PG (`jenis = 1`), jika `jadwal.acak_opsi == 1`, acak pemetaan `opsi_alias_a..e` sesuai jumlah `bank.opsi` (`2..5`).
   - Hitung `point_soal = round(bobot_jenis / tampil_jenis, 2)`.
   - Simpan ke `cbt_siswa` (`status = 1`, `mulai = NOW()`, `lama_ujian = '00:00:00'`, `jawaban = JSON`, `nilai = '[]'`, `nilai_input = '{}'`), serta tulis `log_ujian (log_type = 1, 'Memulai Ujian')`.

### Tahap D — Pengambilan Soal & Navigasi (`POST /cbtsiswa/loadNomorSoal`)
- Memuat 1 soal berdasarkan `no_soal_alias == nomor`.
- Menghitung `elapsed = diff(mulai, now)` dan memperbarui `cbt_siswa.lama_ujian`.
- Mengembalikan konten soal, opsi yang telah di-remap & diurutkan per `valAlias`, status modal daftar nomor soal (terjawab/belum), daftar play count media audio/video (`save_played`), `durasi`, `jarak` (timer minimum sebelum tombol Selesai muncul), dan jumlah terjawab.

### Tahap E — Penyimpanan Jawaban & Reconnect (`POST /cbtsiswa/saveJawaban`)
- Dipicu saat siswa berpindah soal (Next/Prev/Daftar Soal) jika `jawabanBaru !== jawabanSiswa`, atau saat timer client habis (`isOver`).
- Menyimpan jawaban per tipe ke elemen JSON `cbt_siswa.jawaban`:
  - `jenis 1 (PG)`: `jawaban_siswa` (huruf asli A–E) + `jawaban_alias` (huruf tampilan acak).
  - `jenis 2 (PGK)`: JSON array huruf terpilih (dibatasi `max_jawaban`).
  - `jenis 3 (Menjodohkan)`: JSON matriks/links dari `linker-list.js`.
  - `jenis 4 (Isian)`: teks jawaban singkat.
  - `jenis 5 (Esai)`: HTML dari Summernote.
- **Catatan Kelemahan CI3 pada Autosave & Reconnect:**
  - Di CI3, jawaban hanya dikirim saat pindah soal (belum ada debounced autosave periodik saat mengetik esai/memilih opsi), sehingga jika koneksi terputus sebelum klik Next/Prev, jawaban soal aktif bisa hilang.
  - Read-modify-write kolom JSON besar `cbt_siswa.jawaban` tanpa transaksi `FOR UPDATE` rentan *lost update*.
  - Di Rust: tambahkan debounced autosave + queue retry saat offline/reconnect + transaksi row lock / penyimpanan atomik sambil mempertahankan format kompatibel `cbt_siswa.jawaban`.

### Tahap F — Anti-Cheat & Pelanggaran (`ujian.php:1272-1650`, `Cbtsiswa::hitung_pelanggaran`, `Cbtsiswa::leavecbt`)
- **Kontrol Global Admin:** `setting.anti_cheat_active` (disinkronkan tiap 10 detik via `GET /cbtsiswa/status_anticheat` dan pada respons `saveJawaban`).
- **Klasifikasi Pelanggaran di Client (`ujian.php`):**
  - `berat`: `visibilitychange` (`document.hidden`) atau `window.blur` (>850 ms di luar modal/navigasi). Jika `jadwal.reset_login == 1`, memanggil `cbtsiswa/leavecbt` (menandai `log_ujian.agent = 'illegal agent'`, `reset_izin = 0`) lalu memaksa logout!
  - `sedang`: keluar dari mode fullscreen (`fullscreenchange`).
  - `ringan`: klik kanan (`contextmenu`), `copy`/`cut`/`paste`, shortcut (`Ctrl+C/X/V/U/S/P/T/N/W`, `F12`, `Ctrl+Shift+I/J/C`).
- Alarm sirene (Web Audio dual oscillator + WAV fallback + vibrasi 25 detik) dibunyikan di browser siswa.
- Jumlah pelanggaran disimpan ke `cbt_siswa.pelanggaran` sebagai JSON `{"ringan": N, "sedang": N, "berat": N}` dan dapat digunakan untuk **pengurangan poin** di `Cbtnilai::save_pengurangan`.
- **Kebijakan Wajib di Rust (Sesuai Master Prompt Bagian 9):** Jangan bergantung hanya pada sinyal JS browser; jangan otomatis menggugurkan nilai/attempt siswa hanya dari satu event blur/fullscreen palsu — catat sebagai audit sinyal pelanggaran + hormati sakelar global & konfigurasi `reset_login` proktor.

### Tahap G — Penyelesaian Ujian (`POST /cbtsiswa/selesaiUjian`)
- Di UI (`ujian.php:1066`): tombol Selesai hanya aktif setelah `elapsed >= jadwal.jarak` menit **dan** seluruh soal terjawab (`soalTotal === soalTerjawab`).
- Di server: update `cbt_siswa.selesai = NOW()`, `status = 2`, tulis `log_ujian (log_type = 2, 'Menyelesaikan Ujian')`.
- **Celah CI3 yang wajib diperbaiki di Rust:** Pencegahan pengiriman ganda (idempotent check jika `status == 2`), penolakan `saveJawaban` setelah `status == 2` atau timer habis + grace period server.

---

## 3. Pengawasan & Aksi Proktor (`Cbtstatus`)

| Aksi | Endpoint CI3 | Efek pada Database |
|---|---|---|
| **Reset Izin** | `POST /cbtstatus/applyAction` (`reset`) | `cbt_siswa.reset_izin = 1` (mengizinkan siswa pindah perangkat/login ulang saat `reset_login=1`). |
| **Reset Waktu** | `POST /cbtstatus/resetTimer` | `reset=1` atau `3` → `lama_ujian='00:00:00'`, `reset_waktu=1/3` (ulang waktu penuh). `reset=2` → `reset_waktu=2` (lanjut dari sisa waktu terakhir). |
| **Selesai Paksa** | `POST /cbtstatus/applyAction` (`force`) | `cbt_siswa.status = 2`, `selesai = NOW()`, `reset_waktu = 3`, tambah `log_ujian (log_type=2)`. |
| **Ulangi Ujian** | `POST /cbtstatus/applyAction` (`ulang`) | Menghapus baris pada `log_ujian`, `cbt_siswa`, dan `cbt_rekap_siswa` untuk `(id_jadwal, id_siswa)` agar siswa bisa mulai baru. |
| **Toggle Anti-Cheat Global** | `POST /cbtstatus/toggle_anticheat` | `UPDATE setting SET anti_cheat_active = 0/1`. |

---

## 4. Rumus Penilaian, Koreksi, Rekap, & Analisis Butir Soal

### 4.1 Kalkulasi Nilai Otomatis & Koreksi (`MY_Controller::olah_nilai` & `helpers/proses_helper.php`)
- **Bobot per jenis soal:** `bobot_pg`, `bobot_kompleks`, `bobot_jodohkan`, `bobot_isian`, `bobot_esai` (total bobot = `bobot_pg + bobot_kompleks + bobot_jodohkan + bobot_isian + bobot_esai`).
- **Prioritas skor per soal (`todo.txt` & `MY_Controller.php`):**
  - `nilai_asli`: skor otomatis dari pencocokan `jawaban_siswa` vs `jawaban_benar`:
    - **PG (`1`)**: cocok exact (case-insensitive) → `point_soal` penuh, salah → `0`.
    - **PG Kompleks (`2`)**: proporsional terhadap jumlah opsi benar yang dipilih vs kunci.
    - **Menjodohkan (`3`)**: proporsional terhadap jumlah pasangan tautan yang benar (`processJodohkanLinks`).
    - **Isian Singkat (`4`)**: kecocokan string (trimmed/case-insensitive), bisa dikoreksi manual.
    - **Esai (`5`)**: default `0` atau dikoreksi manual oleh guru.
  - `nilai_koreksi`: nilai input manual guru pada `cbt_siswa.nilai`. Jika `nilai_koreksi != 0`, maka `skor_jawaban = nilai_koreksi`; jika `0`, gunakan `nilai_asli`.
  - Input nilai rekap manual per jenis (`simpanNilaiInput`) disimpan pada `cbt_siswa.nilai_input` (`kompleks_nilai`, `jodohkan_nilai`, `isian_nilai`, `essai_nilai`, `dikoreksi`).
  - **Pengurangan Nilai Pelanggaran:** Dikelola pada `cbt_siswa.pelanggaran` & `cbt_rekap_siswa.pelanggaran` (`Cbtnilai::save_pengurangan`).
  - **Konversi Nilai (Opsional di Tampilan):** Linear scaling dari rentang aktual `[xa, xb]` ke rentang target `[ya, yb]`.
- **Filter Mapel Pilihan & Agama pada Daftar Nilai (`MY_Controller.php:678-693`):**
  - Jika `soal_agama` khusus, siswa beda agama yang belum ikut ujian tidak dimasukkan ke daftar nilai.
  - Jika mapel bukan kelompok `'-'`, `'A'`, `'B'` dan siswa memiliki `mapel_pilihan`, hanya siswa yang memilih mapel tersebut (atau sudah terlanjur ikut) yang tampil.

### 4.2 Rekapitulasi (`Cbtrekap`)
- Menyalin seluruh metadata jadwal, bank soal, butir soal 5 tipe, dan pengawas ke `cbt_rekap_jadwal`, serta seluruh data peserta/jawaban/nilai/pelanggaran ke `cbt_rekap_siswa`.
- Memungkinkan jadwal & data `cbt_siswa` lama dihapus/dibersihkan tanpa menghilangkan histori nilai & analisis.

### 4.3 Analisis Butir Soal (`Cbtanalisis::analisis` & `helpers/analisis_helper.php`)
Berjalan pada soal PG dari jadwal yang sudah direkap (`cbt_rekap_jadwal` + `cbt_rekap_siswa`):
- **Kelompok Atas & Bawah:** 27% skor tertinggi (`ceil(0.27 * N)`) dan 27% skor terendah.
- **Tingkat Kesulitan ($P$):** `totalCorrect / N` (`>= 0.70` Mudah, `0.30–0.69` Sedang, `< 0.30` Sulit).
- **Daya Pembeda ($D$):** `upperCorrect/N_upper - lowerCorrect/N_lower` (`>= 0.70` Sangat Baik, `0.40–0.69` Baik, `0.20–0.39` Cukup, `< 0.20` Jelek).
- **Validitas (Korelasi Biserial $r$):** `(meanCorrect - meanTotal) / stdDevTotal * sqrt(p * q)` (`>= 0.70` Sangat Valid, `0.30–0.69` Valid, `< 0.30` Tidak Valid).
- **Analisis Distraktor (IKD):** Proporsi pemilih tiap opsi `A..E` pada kelompok atas, bawah, dan total.
- **Reliabilitas Instrumen:** **Alpha Cronbach** dan **KR-20** (`>= 0.90` Sangat Tinggi s.d. `< 0.50` Tidak Dapat Diterima).

---

## 5. Daftar Celah Keamanan CBT CI3 yang WAJIB Diperbaiki pada Engine Rust

| No | Masalah di CI3 | Solusi Wajib pada Engine CBT Rust |
|---|---|---|
| 1 | `validasi_jadwal` membocorkan `jawaban_benar` & `bank->soal->jawaban` ke browser | DTO respons Rust (`StudentQuestionDto`) secara tipe **tidak memiliki field kunci jawaban**. |
| 2 | `loadNomorSoal` mengirim `tabel` kunci menjodohkan | Kirim hanya header kolom & label baris kiri + matriks kosong/jawaban siswa. |
| 3 | `id_siswa` diambil dari `POST`/`GET` (IDOR) | Ambil `siswa_id` eksklusif dari session terverifikasi. |
| 4 | Bug `$curr_address = $support_info['status']` (boolean `true`) di `loadNomorSoal` | Bandingkan device fingerprint/session token server-side (`attempt_session_id` aktif tunggal per attempt) + IP/UA yang benar. |
| 5 | Validasi timer dikomentari di `loadNomorSoal` & absen di `saveJawaban` | **Server-authoritative timer:** hitung `deadline = mulai + durasi_ujian` (disesuaikan `reset_waktu`); tolak `saveJawaban` jika lewat deadline (+ grace period 10 detik) atau `status == 2`. |
| 6 | Read-modify-write JSON `cbt_siswa.jawaban` tanpa lock | Gunakan transaksi SQLx dengan `SELECT ... FOR UPDATE` (atau cache Redis + flush atomik terurut) agar tidak pernah terjadi *lost update* pada 2.000 concurrent users. |
| 7 | Token dibuat dengan `mt_rand()` (tidak kriptografis) | Gunakan CSPRNG (`rand::rngs::OsRng`). |
| 8 | Tidak ada pencegahan pengiriman ganda di `selesaiUjian` | `UPDATE cbt_siswa SET status=2, selesai=NOW() WHERE id_cbt_siswa=? AND status=1` (atomic compare-and-swap). |
