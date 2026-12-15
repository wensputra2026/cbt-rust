use crate::docx_parser::{DocxGuruRow, DocxJurusanRow, DocxMapelRow};
use crate::error::{AppError, AppResult};
use axum::extract::Multipart;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use cbt_shared::cbt_eval::{AnalisisSummary, NilaiSiswaRow, RekapJadwalRow, RekapSiswaRow};
use cbt_shared::master::SiswaListRow;
use cbt_shared::school_extra::RaporNilaiAkhirRow;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook};
use std::io::Cursor;

pub const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[derive(Debug, Clone)]
pub struct ExcelSiswaRow {
    pub nisn: String,
    pub nis: String,
    pub nama: String,
    pub jenis_kelamin: String,
    pub username: String,
    pub password: String,
    pub kelas_awal: i32,
    pub tahun_masuk: Option<String>,
    pub sekolah_asal: Option<String>,
    pub tempat_lahir: Option<String>,
    pub tanggal_lahir: Option<String>,
    pub agama: Option<String>,
    pub hp: Option<String>,
    pub email: Option<String>,
    pub alamat: Option<String>,
    pub nama_ayah: Option<String>,
    pub nama_ibu: Option<String>,
    pub nama_wali: Option<String>,
}

pub fn xlsx_response(filename: &str, bytes: Vec<u8>) -> Response {
    let safe_name: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, XLSX_MIME.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{safe_name}\""),
            ),
        ],
        bytes,
    )
        .into_response()
}

pub async fn extract_excel_upload(mut multipart: Multipart) -> AppResult<(String, Vec<u8>, Option<i32>)> {
    let mut filename = String::new();
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut id_kelas: Option<i32> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Gagal membaca multipart Excel: {e}")))?
    {
        let name = field.name().unwrap_or("").to_string();
        if name == "id_kelas" {
            if let Ok(txt) = field.text().await {
                if let Ok(k) = txt.trim().parse::<i32>() {
                    if k > 0 {
                        id_kelas = Some(k);
                    }
                }
            }
        } else if name == "file" || name == "upload_file" || file_bytes.is_none() {
            if let Some(fname) = field.file_name() {
                filename = fname.to_string();
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Gagal membaca berkas Excel: {e}")))?;
            if !data.is_empty() {
                file_bytes = Some(data.to_vec());
            }
        }
    }

    let bytes = file_bytes
        .ok_or_else(|| AppError::BadRequest("Berkas Excel (.xlsx / .xls) wajib diunggah.".into()))?;
    if bytes.len() > 20 * 1024 * 1024 {
        return Err(AppError::BadRequest(
            "Ukuran file Excel melebihi batas maksimal 20 MB.".into(),
        ));
    }
    let is_zip = bytes.len() >= 4 && &bytes[0..2] == b"PK";
    let is_ole = bytes.len() >= 8 && &bytes[0..4] == b"\xD0\xCF\x11\xE0";
    if !is_zip && !is_ole {
        return Err(AppError::BadRequest(
            "Format berkas tidak valid. Harap unggah file Microsoft Excel (.xlsx atau .xls).".into(),
        ));
    }
    if filename.is_empty() {
        filename = "import.xlsx".into();
    }
    Ok((filename, bytes, id_kelas))
}

fn cell_to_clean_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract().abs() < 1e-9 && f.abs() < 1e15 {
                format!("{}", *f as i64)
            } else {
                f.to_string()
            }
        }
        Data::Bool(b) => if *b { "1" } else { "0" }.to_string(),
        Data::DateTime(dt) => dt.to_string(),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
        Data::Error(_) => String::new(),
    }
}

fn col_str(row: &[Data], idx: usize) -> String {
    row.get(idx).map(cell_to_clean_string).unwrap_or_default()
}

fn col_opt(row: &[Data], idx: usize) -> Option<String> {
    let s = col_str(row, idx);
    (!s.is_empty()).then_some(s)
}

const MAX_XLSX_UNCOMPRESSED_BYTES: u64 = 50 * 1024 * 1024;

