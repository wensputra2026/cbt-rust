use crate::db::auth_repo::get_active_period;
use crate::db::cbt_setup_repo::get_or_rotate_token;
use crate::db::{get_i32, get_i64, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use cbt_shared::cbt::{
    ExamConfirmInfo, ExamSessionState, FinishExamResponse, JodohkanStudentRow,
    LogPelanggaranResponse, QuestionSlotSummary, SaveJawabanRequest, SaveJawabanResponse,
    StudentNilaiRow, StudentOptionDto, StudentQuestionDto,
};
use cbt_shared::legacy_codec::{extract_kelas_ids, parse_json_or_php_serialized};
use chrono::{Duration, Local, NaiveDateTime};
use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use redis::AsyncCommands;
use serde_json::{json, Value};
use sqlx::MySqlPool;

#[allow(dead_code)]
struct SiswaIdentity {
    id_siswa: i32,
    nama: String,
    agama: Option<String>,
    id_kelas: i32,
    nama_kelas: String,
    level_id: i32,
    nomor_peserta: String,
    nama_ruang: String,
    id_ruang: i32,
    nama_sesi: String,
    id_sesi: i32,
}

async fn load_siswa_identity(
    pool: &MySqlPool,
    username: &str,
    id_tp: i32,
    id_smt: i32,
) -> AppResult<SiswaIdentity> {
    let r = sqlx::query(
        "SELECT s.id_siswa, s.nama, s.agama, COALESCE(bi.status, 1) AS status_induk,
                COALESCE(ks.id_kelas, 0) AS id_kelas, COALESCE(mk.nama_kelas, '-') AS nama_kelas,
                COALESCE(mk.level_id, 0) AS level_id,
                COALESCE(np.nomor_peserta, '-') AS nomor_peserta,
                COALESCE(ss.ruang_id, 0) AS id_ruang, COALESCE(r.nama_ruang, '-') AS nama_ruang,
                COALESCE(ss.sesi_id, 0) AS id_sesi, COALESCE(se.nama_sesi, '-') AS nama_sesi
         FROM master_siswa s
         LEFT JOIN buku_induk bi ON bi.id_siswa = s.id_siswa
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         LEFT JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         LEFT JOIN cbt_nomor_peserta np ON np.id_siswa = s.id_siswa AND np.id_tp = ? AND np.id_smt = ?
         LEFT JOIN cbt_sesi_siswa ss ON ss.siswa_id = s.id_siswa AND ss.tp_id = ? AND ss.smt_id = ?
         LEFT JOIN cbt_ruang r ON r.id_ruang = ss.ruang_id
         LEFT JOIN cbt_sesi se ON se.id_sesi = ss.sesi_id
         WHERE s.username = ?
         LIMIT 1",
    )
    .bind(id_tp)
    .bind(id_smt)
    .bind(id_tp)
    .bind(id_smt)
    .bind(id_tp)
    .bind(id_smt)
    .bind(username)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::Forbidden("Profil siswa tidak ditemukan di master_siswa.".into()))?;

    if get_i32(&r, "status_induk") != 1 {
        return Err(AppError::Forbidden("Status buku induk siswa tidak aktif.".into()));
    }

    Ok(SiswaIdentity {
        id_siswa: get_i32(&r, "id_siswa"),
        nama: get_str(&r, "nama"),
        agama: get_opt_str(&r, "agama"),
        id_kelas: get_i32(&r, "id_kelas"),
        nama_kelas: get_str(&r, "nama_kelas"),
        level_id: get_i32(&r, "level_id"),
        nomor_peserta: get_str(&r, "nomor_peserta"),
        nama_ruang: get_str(&r, "nama_ruang"),
        id_ruang: get_i32(&r, "id_ruang"),
        nama_sesi: get_str(&r, "nama_sesi"),
        id_sesi: get_i32(&r, "id_sesi"),
    })
}

fn check_siswa_bank_eligibility(
    siswa: &SiswaIdentity,
    bank_level: &str,
    bank_kelas_raw: &str,
    soal_agama: &str,
) -> Option<String> {
    if bank_level != siswa.level_id.to_string() {
        return Some("Tingkat kelas Anda tidak sesuai dengan bank soal jadwal ini.".into());
    }
    let kls_ids = extract_kelas_ids(bank_kelas_raw);
    if !kls_ids.is_empty() && !kls_ids.contains(&siswa.id_kelas) {
        return Some("Kelas Anda tidak termasuk peserta jadwal ujian ini.".into());
    }
    if soal_agama != "-" && soal_agama != "0" && !soal_agama.is_empty() {
        if siswa.agama.as_deref() != Some(soal_agama) {
            return Some("Soal ujian khusus agama berbeda dari profil Anda.".into());
        }
    }
    None
}

async fn bind_attempt_session(
    state: &AppState,
    id_siswa: i32,
    id_jadwal: i32,
    session_id: &str,
) {
    state
        .attempt_sessions
        .insert((id_siswa, id_jadwal), session_id.to_string());
    let key = format!("cbt:attempt:{id_siswa}:{id_jadwal}");
    if let Some(ref mgr) = state.redis {
        let mut conn = mgr.clone();
        let _: Result<(), _> = conn
            .set_ex(&key, session_id, state.config.session_ttl_seconds)
            .await;
    }
}

async fn is_attempt_session_owner(
    state: &AppState,
    id_siswa: i32,
    id_jadwal: i32,
    session_id: &str,
) -> bool {
    let key = format!("cbt:attempt:{id_siswa}:{id_jadwal}");
    if let Some(ref mgr) = state.redis {
        let mut conn = mgr.clone();
        if let Ok(Some(cur)) = conn.get::<_, Option<String>>(&key).await {
            return cur == session_id;
        }
    }
    if let Some(cur) = state.attempt_sessions.get(&(id_siswa, id_jadwal)) {
        return cur.value() == session_id;
    }
    true
}

fn parse_exam_queue(raw: &str) -> Vec<Value> {
    parse_json_or_php_serialized(raw)
        .and_then(|v| v.as_array().cloned())
        .or_else(|| serde_json::from_str::<Vec<Value>>(raw).ok())
        .unwrap_or_default()
}

pub async fn confirm_exam(
    pool: &MySqlPool,
    username: &str,
    id_jadwal: i32,
) -> AppResult<ExamConfirmInfo> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let siswa = load_siswa_identity(pool, username, period.id_tp, period.id_smt).await?;

    let jrow = sqlx::query(
        "SELECT j.*, COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis,
                COALESCE(jn.nama_jenis, 'Ujian') AS nama_jenis,
                b.bank_kode, b.bank_level, b.bank_kelas, COALESCE(b.soal_agama, '-') AS soal_agama,
                b.status_soal, COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE(g.nama_guru, '-') AS nama_guru,
                (SELECT COUNT(*) FROM cbt_soal s WHERE s.bank_id = j.id_bank AND s.tampilkan = 1) AS total_soal
         FROM cbt_jadwal j
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         LEFT JOIN master_guru g ON g.id_guru = b.bank_guru_id
         WHERE j.id_jadwal = ? AND j.id_tp = ? AND j.id_smt = ?
         LIMIT 1",
    )
    .bind(id_jadwal)
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Jadwal ujian tidak ditemukan.".into()))?;

    let today = Local::now().format("%Y-%m-%d").to_string();
    let tgl_mulai = get_str(&jrow, "tgl_mulai");
    let tgl_selesai = get_str(&jrow, "tgl_selesai");
    let status_jadwal = get_i32(&jrow, "status");
    let status_soal = get_i32(&jrow, "status_soal");
    let bank_level = get_str(&jrow, "bank_level");
    let bank_kelas = get_str(&jrow, "bank_kelas");
    let soal_agama = get_str(&jrow, "soal_agama");
    let total_soal = get_i64(&jrow, "total_soal").max(0) as usize;

    let mut alasan: Option<String> = None;
    if status_jadwal != 1 {
        alasan = Some("Jadwal ujian sedang dinonaktifkan oleh panitia.".into());
    } else if status_soal != 1 || total_soal == 0 {
        alasan = Some("Bank soal belum siap / belum memiliki butir soal aktif.".into());
    } else if today < tgl_mulai || today > tgl_selesai {
        alasan = Some(format!(
            "Jadwal ujian hanya dibuka tanggal {tgl_mulai} s/d {tgl_selesai}."
        ));
    } else if let Some(err) = check_siswa_bank_eligibility(&siswa, &bank_level, &bank_kelas, &soal_agama) {
        alasan = Some(err);
    }

    let cs = sqlx::query(
        "SELECT status, COALESCE(lama_ujian,'00:00:00') AS lama_ujian, reset_izin
         FROM cbt_siswa WHERE id_jadwal = ? AND id_siswa = ? LIMIT 1",
    )
    .bind(id_jadwal)
    .bind(siswa.id_siswa)
    .fetch_optional(pool)
    .await?;

    let (sudah_mulai, status_pengerjaan, lama_ujian, reset_izin) = if let Some(ref c) = cs {
        (
            true,
            get_i32(c, "status"),
            get_str(c, "lama_ujian"),
            get_i32(c, "reset_izin"),
        )
    } else {
        (false, 0, "00:00:00".into(), 0)
    };

    if status_pengerjaan == 2 {
        alasan = Some("Anda sudah menyelesaikan ujian ini.".into());
    }

    let reset_login = get_i32(&jrow, "reset_login") == 1;
    let perlu_reset_izin = sudah_mulai && status_pengerjaan == 1 && reset_login && reset_izin == 0;

    // Ambil nama pengawas untuk ruang & sesi peserta
    let pw = sqlx::query(
        "SELECT id_guru FROM cbt_pengawas WHERE id_jadwal = ? AND id_tp = ? AND id_smt = ? AND id_ruang = ? AND id_sesi = ? LIMIT 1",
    )
    .bind(id_jadwal.to_string())
    .bind(period.id_tp)
    .bind(period.id_smt)
    .bind(siswa.id_ruang.to_string())
    .bind(siswa.id_sesi.to_string())
    .fetch_optional(pool)
    .await?;

    let mut pengawas_names = Vec::new();
    if let Some(p) = pw {
        let gids: Vec<i32> = get_str(&p, "id_guru")
            .split(',')
            .filter_map(|s| s.trim().parse::<i32>().ok())
            .collect();
        for gid in gids {
            if let Some((nama_g,)) =
                sqlx::query_as::<_, (String,)>("SELECT nama_guru FROM master_guru WHERE id_guru = ? LIMIT 1")
                    .bind(gid)
                    .fetch_optional(pool)
                    .await?
            {
                pengawas_names.push(nama_g);
            }
        }
    }

    Ok(ExamConfirmInfo {
        id_jadwal,
        id_bank: get_i32(&jrow, "id_bank"),
        kode_jenis: get_str(&jrow, "kode_jenis"),
        nama_jenis: get_str(&jrow, "nama_jenis"),
        bank_kode: get_str(&jrow, "bank_kode"),
        nama_mapel: get_str(&jrow, "nama_mapel"),
        nama_guru: get_str(&jrow, "nama_guru"),
        nama_kelas: siswa.nama_kelas,
        nomor_peserta: siswa.nomor_peserta,
        nama_ruang: siswa.nama_ruang,
        nama_sesi: siswa.nama_sesi,
        tgl_mulai,
        tgl_selesai,
        durasi_ujian: get_i32(&jrow, "durasi_ujian"),
        jarak_menit: get_i32(&jrow, "jarak"),
        total_soal,
        token_required: get_i32(&jrow, "token") == 1,
        sudah_mulai,
        status_pengerjaan,
        lama_ujian,
        perlu_reset_izin,
        pengawas_names,
        boleh_mulai: alasan.is_none(),
        alasan_ditolak: alasan,
    })
}

