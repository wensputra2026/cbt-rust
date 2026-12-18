use crate::auth::session::{create_session, destroy_session, SESSION_COOKIE_NAME};
use crate::config::AppConfig;
use crate::db;
use crate::routes;
use crate::state::AppState;
use axum::http::Method;
use cbt_shared::auth::UserRole;
use serde_json::Value;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct TestResp {
    status: u16,
    headers: String,
    body: String,
}

async fn boot_test_server() -> (String, Arc<AppState>) {
    let cfg = AppConfig::from_env();
    let pool = db::init_pool(&cfg)
        .await
        .expect("Parity test membutuhkan koneksi MySQL `cbt` yang aktif");
    let state = Arc::new(AppState::new(cfg, pool, None));
    let app = routes::build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("Bind ephemeral port");
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (addr, state)
}

async fn http_call(
    addr: &str,
    method: Method,
    path: &str,
    cookie: Option<&str>,
    csrf: Option<&str>,
    body: Option<&str>,
) -> TestResp {
    let mut stream = TcpStream::connect(addr)
        .await
        .expect("Connect test loopback");
    let payload = body.unwrap_or("");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n"
    );
    if let Some(c) = cookie {
        req.push_str(&format!("Cookie: {SESSION_COOKIE_NAME}={c}\r\n"));
    }
    if let Some(tok) = csrf {
        req.push_str(&format!("X-CSRF-Token: {tok}\r\n"));
    }
    if !payload.is_empty() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    } else if matches!(method, Method::POST | Method::PUT | Method::DELETE) {
        req.push_str("Content-Length: 0\r\n");
    }
    req.push_str("\r\n");
    req.push_str(payload);

    stream.write_all(req.as_bytes()).await.unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8_lossy(&raw).to_string();
    let (hdr, body_str) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = hdr
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    TestResp {
        status,
        headers: hdr.to_string(),
        body: body_str.to_string(),
    }
}

