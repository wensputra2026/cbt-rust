use crate::api::api_post_multipart;
use cbt_shared::cbt::{SoalItem, UploadMediaResult};
use leptos::prelude::*;
use serde_json::{json, Map, Value};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{FormData, HtmlDocument, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

/// Normalisasi HTML soal/opsi/jawaban dari database CI3 agar aman dan rapi saat dirender di SPA:
/// - Menghapus tag/komentar sisa DOMDocument legacy (`</body>`, `</html>`, `<!--?xml ...-->`, `<meta charset="UTF-8">`)
/// - Menormalisasi URL gambar/audio/video relatif `uploads/...` menjadi `/uploads/...` agar tidak rusak di sub-route `/cbtbanksoal/detail/188` atau `/cbtbanksoal/buatsoal/188`
pub fn normalize_soal_html(raw: &str) -> String {
    if raw.is_empty() {
        return String::new();
    }
    let mut s = raw
        .replace("<!--?xml encoding=\"UTF-8\"?-->", "")
        .replace("<!--?xml encoding=\"UTF-8\"-->", "")
        .replace("<!--?xml encoding=\"utf-8\"?-->", "")
        .replace("<!--?xml encoding=\"utf-8\"-->", "")
        .replace("<meta charset=\"UTF-8\">", "")
        .replace("<meta charset=\"utf-8\">", "")
        .replace("</body>", "")
        .replace("</html>", "")
        .replace("<body>", "")
        .replace("<html>", "")
        .replace("</BODY>", "")
        .replace("</HTML>", "")
        .replace("<BODY>", "")
        .replace("<HTML>", "");

    // Rewrites common relative/legacy upload paths -> `/uploads/...`
    s = s
        .replace("src=\"uploads/", "src=\"/uploads/")
        .replace("src='uploads/", "src='/uploads/")
        .replace("src=\"./uploads/", "src=\"/uploads/")
        .replace("src='./uploads/", "src='/uploads/")
        .replace("src=\"../uploads/", "src=\"/uploads/")
        .replace("src='../uploads/", "src='/uploads/")
        .replace("href=\"uploads/", "href=\"/uploads/")
        .replace("href='uploads/", "href='/uploads/")
        .replace("http://localhost/cbt/uploads/", "/uploads/")
        .replace("https://localhost/cbt/uploads/", "/uploads/");

    // Catch any full URL containing `/uploads/bank_soal/` from another host
    while let Some(pos) = s.find("src=\"http") {
        let replacement = {
            let rest = &s[pos + 5..];
            let Some(end_q) = rest.find('"') else { break };
            let url = &rest[..end_q];
            if let Some(up_idx) = url.find("/uploads/") {
                Some((pos + 5 + end_q, url[up_idx..].to_string()))
            } else {
                None
            }
        };
        if let Some((full_end, clean)) = replacement {
            s.replace_range(pos + 5..full_end, &clean);
        } else {
            break;
        }
    }

    s.trim().to_string()
}

/// Cek apakah HTML memiliki konten nyata (teks tidak kosong ATAU memuat media img/audio/video/table/iframe).
pub fn html_has_content(raw: &str) -> bool {
    let low = raw.to_ascii_lowercase();
    if low.contains("<img") || low.contains("<audio") || low.contains("<video") || low.contains("<svg") {
        return true;
    }
    let mut in_tag = false;
    let mut text = String::new();
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(ch),
            _ => {}
        }
    }
    let cleaned = text.replace("&nbsp;", " ").replace('\u{a0}', " ");
    !cleaned.trim().is_empty()
}

/// Parse opsi PG Kompleks (`cbt_soal.opsi_a`) menjadi vektor terurut `(key_lowercase, html)`.
pub fn parse_pg_kompleks_opsi(raw: &str) -> Vec<(String, String)> {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut pairs: Vec<(String, String)> = map
        .into_iter()
        .filter_map(|(k, v)| {
            let key = k.trim().to_ascii_lowercase();
            if key.is_empty() {
                return None;
            }
            let val = v.as_str().unwrap_or("").to_string();
            Some((key, val))
        })
        .collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    pairs
}

