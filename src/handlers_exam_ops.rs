use crate::auth::{check_csrf, current_user, forbidden_response};
use crate::excel::xlsx_response;
use crate::state::{AppState, AutosaveJawaban, LiveExamPresence};
use crate::templates::{redirect_flash, redirect_to, render_view};
use axum::extract::{Form, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use minijinja::context;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

// ============================================================================
// MESIN UJIAN SISWA (/cbtsiswa/*) — SIAP 2.000+ SISWA SIMULTAN (CACHE + BATCH)
// ============================================================================

#[derive(Deserialize)]
pub struct MulaiUjianForm {
    pub token: String,
}

pub async fn post_mulai_ujian(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(jadwal_id): Path<u64>,
    Form(f): Form<MulaiUjianForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    let Some(siswa_id) = user.siswa_id else { return forbidden_response(); };

    let jadwal: Option<(u64, u64, String, i32, i8, String)> = sqlx::query_as(
        "SELECT id, bank_soal_id, token_ujian, durasi_menit, acak_soal, CAST(status_ujian AS CHAR)
         FROM jadwal_ujian WHERE id = ? LIMIT 1",
    ).bind(jadwal_id).fetch_optional(&state.db).await.ok().flatten();
    let Some((_, bank_id, token_asli, durasi_menit, acak_soal, status_ujian)) = jadwal else {
        return redirect_flash("/dashboard", "err", "Jadwal ujian tidak ditemukan.");
    };
    if status_ujian == "selesai" || status_ujian == "draf" {
        return redirect_flash("/dashboard", "err", "Jadwal ujian belum dibuka atau sudah berakhir.");
    }
    if !f.token.trim().eq_ignore_ascii_case(token_asli.trim()) {
        return redirect_flash("/dashboard", "err", "Token ujian tidak sesuai. Periksa kembali token dari pengawas.");
    }

    let pu: Option<(u64, String)> = sqlx::query_as(
        "SELECT id, CAST(status_peserta AS CHAR) FROM peserta_ujian WHERE jadwal_ujian_id = ? AND siswa_id = ? LIMIT 1",
    ).bind(jadwal_id).bind(siswa_id).fetch_optional(&state.db).await.ok().flatten();

    let (pu_id, status_pu) = match pu {
        Some(v) => v,
        None => {
            let res = sqlx::query(
                "INSERT INTO peserta_ujian (jadwal_ujian_id, siswa_id, status_peserta, sisa_detik) VALUES (?, ?, 'belum_mulai', ?)",
            ).bind(jadwal_id).bind(siswa_id).bind(durasi_menit * 60).execute(&state.db).await;
            match res {
                Ok(r) => (r.last_insert_id(), "belum_mulai".to_string()),
                Err(_) => return redirect_flash("/dashboard", "err", "Anda belum terdaftar pada jadwal ujian ini."),
            }
        }
    };

    if status_pu == "diblokir" {
        return redirect_flash("/dashboard", "err", "Sesi ujian Anda sedang dikunci karena pelanggaran. Hubungi pengawas.");
    }
    if status_pu == "selesai" {
        return redirect_to("/cbtsiswa/nilai");
    }

    if status_pu == "belum_mulai" {
        let paket = state.get_cached_bank_soal(bank_id).await;
        let mut ids: Vec<u64> = paket.iter().map(|s| s.id).collect();
        if acak_soal == 1 && ids.len() > 1 {
            let mut rng = rand::rng();
            ids.shuffle(&mut rng);
        }
        let urutan_json = serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into());
        let _ = sqlx::query(
            "UPDATE peserta_ujian SET status_peserta = 'sedang_mengerjakan', waktu_mulai = NOW(),
                    sisa_detik = ?, urutan_soal_json = ?, terakhir_aktif_pada = NOW()
             WHERE id = ?",
        ).bind(durasi_menit * 60).bind(&urutan_json).bind(pu_id).execute(&state.db).await;
    }

    state.live_presence.insert(
        pu_id,
        LiveExamPresence {
            peserta_ujian_id: pu_id,
            jadwal_ujian_id: jadwal_id,
            siswa_id,
            jumlah_dijawab: 0,
            jumlah_pelanggaran: 0,
            terakhir_ping_unix: Utc::now().timestamp(),
        },
    );

    redirect_to(&format!("/cbtsiswa/ujian/{jadwal_id}"))
}

#[derive(Serialize)]
struct SoalUjianView {
    id: u64,
    nomor: usize,
    tipe_soal: String,
    pertanyaan: String,
    opsi_a: String,
    opsi_b: String,
    opsi_c: String,
    opsi_d: String,
    opsi_e: String,
    jawaban: String,
    ragu: bool,
}

pub async fn get_ruang_ujian(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(jadwal_id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    let Some(siswa_id) = user.siswa_id else { return forbidden_response(); };

    let row: Option<(u64, u64, String, String, i32, i32, String, Option<String>, i32)> = sqlx::query_as(
        "SELECT pu.id, j.bank_soal_id, j.judul_ujian, m.nama_mapel, pu.sisa_detik, j.maks_pelanggaran,
                CAST(pu.status_peserta AS CHAR), pu.urutan_soal_json, pu.jumlah_pelanggaran
         FROM peserta_ujian pu
         INNER JOIN jadwal_ujian j ON j.id = pu.jadwal_ujian_id
         INNER JOIN bank_soal b ON b.id = j.bank_soal_id
         INNER JOIN mata_pelajaran m ON m.id = b.mata_pelajaran_id
         WHERE pu.jadwal_ujian_id = ? AND pu.siswa_id = ? LIMIT 1",
    ).bind(jadwal_id).bind(siswa_id).fetch_optional(&state.db).await.ok().flatten();

    let Some((pu_id, bank_id, judul_ujian, nama_mapel, sisa_detik, maks_pel, status_pu, urutan_opt, jml_pel)) = row else {
        return redirect_flash("/dashboard", "err", "Sesi ujian tidak ditemukan.");
    };
    if status_pu == "selesai" {
        return redirect_to("/cbtsiswa/nilai");
    }
    if status_pu == "diblokir" {
        return redirect_flash("/dashboard", "err", "Ujian terkunci karena melebihi batas pelanggaran. Hubungi pengawas.");
    }

    // Baca paket soal dari MOKA RAM CACHE (0 beban MySQL saat 2.000 siswa membuka soal bersamaan!)
    let paket = state.get_cached_bank_soal(bank_id).await;
    let map_soal: HashMap<u64, &_> = paket.iter().map(|s| (s.id, s)).collect();

    let jawab_rows: Vec<(u64, String, i8)> = sqlx::query_as(
        "SELECT soal_id, jawaban, ragu_ragu FROM jawaban_peserta WHERE peserta_ujian_id = ?",
    ).bind(pu_id).fetch_all(&state.db).await.unwrap_or_default();
    let map_jawab: HashMap<u64, (String, bool)> = jawab_rows.into_iter().map(|(sid, j, r)| (sid, (j, r == 1))).collect();

    let urutan_ids: Vec<u64> = urutan_opt
        .and_then(|s| serde_json::from_str::<Vec<u64>>(&s).ok())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| paket.iter().map(|s| s.id).collect());

    let mut daftar_soal: Vec<SoalUjianView> = Vec::with_capacity(urutan_ids.len());
    for (idx, sid) in urutan_ids.into_iter().enumerate() {
        if let Some(s) = map_soal.get(&sid) {
            let opsi: serde_json::Value = serde_json::from_str(&s.opsi_json).unwrap_or_default();
            let (jwb, ragu) = map_jawab.get(&sid).cloned().unwrap_or_default();
            daftar_soal.push(SoalUjianView {
                id: s.id,
                nomor: idx + 1,
                tipe_soal: s.tipe_soal.clone(),
                pertanyaan: s.pertanyaan.clone(),
                opsi_a: opsi.get("A").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                opsi_b: opsi.get("B").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                opsi_c: opsi.get("C").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                opsi_d: opsi.get("D").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                opsi_e: opsi.get("E").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                jawaban: jwb,
                ragu,
            });
        }
    }

    render_view(
        &state,
        &headers,
        "pages/ruang_ujian.html",
        &format!("Ujian — {judul_ujian}"),
        "dashboard",
        Some(&user),
        context! {
            pu_id => pu_id,
            jadwal_id => jadwal_id,
            judul_ujian => judul_ujian,
            nama_mapel => nama_mapel,
            sisa_detik => sisa_detik,
            maks_pelanggaran => maks_pel,
            jml_pelanggaran => jml_pel,
            soal => daftar_soal,
        },
    ).await
}