#[tokio::test]
async fn parity_rbac_admin_guru_wali_siswa_and_csrf() {
    let (addr, state) = boot_test_server().await;

    // 1. Sesi per peran tanpa memodifikasi password database
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let guru_non_wali =
        create_session(&state, 63, "nenoliuadrian@gmail.com".into(), UserRole::Guru).await;
    let guru_wali =
        create_session(&state, 72, "dortiadonis19@gmail.com".into(), UserRole::Guru).await;
    let siswa = create_session(&state, 2, "0102911807".into(), UserRole::Siswa).await;

    // 2. Guest selalu ditolak 401
    for p in [
        "/api/v1/auth/me",
        "/api/v1/users/admin",
        "/api/v1/cbt/bank",
        "/api/v1/cbt/anticheat",
        "/api/v1/wali",
        "/api/v1/db/manager",
        "/api/v1/exam/nilai",
    ] {
        let r = http_call(&addr, Method::GET, p, None, None, None).await;
        assert_eq!(r.status, 401, "Guest must get 401 on {p}");
    }

    // 3. CSRF wajib untuk mutasi
    let no_csrf = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/jenis",
        Some(&admin.session_id),
        None,
        Some(r#"{"nama_jenis":"X","kode_jenis":"X"}"#),
    )
    .await;
    assert_eq!(no_csrf.status, 403, "Mutasi tanpa CSRF wajib 403");

    // 4. Admin parity READ semua modul kritis -> 200
    for p in [
        "/api/v1/dashboard/admin",
        "/api/v1/users/admin",
        "/api/v1/users/guru",
        "/api/v1/users/siswa",
        "/api/v1/master/tahun",
        "/api/v1/master/mapel",
        "/api/v1/master/jurusan",
        "/api/v1/master/ekstra",
        "/api/v1/master/kelas",
        "/api/v1/master/siswa",
        "/api/v1/master/alumni",
        "/api/v1/master/guru",
        "/api/v1/settings/sekolah",
        "/api/v1/settings/pengumuman",
        "/api/v1/settings/logs",
        "/api/v1/cbt/jenis",
        "/api/v1/cbt/sesi",
        "/api/v1/cbt/ruang",
        "/api/v1/cbt/nomor-peserta",
        "/api/v1/cbt/sesi-siswa",
        "/api/v1/cbt/alokasi",
        "/api/v1/cbt/pengawas",
        "/api/v1/cbt/token",
        "/api/v1/cbt/bank",
        "/api/v1/cbt/jadwal",
        "/api/v1/cbt/activate",
        "/api/v1/cbt/status",
        "/api/v1/cbt/anticheat",
        "/api/v1/cbt/nilai",
        "/api/v1/cbt/rekap",
        "/api/v1/cbt/cetak",
        "/api/v1/wali",
        "/api/v1/elearning/jadwal",
        "/api/v1/elearning/materi",
        "/api/v1/elearning/perpustakaan",
        "/api/v1/elearning/logs",
        "/api/v1/elearning/rekap",
        "/api/v1/rapor",
        "/api/v1/bukuinduk",
        "/api/v1/db/manager",
    ] {
        let r = http_call(&addr, Method::GET, p, Some(&admin.session_id), None, None).await;
        assert_eq!(r.status, 200, "Admin failed on {p}: {}", r.body);
    }

    // 5. Admin dilarang masuk endpoint khusus Siswa (403)
    let adm_siswa = http_call(
        &addr,
        Method::GET,
        "/api/v1/exam/nilai",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(adm_siswa.status, 403);

    // 6. Guru non-Wali ditolak dari endpoint Admin, Setup CBT, Wali Kelas & Cross-Guru IDOR (403)
    for p in [
        "/api/v1/users/admin",
        "/api/v1/master/tahun",
        "/api/v1/cbt/anticheat",
        "/api/v1/cbt/pengawas",
        "/api/v1/cbt/rekap/120",
        "/api/v1/wali",
        "/api/v1/db/manager",
    ] {
        let r = http_call(
            &addr,
            Method::GET,
            p,
            Some(&guru_non_wali.session_id),
            None,
            None,
        )
        .await;
        assert_eq!(r.status, 403, "Non-wali Guru must get 403 on {p}: {}", r.body);
    }
    let guru_post_jenis = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/jenis",
        Some(&guru_non_wali.session_id),
        Some(&guru_non_wali.csrf_token),
        Some(r#"{"nama_jenis":"TEST","kode_jenis":"TST"}"#),
    )
    .await;
    assert_eq!(guru_post_jenis.status, 403);

    // HIGH-08: Guru ditolak memutasi token ujian (403)
    let guru_post_tok = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/token",
        Some(&guru_non_wali.session_id),
        Some(&guru_non_wali.csrf_token),
        Some(r#"{"auto":false,"jarak_menit":15,"force_new":true}"#),
    )
    .await;
    assert_eq!(guru_post_tok.status, 403);

    // CRIT-01: Guru ditolak mengakses /cbt/activate (403 Forbidden), dan bahkan Admin tidak bisa menonaktifkan akun Admin (id=1) -> 0 row affected
    let guru_deact_admin = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/activate",
        Some(&guru_non_wali.session_id),
        Some(&guru_non_wali.csrf_token),
        Some(r#"{"user_ids":[1],"active":false}"#),
    )
    .await;
    assert_eq!(guru_deact_admin.status, 403, "Guru harus ditolak 403 pada /cbt/activate");

    let admin_deact_admin = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/activate",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"user_ids":[1],"active":false}"#),
    )
    .await;
    assert_eq!(admin_deact_admin.status, 200);
    let deact_j: Value = serde_json::from_str(&admin_deact_admin.body).unwrap();
    assert_eq!(deact_j["data"].as_u64(), Some(0), "CRIT-01: Admin account must NEVER be deactivated via /cbt/activate");

    // Verifikasi semua endpoint Admin-only menolak Guru dengan 403 Forbidden (Zero RBAC Leak!)
    for admin_only_ep in [
        "/api/v1/master/kelas",
        "/api/v1/cbt/jenis",
        "/api/v1/cbt/sesi",
        "/api/v1/cbt/ruang",
        "/api/v1/cbt/nomor-peserta?id_kelas=15",
        "/api/v1/cbt/sesi-siswa?id_kelas=15",
        "/api/v1/cbt/alokasi",
        "/api/v1/cbt/token",
        "/api/v1/cbt/cetak",
        "/api/v1/cbt/activate",
        "/api/v1/elearning/jadwal",
        "/api/v1/elearning/perpustakaan",
        "/api/v1/elearning/logs",
        "/api/v1/elearning/rekap",
        "/api/v1/rapor",
        "/api/v1/sync/export",
    ] {
        let r = http_call(&addr, Method::GET, admin_only_ep, Some(&guru_non_wali.session_id), None, None).await;
        assert_eq!(
            r.status, 403,
            "RBAC Leak: Guru seharusnya mendapat 403 pada {admin_only_ep}, dapat {} {}",
            r.status, r.body
        );
    }

    // Guru logs & dashboard: 200 dan ter-scope ke akun sendiri (tanpa bocoran log Admin)
    let guru_logs = http_call(
        &addr,
        Method::GET,
        "/api/v1/settings/logs?page=1&per_page=10",
        Some(&guru_non_wali.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(guru_logs.status, 200, "Guru must access own logs: {}", guru_logs.body);
    let glog_j: Value = serde_json::from_str(&guru_logs.body).unwrap();
    for item in glog_j["data"]["items"].as_array().into_iter().flatten() {
        assert_eq!(item["id_user"].as_i64(), Some(63), "Guru logs must only show own id_user");
    }

    // MED-04: Perpustakaan menolak URL javascript: (400)
    let bad_lib = http_call(
        &addr,
        Method::POST,
        "/api/v1/elearning/perpustakaan",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"url":"javascript:alert(1)","site_name":"XSS","title":"XSS","description":""}"#),
    )
    .await;
    assert_eq!(bad_lib.status, 400, "javascript: URL must be rejected");

    // MED-01: DB Manager data_kb harus > 0.0 (CAST AS DOUBLE sukses decode NEWDECIMAL)
    let dbm = http_call(&addr, Method::GET, "/api/v1/db/manager", Some(&admin.session_id), None, None).await;
    assert_eq!(dbm.status, 200);
    let dbm_j: Value = serde_json::from_str(&dbm.body).unwrap();
    let max_kb = dbm_j["data"]["tables"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["data_kb"].as_f64())
        .fold(0.0f64, f64::max);
    assert!(max_kb > 1000.0, "DB Manager data_kb must reflect real table sizes (got {max_kb})");

    // 7. Guru Wali Kelas diizinkan akses /api/v1/wali (200) + mendapat daftar siswa binaannya
    let wali_ok = http_call(
        &addr,
        Method::GET,
        "/api/v1/wali",
        Some(&guru_wali.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(wali_ok.status, 200);
    let wali_json: Value = serde_json::from_str(&wali_ok.body).unwrap();
    assert!(
        wali_json["data"]["siswa_list"]
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        "Wali Kelas must see homeroom students"
    );

    // 8. Siswa diizinkan akses dashboard/profil/nilai siswa, ditolak semua admin/guru
    for p in ["/api/v1/dashboard/siswa", "/api/v1/profile/siswa", "/api/v1/exam/nilai"] {
        let r = http_call(&addr, Method::GET, p, Some(&siswa.session_id), None, None).await;
        assert_eq!(r.status, 200, "Siswa failed on {p}");
    }
    for p in [
        "/api/v1/cbt/bank",
        "/api/v1/cbt/status",
        "/api/v1/cbt/anticheat",
        "/api/v1/db/manager",
    ] {
        let r = http_call(&addr, Method::GET, p, Some(&siswa.session_id), None, None).await;
        assert_eq!(r.status, 403, "Siswa must get 403 on {p}");
    }

    // Cleanup sessions
    for s in [&admin, &guru_non_wali, &guru_wali, &siswa] {
        destroy_session(&state, &s.session_id).await;
    }
}

#[tokio::test]
async fn parity_crud_roundtrip_and_reports_csv() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;

    // 1. CRUD Roundtrip pada cbt_jenis (create -> read -> update -> delete, bersih tanpa residu)
    let create_res = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/jenis",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"nama_jenis":"PARITY_TEST_JENIS","kode_jenis":"PTJ"}"#),
    )
    .await;
    assert_eq!(create_res.status, 200, "Create jenis failed: {}", create_res.body);
    let cj: Value = serde_json::from_str(&create_res.body).unwrap();
    let created_id = cj["data"].as_i64().expect("id_jenis created") as i32;

    let list_res = http_call(&addr, Method::GET, "/api/v1/cbt/jenis", Some(&admin.session_id), None, None).await;
    assert!(list_res.body.contains("PARITY_TEST_JENIS"));

    let upd_body = format!(
        r#"{{"id_jenis":{created_id},"nama_jenis":"PARITY_TEST_UPD","kode_jenis":"PTU"}}"#
    );
    let upd_res = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/jenis",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&upd_body),
    )
    .await;
    assert_eq!(upd_res.status, 200);

    let del_body = format!(r#"{{"ids":[{created_id}]}}"#);
    let del_res = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/jenis/bulk-delete",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&del_body),
    )
    .await;
    assert_eq!(del_res.status, 200);
    let after_del = http_call(&addr, Method::GET, "/api/v1/cbt/jenis", Some(&admin.session_id), None, None).await;
    assert!(!after_del.body.contains("PARITY_TEST_UPD"));

    // 2. Report & Export Parity: DB inventory CSV (71 tables) + Nilai CSV
    let inv_csv = http_call(
        &addr,
        Method::GET,
        "/api/v1/db/inventory-csv",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(inv_csv.status, 200);
    assert!(inv_csv.headers.to_lowercase().contains("text/csv"));
    assert!(inv_csv.body.contains("cbt_bank_soal"));
    assert!(inv_csv.body.contains("master_siswa"));

    let nilai_csv = http_call(
        &addr,
        Method::GET,
        "/api/v1/cbt/nilai/export",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(nilai_csv.status, 200);
    assert!(nilai_csv.headers.to_lowercase().contains("text/csv"));

    // 3. Rekap & Analisis Parity pada jadwal rekap nyata di database
    let rekap = http_call(&addr, Method::GET, "/api/v1/cbt/rekap", Some(&admin.session_id), None, None).await;
    assert_eq!(rekap.status, 200);
    let rj: Value = serde_json::from_str(&rekap.body).unwrap();
    if let Some(first_id) = rj["data"]["items"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|it| it["id_jadwal"].as_i64())
    {
        let an_path = format!("/api/v1/cbt/analisis?id_jadwal={first_id}");
        let analisis = http_call(&addr, Method::GET, &an_path, Some(&admin.session_id), None, None).await;
        assert_eq!(analisis.status, 200, "Analisis failed on {an_path}: {}", analisis.body);
    }

    // 4. Exam Engine Guard Parity: schedule invalid & confirm payload no leak
    let siswa = create_session(&state, 2, "0102911807".into(), UserRole::Siswa).await;
    let bad_start = http_call(
        &addr,
        Method::POST,
        "/api/v1/exam/start",
        Some(&siswa.session_id),
        Some(&siswa.csrf_token),
        Some(r#"{"id_jadwal":999999,"token":"BADTOK"}"#),
    )
    .await;
    assert!(matches!(bad_start.status, 400 | 403 | 404));

    destroy_session(&state, &admin.session_id).await;
    destroy_session(&state, &siswa.session_id).await;
}

#[tokio::test]
async fn parity_bank_detail_buatsoal_and_export_docx() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let guru_other = create_session(
        &state,
        63,
        "nenoliuadrian@gmail.com".into(),
        UserRole::Guru,
    )
    .await;

    // 1. Bank 188 (arsip TP 7, Smt 1) tetap dapat dibuka lewat /api/v1/cbt/bank/188
    let d188 = http_call(
        &addr,
        Method::GET,
        "/api/v1/cbt/bank/188",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(d188.status, 200, "Detail Bank 188 failed: {}", d188.body);
    let dj: Value = serde_json::from_str(&d188.body).unwrap();
    assert_eq!(dj["data"]["bank"]["bank_kode"].as_str(), Some("KIMIA_X"));
    assert_eq!(dj["data"]["count_pg"].as_i64(), Some(3));
    assert_eq!(dj["data"]["count_kompleks"].as_i64(), Some(1));
    assert_eq!(dj["data"]["count_isian"].as_i64(), Some(3));
    assert_eq!(dj["data"]["count_esai"].as_i64(), Some(5));
    let soals_188 = dj["data"]["soals"].as_array().unwrap();
    assert_eq!(soals_188.len(), 12);
    let pg2 = soals_188
        .iter()
        .find(|s| s["jenis"].as_i64() == Some(1) && s["nomor_soal"].as_i64() == Some(2))
        .expect("PG #2 on Bank 188 must exist");
    assert_eq!(pg2["jawaban"].as_str(), Some("D"));

    // 2. Filter TP aktif (7/1) menampilkan KIMIA_X (is_arsip == false), dan periode lama (6/1) menampilkan Mode Arsip (is_arsip == true)
    let aktif_res = http_call(
        &addr,
        Method::GET,
        "/api/v1/cbt/bank?id_tp=7&id_smt=1",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(aktif_res.status, 200);
    let akj: Value = serde_json::from_str(&aktif_res.body).unwrap();
    assert_eq!(akj["data"]["is_arsip"].as_bool(), Some(false));
    assert!(aktif_res.body.contains("KIMIA_X"));

    let arsip = http_call(
        &addr,
        Method::GET,
        "/api/v1/cbt/bank?id_tp=6&id_smt=1",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(arsip.status, 200);
    let aj: Value = serde_json::from_str(&arsip.body).unwrap();
    assert_eq!(aj["data"]["is_arsip"].as_bool(), Some(true));

    // 3. Export DOCX Bank 188 menghasilkan berkas Word OOXML valid
    let exp = http_call(
        &addr,
        Method::GET,
        "/api/v1/cbt/bank/188/export-docx",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(exp.status, 200);
    assert!(exp.headers.to_lowercase().contains("wordprocessingml"));
    assert!(exp.body.starts_with("PK"));

    // 4. IDOR guard: Guru lain tidak boleh melihat/menyalin/menambah soal Bank 188 (milik guru ID 9)
    let idor_get = http_call(
        &addr,
        Method::GET,
        "/api/v1/cbt/bank/188",
        Some(&guru_other.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(idor_get.status, 404);
    let idor_copy = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/bank/188/copy",
        Some(&guru_other.session_id),
        Some(&guru_other.csrf_token),
        Some("{}"),
    )
    .await;
    assert_eq!(idor_copy.status, 403);

    // 5. Roundtrip bersih: Copy Bank 188 -> Tambah Soal -> Save Soal (preserve_tampilkan) -> Save Selected -> Reorder -> Delete Soal (renumber) -> Hapus Bank salinan
    let copied = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/bank/188/copy",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some("{}"),
    )
    .await;
    assert_eq!(copied.status, 200, "Copy bank failed: {}", copied.body);
    let new_bank_id = serde_json::from_str::<Value>(&copied.body).unwrap()["data"]
        .as_i64()
        .unwrap() as i32;

    let added = http_call(
        &addr,
        Method::POST,
        &format!("/api/v1/cbt/bank/{new_bank_id}/tambah-soal"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"jenis":1}"#),
    )
    .await;
    assert_eq!(added.status, 200, "Tambah soal failed: {}", added.body);
    let added_j: Value = serde_json::from_str(&added.body).unwrap();
    let new_soal_id = added_j["data"]["id_soal"].as_i64().unwrap() as i32;
    assert_eq!(added_j["data"]["nomor_soal"].as_i64(), Some(4));

    // Edit soal baru via /api/v1/cbt/soal
    let save_body = format!(
        r#"{{"id_soal":{new_soal_id},"bank_id":{new_bank_id},"jenis":1,"nomor_soal":4,"soal":"<p>Uji Paritas</p>","opsi_a":"A1","opsi_b":"B1","opsi_c":"C1","opsi_d":"D1","opsi_e":"E1","jawaban":"C","tampilkan":0,"preserve_tampilkan":true}}"#
    );
    let saved = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/soal",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&save_body),
    )
    .await;
    assert_eq!(saved.status, 200, "Save soal failed: {}", saved.body);

    // Ambil semua PG di bank salinan -> pilih 3 dari 4 lalu simpan pilihan & reorder
    let det_new = http_call(
        &addr,
        Method::GET,
        &format!("/api/v1/cbt/bank/{new_bank_id}"),
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    let dnj: Value = serde_json::from_str(&det_new.body).unwrap();
    let pg_ids: Vec<i64> = dnj["data"]["soals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["jenis"].as_i64() == Some(1))
        .map(|s| s["id_soal"].as_i64().unwrap())
        .collect();
    assert_eq!(pg_ids.len(), 4);

    let sel_body = format!(
        r#"{{"jenis":1,"checked_ids":[{},{},{}],"unchecked_ids":[{}]}}"#,
        pg_ids[0], pg_ids[1], pg_ids[3], pg_ids[2]
    );
    let sel_res = http_call(
        &addr,
        Method::POST,
        &format!("/api/v1/cbt/bank/{new_bank_id}/save-selected"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&sel_body),
    )
    .await;
    assert_eq!(sel_res.status, 200, "Save selected failed: {}", sel_res.body);

    let reord_body = format!(
        r#"{{"jenis":1,"ordered_ids":[{},{},{},{}]}}"#,
        pg_ids[1], pg_ids[0], pg_ids[2], pg_ids[3]
    );
    let reord_res = http_call(
        &addr,
        Method::POST,
        &format!("/api/v1/cbt/bank/{new_bank_id}/reorder-soals"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&reord_body),
    )
    .await;
    assert_eq!(reord_res.status, 200, "Reorder failed: {}", reord_res.body);

    // Hapus 1 soal -> verifikasi penomoran ulang otomatis 1, 2, 3
    let del_s = http_call(
        &addr,
        Method::DELETE,
        &format!("/api/v1/cbt/soal/{}", pg_ids[0]),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        None,
    )
    .await;
    assert_eq!(del_s.status, 200, "Delete soal failed: {}", del_s.body);
    let det_after = http_call(
        &addr,
        Method::GET,
        &format!("/api/v1/cbt/bank/{new_bank_id}"),
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    let daj: Value = serde_json::from_str(&det_after.body).unwrap();
    let pg_nos: Vec<i64> = daj["data"]["soals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["jenis"].as_i64() == Some(1))
        .map(|s| s["nomor_soal"].as_i64().unwrap())
        .collect();
    assert_eq!(pg_nos, vec![1, 2, 3]);

    // Cleanup bank salinan (0 residu di database!)
    let cleanup = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/bank/bulk-delete",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&format!(r#"{{"ids":[{new_bank_id}]}}"#)),
    )
    .await;
    assert_eq!(cleanup.status, 200, "Cleanup copied bank failed: {}", cleanup.body);

    destroy_session(&state, &admin.session_id).await;
    destroy_session(&state, &guru_other.session_id).await;
}

#[tokio::test]
async fn parity_guru_edit_jabatan_and_level_crud() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let guru = create_session(
        &state,
        63,
        "nenoliuadrian@gmail.com".into(),
        UserRole::Guru,
    )
    .await;

    // 1. Admin dapat membuka /api/v1/master/guru/1/jabatan (paritas /dataguru/editJabatan/1)
    let det = http_call(
        &addr,
        Method::GET,
        "/api/v1/master/guru/1/jabatan",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(det.status, 200, "editJabatan/1 failed: {}", det.body);
    let dj: Value = serde_json::from_str(&det.body).unwrap();
    assert_eq!(dj["data"]["guru"]["id_guru"].as_i64(), Some(1));
    assert!(dj["data"]["jabatan_levels"].as_array().unwrap().len() >= 5);
    assert!(!dj["data"]["kelas_list"].as_array().unwrap().is_empty());
    assert!(!dj["data"]["mapel_list"].as_array().unwrap().is_empty());
    assert!(dj["data"]["before"].is_object(), "Guru 1 should expose previous semester snapshot");

    // 2. Guru non-admin ditolak (403)
    let denied = http_call(
        &addr,
        Method::GET,
        "/api/v1/master/guru/1/jabatan",
        Some(&guru.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(denied.status, 403);

    // 3. Level Jabatan 1..5 dilindungi (400 jika coba edit/hapus)
    let bad_edit = http_call(
        &addr,
        Method::POST,
        "/api/v1/master/guru/level",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"id_level":4,"level":"Hack"}"#),
    )
    .await;
    assert_eq!(bad_edit.status, 400);
    let bad_del = http_call(
        &addr,
        Method::DELETE,
        "/api/v1/master/guru/level/5",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        None,
    )
    .await;
    assert_eq!(bad_del.status, 400);

    // 4. CRUD Level Jabatan kustom (>5) lalu bersihkan (0 residu)
    let created = http_call(
        &addr,
        Method::POST,
        "/api/v1/master/guru/level",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"level":"Koordinator Lab Uji"}"#),
    )
    .await;
    assert_eq!(created.status, 200, "Create level failed: {}", created.body);
    let new_lv_id = serde_json::from_str::<Value>(&created.body).unwrap()["data"]
        .as_i64()
        .unwrap();
    assert!(new_lv_id > 5);

    let upd = http_call(
        &addr,
        Method::POST,
        "/api/v1/master/guru/level",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&format!(r#"{{"id_level":{new_lv_id},"level":"Kepala Lab Uji"}}"#)),
    )
    .await;
    assert_eq!(upd.status, 200);

    let del = http_call(
        &addr,
        Method::DELETE,
        &format!("/api/v1/master/guru/level/{new_lv_id}"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        None,
    )
    .await;
    assert_eq!(del.status, 200);

    destroy_session(&state, &admin.session_id).await;
    destroy_session(&state, &guru.session_id).await;
}

#[tokio::test]
async fn parity_favicon_and_dataalumni_full() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let guru = create_session(
        &state,
        63,
        "nenoliuadrian@gmail.com".into(),
        UserRole::Guru,
    )
    .await;

    // 1. /favicon.ico harus mengembalikan gambar PNG/icon asli (bukan HTML SPA fallback!)
    let fav = http_call(&addr, Method::GET, "/favicon.ico", None, None, None).await;
    assert_eq!(fav.status, 200, "favicon.ico failed");
    assert!(
        fav.headers.to_ascii_lowercase().contains("content-type: image/"),
        "favicon.ico harus bertipe image/*, headers: {}",
        fav.headers
    );
    assert!(
        fav.body.len() > 100 && fav.body.contains("PNG"),
        "favicon harus memuat payload PNG asli logo sekolah"
    );

    // 2. GET /api/v1/master/alumni?filter=2 mengembalikan payload lengkap paritas Dataalumni.php
    let alm = http_call(
        &addr,
        Method::GET,
        "/api/v1/master/alumni?filter=2",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(alm.status, 200, "alumni list failed: {}", alm.body);
    let aj: Value = serde_json::from_str(&alm.body).unwrap();
    let alumnis = aj["data"]["alumnis"].as_array().unwrap();
    assert_eq!(alumnis.len(), 141, "Harus menampilkan seluruh 141 alumni status=2");
    assert!(
        aj["data"]["tahun_lulus_list"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_i64() == Some(2026))
    );
    assert!(aj["data"]["kelas_akhir_list"].as_array().unwrap().len() >= 4);

    // 3. Filter tahun=2026 & kelas=XII Merdeka 1 (36 alumni)
    let alm_f = http_call(
        &addr,
        Method::GET,
        "/api/v1/master/alumni?filter=2&tahun=2026&kelas=XII%20Merdeka%201",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(alm_f.status, 200);
    let afj: Value = serde_json::from_str(&alm_f.body).unwrap();
    assert_eq!(afj["data"]["alumnis"].as_array().unwrap().len(), 36);

    // 4. Filter Pindah (3) & Keluar (4) berjalan bersih + Guru non-admin ditolak (403)
    let alm3 = http_call(
        &addr,
        Method::GET,
        "/api/v1/master/alumni?filter=3",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(alm3.status, 200);
    let denied = http_call(
        &addr,
        Method::GET,
        "/api/v1/master/alumni?filter=2",
        Some(&guru.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(denied.status, 403);

    destroy_session(&state, &admin.session_id).await;
    destroy_session(&state, &guru.session_id).await;
}

async fn http_call_multipart(
    addr: &str,
    path: &str,
    cookie: Option<&str>,
    csrf: Option<&str>,
    boundary: &str,
    body_bytes: &[u8],
) -> TestResp {
    let mut stream = TcpStream::connect(addr)
        .await
        .expect("Connect test loopback");
    let mut req = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: multipart/form-data; boundary={boundary}\r\nContent-Length: {}\r\n",
        body_bytes.len()
    );
    if let Some(c) = cookie {
        req.push_str(&format!("Cookie: {SESSION_COOKIE_NAME}={c}\r\n"));
    }
    if let Some(tok) = csrf {
        req.push_str(&format!("X-CSRF-Token: {tok}\r\n"));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).await.unwrap();
    stream.write_all(body_bytes).await.unwrap();

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.unwrap();
    let text = String::from_utf8_lossy(&raw).to_string();
    let (hdr, body_str) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status = hdr
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    TestResp {
        status,
        headers: hdr.to_string(),
        body: body_str.to_string(),
    }
}

#[tokio::test]
async fn parity_user_management_uploads_and_db_backup() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let guru = create_session(
        &state,
        63,
        "nenoliuadrian@gmail.com".into(),
        UserRole::Guru,
    )
    .await;

    // 1. Admin tidak bisa menonaktifkan akun sendiri
    let self_off = http_call(
        &addr,
        Method::POST,
        "/api/v1/users/admin/1/toggle",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"active":false}"#),
    )
    .await;
    assert_eq!(self_off.status, 400, "Admin tidak boleh menonaktifkan dirinya sendiri");

    // 2. CRUD Administrator sementara (create -> edit -> reset-password -> toggle -> cleanup 0 residu)
    let tmp_uname = format!("zz_adm_{}", chrono::Utc::now().timestamp() % 100000);
    let created = http_call(
        &addr,
        Method::POST,
        "/api/v1/users/admin",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&format!(
            r#"{{"username":"{tmp_uname}","first_name":"Admin","last_name":"Uji","email":"uji@test.local","password":"Password123!"}}"#
        )),
    )
    .await;
    assert_eq!(created.status, 200, "Create admin failed: {}", created.body);
    let new_uid = serde_json::from_str::<Value>(&created.body).unwrap()["data"]
        .as_u64()
        .unwrap() as u32;

    let edited = http_call(
        &addr,
        Method::POST,
        &format!("/api/v1/users/admin/{new_uid}/edit"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"first_name":"AdminEdited","last_name":"Parity","email":"edited@test.local"}"#),
    )
    .await;
    assert_eq!(edited.status, 200, "Edit admin failed: {}", edited.body);

    let reset = http_call(
        &addr,
        Method::POST,
        &format!("/api/v1/users/admin/{new_uid}/reset-password"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&format!(r#"{{"username":"{tmp_uname}","password":"NewPassword99!"}}"#)),
    )
    .await;
    assert_eq!(reset.status, 200, "Reset admin failed: {}", reset.body);

    let tog = http_call(
        &addr,
        Method::POST,
        &format!("/api/v1/users/admin/{new_uid}/toggle"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(r#"{"active":false}"#),
    )
    .await;
    assert_eq!(tog.status, 200);

    // Cleanup admin sementara (0 residu)
    let _ = sqlx::query("DELETE FROM users_groups WHERE user_id = ?")
        .bind(new_uid)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(new_uid)
        .execute(&state.db)
        .await;

    // 2b. Filter status akun login siswa (Aktif vs Tidak Aktif) pada /api/v1/users/siswa
    let r_all = http_call(
        &addr,
        Method::GET,
        "/api/v1/users/siswa?page=1&per_page=10&status_induk=1",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    let r_act = http_call(
        &addr,
        Method::GET,
        "/api/v1/users/siswa?page=1&per_page=10&status_induk=1&active=1",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    let r_inact = http_call(
        &addr,
        Method::GET,
        "/api/v1/users/siswa?page=1&per_page=10&status_induk=1&active=0",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(r_all.status, 200);
    assert_eq!(r_act.status, 200);
    assert_eq!(r_inact.status, 200);
    let j_all: Value = serde_json::from_str(&r_all.body).unwrap();
    let j_act: Value = serde_json::from_str(&r_act.body).unwrap();
    let j_inact: Value = serde_json::from_str(&r_inact.body).unwrap();
    let tot_all = j_all["data"]["total"].as_u64().unwrap();
    let tot_act = j_act["data"]["total"].as_u64().unwrap();
    let tot_inact = j_inact["data"]["total"].as_u64().unwrap();
    assert_eq!(
        tot_act + tot_inact,
        tot_all,
        "Total akun aktif ({tot_act}) + nonaktif ({tot_inact}) harus sama dengan total ({tot_all})"
    );
    assert!(j_act["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["active"] == true));
    assert!(j_inact["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["active"] == false));

    // 3. RBAC: Guru dilarang mengakses User Management, Upload Sekolah, dan DB Backup
    for p in ["/api/v1/users/admin", "/api/v1/users/guru", "/api/v1/db/backup-sql"] {
        let r = http_call(&addr, Method::GET, p, Some(&guru.session_id), None, None).await;
        assert_eq!(r.status, 403, "Guru harus 403 pada {p}");
    }

    // 4. Filter User Siswa + Reset percobaan login siswa
    let siswa_list = http_call(
        &addr,
        Method::GET,
        "/api/v1/users/siswa?page=1&per_page=10&status_induk=1",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(siswa_list.status, 200, "users/siswa failed: {}", siswa_list.body);
    let sj: Value = serde_json::from_str(&siswa_list.body).unwrap();
    let first_siswa_id = sj["data"]["items"][0]["id_siswa"].as_i64().unwrap();
    let rst_att = http_call(
        &addr,
        Method::POST,
        &format!("/api/v1/users/siswa/{first_siswa_id}/reset-login"),
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some("{}"),
    )
    .await;
    assert_eq!(rst_att.status, 200, "reset-login siswa failed: {}", rst_att.body);

    // 5. Security Upload: tolak berkas palsu bukan gambar (magic bytes validation)
    let boundary = "----CbtParityBoundary123";
    let fake_body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"slot\"\r\n\r\nlogo_kiri\r\n\
         --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"evil.png\"\r\nContent-Type: image/png\r\n\r\n<?php echo 'pwn'; ?>\r\n\
         --{boundary}--\r\n"
    );
    let bad_up = http_call_multipart(
        &addr,
        "/api/v1/settings/sekolah/upload-image",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        boundary,
        fake_body.as_bytes(),
    )
    .await;
    assert_eq!(
        bad_up.status, 400,
        "Upload non-gambar wajib ditolak 400: {}",
        bad_up.body
    );

    // 6. Backup SQL pure-Rust non-destruktif
    let sql_bak = http_call(
        &addr,
        Method::GET,
        "/api/v1/db/backup-sql",
        Some(&admin.session_id),
        None,
        None,
    )
    .await;
    assert_eq!(sql_bak.status, 200, "db/backup-sql failed");
    assert!(
        sql_bak.headers.to_ascii_lowercase().contains("application/sql"),
        "Header harus application/sql, got: {}",
        sql_bak.headers
    );
    assert!(sql_bak.body.contains("CREATE TABLE `users`"));
    assert!(sql_bak.body.contains("CREATE TABLE `cbt_soal`"));
    assert!(sql_bak.body.contains("INSERT INTO `setting`"));
    assert!(sql_bak.body.contains("SET FOREIGN_KEY_CHECKS = 1;"));

    destroy_session(&state, &admin.session_id).await;
    destroy_session(&state, &guru.session_id).await;
}

#[tokio::test]
async fn parity_e2e_student_cbt_exam_lifecycle() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let siswa = create_session(&state, 2, "0102911807".into(), UserRole::Siswa).await;
    let siswa_tab2 = create_session(&state, 2, "0102911807".into(), UserRole::Siswa).await;

    // Ambil identitas siswa nyata (read-only) untuk membangun Bank & Jadwal isolasi sementara
    let (id_tp, id_smt): (i32, i32) = sqlx::query_as(
        "SELECT (SELECT id_tp FROM master_tp WHERE active = 1 LIMIT 1),
                (SELECT id_smt FROM master_smt WHERE active = 1 LIMIT 1)",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let (id_siswa, id_kelas, level_id): (i32, i32, i32) = sqlx::query_as(
        "SELECT s.id_siswa, ks.id_kelas, mk.level_id
         FROM master_siswa s
         INNER JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         WHERE s.username = '0102911807' LIMIT 1",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_one(&state.db)
    .await
    .unwrap();

    let (id_mapel,): (i32,) = sqlx::query_as("SELECT id_mapel FROM master_mapel LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let (id_guru,): (i32,) = sqlx::query_as("SELECT id_guru FROM master_guru LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let (id_jenis,): (i32,) = sqlx::query_as("SELECT id_jenis FROM cbt_jenis LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();

    // Bersihkan residu dari run sebelumnya apabila pernah berhenti prematur
    let old_banks: Vec<(i32,)> =
        sqlx::query_as("SELECT id_bank FROM cbt_bank_soal WHERE bank_kode = '__E2E_CBT_PARITY__'")
            .fetch_all(&state.db)
            .await
            .unwrap_or_default();
    for (ob,) in old_banks {
        let old_jdws: Vec<(i32,)> =
            sqlx::query_as("SELECT id_jadwal FROM cbt_jadwal WHERE id_bank = ?")
                .bind(ob)
                .fetch_all(&state.db)
                .await
                .unwrap_or_default();
        for (oj,) in old_jdws {
            let _ = sqlx::query("DELETE FROM cbt_soal_siswa WHERE id_jadwal = ?").bind(oj).execute(&state.db).await;
            let _ = sqlx::query("DELETE FROM cbt_durasi_siswa WHERE id_jadwal = ?").bind(oj).execute(&state.db).await;
            let _ = sqlx::query("DELETE FROM cbt_siswa WHERE id_jadwal = ?").bind(oj).execute(&state.db).await;
            let _ = sqlx::query("DELETE FROM cbt_jadwal WHERE id_jadwal = ?").bind(oj).execute(&state.db).await;
        }
        let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?").bind(ob).execute(&state.db).await;
    }

    // 1. Buat Bank Soal sementara berisi 5 tipe soal (1 PG, 1 PGK, 1 Jodohkan, 1 Isian, 1 Esai)
    let bank_req = serde_json::json!({
        "bank_kode": "__E2E_CBT_PARITY__",
        "bank_level": level_id.to_string(),
        "bank_kelas_ids": [id_kelas],
        "bank_mapel_id": id_mapel,
        "bank_guru_id": id_guru,
        "tampil_pg": 1, "bobot_pg": 20,
        "tampil_kompleks": 1, "bobot_kompleks": 20,
        "tampil_jodohkan": 1, "bobot_jodohkan": 20,
        "tampil_isian": 1, "bobot_isian": 20,
        "tampil_esai": 1, "bobot_esai": 20,
        "opsi": 4, "kkm": 75, "soal_agama": "-", "status": 1
    });
    let bank_res = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/bank",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&bank_req.to_string()),
    )
    .await;
    assert_eq!(bank_res.status, 200, "Create temp bank failed: {}", bank_res.body);
    let id_bank = serde_json::from_str::<Value>(&bank_res.body).unwrap()["data"]
        .as_i64()
        .unwrap() as i32;

    // 2. Masukkan 5 butir soal (1 untuk tiap jenis)
    let jodoh_payload = serde_json::json!({
        "model": "1",
        "type": "2",
        "jawaban": [
            ["#", "Ibukota RI", "Ibukota Jepang"],
            ["Indonesia", "1", "0"],
            ["Jepang", "0", "1"]
        ]
    });
    let soal_defs = vec![
        serde_json::json!({
            "bank_id": id_bank, "jenis": 1, "nomor_soal": 1,
            "soal": "<p>2 + 2 = ?</p>",
            "opsi_a": "<p>3</p>", "opsi_b": "<p>4</p>", "opsi_c": "<p>5</p>", "opsi_d": "<p>6</p>", "opsi_e": "",
            "jawaban": "B", "tampilkan": 1
        }),
        serde_json::json!({
            "bank_id": id_bank, "jenis": 2, "nomor_soal": 1,
            "soal": "<p>Pilih bilangan prima:</p>",
            "opsi_a": serde_json::json!({"a": "2", "b": "3", "c": "4"}).to_string(),
            "opsi_b": "", "opsi_c": "", "opsi_d": "", "opsi_e": "",
            "jawaban": serde_json::json!(["a", "b"]).to_string(),
            "tampilkan": 1
        }),
        serde_json::json!({
            "bank_id": id_bank, "jenis": 3, "nomor_soal": 1,
            "soal": "<p>Pasangkan negara & ibukota:</p>",
            "opsi_a": "", "opsi_b": "", "opsi_c": "", "opsi_d": "", "opsi_e": "",
            "jawaban": jodoh_payload.to_string(),
            "tampilkan": 1
        }),
        serde_json::json!({
            "bank_id": id_bank, "jenis": 4, "nomor_soal": 1,
            "soal": "<p>Ibu kota provinsi NTT?</p>",
            "opsi_a": "", "opsi_b": "", "opsi_c": "", "opsi_d": "", "opsi_e": "",
            "jawaban": "__SECRET_ISIAN_KUPANG__",
            "tampilkan": 1
        }),
        serde_json::json!({
            "bank_id": id_bank, "jenis": 5, "nomor_soal": 1,
            "soal": "<p>Jelaskan fotosintesis singkat.</p>",
            "opsi_a": "", "opsi_b": "", "opsi_c": "", "opsi_d": "", "opsi_e": "",
            "jawaban": "__SECRET_ESSAY_KLOROFIL__",
            "tampilkan": 1
        }),
    ];
    for sdef in &soal_defs {
        let sr = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/soal",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&sdef.to_string()),
        )
        .await;
        assert_eq!(sr.status, 200, "Create temp soal failed: {}", sr.body);
    }

    // 3. Buat Jadwal aktif hari ini dengan token=true, acak_soal=true, hasil_tampil=true
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let jdw_req = serde_json::json!({
        "id_bank": id_bank,
        "id_jenis": id_jenis,
        "tgl_mulai": today,
        "tgl_selesai": today,
        "durasi_ujian": 60,
        "jam_ke": 1,
        "jarak": 0,
        "acak_soal": true,
        "acak_opsi": true,
        "hasil_tampil": true,
        "token": true,
        "status": true,
        "ulang": false,
        "reset_login": true,
        "pelanggaran": true
    });
    let jdw_res = http_call(
        &addr,
        Method::POST,
        "/api/v1/cbt/jadwal",
        Some(&admin.session_id),
        Some(&admin.csrf_token),
        Some(&jdw_req.to_string()),
    )
    .await;
    assert_eq!(jdw_res.status, 200, "Create temp jadwal failed: {}", jdw_res.body);
    let id_jadwal = serde_json::from_str::<Value>(&jdw_res.body).unwrap()["data"]
        .as_i64()
        .unwrap() as i32;

    // Jalankan skenario E2E lalu pastikan cleanup dieksekusi di akhir
    let e2e_result: Result<(), String> = async {
        // 4. Ambil token live dari endpoint Admin
        let tok_res = http_call(
            &addr,
            Method::GET,
            "/api/v1/cbt/token",
            Some(&admin.session_id),
            None,
            None,
        )
        .await;
        if tok_res.status != 200 {
            return Err(format!("GET token failed: {}", tok_res.body));
        }
        let live_token = serde_json::from_str::<Value>(&tok_res.body).unwrap()["data"]["token"]
            .as_str()
            .unwrap()
            .to_string();

        // 5. Konfirmasi ujian oleh siswa
        let conf = http_call(
            &addr,
            Method::GET,
            &format!("/api/v1/exam/confirm/{id_jadwal}"),
            Some(&siswa.session_id),
            None,
            None,
        )
        .await;
        if conf.status != 200 {
            return Err(format!("confirm failed: {} {}", conf.status, conf.body));
        }
        let cj: Value = serde_json::from_str(&conf.body).unwrap();
        if cj["data"]["boleh_mulai"] != Value::Bool(true) {
            return Err(format!("Siswa harus boleh_mulai: {}", conf.body));
        }
        if cj["data"]["total_soal"].as_u64() != Some(5) {
            return Err(format!("total_soal harus 5: {}", conf.body));
        }

        // 6. HIGH-04: GET question sebelum POST /exam/start wajib ditolak
        let premature = http_call(
            &addr,
            Method::GET,
            &format!("/api/v1/exam/question/{id_jadwal}?nomor=1"),
            Some(&siswa.session_id),
            None,
            None,
        )
        .await;
        if premature.status == 200 {
            return Err("GET question sebelum start tidak boleh 200".into());
        }

        // 7. Token salah wajib ditolak
        let bad_tok = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/start",
            Some(&siswa.session_id),
            Some(&siswa.csrf_token),
            Some(&format!(r#"{{"id_jadwal":{id_jadwal},"token":"WRONG9"}}"#)),
        )
        .await;
        if bad_tok.status != 400 {
            return Err(format!("Token salah harus 400, got {}: {}", bad_tok.status, bad_tok.body));
        }

        // 8. Start ujian dengan token sah
        let started = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/start",
            Some(&siswa.session_id),
            Some(&siswa.csrf_token),
            Some(&format!(r#"{{"id_jadwal":{id_jadwal},"token":"{live_token}"}}"#)),
        )
        .await;
        if started.status != 200 {
            return Err(format!("Start exam failed: {} {}", started.status, started.body));
        }
        if started.body.contains("__SECRET_ISIAN_KUPANG__")
            || started.body.contains("__SECRET_ESSAY_KLOROFIL__")
        {
            return Err("KEBOCORAN KUNCI JAWABAN pada response start exam!".into());
        }

        // 9. Navigasi & Autosave seluruh 5 tipe soal (periksa bebas kunci jawaban pada tiap soal)
        for nomor in 1..=5 {
            let qres = http_call(
                &addr,
                Method::GET,
                &format!("/api/v1/exam/question/{id_jadwal}?nomor={nomor}"),
                Some(&siswa.session_id),
                None,
                None,
            )
            .await;
            if qres.status != 200 {
                return Err(format!("GET question #{nomor} failed: {}", qres.body));
            }
            if qres.body.contains("__SECRET_ISIAN_KUPANG__")
                || qres.body.contains("__SECRET_ESSAY_KLOROFIL__")
            {
                return Err(format!("KEBOCORAN KUNCI JAWABAN pada soal #{nomor}!"));
            }
            let qj: Value = serde_json::from_str(&qres.body)
                .map_err(|e| format!("JSON parse question #{nomor}: {e}"))?;
            let q = &qj["data"]["question"];
            let q_id = q["id_soal"]
                .as_i64()
                .ok_or_else(|| format!("missing id_soal in {}", qres.body))? as i32;
            let q_jenis = q["jenis"]
                .as_i64()
                .ok_or_else(|| format!("missing jenis in {}", qres.body))? as i32;

            let save_body = match q_jenis {
                1 => {
                    // Temukan alias opsi yang teksnya mengandung "4" (walau opsi diacak!)
                    let alias = q["opsi"]
                        .as_array()
                        .ok_or_else(|| format!("missing opsi in {}", qres.body))?
                        .iter()
                        .find(|o| o["html"].as_str().unwrap_or("").contains('4'))
                        .and_then(|o| o["alias"].as_str())
                        .unwrap_or("A")
                        .to_string();
                    serde_json::json!({
                        "id_jadwal": id_jadwal, "id_soal": q_id, "jenis": 1,
                        "pg_alias": alias
                    })
                }
                2 => serde_json::json!({
                    "id_jadwal": id_jadwal, "id_soal": q_id, "jenis": 2,
                    "kompleks_values": ["a", "b"]
                }),
                3 => serde_json::json!({
                    "id_jadwal": id_jadwal, "id_soal": q_id, "jenis": 3,
                    "jodohkan_cells": [[true, false], [false, true]]
                }),
                4 => serde_json::json!({
                    "id_jadwal": id_jadwal, "id_soal": q_id, "jenis": 4,
                    "text_answer": "__SECRET_ISIAN_KUPANG__"
                }),
                _ => serde_json::json!({
                    "id_jadwal": id_jadwal, "id_soal": q_id, "jenis": 5,
                    "text_answer": "Proses tumbuhan membuat makanan dengan cahaya matahari"
                }),
            };

            let sres = http_call(
                &addr,
                Method::POST,
                "/api/v1/exam/save-jawaban",
                Some(&siswa.session_id),
                Some(&siswa.csrf_token),
                Some(&save_body.to_string()),
            )
            .await;
            if sres.status != 200 {
                return Err(format!("save-jawaban jenis {q_jenis} failed: {}", sres.body));
            }
        }

        // 10. Reconnect & verifikasi 5/5 terjawab + timer server aktif
        let recon = http_call(
            &addr,
            Method::GET,
            &format!("/api/v1/exam/question/{id_jadwal}?nomor=1"),
            Some(&siswa.session_id),
            None,
            None,
        )
        .await;
        let rj: Value = serde_json::from_str(&recon.body)
            .map_err(|e| format!("JSON parse reconnect: {e}"))?;
        let terjawab = rj["data"]["question"]["total_terjawab"].as_u64().unwrap_or(0);
        let rem_sec = rj["data"]["question"]["remaining_seconds"].as_i64().unwrap_or(0);
        if terjawab != 5 || rem_sec <= 0 {
            return Err(format!(
                "Reconnect mismatch: terjawab={terjawab}, rem_sec={rem_sec}"
            ));
        }

        // 11. Satu sesi aktif per attempt: sesi kedua (tab/device lain) wajib ditolak
        let hijack = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/save-jawaban",
            Some(&siswa_tab2.session_id),
            Some(&siswa_tab2.csrf_token),
            Some(&format!(
                r#"{{"id_jadwal":{id_jadwal},"id_soal":1,"jenis":1,"pg_alias":"A"}}"#
            )),
        )
        .await;
        if hijack.status == 200 {
            return Err("Sesi kedua pada attempt yang sama tidak boleh 200!".into());
        }

        // 12. Anti-cheat: catat 1 pelanggaran ringan (tidak otomatis menggugurkan siswa)
        let pel = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/pelanggaran",
            Some(&siswa.session_id),
            Some(&siswa.csrf_token),
            Some(&format!(
                r#"{{"id_jadwal":{id_jadwal},"kind":"ringan","detail":"Uji pindah tab E2E"}}"#
            )),
        )
        .await;
        if pel.status != 200 {
            return Err(format!("Log pelanggaran failed: {}", pel.body));
        }

        // 13. Finish ujian & cek skor objektif + tolak double submit
        let fin = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/finish",
            Some(&siswa.session_id),
            Some(&siswa.csrf_token),
            Some(&format!(r#"{{"id_jadwal":{id_jadwal}}}"#)),
        )
        .await;
        if fin.status != 200 {
            return Err(format!("Finish exam failed: {} {}", fin.status, fin.body));
        }
        let fj: Value = serde_json::from_str(&fin.body).unwrap();
        if fj["data"]["pg_benar"].as_i64() != Some(1) {
            return Err(format!("pg_benar harus 1: {}", fin.body));
        }
        let skor = fj["data"]["skor_total"].as_f64().unwrap_or(0.0);
        if skor < 79.0 {
            return Err(format!(
                "Skor 4 tipe objektif benar (4x20=80) harus >= 79, got {skor}: {}",
                fin.body
            ));
        }

        let first_selesai = fj["data"]["selesai_at"].as_str().unwrap_or("").to_string();
        let dup_fin = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/finish",
            Some(&siswa.session_id),
            Some(&siswa.csrf_token),
            Some(&format!(r#"{{"id_jadwal":{id_jadwal}}}"#)),
        )
        .await;
        if dup_fin.status != 200 {
            return Err(format!("Double finish idempotent harus 200, got {}", dup_fin.status));
        }
        let dfj: Value = serde_json::from_str(&dup_fin.body).unwrap();
        if dfj["data"]["selesai_at"].as_str().unwrap_or("") != first_selesai {
            return Err("Double finish tidak boleh mengubah timestamp selesai_at!".into());
        }
        // Setelah selesai, save-jawaban & start ulang WAJIB ditolak 403
        let post_save = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/save-jawaban",
            Some(&siswa.session_id),
            Some(&siswa.csrf_token),
            Some(&format!(
                r#"{{"id_jadwal":{id_jadwal},"id_soal":1,"jenis":1,"pg_alias":"A"}}"#
            )),
        )
        .await;
        if post_save.status != 403 {
            return Err(format!("Save-jawaban setelah finish harus 403, got {}", post_save.status));
        }
        let re_start = http_call(
            &addr,
            Method::POST,
            "/api/v1/exam/start",
            Some(&siswa.session_id),
            Some(&siswa.csrf_token),
            Some(&format!(r#"{{"id_jadwal":{id_jadwal},"token":"{live_token}"}}"#)),
        )
        .await;
        if re_start.status != 403 {
            return Err(format!("Start ulang setelah finish harus 403, got {}", re_start.status));
        }

        // 14. Admin Monitoring Status & Nilai menampilkan hasil ujian siswa
        let st = http_call(
            &addr,
            Method::GET,
            &format!("/api/v1/cbt/status?id_jadwal={id_jadwal}"),
            Some(&admin.session_id),
            None,
            None,
        )
        .await;
        if st.status != 200 || !st.body.contains("0102911807") {
            return Err(format!("Monitoring status gagal memuat siswa: {}", st.body));
        }
        let nl = http_call(
            &addr,
            Method::GET,
            &format!("/api/v1/cbt/nilai?id_jadwal={id_jadwal}"),
            Some(&admin.session_id),
            None,
            None,
        )
        .await;
        if nl.status != 200 || !nl.body.contains("0102911807") {
            return Err(format!("Halaman nilai gagal memuat siswa: {}", nl.body));
        }

        Ok(())
    }
    .await;

    // WAJIB: Bersihkan seluruh baris uji sementara agar DB 100% nol residu!
    let _ = sqlx::query("DELETE FROM ai_grading_jobs WHERE id_jadwal = ?")
        .bind(id_jadwal)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM cbt_jawaban_koreksi_detail WHERE id_jadwal = ?")
        .bind(id_jadwal)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM log_ujian WHERE id_jadwal = ? AND id_siswa = ?")
        .bind(id_jadwal)
        .bind(id_siswa)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM cbt_soal_siswa WHERE id_jadwal = ? AND id_siswa = ?")
        .bind(id_jadwal)
        .bind(id_siswa)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM cbt_durasi_siswa WHERE id_jadwal = ? AND id_siswa = ?")
        .bind(id_jadwal)
        .bind(id_siswa)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM cbt_siswa WHERE id_jadwal = ? AND id_siswa = ?")
        .bind(id_jadwal)
        .bind(id_siswa)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM cbt_jadwal WHERE id_jadwal = ?")
        .bind(id_jadwal)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?")
        .bind(id_bank)
        .execute(&state.db)
        .await;
    let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?")
        .bind(id_bank)
        .execute(&state.db)
        .await;

    destroy_session(&state, &admin.session_id).await;
    destroy_session(&state, &siswa.session_id).await;
    destroy_session(&state, &siswa_tab2.session_id).await;

    if let Err(err) = e2e_result {
        panic!("E2E Student CBT Exam Lifecycle FAILED: {err}");
    }
}

#[tokio::test]
async fn parity_kurmer_tp_rekap_ai_draft_approval_and_override() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;

    let (id_tp, id_smt): (i32, i32) = sqlx::query_as(
        "SELECT (SELECT id_tp FROM master_tp WHERE active = 1 LIMIT 1),
                (SELECT id_smt FROM master_smt WHERE active = 1 LIMIT 1)",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    let (id_mapel,): (i32,) = sqlx::query_as("SELECT id_mapel FROM master_mapel LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let (id_guru,): (i32,) = sqlx::query_as("SELECT id_guru FROM master_guru LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let (id_jenis,): (i32,) = sqlx::query_as("SELECT id_jenis FROM cbt_jenis LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let (id_siswa, id_kelas, level_id): (i32, i32, i32) = sqlx::query_as(
        "SELECT s.id_siswa, ks.id_kelas, mk.level_id
         FROM master_siswa s
         INNER JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         WHERE s.username = '0102911807' LIMIT 1",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_one(&state.db)
    .await
    .unwrap();

    // Bersihkan residu lama jika ada
    let _ = sqlx::query("DELETE FROM kurmer_tujuan_pembelajaran WHERE kode_tp = '__TP_PARITY_01__'")
        .execute(&state.db)
        .await;
    let old_banks: Vec<(i32,)> =
        sqlx::query_as("SELECT id_bank FROM cbt_bank_soal WHERE bank_kode = '__BANK_KURMER_AI__'")
            .fetch_all(&state.db)
            .await
            .unwrap_or_default();
    for (ob,) in old_banks {
        let _ = sqlx::query("DELETE FROM ai_question_drafts WHERE bank_id = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_jadwal WHERE id_bank = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?").bind(ob).execute(&state.db).await;
    }

    let mut id_tp_kurmer = 0i32;
    let mut id_bank = 0i32;
    let mut id_jadwal = 0i32;
    let mut id_cbt_siswa = 0i32;

    let res: Result<(), String> = async {
        // 1. Tambah Master Tujuan Pembelajaran Kurikulum Merdeka
        let tp_req = serde_json::json!({
            "id_mapel": id_mapel,
            "level_kelas": level_id.to_string(),
            "fase": "F",
            "kode_tp": "__TP_PARITY_01__",
            "deskripsi_tp": "Peserta didik mampu menganalisis konsep inti secara objektif.",
            "kktp_min": 75.0,
            "aktif": true
        });
        let r_tp = http_call(
            &addr,
            Method::POST,
            "/api/v1/kurmer/tp",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&tp_req.to_string()),
        )
        .await;
        if r_tp.status != 200 {
            return Err(format!("POST /kurmer/tp failed: {} {}", r_tp.status, r_tp.body));
        }
        id_tp_kurmer = serde_json::from_str::<Value>(&r_tp.body).unwrap()["data"]
            .as_i64()
            .unwrap() as i32;

        // 2. Buat Bank Soal sementara
        let bank_req = serde_json::json!({
            "bank_kode": "__BANK_KURMER_AI__",
            "bank_level": level_id.to_string(),
            "bank_kelas_ids": [id_kelas],
            "bank_mapel_id": id_mapel,
            "bank_guru_id": id_guru,
            "tampil_pg": 0, "bobot_pg": 0,
            "tampil_kompleks": 0, "bobot_kompleks": 0,
            "tampil_jodohkan": 0, "bobot_jodohkan": 0,
            "tampil_isian": 0, "bobot_isian": 0,
            "tampil_esai": 1, "bobot_esai": 100,
            "opsi": 5, "kkm": 75, "soal_agama": "-", "status": 1
        });
        let r_bk = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/bank",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&bank_req.to_string()),
        )
        .await;
        if r_bk.status != 200 {
            return Err(format!("POST /cbt/bank failed: {} {}", r_bk.status, r_bk.body));
        }
        id_bank = serde_json::from_str::<Value>(&r_bk.body).unwrap()["data"]
            .as_i64()
            .unwrap() as i32;

        // 3. Simulasikan hasil AI masuk staging `ai_question_drafts` (pending_review)
        let draft_res = sqlx::query(
            "INSERT INTO ai_question_drafts
             (batch_uid, bank_id, id_tp_kurmer, created_by_user, jenis, level_kognitif, soal_html,
              opsi_a, opsi_b, opsi_c, opsi_d, opsi_e, jawaban_json, rubrik_penilaian,
              penjelasan_kunci, saran_skor_maks, ai_provider, ai_model, status)
             VALUES ('batch-parity', ?, ?, 1, 5, 'HOTS_C4', '<p>Jelaskan dampak deforestasi!</p>',
              '', '', '', '', '', '<p>Mengurangi serapan CO2 dan merusak habitat.</p>',
              'Skor 100 bila sebut dampak iklim dan keanekaragaman hayati.',
              'Pembahasan esai HOTS.', 100.0, 'gemini', 'gemini-2.5-flash', 'pending_review')",
        )
        .bind(id_bank)
        .bind(id_tp_kurmer)
        .execute(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        let id_draft = draft_res.last_insert_id() as i64;

        // WAJIB: Sebelum disetujui guru, cbt_soal HARUS tetap kosong!
        let pre_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_soal WHERE bank_id = ?")
            .bind(id_bank)
            .fetch_one(&state.db)
            .await
            .map_err(|e| e.to_string())?;
        if pre_cnt.0 != 0 {
            return Err("Draft AI tidak boleh masuk cbt_soal sebelum persetujuan guru!".into());
        }

        // 4. Guru mengedit draft sebelum menyetujui
        let upd_req = serde_json::json!({
            "id_tp_kurmer": id_tp_kurmer,
            "level_kognitif": "HOTS_C5",
            "soal_html": "<p>Evaluasi dampak deforestasi terhadap ekosistem!</p>",
            "opsi_a": "", "opsi_b": "", "opsi_c": "", "opsi_d": "", "opsi_e": "",
            "jawaban_json": "<p>Menurunkan biodiversitas dan meningkatkan emisi karbon.</p>",
            "rubrik_penilaian": "Skor 100 jika analisis lengkap.",
            "penjelasan_kunci": "Disunting guru.",
            "saran_skor_maks": 100.0
        });
        let r_upd = http_call(
            &addr,
            Method::PUT,
            &format!("/api/v1/ai/drafts/{id_draft}"),
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&upd_req.to_string()),
        )
        .await;
        if r_upd.status != 200 {
            return Err(format!("PUT /ai/drafts failed: {} {}", r_upd.status, r_upd.body));
        }

        // 5. Guru menekan tombol Setujui & Simpan ke Bank Soal
        let r_app = http_call(
            &addr,
            Method::POST,
            &format!("/api/v1/ai/drafts/{id_draft}/approve"),
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            None,
        )
        .await;
        if r_app.status != 200 {
            return Err(format!("POST /ai/drafts/approve failed: {} {}", r_app.status, r_app.body));
        }
        let app_json: Value = serde_json::from_str(&r_app.body).unwrap();
        let created_soal_id = app_json["data"]["created_soal_ids"][0]
            .as_i64()
            .ok_or("created_soal_ids kosong")? as i32;

        // Pastikan metadata Kurmer tersimpan dengan sumber_soal = 'ai_approved'
        let (src, meta_tp): (String, Option<i32>) = sqlx::query_as(
            "SELECT sumber_soal, id_tp_kurmer FROM cbt_soal_kurmer_meta WHERE id_soal = ?",
        )
        .bind(created_soal_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        if src != "ai_approved" || meta_tp != Some(id_tp_kurmer) {
            return Err(format!("Meta soal tidak cocok: src={src}, tp={meta_tp:?}"));
        }

        // 6. Simulasikan attempt selesai + Teacher Manual Override + Rekap TP + Export e-Rapor XLSX
        let jdw_res = sqlx::query(
            "INSERT INTO cbt_jadwal
             (id_tp, id_smt, id_bank, id_jenis, tgl_mulai, tgl_selesai, durasi_ujian, pelanggaran,
              acak_soal, acak_opsi, hasil_tampil, token, status, ulang, reset_login, rekap, jam_ke, jarak)
             VALUES (?, ?, ?, ?, '2026-01-01', '2026-12-31', 60, 0, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0)",
        )
        .bind(id_tp.to_string())
        .bind(id_smt.to_string())
        .bind(id_bank)
        .bind(id_jenis)
        .execute(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        id_jadwal = jdw_res.last_insert_id() as i32;

        let jwb_json = serde_json::json!([{
            "id_soal": created_soal_id.to_string(),
            "jenis": "5",
            "jawaban_benar": "Menurunkan biodiversitas",
            "jawaban_siswa": "Deforestasi memicu hilangnya habitat satwa dan pemanasan global."
        }])
        .to_string();
        let cs_res = sqlx::query(
            "INSERT INTO cbt_siswa
             (id_siswa, id_jadwal, id_bank, jawaban, nilai, nilai_input, status, mulai, selesai, lama_ujian, reset_waktu, reset_izin)
             VALUES (?, ?, ?, ?, '[]', '{}', 2, '2026-12-15 08:00:00', '2026-12-15 08:30:00', '00:30:00', 0, 0)",
        )
        .bind(id_siswa)
        .bind(id_jadwal)
        .bind(id_bank)
        .bind(&jwb_json)
        .execute(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        id_cbt_siswa = cs_res.last_insert_id() as i32;

        // Teacher Manual Override -> skor 85.0
        let ov_req = serde_json::json!({
            "id_cbt_siswa": id_cbt_siswa,
            "id_soal": created_soal_id,
            "skor_final": 85.0,
            "teacher_feedback": "Analisis sangat baik dan runtut."
        });
        let r_ov = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/nilai/koreksi/item-override",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&ov_req.to_string()),
        )
        .await;
        if r_ov.status != 200 {
            return Err(format!("POST item-override failed: {} {}", r_ov.status, r_ov.body));
        }

        // Verifikasi Rekap Nilai per TP
        let r_rekap = http_call(
            &addr,
            Method::GET,
            &format!("/api/v1/cbt/rekap-tp?id_jadwal={id_jadwal}"),
            Some(&admin.session_id),
            None,
            None,
        )
        .await;
        if r_rekap.status != 200 || !r_rekap.body.contains("__TP_PARITY_01__") {
            return Err(format!("GET /cbt/rekap-tp invalid: {} {}", r_rekap.status, r_rekap.body));
        }
        let rk_val: Value = serde_json::from_str(&r_rekap.body).unwrap();
        let pct = rk_val["data"]["rows"][0]["tp_scores"][0]["persentase"]
            .as_f64()
            .unwrap_or(0.0);
        if (pct - 85.0).abs() > 0.1 {
            return Err(format!("Persentase capaian TP seharusnya 85%, dapat {pct}"));
        }

        // Verifikasi Export Excel e-Rapor (.xlsx)
        let r_xlsx = http_call(
            &addr,
            Method::GET,
            &format!("/api/v1/cbt/rekap-tp/export-xlsx?id_jadwal={id_jadwal}"),
            Some(&admin.session_id),
            None,
            None,
        )
        .await;
        if r_xlsx.status != 200 || !r_xlsx.body.starts_with("PK") {
            return Err(format!("Export XLSX Rekap TP gagal: HTTP {}", r_xlsx.status));
        }

        Ok(())
    }
    .await;

    // Bersihkan seluruh data uji (0 residu!)
    if id_cbt_siswa > 0 {
        let _ = sqlx::query("DELETE FROM ai_grading_jobs WHERE id_cbt_siswa = ?").bind(id_cbt_siswa).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_jawaban_koreksi_detail WHERE id_cbt_siswa = ?").bind(id_cbt_siswa).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_siswa WHERE id_cbt_siswa = ?").bind(id_cbt_siswa).execute(&state.db).await;
    }
    if id_jadwal > 0 {
        let _ = sqlx::query("DELETE FROM cbt_jadwal WHERE id_jadwal = ?").bind(id_jadwal).execute(&state.db).await;
    }
    if id_bank > 0 {
        let _ = sqlx::query("DELETE FROM ai_question_drafts WHERE bank_id = ?").bind(id_bank).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_soal_kurmer_meta WHERE id_soal IN (SELECT id_soal FROM cbt_soal WHERE bank_id = ?)").bind(id_bank).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?").bind(id_bank).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?").bind(id_bank).execute(&state.db).await;
    }
    if id_tp_kurmer > 0 {
        let _ = sqlx::query("DELETE FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ?").bind(id_tp_kurmer).execute(&state.db).await;
    }
    destroy_session(&state, &admin.session_id).await;

    if let Err(err) = res {
        panic!("parity_kurmer_tp_rekap_ai_draft_approval_and_override FAILED: {err}");
    }
}

#[tokio::test]
async fn parity_sync_engine_idempotent_zero_duplicates() {
    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let test_url = "https://sync-test.smanben.sch.id";
    let test_host = "sync-test.smanben.sch.id";

    // Bersihkan residu sebelumnya bila ada
    let _ = sqlx::query("DELETE FROM sync_external_map WHERE source_host = ?").bind(test_host).execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM sync_job_logs WHERE source_url = ?").bind(test_url).execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id IN (SELECT id_bank FROM cbt_bank_soal WHERE bank_kode = '__SYNC_BANK_IDEMP__')").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE bank_kode = '__SYNC_BANK_IDEMP__'").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM master_mapel WHERE kode = '__SMPL__'").execute(&state.db).await;

    let snapshot = serde_json::json!({
        "schema_version": "1.0",
        "exported_at": "2026-12-15 09:00:00",
        "source_school": "SMAN Benlutu Pusat",
        "mapel": [{
            "id_mapel": 9991,
            "kode": "__SMPL__",
            "nama_mapel": "Mapel Uji Sinkronisasi",
            "kelompok": "A",
            "status": 1
        }],
        "bank_soal": [{
            "id_bank": 9992,
            "bank_jenis_id": 1,
            "bank_kode": "__SYNC_BANK_IDEMP__",
            "bank_nama": "Bank Uji Sinkronisasi",
            "bank_level": "12",
            "bank_kelas_ids": [],
            "bank_mapel_id": 9991,
            "bank_jurusan_id": 0,
            "bank_guru_id": null,
            "id_tp": 0,
            "id_smt": 0,
            "opsi": 5,
            "kkm": 75,
            "tampil_pg": 1, "bobot_pg": 100,
            "status": 1,
            "soal_agama": "-"
        }],
        "soal": [{
            "id_soal": 9993,
            "bank_id": 9992,
            "mapel_id": 9991,
            "jenis": 1,
            "nomor_soal": 1,
            "soal": "<p>Soal uji sinkronisasi idempoten?</p>",
            "opsi_a": "<p>Ya</p>",
            "opsi_b": "<p>Tidak</p>",
            "opsi_c": "<p>Mungkin</p>",
            "opsi_d": "<p>N/A</p>",
            "opsi_e": "<p>Lainnya</p>",
            "jawaban": "A",
            "tampilkan": 1
        }]
    });

    let sync_body = serde_json::json!({
        "source_url": test_url,
        "mode": "json_snapshot",
        "entities": ["mapel", "bank_soal", "soal"],
        "sync_media": false,
        "raw_snapshot_json": snapshot.to_string()
    })
    .to_string();

    let res: Result<(), String> = async {
        // 1. Endpoint Export Snapshot Lokal sebagai Admin -> 200
        let exp = http_call(&addr, Method::GET, "/api/v1/sync/export", Some(&admin.session_id), None, None).await;
        if exp.status != 200 || !exp.body.contains("schema_version") {
            return Err(format!("GET /sync/export failed: {}", exp.status));
        }

        // 2. Preview (Dry-Run) -> estimasi 3 tambah, tapi DB lokal tetap 0!
        let prev = http_call(
            &addr,
            Method::POST,
            "/api/v1/sync/preview",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&sync_body),
        )
        .await;
        if prev.status != 200 {
            return Err(format!("POST /sync/preview failed: {} {}", prev.status, prev.body));
        }
        let prev_j: Value = serde_json::from_str(&prev.body).unwrap();
        if prev_j["data"]["is_dry_run"] != true || prev_j["data"]["total_inserted"].as_u64() != Some(3) {
            return Err(format!("Dry-Run stats tidak sesuai: {}", prev.body));
        }
        let pre_bank_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_bank_soal WHERE bank_kode = '__SYNC_BANK_IDEMP__'")
            .fetch_one(&state.db)
            .await
            .map_err(|e| e.to_string())?;
        if pre_bank_cnt.0 != 0 {
            return Err("Dry-Run tidak boleh menulis ke tabel cbt_bank_soal!".into());
        }

        // 3. Pull #1 (Commit) -> tambah 3 entitas secara topologis
        let pull1 = http_call(
            &addr,
            Method::POST,
            "/api/v1/sync/pull",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&sync_body),
        )
        .await;
        if pull1.status != 200 {
            return Err(format!("POST /sync/pull #1 failed: {} {}", pull1.status, pull1.body));
        }
        let p1_j: Value = serde_json::from_str(&pull1.body).unwrap();
        if p1_j["data"]["total_inserted"].as_u64() != Some(3) || p1_j["data"]["total_conflicts"].as_u64() != Some(0) {
            return Err(format!("Pull #1 stats tidak sesuai: {}", pull1.body));
        }

        // 4. Pull #2 (Ulangi persis sama) -> WAJIB 0 tambah, 0 update, 3 skip (ANTI-DOBEL!)
        let pull2 = http_call(
            &addr,
            Method::POST,
            "/api/v1/sync/pull",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&sync_body),
        )
        .await;
        if pull2.status != 200 {
            return Err(format!("POST /sync/pull #2 failed: {} {}", pull2.status, pull2.body));
        }
        let p2_j: Value = serde_json::from_str(&pull2.body).unwrap();
        if p2_j["data"]["total_inserted"].as_u64() != Some(0)
            || p2_j["data"]["total_updated"].as_u64() != Some(0)
            || p2_j["data"]["total_skipped"].as_u64() != Some(3)
        {
            return Err(format!("Pull #2 harus 100% idempoten (0 tambah, 3 skip), dapat: {}", pull2.body));
        }

        // Pastikan benar-benar hanya ada 1 baris bank soal & 1 baris mapel di DB
        let bank_cnt: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_bank_soal WHERE bank_kode = '__SYNC_BANK_IDEMP__'")
            .fetch_one(&state.db)
            .await
            .map_err(|e| e.to_string())?;
        if bank_cnt.0 != 1 {
            return Err(format!("Terdeteksi duplikasi bank soal! count={}", bank_cnt.0));
        }

        Ok(())
    }
    .await;

    // Bersihkan seluruh residu uji sinkronisasi
    let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id IN (SELECT id_bank FROM cbt_bank_soal WHERE bank_kode = '__SYNC_BANK_IDEMP__')").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE bank_kode = '__SYNC_BANK_IDEMP__'").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM master_mapel WHERE kode = '__SMPL__'").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM sync_external_map WHERE source_host = ?").bind(test_host).execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM sync_job_logs WHERE source_url = ?").bind(test_url).execute(&state.db).await;
    destroy_session(&state, &admin.session_id).await;

    if let Err(err) = res {
        panic!("parity_sync_engine_idempotent_zero_duplicates FAILED: {err}");
    }
}

#[tokio::test]
async fn parity_ai_live_http_generator_and_async_grading_worker() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::time::{sleep, Duration};

    // 1. Jalankan mock server Gemini API v1beta sungguhan di TCP lokal (menguji HTTP, header, JSON Schema, & worker async!)
    let gen_calls = Arc::new(AtomicUsize::new(0));
    let grade_calls = Arc::new(AtomicUsize::new(0));
    let gc_srv = gen_calls.clone();
    let gr_srv = grade_calls.clone();

    let mock_router = axum::Router::new().route(
        "/v1beta/models/{model_action}",
        axum::routing::post(
            move |headers: axum::http::HeaderMap, axum::Json(body): axum::Json<Value>| {
                let gc = gc_srv.clone();
                let gr = gr_srv.clone();
                async move {
                    let api_key = headers
                        .get("x-goog-api-key")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    assert_eq!(api_key, "test-gemini-secret-key", "Gemini header x-goog-api-key wajib terkirim");
                    assert_eq!(
                        body.pointer("/generationConfig/responseMimeType")
                            .and_then(|v| v.as_str()),
                        Some("application/json"),
                        "Gemini Structured Outputs wajib responseMimeType=application/json"
                    );
                    assert!(
                        body.pointer("/generationConfig/responseSchema").is_some(),
                        "Gemini Structured Outputs wajib menyertakan responseSchema"
                    );

                    let prompt_txt = body
                        .pointer("/contents/0/parts/0/text")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");

                    let inner_json = if prompt_txt.contains("Komposisi Soal yang Diminta") {
                        gc.fetch_add(1, Ordering::SeqCst);
                        serde_json::json!({
                            "items": [
                                {
                                    "tipe": "pg",
                                    "level_kognitif": "MOTS_C3",
                                    "pertanyaan": "Jika gaya <i>F</i> = 30 N bekerja pada massa <i>m</i> = 6 kg, percepatan <i>a</i> = <i>F</i>/<i>m</i> adalah ...",
                                    "opsi": ["2 m/s<sup>2</sup>", "5 m/s<sup>2</sup>", "6 m/s<sup>2</sup>", "15 m/s<sup>2</sup>", "180 m/s<sup>2</sup>"],
                                    "kunci_pg": "B",
                                    "penjelasan_kunci": "a = 30 / 6 = 5 m/s².",
                                    "saran_skor_maks": 10.0
                                },
                                {
                                    "tipe": "pg_kompleks",
                                    "level_kognitif": "HOTS_C4",
                                    "pertanyaan": "Pilih pernyataan benar tentang usaha dan energi:",
                                    "opsi": ["<i>W</i> = <i>F</i> · <i>s</i>", "<i>E</i><sub>k</sub> = ½ <i>m</i><i>v</i><sup>2</sup>", "Satuan usaha adalah Newton", "Daya <i>P</i> = <i>W</i> / <i>t</i>"],
                                    "kunci_kompleks": ["a", "b", "d"],
                                    "penjelasan_kunci": "Satuan usaha adalah Joule, bukan Newton.",
                                    "saran_skor_maks": 15.0
                                },
                                {
                                    "tipe": "benar_salah",
                                    "level_kognitif": "MOTS_C3",
                                    "pertanyaan": "Tentukan Benar atau Salah pernyataan berikut:",
                                    "pernyataan_bs": [
                                        {"teks": "Percepatan berbanding lurus dengan gaya total", "benar": true},
                                        {"teks": "Massa benda berubah saat di Bulan", "benar": false}
                                    ],
                                    "penjelasan_kunci": "Massa tetap di mana pun, yang berubah adalah berat.",
                                    "saran_skor_maks": 15.0
                                },
                                {
                                    "tipe": "esai",
                                    "level_kognitif": "HOTS_C5",
                                    "pertanyaan": "Sebuah benda <i>m</i> = 2 kg jatuh bebas dari ketinggian 20 m (<i>g</i> = 10 m/s<sup>2</sup>). Hitung kecepatan benda saat menyentuh tanah!",
                                    "kunci_esai": "v = √(2gh) = √(2 × 10 × 20) = √400 = 20 m/s.",
                                    "rubrik_penilaian": "Skor 20: (1) Rumus kekekalan energi/GLBB v = √(2gh) (8 poin); (2) Substitusi 2×10×20 = 400 (6 poin); (3) Hasil akhir 20 m/s (6 poin).",
                                    "penjelasan_kunci": "Gunakan hukum kekekalan energi mekanik.",
                                    "saran_skor_maks": 20.0
                                }
                            ]
                        })
                    } else {
                        gr.fetch_add(1, Ordering::SeqCst);
                        if prompt_txt.contains("AMBIGU_RINGKAS") {
                            serde_json::json!({
                                "skor_diperoleh": 12.0,
                                "alasan_penilaian": "Menulis hasil 20 m/s tanpa menuliskan rumus penurunan secara lengkap; perlu ditinjau guru.",
                                "confidence": 0.60
                            })
                        } else {
                            serde_json::json!({
                                "skor_diperoleh": 16.5,
                                "alasan_penilaian": "Rumus v = √(2gh) dan substitusi tepat, terdapat kekeliruan kecil pada penulisan satuan akhir.",
                                "confidence": 0.89
                            })
                        }
                    };

                    axum::Json(serde_json::json!({
                        "candidates": [{
                            "content": {
                                "parts": [{ "text": inner_json.to_string() }]
                            }
                        }]
                    }))
                }
            },
        ),
    );

    let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(mock_listener, mock_router).await;
    });

    // 2. Boot CBT server uji dengan AI_PROVIDER=gemini menunjuk ke mock server lokal + jalankan grading worker sungguhan!
    let mut cfg = AppConfig::from_env();
    cfg.ai_provider = "gemini".into();
    cfg.ai_api_base_url = format!("http://{mock_addr}/v1beta");
    cfg.ai_api_key = "test-gemini-secret-key".into();
    cfg.ai_model_generator = "gemini-2.5-flash".into();
    cfg.ai_model_grader = "gemini-2.5-flash".into();
    cfg.ai_confidence_review_threshold = 0.75;

    let pool = db::init_pool(&cfg).await.unwrap();
    let state = Arc::new(AppState::new(cfg, pool, None));
    crate::ai::grading_worker::spawn_grading_worker(state.clone());

    let app = routes::build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;

    let (id_tp, id_smt): (i32, i32) = sqlx::query_as(
        "SELECT (SELECT id_tp FROM master_tp WHERE active = 1 LIMIT 1),
                (SELECT id_smt FROM master_smt WHERE active = 1 LIMIT 1)",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();
    let (id_mapel,): (i32,) = sqlx::query_as("SELECT id_mapel FROM master_mapel LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let (id_guru,): (i32,) = sqlx::query_as("SELECT id_guru FROM master_guru LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let (id_jenis,): (i32,) = sqlx::query_as("SELECT id_jenis FROM cbt_jenis LIMIT 1")
        .fetch_one(&state.db)
        .await
        .unwrap();
    let siswa_ids: Vec<(i32, i32, i32)> = sqlx::query_as(
        "SELECT s.id_siswa, ks.id_kelas, mk.level_id
         FROM master_siswa s
         INNER JOIN kelas_siswa ks ON ks.id_siswa = s.id_siswa AND ks.id_tp = ? AND ks.id_smt = ?
         INNER JOIN master_kelas mk ON mk.id_kelas = ks.id_kelas
         LIMIT 3",
    )
    .bind(id_tp)
    .bind(id_smt)
    .fetch_all(&state.db)
    .await
    .unwrap();
    assert!(siswa_ids.len() >= 3);
    let (s_a, id_kelas, level_id) = siswa_ids[0];
    let s_b = siswa_ids[1].0;
    let s_c = siswa_ids[2].0;

    // Bersihkan residu lama bila ada
    let old_banks: Vec<(i32,)> =
        sqlx::query_as("SELECT id_bank FROM cbt_bank_soal WHERE bank_kode = '__AI_LIVE_HTTP_TEST__'")
            .fetch_all(&state.db)
            .await
            .unwrap_or_default();
    for (ob,) in old_banks {
        let _ = sqlx::query("DELETE FROM ai_grading_jobs WHERE id_jadwal IN (SELECT id_jadwal FROM cbt_jadwal WHERE id_bank = ?)").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_jawaban_koreksi_detail WHERE id_jadwal IN (SELECT id_jadwal FROM cbt_jadwal WHERE id_bank = ?)").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_siswa WHERE id_bank = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_jadwal WHERE id_bank = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM ai_question_drafts WHERE bank_id = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_soal_kurmer_meta WHERE id_soal IN (SELECT id_soal FROM cbt_soal WHERE bank_id = ?)").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?").bind(ob).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?").bind(ob).execute(&state.db).await;
    }

    let mut id_bank = 0i32;
    let mut id_jadwal = 0i32;
    let mut cs_ids: Vec<i32> = Vec::new();

    let res: Result<(), String> = async {
        // A. Buat Bank Soal sementara
        let bank_req = serde_json::json!({
            "bank_kode": "__AI_LIVE_HTTP_TEST__",
            "bank_level": level_id.to_string(),
            "bank_kelas_ids": [id_kelas],
            "bank_mapel_id": id_mapel,
            "bank_guru_id": id_guru,
            "tampil_pg": 1, "bobot_pg": 10,
            "tampil_kompleks": 1, "bobot_kompleks": 15,
            "tampil_jodohkan": 1, "bobot_jodohkan": 15,
            "tampil_isian": 0, "bobot_isian": 0,
            "tampil_esai": 1, "bobot_esai": 20,
            "opsi": 5, "kkm": 75, "soal_agama": "-", "status": 1
        });
        let r_bk = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/bank",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&bank_req.to_string()),
        )
        .await;
        if r_bk.status != 200 {
            return Err(format!("Create bank failed: {}", r_bk.body));
        }
        id_bank = serde_json::from_str::<Value>(&r_bk.body).unwrap()["data"].as_i64().unwrap() as i32;

        // B. UJI PEMBUATAN SOAL MENGGUNAKAN AI (`POST /api/v1/ai/bank/{id}/generate`)
        let gen_req = serde_json::json!({
            "id_tp_kurmer": null,
            "materi_stimulus": "Hukum II Newton F = m*a, usaha W = F*s, energi kinetik Ek = 1/2 mv^2, dan gerak jatuh bebas.",
            "level_kognitif": "HOTS_C4",
            "jml_pg": 1,
            "jml_kompleks": 1,
            "jml_jodohkan": 0,
            "jml_benar_salah": 1,
            "jml_isian": 0,
            "jml_esai": 1
        });
        let r_gen = http_call(
            &addr,
            Method::POST,
            &format!("/api/v1/ai/bank/{id_bank}/generate"),
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&gen_req.to_string()),
        )
        .await;
        if r_gen.status != 200 {
            return Err(format!("POST /ai/bank/generate failed: {} {}", r_gen.status, r_gen.body));
        }
        let gen_val: Value = serde_json::from_str(&r_gen.body).unwrap();
        let drafts_arr = gen_val["data"].as_array().ok_or("drafts bukan array")?;
        if drafts_arr.len() != 4 || gen_calls.load(Ordering::SeqCst) != 1 {
            return Err(format!("Harus menghasilkan 4 draft lewat 1 panggilan Gemini API, dapat {}", drafts_arr.len()));
        }

        // Pastikan HTML <sup>/<i> tidak ter-escape mentah & belum masuk ke cbt_soal!
        let pg_soal_html = drafts_arr[0]["soal_html"].as_str().unwrap_or("");
        if pg_soal_html.contains("&lt;i&gt;") {
            return Err(format!("Tag HTML rumus ter-escape: {pg_soal_html}"));
        }
        let pre_soal: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM cbt_soal WHERE bank_id = ?")
            .bind(id_bank)
            .fetch_one(&state.db)
            .await
            .map_err(|e| e.to_string())?;
        if pre_soal.0 != 0 {
            return Err("Draft AI masuk ke cbt_soal sebelum disetujui guru!".into());
        }

        // C. Guru menyetujui seluruh draft (Approve All) -> masuk ke cbt_soal + cbt_soal_kurmer_meta!
        let r_all = http_call(
            &addr,
            Method::POST,
            &format!("/api/v1/ai/bank/{id_bank}/drafts/approve-all"),
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            None,
        )
        .await;
        if r_all.status != 200 {
            return Err(format!("Approve All failed: {} {}", r_all.status, r_all.body));
        }
        let app_val: Value = serde_json::from_str(&r_all.body).unwrap();
        if app_val["data"]["approved_count"].as_u64() != Some(4) {
            return Err(format!("approved_count harus 4, dapat {}", r_all.body));
        }

        let (esai_soal_id,): (i32,) =
            sqlx::query_as("SELECT id_soal FROM cbt_soal WHERE bank_id = ? AND jenis = 5 LIMIT 1")
                .bind(id_bank)
                .fetch_one(&state.db)
                .await
                .map_err(|e| e.to_string())?;

        // D. UJI PEMERIKSAAN SOAL ESAI & URAIAN MENGGUNAKAN AI WORKER ASINKRON
        let jdw_res = sqlx::query(
            "INSERT INTO cbt_jadwal
             (id_tp, id_smt, id_bank, id_jenis, tgl_mulai, tgl_selesai, durasi_ujian, pelanggaran,
              acak_soal, acak_opsi, hasil_tampil, token, status, ulang, reset_login, rekap, jam_ke, jarak)
             VALUES (?, ?, ?, ?, '2026-01-01', '2026-12-31', 60, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0)",
        )
        .bind(id_tp.to_string())
        .bind(id_smt.to_string())
        .bind(id_bank)
        .bind(id_jenis)
        .execute(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        id_jadwal = jdw_res.last_insert_id() as i32;

        // Buat 3 pengerjaan siswa: A (jawaban lengkap -> 16.5, conf 0.89), B (ambigu -> 12.0, conf 0.60, Perlu Tinjau Guru), C (kosong -> 0.0 tanpa call LLM!)
        let answers = [
            (s_a, "v = sqrt(2*g*h) = sqrt(2*10*20) = sqrt(400) = 20"),
            (s_b, "AMBIGU_RINGKAS: langsung 20 m/s"),
            (s_c, "   "),
        ];
        for (sid, ans_txt) in answers {
            let jwb_json = serde_json::json!([{
                "id_soal": esai_soal_id.to_string(),
                "jenis": "5",
                "jawaban_benar": "v = 20 m/s",
                "jawaban_siswa": ans_txt
            }])
            .to_string();
            let cs_res = sqlx::query(
                "INSERT INTO cbt_siswa
                 (id_siswa, id_jadwal, id_bank, jawaban, nilai, nilai_input, status, mulai, selesai, lama_ujian, reset_waktu, reset_izin)
                 VALUES (?, ?, ?, ?, '[]', '{\"dikoreksi\":\"0\",\"pg_benar\":0,\"pg_nilai\":0,\"kompleks_nilai\":\"0\",\"jodohkan_nilai\":\"0\",\"isian_nilai\":\"0\",\"essai_nilai\":\"0\",\"skor_total\":0}', 2, '2026-12-15 08:00:00', '2026-12-15 08:20:00', '00:20:00', 0, 0)",
            )
            .bind(sid)
            .bind(id_jadwal)
            .bind(id_bank)
            .bind(&jwb_json)
            .execute(&state.db)
            .await
            .map_err(|e| e.to_string())?;
            let pk = cs_res.last_insert_id() as i32;
            cs_ids.push(pk);

            // Jadwalkan koreksi esai via endpoint resmi
            let r_trg = http_call(
                &addr,
                Method::POST,
                &format!("/api/v1/cbt/nilai/koreksi/{pk}/ai-regrade"),
                Some(&admin.session_id),
                Some(&admin.csrf_token),
                Some(r#"{"id_soal":null}"#),
            )
            .await;
            if r_trg.status != 200 {
                return Err(format!("POST ai-regrade failed: {} {}", r_trg.status, r_trg.body));
            }
        }

        // Tunggu worker asinkron menyelesaikan ketiga job (maks 5 detik)
        let mut all_done = false;
        for _ in 0..50 {
            let pending: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM ai_grading_jobs WHERE id_jadwal = ? AND status IN ('queued','running')",
            )
            .bind(id_jadwal)
            .fetch_one(&state.db)
            .await
            .map_err(|e| e.to_string())?;
            if pending.0 == 0 {
                all_done = true;
                break;
            }
            sleep(Duration::from_millis(100)).await;
        }
        if !all_done {
            return Err("AI grading worker tidak menyelesaikan job dalam 5 detik!".into());
        }

        // Hanya 2 panggilan LLM (Siswa A & B); Siswa C yang kosong wajib 0 biaya LLM!
        if grade_calls.load(Ordering::SeqCst) != 2 {
            return Err(format!(
                "Seharusnya tepat 2 panggilan LLM (siswa kosong skip LLM), dapat {}",
                grade_calls.load(Ordering::SeqCst)
            ));
        }

        // Verifikasi hasil Siswa A: skor 16.50, is_ai_graded=1, needs_teacher_review=0, dan nilai_input terakumulasi!
        let det_a = sqlx::query(
            "SELECT CAST(skor_final AS DOUBLE) AS sf, CAST(ai_confidence AS DOUBLE) AS cf,
                    is_ai_graded, needs_teacher_review, COALESCE(ai_feedback,'') AS fb
             FROM cbt_jawaban_koreksi_detail WHERE id_cbt_siswa = ? AND id_soal = ?",
        )
        .bind(cs_ids[0])
        .bind(esai_soal_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        if (db::get_f64(&det_a, "sf") - 16.5).abs() > 0.01
            || db::get_i32(&det_a, "is_ai_graded") != 1
            || db::get_i32(&det_a, "needs_teacher_review") != 0
        {
            return Err("Hasil AI grading Siswa A tidak sesuai!".into());
        }

        // Verifikasi hasil Siswa B: skor 12.00, confidence 0.60 -> needs_teacher_review = 1!
        let det_b = sqlx::query(
            "SELECT CAST(skor_final AS DOUBLE) AS sf, needs_teacher_review
             FROM cbt_jawaban_koreksi_detail WHERE id_cbt_siswa = ? AND id_soal = ?",
        )
        .bind(cs_ids[1])
        .bind(esai_soal_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        if (db::get_f64(&det_b, "sf") - 12.0).abs() > 0.01 || db::get_i32(&det_b, "needs_teacher_review") != 1 {
            return Err("Siswa B ber-confidence 0.60 wajib ditandai needs_teacher_review=1!".into());
        }

        // Verifikasi hasil Siswa C (jawaban kosong): skor 0.00, is_ai_graded=1, tanpa LLM call
        let det_c = sqlx::query(
            "SELECT CAST(skor_final AS DOUBLE) AS sf, COALESCE(ai_feedback,'') AS fb
             FROM cbt_jawaban_koreksi_detail WHERE id_cbt_siswa = ? AND id_soal = ?",
        )
        .bind(cs_ids[2])
        .bind(esai_soal_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        if db::get_f64(&det_c, "sf").abs() > 0.01 || !db::get_str(&det_c, "fb").contains("tidak mengisi") {
            return Err("Siswa C kosong seharusnya mendapat skor 0 dengan pesan tidak mengisi!".into());
        }

        // E. Teacher Override Lock pada Siswa B -> 18.00, lalu jalankan re-grade umum -> TIDAK boleh ditimpa AI!
        let ov = serde_json::json!({
            "id_cbt_siswa": cs_ids[1],
            "id_soal": esai_soal_id,
            "skor_final": 18.0,
            "teacher_feedback": "Metode ringkas benar, diberi 18."
        });
        let r_ov = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/nilai/koreksi/item-override",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&ov.to_string()),
        )
        .await;
        if r_ov.status != 200 {
            return Err(format!("Teacher override gagal: {}", r_ov.body));
        }

        // Jalankan job umum (id_soal=null) pada Siswa B -> worker wajib melewati butir yang dikunci guru!
        let _ = crate::db::kurmer_repo::enqueue_ai_grading_job(&state.db, cs_ids[1], id_jadwal, None)
            .await
            .map_err(|e| e.to_string())?;
        state.ai_grading_notify.notify_one();
        for _ in 0..30 {
            let pending: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM ai_grading_jobs WHERE id_cbt_siswa = ? AND status IN ('queued','running')",
            )
            .bind(cs_ids[1])
            .fetch_one(&state.db)
            .await
            .map_err(|e| e.to_string())?;
            if pending.0 == 0 {
                break;
            }
            sleep(Duration::from_millis(100)).await;
        }
        let (locked_score,): (f64,) = sqlx::query_as(
            "SELECT CAST(skor_final AS DOUBLE) FROM cbt_jawaban_koreksi_detail WHERE id_cbt_siswa = ? AND id_soal = ?",
        )
        .bind(cs_ids[1])
        .bind(esai_soal_id)
        .fetch_one(&state.db)
        .await
        .map_err(|e| e.to_string())?;
        if (locked_score - 18.0).abs() > 0.01 {
            return Err(format!("Kunci Teacher Override ditimpa AI! skor={locked_score}"));
        }

        Ok(())
    }
    .await;

    // Bersihkan seluruh residu uji (0 residu!)
    if id_jadwal > 0 {
        let _ = sqlx::query("DELETE FROM ai_grading_jobs WHERE id_jadwal = ?").bind(id_jadwal).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_jawaban_koreksi_detail WHERE id_jadwal = ?").bind(id_jadwal).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_siswa WHERE id_jadwal = ?").bind(id_jadwal).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_jadwal WHERE id_jadwal = ?").bind(id_jadwal).execute(&state.db).await;
    }
    if id_bank > 0 {
        let _ = sqlx::query("DELETE FROM ai_question_drafts WHERE bank_id = ?").bind(id_bank).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_soal_kurmer_meta WHERE id_soal IN (SELECT id_soal FROM cbt_soal WHERE bank_id = ?)").bind(id_bank).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_soal WHERE bank_id = ?").bind(id_bank).execute(&state.db).await;
        let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?").bind(id_bank).execute(&state.db).await;
    }
    destroy_session(&state, &admin.session_id).await;

    if let Err(err) = res {
        panic!("parity_ai_live_http_generator_and_async_grading_worker FAILED: {err}");
    }
}

#[tokio::test]
async fn parity_sync_benlutu_data_center_api_idempotent() {
    // Mock Benlutu Data Center REST API v1 (/api/v1/school, /semesters, /subjects, /rombel, /teachers, /students)
    let auth_check = |headers: &axum::http::HeaderMap| {
        assert_eq!(
            headers
                .get(axum::http::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok()),
            Some("Bearer bdc-test-token-2026"),
            "Benlutu Data Center wajib Authorization: Bearer <token>"
        );
    };

    let mock_bdc = axum::Router::new()
        .route(
            "/api/v1/school",
            axum::routing::get(move |h: axum::http::HeaderMap| async move {
                auth_check(&h);
                axum::Json(serde_json::json!({"data": {"name": "SMAN BENLUTU"}}))
            }),
        )
        .route(
            "/api/v1/semesters",
            axum::routing::get(move |h: axum::http::HeaderMap| async move {
                auth_check(&h);
                axum::Json(serde_json::json!({"data": [{"id": 10, "academic_year_code": "2026/2027", "semester_number": 1}]}))
            }),
        )
        .route(
            "/api/v1/subjects",
            axum::routing::get(move |h: axum::http::HeaderMap| async move {
                auth_check(&h);
                axum::Json(serde_json::json!({"data": [{"id": 8801, "code": "__BDC_MP__", "name": "Mapel Uji Benlutu", "group": "Umum"}]}))
            }),
        )
        .route(
            "/api/v1/rombel",
            axum::routing::get(move |h: axum::http::HeaderMap| async move {
                auth_check(&h);
                axum::Json(serde_json::json!({
                    "data": [
                        {"id": 8802, "name": "__BDC_X_1__", "rombel_type": "kelas", "grade_code": "X"},
                        {"id": 8803, "name": "Ekskul Pramuka", "rombel_type": "ekskul", "grade_code": "X"}
                    ],
                    "meta": {"last_page": 1}
                }))
            }),
        )
        .route(
            "/api/v1/teachers",
            axum::routing::get(move |h: axum::http::HeaderMap| async move {
                auth_check(&h);
                axum::Json(serde_json::json!({
                    "data": [{
                        "id": 8804,
                        "full_name": "Guru Uji Benlutu",
                        "front_title": "",
                        "back_title": "S.Pd",
                        "nip": "199900008804",
                        "sso_username": "guru.bdc.uji@smanben.sch.id",
                        "school_email": "guru.bdc.uji@smanben.sch.id",
                        "gender": "L"
                    }],
                    "meta": {"last_page": 1}
                }))
            }),
        )
        .route(
            "/api/v1/students",
            axum::routing::get(move |h: axum::http::HeaderMap| async move {
                auth_check(&h);
                axum::Json(serde_json::json!({
                    "data": [{
                        "id": 8805,
                        "full_name": "Siswa Uji Benlutu",
                        "active_rombel": "__BDC_X_1__",
                        "nis": "998805",
                        "nisn": "0099880501",
                        "gender": "P",
                        "religion": "Kristen"
                    }],
                    "meta": {"last_page": 1}
                }))
            }),
        );

    let mock_l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_l.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(mock_l, mock_bdc).await;
    });

    let (addr, state) = boot_test_server().await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let bdc_url = format!("http://{mock_addr}");
    let bdc_host = mock_addr.to_string();

    let body = serde_json::json!({
        "source_url": bdc_url,
        "mode": "benlutu_api",
        "api_token": "bdc-test-token-2026",
        "entities": [],
        "sync_media": false
    })
    .to_string();

    let res: Result<(), String> = async {
        // 1. Preview (Dry-Run) -> 1 mapel + 1 guru + 1 kelas (ekskul terfilter!) + 1 siswa = 4 insert, 0 ditulis ke DB
        let r_prev = http_call(
            &addr,
            Method::POST,
            "/api/v1/sync/preview",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&body),
        )
        .await;
        if r_prev.status != 200 {
            return Err(format!("Dry-Run benlutu_api gagal: {} {}", r_prev.status, r_prev.body));
        }
        let pj: Value = serde_json::from_str(&r_prev.body).unwrap();
        if pj["data"]["total_inserted"].as_u64() != Some(4) {
            return Err(format!("Dry-Run seharusnya estimasi 4 tambah, dapat: {}", r_prev.body));
        }

        // 2. Pull #1 -> tambah 4 data (mapel, guru, kelas, siswa)
        let r_p1 = http_call(
            &addr,
            Method::POST,
            "/api/v1/sync/pull",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&body),
        )
        .await;
        if r_p1.status != 200 {
            return Err(format!("Pull #1 benlutu_api gagal: {} {}", r_p1.status, r_p1.body));
        }
        let p1j: Value = serde_json::from_str(&r_p1.body).unwrap();
        if p1j["data"]["total_inserted"].as_u64() != Some(4) {
            return Err(format!("Pull #1 seharusnya 4 tambah, dapat: {}", r_p1.body));
        }

        // 3. Pull #2 (Ulangi) -> WAJIB 0 tambah, 0 update (100% anti-dobel!)
        let r_p2 = http_call(
            &addr,
            Method::POST,
            "/api/v1/sync/pull",
            Some(&admin.session_id),
            Some(&admin.csrf_token),
            Some(&body),
        )
        .await;
        if r_p2.status != 200 {
            return Err(format!("Pull #2 benlutu_api gagal: {} {}", r_p2.status, r_p2.body));
        }
        let p2j: Value = serde_json::from_str(&r_p2.body).unwrap();
        if p2j["data"]["total_inserted"].as_u64() != Some(0)
            || p2j["data"]["total_updated"].as_u64() != Some(0)
        {
            return Err(format!("Pull #2 harus 0 tambah & 0 update, dapat: {}", r_p2.body));
        }

        Ok(())
    }
    .await;

    // Bersihkan seluruh residu uji
    let _ = sqlx::query("DELETE FROM kelas_siswa WHERE id_siswa IN (SELECT id_siswa FROM master_siswa WHERE nisn = '0099880501')").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM buku_induk WHERE id_siswa IN (SELECT id_siswa FROM master_siswa WHERE nisn = '0099880501')").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM master_siswa WHERE nisn = '0099880501'").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM master_kelas WHERE kode_kelas = '__BDC_X_1__'").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM master_guru WHERE nip = '199900008804'").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM master_mapel WHERE kode = '__BDC_MP__'").execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM sync_external_map WHERE source_host = ?").bind(&bdc_host).execute(&state.db).await;
    let _ = sqlx::query("DELETE FROM sync_job_logs WHERE source_url = ?").bind(&bdc_url).execute(&state.db).await;
    destroy_session(&state, &admin.session_id).await;

    if let Err(err) = res {
        panic!("parity_sync_benlutu_data_center_api_idempotent FAILED: {err}");
    }
}

#[tokio::test]
async fn parity_kurmer_tp_teacher_subject_scoping() {
    let (addr, state) = boot_test_server().await;
    // Philipus Riwu Mbawo, S.Pd (id_guru=29, id_user=91) hanya mengampu Sejarah Indonesia (id_mapel=48)
    let guru = create_session(
        &state,
        91,
        "philipusriwumbawo@gmail.com".into(),
        UserRole::Guru,
    )
    .await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let mut created_tp_id: Option<i32> = None;

    let res: Result<(), String> = async {
        // 1. GET /api/v1/kurmer/tp sebagai Guru -> mapel_list hanya berisi Sejarah Indonesia (48), TIDAK boleh menampilkan TP Fisika (55)!
        let r_list = http_call(
            &addr,
            Method::GET,
            "/api/v1/kurmer/tp",
            Some(&guru.session_id),
            None,
            None,
        )
        .await;
        if r_list.status != 200 {
            return Err(format!("GET /kurmer/tp guru gagal: {} {}", r_list.status, r_list.body));
        }
        let j: Value = serde_json::from_str(&r_list.body).unwrap();
        let mapels = j["data"]["mapel_list"].as_array().ok_or("mapel_list kosong")?;
        if mapels.len() != 1 || mapels[0]["id_mapel"].as_i64() != Some(48) {
            return Err(format!(
                "mapel_list guru Philipus seharusnya hanya id_mapel=48 (Sejarah Indonesia), dapat: {}",
                j["data"]["mapel_list"]
            ));
        }
        let tps = j["data"]["tp_list"].as_array().ok_or("tp_list bukan array")?;
        if tps.iter().any(|tp| tp["id_mapel"].as_i64() != Some(48)) {
            return Err(format!(
                "tp_list guru Philipus membocorkan TP mapel lain: {}",
                j["data"]["tp_list"]
            ));
        }

        // 2. Guru mencoba query bypass ?id_mapel=55 (Fisika) -> WAJIB kosong!
        let r_bypass = http_call(
            &addr,
            Method::GET,
            "/api/v1/kurmer/tp?id_mapel=55",
            Some(&guru.session_id),
            None,
            None,
        )
        .await;
        let jb: Value = serde_json::from_str(&r_bypass.body).unwrap();
        if !jb["data"]["tp_list"].as_array().map(|a| a.is_empty()).unwrap_or(false) {
            return Err(format!("Bypass ?id_mapel=55 membocorkan TP Fisika: {}", r_bypass.body));
        }

        // 3. Guru mencoba POST TP untuk Fisika (55) -> WAJIB 403 Forbidden!
        let bad_post = serde_json::json!({
            "id_mapel": 55,
            "level_kelas": "12",
            "fase": "F",
            "kode_tp": "__FORBIDDEN_FIS__",
            "deskripsi_tp": "Percobaan tambah TP mapel lain",
            "kktp_min": 75.0
        })
        .to_string();
        let r_bad = http_call(
            &addr,
            Method::POST,
            "/api/v1/kurmer/tp",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&bad_post),
        )
        .await;
        if r_bad.status != 403 {
            return Err(format!(
                "POST TP mapel lain oleh guru harus 403 Forbidden, dapat {} {}",
                r_bad.status, r_bad.body
            ));
        }

        // 4. Guru mencoba DELETE TP Fisika (#4) -> WAJIB 403 Forbidden!
        let r_del_bad = http_call(
            &addr,
            Method::DELETE,
            "/api/v1/kurmer/tp/4",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            None,
        )
        .await;
        if r_del_bad.status != 403 {
            return Err(format!(
                "DELETE TP Fisika oleh guru Sejarah harus 403 Forbidden, dapat {} {}",
                r_del_bad.status, r_del_bad.body
            ));
        }

        // 5. Guru menambah TP untuk mapelnya sendiri (Sejarah Indonesia, 48) -> WAJIB 200 OK & tampil di GET!
        let ok_post = serde_json::json!({
            "id_mapel": 48,
            "level_kelas": "12",
            "fase": "F",
            "kode_tp": "SEJ.F.TEST99",
            "deskripsi_tp": "Menganalisis dinamika diplomasi Indonesia pasca kemerdekaan",
            "kktp_min": 75.0
        })
        .to_string();
        let r_ok = http_call(
            &addr,
            Method::POST,
            "/api/v1/kurmer/tp",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&ok_post),
        )
        .await;
        if r_ok.status != 200 {
            return Err(format!("POST TP Sejarah sendiri gagal: {} {}", r_ok.status, r_ok.body));
        }
        let okj: Value = serde_json::from_str(&r_ok.body).unwrap();
        let new_id = okj["data"].as_i64().ok_or("id_tp baru kosong")? as i32;
        created_tp_id = Some(new_id);

        let r_list2 = http_call(
            &addr,
            Method::GET,
            "/api/v1/kurmer/tp",
            Some(&guru.session_id),
            None,
            None,
        )
        .await;
        let j2: Value = serde_json::from_str(&r_list2.body).unwrap();
        let has_sej = j2["data"]["tp_list"]
            .as_array()
            .map(|a| a.iter().any(|x| x["id_tp_kurmer"].as_i64() == Some(new_id as i64)))
            .unwrap_or(false);
        if !has_sej {
            return Err(format!("TP Sejarah yang baru dibuat tidak muncul di list guru: {}", r_list2.body));
        }

        // 6. Guru menghapus TP miliknya sendiri -> WAJIB 200 OK!
        let r_del_ok = http_call(
            &addr,
            Method::DELETE,
            &format!("/api/v1/kurmer/tp/{new_id}"),
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            None,
        )
        .await;
        if r_del_ok.status != 200 {
            return Err(format!("DELETE TP sendiri gagal: {} {}", r_del_ok.status, r_del_ok.body));
        }
        created_tp_id = None;

        // 7. Admin tetap dapat melihat seluruh mapel (> 10) dan TP Fisika
        let r_adm = http_call(
            &addr,
            Method::GET,
            "/api/v1/kurmer/tp",
            Some(&admin.session_id),
            None,
            None,
        )
        .await;
        let ja: Value = serde_json::from_str(&r_adm.body).unwrap();
        if ja["data"]["mapel_list"].as_array().map(|a| a.len()).unwrap_or(0) < 10 {
            return Err(format!("Admin harus melihat seluruh mapel, dapat: {}", r_adm.body));
        }

        Ok(())
    }
    .await;

    if let Some(tid) = created_tp_id {
        let _ = sqlx::query("DELETE FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ?")
            .bind(tid)
            .execute(&state.db)
            .await;
    }
    let _ = sqlx::query("DELETE FROM log WHERE id_user = 91 AND description LIKE '%SEJ.F.TEST99%'")
        .execute(&state.db)
        .await;
    destroy_session(&state, &guru.session_id).await;
    destroy_session(&state, &admin.session_id).await;

    if let Err(err) = res {
        panic!("parity_kurmer_tp_teacher_subject_scoping FAILED: {err}");
    }
}

#[tokio::test]
async fn parity_kurmer_tp_ai_generator_and_batch_save() {
    // Gunakan mock Gemini API v1beta lokal agar pengujian deterministik & tidak bergantung jaringan eksternal
    let mock_router = axum::Router::new().route(
        "/v1beta/models/{model_action}",
        axum::routing::post(
            |headers: axum::http::HeaderMap, axum::Json(body): axum::Json<Value>| async move {
                assert_eq!(
                    headers.get("x-goog-api-key").and_then(|v| v.to_str().ok()),
                    Some("test-tp-gemini-key")
                );
                assert_eq!(
                    body.pointer("/generationConfig/responseMimeType").and_then(|v| v.as_str()),
                    Some("application/json")
                );
                let inner = serde_json::json!({
                    "items": [
                        {
                            "kode_tp": "SEJ.MOCK.1",
                            "deskripsi_tp": "Peserta didik mampu menganalisis strategi perjuangan diplomasi Indonesia dalam mempertahankan kemerdekaan 1945-1949.",
                            "kktp_min": 75.0,
                            "alasan_singkat": "Analisis kritis perundingan diplomasi."
                        },
                        {
                            "kode_tp": "SEJ.MOCK.2",
                            "deskripsi_tp": "Mengevaluasi latar belakang dan dampak Konferensi Asia Afrika 1955 terhadap geopolitik dunia.",
                            "kktp_min": 76.0,
                            "alasan_singkat": "Evaluasi kontribusi Indonesia pada KAA 1955."
                        }
                    ]
                });
                axum::Json(serde_json::json!({
                    "candidates": [{
                        "content": { "parts": [{ "text": inner.to_string() }] }
                    }]
                }))
            },
        ),
    );
    let mock_l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_l.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(mock_l, mock_router).await;
    });

    let mut cfg = AppConfig::from_env();
    cfg.ai_provider = "gemini".into();
    cfg.ai_api_base_url = format!("http://{mock_addr}/v1beta");
    cfg.ai_api_key = "test-tp-gemini-key".into();
    cfg.ai_model_generator = "gemini-3.5-flash".into();
    let pool = db::init_pool(&cfg).await.unwrap();
    let state = Arc::new(AppState::new(cfg, pool, None));
    let app = routes::build_router(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let guru = create_session(
        &state,
        91,
        "philipusriwumbawo@gmail.com".into(),
        UserRole::Guru,
    )
    .await;
    let mut created_ids: Vec<i32> = Vec::new();

    let res: Result<(), String> = async {
        // 1. RBAC: Guru Sejarah (48) TIDAK boleh generate TP AI untuk Fisika (55) -> 403 Forbidden!
        let bad_ai = serde_json::json!({
            "id_mapel": 55,
            "level_kelas": "12",
            "fase": "F",
            "topik_atau_cp": "Hukum Newton",
            "jumlah_tp": 1
        })
        .to_string();
        let r_bad = http_call(
            &addr,
            Method::POST,
            "/api/v1/kurmer/tp/ai-generate",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&bad_ai),
        )
        .await;
        if r_bad.status != 403 {
            return Err(format!(
                "AI TP generate mapel lain harus 403 Forbidden, dapat {} {}",
                r_bad.status, r_bad.body
            ));
        }

        // 2. AI Generate Paket 2 TP untuk Sejarah Indonesia (48) + uji normalisasi e-Rapor!
        let ok_ai = serde_json::json!({
            "id_mapel": 48,
            "level_kelas": "12",
            "fase": "F",
            "topik_atau_cp": "Bab 1 Perjuangan Diplomasi Mempertahankan Kemerdekaan; Bab 2 Konferensi Asia Afrika 1955",
            "jumlah_tp": 2
        })
        .to_string();
        let r_ai = http_call(
            &addr,
            Method::POST,
            "/api/v1/kurmer/tp/ai-generate",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&ok_ai),
        )
        .await;
        if r_ai.status != 200 {
            return Err(format!("AI TP generate gagal: {} {}", r_ai.status, r_ai.body));
        }
        let aj: Value = serde_json::from_str(&r_ai.body).unwrap();
        let drafts = aj["data"].as_array().ok_or("drafts AI TP bukan array")?;
        if drafts.len() != 2 {
            return Err(format!("Seharusnya 2 draf TP, dapat {}: {}", drafts.len(), r_ai.body));
        }
        let d0 = drafts[0]["deskripsi_tp"].as_str().unwrap_or("");
        if d0.to_ascii_lowercase().starts_with("peserta didik") || d0.ends_with('.') {
            return Err(format!("Normalisasi e-Rapor gagal pada deskripsi: {d0}"));
        }

        // Pastikan TIDAK langsung ditulis ke database sebelum disetujui guru (aman dari race test paralel)!
        let count_after_ai: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM kurmer_tujuan_pembelajaran WHERE id_mapel = 48 AND kode_tp IN ('SEJ.MOCK.1', 'SEJ.MOCK.2')",
        )
        .fetch_one(&state.db)
        .await
        .unwrap();
        if count_after_ai.0 != 0 {
            return Err("AI TP generate menulis langsung ke DB tanpa persetujuan guru!".into());
        }

        // 3. Guru menyetujui & menyimpan paket 2 TP lewat /api/v1/kurmer/tp/batch
        let batch_items: Vec<Value> = drafts
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let desc = d["deskripsi_tp"].as_str().unwrap_or("").trim();
                serde_json::json!({
                    "id_mapel": 48,
                    "level_kelas": "12",
                    "fase": "F",
                    "kode_tp": format!("SEJ.AI.T{}", i + 1),
                    "deskripsi_tp": desc,
                    "kktp_min": d["kktp_min"].as_f64().unwrap_or(75.0),
                    "aktif": true
                })
            })
            .collect();
        let batch_body = serde_json::json!({ "items": batch_items }).to_string();
        let r_save = http_call(
            &addr,
            Method::POST,
            "/api/v1/kurmer/tp/batch",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&batch_body),
        )
        .await;
        if r_save.status != 200 {
            return Err(format!("Batch save TP gagal: {} {}", r_save.status, r_save.body));
        }
        let sj: Value = serde_json::from_str(&r_save.body).unwrap();
        if sj["data"]["saved_count"].as_u64() != Some(2) {
            return Err(format!("saved_count seharusnya 2, dapat: {}", r_save.body));
        }
        if let Some(ids) = sj["data"]["created_ids"].as_array() {
            for id in ids {
                if let Some(n) = id.as_i64() {
                    created_ids.push(n as i32);
                }
            }
        }

        // 4. Ulangi batch save yang sama -> duplikat dilewati rapi (saved_count=0, skipped=2)
        let r_dup = http_call(
            &addr,
            Method::POST,
            "/api/v1/kurmer/tp/batch",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&batch_body),
        )
        .await;
        if r_dup.status != 200 {
            return Err(format!("Retry batch duplikat gagal: {} {}", r_dup.status, r_dup.body));
        }
        let dj: Value = serde_json::from_str(&r_dup.body).unwrap();
        if dj["data"]["saved_count"].as_u64() != Some(0)
            || dj["data"]["skipped_duplicates"].as_array().map(|a| a.len()) != Some(2)
        {
            return Err(format!("Retry batch seharusnya skip 2 duplikat, dapat: {}", r_dup.body));
        }

        Ok(())
    }
    .await;

    for tid in created_ids {
        let _ = sqlx::query("DELETE FROM kurmer_tujuan_pembelajaran WHERE id_tp_kurmer = ?")
            .bind(tid)
            .execute(&state.db)
            .await;
    }
    let _ = sqlx::query("DELETE FROM log WHERE id_user = 91 AND (description LIKE '%draf TP Kurikulum Merdeka%' OR description LIKE '%paket 2 TP%')")
        .execute(&state.db)
        .await;
    destroy_session(&state, &guru.session_id).await;

    if let Err(err) = res {
        panic!("parity_kurmer_tp_ai_generator_and_batch_save FAILED: {err}");
    }
}