/// Parse kunci PG Kompleks (`cbt_soal.jawaban`), menyaring `null` dan string kosong.
pub fn parse_pg_kompleks_jawaban(raw: &str) -> Vec<String> {
    let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    arr.into_iter()
        .filter_map(|v| {
            let s = v.as_str()?.trim().to_ascii_lowercase();
            if s.is_empty() { None } else { Some(s) }
        })
        .collect()
}

pub fn serialize_pg_kompleks_opsi(items: &[(String, String)]) -> String {
    let mut map = Map::new();
    for (idx, (_, html)) in items.iter().enumerate() {
        let key = ((b'a' + (idx as u8)) as char).to_string();
        map.insert(key, Value::String(html.clone()));
    }
    Value::Object(map).to_string()
}

pub fn serialize_pg_kompleks_jawaban(keys: &[String]) -> String {
    let cleaned: Vec<String> = keys
        .iter()
        .map(|k| k.trim().to_ascii_lowercase())
        .filter(|k| !k.is_empty())
        .collect();
    json!(cleaned).to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedJodohkan {
    pub model: String,
    pub r#type: String,
    pub matrix: Vec<Vec<String>>,
}

impl Default for ParsedJodohkan {
    fn default() -> Self {
        Self {
            model: "1".into(),
            r#type: "2".into(),
            matrix: vec![
                vec!["#".into(), "Kolom 1".into(), "Kolom 2".into()],
                vec!["Baris 1".into(), "1".into(), "0".into()],
                vec!["Baris 2".into(), "0".into(), "1".into()],
            ],
        }
    }
}

pub fn parse_jodohkan(raw: &str) -> ParsedJodohkan {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return ParsedJodohkan::default();
    };
    let model = val
        .get("model")
        .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())))
        .unwrap_or_else(|| "1".into());
    let r#type = val
        .get("type")
        .and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_i64().map(|n| n.to_string())))
        .unwrap_or_else(|| "2".into());

    let mut matrix: Vec<Vec<String>> = Vec::new();
    if let Some(rows) = val.get("jawaban").and_then(|v| v.as_array()) {
        for row in rows {
            if let Some(cells) = row.as_array() {
                let r: Vec<String> = cells
                    .iter()
                    .map(|c| {
                        c.as_str()
                            .map(|s| s.to_string())
                            .or_else(|| c.as_i64().map(|n| n.to_string()))
                            .unwrap_or_default()
                    })
                    .collect();
                if !r.is_empty() {
                    matrix.push(r);
                }
            }
        }
    }
    if matrix.len() < 2 || matrix[0].len() < 2 {
        return ParsedJodohkan::default();
    }
    let cols = matrix[0].len();
    for r in &mut matrix {
        while r.len() < cols {
            r.push("0".into());
        }
    }
    ParsedJodohkan {
        model,
        r#type,
        matrix,
    }
}

pub fn serialize_jodohkan(j: &ParsedJodohkan) -> String {
    json!({
        "model": j.model,
        "type": j.r#type,
        "jawaban": j.matrix,
    })
    .to_string()
}

pub fn jodohkan_has_links(j: &ParsedJodohkan) -> bool {
    j.matrix.iter().skip(1).any(|row| {
        row.iter()
            .skip(1)
            .any(|cell| cell.trim() == "1")
    })
}

/// Paritas `Cbt_model::cekSoalBelumKomplit` — memeriksa apakah satu butir soal sudah terisi lengkap.
pub fn is_soal_complete(s: &SoalItem, bank_opsi: i32) -> bool {
    if !html_has_content(&s.soal) {
        return false;
    }
    match s.jenis {
        1 => {
            let ans = s.jawaban.trim().to_ascii_lowercase();
            let valid_ans = matches!(ans.as_str(), "a" | "b" | "c" | "d" | "e");
            if !valid_ans {
                return false;
            }
            let req_opts = bank_opsi.clamp(2, 5) as usize;
            let opts = [&s.opsi_a, &s.opsi_b, &s.opsi_c, &s.opsi_d, &s.opsi_e];
            opts.iter().take(req_opts).all(|o| html_has_content(o))
        }
        2 => {
            let opts = parse_pg_kompleks_opsi(&s.opsi_a);
            let ans = parse_pg_kompleks_jawaban(&s.jawaban);
            !opts.is_empty() && !ans.is_empty()
        }
        3 => {
            let parsed = parse_jodohkan(&s.jawaban);
            parsed.matrix.len() >= 2 && parsed.matrix[0].len() >= 2 && jodohkan_has_links(&parsed)
        }
        4 => !s.jawaban.trim().is_empty(),
        5 => html_has_content(&s.jawaban),
        _ => false,
    }
}