#[derive(Deserialize)]
pub struct ApiSimpanJawaban {
    pub peserta_ujian_id: u64,
    pub soal_id: u64,
    pub jawaban: String,
    pub ragu_ragu: Option<bool>,
}

/// Endpoint autosave super cepat (< 2 ms): non-blocking kirim ke batch worker mpsc + update DashMap live!
pub async fn post_api_simpan_jawaban(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ApiSimpanJawaban>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return (axum::http::StatusCode::UNAUTHORIZED, Json(serde_json::json!({"ok": false}))).into_response();
    };
    if !user.is_siswa() {
        return forbidden_response();
    }
    let _ = state
        .autosave_tx
        .try_send(AutosaveJawaban {
            peserta_ujian_id: req.peserta_ujian_id,
            soal_id: req.soal_id,
            jawaban: req.jawaban,
            ragu_ragu: req.ragu_ragu.unwrap_or(false),
        });
    if let Some(mut entry) = state.live_presence.get_mut(&req.peserta_ujian_id) {
        entry.jumlah_dijawab += 1;
        entry.terakhir_ping_unix = Utc::now().timestamp();
    }
    Json(serde_json::json!({"ok": true})).into_response()
}

#[derive(Deserialize)]
pub struct ApiPelanggaran {
    pub peserta_ujian_id: u64,
    pub jadwal_ujian_id: u64,
    pub jenis: String,
    pub keterangan: Option<String>,
}

pub async fn post_api_pelanggaran(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(req): Json<ApiPelanggaran>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else {
        return (axum::http::StatusCode::UNAUTHORIZED, Json(serde_json::json!({"ok": false}))).into_response();
    };
    let siswa_id = user.siswa_id.unwrap_or(0);
    let _ = sqlx::query(
        "INSERT INTO log_pelanggaran (peserta_ujian_id, jadwal_ujian_id, siswa_id, jenis, keterangan) VALUES (?, ?, ?, ?, ?)",
    ).bind(req.peserta_ujian_id).bind(req.jadwal_ujian_id).bind(siswa_id)
    .bind(req.jenis.trim()).bind(req.keterangan.as_deref().unwrap_or("")).execute(&state.db).await;

    let _ = sqlx::query("UPDATE peserta_ujian SET jumlah_pelanggaran = jumlah_pelanggaran + 1, terakhir_aktif_pada = NOW() WHERE id = ?")
        .bind(req.peserta_ujian_id).execute(&state.db).await;

    let cek: Option<(i32, i32)> = sqlx::query_as(
        "SELECT pu.jumlah_pelanggaran, j.maks_pelanggaran FROM peserta_ujian pu INNER JOIN jadwal_ujian j ON j.id=pu.jadwal_ujian_id WHERE pu.id = ?",
    ).bind(req.peserta_ujian_id).fetch_optional(&state.db).await.ok().flatten();

    let mut terkunci = false;
    if let Some((jml, maks)) = cek {
        if let Some(mut e) = state.live_presence.get_mut(&req.peserta_ujian_id) {
            e.jumlah_pelanggaran = jml;
        }
        if maks > 0 && jml >= maks {
            terkunci = true;
            let _ = sqlx::query("UPDATE peserta_ujian SET status_peserta = 'diblokir' WHERE id = ?")
                .bind(req.peserta_ujian_id).execute(&state.db).await;
        }
    }
    Json(serde_json::json!({"ok": true, "terkunci": terkunci})).into_response()
}