fn parse_hms_to_seconds(hms: &str) -> i64 {
    let parts: Vec<i64> = hms.split(':').filter_map(|p| p.trim().parse().ok()).collect();
    if parts.len() == 3 {
        parts[0] * 3600 + parts[1] * 60 + parts[2]
    } else {
        0
    }
}

fn format_seconds_hms(sec: i64) -> String {
    let s = sec.max(0);
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

fn compute_remaining_seconds(mulai_str: &str, durasi_menit: i32, jarak_menit: i32) -> (i64, i64, String) {
    let now = Local::now().naive_local();
    let mulai = NaiveDateTime::parse_from_str(mulai_str.trim(), "%Y-%m-%d %H:%M:%S").unwrap_or(now);
    let elapsed = (now - mulai).num_seconds().max(0);
    let rem = (i64::from(durasi_menit.max(1)) * 60 - elapsed).max(0);
    let min_rem = (i64::from(jarak_menit.max(0)) * 60 - elapsed).max(0);
    (rem, min_rem, format_seconds_hms(elapsed))
}

#[allow(dead_code)]
pub struct LoadedSoalRow {
    id_soal: i32,
    jenis: i32,
    nomor_soal: i32,
    soal: String,
    opsi_a: String,
    opsi_b: String,
    opsi_c: String,
    opsi_d: String,
    opsi_e: String,
    jawaban: String,
}

async fn load_active_soals(pool: &MySqlPool, id_bank: i32) -> AppResult<Vec<LoadedSoalRow>> {
    let rows = sqlx::query(
        "SELECT id_soal, jenis, COALESCE(nomor_soal, 0) AS nomor_soal,
                COALESCE(soal, '') AS soal,
                COALESCE(opsi_a, '') AS opsi_a, COALESCE(opsi_b, '') AS opsi_b,
                COALESCE(opsi_c, '') AS opsi_c, COALESCE(opsi_d, '') AS opsi_d,
                COALESCE(opsi_e, '') AS opsi_e, COALESCE(jawaban, '') AS jawaban
         FROM cbt_soal
         WHERE bank_id = ? AND tampilkan = 1
         ORDER BY jenis ASC, nomor_soal ASC, id_soal ASC",
    )
    .bind(id_bank)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| LoadedSoalRow {
            id_soal: get_i32(&r, "id_soal"),
            jenis: get_i32(&r, "jenis"),
            nomor_soal: get_i32(&r, "nomor_soal"),
            soal: get_str(&r, "soal"),
            opsi_a: get_str(&r, "opsi_a"),
            opsi_b: get_str(&r, "opsi_b"),
            opsi_c: get_str(&r, "opsi_c"),
            opsi_d: get_str(&r, "opsi_d"),
            opsi_e: get_str(&r, "opsi_e"),
            jawaban: get_str(&r, "jawaban"),
        })
        .collect())
}

fn create_queue_items(
    soals: &[LoadedSoalRow],
    id_bank: i32,
    id_jadwal: i32,
    opsi_count: i32,
    acak_soal: bool,
    acak_opsi: bool,
    tampil_counts: [i32; 5],
    bobots: [i32; 5],
) -> Vec<Value> {
    if soals.is_empty() {
        return vec![];
    }

    // HIGH-13: Batasi jumlah soal per jenis (1..=5) sesuai `tampil_*` agar skor tidak pernah melebihi 100%.
    let mut rng = OsRng;
    let mut selected: Vec<&LoadedSoalRow> = Vec::with_capacity(soals.len());
    for jenis in 1..=5i32 {
        let mut group: Vec<&LoadedSoalRow> = soals.iter().filter(|s| s.jenis == jenis).collect();
        if acak_soal {
            group.shuffle(&mut rng);
        }
        let cap = tampil_counts[(jenis - 1) as usize];
        if cap > 0 && group.len() > cap as usize {
            group.truncate(cap as usize);
        }
        selected.extend(group);
    }

    let total = selected.len();
    if total == 0 {
        return vec![];
    }

    let mut nums: Vec<usize> = (1..=total).collect();
    if acak_soal {
        nums.shuffle(&mut rng);
    }

    let base_labels: Vec<&str> = match opsi_count {
        2 => vec!["A", "B"],
        3 => vec!["A", "B", "C"],
        4 => vec!["A", "B", "C", "D"],
        _ => vec!["A", "B", "C", "D", "E"],
    };

    let point_for = |idx: usize| -> f64 {
        let t = tampil_counts[idx];
        let b = bobots[idx];
        if b > 0 && t > 0 {
            ((f64::from(b) / f64::from(t)) * 100.0).round() / 100.0
        } else {
            0.0
        }
    };

    let mut items = Vec::with_capacity(total);

    for (idx, s) in selected.iter().enumerate() {
        let jw_parsed = parse_json_or_php_serialized(&s.jawaban)
            .unwrap_or_else(|| Value::String(s.jawaban.clone()));

        let mut obj = json!({
            "id_bank": id_bank.to_string(),
            "id_jadwal": id_jadwal.to_string(),
            "id_soal": s.id_soal.to_string(),
            "jenis": s.jenis.to_string(),
            "no_soal_alias": nums[idx],
            "jawaban_benar": jw_parsed,
            "jawaban_alias": null,
            "jawaban_siswa": null
        });

        match s.jenis {
            1 => {
                let mut shuffled = base_labels.clone();
                if acak_opsi {
                    shuffled.shuffle(&mut rng);
                }
                let keys = ["opsi_alias_a", "opsi_alias_b", "opsi_alias_c", "opsi_alias_d", "opsi_alias_e"];
                for (k_i, key) in keys.iter().enumerate() {
                    obj[key] = json!(shuffled.get(k_i).copied().unwrap_or(""));
                }
                obj["point_soal"] = json!(point_for(0));
            }
            2 => {
                obj["opsi_alias_a"] = json!("A");
                obj["point_soal"] = json!(point_for(1));
            }
            3 => {
                obj["point_soal"] = json!(point_for(2));
            }
            4 => {
                obj["point_soal"] = json!(point_for(3));
            }
            5 => {
                obj["point_soal"] = json!(point_for(4));
            }
            _ => {}
        }
        items.push(obj);
    }

    items.sort_by_key(|v| v.get("no_soal_alias").and_then(|x| x.as_i64()).unwrap_or(0));
    items
}