#[tokio::test]
async fn parity_cbtbanksoal_teacher_assignment_scoping() {
    let (addr, state) = boot_test_server().await;
    // Philipus Riwu Mbawo, S.Pd (id_guru=29, id_user=91): Sejarah Indonesia (48), kelas 15..18 (Lv 11) & 20..23 (Lv 12)
    let guru = create_session(
        &state,
        91,
        "philipusriwumbawo@gmail.com".into(),
        UserRole::Guru,
    )
    .await;
    let admin = create_session(&state, 1, "adminCBT".into(), UserRole::Admin).await;
    let mut created_bank_id: Option<i32> = None;

    let res: Result<(), String> = async {
        // 1. GET /api/v1/cbt/bank sebagai Guru -> guru_list, mapel_list, kelas_list, level_list terfilter sesuai jabatan_guru!
        let r_g = http_call(
            &addr,
            Method::GET,
            "/api/v1/cbt/bank",
            Some(&guru.session_id),
            None,
            None,
        )
        .await;
        if r_g.status != 200 {
            return Err(format!("GET /cbt/bank guru gagal: {} {}", r_g.status, r_g.body));
        }
        let jg: Value = serde_json::from_str(&r_g.body).unwrap();
        if jg["data"]["current_guru_id"].as_i64() != Some(29) {
            return Err(format!("current_guru_id harus 29, dapat: {}", jg["data"]["current_guru_id"]));
        }
        let gurus = jg["data"]["guru_list"].as_array().ok_or("guru_list kosong")?;
        if gurus.len() != 1 || gurus[0]["id_guru"].as_i64() != Some(29) {
            return Err(format!("guru_list harus hanya Philipus (29), dapat: {}", jg["data"]["guru_list"]));
        }
        let mapels = jg["data"]["mapel_list"].as_array().ok_or("mapel_list kosong")?;
        if mapels.len() != 1 || mapels[0]["id_mapel"].as_i64() != Some(48) {
            return Err(format!("mapel_list harus hanya Sejarah Indonesia (48), dapat: {}", jg["data"]["mapel_list"]));
        }
        let levels: Vec<&str> = jg["data"]["level_list"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|x| x["level"].as_str())
            .collect();
        if levels.contains(&"10") || !levels.contains(&"11") || !levels.contains(&"12") {
            return Err(format!("level_list Philipus harus hanya 11 & 12 (bukan 10), dapat: {:?}", levels));
        }
        let kelas_ids: Vec<i64> = jg["data"]["kelas_list"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|x| x["id_kelas"].as_i64())
            .collect();
        if kelas_ids.contains(&25) || !kelas_ids.contains(&15) || !kelas_ids.contains(&20) {
            return Err(format!("kelas_list Philipus tidak sesuai penugasan: {:?}", kelas_ids));
        }

        // 2. Guru mencoba membuat bank soal untuk Fisika (55) -> WAJIB 403 Forbidden!
        let bad_mapel = serde_json::json!({
            "bank_kode": "__TEST_FORBIDDEN_MAPEL__",
            "bank_level": "12",
            "bank_kelas_ids": [20],
            "bank_mapel_id": 55,
            "opsi": 5,
            "tampil_pg": 5,
            "bobot_pg": 100,
            "tampil_kompleks": 0, "bobot_kompleks": 0,
            "tampil_jodohkan": 0, "bobot_jodohkan": 0,
            "tampil_isian": 0, "bobot_isian": 0,
            "tampil_esai": 0, "bobot_esai": 0,
            "status": 1
        })
        .to_string();
        let r_bm = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/bank",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&bad_mapel),
        )
        .await;
        if r_bm.status != 403 {
            return Err(format!("POST bank mapel lain harus 403, dapat {} {}", r_bm.status, r_bm.body));
        }

        // 3. Guru mencoba membuat bank soal Sejarah (48) untuk kelas X (id_kelas=25, bukan kelasnya!) -> WAJIB 403 Forbidden!
        let bad_kelas = serde_json::json!({
            "bank_kode": "__TEST_FORBIDDEN_KELAS__",
            "bank_level": "10",
            "bank_kelas_ids": [25],
            "bank_mapel_id": 48,
            "opsi": 5,
            "tampil_pg": 5,
            "bobot_pg": 100,
            "tampil_kompleks": 0, "bobot_kompleks": 0,
            "tampil_jodohkan": 0, "bobot_jodohkan": 0,
            "tampil_isian": 0, "bobot_isian": 0,
            "tampil_esai": 0, "bobot_esai": 0,
            "status": 1
        })
        .to_string();
        let r_bk = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/bank",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&bad_kelas),
        )
        .await;
        if r_bk.status != 403 {
            return Err(format!("POST bank kelas luar penugasan harus 403, dapat {} {}", r_bk.status, r_bk.body));
        }

        // 4. Guru membuat bank soal valid (Sejarah Indonesia 48, Level 11, Kelas 15) -> WAJIB 200 OK & bank_guru_id=29!
        let ok_bank = serde_json::json!({
            "bank_kode": "__TEST_SEJ_XI_OK__",
            "bank_level": "11",
            "bank_kelas_ids": [15],
            "bank_mapel_id": 48,
            "opsi": 5,
            "tampil_pg": 5,
            "bobot_pg": 100,
            "tampil_kompleks": 0, "bobot_kompleks": 0,
            "tampil_jodohkan": 0, "bobot_jodohkan": 0,
            "tampil_isian": 0, "bobot_isian": 0,
            "tampil_esai": 0, "bobot_esai": 0,
            "status": 1
        })
        .to_string();
        let r_ok = http_call(
            &addr,
            Method::POST,
            "/api/v1/cbt/bank",
            Some(&guru.session_id),
            Some(&guru.csrf_token),
            Some(&ok_bank),
        )
        .await;
        if r_ok.status != 200 {
            return Err(format!("POST bank sesuai penugasan gagal: {} {}", r_ok.status, r_ok.body));
        }
        let okj: Value = serde_json::from_str(&r_ok.body).unwrap();
        let new_bid = okj["data"].as_i64().ok_or("id_bank baru kosong")? as i32;
        created_bank_id = Some(new_bid);

        let owner: (Option<i32>,) = sqlx::query_as("SELECT bank_guru_id FROM cbt_bank_soal WHERE id_bank = ?")
            .bind(new_bid)
            .fetch_one(&state.db)
            .await
            .unwrap();
        if owner.0 != Some(29) {
            return Err(format!("bank_guru_id harus otomatis 29, dapat {:?}", owner.0));
        }

        // 5. Admin tetap melihat seluruh guru (>10) & seluruh mapel (>10)
        let r_a = http_call(
            &addr,
            Method::GET,
            "/api/v1/cbt/bank",
            Some(&admin.session_id),
            None,
            None,
        )
        .await;
        let ja: Value = serde_json::from_str(&r_a.body).unwrap();
        if ja["data"]["current_guru_id"].is_number()
            || ja["data"]["guru_list"].as_array().map(|a| a.len()).unwrap_or(0) < 10
            || ja["data"]["mapel_list"].as_array().map(|a| a.len()).unwrap_or(0) < 10
        {
            return Err("Admin kehilangan akses penuh di /api/v1/cbt/bank!".into());
        }

        Ok(())
    }
    .await;

    if let Some(bid) = created_bank_id {
        let _ = sqlx::query("DELETE FROM cbt_bank_soal WHERE id_bank = ?")
            .bind(bid)
            .execute(&state.db)
            .await;
    }
    let _ = sqlx::query("DELETE FROM log WHERE id_user = 91 AND description LIKE '%__TEST_SEJ_XI_OK__%'")
        .execute(&state.db)
        .await;
    destroy_session(&state, &guru.session_id).await;
    destroy_session(&state, &admin.session_id).await;

    if let Err(err) = res {
        panic!("parity_cbtbanksoal_teacher_assignment_scoping FAILED: {err}");
    }
}