fn read_first_sheet_rows(bytes: &[u8]) -> Result<Vec<Vec<Data>>, String> {
    // HIGH-09: Cek total ukuran tidak terkompresi jika file berbentuk ZIP (.xlsx) untuk mencegah ZIP bomb.
    if bytes.starts_with(b"PK") {
        let mut z = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|_| "File bukan arsip Excel (.xlsx) yang valid.".to_string())?;
        let mut total_size: u64 = 0;
        for i in 0..z.len() {
            let entry = z
                .by_index(i)
                .map_err(|_| "Entri arsip .xlsx rusak.".to_string())?;
            total_size = total_size.saturating_add(entry.size());
            if total_size > MAX_XLSX_UNCOMPRESSED_BYTES {
                return Err(
                    "Ukuran konten Excel tidak terkompresi melebihi batas aman (50 MB)."
                        .to_string(),
                );
            }
        }
    }
    let cursor = Cursor::new(bytes.to_vec());
    let mut wb = open_workbook_auto_from_rs(cursor)
        .map_err(|e| format!("Gagal membuka file Excel: {e}"))?;
    let sheet_name = wb
        .sheet_names()
        .first()
        .cloned()
        .ok_or_else(|| "Workbook Excel tidak memiliki worksheet.".to_string())?;
    let range = wb
        .worksheet_range(&sheet_name)
        .map_err(|e| format!("Gagal membaca worksheet '{sheet_name}': {e}"))?;
    Ok(range.rows().map(|r| r.to_vec()).collect())
}

/// Parsing `format_mapel.xlsx` (`No | Mata Pelajaran | Kode`)
pub fn parse_mapel_excel(bytes: &[u8]) -> Result<Vec<DocxMapelRow>, String> {
    let rows = read_first_sheet_rows(bytes)?;
    let mut out = Vec::new();
    for r in rows.into_iter().skip(1) {
        let nama = col_str(&r, 1);
        let kode = col_str(&r, 2);
        if !nama.is_empty() && !kode.is_empty() {
            out.push(DocxMapelRow {
                nama_mapel: nama,
                kode,
            });
        }
    }
    Ok(out)
}

/// Parsing `format_jurusan.xlsx` (`No | Nama Jurusan | Kode Jurusan`)
pub fn parse_jurusan_excel(bytes: &[u8]) -> Result<Vec<DocxJurusanRow>, String> {
    let rows = read_first_sheet_rows(bytes)?;
    let mut out = Vec::new();
    for r in rows.into_iter().skip(1) {
        let nama = col_str(&r, 1);
        let kode = col_str(&r, 2);
        if !nama.is_empty() && !kode.is_empty() {
            out.push(DocxJurusanRow {
                nama_jurusan: nama,
                kode_jurusan: kode,
            });
        }
    }
    Ok(out)
}

/// Parsing `format_guru.xlsx` (`No | Nama | NIP | Kode | Username | Password`)
pub fn parse_guru_excel(bytes: &[u8]) -> Result<Vec<DocxGuruRow>, String> {
    let rows = read_first_sheet_rows(bytes)?;
    let mut out = Vec::new();
    for r in rows.into_iter().skip(1) {
        let nama = col_str(&r, 1);
        let nip = col_str(&r, 2);
        let kode = col_str(&r, 3);
        let username = col_str(&r, 4);
        let password = col_str(&r, 5);
        if !nama.is_empty() && !username.is_empty() {
            let final_pw = if password.is_empty() {
                username.clone()
            } else {
                password
            };
            out.push(DocxGuruRow {
                nama_guru: nama,
                nip,
                kode_guru: kode,
                username,
                password: final_pw,
            });
        }
    }
    Ok(out)
}