fn item_answered_and_badge(item: &Value) -> (bool, String) {
    let jenis = item.get("jenis").and_then(|v| v.as_str()).unwrap_or("1");
    let js = item.get("jawaban_siswa");
    match jenis {
        "1" => {
            let val = js.and_then(|v| v.as_str()).unwrap_or("").trim();
            if val.is_empty() {
                (false, String::new())
            } else {
                let alias = item
                    .get("jawaban_alias")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(val);
                (true, alias.to_string())
            }
        }
        "2" => {
            let len = js.and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
            if len > 0 {
                (true, "✓".into())
            } else {
                (false, String::new())
            }
        }
        "3" => {
            let has_one = js
                .and_then(|v| v.get("jawaban"))
                .and_then(|v| v.as_array())
                .map(|rows| {
                    rows.iter().skip(1).any(|r| {
                        r.as_array()
                            .map(|cols| cols.iter().skip(1).any(|c| c.as_str() == Some("1")))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false);
            if has_one {
                (true, "✓".into())
            } else {
                (false, String::new())
            }
        }
        _ => {
            let txt = js.and_then(|v| v.as_str()).unwrap_or("").trim();
            if txt.is_empty() {
                (false, String::new())
            } else {
                (true, "✓".into())
            }
        }
    }
}

/// Membangun DTO soal siswa untuk nomor tampil tertentu.
/// SECARA STRUKTURAL BEBAS KUNCI JAWABAN (`SEC-06`).
pub fn build_student_question_dto(
    queue: &[Value],
    soals: &[LoadedSoalRow],
    nomor_tampil: i32,
    remaining_seconds: i64,
    min_finish_remaining_seconds: i64,
) -> AppResult<(Vec<QuestionSlotSummary>, StudentQuestionDto)> {
    let mut slots = Vec::with_capacity(queue.len());
    let mut total_terjawab = 0usize;

    for item in queue {
        let no = item.get("no_soal_alias").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let id_s = item
            .get("id_soal")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<i32>().ok()).or_else(|| v.as_i64().map(|n| n as i32)))
            .unwrap_or(0);
        let jns = item
            .get("jenis")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<i32>().ok()).or_else(|| v.as_i64().map(|n| n as i32)))
            .unwrap_or(1);
        let (answered, badge) = item_answered_and_badge(item);
        if answered {
            total_terjawab += 1;
        }
        slots.push(QuestionSlotSummary {
            nomor_tampil: no,
            id_soal: id_s,
            jenis: jns,
            answered,
            badge,
        });
    }

    let target_item = queue
        .iter()
        .find(|it| it.get("no_soal_alias").and_then(|v| v.as_i64()) == Some(i64::from(nomor_tampil)))
        .or_else(|| queue.first())
        .ok_or_else(|| AppError::NotFound("Antrean soal kosong.".into()))?;

    let target_no = target_item
        .get("no_soal_alias")
        .and_then(|v| v.as_i64())
        .unwrap_or(1) as i32;
    let target_id_soal = target_item
        .get("id_soal")
        .and_then(|v| v.as_str().and_then(|s| s.parse::<i32>().ok()).or_else(|| v.as_i64().map(|n| n as i32)))
        .ok_or_else(|| AppError::Internal("ID soal tidak valid pada antrean.".into()))?;

    let srow = soals
        .iter()
        .find(|s| s.id_soal == target_id_soal)
        .ok_or_else(|| AppError::NotFound("Butir soal tidak ditemukan di bank soal.".into()))?;

    let mut opsi = Vec::new();
    let mut kompleks_max = 0usize;
    let mut jodohkan_headers = Vec::new();
    let mut jodohkan_rows = Vec::new();
    let mut jawaban_text = String::new();

    match srow.jenis {
        1 => {
            let chosen_orig = target_item
                .get("jawaban_siswa")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_uppercase();
            let slots_pg = [
                ("A", "opsi_alias_a", &srow.opsi_a),
                ("B", "opsi_alias_b", &srow.opsi_b),
                ("C", "opsi_alias_c", &srow.opsi_c),
                ("D", "opsi_alias_d", &srow.opsi_d),
                ("E", "opsi_alias_e", &srow.opsi_e),
            ];
            for (orig_letter, alias_key, html) in slots_pg {
                let disp_alias = target_item
                    .get(alias_key)
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if disp_alias.is_empty() && html.trim().is_empty() {
                    continue;
                }
                let final_alias = if disp_alias.is_empty() {
                    orig_letter.to_string()
                } else {
                    disp_alias.to_string()
                };
                opsi.push(StudentOptionDto {
                    alias: final_alias.clone(),
                    value: final_alias, // Klien hanya menerima alias tampil, bukan kunci atau huruf asli
                    html: html.clone(),
                    checked: orig_letter == chosen_orig,
                });
            }
            opsi.sort_by(|a, b| a.alias.cmp(&b.alias));
        }
        2 => {
            let chosen: Vec<String> = target_item
                .get("jawaban_siswa")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_ascii_uppercase()))
                        .collect()
                })
                .unwrap_or_default();

            if let Some(Value::Object(map)) = parse_json_or_php_serialized(&srow.opsi_a) {
                let mut pairs: Vec<(String, String)> = map
                    .into_iter()
                    .map(|(k, v)| (k, v.as_str().unwrap_or("").to_string()))
                    .collect();
                pairs.sort_by(|a, b| a.0.cmp(&b.0));
                for (k, html) in pairs {
                    let up = k.to_ascii_uppercase();
                    opsi.push(StudentOptionDto {
                        alias: up.clone(),
                        value: up.clone(),
                        html,
                        checked: chosen.contains(&up),
                    });
                }
            }
            kompleks_max = parse_json_or_php_serialized(&srow.jawaban)
                .and_then(|v| v.as_array().map(|a| a.len()))
                .unwrap_or(0);
        }
        3 => {
            // EKSTRAKSI AMAN MENJODOHKAN: hanya header + label baris + status centang siswa (TANPA matriks kunci!)
            let key_json = parse_json_or_php_serialized(&srow.jawaban);
            let stu_json = target_item.get("jawaban_siswa");

            if let Some(jarr) = key_json
                .as_ref()
                .and_then(|v| v.get("jawaban"))
                .and_then(|v| v.as_array())
            {
                if let Some(hdr) = jarr.first().and_then(|r| r.as_array()) {
                    jodohkan_headers = hdr
                        .iter()
                        .skip(1)
                        .map(|c| c.as_str().unwrap_or("").to_string())
                        .collect();
                }
                let stu_rows = stu_json
                    .and_then(|v| v.get("jawaban"))
                    .and_then(|v| v.as_array());

                for (ri, r) in jarr.iter().enumerate().skip(1) {
                    if let Some(cols) = r.as_array() {
                        let prompt = cols.first().and_then(|c| c.as_str()).unwrap_or("").to_string();
                        let max_links = cols
                            .iter()
                            .skip(1)
                            .filter(|c| c.as_str() == Some("1"))
                            .count();
                        let cells = (1..cols.len())
                            .map(|ci| {
                                stu_rows
                                    .and_then(|sr| sr.get(ri))
                                    .and_then(|r| r.as_array())
                                    .and_then(|rc| rc.get(ci))
                                    .and_then(|v| v.as_str())
                                    == Some("1")
                            })
                            .collect();
                        jodohkan_rows.push(JodohkanStudentRow {
                            prompt_html: prompt,
                            cells,
                            max_links,
                        });
                    }
                }
            }
        }
        _ => {
            jawaban_text = target_item
                .get("jawaban_siswa")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        }
    }

    let dto = StudentQuestionDto {
        id_soal: srow.id_soal,
        nomor_tampil: target_no,
        jenis: srow.jenis,
        soal_html: srow.soal.clone(),
        opsi,
        kompleks_max,
        jodohkan_headers,
        jodohkan_rows,
        jawaban_text,
        total_soal: queue.len(),
        total_terjawab,
        remaining_seconds,
        min_finish_remaining_seconds,
    };

    Ok((slots, dto))
}

