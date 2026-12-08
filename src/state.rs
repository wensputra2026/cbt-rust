use crate::config::AppConfig;
use dashmap::DashMap;
use minijinja::Environment;
use moka::future::Cache;
use serde::{Deserialize, Serialize};
use sqlx::MySqlPool;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

/// Informasi pengguna sesi yang di-cache di Moka RAM (zero DB lookup per request).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionUser {
    pub id: u64,
    pub nama_pengguna: String,
    pub email: String,
    pub nama_lengkap: String,
    pub peran: String, // administrator | proktor | guru | siswa
    pub foto_url: String,
    pub guru_id: Option<u64>,
    pub siswa_id: Option<u64>,
    pub kelas_id: Option<u64>,
    pub is_wali_kelas: bool,
    pub csrf_token: String,
}

impl SessionUser {
    pub fn is_admin(&self) -> bool {
        self.peran == "administrator"
    }
    pub fn is_proktor(&self) -> bool {
        self.peran == "proktor"
    }
    pub fn is_admin_or_proktor(&self) -> bool {
        self.peran == "administrator" || self.peran == "proktor"
    }
    pub fn is_guru(&self) -> bool {
        self.peran == "guru"
    }
    pub fn is_siswa(&self) -> bool {
        self.peran == "siswa"
    }
}

/// Paket soal ujian yang di-cache di Moka RAM agar 2.000 siswa membaca 0 kali ke MySQL!
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CachedSoalItem {
    pub id: u64,
    pub nomor_urut: i32,
    pub tipe_soal: String,
    pub bobot: f64,
    pub pertanyaan: String,
    pub opsi_json: String,
    pub kunci_jawaban: String,
    pub media_url: String,
}

/// Perintah autosave jawaban siswa yang dikirim ke batch writer asinkron (2.000+ concurrent).
#[derive(Clone, Debug)]
pub struct AutosaveJawaban {
    pub peserta_ujian_id: u64,
    pub soal_id: u64,
    pub jawaban: String,
    pub ragu_ragu: bool,
}

/// Status kehadiran live siswa saat ujian (lock-free DashMap).
#[derive(Clone, Debug, Serialize)]
pub struct LiveExamPresence {
    pub peserta_ujian_id: u64,
    pub jadwal_ujian_id: u64,
    pub siswa_id: u64,
    pub jumlah_dijawab: usize,
    pub jumlah_pelanggaran: i32,
    pub terakhir_ping_unix: i64,
}

pub struct AppState {
    pub config: AppConfig,
    pub db: MySqlPool,
    pub templates: Environment<'static>,
    pub http_client: reqwest::Client,
    /// Cache sesi aktif: key = token_hash -> SessionUser (TTL 12 jam, max 10.000 sesi)
    pub session_cache: Cache<String, SessionUser>,
    /// Cache pengaturan sekolah: key = "all" -> HashMap<kunci, nilai> (TTL 60 detik)
    pub settings_cache: Cache<String, Arc<HashMap<String, String>>>,
    /// Cache butir soal per bank_soal_id (TTL 10 menit, 0 beban MySQL saat 2.000 siswa ujian!)
    pub bank_soal_cache: Cache<u64, Arc<Vec<CachedSoalItem>>>,
    /// Kehadiran live peserta ujian untuk monitoring real-time
    pub live_presence: DashMap<u64, LiveExamPresence>,
    /// Saluran autosave jawaban massal (write-coalescing batch upsert ke MySQL)
    pub autosave_tx: mpsc::Sender<AutosaveJawaban>,
}

impl AppState {
    pub fn new(
        config: AppConfig,
        db: MySqlPool,
        templates: Environment<'static>,
        autosave_tx: mpsc::Sender<AutosaveJawaban>,
    ) -> Arc<Self> {
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .expect("gagal membuat HTTP client");

        Arc::new(Self {
            config,
            db,
            templates,
            http_client,
            session_cache: Cache::builder()
                .max_capacity(10_000)
                .time_to_live(Duration::from_secs(12 * 3600))
                .build(),
            settings_cache: Cache::builder()
                .max_capacity(4)
                .time_to_live(Duration::from_secs(60))
                .build(),
            bank_soal_cache: Cache::builder()
                .max_capacity(500)
                .time_to_live(Duration::from_secs(600))
                .build(),
            live_presence: DashMap::new(),
            autosave_tx,
        })
    }

    pub async fn get_settings(&self) -> Arc<HashMap<String, String>> {
        if let Some(map) = self.settings_cache.get("all").await {
            return map;
        }
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT kunci, nilai FROM pengaturan_sekolah")
                .fetch_all(&self.db)
                .await
                .unwrap_or_default();
        let mut map: HashMap<String, String> = rows.into_iter().collect();
        map.entry("nama_sekolah".into())
            .or_insert_with(|| "SMAN BENLUTU".into());
        map.entry("tahun_pelajaran_aktif".into())
            .or_insert_with(|| "2026/2027 Ganjil".into());
        let arc = Arc::new(map);
        self.settings_cache.insert("all".into(), arc.clone()).await;
        arc
    }