pub async fn post_selesai_ujian(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(jadwal_id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    let Some(siswa_id) = user.siswa_id else { return forbidden_response(); };

    let pu: Option<(u64, u64)> = sqlx::query_as(
        "SELECT pu.id, j.bank_soal_id FROM peserta_ujian pu INNER JOIN jadwal_ujian j ON j.id=pu.jadwal_ujian_id
         WHERE pu.jadwal_ujian_id = ? AND pu.siswa_id = ? LIMIT 1",
    ).bind(jadwal_id).bind(siswa_id).fetch_optional(&state.db).await.ok().flatten();

    let Some((pu_id, bank_id)) = pu else { return redirect_to("/dashboard"); };

    // Tunggu sejenak agar batch autosave terakhir masuk MySQL
    tokio::time::sleep(std::time::Duration::from_millis(260)).await;
    hitung_dan_simpan_nilai(&state, pu_id, bank_id).await;
    state.live_presence.remove(&pu_id);

    redirect_flash("/cbtsiswa/nilai", "ok", "Ujian telah selesai dan jawaban Anda berhasil dikumpulkan!")
}

pub async fn hitung_dan_simpan_nilai(state: &AppState, pu_id: u64, bank_id: u64) {
    let paket = state.get_cached_bank_soal(bank_id).await;
    let jawab_rows: Vec<(u64, String, Option<f64>)> = sqlx::query_as(
        "SELECT soal_id, jawaban, skor_manual FROM jawaban_peserta WHERE peserta_ujian_id = ?",
    ).bind(pu_id).fetch_all(&state.db).await.unwrap_or_default();
    let map_j: HashMap<u64, (String, Option<f64>)> = jawab_rows.into_iter().map(|(s, j, sm)| (s, (j, sm))).collect();

    let mut bobot_total = 0.0f64;
    let mut skor_obj = 0.0f64;
    let mut skor_esai = 0.0f64;

    for s in paket.iter() {
        bobot_total += s.bobot.max(0.1);
        if let Some((jwb, manual)) = map_j.get(&s.id) {
            if s.tipe_soal == "esai" {
                if let Some(sm) = manual {
                    skor_esai += *sm;
                }
            } else {
                let k = s.kunci_jawaban.trim().to_uppercase();
                let j = jwb.trim().to_uppercase();
                if !k.is_empty() && j == k {
                    skor_obj += s.bobot.max(0.1);
                }
            }
        }
    }
    let nilai_obj = if bobot_total > 0.0 { (skor_obj / bobot_total) * 100.0 } else { 0.0 };
    let nilai_esai = if bobot_total > 0.0 { (skor_esai / bobot_total) * 100.0 } else { 0.0 };
    let nilai_akhir = (nilai_obj + nilai_esai).min(100.0);

    let _ = sqlx::query(
        "UPDATE peserta_ujian SET status_peserta = 'selesai', waktu_selesai = COALESCE(waktu_selesai, NOW()),
                nilai_otomatis = ?, nilai_esai = ?, nilai_akhir = ?
         WHERE id = ?",
    ).bind(nilai_obj).bind(nilai_esai).bind(nilai_akhir).bind(pu_id).execute(&state.db).await;
}

pub async fn get_nilai_siswa(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    let Some(siswa_id) = user.siswa_id else { return forbidden_response(); };
    let daftar: Vec<(String, String, String, f64, i8, String)> = sqlx::query_as(
        "SELECT j.kode_ujian, j.judul_ujian, m.nama_mapel, pu.nilai_akhir, j.tampilkan_nilai,
                COALESCE(DATE_FORMAT(pu.waktu_selesai, '%d/%m/%Y %H:%i'), '-')
         FROM peserta_ujian pu
         INNER JOIN jadwal_ujian j ON j.id=pu.jadwal_ujian_id
         INNER JOIN bank_soal b ON b.id=j.bank_soal_id
         INNER JOIN mata_pelajaran m ON m.id=b.mata_pelajaran_id
         WHERE pu.siswa_id = ? AND pu.status_peserta = 'selesai'
         ORDER BY pu.waktu_selesai DESC",
    ).bind(siswa_id).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/nilai_siswa.html", "Nilai Hasil Ujian Saya", "nilai_siswa", Some(&user),
        context! { daftar => daftar }).await
}

// ============================================================================
// STATUS SISWA (/cbtstatus), AKTIVASI (/cbtactivate), MONITORING ANTI-CHEAT
// ============================================================================

#[derive(Deserialize)]
pub struct JadwalFilterQuery {
    pub jadwal: Option<u64>,
    pub kelas: Option<u64>,
    pub status: Option<String>,
    pub tab: Option<String>,
    pub ruang: Option<u64>,
    pub sesi: Option<u64>,
}

pub async fn get_cbtstatus(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let jadwal_list: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_ujian, judul_ujian FROM jadwal_ujian ORDER BY id DESC").fetch_all(&state.db).await.unwrap_or_default();
    let kelas_list: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let jid = q.jadwal.unwrap_or_else(|| jadwal_list.first().map(|x| x.0).unwrap_or(0));
    let kid = q.kelas.unwrap_or(0);
    let status_f = q.status.unwrap_or_default().trim().to_string();

    let peserta: Vec<(u64, String, String, String, String, i32, f64, String)> = sqlx::query_as(
        "SELECT pu.id, u.nama_lengkap, s.nis, k.nama_kelas, CAST(pu.status_peserta AS CHAR),
                pu.jumlah_pelanggaran, pu.nilai_akhir,
                COALESCE(DATE_FORMAT(pu.waktu_mulai, '%H:%i'), '-')
         FROM peserta_ujian pu
         INNER JOIN siswa s ON s.id=pu.siswa_id
         INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id
         WHERE (? = 0 OR pu.jadwal_ujian_id = ?)
           AND (? = 0 OR s.kelas_id = ?)
           AND (? = '' OR CAST(pu.status_peserta AS CHAR) = ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 500",
    ).bind(jid).bind(jid).bind(kid).bind(kid).bind(&status_f).bind(&status_f)
    .fetch_all(&state.db).await.unwrap_or_default();

    let mut jml_mengerjakan = 0usize;
    let mut jml_selesai = 0usize;
    let mut jml_diblokir = 0usize;
    for p in &peserta {
        match p.4.as_str() {
            "sedang_mengerjakan" => jml_mengerjakan += 1,
            "selesai" => jml_selesai += 1,
            "diblokir" => jml_diblokir += 1,
            _ => {}
        }
    }

    render_view(&state, &headers, "pages/cbtstatus.html", "Status & Pengawasan Siswa", "cbtstatus", Some(&user),
        context! {
            jadwal_list => jadwal_list,
            kelas_list => kelas_list,
            jadwal_id => jid,
            kelas_id => kid,
            status_filter => status_f,
            peserta => peserta,
            total_peserta => peserta.len(),
            jml_mengerjakan => jml_mengerjakan,
            jml_selesai => jml_selesai,
            jml_diblokir => jml_diblokir,
        }).await
}

pub async fn post_aksi_peserta(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((pu_id, aksi)): Path<(u64, String)>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    match aksi.as_str() {
        "buka" => {
            let _ = sqlx::query("UPDATE peserta_ujian SET status_peserta = 'sedang_mengerjakan', jumlah_pelanggaran = 0 WHERE id = ?")
                .bind(pu_id).execute(&state.db).await;
            redirect_flash("/cbtstatus", "ok", "Kunci sesi peserta berhasil dibuka.")
        }
        "reset" => {
            let _ = sqlx::query("DELETE FROM jawaban_peserta WHERE peserta_ujian_id = ?").bind(pu_id).execute(&state.db).await;
            let _ = sqlx::query("UPDATE peserta_ujian SET status_peserta = 'belum_mulai', waktu_mulai = NULL, waktu_selesai = NULL, jumlah_pelanggaran = 0, nilai_otomatis = 0, nilai_esai = 0, nilai_akhir = 0 WHERE id = ?")
                .bind(pu_id).execute(&state.db).await;
            redirect_flash("/cbtstatus", "ok", "Ujian peserta berhasil direset.")
        }
        "selesai" => {
            if let Some(bid) = sqlx::query_scalar::<_, u64>(
                "SELECT j.bank_soal_id FROM peserta_ujian pu INNER JOIN jadwal_ujian j ON j.id=pu.jadwal_ujian_id WHERE pu.id = ?",
            ).bind(pu_id).fetch_optional(&state.db).await.ok().flatten() {
                hitung_dan_simpan_nilai(&state, pu_id, bid).await;
            }
            redirect_flash("/cbtstatus", "ok", "Sesi peserta diselesaikan dan dinilai otomatis.")
        }
        _ => redirect_to("/cbtstatus"),
    }
}

#[derive(Deserialize)]
pub struct BulkStatusForm {
    pub _csrf: Option<String>,
    pub ids: Option<String>,
    pub aksi: String,
    pub jadwal: Option<u64>,
}

pub async fn post_aksi_massal_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<BulkStatusForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let back = match f.jadwal {
        Some(j) if j > 0 => format!("/cbtstatus?jadwal={j}"),
        _ => "/cbtstatus".to_string(),
    };
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }
    let id_list: Vec<u64> = f.ids.as_deref().unwrap_or("")
        .split(',').filter_map(|s| s.trim().parse::<u64>().ok()).collect();
    if id_list.is_empty() {
        return redirect_flash(&back, "err", "Pilih minimal satu peserta terlebih dahulu.");
    }
    let mut n = 0usize;
    match f.aksi.as_str() {
        "buka" => {
            for pu_id in id_list {
                if sqlx::query("UPDATE peserta_ujian SET status_peserta='sedang_mengerjakan', jumlah_pelanggaran=0 WHERE id=?")
                    .bind(pu_id).execute(&state.db).await.is_ok() { n += 1; }
            }
            redirect_flash(&back, "ok", &format!("Berhasil membuka blokir {n} peserta."))
        }
        "selesai" => {
            for pu_id in id_list {
                if let Some(bid) = sqlx::query_scalar::<_, u64>(
                    "SELECT j.bank_soal_id FROM peserta_ujian pu INNER JOIN jadwal_ujian j ON j.id=pu.jadwal_ujian_id WHERE pu.id=?",
                ).bind(pu_id).fetch_optional(&state.db).await.ok().flatten() {
                    hitung_dan_simpan_nilai(&state, pu_id, bid).await;
                    n += 1;
                }
            }
            redirect_flash(&back, "ok", &format!("Berhasil menyelesaikan dan menilai {n} peserta."))
        }
        "reset" => {
            for pu_id in id_list {
                let _ = sqlx::query("DELETE FROM jawaban_peserta WHERE peserta_ujian_id=?").bind(pu_id).execute(&state.db).await;
                if sqlx::query("UPDATE peserta_ujian SET status_peserta='belum_mulai', waktu_mulai=NULL, waktu_selesai=NULL, jumlah_pelanggaran=0, nilai_otomatis=0, nilai_esai=0, nilai_akhir=0 WHERE id=?")
                    .bind(pu_id).execute(&state.db).await.is_ok() { n += 1; }
            }
            redirect_flash(&back, "ok", &format!("Berhasil mereset ujian {n} peserta."))
        }
        _ => redirect_flash(&back, "err", "Aksi massal tidak dikenali."),
    }
}