pub async fn start_or_resume_exam(
    state: &AppState,
    session_id: &str,
    username: &str,
    id_jadwal: i32,
    token_input: Option<&str>,
    nomor_tampil: i32,
    allow_create: bool,
    ip: &str,
    ua: &str,
) -> AppResult<ExamSessionState> {
    let period = get_active_period(&state.db)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let siswa = load_siswa_identity(&state.db, username, period.id_tp, period.id_smt).await?;

    let jrow = sqlx::query(
        "SELECT j.*, COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis,
                b.bank_kode, b.bank_level, b.bank_kelas, COALESCE(b.soal_agama, '-') AS soal_agama,
                b.status_soal, b.opsi, b.tampil_pg, b.bobot_pg,
                b.tampil_kompleks, b.bobot_kompleks, b.tampil_jodohkan, b.bobot_jodohkan,
                b.tampil_isian, b.bobot_isian, b.tampil_esai, b.bobot_esai,
                COALESCE(m.nama_mapel, '-') AS nama_mapel,
                COALESCE((SELECT anti_cheat_active FROM setting LIMIT 1), 1) AS anti_cheat_active
         FROM cbt_jadwal j
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE j.id_jadwal = ? AND j.id_tp = ? AND j.id_smt = ?
         LIMIT 1",
    )
    .bind(id_jadwal)
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Jadwal ujian tidak ditemukan.".into()))?;

    let today = Local::now().format("%Y-%m-%d").to_string();
    let tgl_mulai = get_str(&jrow, "tgl_mulai");
    let tgl_selesai = get_str(&jrow, "tgl_selesai");

    if get_i32(&jrow, "status") != 1 {
        return Err(AppError::Forbidden("Jadwal ujian sedang tidak aktif.".into()));
    }
    if get_i32(&jrow, "status_soal") != 1 {
        return Err(AppError::Forbidden("Bank soal belum siap untuk diujikan.".into()));
    }
    if today < tgl_mulai || today > tgl_selesai {
        return Err(AppError::Forbidden(format!(
            "Jadwal ujian di luar rentang tanggal ({tgl_mulai} s/d {tgl_selesai})."
        )));
    }
    if let Some(err) = check_siswa_bank_eligibility(
        &siswa,
        &get_str(&jrow, "bank_level"),
        &get_str(&jrow, "bank_kelas"),
        &get_str(&jrow, "soal_agama"),
    ) {
        return Err(AppError::Forbidden(err));
    }

    let id_bank = get_i32(&jrow, "id_bank");
    let durasi_ujian = get_i32(&jrow, "durasi_ujian");
    let jarak_menit = get_i32(&jrow, "jarak");
    let reset_login = get_i32(&jrow, "reset_login") == 1;
    let token_required = get_i32(&jrow, "token") == 1;

    let soals = load_active_soals(&state.db, id_bank).await?;
    if soals.is_empty() {
        return Err(AppError::BadRequest("Bank soal belum memiliki butir soal aktif.".into()));
    }

    let existing_pk: Option<(i32,)> = sqlx::query_as(
        "SELECT id_cbt_siswa FROM cbt_siswa WHERE id_siswa = ? AND id_jadwal = ? LIMIT 1",
    )
    .bind(siswa.id_siswa)
    .bind(id_jadwal)
    .fetch_optional(&state.db)
    .await?;

    let now_dt = Local::now().naive_local();
    let now_str = now_dt.format("%Y-%m-%d %H:%M:%S").to_string();

    let (queue, mulai_str) = if let Some((pk,)) = existing_pk {
        let mut tx = state.db.begin().await?;
        let c = sqlx::query(
            "SELECT id_cbt_siswa, jawaban, status, mulai, COALESCE(lama_ujian,'00:00:00') AS lama_ujian,
                    reset_waktu, reset_izin
             FROM cbt_siswa
             WHERE id_cbt_siswa = ?
             FOR UPDATE",
        )
        .bind(pk)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Sesi ujian tidak ditemukan.".into()))?;

        let status = get_i32(&c, "status");
        if status == 2 {
            return Err(AppError::Forbidden("Anda telah menyelesaikan ujian ini.".into()));
        }

        let reset_izin = get_i32(&c, "reset_izin");
        let reset_waktu = get_i32(&c, "reset_waktu");
        let lama_ujian = get_str(&c, "lama_ujian");
        let mut cur_mulai = get_str(&c, "mulai");

        // Enforcing one active session per attempt + legacy reset_izin
        let is_owner = is_attempt_session_owner(state, siswa.id_siswa, id_jadwal, session_id).await;
        if reset_login && !is_owner && reset_izin != 1 {
            return Err(AppError::Forbidden(
                "Sesi ujian sedang terkunci pada perangkat/login sebelumnya. Hubungi Pengawas untuk Reset Izin Peserta."
                    .into(),
            ));
        }

        if reset_izin == 1 {
            sqlx::query("UPDATE cbt_siswa SET reset_izin = 0 WHERE id_cbt_siswa = ?")
                .bind(pk)
                .execute(&mut *tx)
                .await?;
            sqlx::query(
                "UPDATE log_ujian SET address = ?, agent = ?, reset = 1 WHERE id_siswa = ? AND id_jadwal = ? AND log_type = 1",
            )
            .bind(ip)
            .bind(ua)
            .bind(siswa.id_siswa)
            .bind(id_jadwal)
            .execute(&mut *tx)
            .await?;
        }

        if reset_waktu == 1 || reset_waktu == 3 {
            cur_mulai = now_str.clone();
            sqlx::query(
                "UPDATE cbt_siswa SET mulai = ?, lama_ujian = '00:00:00', reset_waktu = 0 WHERE id_cbt_siswa = ?",
            )
            .bind(&cur_mulai)
            .bind(pk)
            .execute(&mut *tx)
            .await?;
        } else if reset_waktu == 2 {
            let elapsed_prev = parse_hms_to_seconds(&lama_ujian);
            cur_mulai = (now_dt - Duration::seconds(elapsed_prev))
                .format("%Y-%m-%d %H:%M:%S")
                .to_string();
            sqlx::query("UPDATE cbt_siswa SET mulai = ?, reset_waktu = 0 WHERE id_cbt_siswa = ?")
                .bind(&cur_mulai)
                .bind(pk)
                .execute(&mut *tx)
                .await?;
        }

        let jw_raw = get_str(&c, "jawaban");
        tx.commit().await?;
        let parsed = parse_exam_queue(&jw_raw);
        (parsed, cur_mulai)
    } else {
        if !allow_create {
            return Err(AppError::NotFound(
                "Sesi ujian belum dimulai. Silakan mulai dari halaman konfirmasi ujian.".into(),
            ));
        }
        // Mulai ujian baru: validasi token & rakit JSON di luar kunci DB, lalu serialisasi insert via MySQL GET_LOCK
        // agar bebas InnoDB gap-lock deadlock (Phase 6) sekaligus bebas duplicate-row double-click (CRIT-05).
        if token_required {
            let supplied = token_input.unwrap_or("").trim().to_ascii_uppercase();
            if supplied.is_empty() {
                return Err(AppError::BadRequest("Token ujian wajib diisi.".into()));
            }
            let live_tok = get_or_rotate_token(&state.db, true).await?;
            if supplied != live_tok.token.to_ascii_uppercase() {
                return Err(AppError::BadRequest("Token ujian salah atau sudah kadaluarsa.".into()));
            }
        }

        let queue = create_queue_items(
            &soals,
            id_bank,
            id_jadwal,
            get_i32(&jrow, "opsi"),
            get_i32(&jrow, "acak_soal") == 1,
            get_i32(&jrow, "acak_opsi") == 1,
            [
                get_i32(&jrow, "tampil_pg"),
                get_i32(&jrow, "tampil_kompleks"),
                get_i32(&jrow, "tampil_jodohkan"),
                get_i32(&jrow, "tampil_isian"),
                get_i32(&jrow, "tampil_esai"),
            ],
            [
                get_i32(&jrow, "bobot_pg"),
                get_i32(&jrow, "bobot_kompleks"),
                get_i32(&jrow, "bobot_jodohkan"),
                get_i32(&jrow, "bobot_isian"),
                get_i32(&jrow, "bobot_esai"),
            ],
        );

        let jw_json = serde_json::to_string(&queue).unwrap_or_else(|_| "[]".to_string());
        let lock_key = format!("cbt_start_{}_{}", siswa.id_siswa, id_jadwal);
        let mut conn = state.db.acquire().await?;
        let _: Option<(Option<i64>,)> = sqlx::query_as("SELECT GET_LOCK(?, 5)")
            .bind(&lock_key)
            .fetch_optional(&mut *conn)
            .await?;

        let double_check = sqlx::query(
            "SELECT id_cbt_siswa, jawaban, status, mulai FROM cbt_siswa WHERE id_siswa = ? AND id_jadwal = ? LIMIT 1",
        )
        .bind(siswa.id_siswa)
        .bind(id_jadwal)
        .fetch_optional(&mut *conn)
        .await?;

        let created_pair = if let Some(ex) = double_check {
            if get_i32(&ex, "status") == 2 {
                let _ = sqlx::query("SELECT RELEASE_LOCK(?)").bind(&lock_key).execute(&mut *conn).await;
                return Err(AppError::Forbidden("Anda telah menyelesaikan ujian ini.".into()));
            }
            (parse_exam_queue(&get_str(&ex, "jawaban")), get_str(&ex, "mulai"))
        } else {
            let ins_res = sqlx::query(
                "INSERT INTO cbt_siswa
                 (id_siswa, id_jadwal, id_bank, jawaban, nilai, nilai_input, status, mulai, lama_ujian, reset_waktu, reset_izin)
                 VALUES (?, ?, ?, ?, '[]', '{}', 1, ?, '00:00:00', 0, 0)",
            )
            .bind(siswa.id_siswa)
            .bind(id_jadwal)
            .bind(id_bank)
            .bind(&jw_json)
            .bind(&now_str)
            .execute(&mut *conn)
            .await;

            if let Err(e) = ins_res {
                let _ = sqlx::query("SELECT RELEASE_LOCK(?)").bind(&lock_key).execute(&mut *conn).await;
                return Err(e.into());
            }

            let _ = sqlx::query(
                "INSERT INTO log_ujian (id_siswa, id_jadwal, log_type, log_desc, address, agent, device, reset)
                 VALUES (?, ?, 1, 'Memulai Ujian', ?, ?, 'web', 0)",
            )
            .bind(siswa.id_siswa)
            .bind(id_jadwal)
            .bind(ip)
            .bind(ua)
            .execute(&mut *conn)
            .await;

            (queue, now_str)
        };
        let _ = sqlx::query("SELECT RELEASE_LOCK(?)").bind(&lock_key).execute(&mut *conn).await;
        created_pair
    };

    bind_attempt_session(state, siswa.id_siswa, id_jadwal, session_id).await;

    let (rem_sec, min_rem_sec, _elapsed_str) =
        compute_remaining_seconds(&mulai_str, durasi_ujian, jarak_menit);
    let (slots, question) =
        build_student_question_dto(&queue, &soals, nomor_tampil, rem_sec, min_rem_sec)?;

    Ok(ExamSessionState {
        id_jadwal,
        id_bank,
        kode_jenis: get_str(&jrow, "kode_jenis"),
        bank_kode: get_str(&jrow, "bank_kode"),
        nama_mapel: get_str(&jrow, "nama_mapel"),
        durasi_ujian,
        jarak_menit,
        anti_cheat_active: get_i64(&jrow, "anti_cheat_active") != 0,
        pelanggaran_enabled: get_str(&jrow, "pelanggaran") == "1",
        slots,
        question,
    })
}

