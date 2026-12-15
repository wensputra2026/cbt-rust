use crate::db::{get_i32, get_i64, get_opt_i32, get_opt_str, get_str};
use crate::error::{AppError, AppResult};
use cbt_shared::auth::UserRole;
use cbt_shared::settings::{
    ActivityLogDetailRow, CreateCommentRequest, CreatePostRequest, CreateReplyRequest,
    PengumumanPayload, PostCommentItem, PostItem, PostReplyItem, RunningTextItem,
    SaveRunningTextRequest, SaveSchoolProfileRequest, SchoolProfile,
};
use sqlx::MySqlPool;
use std::collections::HashMap;

// === PROFIL SEKOLAH (`setting`) ===

pub async fn get_school_profile(pool: &MySqlPool) -> AppResult<SchoolProfile> {
    let r = sqlx::query("SELECT * FROM setting ORDER BY id_setting ASC LIMIT 1")
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Profil sekolah belum ditemukan di tabel setting.".into()))?;

    Ok(SchoolProfile {
        id_setting: get_i32(&r, "id_setting"),
        kode_sekolah: get_str(&r, "kode_sekolah"),
        sekolah: get_str(&r, "sekolah"),
        npsn: get_str(&r, "npsn"),
        nss: get_str(&r, "nss"),
        jenjang: get_i32(&r, "jenjang"),
        kepsek: get_str(&r, "kepsek"),
        nip: get_str(&r, "nip"),
        tanda_tangan: get_opt_str(&r, "tanda_tangan"),
        alamat: get_str(&r, "alamat"),
        desa: get_str(&r, "desa"),
        kecamatan: get_str(&r, "kecamatan"),
        kota: get_str(&r, "kota"),
        provinsi: get_str(&r, "provinsi"),
        kode_pos: get_opt_i32(&r, "kode_pos"),
        telp: get_str(&r, "telp"),
        fax: get_str(&r, "fax"),
        web: get_str(&r, "web"),
        email: get_str(&r, "email"),
        nama_aplikasi: get_str(&r, "nama_aplikasi"),
        logo_kiri: get_opt_str(&r, "logo_kiri"),
        logo_kanan: get_opt_str(&r, "logo_kanan"),
        background: get_opt_str(&r, "background"),
        versi: get_str(&r, "versi"),
        ip_server: get_str(&r, "ip_server"),
        waktu: get_str(&r, "waktu"),
        server: get_str(&r, "server"),
        id_server: get_str(&r, "id_server"),
        sekolah_id: get_str(&r, "sekolah_id"),
        satuan_pendidikan: get_str(&r, "satuan_pendidikan"),
        anti_cheat_active: get_i64(&r, "anti_cheat_active") != 0,
    })
}