pub fn jenis_label(jenis: i32) -> &'static str {
    match jenis {
        1 => "Pilihan Ganda",
        2 => "PG Kompleks",
        3 => "Menjodohkan",
        4 => "Isian Singkat",
        5 => "Essai / Uraian",
        _ => "Lainnya",
    }
}

fn exec_wysiwyg_cmd(cmd: &str, arg: &str) {
    if let Some(win) = web_sys::window() {
        if let Some(doc) = win.document() {
            if let Ok(hdoc) = doc.dyn_into::<HtmlDocument>() {
                let _ = hdoc.exec_command_with_show_ui_and_value(cmd, false, arg);
            }
        }
    }
}

/// Editor Visual WYSIWYG murni Rust/Leptos (`contenteditable="true"`, pengganti Summernote tanpa jQuery):
/// - Mode default adalah Visual WYSIWYG — TIDAK menampilkan tag `<p>` / `<span>` mentah!
/// - Toolbar format teks langsung (`B`, `I`, `U`, `x²`, `x₂`, `List`, `Tabel`, `Tx` hapus format)
/// - Upload gambar/audio/video langsung ke `/api/v1/cbt/soal/upload-media`
/// - Tombol opsional `</> HTML` (seperti Code View Summernote) bila ingin mengedit sumber HTML
#[component]
pub fn RichHtmlEditor(
    label: String,
    value: RwSignal<String>,
    #[prop(optional)] placeholder: &'static str,
    #[prop(default = 5)] rows: u32,
    #[prop(default = true)] allow_media: bool,
    csrf: Signal<Option<String>>,
) -> impl IntoView {
    let ed_ref = NodeRef::<leptos::html::Div>::new();
    let ta_ref = NodeRef::<leptos::html::Textarea>::new();
    let file_ref = NodeRef::<leptos::html::Input>::new();
    let uploading = RwSignal::new(false);
    let upload_err = RwSignal::new(Option::<String>::None);
    let code_mode = RwSignal::new(false);
    // Melacak HTML terakhir yang disinkronkan ke DOM contenteditable agar kursor tidak pernah loncat saat mengetik
    let last_synced = StoredValue::new(Option::<String>::None);
    let min_h_px = (rows.max(2) * 24).max(68);

    // Sinkronkan signal `value` -> DOM visual hanya bila berubah dari luar (pindah nomor/tab/edit mode kode)
    Effect::new(move |_| {
        let val = value.get();
        let in_code = code_mode.get();
        if in_code {
            return;
        }
        let normalized = normalize_soal_html(&val);
        if let Some(el) = ed_ref.get() {
            let already_same = last_synced
                .get_value()
                .map(|prev| prev == normalized || prev == val)
                .unwrap_or(false);
            if !already_same {
                el.set_inner_html(&normalized);
                last_synced.set_value(Some(normalized));
            }
        }
    });

    let sync_from_dom = move || {
        if let Some(el) = ed_ref.get() {
            let html = el.inner_html();
            last_synced.set_value(Some(html.clone()));
            value.set(html);
        }
    };

    let apply_format = move |cmd: &'static str,
                             arg: &'static str,
                             before: &'static str,
                             after: &'static str,
                             fallback_text: &'static str| {
        if !code_mode.get_untracked() {
            if let Some(el) = ed_ref.get() {
                let hel: &HtmlElement = &el;
                let _ = hel.focus();
                exec_wysiwyg_cmd(cmd, arg);
                let html = el.inner_html();
                last_synced.set_value(Some(html.clone()));
                value.set(html);
            }
            return;
        }
        // Fallback di mode kode HTML mentah
        if let Some(el) = ta_ref.get() {
            let ta: &HtmlTextAreaElement = &el;
            let cur = value.get_untracked();
            let start = ta.selection_start().ok().flatten().unwrap_or(cur.len() as u32) as usize;
            let end = ta.selection_end().ok().flatten().unwrap_or(start as u32) as usize;
            let mut chars: Vec<char> = cur.chars().collect();
            let s_idx = start.min(chars.len());
            let e_idx = end.min(chars.len()).max(s_idx);
            let selected: String = chars[s_idx..e_idx].iter().collect();
            let mid = if selected.is_empty() {
                fallback_text.to_string()
            } else {
                selected
            };
            let insertion: Vec<char> = format!("{before}{mid}{after}").chars().collect();
            chars.splice(s_idx..e_idx, insertion);
            let updated: String = chars.into_iter().collect();
            value.set(updated);
        } else {
            value.update(|cur| {
                cur.push_str(before);
                cur.push_str(fallback_text);
                cur.push_str(after);
            });
        }
    };

    let on_upload_file = move |ev: leptos::ev::Event| {
        let Some(target) = ev.target() else { return };
        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return };
        let Some(files) = input.files() else { return };
        let Some(file) = files.get(0) else { return };
        let fname = file.name();
        let ftype = file.type_();
        let csrf_tok = csrf.get_untracked();
        uploading.set(true);
        upload_err.set(None);

        spawn_local(async move {
            let Ok(fd) = FormData::new() else {
                uploading.set(false);
                return;
            };
            let _ = fd.append_with_blob_and_filename("file", &file, &fname);
            match api_post_multipart::<UploadMediaResult>(
                "/api/v1/cbt/soal/upload-media",
                &fd,
                csrf_tok.as_deref(),
            )
            .await
            {
                Ok(res) if res.success => {
                    if let Some(info) = res.data {
                        let snippet = if ftype.starts_with("audio/") || info.mime.starts_with("audio/") {
                            format!("<p><audio controls src=\"{}\"></audio></p>", info.url)
                        } else if ftype.starts_with("video/") || info.mime.starts_with("video/") {
                            format!("<p><video controls style=\"max-width:100%;\" src=\"{}\"></video></p>", info.url)
                        } else {
                            format!("<p><img src=\"{}\" style=\"max-width:100%; height:auto;\" /></p>", info.url)
                        };
                        if !code_mode.get_untracked() {
                            if let Some(el) = ed_ref.get() {
                                let mut cur = el.inner_html();
                                cur.push_str(&snippet);
                                el.set_inner_html(&cur);
                                last_synced.set_value(Some(cur.clone()));
                                value.set(cur);
                            } else {
                                value.update(|cur| cur.push_str(&snippet));
                            }
                        } else {
                            value.update(|cur| {
                                if !cur.is_empty() && !cur.ends_with('\n') {
                                    cur.push('\n');
                                }
                                cur.push_str(&snippet);
                            });
                        }
                    }
                }
                Ok(res) => upload_err.set(Some(res.message)),
                Err(e) => upload_err.set(Some(e)),
            }
            uploading.set(false);
        });
        input.set_value("");
    };

    view! {
        <div class="rich-editor">
            <div class="rich-editor-head">
                <span class="rich-editor-label">{label}</span>
                <div class="rich-editor-toolbar">
                    <button
                        type="button"
                        class="rte-btn"
                        title="Tebal"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("bold", "", "<b>", "</b>", "teks")
                    ><strong>"B"</strong></button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Miring"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("italic", "", "<i>", "</i>", "teks")
                    ><em>"I"</em></button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Garis bawah"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("underline", "", "<u>", "</u>", "teks")
                    ><u>"U"</u></button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Pangkat atas (Superscript)"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("superscript", "", "<sup>", "</sup>", "2")
                    >"x²"</button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Indeks bawah (Subscript)"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("subscript", "", "<sub>", "</sub>", "2")
                    >"x₂"</button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Daftar Poin"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("insertUnorderedList", "", "<ul><li>", "</li></ul>", "butir")
                    >"• List"</button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Daftar Angka"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("insertOrderedList", "", "<ol><li>", "</li></ol>", "butir")
                    >"1. List"</button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Sisipkan Tabel"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format(
                            "insertHTML",
                            "<table border=\"1\" style=\"border-collapse:collapse;width:100%;margin:6px 0;\"><tr><th style=\"padding:4px 8px;\">Kolom 1</th><th style=\"padding:4px 8px;\">Kolom 2</th></tr><tr><td style=\"padding:4px 8px;\">Data 1</td><td style=\"padding:4px 8px;\">Data 2</td></tr></table><p><br></p>",
                            "<table border=\"1\" style=\"border-collapse:collapse;width:100%;\"><tr><th>Kolom 1</th><th>Kolom 2</th></tr><tr><td>",
                            "</td><td>...</td></tr></table>",
                            "Data",
                        )
                    >"Tabel"</button>
                    <button
                        type="button"
                        class="rte-btn"
                        title="Bersihkan Format Teks"
                        on:mousedown=|ev| ev.prevent_default()
                        on:click=move |_| apply_format("removeFormat", "", "", "", "")
                    >"Tx"</button>
                    {allow_media.then(|| view! {
                        <button
                            type="button"
                            class="rte-btn rte-btn-accent"
                            title="Unggah Gambar / Audio / Video"
                            disabled=move || uploading.get()
                            on:click=move |_| {
                                if let Some(inp) = file_ref.get() {
                                    inp.click();
                                }
                            }
                        >{move || if uploading.get() { "Mengunggah..." } else { "🖼 Media" }}</button>
                        <input
                            node_ref=file_ref
                            type="file"
                            accept="image/*,audio/*,video/*"
                            style="display:none;"
                            on:change=on_upload_file
                        />
                    })}
                    <button
                        type="button"
                        class=move || if code_mode.get() { "rte-btn active" } else { "rte-btn" }
                        title="Beralih antara Editor Visual dan Kode HTML"
                        on:click=move |_| {
                            let next_is_code = !code_mode.get_untracked();
                            if !next_is_code {
                                last_synced.set_value(None);
                            }
                            code_mode.set(next_is_code);
                        }
                    >{move || if code_mode.get() { "Visual" } else { "</> HTML" }}</button>
                </div>
            </div>
            {move || upload_err.get().map(|e| view! {
                <div class="alert alert-error" style="margin:0.4rem 0.6rem; padding:0.45rem 0.7rem; font-size:0.78rem;">{e}</div>
            })}
            // Kanvas Visual WYSIWYG (mode default — tidak menampilkan tag HTML mentah)
            <div
                node_ref=ed_ref
                class="rich-wysiwyg soal-body"
                contenteditable="true"
                data-placeholder=placeholder
                style=format!("min-height:{min_h_px}px;")
                style:display=move || if code_mode.get() { "none" } else { "block" }
                on:input=move |_| sync_from_dom()
                on:blur=move |_| sync_from_dom()
            ></div>
            // Mode Kode HTML (opsional saat klik tombol </> HTML)
            <div style:display=move || if code_mode.get() { "block" } else { "none" }>
                <textarea
                    node_ref=ta_ref
                    class="input rich-editor-ta"
                    rows=rows
                    placeholder=placeholder
                    prop:value=move || value.get()
                    on:input=move |ev| value.set(event_target_value(&ev))
                ></textarea>
                <div class="rich-editor-preview">
                    <div class="rich-editor-preview-tag">"Pratinjau Visual"</div>
                    <div class="soal-body" inner_html=move || normalize_soal_html(&value.get())></div>
                </div>
            </div>
        </div>
    }
}