/// Parsing `format_siswa.xlsx` (0=NO, 1=NISN, 2=NIS, 3=NAMA, 4=JK, 5=USERNAME, 6=PASSWORD, 7=KELAS_AWAL, 8=TAHUN_MASUK, ...)
pub fn parse_siswa_excel(bytes: &[u8]) -> Result<Vec<ExcelSiswaRow>, String> {
    let rows = read_first_sheet_rows(bytes)?;
    let mut out = Vec::new();
    for r in rows.into_iter().skip(1) {
        let nisn = col_str(&r, 1);
        let nis = col_str(&r, 2);
        let nama = col_str(&r, 3);
        if nama.is_empty() || (nis.is_empty() && nisn.is_empty()) {
            continue;
        }
        let jk_raw = col_str(&r, 4).to_ascii_uppercase();
        let jenis_kelamin = if jk_raw.starts_with('P') {
            "P".into()
        } else {
            "L".into()
        };
        let username = {
            let u = col_str(&r, 5);
            if !u.is_empty() {
                u
            } else if !nisn.is_empty() {
                nisn.clone()
            } else {
                nis.clone()
            }
        };
        let password = {
            let p = col_str(&r, 6);
            if !p.is_empty() {
                p
            } else {
                username.clone()
            }
        };
        let kelas_awal = col_str(&r, 7)
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<i32>()
            .unwrap_or(10);

        out.push(ExcelSiswaRow {
            nisn: if nisn.is_empty() { nis.clone() } else { nisn },
            nis: if nis.is_empty() { username.clone() } else { nis },
            nama,
            jenis_kelamin,
            username,
            password,
            kelas_awal,
            tahun_masuk: col_opt(&r, 8),
            sekolah_asal: col_opt(&r, 9),
            tempat_lahir: col_opt(&r, 10),
            tanggal_lahir: col_opt(&r, 11),
            agama: col_opt(&r, 12),
            hp: col_opt(&r, 13),
            email: col_opt(&r, 14),
            alamat: col_opt(&r, 17),
            nama_ayah: col_opt(&r, 25),
            nama_ibu: col_opt(&r, 31),
            nama_wali: col_opt(&r, 37),
        });
    }
    Ok(out)
}

// === STYLED EXCEL (.XLSX) WORKBOOK EXPORTERS ===

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1D4ED8))
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin)
}

fn title_format() -> Format {
    Format::new().set_bold().set_font_size(13)
}

fn cell_format() -> Format {
    Format::new().set_border(FormatBorder::Thin)
}

fn num_format() -> Format {
    Format::new()
        .set_border(FormatBorder::Thin)
        .set_num_format("0.00")
}

fn sanitize_sheet_name(raw: &str, fallback_idx: usize) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':'))
        .collect::<String>()
        .trim()
        .to_string();
    let base = if cleaned.is_empty() {
        format!("Sheet_{fallback_idx}")
    } else {
        cleaned
    };
    base.chars().take(31).collect()
}

pub fn build_nilai_cbt_xlsx(rows: &[NilaiSiswaRow], title: &str) -> Result<Vec<u8>, String> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let _ = ws.set_name("Hasil Ujian CBT");
    let hdr = header_format();
    let cf = cell_format();
    let nf = num_format();
    let tf = title_format();

    let _ = ws.write_string_with_format(0, 0, title, &tf);
    let cols = [
        "No",
        "No Peserta",
        "NIS",
        "Nama Siswa",
        "Kelas",
        "Mulai",
        "Selesai",
        "PG Benar",
        "Nilai PG",
        "Kompleks",
        "Jodohkan",
        "Isian",
        "Esai",
        "Potongan",
        "Total Skor",
        "Status Koreksi",
    ];
    for (ci, c) in cols.iter().enumerate() {
        let _ = ws.write_string_with_format(2, ci as u16, *c, &hdr);
    }

    for (idx, r) in rows.iter().enumerate() {
        let row = (idx + 3) as u32;
        let _ = ws.write_number_with_format(row, 0, (idx + 1) as f64, &cf);
        let _ = ws.write_string_with_format(row, 1, &r.nomor_peserta, &cf);
        let _ = ws.write_string_with_format(row, 2, &r.nis, &cf);
        let _ = ws.write_string_with_format(row, 3, &r.nama, &cf);
        let _ = ws.write_string_with_format(row, 4, &r.nama_kelas, &cf);
        let _ = ws.write_string_with_format(row, 5, &r.mulai, &cf);
        let _ = ws.write_string_with_format(row, 6, &r.selesai, &cf);
        let _ = ws.write_number_with_format(row, 7, f64::from(r.pg_benar), &cf);
        let _ = ws.write_number_with_format(row, 8, r.pg_nilai, &nf);
        let _ = ws.write_number_with_format(row, 9, r.kompleks_nilai, &nf);
        let _ = ws.write_number_with_format(row, 10, r.jodohkan_nilai, &nf);
        let _ = ws.write_number_with_format(row, 11, r.isian_nilai, &nf);
        let _ = ws.write_number_with_format(row, 12, r.essai_nilai, &nf);
        let _ = ws.write_number_with_format(row, 13, r.potongan, &nf);
        let _ = ws.write_number_with_format(row, 14, r.skor_total, &nf);
        let _ = ws.write_string_with_format(
            row,
            15,
            if r.dikoreksi { "Dikoreksi" } else { "Belum" },
            &cf,
        );
    }
    ws.autofit();
    wb.save_to_buffer()
        .map_err(|e| format!("Gagal menyusun file Excel: {e}"))
}