pub async fn save_jawaban_atomic(
    state: &AppState,
    session_id: &str,
    username: &str,
    req: &SaveJawabanRequest,
) -> AppResult<SaveJawabanResponse> {
    let period = get_active_period(&state.db)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let siswa = load_siswa_identity(&state.db, username, period.id_tp, period.id_smt).await?;

    let jrow = sqlx::query(
        "SELECT durasi_ujian, jarak, reset_login FROM cbt_jadwal WHERE id_jadwal = ? LIMIT 1",
    )
    .bind(req.id_jadwal)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Jadwal ujian tidak ditemukan.".into()))?;

    let durasi_ujian = get_i32(&jrow, "durasi_ujian");
    let jarak_menit = get_i32(&jrow, "jarak");
    let reset_login = get_i32(&jrow, "reset_login") == 1;

    if reset_login && !is_attempt_session_owner(state, siswa.id_siswa, req.id_jadwal, session_id).await {
        return Err(AppError::Forbidden(
            "Sesi pengerjaan diambil alih / terkunci. Hubungi Pengawas.".into(),
        ));
    }

    let (pk,): (i32,) = sqlx::query_as(
        "SELECT id_cbt_siswa FROM cbt_siswa WHERE id_siswa = ? AND id_jadwal = ? LIMIT 1",
    )
    .bind(siswa.id_siswa)
    .bind(req.id_jadwal)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Sesi ujian tidak ditemukan.".into()))?;

    let mut tx = state.db.begin().await?;
    let c = sqlx::query(
        "SELECT id_cbt_siswa, jawaban, status, mulai
         FROM cbt_siswa
         WHERE id_cbt_siswa = ?
         FOR UPDATE",
    )
    .bind(pk)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Sesi ujian tidak ditemukan.".into()))?;
    if get_i32(&c, "status") == 2 {
        return Err(AppError::Forbidden("Ujian sudah selesai dikumpulkan.".into()));
    }

    let mulai_str = get_str(&c, "mulai");
    let (rem_sec, min_rem_sec, elapsed_hms) =
        compute_remaining_seconds(&mulai_str, durasi_ujian, jarak_menit);
    let expired = rem_sec <= 0;

    let mut queue = parse_exam_queue(&get_str(&c, "jawaban"));
    let target_id_str = req.id_soal.to_string();

    let mut updated_badge = String::new();
    let mut updated_answered = false;

    if !expired {
        if let Some(item) = queue.iter_mut().find(|it| {
            it.get("id_soal").and_then(|v| v.as_str()) == Some(target_id_str.as_str())
                || it.get("id_soal").and_then(|v| v.as_i64()) == Some(i64::from(req.id_soal))
        }) {
            // HIGH-06: Ambil jenis soal dari server (item["jenis"]), jangan percaya req.jenis dari klien.
            let server_jenis: i32 = item
                .get("jenis")
                .and_then(|v| {
                    v.as_str()
                        .and_then(|s| s.parse::<i32>().ok())
                        .or_else(|| v.as_i64().map(|n| n as i32))
                })
                .unwrap_or(1);
            if req.jenis != server_jenis {
                return Err(AppError::BadRequest(
                    "Jenis soal tidak sesuai dengan sesi ujian.".into(),
                ));
            }
            match server_jenis {
                1 => {
                    let chosen_alias = req
                        .pg_alias
                        .as_deref()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_uppercase();
                    if !chosen_alias.is_empty() {
                        // Resolve display alias -> original slot letter ("A".."E") on server
                        let orig = [
                            ("A", "opsi_alias_a"),
                            ("B", "opsi_alias_b"),
                            ("C", "opsi_alias_c"),
                            ("D", "opsi_alias_d"),
                            ("E", "opsi_alias_e"),
                        ]
                        .into_iter()
                        .find(|(_, k)| {
                            item.get(*k)
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.trim().is_empty())
                                .map(|s| s.eq_ignore_ascii_case(&chosen_alias))
                                .unwrap_or(false)
                        })
                        .map(|(orig, _)| orig)
                        .ok_or_else(|| {
                            AppError::BadRequest("Pilihan opsi jawaban tidak valid.".into())
                        })?;

                        item["jawaban_siswa"] = json!(orig);
                        item["jawaban_alias"] = json!(chosen_alias);
                    }
                }
                2 => {
                    // CRIT-02: Deduplikasi dan batasi jumlah pilihan PG Kompleks sesuai kapasitas kunci.
                    let mut vals: Vec<String> = Vec::new();
                    for raw_opt in req.kompleks_values.clone().unwrap_or_default() {
                        let up = raw_opt.trim().to_ascii_uppercase();
                        if !up.is_empty() && !vals.contains(&up) {
                            vals.push(up);
                        }
                    }
                    let max_pick = item
                        .get("jawaban_benar")
                        .and_then(|v| v.as_array())
                        .map(|a| a.len())
                        .filter(|&n| n > 0)
                        .unwrap_or(10);
                    if vals.len() > max_pick {
                        vals.truncate(max_pick);
                    }
                    item["jawaban_siswa"] = json!(vals);
                    item["jawaban_alias"] = json!("");
                }
                3 => {
                    // Merge matrix boolean pilihan siswa ke struktur jawaban tabel menjodohkan
                    let selected_rows = req.jodohkan_cells.clone().unwrap_or_default();
                    let base = item
                        .get("jawaban_benar")
                        .cloned()
                        .unwrap_or_else(|| json!({"model":"2","type":"1","jawaban":[]}));
                    let mut matrix = base
                        .get("jawaban")
                        .and_then(|v| v.as_array())
                        .cloned()
                        .unwrap_or_default();
                    for (ri, r) in matrix.iter_mut().enumerate().skip(1) {
                        if let Some(cols) = r.as_array_mut() {
                            let sel_row = selected_rows.get(ri - 1);
                            for (ci, cell) in cols.iter_mut().enumerate().skip(1) {
                                let picked = sel_row
                                    .and_then(|sr| sr.get(ci - 1))
                                    .copied()
                                    .unwrap_or(false);
                                *cell = json!(if picked { "1" } else { "" });
                            }
                        }
                    }
                    item["jawaban_siswa"] = json!({
                        "model": base.get("model").and_then(|v| v.as_str()).unwrap_or("2"),
                        "type": base.get("type").and_then(|v| v.as_str()).unwrap_or("1"),
                        "jawaban": matrix,
                    });
                    item["jawaban_alias"] = json!("");
                }
                _ => {
                    let txt = req.text_answer.clone().unwrap_or_default();
                    item["jawaban_siswa"] = json!(txt);
                    item["jawaban_alias"] = json!("");
                }
            }
            let (ans, bdg) = item_answered_and_badge(item);
            updated_answered = ans;
            updated_badge = bdg;
        }

        let jw_json = serde_json::to_string(&queue).unwrap_or_else(|_| "[]".to_string());
        sqlx::query("UPDATE cbt_siswa SET jawaban = ?, lama_ujian = ? WHERE id_cbt_siswa = ?")
            .bind(&jw_json)
            .bind(&elapsed_hms)
            .bind(pk)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    let total_terjawab = queue
        .iter()
        .filter(|it| item_answered_and_badge(it).0)
        .count();

    Ok(SaveJawabanResponse {
        total_terjawab,
        badge: updated_badge,
        answered: updated_answered,
        remaining_seconds: rem_sec,
        min_finish_remaining_seconds: min_rem_sec,
        expired,
    })
}

pub async fn record_pelanggaran(
    pool: &MySqlPool,
    username: &str,
    id_jadwal: i32,
    kind: &str,
    detail: &str,
) -> AppResult<LogPelanggaranResponse> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let siswa = load_siswa_identity(pool, username, period.id_tp, period.id_smt).await?;

    let (pk,): (i32,) = sqlx::query_as(
        "SELECT id_cbt_siswa FROM cbt_siswa WHERE id_siswa = ? AND id_jadwal = ? LIMIT 1",
    )
    .bind(siswa.id_siswa)
    .bind(id_jadwal)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Sesi ujian tidak ditemukan.".into()))?;

    let mut tx = pool.begin().await?;
    let c = sqlx::query(
        "SELECT id_cbt_siswa, COALESCE(pelanggaran, '{}') AS pelanggaran
         FROM cbt_siswa WHERE id_cbt_siswa = ? FOR UPDATE",
    )
    .bind(pk)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Sesi ujian tidak ditemukan.".into()))?;
    let raw = get_str(&c, "pelanggaran");
    let mut obj = serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({}));
    if !obj.is_object() {
        obj = json!({});
    }

    let mut ringan = obj.get("ringan").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let mut sedang = obj.get("sedang").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let mut berat = obj.get("berat").and_then(|v| v.as_i64()).unwrap_or(0) as i32;

    match kind.trim().to_ascii_lowercase().as_str() {
        "berat" => berat += 1,
        "sedang" => sedang += 1,
        _ => ringan += 1,
    }

    obj["ringan"] = json!(ringan);
    obj["sedang"] = json!(sedang);
    obj["berat"] = json!(berat);

    let mut events = obj
        .get("events")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if events.len() < 100 {
        events.push(json!({
            "time": Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            "kind": kind,
            "detail": detail.chars().take(120).collect::<String>(),
        }));
    }
    obj["events"] = json!(events);

    sqlx::query("UPDATE cbt_siswa SET pelanggaran = ? WHERE id_cbt_siswa = ?")
        .bind(serde_json::to_string(&obj).unwrap_or_else(|_| "{}".into()))
        .bind(pk)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(LogPelanggaranResponse {
        ringan,
        sedang,
        berat,
        total: ringan + sedang + berat,
    })
}

use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct SoalScoringMeta {
    pub id_tp_kurmer: Option<i32>,
    pub skor_maksimal: Option<f64>,
    pub scoring_mode: String,
    pub rubrik_penilaian: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ItemizedScoreRow {
    pub id_soal: i32,
    pub jenis: i32,
    pub id_tp_kurmer: Option<i32>,
    #[allow(dead_code)]
    pub ratio: f64,
    pub skor_maksimal: f64,
    pub skor_otomatis: f64,
    pub benar: bool,
}

fn normalize_text_answer(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn is_benar_salah_per_row_matrix(jb: &Value, b_rows: &[Value], scoring_mode: &str) -> bool {
    if scoring_mode == "bs_per_row" {
        return true;
    }
    if scoring_mode == "jodohkan_multi" {
        return false;
    }
    let j_type = jb.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let header_cols: Vec<String> = b_rows
        .first()
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .skip(1)
                .filter_map(|v| v.as_str().map(|s| s.to_ascii_lowercase()))
                .collect()
        })
        .unwrap_or_default();
    let header_looks_bs = header_cols.len() == 2
        && header_cols.iter().any(|h| {
            h.contains("benar")
                || h.contains("salah")
                || h.contains("sesuai")
                || h.contains("setuju")
                || h.contains("ya")
                || h.contains("tidak")
        });
    let each_row_single_key = b_rows.iter().skip(1).all(|r| {
        r.as_array()
            .map(|cols| cols.iter().skip(1).filter(|c| c.as_str() == Some("1")).count() <= 1)
            .unwrap_or(true)
    });
    (j_type == "2" || header_looks_bs) && each_row_single_key
}