    pub async fn invalidate_settings(&self) {
        self.settings_cache.invalidate("all").await;
    }

    pub async fn invalidate_bank_cache(&self, bank_soal_id: u64) {
        self.bank_soal_cache.invalidate(&bank_soal_id).await;
    }

    pub async fn get_cached_bank_soal(&self, bank_soal_id: u64) -> Arc<Vec<CachedSoalItem>> {
        if let Some(items) = self.bank_soal_cache.get(&bank_soal_id).await {
            return items;
        }
        let rows: Vec<(u64, i32, String, f64, String, String, String, String)> = sqlx::query_as(
            "SELECT id, nomor_urut, CAST(tipe_soal AS CHAR), bobot, pertanyaan, opsi_json, kunci_jawaban, media_url
             FROM soal
             WHERE bank_soal_id = ? AND status_aktif = 1
             ORDER BY nomor_urut ASC, id ASC",
        )
        .bind(bank_soal_id)
        .fetch_all(&self.db)
        .await
        .unwrap_or_default();

        let items: Vec<CachedSoalItem> = rows
            .into_iter()
            .map(
                |(id, nomor_urut, tipe_soal, bobot, pertanyaan, opsi_json, kunci_jawaban, media_url)| {
                    CachedSoalItem {
                        id,
                        nomor_urut,
                        tipe_soal,
                        bobot,
                        pertanyaan,
                        opsi_json,
                        kunci_jawaban,
                        media_url,
                    }
                },
            )
            .collect();
        let arc = Arc::new(items);
        self.bank_soal_cache.insert(bank_soal_id, arc.clone()).await;
        arc
    }

    pub async fn catat_log(
        &self,
        user: Option<&SessionUser>,
        aksi: &str,
        entitas: &str,
        keterangan: &str,
        ip: &str,
    ) {
        let uid = user.map(|u| u.id);
        let uname = user.map(|u| u.nama_pengguna.as_str()).unwrap_or("sistem");
        let peran = user.map(|u| u.peran.as_str()).unwrap_or("sistem");
        let _ = sqlx::query(
            "INSERT INTO log_aktivitas (pengguna_id, nama_pengguna, peran, aksi, entitas, keterangan, alamat_ip)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(uid)
        .bind(uname)
        .bind(peran)
        .bind(aksi)
        .bind(entitas)
        .bind(keterangan)
        .bind(ip)
        .execute(&self.db)
        .await;
    }
}

/// Worker latar belakang yang menggabungkan (coalesce) ribuan autosave jawaban siswa per detik
/// menjadi batch multi-row `INSERT ... ON DUPLICATE KEY UPDATE` setiap 200 ms atau tiap 200 item!
pub fn spawn_autosave_worker(db: MySqlPool) -> mpsc::Sender<AutosaveJawaban> {
    let (tx, mut rx) = mpsc::channel::<AutosaveJawaban>(16_384);
    tokio::spawn(async move {
        let mut buffer: HashMap<(u64, u64), AutosaveJawaban> = HashMap::with_capacity(512);
        let mut ticker = tokio::time::interval(Duration::from_millis(200));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                maybe_item = rx.recv() => {
                    match maybe_item {
                        Some(item) => {
                            buffer.insert((item.peserta_ujian_id, item.soal_id), item);
                            if buffer.len() >= 250 {
                                flush_batch(&db, &mut buffer).await;
                            }
                        }
                        None => {
                            if !buffer.is_empty() {
                                flush_batch(&db, &mut buffer).await;
                            }
                            break;
                        }
                    }
                }
                _ = ticker.tick() => {
                    if !buffer.is_empty() {
                        flush_batch(&db, &mut buffer).await;
                    }
                }
            }
        }
    });
    tx
}

async fn flush_batch(db: &MySqlPool, buffer: &mut HashMap<(u64, u64), AutosaveJawaban>) {
    if buffer.is_empty() {
        return;
    }
    let items: Vec<AutosaveJawaban> = buffer.drain().map(|(_, v)| v).collect();
    for chunk in items.chunks(200) {
        let mut qb = sqlx::QueryBuilder::new(
            "INSERT INTO jawaban_peserta (peserta_ujian_id, soal_id, jawaban, ragu_ragu) ",
        );
        qb.push_values(chunk, |mut b, it| {
            b.push_bind(it.peserta_ujian_id)
                .push_bind(it.soal_id)
                .push_bind(&it.jawaban)
                .push_bind(if it.ragu_ragu { 1i8 } else { 0i8 });
        });
        qb.push(
            " ON DUPLICATE KEY UPDATE jawaban = VALUES(jawaban), ragu_ragu = VALUES(ragu_ragu), diperbarui_pada = NOW()",
        );
        if let Err(e) = qb.build().execute(db).await {
            tracing::error!("gagal batch upsert jawaban_peserta: {e}");
        }
    }
}