pub fn build_rekap_single_xlsx(
    meta: &RekapJadwalRow,
    rows: &[RekapSiswaRow],
) -> Result<Vec<u8>, String> {
    build_rekap_all_xlsx(&[(meta.clone(), rows.to_vec())])
}

pub fn build_rekap_all_xlsx(
    sheets: &[(RekapJadwalRow, Vec<RekapSiswaRow>)],
) -> Result<Vec<u8>, String> {
    let mut wb = Workbook::new();
    let hdr = header_format();
    let cf = cell_format();
    let nf = num_format();
    let tf = title_format();

    // Sheet 1: Ringkasan seluruh jadwal rekap
    {
        let ws = wb.add_worksheet();
        let _ = ws.set_name("Ringkasan Rekap");
        let _ = ws.write_string_with_format(0, 0, "REKAPITULASI NILAI UJIAN CBT", &tf);
        for (ci, c) in [
            "No",
            "ID Jadwal",
            "Kode Bank",
            "Jenis",
            "Mata Pelajaran",
            "Guru",
            "Tanggal",
            "Level",
            "Peserta Direkap",
        ]
        .iter()
        .enumerate()
        {
            let _ = ws.write_string_with_format(2, ci as u16, *c, &hdr);
        }
        for (i, (m, _)) in sheets.iter().enumerate() {
            let r = (i + 3) as u32;
            let _ = ws.write_number_with_format(r, 0, (i + 1) as f64, &cf);
            let _ = ws.write_number_with_format(r, 1, f64::from(m.id_jadwal), &cf);
            let _ = ws.write_string_with_format(r, 2, &m.kode_bank, &cf);
            let _ = ws.write_string_with_format(r, 3, &m.kode_jenis, &cf);
            let _ = ws.write_string_with_format(r, 4, &m.nama_mapel, &cf);
            let _ = ws.write_string_with_format(r, 5, &m.nama_guru, &cf);
            let _ = ws.write_string_with_format(r, 6, &m.tgl_mulai, &cf);
            let _ = ws.write_number_with_format(r, 7, f64::from(m.level_bank), &cf);
            let _ = ws.write_number_with_format(r, 8, m.jumlah_rekap_siswa as f64, &cf);
        }
        ws.autofit();
    }

    // Sheet per jadwal rekap
    for (idx, (m, srows)) in sheets.iter().enumerate() {
        let ws = wb.add_worksheet();
        let sname = sanitize_sheet_name(&format!("{}_{}", m.id_jadwal, m.kode_bank), idx + 1);
        let _ = ws.set_name(&sname);
        let _ = ws.write_string_with_format(
            0,
            0,
            &format!("{} — {} ({})", m.kode_bank, m.nama_mapel, m.tgl_mulai),
            &tf,
        );
        for (ci, c) in [
            "No",
            "No Peserta",
            "Nama Siswa",
            "Kelas",
            "Mulai",
            "Selesai",
            "Durasi",
            "PG Benar",
            "Nilai Esai",
            "Total Skor",
        ]
        .iter()
        .enumerate()
        {
            let _ = ws.write_string_with_format(2, ci as u16, *c, &hdr);
        }
        for (si, sr) in srows.iter().enumerate() {
            let row = (si + 3) as u32;
            let _ = ws.write_number_with_format(row, 0, (si + 1) as f64, &cf);
            let _ = ws.write_string_with_format(row, 1, &sr.no_peserta, &cf);
            let _ = ws.write_string_with_format(row, 2, &sr.nama_siswa, &cf);
            let _ = ws.write_string_with_format(row, 3, &sr.kelas, &cf);
            let _ = ws.write_string_with_format(row, 4, &sr.mulai, &cf);
            let _ = ws.write_string_with_format(row, 5, &sr.selesai, &cf);
            let _ = ws.write_string_with_format(row, 6, &sr.lama_ujian, &cf);
            let _ = ws.write_number_with_format(row, 7, f64::from(sr.pg_benar), &cf);
            let _ = ws.write_number_with_format(row, 8, sr.essai_nilai, &nf);
            let _ = ws.write_number_with_format(row, 9, sr.skor_total, &nf);
        }
        ws.autofit();
    }

    wb.save_to_buffer()
        .map_err(|e| format!("Gagal menyusun workbook rekap Excel: {e}"))
}