pub async fn save_school_profile(
    pool: &MySqlPool,
    req: &SaveSchoolProfileRequest,
) -> AppResult<()> {
    let existing: Option<(i32,)> =
        sqlx::query_as("SELECT id_setting FROM setting ORDER BY id_setting ASC LIMIT 1")
            .fetch_optional(pool)
            .await?;

    let anti_cheat: i8 = if req.anti_cheat_active { 1 } else { 0 };

    if let Some((id,)) = existing {
        sqlx::query(
            "UPDATE setting
             SET kode_sekolah = ?, sekolah = ?, npsn = ?, nss = ?, jenjang = ?,
                 kepsek = ?, nip = ?, alamat = ?, desa = ?, kecamatan = ?,
                 kota = ?, provinsi = ?, kode_pos = COALESCE(?, kode_pos), telp = ?, fax = ?,
                 web = ?, email = ?, nama_aplikasi = ?, waktu = ?, server = ?,
                 satuan_pendidikan = ?, anti_cheat_active = ?
             WHERE id_setting = ?",
        )
        .bind(req.kode_sekolah.trim())
        .bind(req.sekolah.trim())
        .bind(req.npsn.trim())
        .bind(req.nss.trim())
        .bind(req.jenjang)
        .bind(req.kepsek.trim())
        .bind(req.nip.trim())
        .bind(req.alamat.trim())
        .bind(req.desa.trim())
        .bind(req.kecamatan.trim())
        .bind(req.kota.trim())
        .bind(req.provinsi.trim())
        .bind(req.kode_pos)
        .bind(req.telp.trim())
        .bind(req.fax.trim())
        .bind(req.web.trim())
        .bind(req.email.trim())
        .bind(req.nama_aplikasi.trim())
        .bind(req.waktu.trim())
        .bind(req.server.trim())
        .bind(req.satuan_pendidikan.trim())
        .bind(anti_cheat)
        .bind(id)
        .execute(pool)
        .await?;
    } else {
        sqlx::query(
            "INSERT INTO setting
             (kode_sekolah, sekolah, npsn, nss, jenjang, kepsek, nip, alamat, desa, kecamatan,
              kota, provinsi, kode_pos, telp, fax, web, email, nama_aplikasi, waktu, server,
              satuan_pendidikan, anti_cheat_active)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(req.kode_sekolah.trim())
        .bind(req.sekolah.trim())
        .bind(req.npsn.trim())
        .bind(req.nss.trim())
        .bind(req.jenjang)
        .bind(req.kepsek.trim())
        .bind(req.nip.trim())
        .bind(req.alamat.trim())
        .bind(req.desa.trim())
        .bind(req.kecamatan.trim())
        .bind(req.kota.trim())
        .bind(req.provinsi.trim())
        .bind(req.kode_pos)
        .bind(req.telp.trim())
        .bind(req.fax.trim())
        .bind(req.web.trim())
        .bind(req.email.trim())
        .bind(req.nama_aplikasi.trim())
        .bind(req.waktu.trim())
        .bind(req.server.trim())
        .bind(req.satuan_pendidikan.trim())
        .bind(anti_cheat)
        .execute(pool)
        .await?;
    }
    Ok(())
}

pub async fn update_school_image(
    pool: &MySqlPool,
    slot: &str,
    rel_path: &str,
) -> AppResult<()> {
    let existing: Option<(i32,)> =
        sqlx::query_as("SELECT id_setting FROM setting ORDER BY id_setting ASC LIMIT 1")
            .fetch_optional(pool)
            .await?;
    let Some((id,)) = existing else {
        return Err(AppError::NotFound("Profil sekolah belum ada di tabel setting.".into()));
    };
    let sql = match slot {
        "logo_kiri" => "UPDATE setting SET logo_kiri = ? WHERE id_setting = ?",
        "logo_kanan" => "UPDATE setting SET logo_kanan = ? WHERE id_setting = ?",
        "tanda_tangan" => "UPDATE setting SET tanda_tangan = ? WHERE id_setting = ?",
        _ => {
            return Err(AppError::BadRequest(
                "Slot gambar harus salah satu dari: logo_kiri, logo_kanan, tanda_tangan.".into(),
            ))
        }
    };
    sqlx::query(sql)
        .bind(rel_path)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

// === PENGUMUMAN & RUNNING TEXT ===

/// Sanitasi teks sederhana agar bebas tag `<script>` / event handler berbahaya (anti-XSS).
fn sanitize_plain_text(input: &str) -> String {
    input
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .trim()
        .to_string()
}

pub async fn get_pengumuman_payload(
    pool: &MySqlPool,
    role: UserRole,
) -> AppResult<PengumumanPayload> {
    let post_rows = sqlx::query(
        "SELECT p.id_post, COALESCE(p.dari, 0) AS dari, COALESCE(p.dari_group, 1) AS dari_group,
                p.kepada, p.text, DATE_FORMAT(p.tanggal, '%Y-%m-%d %H:%i:%s') AS tanggal,
                COALESCE(NULLIF(TRIM(CONCAT(COALESCE(u.first_name,''), ' ', COALESCE(u.last_name,''))), ''), u.username, 'Admin') AS dari_nama
         FROM post p
         LEFT JOIN users u ON u.id = p.dari
         ORDER BY p.id_post DESC
         LIMIT 50",
    )
    .fetch_all(pool)
    .await?;

    let comment_rows = sqlx::query(
        "SELECT c.id_comment, COALESCE(c.id_post, 0) AS id_post, COALESCE(c.dari, 0) AS dari,
                COALESCE(c.dari_group, 1) AS dari_group, c.text,
                DATE_FORMAT(c.tanggal, '%Y-%m-%d %H:%i:%s') AS tanggal,
                COALESCE(NULLIF(TRIM(CONCAT(COALESCE(u.first_name,''), ' ', COALESCE(u.last_name,''))), ''), u.username, 'User') AS dari_nama
         FROM post_comments c
         LEFT JOIN users u ON u.id = c.dari
         ORDER BY c.id_comment ASC
         LIMIT 500",
    )
    .fetch_all(pool)
    .await?;

    let reply_rows = sqlx::query(
        "SELECT r.id_reply, COALESCE(r.id_comment, 0) AS id_comment, COALESCE(r.dari, 0) AS dari,
                COALESCE(r.dari_group, 1) AS dari_group, r.text,
                DATE_FORMAT(r.tanggal, '%Y-%m-%d %H:%i:%s') AS tanggal,
                COALESCE(NULLIF(TRIM(CONCAT(COALESCE(u.first_name,''), ' ', COALESCE(u.last_name,''))), ''), u.username, 'User') AS dari_nama
         FROM post_reply r
         LEFT JOIN users u ON u.id = r.dari
         ORDER BY r.id_reply ASC
         LIMIT 500",
    )
    .fetch_all(pool)
    .await?;

    let mut replies_by_comment: HashMap<i32, Vec<PostReplyItem>> = HashMap::new();
    for r in reply_rows {
        let cid = get_i32(&r, "id_comment");
        replies_by_comment.entry(cid).or_default().push(PostReplyItem {
            id_reply: get_i32(&r, "id_reply"),
            id_comment: cid,
            dari: get_i32(&r, "dari"),
            dari_nama: get_str(&r, "dari_nama"),
            dari_group: get_i32(&r, "dari_group"),
            text: get_str(&r, "text"),
            tanggal: get_str(&r, "tanggal"),
        });
    }

    let mut comments_by_post: HashMap<i32, Vec<PostCommentItem>> = HashMap::new();
    for c in comment_rows {
        let id_comment = get_i32(&c, "id_comment");
        let pid = get_i32(&c, "id_post");
        let replies = replies_by_comment.remove(&id_comment).unwrap_or_default();
        comments_by_post.entry(pid).or_default().push(PostCommentItem {
            id_comment,
            id_post: pid,
            dari: get_i32(&c, "dari"),
            dari_nama: get_str(&c, "dari_nama"),
            dari_group: get_i32(&c, "dari_group"),
            text: get_str(&c, "text"),
            tanggal: get_str(&c, "tanggal"),
            replies,
        });
    }

    let mut posts = Vec::new();
    for p in post_rows {
        let kepada = get_str(&p, "kepada");
        let visible = match role {
            UserRole::Admin => true,
            UserRole::Guru => kepada == "semua" || kepada == "guru" || kepada == "all",
            UserRole::Siswa => kepada == "semua" || kepada == "siswa" || kepada == "all",
        };
        if !visible {
            continue;
        }
        let id_post = get_i32(&p, "id_post");
        posts.push(PostItem {
            id_post,
            dari: get_i32(&p, "dari"),
            dari_nama: get_str(&p, "dari_nama"),
            dari_group: get_i32(&p, "dari_group"),
            kepada,
            text: get_str(&p, "text"),
            tanggal: get_str(&p, "tanggal"),
            comments: comments_by_post.remove(&id_post).unwrap_or_default(),
        });
    }

    let rt_rows = sqlx::query("SELECT id_text, COALESCE(text,'') AS text FROM running_text ORDER BY id_text ASC")
        .fetch_all(pool)
        .await?;
    let running_texts = rt_rows
        .into_iter()
        .map(|r| RunningTextItem {
            id_text: get_i32(&r, "id_text"),
            text: get_str(&r, "text"),
        })
        .collect();

    Ok(PengumumanPayload {
        posts,
        running_texts,
    })
}

pub async fn create_post(
    pool: &MySqlPool,
    user_id: u32,
    role: UserRole,
    req: &CreatePostRequest,
) -> AppResult<i32> {
    let clean = sanitize_plain_text(&req.text);
    let res = sqlx::query(
        "INSERT INTO post (dari, dari_group, kepada, text) VALUES (?, ?, ?, ?)",
    )
    .bind(user_id as i32)
    .bind(role.group_id() as i32)
    .bind(req.kepada.trim())
    .bind(&clean)
    .execute(pool)
    .await?;
    Ok(res.last_insert_id() as i32)
}

pub async fn delete_post(
    pool: &MySqlPool,
    id_post: i32,
    user_id: u32,
    role: UserRole,
) -> AppResult<()> {
    let row = sqlx::query("SELECT COALESCE(dari, 0) AS dari FROM post WHERE id_post = ? LIMIT 1")
        .bind(id_post)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Pengumuman tidak ditemukan.".into()))?;
    let owner = get_i32(&row, "dari") as u32;
    if role != UserRole::Admin && owner != user_id {
        return Err(AppError::Forbidden(
            "Anda tidak berhak menghapus pengumuman ini.".into(),
        ));
    }
    let mut tx = pool.begin().await?;
    sqlx::query(
        "DELETE r FROM post_reply r INNER JOIN post_comments c ON c.id_comment = r.id_comment WHERE c.id_post = ?",
    )
    .bind(id_post)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM post_comments WHERE id_post = ?")
        .bind(id_post)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM post WHERE id_post = ?")
        .bind(id_post)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn create_comment(
    pool: &MySqlPool,
    user_id: u32,
    role: UserRole,
    req: &CreateCommentRequest,
) -> AppResult<i32> {
    let clean = sanitize_plain_text(&req.text);
    let res = sqlx::query(
        "INSERT INTO post_comments (id_post, dari, dari_group, text, type) VALUES (?, ?, ?, ?, '1')",
    )
    .bind(req.id_post)
    .bind(user_id as i32)
    .bind(role.group_id() as i32)
    .bind(&clean)
    .execute(pool)
    .await?;
    Ok(res.last_insert_id() as i32)
}

pub async fn create_reply(
    pool: &MySqlPool,
    user_id: u32,
    role: UserRole,
    req: &CreateReplyRequest,
) -> AppResult<i32> {
    let clean = sanitize_plain_text(&req.text);
    let res = sqlx::query(
        "INSERT INTO post_reply (id_comment, dari, dari_group, text, type) VALUES (?, ?, ?, ?, '1')",
    )
    .bind(req.id_comment)
    .bind(user_id as i32)
    .bind(role.group_id() as i32)
    .bind(&clean)
    .execute(pool)
    .await?;
    Ok(res.last_insert_id() as i32)
}

pub async fn save_running_text(pool: &MySqlPool, req: &SaveRunningTextRequest) -> AppResult<i32> {
    let clean = sanitize_plain_text(&req.text);
    if let Some(id) = req.id_text.filter(|&x| x > 0) {
        sqlx::query("UPDATE running_text SET text = ? WHERE id_text = ?")
            .bind(&clean)
            .bind(id)
            .execute(pool)
            .await?;
        Ok(id)
    } else {
        let res = sqlx::query("INSERT INTO running_text (text) VALUES (?)")
            .bind(&clean)
            .execute(pool)
            .await?;
        Ok(res.last_insert_id() as i32)
    }
}

pub async fn delete_running_text(pool: &MySqlPool, id_text: i32) -> AppResult<()> {
    sqlx::query("DELETE FROM running_text WHERE id_text = ?")
        .bind(id_text)
        .execute(pool)
        .await?;
    Ok(())
}

// === LOG AKTIVITAS (`log`) ===

pub async fn list_activity_logs(
    pool: &MySqlPool,
    search: &str,
    group_id: Option<i32>,
    only_user_id: Option<u32>,
    page: u32,
    per_page: u32,
) -> AppResult<(Vec<ActivityLogDetailRow>, u64)> {
    let q = search.trim();
    let pat = format!("%{q}%");
    let grp = group_id.unwrap_or(0);
    let uid = only_user_id.map(|v| v as i64).unwrap_or(0);
    let offset = (page.saturating_sub(1) * per_page) as i64;

    let total: (i64,) = sqlx::query_as(
        "SELECT COUNT(*)
         FROM log l
         LEFT JOIN users u ON u.id = l.id_user
         WHERE (? = 0 OR l.id_user = ?)
           AND (? = 0 OR l.id_group = ?)
           AND (? = '' OR l.log_desc LIKE ? OR u.username LIKE ? OR l.address LIKE ?)",
    )
    .bind(uid)
    .bind(uid)
    .bind(grp)
    .bind(grp)
    .bind(q)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query(
        "SELECT l.id_log, DATE_FORMAT(l.log_time, '%Y-%m-%d %H:%i:%s') AS log_time,
                l.id_user, COALESCE(u.username, '-') AS username,
                COALESCE(NULLIF(TRIM(CONCAT(COALESCE(u.first_name,''), ' ', COALESCE(u.last_name,''))), ''), u.username, '-') AS nama,
                l.id_group, l.name_group, l.log_type, l.log_desc,
                l.address, l.agent, l.device
         FROM log l
         LEFT JOIN users u ON u.id = l.id_user
         WHERE (? = 0 OR l.id_user = ?)
           AND (? = 0 OR l.id_group = ?)
           AND (? = '' OR l.log_desc LIKE ? OR u.username LIKE ? OR l.address LIKE ?)
         ORDER BY l.id_log DESC
         LIMIT ? OFFSET ?",
    )
    .bind(uid)
    .bind(uid)
    .bind(grp)
    .bind(grp)
    .bind(q)
    .bind(&pat)
    .bind(&pat)
    .bind(&pat)
    .bind(per_page as i64)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| ActivityLogDetailRow {
            id_log: get_i32(&r, "id_log"),
            log_time: get_str(&r, "log_time"),
            id_user: get_i32(&r, "id_user"),
            username: get_str(&r, "username"),
            nama: get_str(&r, "nama"),
            id_group: get_i32(&r, "id_group"),
            name_group: get_str(&r, "name_group"),
            log_type: get_i32(&r, "log_type"),
            log_desc: get_str(&r, "log_desc"),
            address: get_str(&r, "address"),
            agent: get_str(&r, "agent"),
            device: get_str(&r, "device"),
        })
        .collect();

    Ok((items, total.0.max(0) as u64))
}