pub async fn get_monitoring_anticheat(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let jadwal_list: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_ujian, judul_ujian FROM jadwal_ujian ORDER BY id DESC").fetch_all(&state.db).await.unwrap_or_default();
    let jid = q.jadwal.unwrap_or(0);
    let daftar: Vec<(u64, u64, String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT lp.id, lp.peserta_ujian_id, u.nama_lengkap, k.nama_kelas, j.judul_ujian, lp.jenis, lp.keterangan,
                DATE_FORMAT(lp.dibuat_pada, '%d/%m/%Y %H:%i:%s'), CAST(pu.status_peserta AS CHAR)
         FROM log_pelanggaran lp
         INNER JOIN peserta_ujian pu ON pu.id=lp.peserta_ujian_id
         INNER JOIN siswa s ON s.id=lp.siswa_id INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id INNER JOIN jadwal_ujian j ON j.id=lp.jadwal_ujian_id
         WHERE (? = 0 OR lp.jadwal_ujian_id = ?)
         ORDER BY lp.id DESC LIMIT 200",
    ).bind(jid).bind(jid).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/monitoring_anticheat.html", "Monitoring Anti-Cheat", "monitoring", Some(&user),
        context! {
            jadwal_list => jadwal_list,
            jadwal_id => jid,
            daftar => daftar,
            live_count => state.live_presence.len(),
        }).await
}

pub async fn post_reset_monitoring(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(pu_id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let _ = sqlx::query("UPDATE peserta_ujian SET status_peserta = IF(status_peserta='diblokir','sedang_mengerjakan',status_peserta), jumlah_pelanggaran = 0 WHERE id = ?")
        .bind(pu_id).execute(&state.db).await;
    redirect_flash("/cbtstatus/monitoring", "ok", "Pelanggaran peserta direset dan blokir dibuka.")
}

pub async fn get_cbtactivate(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let jadwal: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_ujian, judul_ujian FROM jadwal_ujian ORDER BY id DESC").fetch_all(&state.db).await.unwrap_or_default();
    let kelas: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let jid = q.jadwal.unwrap_or_else(|| jadwal.first().map(|x| x.0).unwrap_or(0));
    let kid = q.kelas.unwrap_or(0);
    let peserta_aktif: Vec<(u64, String, String, String, String)> = if jid > 0 {
        sqlx::query_as(
            "SELECT pu.id, s.nis, u.nama_lengkap, k.nama_kelas, CAST(pu.status_peserta AS CHAR)
             FROM peserta_ujian pu
             INNER JOIN siswa s ON s.id=pu.siswa_id
             INNER JOIN pengguna u ON u.id=s.pengguna_id
             INNER JOIN kelas k ON k.id=s.kelas_id
             WHERE pu.jadwal_ujian_id = ? AND (? = 0 OR s.kelas_id = ?)
             ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 500",
        ).bind(jid).bind(kid).bind(kid).fetch_all(&state.db).await.unwrap_or_default()
    } else {
        vec![]
    };
    render_view(&state, &headers, "pages/cbtactivate.html", "Aktivasi Peserta Ujian", "cbtactivate", Some(&user),
        context! {
            jadwal => jadwal,
            kelas => kelas,
            jadwal_id => jid,
            kelas_id => kid,
            peserta_aktif => peserta_aktif,
        }).await
}

#[derive(Deserialize)]
pub struct AktivasiForm { pub _csrf: Option<String>, pub jadwal_ujian_id: u64, pub kelas_id: u64 }

pub async fn post_cbtactivate(State(state): State<Arc<AppState>>, headers: HeaderMap, Form(f): Form<AktivasiForm>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtactivate", "err", "Token CSRF tidak valid.");
    }
    let dur: i32 = sqlx::query_scalar("SELECT durasi_menit FROM jadwal_ujian WHERE id = ?")
        .bind(f.jadwal_ujian_id).fetch_optional(&state.db).await.ok().flatten().unwrap_or(90);
    let res = sqlx::query(
        "INSERT IGNORE INTO peserta_ujian (jadwal_ujian_id, siswa_id, status_peserta, sisa_detik)
         SELECT ?, s.id, 'belum_mulai', ? FROM siswa s
         INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         WHERE s.status_aktif=1 AND (? = 0 OR s.kelas_id = ?)",
    ).bind(f.jadwal_ujian_id).bind(dur * 60).bind(f.kelas_id).bind(f.kelas_id).execute(&state.db).await;
    let n = res.map(|r| r.rows_affected()).unwrap_or(0);
    redirect_flash(&format!("/cbtactivate?jadwal={}", f.jadwal_ujian_id), "ok", &format!("Berhasil mengaktifkan {n} peserta baru pada jadwal ujian."))
}