pub fn build_analisis_xlsx(sum: &AnalisisSummary) -> Result<Vec<u8>, String> {
    let mut wb = Workbook::new();
    let hdr = header_format();
    let cf = cell_format();
    let nf = num_format();
    let tf = title_format();

    {
        let ws = wb.add_worksheet();
        let _ = ws.set_name("Ringkasan Psikometrik");
        let _ = ws.write_string_with_format(
            0,
            0,
            &format!("ANALISIS BUTIR SOAL — {} ({})", sum.bank_kode, sum.nama_mapel),
            &tf,
        );
        let pairs = [
            ("Total Peserta", sum.total_peserta.to_string()),
            ("Total Soal PG", sum.total_soal_pg.to_string()),
            ("Rata-Rata", format!("{:.2}", sum.rata_rata)),
            ("Skor Tertinggi", format!("{:.2}", sum.skor_tertinggi)),
            ("Skor Terendah", format!("{:.2}", sum.skor_terendah)),
            ("Standar Deviasi", format!("{:.3}", sum.std_deviasi)),
            ("Reliabilitas KR-20", format!("{:.4}", sum.kr20)),
            ("Alpha Cronbach", format!("{:.4}", sum.alpha_cronbach)),
        ];
        let _ = ws.write_string_with_format(2, 0, "Metrik", &hdr);
        let _ = ws.write_string_with_format(2, 1, "Nilai", &hdr);
        for (i, (k, v)) in pairs.iter().enumerate() {
            let r = (i + 3) as u32;
            let _ = ws.write_string_with_format(r, 0, *k, &cf);
            let _ = ws.write_string_with_format(r, 1, v, &cf);
        }
        ws.autofit();
    }

    {
        let ws = wb.add_worksheet();
        let _ = ws.set_name("Detail Butir Soal");
        for (ci, c) in [
            "No Soal",
            "Kunci",
            "Peserta",
            "Benar",
            "Tingkat Kesukaran (P)",
            "Kategori P",
            "Daya Beda (D)",
            "Kategori D",
            "Point Biserial (r)",
            "Distribusi Opsi",
            "Cuplikan Soal",
        ]
        .iter()
        .enumerate()
        {
            let _ = ws.write_string_with_format(0, ci as u16, *c, &hdr);
        }
        for (i, it) in sum.items.iter().enumerate() {
            let r = (i + 1) as u32;
            let dist = it
                .distribusi
                .iter()
                .map(|d| format!("{}:{}", d.label, d.count))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = ws.write_number_with_format(r, 0, f64::from(it.nomor_soal), &cf);
            let _ = ws.write_string_with_format(r, 1, &it.kunci, &cf);
            let _ = ws.write_number_with_format(r, 2, it.jumlah_peserta as f64, &cf);
            let _ = ws.write_number_with_format(r, 3, it.jumlah_benar as f64, &cf);
            let _ = ws.write_number_with_format(r, 4, it.tingkat_kesukaran, &nf);
            let _ = ws.write_string_with_format(r, 5, &it.kategori_kesukaran, &cf);
            let _ = ws.write_number_with_format(r, 6, it.daya_beda, &nf);
            let _ = ws.write_string_with_format(r, 7, &it.kategori_daya_beda, &cf);
            let _ = ws.write_number_with_format(r, 8, it.point_biserial, &nf);
            let _ = ws.write_string_with_format(r, 9, &dist, &cf);
            let _ = ws.write_string_with_format(r, 10, &it.soal_preview, &cf);
        }
        ws.autofit();
    }

    wb.save_to_buffer()
        .map_err(|e| format!("Gagal menyusun file Excel analisis: {e}"))
}

