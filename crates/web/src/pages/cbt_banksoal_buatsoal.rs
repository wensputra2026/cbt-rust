use crate::api::{api_delete, api_get, api_post};
use crate::components::search_select::{SearchSelect, SelectOption};
use crate::pages::cbt_banksoal_helpers::{
    html_has_content, is_soal_complete, jenis_label, jodohkan_has_links, normalize_soal_html,
    parse_jodohkan, parse_pg_kompleks_jawaban, parse_pg_kompleks_opsi, serialize_jodohkan,
    serialize_pg_kompleks_jawaban, serialize_pg_kompleks_opsi, InlineRichCell, ParsedJodohkan,
    RichHtmlEditor,
};
use crate::state::AppContext;
use cbt_shared::cbt::{
    BankDetailPayload, SaveSoalRequest, SoalItem, TambahSoalRequest, TambahSoalResult,
};
use cbt_shared::kurmer_ai::{
    AiQuestionDraftItem, GenerateAiQuestionsRequest, TpKurmerPayload, TujuanPembelajaranItem,
};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use leptos_router::NavigateOptions;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::HtmlInputElement;

#[component]
pub fn CbtBuatSoalPage() -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let params = use_params_map();
    let query = use_query_map();
    let navigate = use_navigate();

    let id_bank = Memo::new(move |_| {
        params
            .get()
            .get("id_bank")
            .and_then(|s| s.parse::<i32>().ok())
            .unwrap_or(0)
    });

    // Paritas Cbtbanksoal::buatsoal — `tab` menimpa `jns`, default 1; `no` default 1
    let active_jenis = Memo::new(move |_| {
        let q = query.get();
        let raw = q.get("tab").or_else(|| q.get("jns"));
        raw.and_then(|s| s.parse::<i32>().ok())
            .filter(|&j| (1..=5).contains(&j))
            .unwrap_or(1)
    });
    let active_no = Memo::new(move |_| {
        query
            .get()
            .get("no")
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|&n| n >= 1)
            .unwrap_or(1)
    });

    let detail = RwSignal::new(Option::<BankDetailPayload>::None);
    let detail_rev = RwSignal::new(0u32);
    let loading = RwSignal::new(true);
    let saving = RwSignal::new(false);
    let adding = RwSignal::new(false);
    let msg = RwSignal::new(Option::<(bool, String)>::None);
    let reload = RwSignal::new(0u32);
    let show_num_grid = RwSignal::new(true);
    let confirm_delete = RwSignal::new(false);

    // Editor form state (lokal agar tidak pernah kehilangan fokus saat mengetik)
    let loaded_key = RwSignal::new((0i32, 0i32, 0i32, 0u32));
    let cur_soal_id = RwSignal::new(Option::<i32>::None);
    let cur_tampilkan = RwSignal::new(0i32);
    let soal_html = RwSignal::new(String::new());

    // Type 1 (PG)
    let opsi_a = RwSignal::new(String::new());
    let opsi_b = RwSignal::new(String::new());
    let opsi_c = RwSignal::new(String::new());
    let opsi_d = RwSignal::new(String::new());
    let opsi_e = RwSignal::new(String::new());
    let jwb_pg = RwSignal::new(String::new());

    // Type 2 (PG Kompleks): (row_uid, html_sig, checked_sig)
    let next_uid = RwSignal::new(1u32);
    let pg2_rows = RwSignal::new(Vec::<(u32, RwSignal<String>, RwSignal<bool>)>::new());

    // Type 3 (Menjodohkan)
    let jod_model = RwSignal::new("1".to_string());
    let jod_type = RwSignal::new("2".to_string());
    let jod_cols = RwSignal::new(Vec::<(u32, RwSignal<String>)>::new());
    let jod_rows = RwSignal::new(Vec::<(u32, RwSignal<String>, RwSignal<Vec<bool>>)>::new());

    // Type 4 (Isian) & Type 5 (Esai)
    let jwb_isian = RwSignal::new(String::new());
    let jwb_esai = RwSignal::new(String::new());

    // Metadata Kurikulum Merdeka & Rubrik AI
    let tp_options = RwSignal::new(Vec::<TujuanPembelajaranItem>::new());
    let meta_tp_id = RwSignal::new(0i32);
    let meta_level_kog = RwSignal::new("MOTS_C3".to_string());
    let meta_skor_maks = RwSignal::new(String::new());
    let meta_scoring_mode = RwSignal::new("default".to_string());
    let meta_rubrik = RwSignal::new(String::new());
    let meta_penjelasan = RwSignal::new(String::new());

    // Modal Asisten AI langsung di halaman Buat/Edit Soal (semua 6 tipe soal)
    let show_ai_modal = RwSignal::new(false);
    let ai_busy = RwSignal::new(false);
    let ai_materi = RwSignal::new(String::new());
    let ai_sub_jns3 = RwSignal::new("benar_salah".to_string());
    let ai_filled = RwSignal::new(false);

    let csrf_sig = Signal::derive(move || ctx.csrf_token());

    let alloc_uid = move || -> u32 {
        let mut id = 1u32;
        next_uid.update(|n| {
            id = *n;
            *n = n.saturating_add(1);
        });
        id
    };

    // Fetch bank detail
    Effect::new(move |_| {
        let bid = id_bank.get();
        let _ = reload.get();
        if bid <= 0 {
            loading.set(false);
            return;
        }
        loading.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/cbt/bank/{bid}");
            match api_get::<BankDetailPayload>(&url).await {
                Ok(res) if res.success => {
                    let mapel_id = res.data.as_ref().and_then(|d| d.bank.bank_mapel_id).unwrap_or(0);
                    detail.set(res.data);
                    detail_rev.update(|r| *r += 1);
                    spawn_local(async move {
                        let tp_url = format!("/api/v1/kurmer/tp?id_mapel={mapel_id}");
                        if let Ok(tr) = api_get::<TpKurmerPayload>(&tp_url).await {
                            if tr.success {
                                if let Some(tp_p) = tr.data {
                                    tp_options.set(tp_p.tp_list);
                                }
                            }
                        }
                    });
                }
                Ok(res) => {
                    detail.set(None);
                    msg.set(Some((false, res.message)));
                }
                Err(e) => {
                    detail.set(None);
                    msg.set(Some((false, e)));
                }
            }
            loading.set(false);
        });
    });

    // Muat butir soal aktif ke form editor saat (id_bank, jenis, no, detail_rev) berubah
    Effect::new(move |_| {
        let bid = id_bank.get();
        let jns = active_jenis.get();
        let no = active_no.get();
        let rev = detail_rev.get();
        let Some(d) = detail.get() else { return };
        let key = (bid, jns, no, rev);
        if loaded_key.get_untracked() == key {
            return;
        }
        loaded_key.set(key);
        confirm_delete.set(false);
        ai_filled.set(false);

        let found: Option<&SoalItem> = d
            .soals
            .iter()
            .find(|s| s.jenis == jns && s.nomor_soal == no);

        if let Some(s) = found {
            cur_soal_id.set(Some(s.id_soal));
            cur_tampilkan.set(s.tampilkan);
            soal_html.set(normalize_soal_html(&s.soal));
            meta_tp_id.set(s.id_tp_kurmer.unwrap_or(0));
            meta_level_kog.set(
                s.level_kognitif
                    .clone()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "MOTS_C3".into()),
            );
            meta_skor_maks.set(
                s.skor_maksimal
                    .map(|v| format!("{v:.2}"))
                    .unwrap_or_default(),
            );
            meta_scoring_mode.set(
                s.scoring_mode
                    .clone()
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "default".into()),
            );
            meta_rubrik.set(s.rubrik_penilaian.clone().unwrap_or_default());
            meta_penjelasan.set(s.penjelasan_kunci.clone().unwrap_or_default());
            match jns {
                1 => {
                    opsi_a.set(normalize_soal_html(&s.opsi_a));
                    opsi_b.set(normalize_soal_html(&s.opsi_b));
                    opsi_c.set(normalize_soal_html(&s.opsi_c));
                    opsi_d.set(normalize_soal_html(&s.opsi_d));
                    opsi_e.set(normalize_soal_html(&s.opsi_e));
                    jwb_pg.set(s.jawaban.trim().to_ascii_lowercase());
                }
                2 => {
                    let parsed_opts = parse_pg_kompleks_opsi(&s.opsi_a);
                    let parsed_keys = parse_pg_kompleks_jawaban(&s.jawaban);
                    let mut rows = Vec::new();
                    if parsed_opts.is_empty() {
                        rows.push((alloc_uid(), RwSignal::new(String::new()), RwSignal::new(false)));
                    } else {
                        for (k, v) in parsed_opts {
                            let is_chk = parsed_keys.contains(&k);
                            rows.push((
                                alloc_uid(),
                                RwSignal::new(normalize_soal_html(&v)),
                                RwSignal::new(is_chk),
                            ));
                        }
                    }
                    pg2_rows.set(rows);
                }
                3 => {
                    let pj = parse_jodohkan(&s.jawaban);
                    jod_model.set(pj.model);
                    jod_type.set(pj.r#type);
                    let cols: Vec<(u32, RwSignal<String>)> = pj
                        .matrix
                        .first()
                        .map(|hdr| {
                            hdr.iter()
                                .skip(1)
                                .map(|c| (alloc_uid(), RwSignal::new(normalize_soal_html(c))))
                                .collect()
                        })
                        .unwrap_or_default();
                    let col_len = cols.len();
                    let rows: Vec<(u32, RwSignal<String>, RwSignal<Vec<bool>>)> = pj
                        .matrix
                        .iter()
                        .skip(1)
                        .map(|r| {
                            let lbl = r.first().map(|x| normalize_soal_html(x)).unwrap_or_default();
                            let mut flags: Vec<bool> = r
                                .iter()
                                .skip(1)
                                .map(|c| c.trim() == "1")
                                .collect();
                            flags.resize(col_len, false);
                            (alloc_uid(), RwSignal::new(lbl), RwSignal::new(flags))
                        })
                        .collect();
                    jod_cols.set(cols);
                    jod_rows.set(rows);
                }
                4 => {
                    jwb_isian.set(s.jawaban.trim().to_string());
                }
                _ => {
                    jwb_esai.set(normalize_soal_html(&s.jawaban));
                }
            }
        } else {
            cur_soal_id.set(None);
            cur_tampilkan.set(0);
            soal_html.set(String::new());
            opsi_a.set(String::new());
            opsi_b.set(String::new());
            opsi_c.set(String::new());
            opsi_d.set(String::new());
            opsi_e.set(String::new());
            jwb_pg.set(String::new());
            pg2_rows.set(vec![(
                alloc_uid(),
                RwSignal::new(String::new()),
                RwSignal::new(false),
            )]);
            let def = ParsedJodohkan::default();
            jod_model.set(def.model);
            jod_type.set(def.r#type);
            jod_cols.set(vec![
                (alloc_uid(), RwSignal::new("Kolom 1".into())),
                (alloc_uid(), RwSignal::new("Kolom 2".into())),
            ]);
            jod_rows.set(vec![
                (alloc_uid(), RwSignal::new("Baris 1".into()), RwSignal::new(vec![true, false])),
                (alloc_uid(), RwSignal::new("Baris 2".into()), RwSignal::new(vec![false, true])),
            ]);
            jwb_isian.set(String::new());
            jwb_esai.set(String::new());
            meta_tp_id.set(0);
            meta_level_kog.set("MOTS_C3".into());
            meta_skor_maks.set(String::new());
            meta_scoring_mode.set("default".into());
            meta_rubrik.set(String::new());
            meta_penjelasan.set(String::new());
        }
    });

    let go_soal = Callback::new(move |(jns, no): (i32, i32)| {
        let bid = id_bank.get_untracked();
        msg.set(None);
        let url = format!("/cbtbanksoal/buatsoal/{bid}?no={no}&jns={jns}");
        navigate(
            &url,
            NavigateOptions {
                replace: true,
                ..Default::default()
            },
        );
    });

    let on_tambah_soal = Callback::new(move |jenis: i32| {
        let bid = id_bank.get_untracked();
        let csrf = ctx.csrf_token();
        adding.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/cbt/bank/{bid}/tambah-soal");
            match api_post::<_, TambahSoalResult>(
                &url,
                &TambahSoalRequest { jenis },
                csrf.as_deref(),
            )
            .await
            {
                Ok(res) if res.success => {
                    if let Some(created) = res.data {
                        msg.set(Some((
                            true,
                            format!(
                                "Slot soal {} nomor {} ditambahkan.",
                                jenis_label(jenis),
                                created.nomor_soal
                            ),
                        )));
                        reload.update(|n| *n += 1);
                        go_soal.run((created.jenis, created.nomor_soal));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            adding.set(false);
        });
    });

    let on_save_soal = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let bid = id_bank.get_untracked();
        let jns = active_jenis.get_untracked();
        let no = active_no.get_untracked();
        let bank_opsi = detail
            .get_untracked()
            .map(|d| d.bank.opsi)
            .unwrap_or(5)
            .clamp(2, 5);

        let soal_val = soal_html.get_untracked();
        if !html_has_content(&soal_val) {
            msg.set(Some((false, "Teks/gambar SOAL tidak boleh kosong.".into())));
            return;
        }

        let (mut oa, mut ob, mut oc, mut od, mut oe) = (
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        );
        let jawaban_val: String;

        match jns {
            1 => {
                oa = opsi_a.get_untracked();
                ob = opsi_b.get_untracked();
                oc = opsi_c.get_untracked();
                od = if bank_opsi >= 4 { opsi_d.get_untracked() } else { String::new() };
                oe = if bank_opsi >= 5 { opsi_e.get_untracked() } else { String::new() };
                let req_opts = [&oa, &ob, &oc, &od, &oe];
                if req_opts.iter().take(bank_opsi as usize).any(|o| !html_has_content(o)) {
                    msg.set(Some((false, "Semua pilihan jawaban PG sesuai jumlah opsi bank wajib diisi.".into())));
                    return;
                }
                let ans = jwb_pg.get_untracked().trim().to_ascii_uppercase();
                if !matches!(ans.as_str(), "A" | "B" | "C" | "D" | "E") {
                    msg.set(Some((false, "Pilih Kunci Jawaban Benar (A–E) terlebih dahulu.".into())));
                    return;
                }
                jawaban_val = ans;
            }
            2 => {
                let rows = pg2_rows.get_untracked();
                let mut pairs: Vec<(String, String)> = Vec::new();
                let mut keys: Vec<String> = Vec::new();
                for (idx, (_, txt_sig, chk_sig)) in rows.iter().enumerate() {
                    let letter = ((b'a' + (idx as u8)) as char).to_string();
                    let html = txt_sig.get_untracked();
                    if !html_has_content(&html) {
                        msg.set(Some((false, format!("Opsi jawaban {} pada PG Kompleks tidak boleh kosong.", letter.to_ascii_uppercase()))));
                        return;
                    }
                    pairs.push((letter.clone(), html));
                    if chk_sig.get_untracked() {
                        keys.push(letter);
                    }
                }
                if pairs.is_empty() || keys.is_empty() {
                    msg.set(Some((false, "PG Kompleks wajib memiliki minimal 1 opsi dan 1 kunci jawaban benar yang dicentang.".into())));
                    return;
                }
                oa = serialize_pg_kompleks_opsi(&pairs);
                jawaban_val = serialize_pg_kompleks_jawaban(&keys);
            }
            3 => {
                let cols = jod_cols.get_untracked();
                let rows = jod_rows.get_untracked();
                if cols.is_empty() || rows.is_empty() {
                    msg.set(Some((false, "Tabel Menjodohkan wajib memiliki minimal 1 baris dan 1 kolom.".into())));
                    return;
                }
                let mut matrix: Vec<Vec<String>> = Vec::with_capacity(rows.len() + 1);
                let mut header = Vec::with_capacity(cols.len() + 1);
                header.push("#".into());
                for (_, cs) in &cols {
                    header.push(cs.get_untracked());
                }
                matrix.push(header);
                for (_, rs, flags_sig) in &rows {
                    let flags = flags_sig.get_untracked();
                    let mut mrow = Vec::with_capacity(cols.len() + 1);
                    mrow.push(rs.get_untracked());
                    for ci in 0..cols.len() {
                        let on = flags.get(ci).copied().unwrap_or(false);
                        mrow.push(if on { "1".into() } else { "0".into() });
                    }
                    matrix.push(mrow);
                }
                let parsed = ParsedJodohkan {
                    model: jod_model.get_untracked(),
                    r#type: jod_type.get_untracked(),
                    matrix,
                };
                if !jodohkan_has_links(&parsed) {
                    msg.set(Some((false, "Centang minimal satu pasangan jawaban benar pada tabel Menjodohkan.".into())));
                    return;
                }
                jawaban_val = serialize_jodohkan(&parsed);
            }
            4 => {
                let ans = jwb_isian.get_untracked().trim().to_string();
                if ans.is_empty() {
                    msg.set(Some((false, "Jawaban Benar Isian Singkat tidak boleh kosong.".into())));
                    return;
                }
                jawaban_val = ans;
            }
            _ => {
                let ans = jwb_esai.get_untracked();
                if !html_has_content(&ans) {
                    msg.set(Some((false, "Kunci jawaban / pedoman Essai tidak boleh kosong.".into())));
                    return;
                }
                jawaban_val = ans;
            }
        }

        let csrf = ctx.csrf_token();
        let req = SaveSoalRequest {
            id_soal: cur_soal_id.get_untracked(),
            bank_id: bid,
            jenis: jns,
            nomor_soal: no,
            soal: soal_val,
            opsi_a: oa,
            opsi_b: ob,
            opsi_c: oc,
            opsi_d: od,
            opsi_e: oe,
            jawaban: jawaban_val,
            tampilkan: cur_tampilkan.get_untracked(),
            preserve_tampilkan: cur_soal_id.get_untracked().is_some(),
            id_tp_kurmer: {
                let v = meta_tp_id.get_untracked();
                if v > 0 { Some(v) } else { None }
            },
            level_kognitif: Some(meta_level_kog.get_untracked()),
            skor_maksimal: meta_skor_maks
                .get_untracked()
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| *v > 0.0),
            scoring_mode: Some(meta_scoring_mode.get_untracked()),
            rubrik_penilaian: {
                let r = meta_rubrik.get_untracked();
                if r.trim().is_empty() { None } else { Some(r) }
            },
            penjelasan_kunci: {
                let p = meta_penjelasan.get_untracked();
                if p.trim().is_empty() { None } else { Some(p) }
            },
        };

        saving.set(true);
        spawn_local(async move {
            match api_post::<_, i32>("/api/v1/cbt/soal", &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    if let Some(saved_id) = res.data {
                        cur_soal_id.set(Some(saved_id));
                    }
                    msg.set(Some((true, format!("Soal {} nomor {} berhasil disimpan.", jenis_label(jns), no))));
                    reload.update(|n| *n += 1);
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            saving.set(false);
        });
    };

    let on_ai_assist_submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let bid = id_bank.get_untracked();
        let jns = active_jenis.get_untracked();
        let sub3 = ai_sub_jns3.get_untracked();
        let tp_val = meta_tp_id.get_untracked();
        let req = GenerateAiQuestionsRequest {
            id_tp_kurmer: if tp_val > 0 { Some(tp_val) } else { None },
            materi_stimulus: ai_materi.get_untracked(),
            level_kognitif: meta_level_kog.get_untracked(),
            jml_pg: if jns == 1 { 1 } else { 0 },
            jml_kompleks: if jns == 2 { 1 } else { 0 },
            jml_jodohkan: if jns == 3 && sub3 == "jodohkan" { 1 } else { 0 },
            jml_benar_salah: if jns == 3 && sub3 != "jodohkan" { 1 } else { 0 },
            jml_isian: if jns == 4 { 1 } else { 0 },
            jml_esai: if jns == 5 { 1 } else { 0 },
        };
        let csrf = ctx.csrf_token();
        ai_busy.set(true);
        spawn_local(async move {
            let url = format!("/api/v1/ai/bank/{bid}/assist-one");
            match api_post::<_, AiQuestionDraftItem>(&url, &req, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    if let Some(d) = res.data {
                        soal_html.set(normalize_soal_html(&d.soal_html));
                        if let Some(tp_id) = d.id_tp_kurmer {
                            meta_tp_id.set(tp_id);
                        }
                        if !d.level_kognitif.trim().is_empty() {
                            meta_level_kog.set(d.level_kognitif.clone());
                        }
                        if d.saran_skor_maks > 0.0 {
                            meta_skor_maks.set(format!("{:.2}", d.saran_skor_maks));
                        }
                        if d.sub_tipe.as_deref() == Some("benar_salah") {
                            meta_scoring_mode.set("bs_per_row".into());
                        }
                        meta_rubrik.set(d.rubrik_penilaian.clone().unwrap_or_default());
                        meta_penjelasan.set(d.penjelasan_kunci.clone().unwrap_or_default());

                        match jns {
                            1 => {
                                opsi_a.set(normalize_soal_html(&d.opsi_a));
                                opsi_b.set(normalize_soal_html(&d.opsi_b));
                                opsi_c.set(normalize_soal_html(&d.opsi_c));
                                opsi_d.set(normalize_soal_html(&d.opsi_d));
                                opsi_e.set(normalize_soal_html(&d.opsi_e));
                                jwb_pg.set(d.jawaban_json.trim().to_ascii_lowercase());
                            }
                            2 => {
                                let parsed_opts = parse_pg_kompleks_opsi(&d.opsi_a);
                                let parsed_keys = parse_pg_kompleks_jawaban(&d.jawaban_json);
                                let mut rows = Vec::new();
                                for (k, v) in parsed_opts {
                                    let is_chk = parsed_keys.contains(&k);
                                    rows.push((
                                        alloc_uid(),
                                        RwSignal::new(normalize_soal_html(&v)),
                                        RwSignal::new(is_chk),
                                    ));
                                }
                                if !rows.is_empty() {
                                    pg2_rows.set(rows);
                                }
                            }
                            3 => {
                                let pj = parse_jodohkan(&d.jawaban_json);
                                jod_model.set(pj.model);
                                jod_type.set(pj.r#type);
                                let cols: Vec<(u32, RwSignal<String>)> = pj
                                    .matrix
                                    .first()
                                    .map(|hdr| {
                                        hdr.iter()
                                            .skip(1)
                                            .map(|c| (alloc_uid(), RwSignal::new(normalize_soal_html(c))))
                                            .collect()
                                    })
                                    .unwrap_or_default();
                                let col_len = cols.len();
                                let rows: Vec<(u32, RwSignal<String>, RwSignal<Vec<bool>>)> = pj
                                    .matrix
                                    .iter()
                                    .skip(1)
                                    .map(|r| {
                                        let lbl = r.first().map(|x| normalize_soal_html(x)).unwrap_or_default();
                                        let mut flags: Vec<bool> = r
                                            .iter()
                                            .skip(1)
                                            .map(|c| c.trim() == "1")
                                            .collect();
                                        flags.resize(col_len, false);
                                        (alloc_uid(), RwSignal::new(lbl), RwSignal::new(flags))
                                    })
                                    .collect();
                                jod_cols.set(cols);
                                jod_rows.set(rows);
                            }
                            4 => {
                                jwb_isian.set(d.jawaban_json.trim().to_string());
                            }
                            _ => {
                                jwb_esai.set(normalize_soal_html(&d.jawaban_json));
                            }
                        }

                        ai_filled.set(true);
                        show_ai_modal.set(false);
                        msg.set(Some((true, res.message)));
                    }
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
            ai_busy.set(false);
        });
    };

    let on_delete_current = Callback::new(move |_: ()| {
        let Some(sid) = cur_soal_id.get_untracked() else { return };
        let jns = active_jenis.get_untracked();
        let no = active_no.get_untracked();
        let csrf = ctx.csrf_token();
        confirm_delete.set(false);
        spawn_local(async move {
            let url = format!("/api/v1/cbt/soal/{sid}");
            match api_delete::<()>(&url, csrf.as_deref()).await {
                Ok(res) if res.success => {
                    msg.set(Some((
                        true,
                        format!(
                            "Soal nomor {} dihapus dan nomor soal diurutkan ulang.",
                            no
                        ),
                    )));
                    reload.update(|n| *n += 1);
                    go_soal.run((jns, (no - 1).max(1)));
                }
                Ok(res) => msg.set(Some((false, res.message))),
                Err(e) => msg.set(Some((false, e))),
            }
        });
    });

    view! {
        <div class="buatsoal-wrap">
            // Header Ringkasan Bank Soal (paritas soal.php:51-73)
            <div class="card" style="margin-bottom:0.85rem;">
                <div class="card-header blue" style="flex-wrap:wrap; gap:0.6rem;">
                    <div>
                        <div style="font-weight:700; font-size:1.05rem;">"Buat / Edit Soal"</div>
                        <div style="font-size:0.8rem; opacity:0.92;">
                            {move || detail.get().map(|d| format!(
                                "Bank Soal: {} ({}) | PG: {}, PGK: {}, Jodohkan: {}, Isian: {}, Essai: {}",
                                d.bank.bank_kode, d.bank.nama_mapel,
                                d.bank.tampil_pg, d.bank.tampil_kompleks, d.bank.tampil_jodohkan,
                                d.bank.tampil_isian, d.bank.tampil_esai
                            )).unwrap_or_else(|| "Memuat informasi bank soal...".into())}
                        </div>
                    </div>
                    <div style="display:flex; gap:0.45rem; flex-wrap:wrap;">
                        <A
                            href=move || format!("/cbtbanksoal/detail/{}", id_bank.get())
                            attr:class="btn btn-sm btn-outline"
                            attr:style="background:#fff; color:#1e293b;"
                        >"← Kembali ke Detail"</A>
                        <A
                            href="/cbtbanksoal"
                            attr:class="btn btn-sm btn-outline"
                            attr:style="background:#fff; color:#475569;"
                        >"Daftar Bank"</A>
                    </div>
                </div>
            </div>

            {move || msg.get().map(|(ok, m)| {
                let cls = if ok { "alert alert-ok" } else { "alert alert-error" };
                view! {
                    <div class=cls style="display:flex; justify-content:space-between; align-items:center; gap:0.5rem;">
                        <span>{m}</span>
                        <button type="button" class="btn btn-sm btn-outline" on:click=move |_| msg.set(None)>"×"</button>
                    </div>
                }
            })}

            // Sticky Navigasi Jenis + Grid Nomor Soal (paritas soal.php:137-308)
            {move || {
                let Some(d) = detail.get() else {
                    return if loading.get() {
                        view! { <div class="alert alert-info">"Memuat bank soal..."</div> }.into_any()
                    } else {
                        view! { <div class="alert alert-error">"Bank soal tidak ditemukan atau akses ditolak."</div> }.into_any()
                    };
                };

                let jns = active_jenis.get();
                let no = active_no.get();
                let bank_opsi = d.bank.opsi;
                let targets = [
                    d.bank.tampil_pg,
                    d.bank.tampil_kompleks,
                    d.bank.tampil_jodohkan,
                    d.bank.tampil_isian,
                    d.bank.tampil_esai,
                ];
                let tab_soals: Vec<SoalItem> = d
                    .soals
                    .iter()
                    .filter(|s| s.jenis == jns)
                    .cloned()
                    .collect();
                let max_no = tab_soals
                    .iter()
                    .map(|s| s.nomor_soal)
                    .max()
                    .unwrap_or(0)
                    .max(tab_soals.len() as i32);
                let target_cur = targets[(jns - 1) as usize];

                view! {
                    <div class="card soal-nav-sticky" style="margin-bottom:0.95rem;">
                        <div class="soal-nav-top">
                            <div class="detail-type-tabs" style="margin:0;">
                                {(1..=5).map(|t| {
                                    let is_act = jns == t;
                                    let count_t = d.soals.iter().filter(|s| s.jenis == t).count();
                                    view! {
                                        <button
                                            type="button"
                                            class={if is_act { "detail-type-tab active" } else { "detail-type-tab" }}
                                            on:click=move |_| go_soal.run((t, 1))
                                        >
                                            <span>{jenis_label(t)}</span>
                                            <span class="detail-tab-count">{count_t}</span>
                                        </button>
                                    }
                                }).collect_view()}
                            </div>
                            <div style="display:flex; align-items:center; gap:0.4rem;">
                                <span class="badge badge-blue" style="font-size:0.8rem; padding:0.35rem 0.7rem;">
                                    {if max_no > 0 { format!("No. {no} / {max_no}") } else { "Belum ada".into() }}
                                </span>
                                <button
                                    type="button"
                                    class="btn btn-sm btn-outline"
                                    title="Soal Sebelumnya"
                                    disabled={no <= 1}
                                    on:click=move |_| {
                                        if no > 1 { go_soal.run((jns, no - 1)); }
                                    }
                                >"‹"</button>
                                <button
                                    type="button"
                                    class="btn btn-sm btn-outline"
                                    title="Soal Berikutnya"
                                    disabled={max_no == 0 || no >= max_no}
                                    on:click=move |_| {
                                        if no < max_no { go_soal.run((jns, no + 1)); }
                                    }
                                >"›"</button>
                                <button
                                    type="button"
                                    class="btn btn-sm btn-outline"
                                    title="Tampilkan / Sembunyikan Daftar Nomor"
                                    on:click=move |_| show_num_grid.update(|v| *v = !*v)
                                >{move || if show_num_grid.get() { "⊟ Nomor" } else { "⊞ Nomor" }}</button>
                            </div>
                        </div>

                        <div
                            class="card-body"
                            style="padding:0.75rem 1rem;"
                            style:display=move || if show_num_grid.get() { "block" } else { "none" }
                        >
                            <div style="display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:0.5rem; margin-bottom:0.6rem;">
                                <div class="alert alert-ok" style="margin:0; padding:0.35rem 0.75rem; font-size:0.8rem;">
                                    {format!("{} — target: {} soal, tersedia: {} soal", jenis_label(jns), target_cur, max_no)}
                                </div>
                                <button
                                    type="button"
                                    class="btn btn-sm btn-primary"
                                    disabled=move || adding.get()
                                    on:click=move |_| on_tambah_soal.run(jns)
                                >{move || if adding.get() { "Menambah...".to_string() } else { format!("+ Tambah {}", jenis_label(jns)) }}</button>
                            </div>
                            <div class="buatsoal-num-grid">
                                {(1..=max_no).map(|n| {
                                    let item = tab_soals.iter().find(|s| s.nomor_soal == n);
                                    let complete = item.map(|s| is_soal_complete(s, bank_opsi)).unwrap_or(false);
                                    let is_cur = n == no;
                                    let tone = if !complete {
                                        "incomplete"
                                    } else if jns == 1 || jns == 2 {
                                        "ok-green"
                                    } else {
                                        "ok-blue"
                                    };
                                    let cls = if is_cur {
                                        format!("buatsoal-pill {tone} active")
                                    } else {
                                        format!("buatsoal-pill {tone}")
                                    };
                                    view! {
                                        <button
                                            type="button"
                                            class=cls
                                            on:click=move |_| go_soal.run((jns, n))
                                        >{n}</button>
                                    }
                                }).collect_view()}
                            </div>
                        </div>
                    </div>
                }.into_any()
            }}

            // Area Editor Utama (paritas soal.php:317-423)
            {move || {
                let Some(d) = detail.get() else { return view! { <div /> }.into_any(); };
                let jns = active_jenis.get();
                let no = active_no.get();
                let bank_opsi = d.bank.opsi.clamp(2, 5);
                let total_siswa = d.total_siswa;
                let has_any_in_type = d.soals.iter().any(|s| s.jenis == jns);

                if !has_any_in_type && !ai_filled.get() {
                    return view! {
                        <div class="card">
                            <div class="card-body">
                                <div class="empty-soal-box">
                                    <p style="font-weight:600;">{format!("Belum ada soal untuk jenis {}.", jenis_label(jns))}</p>
                                    <p style="font-size:0.84rem; color:var(--muted);">"Tambahkan slot nomor 1 secara manual atau minta AI menyusun draf langsung ke form editor."</p>
                                    <div style="display:flex; gap:0.5rem; justify-content:center; flex-wrap:wrap;">
                                        <button
                                            type="button"
                                            class="btn btn-primary"
                                            disabled=move || adding.get()
                                            on:click=move |_| on_tambah_soal.run(jns)
                                        >{format!("+ Tambah {} Nomor 1", jenis_label(jns))}</button>
                                        <button
                                            type="button"
                                            class="btn btn-outline"
                                            style="color:#7c3aed; border-color:#c4b5fd; background:#f5f3ff;"
                                            on:click=move |_| show_ai_modal.set(true)
                                        >{format!("✨ Buat {} No. 1 dengan AI", jenis_label(jns))}</button>
                                    </div>
                                </div>
                            </div>
                        </div>
                    }.into_any();
                }

                let editor_grid_cls = if jns == 3 { "buatsoal-editor-grid full" } else { "buatsoal-editor-grid" };

                view! {
                    <form on:submit=on_save_soal>
                        <div class="card">
                            <div class="card-header" style="display:flex; justify-content:space-between; align-items:center; flex-wrap:wrap; gap:0.6rem;">
                                <div style="display:flex; align-items:center; gap:0.6rem; flex-wrap:wrap;">
                                    <strong style="font-size:1rem;">{format!("Soal {} Nomor: {}", jenis_label(jns), no)}</strong>
                                    {move || match cur_soal_id.get() {
                                        Some(id) => view! { <span class="badge badge-blue">{format!("ID #{id}")}</span> }.into_any(),
                                        None => view! { <span class="badge badge-amber">"Slot Baru"</span> }.into_any(),
                                    }}
                                    {move || if cur_tampilkan.get() == 1 {
                                        view! { <span class="badge badge-green">"Tampil di Ujian"</span> }.into_any()
                                    } else {
                                        view! { <span class="badge badge-gray">"Cadangan (Belum Dipilih)"</span> }.into_any()
                                    }}
                                </div>
                                <div style="display:flex; align-items:center; gap:0.45rem; flex-wrap:wrap;">
                                    <button
                                        type="button"
                                        class="btn btn-sm btn-outline"
                                        style="color:#7c3aed; border-color:#c4b5fd; background:#f5f3ff;"
                                        on:click=move |_| show_ai_modal.set(true)
                                    >"✨ Buat dengan AI"</button>
                                    <button type="submit" class="btn btn-sm btn-primary" disabled=move || saving.get()>
                                        {move || if saving.get() { "Menyimpan..." } else { "💾 Simpan Soal" }}
                                    </button>
                                    {move || cur_soal_id.get().is_some().then(|| {
                                        if confirm_delete.get() {
                                            view! {
                                                <button type="button" class="btn btn-sm btn-danger" on:click=move |_| on_delete_current.run(())>"Ya, Hapus Soal Ini"</button>
                                                <button type="button" class="btn btn-sm btn-outline" on:click=move |_| confirm_delete.set(false)>"Batal"</button>
                                            }.into_any()
                                        } else {
                                            view! {
                                                <button
                                                    type="button"
                                                    class="btn btn-sm btn-danger"
                                                    disabled={total_siswa > 0}
                                                    title={if total_siswa > 0 { "Terkunci karena sudah dikerjakan siswa" } else { "Hapus butir soal ini" }}
                                                    on:click=move |_| confirm_delete.set(true)
                                                >"🗑 Hapus Soal"</button>
                                            }.into_any()
                                        }
                                    })}
                                </div>
                            </div>

                            <div class="card-body">
                                <div class=editor_grid_cls>
                                    // Kolom Kiri (atau Atas untuk Menjodohkan): Editor Soal
                                    <div>
                                        <RichHtmlEditor
                                            label="Pertanyaan / Soal".into()
                                            value=soal_html
                                            placeholder="Tulis teks soal di sini (mendukung format HTML, pangkat, tabel, dan unggah gambar/audio/video)..."
                                            rows=9
                                            csrf=csrf_sig
                                        />
                                    </div>

                                    // Kolom Kanan (atau Bawah untuk Menjodohkan): Editor Jawaban sesuai jenis 1..5
                                    <div>
                                        {match jns {
                                            1 => {
                                                let abjads: Vec<(&'static str, &'static str, RwSignal<String>)> = vec![
                                                    ("a", "A", opsi_a),
                                                    ("b", "B", opsi_b),
                                                    ("c", "C", opsi_c),
                                                    ("d", "D", opsi_d),
                                                    ("e", "E", opsi_e),
                                                ];
                                                let shown_opts: Vec<_> = abjads.into_iter().take(bank_opsi as usize).collect();
                                                let key_opts: Vec<(&'static str, &'static str)> = shown_opts.iter().map(|(lo, up, _)| (*lo, *up)).collect();
                                                view! {
                                                    <div style="display:grid; gap:0.8rem;">
                                                        {shown_opts.into_iter().map(|(_, up, sig)| view! {
                                                            <RichHtmlEditor
                                                                label=format!("Jawaban {up}")
                                                                value=sig
                                                                placeholder="Tulis pilihan jawaban di sini..."
                                                                rows=3
                                                                csrf=csrf_sig
                                                            />
                                                        }).collect_view()}
                                                        <div class="form-group" style="margin-top:0.25rem;">
                                                            <label><strong>"Jawaban Benar (Kunci PG)"</strong></label>
                                                            <SearchSelect
                                                                options=Signal::derive(move || {
                                                                    let mut opts = vec![SelectOption::new("", "-- Pilih Jawaban Benar --")];
                                                                    for (lo, up) in &key_opts {
                                                                        opts.push(SelectOption::new(*lo, *up));
                                                                    }
                                                                    opts
                                                                })
                                                                value=Signal::derive(move || jwb_pg.get())
                                                                on_change=Callback::new(move |v| jwb_pg.set(v))
                                                                placeholder="-- Pilih Jawaban Benar --"
                                                                search_placeholder="Cari kunci A-E..."
                                                            />
                                                        </div>
                                                    </div>
                                                }.into_any()
                                            }
                                            2 => {
                                                view! {
                                                    <div style="display:grid; gap:0.85rem;">
                                                        <div style="display:flex; justify-content:space-between; align-items:center;">
                                                            <strong>"Pilihan Jawaban Ganda Kompleks (Bisa Lebih Dari 1 Kunci)"</strong>
                                                            <button
                                                                type="button"
                                                                class="btn btn-sm btn-primary"
                                                                disabled={move || pg2_rows.get().len() >= 20}
                                                                on:click=move |_| {
                                                                    let uid = alloc_uid();
                                                                    pg2_rows.update(|list| {
                                                                        if list.len() < 20 {
                                                                            list.push((uid, RwSignal::new(String::new()), RwSignal::new(false)));
                                                                        }
                                                                    });
                                                                }
                                                            >"+ Tambah Jawaban"</button>
                                                        </div>
                                                        <For
                                                            each=move || pg2_rows.get()
                                                            key=|(uid, _, _)| *uid
                                                            children=move |(uid, txt_sig, chk_sig)| {
                                                                let letter_lbl = Memo::new(move |_| {
                                                                    let pos = pg2_rows.get().iter().position(|r| r.0 == uid).unwrap_or(0);
                                                                    ((b'A' + (pos as u8)) as char).to_string()
                                                                });
                                                                view! {
                                                                    <div class="pg2-option-card">
                                                                        <div class="pg2-option-head">
                                                                            <div style="display:flex; align-items:center; gap:0.5rem;">
                                                                                <button
                                                                                    type="button"
                                                                                    class="btn btn-sm btn-danger"
                                                                                    title="Hapus opsi ini"
                                                                                    disabled={move || pg2_rows.get().len() <= 1}
                                                                                    on:click=move |_| {
                                                                                        pg2_rows.update(|list| {
                                                                                            if list.len() > 1 {
                                                                                                list.retain(|r| r.0 != uid);
                                                                                            }
                                                                                        });
                                                                                    }
                                                                                >"🗑"</button>
                                                                                <strong>{move || format!("Jawaban {}", letter_lbl.get())}</strong>
                                                                            </div>
                                                                            <label class="checkbox-pill">
                                                                                <span>"Jawaban Benar"</span>
                                                                                <input
                                                                                    type="checkbox"
                                                                                    prop:checked=move || chk_sig.get()
                                                                                    on:change=move |ev| {
                                                                                        let c = ev.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()).map(|i| i.checked()).unwrap_or(false);
                                                                                        chk_sig.set(c);
                                                                                    }
                                                                                />
                                                                            </label>
                                                                        </div>
                                                                        <RichHtmlEditor
                                                                            label="Isi Opsi".into()
                                                                            value=txt_sig
                                                                            placeholder="Tulis teks opsi jawaban..."
                                                                            rows=3
                                                                            csrf=csrf_sig
                                                                        />
                                                                    </div>
                                                                }
                                                            }
                                                        />
                                                    </div>
                                                }.into_any()
                                            }
                                            3 => {
                                                view! {
                                                    <div class="jodoh-builder">
                                                        <div class="jodoh-toolbar">
                                                            <div style="display:flex; gap:0.75rem; flex-wrap:wrap; align-items:center;">
                                                                <div class="form-group" style="margin:0; min-width:220px;">
                                                                    <label style="font-size:0.76rem;">"Model Tampilan"</label>
                                                                    <SearchSelect
                                                                        options=Signal::derive(|| vec![
                                                                            SelectOption::new("1", "1 — List Tarik Garis / 1:1"),
                                                                            SelectOption::new("2", "2 — Matriks / Tabel Bebas"),
                                                                        ])
                                                                        value=Signal::derive(move || jod_model.get())
                                                                        on_change=Callback::new(move |v| jod_model.set(v))
                                                                        placeholder="Pilih Model"
                                                                    />
                                                                </div>
                                                                <div class="form-group" style="margin:0; min-width:260px;">
                                                                    <label style="font-size:0.76rem;">"Tipe Pasangan"</label>
                                                                    <SearchSelect
                                                                        options=Signal::derive(|| vec![
                                                                            SelectOption::new("1", "1 — Banyak pasangan per baris (Checkbox)"),
                                                                            SelectOption::new("2", "2 — Satu pasangan per baris (Radio)"),
                                                                        ])
                                                                        value=Signal::derive(move || jod_type.get())
                                                                        on_change=Callback::new(move |v| jod_type.set(v))
                                                                        placeholder="Pilih Tipe"
                                                                    />
                                                                </div>
                                                            </div>
                                                            <div style="display:flex; gap:0.45rem; flex-wrap:wrap;">
                                                                <button
                                                                    type="button"
                                                                    class="btn btn-sm btn-outline"
                                                                    disabled={move || jod_rows.get().len() >= 20}
                                                                    on:click=move |_| {
                                                                        let uid = alloc_uid();
                                                                        let col_n = jod_cols.get_untracked().len();
                                                                        jod_rows.update(|rs| {
                                                                            if rs.len() < 20 {
                                                                                let idx = rs.len() + 1;
                                                                                rs.push((uid, RwSignal::new(format!("Baris {idx}")), RwSignal::new(vec![false; col_n])));
                                                                            }
                                                                        });
                                                                    }
                                                                >"+ Tambah Baris"</button>
                                                                <button
                                                                    type="button"
                                                                    class="btn btn-sm btn-outline"
                                                                    disabled={move || jod_cols.get().len() >= 20}
                                                                    on:click=move |_| {
                                                                        let uid = alloc_uid();
                                                                        jod_cols.update(|cs| {
                                                                            if cs.len() < 20 {
                                                                                let idx = cs.len() + 1;
                                                                                cs.push((uid, RwSignal::new(format!("Kolom {idx}"))));
                                                                            }
                                                                        });
                                                                        let rows_now = jod_rows.get_untracked();
                                                                        for (_, _, flags) in rows_now {
                                                                            flags.update(|f| f.push(false));
                                                                        }
                                                                    }
                                                                >"+ Tambah Kolom"</button>
                                                            </div>
                                                        </div>

                                                        <div class="alert alert-info" style="margin:0.65rem 0; padding:0.5rem 0.8rem; font-size:0.8rem;">
                                                            "Centang kotak pertemuan antara Baris dan Kolom yang merupakan pasangan benar. Maksimal "
                                                            <strong>"20 KOLOM"</strong>" dan "<strong>"20 BARIS"</strong>"."
                                                        </div>

                                                        <div class="table-wrap">
                                                            <table class="tbl jodoh-edit-tbl">
                                                                <thead>
                                                                    <tr>
                                                                        <th style="min-width:200px;">"Pernyataan / Baris"</th>
                                                                        <For
                                                                            each=move || jod_cols.get()
                                                                            key=|(cid, _)| *cid
                                                                            children=move |(cid, col_sig)| {
                                                                                view! {
                                                                                    <th style="min-width:140px;">
                                                                                        <div style="display:flex; gap:0.25rem; align-items:center;">
                                                                                            <InlineRichCell value=col_sig placeholder="Nama kolom..." />
                                                                                            <button
                                                                                                type="button"
                                                                                                class="btn btn-sm btn-danger"
                                                                                                title="Hapus kolom"
                                                                                                disabled={move || jod_cols.get().len() <= 1}
                                                                                                on:click=move |_| {
                                                                                                    let cols_now = jod_cols.get_untracked();
                                                                                                    if cols_now.len() <= 1 { return; }
                                                                                                    if let Some(pos) = cols_now.iter().position(|c| c.0 == cid) {
                                                                                                        jod_cols.update(|cs| { cs.remove(pos); });
                                                                                                        for (_, _, flags) in jod_rows.get_untracked() {
                                                                                                            flags.update(|f| { if pos < f.len() { f.remove(pos); } });
                                                                                                        }
                                                                                                    }
                                                                                                }
                                                                                            >"×"</button>
                                                                                        </div>
                                                                                    </th>
                                                                                }
                                                                            }
                                                                        />
                                                                    </tr>
                                                                </thead>
                                                                <tbody>
                                                                    <For
                                                                        each=move || jod_rows.get()
                                                                        key=|(rid, _, _)| *rid
                                                                        children=move |(rid, row_sig, flags_sig)| {
                                                                            view! {
                                                                                <tr>
                                                                                    <td>
                                                                                        <div style="display:flex; gap:0.25rem; align-items:center;">
                                                                                            <InlineRichCell value=row_sig placeholder="Pernyataan baris..." />
                                                                                            <button
                                                                                                type="button"
                                                                                                class="btn btn-sm btn-danger"
                                                                                                title="Hapus baris"
                                                                                                disabled={move || jod_rows.get().len() <= 1}
                                                                                                on:click=move |_| {
                                                                                                    jod_rows.update(|rs| {
                                                                                                        if rs.len() > 1 {
                                                                                                            rs.retain(|r| r.0 != rid);
                                                                                                        }
                                                                                                    });
                                                                                                }
                                                                                            >"×"</button>
                                                                                        </div>
                                                                                    </td>
                                                                                    {move || {
                                                                                        let col_count = jod_cols.get().len();
                                                                                        let is_radio = jod_type.get() == "2";
                                                                                        let cur_flags = flags_sig.get();
                                                                                        (0..col_count).map(|ci| {
                                                                                            let checked = cur_flags.get(ci).copied().unwrap_or(false);
                                                                                            view! {
                                                                                                <td style="text-align:center;">
                                                                                                    <button
                                                                                                        type="button"
                                                                                                        class={if checked { "jodoh-cell-btn active" } else { "jodoh-cell-btn" }}
                                                                                                        on:click=move |_| {
                                                                                                            flags_sig.update(|f| {
                                                                                                                if f.len() < col_count { f.resize(col_count, false); }
                                                                                                                if is_radio {
                                                                                                                    for v in f.iter_mut() { *v = false; }
                                                                                                                    f[ci] = true;
                                                                                                                } else {
                                                                                                                    f[ci] = !f[ci];
                                                                                                                }
                                                                                                            });
                                                                                                        }
                                                                                                    >{if checked { "✓" } else { "" }}</button>
                                                                                                </td>
                                                                                            }
                                                                                        }).collect_view()
                                                                                    }}
                                                                                </tr>
                                                                            }
                                                                        }
                                                                    />
                                                                </tbody>
                                                            </table>
                                                        </div>
                                                    </div>
                                                }.into_any()
                                            }
                                            4 => {
                                                view! {
                                                    <div class="form-group">
                                                        <label><strong>"Jawaban Benar (Isian Singkat)"</strong></label>
                                                        <input
                                                            class="input"
                                                            placeholder="Tulis kunci jawaban singkat..."
                                                            prop:value=move || jwb_isian.get()
                                                            on:input=move |ev| jwb_isian.set(event_target_value(&ev))
                                                            required
                                                        />
                                                        <div style="font-size:0.78rem; color:var(--muted); margin-top:0.35rem;">
                                                            "Jawaban siswa dicocokkan tanpa membedakan huruf besar/kecil."
                                                        </div>
                                                    </div>
                                                }.into_any()
                                            }
                                            _ => {
                                                view! {
                                                    <RichHtmlEditor
                                                        label="Jawaban Benar / Pedoman Penskoran Essai".into()
                                                        value=jwb_esai
                                                        placeholder="Tulis pedoman jawaban uraian/essai (mendukung gambar/langkah penyelesaian)..."
                                                        rows=8
                                                        csrf=csrf_sig
                                                    />
                                                }.into_any()
                                            }
                                        }}
                                    </div>
                                </div>

                                // Panel Metadata Kurikulum Merdeka, Mode Skor & Rubrik AI Auto-Grading
                                <div class="card" style="margin-top:0.85rem; background:#f8fafc; border:1px solid #cbd5e1;">
                                    <div class="card-body" style="padding:0.85rem;">
                                        <div style="font-weight:700; font-size:0.88rem; margin-bottom:0.65rem; color:#1e3a8a;">
                                            "Metadata Kurikulum Merdeka & Rubrik Penskoran AI (Opsional)"
                                        </div>
                                        <div class="form-grid" style="margin-bottom:0.65rem;">
                                            <div class="form-group" style="margin:0;">
                                                <label>"Tujuan Pembelajaran (TP)"</label>
                                                <SearchSelect
                                                    options=Signal::derive(move || {
                                                        let mut opts = vec![SelectOption::new("0", "-- Belum Dipetakan --")];
                                                        opts.extend(tp_options.get().into_iter().map(|t| {
                                                            SelectOption::new(t.id_tp_kurmer.to_string(), format!("{} — {}", t.kode_tp, t.deskripsi_tp))
                                                        }));
                                                        opts
                                                    })
                                                    value=Signal::derive(move || meta_tp_id.get().to_string())
                                                    on_change=Callback::new(move |v: String| meta_tp_id.set(v.parse().unwrap_or(0)))
                                                    placeholder="-- Pilih TP --"
                                                    search_placeholder="Cari kode/deskripsi TP..."
                                                />
                                            </div>
                                            <div class="form-group" style="margin:0;">
                                                <label>"Level Kognitif"</label>
                                                <SearchSelect
                                                    options=Signal::derive(|| vec![
                                                        SelectOption::new("LOTS_C1", "LOTS C1 (Mengingat)"),
                                                        SelectOption::new("LOTS_C2", "LOTS C2 (Memahami)"),
                                                        SelectOption::new("MOTS_C3", "MOTS C3 (Menerapkan)"),
                                                        SelectOption::new("HOTS_C4", "HOTS C4 (Menganalisis)"),
                                                        SelectOption::new("HOTS_C5", "HOTS C5 (Mengevaluasi)"),
                                                        SelectOption::new("HOTS_C6", "HOTS C6 (Mencipta)"),
                                                    ])
                                                    value=Signal::derive(move || meta_level_kog.get())
                                                    on_change=Callback::new(move |v: String| meta_level_kog.set(v))
                                                    placeholder="Pilih Level"
                                                />
                                            </div>
                                            <div class="form-group" style="margin:0;">
                                                <label>"Mode Penskoran"</label>
                                                <SearchSelect
                                                    options=Signal::derive(|| vec![
                                                        SelectOption::new("default", "Otomatis (Adil per Baris BS / Parsial)"),
                                                        SelectOption::new("bs_per_row", "Benar/Salah per Baris (3/4 = 75%)"),
                                                        SelectOption::new("partial_penalty", "Parsial dengan Penalti Pilihan Salah"),
                                                        SelectOption::new("partial_proportional", "Parsial Proporsional (Tanpa Minus)"),
                                                        SelectOption::new("all_or_nothing", "All-or-Nothing (Harus Benar Semua)"),
                                                    ])
                                                    value=Signal::derive(move || meta_scoring_mode.get())
                                                    on_change=Callback::new(move |v: String| meta_scoring_mode.set(v))
                                                    placeholder="Mode Penskoran"
                                                />
                                            </div>
                                            <div class="form-group" style="margin:0;">
                                                <label>"Skor Maksimal Butir (kosongkan = bobot bank)"</label>
                                                <input class="input" type="number" step="0.5" min="0" placeholder="Otomatis dari bobot bank" prop:value=move || meta_skor_maks.get() on:input=move |ev| meta_skor_maks.set(event_target_value(&ev)) />
                                            </div>
                                        </div>
                                        <div class="form-grid">
                                            <div class="form-group" style="margin:0;">
                                                <label>"Rubrik Penilaian Esai / Uraian (Acuan AI Auto-Grading)"</label>
                                                <textarea class="input" rows="3" placeholder="Contoh: Skor penuh jika menyebut konsep A (40%), alasan B (40%), dan contoh nyata (20%)..." prop:value=move || meta_rubrik.get() on:input=move |ev| meta_rubrik.set(event_target_value(&ev))></textarea>
                                            </div>
                                            <div class="form-group" style="margin:0;">
                                                <label>"Pembahasan / Penjelasan Kunci"</label>
                                                <textarea class="input" rows="3" placeholder="Catatan singkat penjelasan kunci jawaban untuk review guru..." prop:value=move || meta_penjelasan.get() on:input=move |ev| meta_penjelasan.set(event_target_value(&ev))></textarea>
                                            </div>
                                        </div>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </form>
                }.into_any()
            }}

            // Modal Asisten AI Buat 1 Soal Langsung ke Form Editor (wajib periksa & klik Simpan Soal)
            <Show when=move || show_ai_modal.get()>
                <div
                    class="modal-overlay"
                    on:click=move |ev| {
                        if ev.target() == ev.current_target() {
                            show_ai_modal.set(false);
                        }
                    }
                >
                    <div class="modal-box" style="max-width:600px;">
                        <div class="modal-head">
                            <h3>{move || format!("✨ Buat Soal {} No. {} dengan AI", jenis_label(active_jenis.get()), active_no.get())}</h3>
                            <button type="button" class="btn btn-sm btn-outline" on:click=move |ev| {
                                ev.stop_propagation();
                                show_ai_modal.set(false);
                            }>"×"</button>
                        </div>
                        <form on:submit=on_ai_assist_submit>
                            <div class="modal-body" style="display:grid; gap:0.85rem;">
                                {move || msg.get().and_then(|(ok, m)| (!ok).then(|| view! {
                                    <div class="alert alert-error" style="margin:0; font-size:0.82rem;">{m}</div>
                                }))}
                                <div class="alert alert-ok" style="margin:0; background:#eff6ff; color:#1e3a8a; border-color:#93c5fd; font-size:0.8rem;">
                                    "Draf hasil AI akan diisikan ke form editor di halaman ini dan BELUM tersimpan ke database. Anda wajib memeriksa/mengedit isi, opsi, kunci, dan rubrik lalu menekan tombol '💾 Simpan Soal'."
                                </div>
                                {move || (active_jenis.get() == 3).then(|| view! {
                                    <div class="form-group" style="margin:0;">
                                        <label>"Sub-Tipe Soal (Jenis 3)"</label>
                                        <SearchSelect
                                            options=Signal::derive(|| vec![
                                                SelectOption::new("benar_salah", "Benar / Salah Majemuk (1 pilihan per baris)"),
                                                SelectOption::new("jodohkan", "Menjodohkan (Pasangan Kiri ↔ Kanan)"),
                                            ])
                                            value=Signal::derive(move || ai_sub_jns3.get())
                                            on_change=Callback::new(move |v: String| ai_sub_jns3.set(v))
                                            placeholder="Pilih Sub-Tipe"
                                        />
                                    </div>
                                })}
                                <div class="form-grid">
                                    <div class="form-group" style="margin:0;">
                                        <label>"Tujuan Pembelajaran (TP)"</label>
                                        <SearchSelect
                                            options=Signal::derive(move || {
                                                let mut opts = vec![SelectOption::new("0", "-- Tanpa TP khusus (opsional) --")];
                                                opts.extend(tp_options.get().into_iter().map(|t| {
                                                    SelectOption::new(t.id_tp_kurmer.to_string(), format!("{} — {}", t.kode_tp, t.deskripsi_tp))
                                                }));
                                                opts
                                            })
                                            value=Signal::derive(move || meta_tp_id.get().to_string())
                                            on_change=Callback::new(move |v: String| meta_tp_id.set(v.parse().unwrap_or(0)))
                                            placeholder="-- Pilih TP --"
                                            search_placeholder="Cari kode/deskripsi TP..."
                                        />
                                    </div>
                                    <div class="form-group" style="margin:0;">
                                        <label>"Level Kognitif"</label>
                                        <SearchSelect
                                            options=Signal::derive(|| vec![
                                                SelectOption::new("LOTS_C1", "LOTS C1 (Mengingat)"),
                                                SelectOption::new("LOTS_C2", "LOTS C2 (Memahami)"),
                                                SelectOption::new("MOTS_C3", "MOTS C3 (Menerapkan)"),
                                                SelectOption::new("HOTS_C4", "HOTS C4 (Menganalisis)"),
                                                SelectOption::new("HOTS_C5", "HOTS C5 (Mengevaluasi)"),
                                                SelectOption::new("HOTS_C6", "HOTS C6 (Mencipta)"),
                                            ])
                                            value=Signal::derive(move || meta_level_kog.get())
                                            on_change=Callback::new(move |v: String| meta_level_kog.set(v))
                                            placeholder="Pilih Level"
                                        />
                                    </div>
                                </div>
                                <div class="form-group" style="margin:0;">
                                    <label>"Topik / Materi / Konteks Stimulus Soal *"</label>
                                    <textarea
                                        class="input"
                                        rows="4"
                                        required
                                        minlength="10"
                                        placeholder="Contoh: Hitung percepatan benda pada bidang miring kasar dengan massa 5 kg, sudut 30°, koefisien gesek kinetis 0,2, dan g = 10 m/s²..."
                                        prop:value=move || ai_materi.get()
                                        on:input=move |ev| ai_materi.set(event_target_value(&ev))
                                    ></textarea>
                                </div>
                            </div>
                            <div class="modal-foot">
                                <button type="button" class="btn btn-outline" on:click=move |ev| {
                                    ev.stop_propagation();
                                    show_ai_modal.set(false);
                                }>"Batal"</button>
                                <button type="submit" class="btn btn-primary" disabled=move || ai_busy.get()>
                                    {move || if ai_busy.get() { "AI Menyusun Soal (~4 dtk)..." } else { "✨ Generate ke Form Editor" }}
                                </button>
                            </div>
                        </form>
                    </div>
                </div>
            </Show>
        </div>
    }
}