pub async fn post_hapus_peserta_aktif(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(pu_id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let jid: u64 = sqlx::query_scalar("SELECT jadwal_ujian_id FROM peserta_ujian WHERE id = ?")
        .bind(pu_id).fetch_optional(&state.db).await.ok().flatten().unwrap_or(0);
    let _ = sqlx::query("DELETE FROM jawaban_peserta WHERE peserta_ujian_id = ?").bind(pu_id).execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM peserta_ujian WHERE id = ?").bind(pu_id).execute(&state.db).await;
    let back = if jid > 0 { format!("/cbtactivate?jadwal={jid}") } else { "/cbtactivate".into() };
    redirect_flash(&back, "ok", "Peserta berhasil dinonaktifkan dari jadwal ujian.")
}

// ============================================================================
// HASIL UJIAN (/cbtnilai), ANALISIS (/cbtanalisis), REKAP (/cbtrekap), CETAK A4 (/cbtcetak)
// ============================================================================

pub async fn get_cbtnilai(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let jadwal_list: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_ujian, judul_ujian FROM jadwal_ujian ORDER BY id DESC").fetch_all(&state.db).await.unwrap_or_default();
    let kelas_list: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let jid = q.jadwal.unwrap_or_else(|| jadwal_list.first().map(|x| x.0).unwrap_or(0));
    let kid = q.kelas.unwrap_or(0);

    let hasil: Vec<(u64, String, String, String, f64, f64, f64, String)> = sqlx::query_as(
        "SELECT pu.id, u.nama_lengkap, s.nis, k.nama_kelas, pu.nilai_otomatis, pu.nilai_esai, pu.nilai_akhir,
                CAST(pu.status_peserta AS CHAR)
         FROM peserta_ujian pu
         INNER JOIN siswa s ON s.id=pu.siswa_id INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id
         WHERE (? = 0 OR pu.jadwal_ujian_id = ?) AND (? = 0 OR s.kelas_id = ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 500",
    ).bind(jid).bind(jid).bind(kid).bind(kid).fetch_all(&state.db).await.unwrap_or_default();

    let selesai_vals: Vec<f64> = hasil.iter().filter(|h| h.7 == "selesai").map(|h| h.6).collect();
    let avg_nilai = if selesai_vals.is_empty() { 0.0 } else { selesai_vals.iter().sum::<f64>() / selesai_vals.len() as f64 };
    let max_nilai = selesai_vals.iter().cloned().fold(0.0f64, f64::max);
    let min_nilai = if selesai_vals.is_empty() { 0.0 } else { selesai_vals.iter().cloned().fold(100.0f64, f64::min) };

    render_view(&state, &headers, "pages/cbtnilai.html", "Hasil Ujian & Penilaian", "cbtnilai", Some(&user),
        context! {
            jadwal_list => jadwal_list,
            kelas_list => kelas_list,
            jadwal_id => jid,
            kelas_id => kid,
            hasil => hasil,
            jml_selesai => selesai_vals.len(),
            avg_nilai => avg_nilai,
            max_nilai => max_nilai,
            min_nilai => min_nilai,
        }).await
}

#[derive(Deserialize)]
pub struct NilaiEsaiForm {
    pub _csrf: Option<String>,
    pub nilai_esai: f64,
    pub jadwal: Option<u64>,
}

pub async fn post_simpan_nilai_esai(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(pu_id): Path<u64>,
    Form(f): Form<NilaiEsaiForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let back = match f.jadwal {
        Some(j) if j > 0 => format!("/cbtnilai?jadwal={j}"),
        _ => "/cbtnilai".to_string(),
    };
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }
    let esai = f.nilai_esai.clamp(0.0, 100.0);
    let _ = sqlx::query(
        "UPDATE peserta_ujian SET nilai_esai = ?, nilai_akhir = LEAST(100, nilai_otomatis + ?) WHERE id = ?",
    ).bind(esai).bind(esai).bind(pu_id).execute(&state.db).await;
    redirect_flash(&back, "ok", "Nilai esai peserta berhasil disimpan dan nilai akhir diperbarui.")
}

pub async fn get_detail_nilai(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(pu_id): Path<u64>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let info: Option<(u64, u64, u64, String, String, String, String, String, f64, f64, f64, String)> = sqlx::query_as(
        "SELECT pu.id, pu.jadwal_ujian_id, j.bank_soal_id, u.nama_lengkap, s.nis, k.nama_kelas,
                j.judul_ujian, m.nama_mapel, pu.nilai_otomatis, pu.nilai_esai, pu.nilai_akhir,
                CAST(pu.status_peserta AS CHAR)
         FROM peserta_ujian pu
         INNER JOIN siswa s ON s.id=pu.siswa_id INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id INNER JOIN jadwal_ujian j ON j.id=pu.jadwal_ujian_id
         INNER JOIN bank_soal b ON b.id=j.bank_soal_id INNER JOIN mata_pelajaran m ON m.id=b.mata_pelajaran_id
         WHERE pu.id = ? LIMIT 1",
    ).bind(pu_id).fetch_optional(&state.db).await.ok().flatten();
    let Some(info) = info else { return redirect_flash("/cbtnilai", "err", "Data hasil ujian peserta tidak ditemukan."); };

    let jawaban: Vec<(u64, i32, String, String, String, String, f64, Option<f64>)> = sqlx::query_as(
        "SELECT s.id, s.nomor_urut, CAST(s.tipe_soal AS CHAR), s.pertanyaan, s.kunci_jawaban,
                COALESCE(jp.jawaban, ''), s.bobot, jp.skor_manual
         FROM soal s
         LEFT JOIN jawaban_peserta jp ON jp.soal_id = s.id AND jp.peserta_ujian_id = ?
         WHERE s.bank_soal_id = ?
         ORDER BY s.nomor_urut ASC",
    ).bind(pu_id).bind(info.2).fetch_all(&state.db).await.unwrap_or_default();

    let rows: Vec<serde_json::Value> = jawaban.into_iter().map(|(sid, no, tipe, tanya, kunci, jwb, bobot, sm)| {
        let benar = tipe != "esai" && !kunci.trim().is_empty() && jwb.trim().eq_ignore_ascii_case(kunci.trim());
        serde_json::json!({
            "soal_id": sid, "nomor": no, "tipe": tipe, "pertanyaan": tanya,
            "kunci": kunci, "jawaban": jwb, "bobot": bobot,
            "skor_manual": sm.unwrap_or(0.0), "benar": benar
        })
    }).collect();

    render_view(&state, &headers, "pages/cbtnilai_detail.html", "Lembar Jawaban & Koreksi", "cbtnilai", Some(&user),
        context! { info => info, rows => rows }).await
}

#[derive(Deserialize)]
pub struct KoreksiSoalForm {
    pub _csrf: Option<String>,
    pub soal_id: u64,
    pub skor_manual: f64,
}

pub async fn post_koreksi_soal(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(pu_id): Path<u64>,
    Form(f): Form<KoreksiSoalForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let back = format!("/cbtnilai/{pu_id}/detail");
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash(&back, "err", "Token CSRF tidak valid.");
    }
    let skor = f.skor_manual.clamp(0.0, 100.0);
    let _ = sqlx::query(
        "INSERT INTO jawaban_peserta (peserta_ujian_id, soal_id, jawaban, skor_manual)
         VALUES (?, ?, '', ?)
         ON DUPLICATE KEY UPDATE skor_manual = VALUES(skor_manual)",
    ).bind(pu_id).bind(f.soal_id).bind(skor).execute(&state.db).await;

    if let Some(bid) = sqlx::query_scalar::<_, u64>(
        "SELECT j.bank_soal_id FROM peserta_ujian pu INNER JOIN jadwal_ujian j ON j.id=pu.jadwal_ujian_id WHERE pu.id = ?",
    ).bind(pu_id).fetch_optional(&state.db).await.ok().flatten() {
        hitung_dan_simpan_nilai(&state, pu_id, bid).await;
    }
    redirect_flash(&back, "ok", "Skor koreksi butir esai berhasil disimpan dan nilai akhir dihitung ulang.")
}