pub fn build_rapor_legger_xlsx(rows: &[RaporNilaiAkhirRow]) -> Result<Vec<u8>, String> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let _ = ws.set_name("Legger Rapor");
    let hdr = header_format();
    let cf = cell_format();
    let tf = title_format();

    let _ = ws.write_string_with_format(0, 0, "LEGGER NILAI RAPOR SISWA", &tf);
    for (ci, c) in [
        "No",
        "NIS",
        "Nama Siswa",
        "Kelas",
        "Mata Pelajaran",
        "Nilai Pengetahuan",
        "Nilai Akhir",
        "Predikat",
    ]
    .iter()
    .enumerate()
    {
        let _ = ws.write_string_with_format(2, ci as u16, *c, &hdr);
    }
    for (i, r) in rows.iter().enumerate() {
        let row = (i + 3) as u32;
        let _ = ws.write_number_with_format(row, 0, (i + 1) as f64, &cf);
        let _ = ws.write_string_with_format(row, 1, &r.nis, &cf);
        let _ = ws.write_string_with_format(row, 2, &r.nama_siswa, &cf);
        let _ = ws.write_string_with_format(row, 3, &r.nama_kelas, &cf);
        let _ = ws.write_string_with_format(row, 4, &r.nama_mapel, &cf);
        let _ = ws.write_number_with_format(row, 5, f64::from(r.nilai), &cf);
        let _ = ws.write_number_with_format(row, 6, f64::from(r.akhir), &cf);
        let _ = ws.write_string_with_format(row, 7, &r.predikat, &cf);
    }
    ws.autofit();
    wb.save_to_buffer()
        .map_err(|e| format!("Gagal menyusun file Excel legger rapor: {e}"))
}

pub fn build_siswa_list_xlsx(rows: &[SiswaListRow]) -> Result<Vec<u8>, String> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let _ = ws.set_name("Data Siswa");
    let hdr = header_format();
    let cf = cell_format();
    let tf = title_format();

    let _ = ws.write_string_with_format(0, 0, "DAFTAR PESERTA DIDIK AKTIF", &tf);
    for (ci, c) in [
        "No",
        "NIS",
        "NISN",
        "Nama Lengkap",
        "L/P",
        "Kelas",
        "Agama",
        "Username",
        "No HP",
        "Tahun Masuk",
    ]
    .iter()
    .enumerate()
    {
        let _ = ws.write_string_with_format(2, ci as u16, *c, &hdr);
    }
    for (i, s) in rows.iter().enumerate() {
        let row = (i + 3) as u32;
        let _ = ws.write_number_with_format(row, 0, (i + 1) as f64, &cf);
        let _ = ws.write_string_with_format(row, 1, &s.nis, &cf);
        let _ = ws.write_string_with_format(row, 2, &s.nisn, &cf);
        let _ = ws.write_string_with_format(row, 3, &s.nama, &cf);
        let _ = ws.write_string_with_format(row, 4, s.jenis_kelamin.as_deref().unwrap_or("-"), &cf);
        let _ = ws.write_string_with_format(row, 5, s.nama_kelas.as_deref().unwrap_or("-"), &cf);
        let _ = ws.write_string_with_format(row, 6, s.agama.as_deref().unwrap_or("-"), &cf);
        let _ = ws.write_string_with_format(row, 7, &s.username, &cf);
        let _ = ws.write_string_with_format(row, 8, s.hp.as_deref().unwrap_or(""), &cf);
        let _ = ws.write_string_with_format(row, 9, s.tahun_masuk.as_deref().unwrap_or(""), &cf);
    }
    ws.autofit();
    wb.save_to_buffer()
        .map_err(|e| format!("Gagal menyusun file Excel data siswa: {e}"))
}