/// Sel editor visual ringkas (`contenteditable="true"`) untuk header kolom dan baris Menjodohkan
/// agar teks dari database (yang dibungkus `<p>...</p>` atau berisi gambar) tampil rapi tanpa tag HTML mentah.
#[component]
pub fn InlineRichCell(
    value: RwSignal<String>,
    #[prop(optional)] placeholder: &'static str,
) -> impl IntoView {
    let cell_ref = NodeRef::<leptos::html::Div>::new();
    let last_synced = StoredValue::new(Option::<String>::None);

    Effect::new(move |_| {
        let val = value.get();
        let normalized = normalize_soal_html(&val);
        if let Some(el) = cell_ref.get() {
            let already_same = last_synced
                .get_value()
                .map(|prev| prev == normalized || prev == val)
                .unwrap_or(false);
            if !already_same {
                el.set_inner_html(&normalized);
                last_synced.set_value(Some(normalized));
            }
        }
    });

    let sync = move || {
        if let Some(el) = cell_ref.get() {
            let html = el.inner_html();
            last_synced.set_value(Some(html.clone()));
            value.set(html);
        }
    };

    view! {
        <div
            node_ref=cell_ref
            class="inline-rich-cell soal-body"
            contenteditable="true"
            data-placeholder=placeholder
            on:input=move |_| sync()
            on:blur=move |_| sync()
        ></div>
    }
}