pub async fn get_ekspor_nilai(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let jid = q.jadwal.unwrap_or(0);
    let kid = q.kelas.unwrap_or(0);
    let rows: Vec<(String, String, String, f64, f64, f64)> = sqlx::query_as(
        "SELECT s.nis, u.nama_lengkap, k.nama_kelas, pu.nilai_otomatis, pu.nilai_esai, pu.nilai_akhir
         FROM peserta_ujian pu INNER JOIN siswa s ON s.id=pu.siswa_id INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id
         WHERE (? = 0 OR pu.jadwal_ujian_id = ?) AND (? = 0 OR s.kelas_id = ?)
         ORDER BY k.nama_kelas ASC, u.nama_lengkap ASC",
    ).bind(jid).bind(jid).bind(kid).bind(kid).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows.into_iter().map(|(a,b,c,d,e,f)| vec![a,b,c, format!("{d:.2}"), format!("{e:.2}"), format!("{f:.2}")]).collect();
    xlsx_response("hasil_ujian_cbt.xlsx", "Hasil Ujian", &["NIS", "Nama Siswa", "Kelas", "Nilai Objektif", "Nilai Esai", "Nilai Akhir"], &data)
}

pub async fn get_cbtanalisis(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let jadwal_list: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_ujian, judul_ujian FROM jadwal_ujian ORDER BY id DESC").fetch_all(&state.db).await.unwrap_or_default();
    let jid = q.jadwal.unwrap_or_else(|| jadwal_list.first().map(|x| x.0).unwrap_or(0));

    let raw: Vec<(i32, String, String, i64, i64)> = sqlx::query_as(
        "SELECT s.nomor_urut, CAST(s.tipe_soal AS CHAR), s.kunci_jawaban,
                COUNT(jp.peserta_ujian_id) AS jml_jawab,
                CAST(COALESCE(SUM(CASE WHEN UPPER(TRIM(jp.jawaban)) = UPPER(TRIM(s.kunci_jawaban)) THEN 1 ELSE 0 END), 0) AS SIGNED) AS jml_benar
         FROM soal s
         INNER JOIN jadwal_ujian j ON j.bank_soal_id = s.bank_soal_id
         LEFT JOIN peserta_ujian pu ON pu.jadwal_ujian_id = j.id
         LEFT JOIN jawaban_peserta jp ON jp.peserta_ujian_id = pu.id AND jp.soal_id = s.id
         WHERE j.id = ?
         GROUP BY s.id, s.nomor_urut, s.tipe_soal, s.kunci_jawaban
         ORDER BY s.nomor_urut ASC",
    ).bind(jid).fetch_all(&state.db).await.unwrap_or_default();

    let butir: Vec<serde_json::Value> = raw.into_iter().map(|(no, tipe, kunci, jawab, benar)| {
        let salah = (jawab - benar).max(0);
        let pct = if jawab > 0 { ((benar as f64) * 100.0 / (jawab as f64) * 10.0).round() / 10.0 } else { 0.0 };
        let kategori = if jawab == 0 {
            "Belum Diujikan"
        } else if pct >= 70.0 {
            "Mudah"
        } else if pct >= 30.0 {
            "Sedang"
        } else {
            "Sukar"
        };
        serde_json::json!([no, tipe, kunci, jawab, benar, salah, pct, kategori])
    }).collect();

    render_view(&state, &headers, "pages/cbtanalisis.html", "Analisis Butir Soal", "cbtanalisis", Some(&user),
        context! { jadwal_list => jadwal_list, jadwal_id => jid, butir => butir }).await
}

pub async fn get_ekspor_analisis(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let jid = q.jadwal.unwrap_or(0);
    let raw: Vec<(i32, String, String, i64, i64)> = sqlx::query_as(
        "SELECT s.nomor_urut, CAST(s.tipe_soal AS CHAR), s.kunci_jawaban,
                COUNT(jp.peserta_ujian_id),
                CAST(COALESCE(SUM(CASE WHEN UPPER(TRIM(jp.jawaban)) = UPPER(TRIM(s.kunci_jawaban)) THEN 1 ELSE 0 END), 0) AS SIGNED)
         FROM soal s
         INNER JOIN jadwal_ujian j ON j.bank_soal_id = s.bank_soal_id
         LEFT JOIN peserta_ujian pu ON pu.jadwal_ujian_id = j.id
         LEFT JOIN jawaban_peserta jp ON jp.peserta_ujian_id = pu.id AND jp.soal_id = s.id
         WHERE j.id = ?
         GROUP BY s.id, s.nomor_urut, s.tipe_soal, s.kunci_jawaban
         ORDER BY s.nomor_urut ASC",
    ).bind(jid).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = raw.into_iter().map(|(no, tipe, kunci, jawab, benar)| {
        let salah = (jawab - benar).max(0);
        let pct = if jawab > 0 { (benar as f64) * 100.0 / (jawab as f64) } else { 0.0 };
        let kat = if jawab == 0 { "Belum Diujikan" } else if pct >= 70.0 { "Mudah" } else if pct >= 30.0 { "Sedang" } else { "Sukar" };
        vec![no.to_string(), tipe, kunci, jawab.to_string(), benar.to_string(), salah.to_string(), format!("{pct:.1}%"), kat.to_string()]
    }).collect();
    xlsx_response("analisis_butir_soal.xlsx", "Analisis Soal", &["No. Soal", "Tipe", "Kunci", "Dijawab", "Benar", "Salah", "Persentase Benar", "Tingkat Kesukaran"], &data)
}