/// Ekspor Excel Rekap Capaian per Tujuan Pembelajaran (TP) Kurikulum Merdeka siap impor e-Rapor SMA.
pub fn build_rekap_tp_xlsx(
    payload: &cbt_shared::kurmer_ai::RekapTpPayload,
    title: &str,
) -> Result<Vec<u8>, String> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let _ = ws.set_name("Rekap Capaian TP");
    let hdr = header_format();
    let cf = cell_format();
    let tf = title_format();

    let _ = ws.write_string_with_format(0, 0, title, &tf);

    let mut headers = vec![
        "No".to_string(),
        "NIS".to_string(),
        "Nama Siswa".to_string(),
        "Kelas".to_string(),
    ];
    for col in &payload.tp_columns {
        headers.push(format!("{} (%)", col.kode_tp));
    }
    headers.push("Nilai Akhir".to_string());
    headers.push("Deskripsi Capaian e-Rapor".to_string());

    for (ci, h) in headers.iter().enumerate() {
        let _ = ws.write_string_with_format(2, ci as u16, h, &hdr);
    }

    for (ri, r) in payload.rows.iter().enumerate() {
        let row = (ri + 3) as u32;
        let _ = ws.write_number_with_format(row, 0, (ri + 1) as f64, &cf);
        let _ = ws.write_string_with_format(row, 1, &r.nis, &cf);
        let _ = ws.write_string_with_format(row, 2, &r.nama, &cf);
        let _ = ws.write_string_with_format(row, 3, &r.nama_kelas, &cf);
        for (ti, tp) in r.tp_scores.iter().enumerate() {
            let _ = ws.write_number_with_format(row, (4 + ti) as u16, tp.persentase, &cf);
        }
        let base = (4 + payload.tp_columns.len()) as u16;
        let _ = ws.write_number_with_format(row, base, r.skor_total, &cf);
        let _ = ws.write_string_with_format(row, base + 1, &r.deskripsi_erapor, &cf);
    }
    ws.autofit();

    // Sheet 2: Daftar Keterangan TP
    let ws2 = wb.add_worksheet();
    let _ = ws2.set_name("Keterangan TP");
    let _ = ws2.write_string_with_format(0, 0, "DAFTAR TUJUAN PEMBELAJARAN (KURIKULUM MERDEKA)", &tf);
    for (ci, h) in ["Kode TP", "Deskripsi Tujuan Pembelajaran", "KKTP Min", "Jml Soal", "Rata-rata Kelas (%)"].iter().enumerate() {
        let _ = ws2.write_string_with_format(2, ci as u16, *h, &hdr);
    }
    for (ri, col) in payload.tp_columns.iter().enumerate() {
        let row = (ri + 3) as u32;
        let _ = ws2.write_string_with_format(row, 0, &col.kode_tp, &cf);
        let _ = ws2.write_string_with_format(row, 1, &col.deskripsi_tp, &cf);
        let _ = ws2.write_number_with_format(row, 2, col.kktp_min, &cf);
        let _ = ws2.write_number_with_format(row, 3, col.jumlah_soal as f64, &cf);
        let _ = ws2.write_number_with_format(row, 4, col.rata_rata_kelas, &cf);
    }
    ws2.autofit();

    wb.save_to_buffer()
        .map_err(|e| format!("Gagal menyusun file Excel Rekap TP e-Rapor: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn parses_real_legacy_format_xlsx_templates() {
        let mapel_p = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_mapel.xlsx");
        if mapel_p.exists() {
            let rows = parse_mapel_excel(&std::fs::read(mapel_p).unwrap()).unwrap();
            assert!(!rows.is_empty());
            assert_eq!(rows[0].kode, "BIND");
        }
        let jur_p = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_jurusan.xlsx");
        if jur_p.exists() {
            let rows = parse_jurusan_excel(&std::fs::read(jur_p).unwrap()).unwrap();
            assert!(!rows.is_empty());
            assert_eq!(rows[0].kode_jurusan, "a");
        }
        let guru_p = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_guru.xlsx");
        if guru_p.exists() {
            let rows = parse_guru_excel(&std::fs::read(guru_p).unwrap()).unwrap();
            assert!(!rows.is_empty());
            assert_eq!(rows[0].username, "saya1");
        }
        let siswa_p = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_siswa.xlsx");
        if siswa_p.exists() {
            // format_siswa.xlsx hanya memiliki baris header contoh kosong, pastikan parsing tidak error
            let rows = parse_siswa_excel(&std::fs::read(siswa_p).unwrap()).unwrap();
            assert!(rows.len() <= 100);
        }
    }

    #[test]
    fn generates_and_roundtrips_styled_xlsx_workbooks() {
        let nilai_rows = vec![NilaiSiswaRow {
            id_cbt_siswa: 1,
            id_siswa: 10,
            nis: "2026001".into(),
            nama: "Budi Santoso".into(),
            nama_kelas: "XII MERDEKA 1".into(),
            nomor_peserta: "01-001".into(),
            mulai: "2026-12-09 08:00:00".into(),
            selesai: "2026-12-09 09:00:00".into(),
            lama_ujian: "01:00:00".into(),
            status: 2,
            dikoreksi: true,
            pg_benar: 18,
            pg_nilai: 90.0,
            kompleks_nilai: 0.0,
            jodohkan_nilai: 0.0,
            isian_nilai: 0.0,
            essai_nilai: 0.0,
            potongan: 0.0,
            skor_asli: 90.0,
            skor_total: 90.0,
        }];
        let bytes = build_nilai_cbt_xlsx(&nilai_rows, "TEST NILAI").unwrap();
        assert_eq!(&bytes[0..2], b"PK");
        let parsed = read_first_sheet_rows(&bytes).unwrap();
        assert!(parsed.len() >= 4);
        assert_eq!(col_str(&parsed[3], 3), "Budi Santoso");
        assert_eq!(col_str(&parsed[3], 14), "90");

        let meta = RekapJadwalRow {
            id_rekap: 1,
            id_jadwal: 10,
            kode_bank: "MTK-XII".into(),
            kode_jenis: "SAS".into(),
            nama_mapel: "Matematika".into(),
            nama_guru: "Guru A".into(),
            tgl_mulai: "2026-12-09".into(),
            level_bank: 12,
            jumlah_rekap_siswa: 1,
        };
        let srow = RekapSiswaRow {
            id_rekap_siswa: 1,
            id_siswa: 10,
            nama_siswa: "Budi Santoso".into(),
            no_peserta: "01-001".into(),
            kelas: "XII MERDEKA 1".into(),
            mulai: "08:00".into(),
            selesai: "09:00".into(),
            lama_ujian: "01:00:00".into(),
            pg_benar: 18,
            essai_nilai: 0.0,
            skor_total: 90.0,
        };
        let multi = build_rekap_all_xlsx(&[(meta, vec![srow])]).unwrap();
        let wb = open_workbook_auto_from_rs(Cursor::new(multi)).unwrap();
        assert_eq!(wb.sheet_names().len(), 2);
    }
}