/// Menghitung skor otomatis objektif per butir & agregat (Kurikulum Merdeka + Paritas Legacy).
/// - Tipe 1 (PG): 1.0 jika cocok tepat, 0.0 jika salah.
/// - Tipe 2 (PG Kompleks): default partial credit berpenalti `(correct - wrong).max(0) / keys.len()`,
///   mendukung opsi `pgk_all_or_nothing` dan `pgk_proportional`.
/// - Tipe 3 (Menjodohkan & Benar/Salah Majemuk):
///   * Jika `type == "2"` / Benar-Salah 1-pilihan-per-baris (`bs_per_row`): skor adil per baris
///     (`baris_benar / total_baris`, TANPA penalti ganda; centang >1 kolom pada 1 baris = 0 untuk baris itu).
///   * Jika Menjodohkan multi-link (`type == "1"`): partial credit anti-centang-semua `(ok - fp).max(0) / total`.
/// - Tipe 4 (Isian Singkat): pencocokan tahan spasi ganda & mendukung variasi sinonim dipisah `|`.
/// - Tipe 5 (Esai/Uraian): 0.0 pada tahap objektif (diisi oleh AI Auto-Grader atau Teacher Override).
pub fn compute_itemized_scores(
    queue: &[Value],
    tampil_counts: [i32; 5],
    bobots: [i32; 5],
    meta_map: &HashMap<i32, SoalScoringMeta>,
) -> (f64, i32, i32, Value, Vec<ItemizedScoreRow>) {
    let mut pg_benar = 0i32;
    let mut type_totals = [0.0f64; 5];
    let mut items_out = Vec::with_capacity(queue.len());

    let default_point = |idx: usize| -> f64 {
        let t = tampil_counts[idx];
        let b = bobots[idx];
        if t > 0 && b > 0 {
            f64::from(b) / f64::from(t)
        } else {
            0.0
        }
    };

    for it in queue {
        let jns_str = it.get("jenis").and_then(|v| v.as_str()).unwrap_or("1");
        let jns: i32 = jns_str.parse().unwrap_or(1);
        let id_soal = it
            .get("id_soal")
            .and_then(|v| {
                v.as_str()
                    .and_then(|s| s.parse::<i32>().ok())
                    .or_else(|| v.as_i64().map(|n| n as i32))
            })
            .unwrap_or(0);
        let meta = meta_map.get(&id_soal);
        let scoring_mode = meta.map(|m| m.scoring_mode.as_str()).unwrap_or("default");
        let jb = it.get("jawaban_benar");
        let js = it.get("jawaban_siswa");

        let ratio = match jns {
            1 => {
                let b = jb.and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_uppercase();
                let s = js.and_then(|v| v.as_str()).unwrap_or("").trim().to_ascii_uppercase();
                if !b.is_empty() && b == s {
                    pg_benar += 1;
                    1.0
                } else {
                    0.0
                }
            }
            2 => {
                let mut b_set: Vec<String> = Vec::new();
                if let Some(a) = jb.and_then(|v| v.as_array()) {
                    for x in a {
                        if let Some(s) = x.as_str().map(|v| v.trim().to_ascii_uppercase()) {
                            if !s.is_empty() && !b_set.contains(&s) {
                                b_set.push(s);
                            }
                        }
                    }
                }
                let mut s_set: Vec<String> = Vec::new();
                if let Some(a) = js.and_then(|v| v.as_array()) {
                    for x in a {
                        if let Some(s) = x.as_str().map(|v| v.trim().to_ascii_uppercase()) {
                            if !s.is_empty() && !s_set.contains(&s) {
                                s_set.push(s);
                            }
                        }
                    }
                }
                if b_set.is_empty() {
                    0.0
                } else {
                    let correct = s_set.iter().filter(|x| b_set.contains(x)).count() as i64;
                    let wrong = s_set.iter().filter(|x| !b_set.contains(x)).count() as i64;
                    match scoring_mode {
                        "pgk_all_or_nothing" | "all_or_nothing" => {
                            if correct as usize == b_set.len() && wrong == 0 {
                                1.0
                            } else {
                                0.0
                            }
                        }
                        "pgk_proportional" | "partial_proportional" => {
                            if s_set.len() <= b_set.len() {
                                (correct as f64 / b_set.len() as f64).clamp(0.0, 1.0)
                            } else {
                                let net = (correct - wrong).max(0) as f64;
                                (net / b_set.len() as f64).clamp(0.0, 1.0)
                            }
                        }
                        _ => {
                            // Default ("default" / "partial_penalty"): partial credit berpenalti pilihan salah
                            let net = (correct - wrong).max(0) as f64;
                            (net / b_set.len() as f64).clamp(0.0, 1.0)
                        }
                    }
                }
            }
            3 => {
                if let (Some(jb_val), Some(b_rows), Some(s_rows)) = (
                    jb,
                    jb.and_then(|v| v.get("jawaban")).and_then(|v| v.as_array()),
                    js.and_then(|v| v.get("jawaban")).and_then(|v| v.as_array()),
                ) {
                    if is_benar_salah_per_row_matrix(jb_val, b_rows, scoring_mode) {
                        // Benar/Salah Majemuk / Single-choice per baris: evaluasi per pernyataan tanpa penalti ganda!
                        let mut total_rows = 0i64;
                        let mut ok_rows = 0i64;
                        for (ri, r) in b_rows.iter().enumerate().skip(1) {
                            if let Some(cols) = r.as_array() {
                                let key_col = cols
                                    .iter()
                                    .enumerate()
                                    .skip(1)
                                    .find(|(_, c)| c.as_str() == Some("1"))
                                    .map(|(ci, _)| ci);
                                let Some(kc) = key_col else { continue };
                                total_rows += 1;
                                let s_cols = s_rows.get(ri).and_then(|sr| sr.as_array());
                                if let Some(sc) = s_cols {
                                    let picked_cols: Vec<usize> = sc
                                        .iter()
                                        .enumerate()
                                        .skip(1)
                                        .filter(|(_, v)| v.as_str() == Some("1"))
                                        .map(|(ci, _)| ci)
                                        .collect();
                                    // Anti-exploit: jika siswa mencentang >1 kolom (mis. Benar & Salah sekaligus) -> 0
                                    if picked_cols.len() == 1 && picked_cols[0] == kc {
                                        ok_rows += 1;
                                    }
                                }
                            }
                        }
                        if total_rows > 0 {
                            (ok_rows as f64 / total_rows as f64).clamp(0.0, 1.0)
                        } else {
                            0.0
                        }
                    } else {
                        // Menjodohkan multi-link: partial credit per pasangan dengan penalti false-positive
                        let mut pairs_total = 0i64;
                        let mut pairs_ok = 0i64;
                        let mut false_pos = 0i64;
                        for (ri, r) in b_rows.iter().enumerate().skip(1) {
                            if let Some(cols) = r.as_array() {
                                for (ci, col) in cols.iter().enumerate().skip(1) {
                                    let is_key = col.as_str() == Some("1");
                                    let picked = s_rows
                                        .get(ri)
                                        .and_then(|sr| sr.as_array())
                                        .and_then(|sc| sc.get(ci))
                                        .and_then(|v| v.as_str())
                                        == Some("1");
                                    if is_key {
                                        pairs_total += 1;
                                        if picked {
                                            pairs_ok += 1;
                                        }
                                    } else if picked {
                                        false_pos += 1;
                                    }
                                }
                            }
                        }
                        if pairs_total > 0 {
                            let net = (pairs_ok - false_pos).max(0) as f64;
                            (net / pairs_total as f64).clamp(0.0, 1.0)
                        } else {
                            0.0
                        }
                    }
                } else {
                    0.0
                }
            }
            4 => {
                let raw_key = jb.and_then(|v| v.as_str()).unwrap_or("").trim();
                let stu_norm = normalize_text_answer(js.and_then(|v| v.as_str()).unwrap_or(""));
                if raw_key.is_empty() || stu_norm.is_empty() {
                    0.0
                } else {
                    // Dukung variasi kunci sinonim dipisah `|` (mis. "Ir. Soekarno|Soekarno|Sukarno")
                    let matched = raw_key
                        .split('|')
                        .map(normalize_text_answer)
                        .filter(|k| !k.is_empty())
                        .any(|k| k == stu_norm);
                    if matched { 1.0 } else { 0.0 }
                }
            }
            _ => 0.0,
        };

        let type_idx = (jns.clamp(1, 5) - 1) as usize;
        let max_pt = meta
            .and_then(|m| m.skor_maksimal)
            .filter(|&v| v > 0.0)
            .unwrap_or_else(|| default_point(type_idx));
        let item_score = ((ratio * max_pt) * 100.0).round() / 100.0;
        if jns != 5 {
            type_totals[type_idx] += item_score;
        }

        items_out.push(ItemizedScoreRow {
            id_soal,
            jenis: jns,
            id_tp_kurmer: meta.and_then(|m| m.id_tp_kurmer),
            ratio,
            skor_maksimal: (max_pt * 100.0).round() / 100.0,
            skor_otomatis: item_score,
            benar: ratio >= 0.999,
        });
    }

    let pg_nilai = (type_totals[0] * 100.0).round() / 100.0;
    let kom_nilai = (type_totals[1] * 100.0).round() / 100.0;
    let jod_nilai = (type_totals[2] * 100.0).round() / 100.0;
    let isi_nilai = (type_totals[3] * 100.0).round() / 100.0;
    let total = ((pg_nilai + kom_nilai + jod_nilai + isi_nilai) * 100.0).round() / 100.0;
    let total_pg = queue
        .iter()
        .filter(|it| it.get("jenis").and_then(|v| v.as_str()) == Some("1"))
        .count() as i32;

    let nilai_input = json!({
        "dikoreksi": if tampil_counts[4] > 0 { "0" } else { "1" },
        "pg_benar": pg_benar,
        "pg_nilai": pg_nilai,
        "kompleks_nilai": format!("{:.2}", kom_nilai),
        "jodohkan_nilai": format!("{:.2}", jod_nilai),
        "isian_nilai": format!("{:.2}", isi_nilai),
        "essai_nilai": "0",
        "skor_total": total,
        "skor_asli": total
    });

    (total, pg_benar, total_pg, nilai_input, items_out)
}