pub async fn get_cbtrekap(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let kelas_list: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let kid = q.kelas.unwrap_or(0);
    let rekap: Vec<(String, String, String, i64, f64)> = sqlx::query_as(
        "SELECT s.nis, u.nama_lengkap, k.nama_kelas, COUNT(pu.id), COALESCE(AVG(pu.nilai_akhir), 0)
         FROM siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         LEFT JOIN peserta_ujian pu ON pu.siswa_id=s.id AND pu.status_peserta='selesai'
         WHERE s.status_aktif=1 AND (? = 0 OR s.kelas_id = ?)
         GROUP BY s.id, s.nis, u.nama_lengkap, k.nama_kelas
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 500",
    ).bind(kid).bind(kid).fetch_all(&state.db).await.unwrap_or_default();

    render_view(&state, &headers, "pages/cbtrekap.html", "Rekap Nilai Gabungan", "cbtrekap", Some(&user),
        context! { kelas_list => kelas_list, kelas_id => kid, rekap => rekap }).await
}

pub async fn get_ekspor_rekap(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let kid = q.kelas.unwrap_or(0);
    let rows: Vec<(String, String, String, i64, f64)> = sqlx::query_as(
        "SELECT s.nis, u.nama_lengkap, k.nama_kelas, COUNT(pu.id), COALESCE(AVG(pu.nilai_akhir), 0)
         FROM siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         LEFT JOIN peserta_ujian pu ON pu.siswa_id=s.id AND pu.status_peserta='selesai'
         WHERE s.status_aktif=1 AND (? = 0 OR s.kelas_id = ?)
         GROUP BY s.id, s.nis, u.nama_lengkap, k.nama_kelas
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC",
    ).bind(kid).bind(kid).fetch_all(&state.db).await.unwrap_or_default();
    let data: Vec<Vec<String>> = rows.into_iter().map(|(a,b,c,d,e)| vec![a, b, c, d.to_string(), format!("{e:.2}")]).collect();
    xlsx_response("rekap_nilai_cbt.xlsx", "Rekap Nilai", &["NIS", "Nama Siswa", "Kelas", "Ujian Selesai", "Rata-rata Nilai"], &data)
}

pub async fn get_cbtcetak(State(state): State<Arc<AppState>>, headers: HeaderMap, Query(q): Query<JadwalFilterQuery>) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    let tab = match q.tab.as_deref().unwrap_or("kartu") {
        "absen" | "berita" | "peserta" | "pengawas" | "kop" => q.tab.unwrap_or_else(|| "kartu".into()),
        _ => "kartu".to_string(),
    };
    let kelas_list: Vec<(u64, String)> = sqlx::query_as(
        "SELECT k.id, k.nama_kelas FROM kelas k INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1 WHERE k.status_aktif=1 ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let ruang_list: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_ruang, nama_ruang FROM ruang_ujian WHERE status_aktif=1 ORDER BY nama_ruang ASC").fetch_all(&state.db).await.unwrap_or_default();
    let sesi_list: Vec<(u64, String, String)> = sqlx::query_as("SELECT id, kode_sesi, nama_sesi FROM sesi_waktu WHERE status_aktif=1 ORDER BY waktu_mulai ASC").fetch_all(&state.db).await.unwrap_or_default();
    let jadwal_list: Vec<(u64, String, String, String, String)> = sqlx::query_as(
        "SELECT j.id, j.kode_ujian, j.judul_ujian, m.nama_mapel, DATE_FORMAT(j.waktu_mulai, '%d/%m/%Y %H:%i')
         FROM jadwal_ujian j INNER JOIN bank_soal b ON b.id=j.bank_soal_id INNER JOIN mata_pelajaran m ON m.id=b.mata_pelajaran_id
         ORDER BY j.id DESC LIMIT 100",
    ).fetch_all(&state.db).await.unwrap_or_default();

    let kid = q.kelas.unwrap_or(0);
    let rid = q.ruang.unwrap_or(0);
    let sid = q.sesi.unwrap_or(0);
    let jid = q.jadwal.unwrap_or_else(|| jadwal_list.first().map(|x| x.0).unwrap_or(0));

    let peserta: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT s.nis, COALESCE(s.nomor_peserta,'-'), u.nama_lengkap, u.nama_pengguna, k.nama_kelas,
                COALESCE(r.nama_ruang, '-'), COALESCE(sw.nama_sesi, '-')
         FROM siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id
         INNER JOIN kelas k ON k.id=s.kelas_id AND k.status_aktif=1
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         LEFT JOIN sesi_ruang_siswa srs ON srs.siswa_id=s.id
         LEFT JOIN ruang_ujian r ON r.id=srs.ruang_ujian_id
         LEFT JOIN sesi_waktu sw ON sw.id=srs.sesi_waktu_id
         WHERE s.status_aktif=1
           AND (? = 0 OR s.kelas_id = ?)
           AND (? = 0 OR srs.ruang_ujian_id = ?)
           AND (? = 0 OR srs.sesi_waktu_id = ?)
         ORDER BY FIELD(k.tingkat,'VII','VIII','IX','X','XI','XII'), k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 400",
    ).bind(kid).bind(kid).bind(rid).bind(rid).bind(sid).bind(sid)
    .fetch_all(&state.db).await.unwrap_or_default();

    let pengawas: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT j.judul_ujian, DATE_FORMAT(j.waktu_mulai, '%d/%m/%Y %H:%i'), r.nama_ruang, u.nama_lengkap, COALESCE(pr.keterangan, '')
         FROM pengawas_ruang pr
         INNER JOIN jadwal_ujian j ON j.id=pr.jadwal_ujian_id
         INNER JOIN ruang_ujian r ON r.id=pr.ruang_ujian_id
         INNER JOIN guru g ON g.id=pr.guru_id
         INNER JOIN pengguna u ON u.id=g.pengguna_id
         WHERE (? = 0 OR pr.jadwal_ujian_id = ?) AND (? = 0 OR pr.ruang_ujian_id = ?)
         ORDER BY j.waktu_mulai ASC, r.nama_ruang ASC LIMIT 200",
    ).bind(jid).bind(jid).bind(rid).bind(rid).fetch_all(&state.db).await.unwrap_or_default();

    let kop_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT kunci, nilai FROM pengaturan_sekolah WHERE kunci IN ('kop_surat_1','kop_surat_2','kop_surat_3','judul_ujian_cetak','kepala_sekolah','nip_kepala','kota','alamat_sekolah','logo_kanan_url')",
    ).fetch_all(&state.db).await.unwrap_or_default();
    let kop: HashMap<String, String> = kop_rows.into_iter().collect();

    let jadwal_aktif = jadwal_list.iter().find(|x| x.0 == jid).cloned();

    render_view(&state, &headers, "pages/cbtcetak.html", "Pusat Cetak A4 (Kartu, Absensi & Berita Acara)", "cbtcetak", Some(&user),
        context! {
            tab => tab,
            kelas_list => kelas_list,
            ruang_list => ruang_list,
            sesi_list => sesi_list,
            jadwal_list => jadwal_list,
            jadwal_aktif => jadwal_aktif,
            kelas_id => kid,
            ruang_id => rid,
            sesi_id => sid,
            jadwal_id => jid,
            peserta => peserta,
            pengawas => pengawas,
            kop_1 => kop.get("kop_surat_1").cloned().unwrap_or_else(|| "PEMERINTAH PROVINSI / YAYASAN PENDIDIKAN".into()),
            kop_2 => kop.get("kop_surat_2").cloned().unwrap_or_else(|| "DINAS PENDIDIKAN DAN KEBUDAYAAN".into()),
            kop_3 => kop.get("kop_surat_3").cloned().unwrap_or_else(|| kop.get("alamat_sekolah").cloned().unwrap_or_default()),
            judul_ujian_cetak => kop.get("judul_ujian_cetak").cloned().unwrap_or_else(|| "PENILAIAN BERBASIS KOMPUTER (CBT)".into()),
            kepala_sekolah => kop.get("kepala_sekolah").cloned().unwrap_or_else(|| "Kepala Sekolah".into()),
            nip_kepala => kop.get("nip_kepala").cloned().unwrap_or_else(|| "-".into()),
            kota => kop.get("kota").cloned().unwrap_or_else(|| "Kota / Kabupaten".into()),
            logo_kanan => kop.get("logo_kanan_url").cloned().unwrap_or_default(),
        }).await
}

