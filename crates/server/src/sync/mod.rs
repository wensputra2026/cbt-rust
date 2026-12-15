use crate::db::auth_repo::get_active_period;
use crate::db::cbt_bank_repo::refresh_bank_soal_status;
use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use cbt_shared::kurmer_ai::{
    SyncEntityStats, SyncLogRow, SyncPagePayload, SyncRequest, SyncRunResult,
};
use cbt_shared::legacy_codec::extract_kelas_ids;
use chrono::{Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::MySqlPool;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

// === CANONICAL SNAPSHOT FORMAT ===

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncSnapshot {
    #[serde(default)]
    pub schema_version: String,
    #[serde(default)]
    pub exported_at: String,
    #[serde(default)]
    pub source_school: String,
    #[serde(default)]
    pub tahun: Vec<SyncTahun>,
    #[serde(default)]
    pub semester: Vec<SyncSemester>,
    #[serde(default)]
    pub jurusan: Vec<SyncJurusan>,
    #[serde(default)]
    pub mapel: Vec<SyncMapel>,
    #[serde(default)]
    pub guru: Vec<SyncGuru>,
    #[serde(default)]
    pub kelas: Vec<SyncKelas>,
    #[serde(default)]
    pub siswa: Vec<SyncSiswa>,
    #[serde(default)]
    pub cbt_jenis: Vec<SyncCbtJenis>,
    #[serde(default)]
    pub cbt_ruang: Vec<SyncCbtRuang>,
    #[serde(default)]
    pub cbt_sesi: Vec<SyncCbtSesi>,
    #[serde(default)]
    pub bank_soal: Vec<SyncBankSoal>,
    #[serde(default)]
    pub soal: Vec<SyncSoal>,
    #[serde(default)]
    pub jadwal: Vec<SyncJadwal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncTahun {
    pub id_tp: i32,
    pub tahun: String,
    #[serde(default)]
    pub active: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSemester {
    pub id_smt: i32,
    pub smt: String,
    pub nama_smt: String,
    #[serde(default)]
    pub active: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncJurusan {
    pub id_jurusan: i32,
    pub kode_jurusan: String,
    pub nama_jurusan: String,
    #[serde(default = "default_one")]
    pub status: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncMapel {
    pub id_mapel: i32,
    pub kode: String,
    pub nama_mapel: String,
    #[serde(default = "default_kelompok")]
    pub kelompok: String,
    #[serde(default = "default_one")]
    pub status: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncGuru {
    pub id_guru: i32,
    #[serde(default)]
    pub nip: String,
    pub nama_guru: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub no_hp: String,
    #[serde(default)]
    pub jenis_kelamin: String,
    #[serde(default)]
    pub foto: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncKelas {
    pub id_kelas: i32,
    pub id_tp: i32,
    pub id_smt: i32,
    pub kode_kelas: String,
    pub nama_kelas: String,
    pub level_id: i32,
    #[serde(default)]
    pub jurusan_id: i32,
    #[serde(default)]
    pub guru_id: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSiswa {
    pub id_siswa: i32,
    #[serde(default)]
    pub nisn: String,
    #[serde(default)]
    pub nis: String,
    pub nama: String,
    #[serde(default)]
    pub jenis_kelamin: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub agama: String,
    #[serde(default)]
    pub kelas_awal: String,
    #[serde(default)]
    pub tahun_masuk: String,
    #[serde(default)]
    pub foto: String,
    #[serde(default)]
    pub id_kelas: Option<i32>,
    #[serde(default)]
    pub id_tp: Option<i32>,
    #[serde(default)]
    pub id_smt: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCbtJenis {
    pub id_jenis: i32,
    pub nama_jenis: String,
    pub kode_jenis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCbtRuang {
    pub id_ruang: i32,
    pub nama_ruang: String,
    pub kode_ruang: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCbtSesi {
    pub id_sesi: i32,
    pub nama_sesi: String,
    pub kode_sesi: String,
    #[serde(default)]
    pub waktu_mulai: String,
    #[serde(default)]
    pub waktu_akhir: String,
    #[serde(default = "default_one")]
    pub aktif: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncBankSoal {
    pub id_bank: i32,
    #[serde(default = "default_one")]
    pub bank_jenis_id: i32,
    pub bank_kode: String,
    #[serde(default)]
    pub bank_nama: String,
    #[serde(default)]
    pub bank_level: String,
    #[serde(default)]
    pub bank_kelas_ids: Vec<i32>,
    #[serde(default)]
    pub bank_mapel_id: Option<i32>,
    #[serde(default)]
    pub bank_jurusan_id: i32,
    #[serde(default)]
    pub bank_guru_id: Option<i32>,
    #[serde(default)]
    pub id_tp: i32,
    #[serde(default)]
    pub id_smt: i32,
    #[serde(default = "default_opsi")]
    pub opsi: i32,
    #[serde(default)]
    pub kkm: i32,
    #[serde(default)]
    pub tampil_pg: i32,
    #[serde(default)]
    pub bobot_pg: i32,
    #[serde(default)]
    pub tampil_kompleks: i32,
    #[serde(default)]
    pub bobot_kompleks: i32,
    #[serde(default)]
    pub tampil_jodohkan: i32,
    #[serde(default)]
    pub bobot_jodohkan: i32,
    #[serde(default)]
    pub tampil_isian: i32,
    #[serde(default)]
    pub bobot_isian: i32,
    #[serde(default)]
    pub tampil_esai: i32,
    #[serde(default)]
    pub bobot_esai: i32,
    #[serde(default = "default_one")]
    pub status: i32,
    #[serde(default)]
    pub soal_agama: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSoal {
    pub id_soal: i32,
    pub bank_id: i32,
    #[serde(default)]
    pub mapel_id: i32,
    pub jenis: i32,
    pub nomor_soal: i32,
    #[serde(default)]
    pub soal: String,
    #[serde(default)]
    pub opsi_a: String,
    #[serde(default)]
    pub opsi_b: String,
    #[serde(default)]
    pub opsi_c: String,
    #[serde(default)]
    pub opsi_d: String,
    #[serde(default)]
    pub opsi_e: String,
    #[serde(default)]
    pub jawaban: String,
    #[serde(default = "default_one")]
    pub tampilkan: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncJadwal {
    pub id_jadwal: i32,
    #[serde(default)]
    pub id_tp: i32,
    #[serde(default)]
    pub id_smt: i32,
    pub id_bank: i32,
    #[serde(default = "default_one")]
    pub id_jenis: i32,
    #[serde(default)]
    pub tgl_mulai: String,
    #[serde(default)]
    pub tgl_selesai: String,
    #[serde(default = "default_durasi")]
    pub durasi_ujian: i32,
    #[serde(default)]
    pub acak_soal: i32,
    #[serde(default)]
    pub acak_opsi: i32,
    #[serde(default)]
    pub hasil_tampil: i32,
    #[serde(default)]
    pub token: i32,
    #[serde(default = "default_one")]
    pub status: i32,
    #[serde(default)]
    pub reset_login: i32,
    #[serde(default)]
    pub jarak: i32,
    #[serde(default = "default_one")]
    pub jam_ke: i32,
}

fn default_one() -> i32 {
    1
}
fn default_opsi() -> i32 {
    5
}
fn default_durasi() -> i32 {
    60
}
fn default_kelompok() -> String {
    "A".to_string()
}

// === HELPERS ===

pub fn sha256_json<T: Serialize>(val: &T) -> String {
    let bytes = serde_json::to_vec(val).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

pub fn normalize_host(url: &str) -> String {
    let trimmed = url.trim().to_ascii_lowercase();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(&trimmed);
    let host = without_scheme
        .split('/')
        .next()
        .unwrap_or("manual-snapshot")
        .trim();
    if host.is_empty() {
        "manual-snapshot".to_string()
    } else {
        host.chars().take(120).collect()
    }
}

fn wants_entity(selected: &[String], name: &str) -> bool {
    if selected.is_empty() {
        return true;
    }
    selected.iter().any(|s| s.eq_ignore_ascii_case(name) || s == "all")
}

/// Mengekstrak jalur relatif `/uploads/...` dari teks HTML soal/opsi untuk sinkronisasi media delta.
pub fn extract_upload_paths(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = html;
    while let Some(pos) = rest.find("uploads/") {
        let after = &rest[pos..];
        let end = after
            .find(|c: char| matches!(c, '"' | '\'' | ' ' | ')' | '<' | '>' | '\\' | '\n' | '\r'))
            .unwrap_or(after.len());
        let candidate = after[..end].trim_start_matches('/');
        if candidate.starts_with("uploads/")
            && !candidate.contains("..")
            && candidate.len() <= 240
        {
            out.push(candidate.to_string());
        }
        rest = &after[end..];
    }
    out
}

fn is_safe_media_ext(rel_path: &str) -> bool {
    let low = rel_path.to_ascii_lowercase();
    low.ends_with(".png")
        || low.ends_with(".jpg")
        || low.ends_with(".jpeg")
        || low.ends_with(".gif")
        || low.ends_with(".webp")
        || low.ends_with(".svg")
        || low.ends_with(".mp3")
        || low.ends_with(".ogg")
        || low.ends_with(".mp4")
}

async fn lookup_map(
    pool: &MySqlPool,
    host: &str,
    entity: &str,
    remote_id: i32,
    natural_key: &str,
) -> AppResult<Option<(i32, String)>> {
    if remote_id > 0 {
        let by_rid = sqlx::query(
            "SELECT local_id, content_hash FROM sync_external_map
             WHERE source_host = ? AND entity_type = ? AND remote_id = ? LIMIT 1",
        )
        .bind(host)
        .bind(entity)
        .bind(remote_id.to_string())
        .fetch_optional(pool)
        .await?;
        if let Some(r) = by_rid {
            return Ok(Some((get_i32(&r, "local_id"), get_str(&r, "content_hash"))));
        }
    }
    if !natural_key.is_empty() {
        let by_nk = sqlx::query(
            "SELECT local_id, content_hash FROM sync_external_map
             WHERE source_host = ? AND entity_type = ? AND natural_key = ? LIMIT 1",
        )
        .bind(host)
        .bind(entity)
        .bind(natural_key)
        .fetch_optional(pool)
        .await?;
        if let Some(r) = by_nk {
            return Ok(Some((get_i32(&r, "local_id"), get_str(&r, "content_hash"))));
        }
    }
    Ok(None)
}

async fn upsert_map(
    pool: &MySqlPool,
    host: &str,
    entity: &str,
    remote_id: i32,
    natural_key: &str,
    local_id: i32,
    content_hash: &str,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO sync_external_map
         (source_host, entity_type, remote_id, natural_key, local_id, content_hash, last_synced)
         VALUES (?, ?, ?, ?, ?, ?, NOW())
         ON DUPLICATE KEY UPDATE
           natural_key = VALUES(natural_key),
           local_id = VALUES(local_id),
           content_hash = VALUES(content_hash),
           last_synced = NOW()",
    )
    .bind(host)
    .bind(entity)
    .bind(remote_id.to_string())
    .bind(natural_key)
    .bind(local_id)
    .bind(content_hash)
    .execute(pool)
    .await?;
    Ok(())
}

// === 1. EXPORT LOCAL SNAPSHOT (UNTUK SERVER PUSAT -> KLIEN LOKAL) ===

pub async fn export_local_snapshot(pool: &MySqlPool) -> AppResult<SyncSnapshot> {
    let school: Option<(String,)> =
        sqlx::query_as("SELECT COALESCE(sekolah, 'Sekolah') FROM setting LIMIT 1")
            .fetch_optional(pool)
            .await?;
    let source_school = school.map(|s| s.0).unwrap_or_else(|| "CBT Rust".into());

    let tahun = sqlx::query("SELECT id_tp, tahun, active FROM master_tp ORDER BY id_tp ASC")
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|r| SyncTahun {
            id_tp: get_i32(&r, "id_tp"),
            tahun: get_str(&r, "tahun"),
            active: get_i32(&r, "active"),
        })
        .collect();

    let semester = sqlx::query(
        "SELECT id_smt, smt, nama_smt, active FROM master_smt ORDER BY id_smt ASC",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncSemester {
        id_smt: get_i32(&r, "id_smt"),
        smt: get_str(&r, "smt"),
        nama_smt: get_str(&r, "nama_smt"),
        active: get_i32(&r, "active"),
    })
    .collect();

    let jurusan = sqlx::query(
        "SELECT id_jurusan, kode_jurusan, nama_jurusan, status FROM master_jurusan ORDER BY id_jurusan ASC",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncJurusan {
        id_jurusan: get_i32(&r, "id_jurusan"),
        kode_jurusan: get_str(&r, "kode_jurusan"),
        nama_jurusan: get_str(&r, "nama_jurusan"),
        status: get_i32(&r, "status"),
    })
    .collect();

    let mapel = sqlx::query(
        "SELECT id_mapel, kode, nama_mapel, kelompok, status FROM master_mapel ORDER BY id_mapel ASC",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncMapel {
        id_mapel: get_i32(&r, "id_mapel"),
        kode: get_str(&r, "kode"),
        nama_mapel: get_str(&r, "nama_mapel"),
        kelompok: get_str(&r, "kelompok"),
        status: get_i32(&r, "status"),
    })
    .collect();

    let guru = sqlx::query(
        "SELECT id_guru, COALESCE(nip,'') AS nip, nama_guru, COALESCE(username,'') AS username,
                COALESCE(password,'') AS password, COALESCE(email,'') AS email,
                COALESCE(no_hp,'') AS no_hp, COALESCE(jenis_kelamin,'') AS jenis_kelamin,
                COALESCE(foto,'') AS foto
         FROM master_guru ORDER BY id_guru ASC",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncGuru {
        id_guru: get_i32(&r, "id_guru"),
        nip: get_str(&r, "nip"),
        nama_guru: get_str(&r, "nama_guru"),
        username: get_str(&r, "username"),
        password: get_str(&r, "password"),
        email: get_str(&r, "email"),
        no_hp: get_str(&r, "no_hp"),
        jenis_kelamin: get_str(&r, "jenis_kelamin"),
        foto: get_str(&r, "foto"),
    })
    .collect();

    let period = get_active_period(pool).await?;
    let (act_tp, act_smt) = period.map(|p| (p.id_tp, p.id_smt)).unwrap_or((1, 1));

    let kelas = sqlx::query(
        "SELECT id_kelas, id_tp, id_smt, kode_kelas, nama_kelas, level_id, jurusan_id, guru_id
         FROM master_kelas WHERE id_tp = ? AND id_smt = ? ORDER BY id_kelas ASC",
    )
    .bind(act_tp)
    .bind(act_smt)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncKelas {
        id_kelas: get_i32(&r, "id_kelas"),
        id_tp: get_i32(&r, "id_tp"),
        id_smt: get_i32(&r, "id_smt"),
        kode_kelas: get_str(&r, "kode_kelas"),
        nama_kelas: get_str(&r, "nama_kelas"),
        level_id: get_i32(&r, "level_id"),
        jurusan_id: get_i32(&r, "jurusan_id"),
        guru_id: get_opt_i32(&r, "guru_id"),
    })
    .collect();

    let siswa = sqlx::query(
        "SELECT s.id_siswa, COALESCE(s.nisn,'') AS nisn, COALESCE(s.nis,'') AS nis,
                s.nama, COALESCE(s.jenis_kelamin,'') AS jenis_kelamin,
                COALESCE(s.username,'') AS username, COALESCE(s.password,'') AS password,
                COALESCE(s.agama,'') AS agama, COALESCE(s.kelas_awal,'') AS kelas_awal,
                COALESCE(s.tahun_masuk,'') AS tahun_masuk, COALESCE(s.foto,'') AS foto,
                ks.id_kelas, ks.id_tp, ks.id_smt
         FROM master_siswa s
         LEFT JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         ORDER BY s.id_siswa ASC",
    )
    .bind(act_tp)
    .bind(act_smt)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncSiswa {
        id_siswa: get_i32(&r, "id_siswa"),
        nisn: get_str(&r, "nisn"),
        nis: get_str(&r, "nis"),
        nama: get_str(&r, "nama"),
        jenis_kelamin: get_str(&r, "jenis_kelamin"),
        username: get_str(&r, "username"),
        password: get_str(&r, "password"),
        agama: get_str(&r, "agama"),
        kelas_awal: get_str(&r, "kelas_awal"),
        tahun_masuk: get_str(&r, "tahun_masuk"),
        foto: get_str(&r, "foto"),
        id_kelas: get_opt_i32(&r, "id_kelas"),
        id_tp: get_opt_i32(&r, "id_tp"),
        id_smt: get_opt_i32(&r, "id_smt"),
    })
    .collect();

    let cbt_jenis = sqlx::query("SELECT id_jenis, nama_jenis, kode_jenis FROM cbt_jenis ORDER BY id_jenis ASC")
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|r| SyncCbtJenis {
            id_jenis: get_i32(&r, "id_jenis"),
            nama_jenis: get_str(&r, "nama_jenis"),
            kode_jenis: get_str(&r, "kode_jenis"),
        })
        .collect();

    let cbt_ruang = sqlx::query("SELECT id_ruang, nama_ruang, kode_ruang FROM cbt_ruang ORDER BY id_ruang ASC")
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(|r| SyncCbtRuang {
            id_ruang: get_i32(&r, "id_ruang"),
            nama_ruang: get_str(&r, "nama_ruang"),
            kode_ruang: get_str(&r, "kode_ruang"),
        })
        .collect();

    let cbt_sesi = sqlx::query(
        "SELECT id_sesi, nama_sesi, kode_sesi, waktu_mulai, waktu_akhir, aktif FROM cbt_sesi ORDER BY id_sesi ASC",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncCbtSesi {
        id_sesi: get_i32(&r, "id_sesi"),
        nama_sesi: get_str(&r, "nama_sesi"),
        kode_sesi: get_str(&r, "kode_sesi"),
        waktu_mulai: get_str(&r, "waktu_mulai"),
        waktu_akhir: get_str(&r, "waktu_akhir"),
        aktif: get_i32(&r, "aktif"),
    })
    .collect();

    let bank_soal: Vec<SyncBankSoal> = sqlx::query(
        "SELECT * FROM cbt_bank_soal WHERE id_tp = ? AND id_smt = ? ORDER BY id_bank ASC",
    )
    .bind(act_tp)
    .bind(act_smt)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncBankSoal {
        id_bank: get_i32(&r, "id_bank"),
        bank_jenis_id: get_i32(&r, "bank_jenis_id"),
        bank_kode: get_str(&r, "bank_kode"),
        bank_nama: get_str(&r, "bank_nama"),
        bank_level: get_str(&r, "bank_level"),
        bank_kelas_ids: extract_kelas_ids(&get_str(&r, "bank_kelas")),
        bank_mapel_id: get_opt_i32(&r, "bank_mapel_id"),
        bank_jurusan_id: get_i32(&r, "bank_jurusan_id"),
        bank_guru_id: get_opt_i32(&r, "bank_guru_id"),
        id_tp: get_i32(&r, "id_tp"),
        id_smt: get_i32(&r, "id_smt"),
        opsi: get_i32(&r, "opsi"),
        kkm: get_i32(&r, "kkm"),
        tampil_pg: get_i32(&r, "tampil_pg"),
        bobot_pg: get_i32(&r, "bobot_pg"),
        tampil_kompleks: get_i32(&r, "tampil_kompleks"),
        bobot_kompleks: get_i32(&r, "bobot_kompleks"),
        tampil_jodohkan: get_i32(&r, "tampil_jodohkan"),
        bobot_jodohkan: get_i32(&r, "bobot_jodohkan"),
        tampil_isian: get_i32(&r, "tampil_isian"),
        bobot_isian: get_i32(&r, "bobot_isian"),
        tampil_esai: get_i32(&r, "tampil_esai"),
        bobot_esai: get_i32(&r, "bobot_esai"),
        status: get_i32(&r, "status"),
        soal_agama: get_str(&r, "soal_agama"),
    })
    .collect();

    let bank_ids: Vec<i32> = bank_soal.iter().map(|b| b.id_bank).collect();
    let mut soal = Vec::new();
    if !bank_ids.is_empty() {
        let mut qb = sqlx::QueryBuilder::<sqlx::MySql>::new(
            "SELECT id_soal, bank_id, mapel_id, jenis, nomor_soal, COALESCE(soal,'') AS soal,
                    COALESCE(opsi_a,'') AS opsi_a, COALESCE(opsi_b,'') AS opsi_b,
                    COALESCE(opsi_c,'') AS opsi_c, COALESCE(opsi_d,'') AS opsi_d,
                    COALESCE(opsi_e,'') AS opsi_e, COALESCE(jawaban,'') AS jawaban, tampilkan
             FROM cbt_soal WHERE bank_id IN (",
        );
        {
            let mut sep = qb.separated(", ");
            for bid in &bank_ids {
                sep.push_bind(*bid);
            }
        }
        qb.push(") ORDER BY bank_id ASC, jenis ASC, nomor_soal ASC");
        for r in qb.build().fetch_all(pool).await? {
            soal.push(SyncSoal {
                id_soal: get_i32(&r, "id_soal"),
                bank_id: get_i32(&r, "bank_id"),
                mapel_id: get_i32(&r, "mapel_id"),
                jenis: get_i32(&r, "jenis"),
                nomor_soal: get_i32(&r, "nomor_soal"),
                soal: get_str(&r, "soal"),
                opsi_a: get_str(&r, "opsi_a"),
                opsi_b: get_str(&r, "opsi_b"),
                opsi_c: get_str(&r, "opsi_c"),
                opsi_d: get_str(&r, "opsi_d"),
                opsi_e: get_str(&r, "opsi_e"),
                jawaban: get_str(&r, "jawaban"),
                tampilkan: get_i32(&r, "tampilkan"),
            });
        }
    }

    let jadwal = sqlx::query(
        "SELECT id_jadwal, id_tp, id_smt, id_bank, id_jenis, tgl_mulai, tgl_selesai,
                durasi_ujian, acak_soal, acak_opsi, hasil_tampil, token, status,
                reset_login, jarak, jam_ke
         FROM cbt_jadwal WHERE id_tp = ? AND id_smt = ? ORDER BY id_jadwal ASC",
    )
    .bind(act_tp.to_string())
    .bind(act_smt.to_string())
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|r| SyncJadwal {
        id_jadwal: get_i32(&r, "id_jadwal"),
        id_tp: get_i32(&r, "id_tp"),
        id_smt: get_i32(&r, "id_smt"),
        id_bank: get_i32(&r, "id_bank"),
        id_jenis: get_i32(&r, "id_jenis"),
        tgl_mulai: get_str(&r, "tgl_mulai"),
        tgl_selesai: get_str(&r, "tgl_selesai"),
        durasi_ujian: get_i32(&r, "durasi_ujian"),
        acak_soal: get_i32(&r, "acak_soal"),
        acak_opsi: get_i32(&r, "acak_opsi"),
        hasil_tampil: get_i32(&r, "hasil_tampil"),
        token: get_i32(&r, "token"),
        status: get_i32(&r, "status"),
        reset_login: get_i32(&r, "reset_login"),
        jarak: get_i32(&r, "jarak"),
        jam_ke: get_i32(&r, "jam_ke"),
    })
    .collect();

    Ok(SyncSnapshot {
        schema_version: "1.0".into(),
        exported_at: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        source_school,
        tahun,
        semester,
        jurusan,
        mapel,
        guru,
        kelas,
        siswa,
        cbt_jenis,
        cbt_ruang,
        cbt_sesi,
        bank_soal,
        soal,
        jadwal,
    })
}

// === 2. FETCH SNAPSHOT DARI SERVER PUSAT / JSON ===

fn parse_snapshot_str(raw: &str) -> AppResult<SyncSnapshot> {
    let val: Value = serde_json::from_str(raw)
        .map_err(|e| AppError::BadRequest(format!("Format JSON snapshot tidak valid: {e}")))?;
    // Dukung baik respon ApiResponse `{ success, data: SyncSnapshot }` maupun SyncSnapshot langsung
    let target = if val.get("data").is_some() && val.get("success").is_some() {
        val.get("data").cloned().unwrap_or(val)
    } else {
        val
    };
    serde_json::from_value::<SyncSnapshot>(target).map_err(|e| {
        AppError::BadRequest(format!(
            "Struktur JSON snapshot tidak sesuai skema sinkronisasi CBT: {e}"
        ))
    })
}

async fn fetch_remote_snapshot(state: &AppState, req: &SyncRequest) -> AppResult<SyncSnapshot> {
    let mode = req.mode.trim().to_ascii_lowercase();
    let base_url = req.source_url.trim().trim_end_matches('/');

    match mode.as_str() {
        "json_snapshot" => {
            let raw = req
                .raw_snapshot_json
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    AppError::BadRequest(
                        "Tempelkan JSON snapshot hasil ekspor dari server pusat terlebih dahulu."
                            .into(),
                    )
                })?;
            parse_snapshot_str(raw)
        }
        "cbt_rust_api" => {
            if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
                return Err(AppError::BadRequest(
                    "URL server pusat harus diawali http:// atau https:// (mis. https://server.smanben.sch.id)."
                        .into(),
                ));
            }
            let token = req
                .api_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(state.config.sync_api_token.trim());
            let endpoint = format!("{base_url}/api/v1/sync/export");
            let mut builder = state.http_client.get(&endpoint);
            if !token.is_empty() {
                builder = builder.header("X-Sync-Token", token);
            }
            let resp = builder.send().await.map_err(|e| {
                AppError::Internal(format!(
                    "Gagal menghubungi server pusat ({endpoint}): {e}. Pastikan server online dan dapat diakses."
                ))
            })?;
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            if !status.is_success() {
                let snippet: String = text.chars().take(280).collect();
                return Err(AppError::BadRequest(format!(
                    "Server pusat ({endpoint}) menolak permintaan (HTTP {}): {}",
                    status.as_u16(),
                    snippet
                )));
            }
            parse_snapshot_str(&text)
        }
        "legacy_ci3" => {
            if !base_url.starts_with("http://") && !base_url.starts_with("https://") {
                return Err(AppError::BadRequest(
                    "URL server CI3 pusat harus diawali http:// atau https://.".into(),
                ));
            }
            let username = req.username.as_deref().map(str::trim).unwrap_or("");
            let password = req.password.as_deref().unwrap_or("");
            if username.is_empty() || password.is_empty() {
                return Err(AppError::BadRequest(
                    "Mode Legacy CI3 memerlukan Username & Password Admin server pusat.".into(),
                ));
            }
            let client = reqwest::Client::builder()
                .cookie_store(true)
                .timeout(Duration::from_secs(45))
                .user_agent("CBT-Rust-Sync/1.0")
                .build()
                .map_err(|e| AppError::Internal(format!("Gagal membuat HTTP client: {e}")))?;

            // Coba ambil CSRF cookie CI3 dari halaman login terlebih dahulu
            let _ = client.get(base_url).send().await;

            // Login ke CI3 Ion Auth / Auth::cek_login
            let login_url = format!("{base_url}/auth/cek_login");
            let login_resp = client
                .post(&login_url)
                .form(&[("identity", username), ("password", password)])
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!(
                        "Gagal terhubung ke server CI3 ({login_url}): {e}"
                    ))
                })?;
            let login_status = login_resp.status();
            if !login_status.is_success() && !login_status.is_redirection() {
                return Err(AppError::BadRequest(format!(
                    "Login ke server CI3 ({login_url}) gagal dengan HTTP {}.",
                    login_status.as_u16()
                )));
            }

            // Coba endpoint export JSON terstruktur jika sudah dipasang di server pusat
            let export_url = format!("{base_url}/api/v1/sync/export");
            let token = req
                .api_token
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(state.config.sync_api_token.trim());
            let mut req_b = client.get(&export_url);
            if !token.is_empty() {
                req_b = req_b.header("X-Sync-Token", token);
            }
            if let Ok(r) = req_b.send().await {
                if r.status().is_success() {
                    if let Ok(txt) = r.text().await {
                        if let Ok(snap) = parse_snapshot_str(&txt) {
                            return Ok(snap);
                        }
                    }
                }
            }

            Err(AppError::BadRequest(
                "Server pusat CI3 berhasil dihubungi namun endpoint JSON terstruktur '/api/v1/sync/export' belum tersedia pada server tersebut. Gunakan mode 'CBT Rust Sync API' setelah upgrade server pusat atau ekspor snapshot JSON."
                    .into(),
            ))
        }
        other => Err(AppError::BadRequest(format!(
            "Mode sinkronisasi '{other}' tidak valid. Gunakan 'cbt_rust_api', 'legacy_ci3', atau 'json_snapshot'."
        ))),
    }
}

// === 3. ENGINE SINKRONISASI IDEMPOTEN ANTI-DOBEL ===

pub async fn get_sync_page_payload(state: &AppState) -> AppResult<SyncPagePayload> {
    let rows = sqlx::query(
        "SELECT id_sync, source_url, sync_mode, is_dry_run, status,
                inserted_cnt, updated_cnt, skipped_cnt, conflict_cnt, media_cnt,
                error_msg,
                DATE_FORMAT(created_at, '%Y-%m-%d %H:%i:%s') AS created_at,
                DATE_FORMAT(finished_at, '%Y-%m-%d %H:%i:%s') AS finished_at
         FROM sync_job_logs
         ORDER BY id_sync DESC
         LIMIT 30",
    )
    .fetch_all(&state.db)
    .await?;

    let logs = rows
        .into_iter()
        .map(|r| SyncLogRow {
            id_sync: get_i64(&r, "id_sync"),
            source_url: get_str(&r, "source_url"),
            sync_mode: get_str(&r, "sync_mode"),
            is_dry_run: get_i32(&r, "is_dry_run") != 0,
            status: get_str(&r, "status"),
            inserted_cnt: get_i32(&r, "inserted_cnt"),
            updated_cnt: get_i32(&r, "updated_cnt"),
            skipped_cnt: get_i32(&r, "skipped_cnt"),
            conflict_cnt: get_i32(&r, "conflict_cnt"),
            media_cnt: get_i32(&r, "media_cnt"),
            error_msg: get_opt_str(&r, "error_msg"),
            created_at: get_str(&r, "created_at"),
            finished_at: get_opt_str(&r, "finished_at"),
        })
        .collect();

    Ok(SyncPagePayload {
        default_url: state.config.sync_default_url.clone(),
        has_local_token: !state.config.sync_api_token.trim().is_empty(),
        logs,
    })
}

pub async fn run_idempotent_sync(
    state: &AppState,
    user_id: u32,
    req: &SyncRequest,
    is_dry_run: bool,
) -> AppResult<SyncRunResult> {
    let source_url = if req.source_url.trim().is_empty() {
        state.config.sync_default_url.clone()
    } else {
        req.source_url.trim().to_string()
    };
    let mode = req.mode.trim().to_ascii_lowercase();
    let host = normalize_host(&source_url);

    // Catat awal job di sync_job_logs
    let log_res = sqlx::query(
        "INSERT INTO sync_job_logs (source_url, sync_mode, is_dry_run, triggered_by, status)
         VALUES (?, ?, ?, ?, 'running')",
    )
    .bind(&source_url)
    .bind(&mode)
    .bind(if is_dry_run { 1i8 } else { 0i8 })
    .bind(user_id)
    .execute(&state.db)
    .await?;
    let id_sync = log_res.last_insert_id() as i64;

    let exec_result = execute_sync_inner(state, req, &source_url, &mode, &host, is_dry_run, id_sync).await;

    match exec_result {
        Ok(res) => {
            let summary_json = serde_json::to_string(&res.entities).unwrap_or_else(|_| "[]".into());
            let _ = sqlx::query(
                "UPDATE sync_job_logs
                 SET status = 'done',
                     inserted_cnt = ?, updated_cnt = ?, skipped_cnt = ?, conflict_cnt = ?, media_cnt = ?,
                     summary_json = ?, finished_at = NOW()
                 WHERE id_sync = ?",
            )
            .bind(res.total_inserted as i32)
            .bind(res.total_updated as i32)
            .bind(res.total_skipped as i32)
            .bind(res.total_conflicts as i32)
            .bind(res.media_downloaded as i32)
            .bind(&summary_json)
            .bind(id_sync)
            .execute(&state.db)
            .await;
            Ok(res)
        }
        Err(err) => {
            let _ = sqlx::query(
                "UPDATE sync_job_logs
                 SET status = 'failed', error_msg = ?, finished_at = NOW()
                 WHERE id_sync = ?",
            )
            .bind(err.to_string())
            .bind(id_sync)
            .execute(&state.db)
            .await;
            Err(err)
        }
    }
}

async fn execute_sync_inner(
    state: &AppState,
    req: &SyncRequest,
    source_url: &str,
    mode: &str,
    host: &str,
    is_dry_run: bool,
    id_sync: i64,
) -> AppResult<SyncRunResult> {
    let snap = fetch_remote_snapshot(state, req).await?;
    let pool = &state.db;
    let period = get_active_period(pool)
        .await?
        .ok_or_else(|| AppError::BadRequest("Periode aktif lokal belum diatur.".into()))?;

    let mut entity_stats: Vec<SyncEntityStats> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    // Peta remote_id -> local_id untuk seluruh relasi FK (urutan topologis!)
    let mut map_tp: HashMap<i32, i32> = HashMap::new();
    let mut map_smt: HashMap<i32, i32> = HashMap::new();
    let mut map_jurusan: HashMap<i32, i32> = HashMap::new();
    let mut map_mapel: HashMap<i32, i32> = HashMap::new();
    let mut map_guru: HashMap<i32, i32> = HashMap::new();
    let mut map_kelas: HashMap<i32, i32> = HashMap::new();
    let mut map_jenis: HashMap<i32, i32> = HashMap::new();
    let mut map_bank: HashMap<i32, i32> = HashMap::new();
    let mut touched_banks: HashSet<i32> = HashSet::new();
    let mut media_paths: HashSet<String> = HashSet::new();

    // Muat peta eksisting untuk host ini agar FK dapat di-resolve meskipun beberapa entitas tidak dicentang ulang
    let existing_maps = sqlx::query(
        "SELECT entity_type, remote_id, local_id FROM sync_external_map WHERE source_host = ?",
    )
    .bind(host)
    .fetch_all(pool)
    .await?;
    for r in existing_maps {
        let et = get_str(&r, "entity_type");
        let Ok(rid) = get_str(&r, "remote_id").parse::<i32>() else {
            continue;
        };
        let lid = get_i32(&r, "local_id");
        match et.as_str() {
            "tahun" => { map_tp.insert(rid, lid); }
            "semester" => { map_smt.insert(rid, lid); }
            "jurusan" => { map_jurusan.insert(rid, lid); }
            "mapel" => { map_mapel.insert(rid, lid); }
            "guru" => { map_guru.insert(rid, lid); }
            "kelas" => { map_kelas.insert(rid, lid); }
            "cbt_jenis" => { map_jenis.insert(rid, lid); }
            "bank_soal" => { map_bank.insert(rid, lid); }
            _ => {}
        }
    }

    // 1. TAHUN PELAJARAN
    if wants_entity(&req.entities, "tahun") && !snap.tahun.is_empty() {
        let mut st = SyncEntityStats {
            entity: "tahun".into(),
            remote_count: snap.tahun.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for item in &snap.tahun {
            let nk = item.tahun.trim().to_ascii_uppercase();
            let hash = sha256_json(item);
            if let Some((lid, old_h)) = lookup_map(pool, host, "tahun", item.id_tp, &nk).await? {
                map_tp.insert(item.id_tp, lid);
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    upsert_map(pool, host, "tahun", item.id_tp, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
                continue;
            }
            let local: Option<(i32,)> =
                sqlx::query_as("SELECT id_tp FROM master_tp WHERE UPPER(TRIM(tahun)) = ? LIMIT 1")
                    .bind(&nk)
                    .fetch_optional(pool)
                    .await?;
            if let Some((lid,)) = local {
                map_tp.insert(item.id_tp, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "tahun", item.id_tp, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query("INSERT INTO master_tp (tahun, active) VALUES (?, 0)")
                        .bind(item.tahun.trim())
                        .execute(pool)
                        .await?;
                    let lid = res.last_insert_id() as i32;
                    map_tp.insert(item.id_tp, lid);
                    upsert_map(pool, host, "tahun", item.id_tp, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 2. SEMESTER
    if wants_entity(&req.entities, "semester") && !snap.semester.is_empty() {
        let mut st = SyncEntityStats {
            entity: "semester".into(),
            remote_count: snap.semester.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for item in &snap.semester {
            let nk = item.smt.trim().to_ascii_uppercase();
            let hash = sha256_json(item);
            let local: Option<(i32,)> =
                sqlx::query_as("SELECT id_smt FROM master_smt WHERE UPPER(TRIM(smt)) = ? LIMIT 1")
                    .bind(&nk)
                    .fetch_optional(pool)
                    .await?;
            if let Some((lid,)) = local {
                map_smt.insert(item.id_smt, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "semester", item.id_smt, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                st.skipped += 1;
            }
        }
        entity_stats.push(st);
    }

    // 3. JURUSAN
    if wants_entity(&req.entities, "jurusan") && !snap.jurusan.is_empty() {
        let mut st = SyncEntityStats {
            entity: "jurusan".into(),
            remote_count: snap.jurusan.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for item in &snap.jurusan {
            let nk = item.kode_jurusan.trim().to_ascii_uppercase();
            let hash = sha256_json(item);
            if let Some((lid, old_h)) = lookup_map(pool, host, "jurusan", item.id_jurusan, &nk).await? {
                map_jurusan.insert(item.id_jurusan, lid);
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query("UPDATE master_jurusan SET nama_jurusan = ?, status = ? WHERE id_jurusan = ?")
                        .bind(item.nama_jurusan.trim())
                        .bind(item.status)
                        .bind(lid)
                        .execute(pool)
                        .await?;
                    upsert_map(pool, host, "jurusan", item.id_jurusan, &nk, lid, &hash).await?;
                }
                st.updated += 1;
                continue;
            }
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_jurusan FROM master_jurusan WHERE UPPER(TRIM(kode_jurusan)) = ? LIMIT 1",
            )
            .bind(&nk)
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                map_jurusan.insert(item.id_jurusan, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "jurusan", item.id_jurusan, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO master_jurusan (kode_jurusan, nama_jurusan, status, deletable) VALUES (?, ?, ?, 1)",
                    )
                    .bind(item.kode_jurusan.trim())
                    .bind(item.nama_jurusan.trim())
                    .bind(item.status)
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    map_jurusan.insert(item.id_jurusan, lid);
                    upsert_map(pool, host, "jurusan", item.id_jurusan, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 4. MATA PELAJARAN
    if wants_entity(&req.entities, "mapel") && !snap.mapel.is_empty() {
        let mut st = SyncEntityStats {
            entity: "mapel".into(),
            remote_count: snap.mapel.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for item in &snap.mapel {
            let nk = format!(
                "{}|{}",
                item.kode.trim().to_ascii_uppercase(),
                item.nama_mapel.trim().to_ascii_uppercase()
            );
            let hash = sha256_json(item);
            if let Some((lid, old_h)) = lookup_map(pool, host, "mapel", item.id_mapel, &nk).await? {
                map_mapel.insert(item.id_mapel, lid);
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query(
                        "UPDATE master_mapel SET nama_mapel = ?, kode = ?, kelompok = ?, status = ? WHERE id_mapel = ?",
                    )
                    .bind(item.nama_mapel.trim())
                    .bind(item.kode.trim())
                    .bind(item.kelompok.trim())
                    .bind(item.status)
                    .bind(lid)
                    .execute(pool)
                    .await?;
                    upsert_map(pool, host, "mapel", item.id_mapel, &nk, lid, &hash).await?;
                }
                st.updated += 1;
                continue;
            }
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_mapel FROM master_mapel
                 WHERE UPPER(TRIM(kode)) = ? OR UPPER(TRIM(nama_mapel)) = ? LIMIT 1",
            )
            .bind(item.kode.trim().to_ascii_uppercase())
            .bind(item.nama_mapel.trim().to_ascii_uppercase())
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                map_mapel.insert(item.id_mapel, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "mapel", item.id_mapel, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO master_mapel (nama_mapel, kode, kelompok, bobot_p, bobot_k, jenjang, urutan, status, deletable, urutan_tampil)
                         VALUES (?, ?, ?, 0, 0, 0, 0, ?, 1, 0)",
                    )
                    .bind(item.nama_mapel.trim())
                    .bind(item.kode.trim())
                    .bind(if item.kelompok.trim().is_empty() { "A" } else { item.kelompok.trim() })
                    .bind(item.status)
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    map_mapel.insert(item.id_mapel, lid);
                    upsert_map(pool, host, "mapel", item.id_mapel, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 5. GURU
    if wants_entity(&req.entities, "guru") && !snap.guru.is_empty() {
        let mut st = SyncEntityStats {
            entity: "guru".into(),
            remote_count: snap.guru.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for item in &snap.guru {
            let nk = if !item.nip.trim().is_empty() && item.nip.trim() != "-" {
                format!("NIP:{}", item.nip.trim())
            } else if !item.username.trim().is_empty() {
                format!("USR:{}", item.username.trim().to_ascii_lowercase())
            } else {
                format!("NM:{}", item.nama_guru.trim().to_ascii_uppercase())
            };
            let hash = sha256_json(item);
            if let Some((lid, old_h)) = lookup_map(pool, host, "guru", item.id_guru, &nk).await? {
                map_guru.insert(item.id_guru, lid);
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query(
                        "UPDATE master_guru SET nama_guru = ?, nip = ?, email = ?, no_hp = ?, jenis_kelamin = ? WHERE id_guru = ?",
                    )
                    .bind(item.nama_guru.trim())
                    .bind(item.nip.trim())
                    .bind(item.email.trim())
                    .bind(item.no_hp.trim())
                    .bind(item.jenis_kelamin.trim())
                    .bind(lid)
                    .execute(pool)
                    .await?;
                    upsert_map(pool, host, "guru", item.id_guru, &nk, lid, &hash).await?;
                }
                st.updated += 1;
                continue;
            }
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_guru FROM master_guru
                 WHERE (TRIM(COALESCE(nip,'')) <> '' AND TRIM(nip) <> '-' AND TRIM(nip) = ?)
                    OR (TRIM(COALESCE(username,'')) <> '' AND LOWER(TRIM(username)) = ?)
                 LIMIT 1",
            )
            .bind(item.nip.trim())
            .bind(item.username.trim().to_ascii_lowercase())
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                map_guru.insert(item.id_guru, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "guru", item.id_guru, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO master_guru (nip, nama_guru, username, password, email, no_hp, jenis_kelamin, foto)
                         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                    )
                    .bind(item.nip.trim())
                    .bind(item.nama_guru.trim())
                    .bind(item.username.trim())
                    .bind(item.password.trim())
                    .bind(item.email.trim())
                    .bind(item.no_hp.trim())
                    .bind(item.jenis_kelamin.trim())
                    .bind(item.foto.trim())
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    map_guru.insert(item.id_guru, lid);
                    upsert_map(pool, host, "guru", item.id_guru, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 6. KELAS
    if wants_entity(&req.entities, "kelas") && !snap.kelas.is_empty() {
        let mut st = SyncEntityStats {
            entity: "kelas".into(),
            remote_count: snap.kelas.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for item in &snap.kelas {
            let local_tp = map_tp.get(&item.id_tp).copied().unwrap_or(period.id_tp);
            let local_smt = map_smt.get(&item.id_smt).copied().unwrap_or(period.id_smt);
            let local_jur = map_jurusan.get(&item.jurusan_id).copied().unwrap_or(item.jurusan_id);
            let local_guru = item.guru_id.and_then(|g| map_guru.get(&g).copied().or(Some(g)));
            let nk = format!(
                "{}|{}|{}",
                item.kode_kelas.trim().to_ascii_uppercase(),
                local_tp,
                local_smt
            );
            let hash = sha256_json(item);
            if let Some((lid, old_h)) = lookup_map(pool, host, "kelas", item.id_kelas, &nk).await? {
                map_kelas.insert(item.id_kelas, lid);
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query(
                        "UPDATE master_kelas SET nama_kelas = ?, level_id = ?, jurusan_id = ?, guru_id = COALESCE(?, guru_id)
                         WHERE id_kelas = ?",
                    )
                    .bind(item.nama_kelas.trim())
                    .bind(item.level_id)
                    .bind(local_jur)
                    .bind(local_guru)
                    .bind(lid)
                    .execute(pool)
                    .await?;
                    upsert_map(pool, host, "kelas", item.id_kelas, &nk, lid, &hash).await?;
                }
                st.updated += 1;
                continue;
            }
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_kelas FROM master_kelas
                 WHERE id_tp = ? AND id_smt = ?
                   AND (UPPER(TRIM(kode_kelas)) = ? OR UPPER(TRIM(nama_kelas)) = ?)
                 LIMIT 1",
            )
            .bind(local_tp)
            .bind(local_smt)
            .bind(item.kode_kelas.trim().to_ascii_uppercase())
            .bind(item.nama_kelas.trim().to_ascii_uppercase())
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                map_kelas.insert(item.id_kelas, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "kelas", item.id_kelas, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO master_kelas (id_tp, id_smt, nama_kelas, kode_kelas, jurusan_id, level_id, guru_id, siswa_id, jumlah_siswa, set_siswa)
                         VALUES (?, ?, ?, ?, ?, ?, ?, NULL, '[]', '0')",
                    )
                    .bind(local_tp)
                    .bind(local_smt)
                    .bind(item.nama_kelas.trim())
                    .bind(item.kode_kelas.trim())
                    .bind(local_jur)
                    .bind(item.level_id)
                    .bind(local_guru)
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    map_kelas.insert(item.id_kelas, lid);
                    upsert_map(pool, host, "kelas", item.id_kelas, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 7. SISWA
    if wants_entity(&req.entities, "siswa") && !snap.siswa.is_empty() {
        let mut st = SyncEntityStats {
            entity: "siswa".into(),
            remote_count: snap.siswa.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for item in &snap.siswa {
            let nk = if !item.nisn.trim().is_empty() {
                format!("NISN:{}", item.nisn.trim())
            } else if !item.nis.trim().is_empty() {
                format!("NIS:{}", item.nis.trim())
            } else {
                format!("USR:{}", item.username.trim().to_ascii_lowercase())
            };
            let hash = sha256_json(item);
            if let Some((lid, old_h)) = lookup_map(pool, host, "siswa", item.id_siswa, &nk).await? {
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query(
                        "UPDATE master_siswa SET nama = ?, jenis_kelamin = ?, agama = ? WHERE id_siswa = ?",
                    )
                    .bind(item.nama.trim())
                    .bind(item.jenis_kelamin.trim())
                    .bind(item.agama.trim())
                    .bind(lid)
                    .execute(pool)
                    .await?;
                    upsert_map(pool, host, "siswa", item.id_siswa, &nk, lid, &hash).await?;
                }
                st.updated += 1;
                continue;
            }
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_siswa FROM master_siswa
                 WHERE (TRIM(COALESCE(nisn,'')) <> '' AND TRIM(nisn) = ?)
                    OR (TRIM(COALESCE(nis,'')) <> '' AND TRIM(nis) = ?)
                    OR (TRIM(COALESCE(username,'')) <> '' AND LOWER(TRIM(username)) = ?)
                 LIMIT 1",
            )
            .bind(item.nisn.trim())
            .bind(item.nis.trim())
            .bind(item.username.trim().to_ascii_lowercase())
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                if !is_dry_run {
                    upsert_map(pool, host, "siswa", item.id_siswa, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO master_siswa (nisn, nis, nama, jenis_kelamin, username, password, kelas_awal, tahun_masuk, agama, foto)
                         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    )
                    .bind(item.nisn.trim())
                    .bind(item.nis.trim())
                    .bind(item.nama.trim())
                    .bind(item.jenis_kelamin.trim())
                    .bind(item.username.trim())
                    .bind(item.password.trim())
                    .bind(item.kelas_awal.trim())
                    .bind(item.tahun_masuk.trim())
                    .bind(item.agama.trim())
                    .bind(item.foto.trim())
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    // Tautkan ke kelas_siswa jika id_kelas tersedia
                    if let Some(rkls) = item.id_kelas {
                        if let Some(&lkls) = map_kelas.get(&rkls) {
                            let ltp = item.id_tp.and_then(|t| map_tp.get(&t).copied()).unwrap_or(period.id_tp);
                            let lsmt = item.id_smt.and_then(|s| map_smt.get(&s).copied()).unwrap_or(period.id_smt);
                            let id_ks = format!("{ltp}{lsmt}{lid}");
                            let _ = sqlx::query(
                                "INSERT IGNORE INTO kelas_siswa (id_kelas_siswa, id_tp, id_smt, id_siswa, id_kelas)
                                 VALUES (?, ?, ?, ?, ?)",
                            )
                            .bind(&id_ks)
                            .bind(ltp)
                            .bind(lsmt)
                            .bind(lid)
                            .bind(lkls)
                            .execute(pool)
                            .await;
                        }
                    }
                    upsert_map(pool, host, "siswa", item.id_siswa, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 8. CBT SETUP (JENIS, RUANG, SESI)
    if wants_entity(&req.entities, "cbt_setup") {
        let mut st = SyncEntityStats {
            entity: "cbt_setup".into(),
            remote_count: snap.cbt_jenis.len() + snap.cbt_ruang.len() + snap.cbt_sesi.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for j in &snap.cbt_jenis {
            let nk = j.kode_jenis.trim().to_ascii_uppercase();
            let hash = sha256_json(j);
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_jenis FROM cbt_jenis WHERE UPPER(TRIM(kode_jenis)) = ? LIMIT 1",
            )
            .bind(&nk)
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                map_jenis.insert(j.id_jenis, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "cbt_jenis", j.id_jenis, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query("INSERT INTO cbt_jenis (nama_jenis, kode_jenis) VALUES (?, ?)")
                        .bind(j.nama_jenis.trim())
                        .bind(j.kode_jenis.trim())
                        .execute(pool)
                        .await?;
                    let lid = res.last_insert_id() as i32;
                    map_jenis.insert(j.id_jenis, lid);
                    upsert_map(pool, host, "cbt_jenis", j.id_jenis, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        for r in &snap.cbt_ruang {
            let nk = r.kode_ruang.trim().to_ascii_uppercase();
            let hash = sha256_json(r);
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_ruang FROM cbt_ruang WHERE UPPER(TRIM(kode_ruang)) = ? LIMIT 1",
            )
            .bind(&nk)
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                if !is_dry_run {
                    upsert_map(pool, host, "cbt_ruang", r.id_ruang, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query("INSERT INTO cbt_ruang (nama_ruang, kode_ruang) VALUES (?, ?)")
                        .bind(r.nama_ruang.trim())
                        .bind(r.kode_ruang.trim())
                        .execute(pool)
                        .await?;
                    let lid = res.last_insert_id() as i32;
                    upsert_map(pool, host, "cbt_ruang", r.id_ruang, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        for s in &snap.cbt_sesi {
            let nk = s.kode_sesi.trim().to_ascii_uppercase();
            let hash = sha256_json(s);
            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_sesi FROM cbt_sesi WHERE UPPER(TRIM(kode_sesi)) = ? LIMIT 1",
            )
            .bind(&nk)
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                if !is_dry_run {
                    upsert_map(pool, host, "cbt_sesi", s.id_sesi, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO cbt_sesi (nama_sesi, kode_sesi, waktu_mulai, waktu_akhir, aktif) VALUES (?, ?, ?, ?, ?)",
                    )
                    .bind(s.nama_sesi.trim())
                    .bind(s.kode_sesi.trim())
                    .bind(s.waktu_mulai.trim())
                    .bind(s.waktu_akhir.trim())
                    .bind(s.aktif)
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    upsert_map(pool, host, "cbt_sesi", s.id_sesi, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        if st.remote_count > 0 {
            entity_stats.push(st);
        }
    }

    // 9. BANK SOAL (unik pada bank_kode — dicek dulu agar tidak pernah Error 1062!)
    if wants_entity(&req.entities, "bank_soal") && !snap.bank_soal.is_empty() {
        let mut st = SyncEntityStats {
            entity: "bank_soal".into(),
            remote_count: snap.bank_soal.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        let now_dt = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        for b in &snap.bank_soal {
            let nk = b.bank_kode.trim().to_ascii_uppercase();
            let hash = sha256_json(b);
            let local_tp = map_tp.get(&b.id_tp).copied().unwrap_or(period.id_tp);
            let local_smt = map_smt.get(&b.id_smt).copied().unwrap_or(period.id_smt);
            let local_mapel = b.bank_mapel_id.and_then(|m| map_mapel.get(&m).copied().or(Some(m)));
            let local_guru = b.bank_guru_id.and_then(|g| map_guru.get(&g).copied().or(Some(g)));
            let local_jenis = map_jenis.get(&b.bank_jenis_id).copied().unwrap_or(b.bank_jenis_id.max(1));
            let local_jur = map_jurusan.get(&b.bank_jurusan_id).copied().unwrap_or(b.bank_jurusan_id);
            let mapped_kelas: Vec<Value> = b
                .bank_kelas_ids
                .iter()
                .map(|kid| {
                    let lkid = map_kelas.get(kid).copied().unwrap_or(*kid);
                    json!({ "kelas_id": lkid.to_string() })
                })
                .collect();
            let bank_kelas_json = serde_json::to_string(&mapped_kelas).unwrap_or_else(|_| "[]".into());

            if let Some((lid, old_h)) = lookup_map(pool, host, "bank_soal", b.id_bank, &nk).await? {
                map_bank.insert(b.id_bank, lid);
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query(
                        "UPDATE cbt_bank_soal
                         SET bank_nama = ?, bank_level = ?, bank_kelas = ?, bank_mapel_id = COALESCE(?, bank_mapel_id),
                             opsi = ?, kkm = ?, tampil_pg = ?, bobot_pg = ?, tampil_kompleks = ?, bobot_kompleks = ?,
                             tampil_jodohkan = ?, bobot_jodohkan = ?, tampil_isian = ?, bobot_isian = ?,
                             tampil_esai = ?, bobot_esai = ?, status = ?
                         WHERE id_bank = ?",
                    )
                    .bind(if b.bank_nama.trim().is_empty() { b.bank_kode.trim() } else { b.bank_nama.trim() })
                    .bind(b.bank_level.trim())
                    .bind(&bank_kelas_json)
                    .bind(local_mapel)
                    .bind(b.opsi.clamp(2, 5))
                    .bind(b.kkm)
                    .bind(b.tampil_pg)
                    .bind(b.bobot_pg)
                    .bind(b.tampil_kompleks)
                    .bind(b.bobot_kompleks)
                    .bind(b.tampil_jodohkan)
                    .bind(b.bobot_jodohkan)
                    .bind(b.tampil_isian)
                    .bind(b.bobot_isian)
                    .bind(b.tampil_esai)
                    .bind(b.bobot_esai)
                    .bind(b.status)
                    .bind(lid)
                    .execute(pool)
                    .await?;
                    upsert_map(pool, host, "bank_soal", b.id_bank, &nk, lid, &hash).await?;
                    touched_banks.insert(lid);
                }
                st.updated += 1;
                continue;
            }

            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_bank FROM cbt_bank_soal WHERE UPPER(TRIM(bank_kode)) = ? LIMIT 1",
            )
            .bind(&nk)
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                map_bank.insert(b.id_bank, lid);
                if !is_dry_run {
                    upsert_map(pool, host, "bank_soal", b.id_bank, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO cbt_bank_soal
                         (bank_jenis_id, bank_kode, bank_nama, bank_level, bank_kelas, bank_mapel_id, bank_jurusan_id,
                          bank_guru_id, id_tp, id_smt, opsi, kkm, jml_soal, tampil_pg, bobot_pg,
                          jml_kompleks, tampil_kompleks, bobot_kompleks, jml_jodohkan, tampil_jodohkan, bobot_jodohkan,
                          jml_isian, tampil_isian, bobot_isian, jml_esai, tampil_esai, bobot_esai,
                          date, status, status_soal, soal_agama)
                         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, 0, ?, ?, 0, ?, ?, 0, ?, ?, 0, ?, ?, ?, ?, 0, ?)",
                    )
                    .bind(local_jenis)
                    .bind(b.bank_kode.trim())
                    .bind(if b.bank_nama.trim().is_empty() { b.bank_kode.trim() } else { b.bank_nama.trim() })
                    .bind(b.bank_level.trim())
                    .bind(&bank_kelas_json)
                    .bind(local_mapel)
                    .bind(local_jur)
                    .bind(local_guru)
                    .bind(local_tp)
                    .bind(local_smt)
                    .bind(b.opsi.clamp(2, 5))
                    .bind(b.kkm)
                    .bind(b.tampil_pg)
                    .bind(b.bobot_pg)
                    .bind(b.tampil_kompleks)
                    .bind(b.bobot_kompleks)
                    .bind(b.tampil_jodohkan)
                    .bind(b.bobot_jodohkan)
                    .bind(b.tampil_isian)
                    .bind(b.bobot_isian)
                    .bind(b.tampil_esai)
                    .bind(b.bobot_esai)
                    .bind(&now_dt)
                    .bind(b.status)
                    .bind(if b.soal_agama.trim().is_empty() { "-" } else { b.soal_agama.trim() })
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    map_bank.insert(b.id_bank, lid);
                    upsert_map(pool, host, "bank_soal", b.id_bank, &nk, lid, &hash).await?;
                    touched_banks.insert(lid);
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 10. BUTIR SOAL (`cbt_soal` — kunci natural `(local_bank_id, jenis, nomor_soal)`)
    if wants_entity(&req.entities, "soal") && !snap.soal.is_empty() {
        let mut st = SyncEntityStats {
            entity: "soal".into(),
            remote_count: snap.soal.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        let now_ts = Utc::now().timestamp() as i32;
        for s in &snap.soal {
            let Some(&local_bank) = map_bank.get(&s.bank_id) else {
                if is_dry_run {
                    // Pada dry-run bank baru belum punya local_id -> estimasi insert
                    st.inserted += 1;
                } else {
                    st.conflicts += 1;
                    if st.notes.len() < 5 {
                        st.notes.push(format!(
                            "Soal remote #{} dilewati karena bank remote #{} belum terpetakan.",
                            s.id_soal, s.bank_id
                        ));
                    }
                }
                continue;
            };

            // Kumpulkan path media untuk delta download
            if req.sync_media {
                for txt in [&s.soal, &s.opsi_a, &s.opsi_b, &s.opsi_c, &s.opsi_d, &s.opsi_e] {
                    for p in extract_upload_paths(txt) {
                        media_paths.insert(p);
                    }
                }
            }

            let nk = format!("{}|{}|{}", local_bank, s.jenis, s.nomor_soal);
            let hash = sha256_json(s);
            let local_mapel = map_mapel.get(&s.mapel_id).copied().unwrap_or(s.mapel_id);

            if let Some((lid, old_h)) = lookup_map(pool, host, "soal", s.id_soal, &nk).await? {
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query(
                        "UPDATE cbt_soal
                         SET soal = ?, opsi_a = ?, opsi_b = ?, opsi_c = ?, opsi_d = ?, opsi_e = ?,
                             jawaban = ?, tampilkan = ?, updated_on = ?
                         WHERE id_soal = ?",
                    )
                    .bind(&s.soal)
                    .bind(&s.opsi_a)
                    .bind(&s.opsi_b)
                    .bind(&s.opsi_c)
                    .bind(&s.opsi_d)
                    .bind(&s.opsi_e)
                    .bind(&s.jawaban)
                    .bind(s.tampilkan)
                    .bind(now_ts)
                    .bind(lid)
                    .execute(pool)
                    .await?;
                    upsert_map(pool, host, "soal", s.id_soal, &nk, lid, &hash).await?;
                    touched_banks.insert(local_bank);
                }
                st.updated += 1;
                continue;
            }

            let local: Option<(i32,)> = sqlx::query_as(
                "SELECT id_soal FROM cbt_soal WHERE bank_id = ? AND jenis = ? AND nomor_soal = ? LIMIT 1",
            )
            .bind(local_bank)
            .bind(s.jenis)
            .bind(s.nomor_soal)
            .fetch_optional(pool)
            .await?;
            if let Some((lid,)) = local {
                if !is_dry_run {
                    upsert_map(pool, host, "soal", s.id_soal, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO cbt_soal
                         (bank_id, mapel_id, jenis, nomor_soal, soal, opsi_a, opsi_b, opsi_c, opsi_d, opsi_e,
                          jawaban, created_on, updated_on, tampilkan, deskripsi, kesulitan, timer, timer_menit)
                         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '', 1, 0, 0)",
                    )
                    .bind(local_bank)
                    .bind(local_mapel)
                    .bind(s.jenis.clamp(1, 5))
                    .bind(s.nomor_soal)
                    .bind(&s.soal)
                    .bind(&s.opsi_a)
                    .bind(&s.opsi_b)
                    .bind(&s.opsi_c)
                    .bind(&s.opsi_d)
                    .bind(&s.opsi_e)
                    .bind(&s.jawaban)
                    .bind(now_ts)
                    .bind(now_ts)
                    .bind(s.tampilkan)
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    upsert_map(pool, host, "soal", s.id_soal, &nk, lid, &hash).await?;
                    touched_banks.insert(local_bank);
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // 11. JADWAL UJIAN (`cbt_jadwal` — unik pada `id_bank`, aman dari Error 1062 dan TIDAK menyentuh `cbt_siswa`)
    if wants_entity(&req.entities, "jadwal") && !snap.jadwal.is_empty() {
        let mut st = SyncEntityStats {
            entity: "jadwal".into(),
            remote_count: snap.jadwal.len(),
            inserted: 0,
            updated: 0,
            skipped: 0,
            conflicts: 0,
            notes: vec![],
        };
        for j in &snap.jadwal {
            let Some(&local_bank) = map_bank.get(&j.id_bank) else {
                if is_dry_run {
                    st.inserted += 1;
                } else {
                    st.conflicts += 1;
                }
                continue;
            };
            let local_tp = map_tp.get(&j.id_tp).copied().unwrap_or(period.id_tp);
            let local_smt = map_smt.get(&j.id_smt).copied().unwrap_or(period.id_smt);
            let local_jenis = map_jenis.get(&j.id_jenis).copied().unwrap_or(j.id_jenis.max(1));
            let nk = format!("BANK:{local_bank}");
            let hash = sha256_json(j);

            if let Some((lid, old_h)) = lookup_map(pool, host, "jadwal", j.id_jadwal, &nk).await? {
                if old_h == hash {
                    st.skipped += 1;
                    continue;
                }
                if !is_dry_run {
                    sqlx::query(
                        "UPDATE cbt_jadwal
                         SET id_jenis = ?, tgl_mulai = ?, tgl_selesai = ?, durasi_ujian = ?,
                             acak_soal = ?, acak_opsi = ?, hasil_tampil = ?, token = ?,
                             status = ?, reset_login = ?, jarak = ?, jam_ke = ?
                         WHERE id_jadwal = ?",
                    )
                    .bind(local_jenis)
                    .bind(&j.tgl_mulai)
                    .bind(&j.tgl_selesai)
                    .bind(j.durasi_ujian)
                    .bind(j.acak_soal)
                    .bind(j.acak_opsi)
                    .bind(j.hasil_tampil)
                    .bind(j.token)
                    .bind(j.status)
                    .bind(j.reset_login)
                    .bind(j.jarak)
                    .bind(j.jam_ke)
                    .bind(lid)
                    .execute(pool)
                    .await?;
                    upsert_map(pool, host, "jadwal", j.id_jadwal, &nk, lid, &hash).await?;
                }
                st.updated += 1;
                continue;
            }

            let local: Option<(i32,)> =
                sqlx::query_as("SELECT id_jadwal FROM cbt_jadwal WHERE id_bank = ? LIMIT 1")
                    .bind(local_bank)
                    .fetch_optional(pool)
                    .await?;
            if let Some((lid,)) = local {
                if !is_dry_run {
                    upsert_map(pool, host, "jadwal", j.id_jadwal, &nk, lid, &hash).await?;
                }
                st.skipped += 1;
            } else {
                if !is_dry_run {
                    let res = sqlx::query(
                        "INSERT INTO cbt_jadwal
                         (id_tp, id_smt, id_bank, id_jenis, tgl_mulai, tgl_selesai, durasi_ujian,
                          pelanggaran, acak_soal, acak_opsi, hasil_tampil, token, status, ulang, reset_login,
                          rekap, jam_ke, jarak)
                         VALUES (?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?, 0, ?, 0, ?, ?)",
                    )
                    .bind(local_tp.to_string())
                    .bind(local_smt.to_string())
                    .bind(local_bank)
                    .bind(local_jenis)
                    .bind(&j.tgl_mulai)
                    .bind(&j.tgl_selesai)
                    .bind(j.durasi_ujian)
                    .bind(j.acak_soal)
                    .bind(j.acak_opsi)
                    .bind(j.hasil_tampil)
                    .bind(j.token)
                    .bind(j.status)
                    .bind(j.reset_login)
                    .bind(j.jam_ke)
                    .bind(j.jarak)
                    .execute(pool)
                    .await?;
                    let lid = res.last_insert_id() as i32;
                    upsert_map(pool, host, "jadwal", j.id_jadwal, &nk, lid, &hash).await?;
                }
                st.inserted += 1;
            }
        }
        entity_stats.push(st);
    }

    // Refresh status_soal untuk seluruh bank yang berubah
    if !is_dry_run {
        for bid in touched_banks {
            let _ = refresh_bank_soal_status(pool, bid).await;
        }
    }

    // 12. DELTA DOWNLOAD MEDIA `/uploads/` (hanya jika online & bukan dry-run)
    let mut media_downloaded = 0usize;
    if !is_dry_run
        && req.sync_media
        && mode != "json_snapshot"
        && !media_paths.is_empty()
        && (source_url.starts_with("http://") || source_url.starts_with("https://"))
    {
        let base_u = source_url.trim_end_matches('/');
        let rust_root = Path::new(&state.config.rust_uploads_dir);
        let legacy_root = Path::new(&state.config.legacy_uploads_dir);
        for rel in media_paths {
            if !is_safe_media_ext(&rel) {
                continue;
            }
            let sub = rel.trim_start_matches("uploads/");
            let dst: PathBuf = rust_root.join(sub);
            let leg: PathBuf = legacy_root.join(sub);
            if dst.exists() || leg.exists() {
                continue;
            }
            let url = format!("{base_u}/{rel}");
            match state.http_client.get(&url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(bytes) = resp.bytes().await {
                        if !bytes.is_empty() && bytes.len() <= 15 * 1024 * 1024 {
                            if let Some(parent) = dst.parent() {
                                let _ = tokio::fs::create_dir_all(parent).await;
                            }
                            if tokio::fs::write(&dst, &bytes).await.is_ok() {
                                media_downloaded += 1;
                            }
                        }
                    }
                }
                _ => {
                    if warnings.len() < 10 {
                        warnings.push(format!("Media tidak dapat diunduh: {rel}"));
                    }
                }
            }
        }
    }

    let total_inserted = entity_stats.iter().map(|s| s.inserted).sum();
    let total_updated = entity_stats.iter().map(|s| s.updated).sum();
    let total_skipped = entity_stats.iter().map(|s| s.skipped).sum();
    let total_conflicts = entity_stats.iter().map(|s| s.conflicts).sum();

    Ok(SyncRunResult {
        id_sync,
        is_dry_run,
        source_url: source_url.to_string(),
        mode: mode.to_string(),
        total_inserted,
        total_updated,
        total_skipped,
        total_conflicts,
        media_downloaded,
        entities: entity_stats,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::{extract_upload_paths, normalize_host, sha256_json};
    use serde_json::json;

    #[test]
    fn sync_helpers_extract_paths_and_hash_deterministically() {
        assert_eq!(normalize_host("https://server.smanben.sch.id/"), "server.smanben.sch.id");
        assert_eq!(normalize_host("http://192.168.1.10:8090/api"), "192.168.1.10:8090");

        let html = r#"<p>Perhatikan gambar <img src="/uploads/bank_soal/img1.png"> dan <img src="uploads/import/a.jpg"> serta ../uploads/bad.png</p>"#;
        let paths = extract_upload_paths(html);
        assert!(paths.contains(&"uploads/bank_soal/img1.png".to_string()));
        assert!(paths.contains(&"uploads/import/a.jpg".to_string()));

        let h1 = sha256_json(&json!({"kode": "BIO", "nama": "Biologi"}));
        let h2 = sha256_json(&json!({"kode": "BIO", "nama": "Biologi"}));
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64);
    }
}