/// Menghitung skor otomatis objektif (wrapper kompatibel mundur di atas `compute_itemized_scores`).
pub fn compute_objective_scores(
    queue: &[Value],
    tampil_counts: [i32; 5],
    bobots: [i32; 5],
) -> (f64, i32, i32, Value) {
    let empty = HashMap::new();
    let (total, pg_benar, total_pg, ni, _) =
        compute_itemized_scores(queue, tampil_counts, bobots, &empty);
    (total, pg_benar, total_pg, ni)
}

pub async fn finish_exam_atomic(
    state: &AppState,
    session_id: &str,
    username: &str,
    id_jadwal: i32,
    ip: &str,
    ua: &str,
) -> AppResult<FinishExamResponse> {
    let pool = &state.db;
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let siswa = load_siswa_identity(pool, username, period.id_tp, period.id_smt).await?;

    let jrow = sqlx::query(
        "SELECT j.id_bank, j.durasi_ujian, j.jarak, j.hasil_tampil, j.reset_login,
                b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                b.tampil_esai, b.bobot_esai
         FROM cbt_jadwal j
         INNER JOIN cbt_bank_soal b ON b.id_bank = j.id_bank
         WHERE j.id_jadwal = ?
         LIMIT 1",
    )
    .bind(id_jadwal)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Jadwal ujian tidak ditemukan.".into()))?;

    let durasi_ujian = get_i32(&jrow, "durasi_ujian");
    let jarak_menit = get_i32(&jrow, "jarak");
    let hasil_tampil = get_i32(&jrow, "hasil_tampil") == 1;
    let reset_login = get_i32(&jrow, "reset_login") == 1;

    if reset_login && !is_attempt_session_owner(state, siswa.id_siswa, id_jadwal, session_id).await {
        return Err(AppError::Forbidden(
            "Sesi pengerjaan diambil alih / terkunci. Hubungi Pengawas.".into(),
        ));
    }

    let (pk,): (i32,) = sqlx::query_as(
        "SELECT id_cbt_siswa FROM cbt_siswa WHERE id_siswa = ? AND id_jadwal = ? LIMIT 1",
    )
    .bind(siswa.id_siswa)
    .bind(id_jadwal)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan ujian tidak ditemukan.".into()))?;

    let mut tx = pool.begin().await?;
    let c = sqlx::query(
        "SELECT id_cbt_siswa, jawaban, status, mulai, COALESCE(selesai,'') AS selesai
         FROM cbt_siswa WHERE id_cbt_siswa = ? FOR UPDATE",
    )
    .bind(pk)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| AppError::NotFound("Data pengerjaan ujian tidak ditemukan.".into()))?;
    let queue = parse_exam_queue(&get_str(&c, "jawaban"));

    let id_bank = get_i32(&jrow, "id_bank");
    let tampil_arr = [
        get_i32(&jrow, "tampil_pg"),
        get_i32(&jrow, "tampil_kompleks"),
        get_i32(&jrow, "tampil_jodohkan"),
        get_i32(&jrow, "tampil_isian"),
        get_i32(&jrow, "tampil_esai"),
    ];
    let bobot_arr = [
        get_i32(&jrow, "bobot_pg"),
        get_i32(&jrow, "bobot_kompleks"),
        get_i32(&jrow, "bobot_jodohkan"),
        get_i32(&jrow, "bobot_isian"),
        get_i32(&jrow, "bobot_esai"),
    ];
    let meta_map = crate::db::kurmer_repo::load_soal_meta_map(pool, id_bank)
        .await
        .unwrap_or_default();
    let (skor_total, pg_benar, total_pg, nilai_input, itemized) =
        compute_itemized_scores(&queue, tampil_arr, bobot_arr, &meta_map);

    if get_i32(&c, "status") == 2 {
        // Idempotent response if already finished
        return Ok(FinishExamResponse {
            selesai_at: get_str(&c, "selesai"),
            hasil_tampil,
            skor_total: hasil_tampil.then_some(skor_total),
            pg_benar: hasil_tampil.then_some(pg_benar),
            total_pg: hasil_tampil.then_some(total_pg),
        });
    }

    let mulai_str = get_str(&c, "mulai");
    let (rem_sec, min_rem_sec, elapsed_hms) =
        compute_remaining_seconds(&mulai_str, durasi_ujian, jarak_menit);

    // HIGH-05: Hanya izinkan selesai lebih awal jika timer server memang sudah habis (rem_sec <= 0).
    if rem_sec > 0 && min_rem_sec > 0 {
        return Err(AppError::BadRequest(format!(
            "Tombol selesai baru terbuka dalam {} detik lagi.",
            min_rem_sec
        )));
    }

    let selesai_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let ni_json = serde_json::to_string(&nilai_input).unwrap_or_else(|_| "{}".into());

    sqlx::query(
        "UPDATE cbt_siswa SET status = 2, selesai = ?, lama_ujian = ?, nilai_input = ? WHERE id_cbt_siswa = ?",
    )
    .bind(&selesai_at)
    .bind(&elapsed_hms)
    .bind(&ni_json)
    .bind(pk)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "INSERT INTO log_ujian (id_siswa, id_jadwal, log_type, log_desc, address, agent, device, reset, finish_time)
         VALUES (?, ?, 2, 'Menyelesaikan Ujian', ?, ?, 'web', 0, ?)",
    )
    .bind(siswa.id_siswa)
    .bind(id_jadwal)
    .bind(ip)
    .bind(ua)
    .bind(&selesai_at)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    // Simpan rincian skor per butir (Kurikulum Merdeka TP & dasar koreksi detail)
    let _ = crate::db::kurmer_repo::persist_itemized_scores(
        pool,
        pk,
        id_jadwal,
        siswa.id_siswa,
        &itemized,
    )
    .await;

    // Jika ada soal Esai (jenis = 5) dan AI aktif, antrekan job auto-grading asinkron (zero timeout bagi siswa!)
    let has_essay = itemized.iter().any(|it| it.jenis == 5);
    if has_essay && state.config.ai_provider != "disabled" {
        let provider_ready = state.config.ai_provider == "ollama"
            || !state.config.ai_api_key.trim().is_empty();
        if provider_ready {
            if let Ok(_) =
                crate::db::kurmer_repo::enqueue_ai_grading_job(pool, pk, id_jadwal, None).await
            {
                state.ai_grading_notify.notify_one();
            }
        }
    }

    Ok(FinishExamResponse {
        selesai_at,
        hasil_tampil,
        skor_total: hasil_tampil.then_some(skor_total),
        pg_benar: hasil_tampil.then_some(pg_benar),
        total_pg: hasil_tampil.then_some(total_pg),
    })
}