#[derive(Deserialize)]
pub struct KopCetakForm {
    pub _csrf: Option<String>,
    pub kop_surat_1: String,
    pub kop_surat_2: String,
    pub kop_surat_3: String,
    pub judul_ujian_cetak: String,
}

pub async fn post_simpan_kop(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Form(f): Form<KopCetakForm>,
) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if !user.is_admin_or_proktor() { return forbidden_response(); }
    if !check_csrf(Some(&user), &headers, f._csrf.as_deref().unwrap_or("")) {
        return redirect_flash("/cbtcetak?tab=kop", "err", "Token CSRF tidak valid.");
    }
    let pairs = [
        ("kop_surat_1", f.kop_surat_1.trim()),
        ("kop_surat_2", f.kop_surat_2.trim()),
        ("kop_surat_3", f.kop_surat_3.trim()),
        ("judul_ujian_cetak", f.judul_ujian_cetak.trim()),
    ];
    for (k, v) in pairs {
        let _ = sqlx::query(
            "INSERT INTO pengaturan_sekolah (kunci, nilai, deskripsi) VALUES (?, ?, 'Pengaturan Kop Cetak CBT')
             ON DUPLICATE KEY UPDATE nilai = VALUES(nilai)",
        ).bind(k).bind(v).execute(&state.db).await;
    }
    redirect_flash("/cbtcetak?tab=kop", "ok", "Pengaturan Kop Surat & Header Cetak berhasil disimpan.")
}

// ============================================================================
// WALI KELAS (/walisiswa, /walistruktur, /walicatatan)
// ============================================================================

pub async fn get_walisiswa(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let gid = user.guru_id.unwrap_or(0);
    let siswa: Vec<(u64, String, String, String, String)> = sqlx::query_as(
        "SELECT s.id, u.nama_lengkap, s.nis, k.nama_kelas, CAST(s.jenis_kelamin AS CHAR)
         FROM siswa s INNER JOIN pengguna u ON u.id=s.pengguna_id INNER JOIN kelas k ON k.id=s.kelas_id
         INNER JOIN tahun_pelajaran tp ON tp.id=k.tahun_pelajaran_id AND tp.status_aktif=1
         WHERE s.status_aktif=1 AND (? = 0 OR k.wali_kelas_guru_id = ?)
         ORDER BY k.nama_kelas ASC, u.nama_lengkap ASC LIMIT 200",
    ).bind(gid).bind(gid).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/wali_kelas.html", "Wali Kelas — Siswa Binaan", "walisiswa", Some(&user),
        context! { mode => "siswa", siswa => siswa }).await
}

pub async fn get_walistruktur(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let gid = user.guru_id.unwrap_or(0);
    let struktur: Vec<(u64, String, String, String)> = sqlx::query_as(
        "SELECT sk.id, k.nama_kelas, sk.jabatan, u.nama_lengkap
         FROM struktur_kelas sk INNER JOIN kelas k ON k.id=sk.kelas_id
         INNER JOIN siswa s ON s.id=sk.siswa_id INNER JOIN pengguna u ON u.id=s.pengguna_id
         WHERE (? = 0 OR k.wali_kelas_guru_id = ?) ORDER BY k.nama_kelas ASC, sk.urutan ASC",
    ).bind(gid).bind(gid).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/wali_kelas.html", "Wali Kelas — Struktur Kelas", "walistruktur", Some(&user),
        context! { mode => "struktur", struktur => struktur }).await
}

pub async fn get_walicatatan(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(user) = current_user(&state, &headers).await else { return redirect_to("/masuk"); };
    if user.is_siswa() { return forbidden_response(); }
    let gid = user.guru_id.unwrap_or(0);
    let catatan: Vec<(u64, String, String, String, String, String)> = sqlx::query_as(
        "SELECT c.id, k.nama_kelas, u.nama_lengkap, c.kategori, c.catatan, DATE_FORMAT(c.dibuat_pada,'%d/%m/%Y')
         FROM catatan_wali_kelas c INNER JOIN kelas k ON k.id=c.kelas_id
         INNER JOIN siswa s ON s.id=c.siswa_id INNER JOIN pengguna u ON u.id=s.pengguna_id
         WHERE (? = 0 OR k.wali_kelas_guru_id = ?) ORDER BY c.id DESC LIMIT 100",
    ).bind(gid).bind(gid).fetch_all(&state.db).await.unwrap_or_default();
    render_view(&state, &headers, "pages/wali_kelas.html", "Wali Kelas — Catatan Pembinaan", "walicatatan", Some(&user),
        context! { mode => "catatan", catatan => catatan }).await
}