pub async fn list_student_nilai(
    pool: &MySqlPool,
    username: &str,
) -> AppResult<Vec<StudentNilaiRow>> {
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif belum diatur.".into()))?;
    let siswa = load_siswa_identity(pool, username, period.id_tp, period.id_smt).await?;

    let rows = sqlx::query(
        "SELECT cs.id_jadwal, cs.jawaban, cs.nilai_input, COALESCE(cs.mulai,'') AS mulai,
                COALESCE(cs.selesai,'') AS selesai, COALESCE(cs.lama_ujian,'00:00:00') AS lama_ujian,
                COALESCE(jn.kode_jenis, 'CBT') AS kode_jenis, b.bank_kode,
                COALESCE(m.nama_mapel, '-') AS nama_mapel, j.hasil_tampil,
                b.tampil_pg, b.bobot_pg, b.tampil_kompleks, b.bobot_kompleks,
                b.tampil_jodohkan, b.bobot_jodohkan, b.tampil_isian, b.bobot_isian,
                b.tampil_esai, b.bobot_esai
         FROM cbt_siswa cs
         INNER JOIN cbt_jadwal j ON j.id_jadwal = cs.id_jadwal
         INNER JOIN cbt_bank_soal b ON b.id_bank = cs.id_bank
         LEFT JOIN cbt_jenis jn ON jn.id_jenis = j.id_jenis
         LEFT JOIN master_mapel m ON m.id_mapel = b.bank_mapel_id
         WHERE cs.id_siswa = ? AND cs.status = 2 AND j.id_tp = ? AND j.id_smt = ?
         ORDER BY cs.id_cbt_siswa DESC",
    )
    .bind(siswa.id_siswa)
    .bind(period.id_tp.to_string())
    .bind(period.id_smt.to_string())
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            let hasil_tampil = get_i32(&r, "hasil_tampil") == 1;
            let ni_raw = get_str(&r, "nilai_input");
            let ni_val = parse_json_or_php_serialized(&ni_raw)
                .or_else(|| serde_json::from_str::<Value>(&ni_raw).ok());

            let parsed_skor = ni_val.as_ref().and_then(|v| v.get("skor_total")).and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse::<f64>().ok()))
            });

            let (skor, pgb, tpg) = if hasil_tampil {
                if let Some(sk) = parsed_skor {
                    let pb = ni_val.as_ref().and_then(|v| v.get("pg_benar")).and_then(|v| v.as_i64()).map(|n| n as i32);
                    (Some(sk), pb, Some(get_i32(&r, "tampil_pg")))
                } else {
                    let queue = parse_exam_queue(&get_str(&r, "jawaban"));
                    let (sk, pb, tp, _) = compute_objective_scores(
                        &queue,
                        [
                            get_i32(&r, "tampil_pg"),
                            get_i32(&r, "tampil_kompleks"),
                            get_i32(&r, "tampil_jodohkan"),
                            get_i32(&r, "tampil_isian"),
                            get_i32(&r, "tampil_esai"),
                        ],
                        [
                            get_i32(&r, "bobot_pg"),
                            get_i32(&r, "bobot_kompleks"),
                            get_i32(&r, "bobot_jodohkan"),
                            get_i32(&r, "bobot_isian"),
                            get_i32(&r, "bobot_esai"),
                        ],
                    );
                    (Some(sk), Some(pb), Some(tp))
                }
            } else {
                (None, None, None)
            };

            StudentNilaiRow {
                id_jadwal: get_i32(&r, "id_jadwal"),
                kode_jenis: get_str(&r, "kode_jenis"),
                bank_kode: get_str(&r, "bank_kode"),
                nama_mapel: get_str(&r, "nama_mapel"),
                mulai: get_str(&r, "mulai"),
                selesai: get_str(&r, "selesai"),
                lama_ujian: get_str(&r, "lama_ujian"),
                hasil_tampil,
                skor_total: skor,
                pg_benar: pgb,
                total_pg: tpg,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{
        build_student_question_dto, compute_itemized_scores, compute_objective_scores,
        LoadedSoalRow, SoalScoringMeta,
    };
    use serde_json::json;
    use std::collections::HashMap;

    #[test]
    fn student_question_dto_never_leaks_answer_keys() {
        let soals = vec![
            LoadedSoalRow {
                id_soal: 101,
                jenis: 1,
                nomor_soal: 1,
                soal: "<p>Ibu kota Indonesia?</p>".into(),
                opsi_a: "<p>Bandung</p>".into(),
                opsi_b: "<p>Jakarta</p>".into(),
                opsi_c: "<p>Surabaya</p>".into(),
                opsi_d: "".into(),
                opsi_e: "".into(),
                jawaban: "B".into(),
            },
            LoadedSoalRow {
                id_soal: 102,
                jenis: 3,
                nomor_soal: 1,
                soal: "<p>Jodohkan</p>".into(),
                opsi_a: "".into(),
                opsi_b: "".into(),
                opsi_c: "".into(),
                opsi_d: "".into(),
                opsi_e: "".into(),
                jawaban: r##"{"model":"2","type":"1","jawaban":[["#","KunciRahasiaCol1","Col2"],["Baris1","1","0"]]}"##.into(),
            },
        ];

        let queue = vec![
            json!({
                "id_soal": "101",
                "jenis": "1",
                "no_soal_alias": 1,
                "jawaban_benar": "B",
                "opsi_alias_a": "C",
                "opsi_alias_b": "A",
                "opsi_alias_c": "B",
                "opsi_alias_d": "",
                "opsi_alias_e": ""
            }),
            json!({
                "id_soal": "102",
                "jenis": "3",
                "no_soal_alias": 2,
                "jawaban_benar": {"jawaban":[["#","KunciRahasiaCol1","Col2"],["Baris1","1","0"]]},
                "jawaban_siswa": null
            }),
        ];

        let (_slots, q1) = build_student_question_dto(&queue, &soals, 1, 600, 0).unwrap();
        let json1 = serde_json::to_string(&q1).unwrap();
        assert!(!json1.contains("jawaban_benar"));

        let (_slots2, q2) = build_student_question_dto(&queue, &soals, 2, 600, 0).unwrap();
        assert_eq!(q2.jodohkan_rows[0].cells, vec![false, false]);
    }

    #[test]
    fn objective_scoring_matches_legacy_weights() {
        let queue = vec![
            json!({"jenis":"1","jawaban_benar":"B","jawaban_siswa":"B"}),
            json!({"jenis":"1","jawaban_benar":"A","jawaban_siswa":"C"}),
            json!({"jenis":"4","jawaban_benar":"Jakarta","jawaban_siswa":"jakarta"}),
        ];
        let (total, pg_benar, total_pg, _) =
            compute_objective_scores(&queue, [2, 0, 0, 1, 0], [80, 0, 0, 20, 0]);
        assert_eq!(pg_benar, 1);
        assert_eq!(total_pg, 2);
        assert!((total - 60.0).abs() < 0.01);
    }

    #[test]
    fn scoring_blocks_kompleks_duplicate_and_jodohkan_all_true_exploits() {
        // Duplikat ["A","A","A","A"] untuk kunci ["A","B"] hanya boleh 50% (0.5), BUKAN 200%!
        // Pilih semua ["A","B","C","D","E"] (2 benar - 3 salah = 0) harus 0%!
        let q_dup = vec![
            json!({"jenis":"2","jawaban_benar":["A","B"],"jawaban_siswa":["A","A","A","A"]}),
            json!({"jenis":"2","jawaban_benar":["A","B"],"jawaban_siswa":["A","B","C","D","E"]}),
        ];
        let (tot_dup, _, _, _) = compute_objective_scores(&q_dup, [0, 2, 0, 0, 0], [0, 100, 0, 0, 0]);
        assert!((tot_dup - 25.0).abs() < 0.01, "Expected 25.0, got {tot_dup}");

        // Menjodohkan pilih semua "1" (2 benar, 2 false-positive -> net 0) harus 0%!
        let q_jod = vec![json!({
            "jenis": "3",
            "jawaban_benar": {"jawaban": [["#","C1","C2"],["R1","1","0"],["R2","0","1"]]},
            "jawaban_siswa": {"jawaban": [["#","C1","C2"],["R1","1","1"],["R2","1","1"]]}
        })];
        let (tot_jod, _, _, _) = compute_objective_scores(&q_jod, [0, 0, 1, 0, 0], [0, 0, 100, 0, 0]);
        assert!((tot_jod - 0.0).abs() < 0.01, "Expected 0.0 for all-true exploit, got {tot_jod}");
    }

    #[test]
    fn benar_salah_majemuk_per_row_and_isian_synonyms_and_item_max_score() {
        // 4 pernyataan Benar/Salah (type="2"): siswa benar 3 dari 4 -> WAJIB 75% (bukan 50% double penalty!)
        let bs_key = json!({
            "model": "2",
            "type": "2",
            "jawaban": [
                ["#", "Benar", "Salah"],
                ["Pernyataan 1", "1", "0"],
                ["Pernyataan 2", "0", "1"],
                ["Pernyataan 3", "1", "0"],
                ["Pernyataan 4", "0", "1"]
            ]
        });
        let bs_ans_3of4 = json!({
            "jawaban": [
                ["#", "Benar", "Salah"],
                ["Pernyataan 1", "1", "0"],
                ["Pernyataan 2", "0", "1"],
                ["Pernyataan 3", "1", "0"],
                ["Pernyataan 4", "1", "0"]
            ]
        });
        // Exploit: centang Benar DAN Salah sekaligus di 1 baris -> baris tersebut 0!
        let bs_ans_double_tick = json!({
            "jawaban": [
                ["#", "Benar", "Salah"],
                ["Pernyataan 1", "1", "1"],
                ["Pernyataan 2", "1", "1"],
                ["Pernyataan 3", "1", "1"],
                ["Pernyataan 4", "1", "1"]
            ]
        });

        let queue = vec![
            json!({"id_soal": "501", "jenis": "3", "jawaban_benar": bs_key, "jawaban_siswa": bs_ans_3of4}),
            json!({"id_soal": "502", "jenis": "3", "jawaban_benar": bs_key, "jawaban_siswa": bs_ans_double_tick}),
            json!({"id_soal": "503", "jenis": "4", "jawaban_benar": "Soekarno|Ir. Soekarno|Bung Karno", "jawaban_siswa": "bung karno"}),
        ];

        let mut meta_map = HashMap::new();
        meta_map.insert(
            501,
            SoalScoringMeta {
                id_tp_kurmer: Some(10),
                skor_maksimal: Some(20.0),
                scoring_mode: "default".into(),
                rubrik_penilaian: None,
            },
        );
        meta_map.insert(
            502,
            SoalScoringMeta {
                id_tp_kurmer: Some(10),
                skor_maksimal: Some(20.0),
                scoring_mode: "bs_per_row".into(),
                rubrik_penilaian: None,
            },
        );
        meta_map.insert(
            503,
            SoalScoringMeta {
                id_tp_kurmer: Some(11),
                skor_maksimal: Some(10.0),
                scoring_mode: "default".into(),
                rubrik_penilaian: None,
            },
        );

        let (total, _, _, _, items) =
            compute_itemized_scores(&queue, [0, 0, 2, 1, 0], [0, 0, 40, 10, 0], &meta_map);

        // 501: 3/4 * 20 = 15.0; 502: 0.0; 503: 10.0 -> total = 25.0
        assert!((items[0].ratio - 0.75).abs() < 0.001, "3/4 BS must be 0.75, got {}", items[0].ratio);
        assert!((items[0].skor_otomatis - 15.0).abs() < 0.01);
        assert!((items[1].skor_otomatis - 0.0).abs() < 0.01, "Double-tick BS row must score 0");
        assert!((items[2].skor_otomatis - 10.0).abs() < 0.01, "Isian synonym match must score full");
        assert!((total - 25.0).abs() < 0.01, "Expected 25.0, got {total}");
    }
}
