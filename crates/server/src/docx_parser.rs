use base64::Engine;
use cbt_shared::cbt::{BankDetailPayload, DocxImportPreview, DocxSoalPreviewItem, SoalItem};
use cbt_shared::legacy_codec::parse_json_or_php_serialized;
use quick_xml::events::Event;
use quick_xml::Reader;
use rand::Rng;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read, Write};
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::ZipArchive;

#[derive(Debug, Clone)]
pub struct EmbeddedMedia {
    pub ext: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VMerge {
    None,
    Restart,
    Continue,
}

#[derive(Debug, Clone)]
struct ParsedCell {
    vmerge: VMerge,
    html: String,
    plain_text: String,
    img_rids: Vec<String>,
}

#[derive(Debug, Clone)]
struct ParsedRow {
    cells: Vec<ParsedCell>,
}

#[derive(Debug, Clone)]
struct ParsedTable {
    rows: Vec<ParsedRow>,
}

pub struct ParsedDocxArchive {
    tables: Vec<ParsedTable>,
    media: HashMap<String, EmbeddedMedia>,
}

#[derive(Debug, Clone)]
pub struct ParsedSoalRecord {
    pub jenis: i32,
    pub nomor_soal: i32,
    pub soal_html: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub jawaban: String,
    pub kunci_summary: String,
    pub embedded_images: usize,
}

pub struct ParsedSoalBundle {
    pub items: Vec<ParsedSoalRecord>,
    pub total_skipped: usize,
    pub count_pg: usize,
    pub count_kompleks: usize,
    pub count_jodohkan: usize,
    pub count_isian: usize,
    pub count_esai: usize,
    pub embedded_images_count: usize,
    pub saved_images: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DocxMapelRow {
    pub nama_mapel: String,
    pub kode: String,
}

#[derive(Debug, Clone)]
pub struct DocxJurusanRow {
    pub nama_jurusan: String,
    pub kode_jurusan: String,
}

#[derive(Debug, Clone)]
pub struct DocxGuruRow {
    pub nama_guru: String,
    pub nip: String,
    pub kode_guru: String,
    pub username: String,
    pub password: String,
}

pub enum ImageOutputMode<'a> {
    DataUriPreview,
    PersistToDisk { uploads_root: &'a Path, id_bank: i32 },
}

fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn local_name_str(name: &[u8]) -> &str {
    let s = std::str::from_utf8(name).unwrap_or("");
    match s.rsplit_once(':') {
        Some((_, local)) => local,
        None => s,
    }
}

fn has_arabic(s: &str) -> bool {
    s.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

fn ext_and_mime_from_path(target: &str) -> Option<(String, String)> {
    let ext = target.rsplit('.').next()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some(("png".into(), "image/png".into())),
        "jpg" | "jpeg" => Some(("jpg".into(), "image/jpeg".into())),
        "gif" => Some(("gif".into(), "image/gif".into())),
        "webp" => Some(("webp".into(), "image/webp".into())),
        "bmp" => Some(("bmp".into(), "image/bmp".into())),
        _ => None,
    }
}

fn normalize_zip_target(target: &str) -> String {
    let clean = target.trim().replace('\\', "/");
    if let Some(rest) = clean.strip_prefix('/') {
        rest.to_string()
    } else if clean.starts_with("word/") {
        clean
    } else if let Some(rest) = clean.strip_prefix("../") {
        rest.to_string()
    } else {
        format!("word/{clean}")
    }
}

fn attr_utf8_value(attr: &quick_xml::events::attributes::Attribute<'_>) -> String {
    let raw = String::from_utf8_lossy(attr.value.as_ref());
    quick_xml::escape::unescape(&raw)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| raw.into_owned())
}

fn parse_rels_xml(xml: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Empty(ref e)) | Ok(Event::Start(ref e)) => {
                if local_name_str(e.name().as_ref()) == "Relationship" {
                    let mut id = None;
                    let mut target = None;
                    let mut rel_type = String::new();
                    for attr in e.attributes().flatten() {
                        let k = local_name_str(attr.key.as_ref());
                        let v = attr_utf8_value(&attr);
                        match k {
                            "Id" => id = Some(v),
                            "Target" => target = Some(v),
                            "Type" => rel_type = v,
                            _ => {}
                        }
                    }
                    if let (Some(rid), Some(tgt)) = (id, target) {
                        if rel_type.contains("image") || tgt.contains("media/") {
                            map.insert(rid, normalize_zip_target(&tgt));
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    map
}

#[derive(Default, Clone)]
struct RunStyle {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    sup: bool,
    sub: bool,
}

impl RunStyle {
    fn wrap(&self, text_html: &str) -> String {
        if text_html.is_empty() {
            return String::new();
        }
        let mut s = text_html.to_string();
        if self.sup {
            s = format!("<sup>{s}</sup>");
        } else if self.sub {
            s = format!("<sub>{s}</sub>");
        }
        if self.strike {
            s = format!("<del>{s}</del>");
        }
        if self.underline {
            s = format!("<u>{s}</u>");
        }
        if self.italic {
            s = format!("<i>{s}</i>");
        }
        if self.bold {
            s = format!("<b>{s}</b>");
        }
        s
    }
}

struct CellAcc {
    vmerge: VMerge,
    paragraphs: Vec<(String, String)>, // (html, plain)
    img_rids: Vec<String>,
    cur_p_html: String,
    cur_p_plain: String,
    in_p: bool,
    in_r: bool,
    in_rpr: bool,
    in_tcpr: bool,
    in_text: bool,
    run_style: RunStyle,
    run_html: String,
    run_plain: String,
    nested_tbl_depth: usize,
    nested_html: String,
}

impl CellAcc {
    fn new() -> Self {
        Self {
            vmerge: VMerge::None,
            paragraphs: Vec::new(),
            img_rids: Vec::new(),
            cur_p_html: String::new(),
            cur_p_plain: String::new(),
            in_p: false,
            in_r: false,
            in_rpr: false,
            in_tcpr: false,
            in_text: false,
            run_style: RunStyle::default(),
            run_html: String::new(),
            run_plain: String::new(),
            nested_tbl_depth: 0,
            nested_html: String::new(),
        }
    }

    fn flush_run(&mut self) {
        if !self.run_html.is_empty() {
            let wrapped = self.run_style.wrap(&self.run_html);
            if self.nested_tbl_depth > 0 {
                self.nested_html.push_str(&wrapped);
            } else {
                self.cur_p_html.push_str(&wrapped);
            }
            self.run_html.clear();
        }
        if !self.run_plain.is_empty() {
            self.cur_p_plain.push_str(&self.run_plain);
            self.run_plain.clear();
        }
    }

    fn flush_paragraph(&mut self) {
        self.flush_run();
        if self.nested_tbl_depth > 0 {
            if !self.cur_p_html.is_empty() {
                self.nested_html.push_str(&self.cur_p_html);
                self.cur_p_html.clear();
            }
            return;
        }
        let h = self.cur_p_html.trim().to_string();
        let p = self.cur_p_plain.trim().to_string();
        if !h.is_empty() || !p.is_empty() {
            self.paragraphs.push((h, p));
        }
        self.cur_p_html.clear();
        self.cur_p_plain.clear();
    }

    fn finish(mut self) -> ParsedCell {
        self.flush_paragraph();
        let plain_text = self
            .paragraphs
            .iter()
            .map(|(_, p)| p.as_str())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();

        let html = if self.paragraphs.is_empty() {
            String::new()
        } else if self.paragraphs.len() == 1 && !has_arabic(&self.paragraphs[0].1) {
            self.paragraphs[0].0.clone()
        } else {
            self.paragraphs
                .iter()
                .map(|(h, p)| {
                    if h.starts_with("<table") {
                        h.clone()
                    } else if has_arabic(p) {
                        format!(
                            r#"<p dir="rtl" style="font-size:16pt;text-align:justify;">{h}</p>"#
                        )
                    } else {
                        format!("<p>{h}</p>")
                    }
                })
                .collect::<Vec<_>>()
                .join("")
        };

        ParsedCell {
            vmerge: self.vmerge,
            html,
            plain_text,
            img_rids: self.img_rids,
        }
    }
}

const MAX_DOCX_XML_BYTES: u64 = 16 * 1024 * 1024;
const MAX_DOCX_RELS_BYTES: u64 = 1024 * 1024;
const MAX_DOCX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
const MAX_DOCX_TOTAL_UNCOMPRESSED: u64 = 50 * 1024 * 1024;

fn read_capped_bytes<R: Read>(reader: R, max_bytes: u64) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    reader
        .take(max_bytes + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("Gagal membaca entri arsip: {e}"))?;
    if buf.len() as u64 > max_bytes {
        return Err(format!(
            "Ukuran konten dekompresi melebihi batas aman ({} MB).",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok(buf)
}

pub fn read_docx_archive(bytes: &[u8]) -> Result<ParsedDocxArchive, String> {
    let reader = Cursor::new(bytes);
    let mut zip = ZipArchive::new(reader)
        .map_err(|_| "File bukan arsip Word (.docx) yang valid.".to_string())?;

    let mut total_uncompressed: u64 = 0;

    let doc_xml = {
        let f = zip
            .by_name("word/document.xml")
            .map_err(|_| "File .docx tidak valid (word/document.xml tidak ditemukan).".to_string())?;
        if f.size() > MAX_DOCX_XML_BYTES {
            return Err("Ukuran word/document.xml melebihi batas aman (16 MB).".to_string());
        }
        let raw = read_capped_bytes(f, MAX_DOCX_XML_BYTES)?;
        total_uncompressed = total_uncompressed.saturating_add(raw.len() as u64);
        String::from_utf8(raw)
            .map_err(|_| "word/document.xml bukan teks UTF-8 yang valid.".to_string())?
    };

    let mut rels_map = HashMap::new();
    if let Ok(rf) = zip.by_name("word/_rels/document.xml.rels") {
        if let Ok(raw) = read_capped_bytes(rf, MAX_DOCX_RELS_BYTES) {
            total_uncompressed = total_uncompressed.saturating_add(raw.len() as u64);
            if let Ok(rxml) = String::from_utf8(raw) {
                rels_map = parse_rels_xml(&rxml);
            }
        }
    }

    let mut media = HashMap::new();
    for (rid, zip_path) in rels_map {
        if total_uncompressed >= MAX_DOCX_TOTAL_UNCOMPRESSED {
            break;
        }
        if let Some((ext, mime)) = ext_and_mime_from_path(&zip_path) {
            if let Ok(mf) = zip.by_name(&zip_path) {
                let remaining_budget = MAX_DOCX_TOTAL_UNCOMPRESSED.saturating_sub(total_uncompressed);
                let cap = MAX_DOCX_IMAGE_BYTES.min(remaining_budget);
                if mf.size() <= cap {
                    if let Ok(mbytes) = read_capped_bytes(mf, cap) {
                        if !mbytes.is_empty() {
                            total_uncompressed = total_uncompressed.saturating_add(mbytes.len() as u64);
                            media.insert(
                                rid,
                                EmbeddedMedia {
                                    ext,
                                    mime,
                                    bytes: mbytes,
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    let tables = parse_document_tables(&doc_xml);
    Ok(ParsedDocxArchive { tables, media })
}

fn parse_document_tables(doc_xml: &str) -> Vec<ParsedTable> {
    let mut tables: Vec<ParsedTable> = Vec::new();
    let mut cur_table: Option<ParsedTable> = None;
    let mut cur_row: Option<ParsedRow> = None;
    let mut cur_cell: Option<CellAcc> = None;

    let mut tbl_depth: usize = 0;
    let mut skip_depth: usize = 0;

    let mut xml = Reader::from_str(doc_xml);
    let mut buf = Vec::new();

    loop {
        match xml.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let qn = e.name();
                let lname = local_name_str(qn.as_ref());
                if skip_depth > 0 {
                    skip_depth += 1;
                    buf.clear();
                    continue;
                }
                if lname == "altChunk" || lname == "Fallback" {
                    skip_depth = 1;
                    buf.clear();
                    continue;
                }

                match lname {
                    "tbl" => {
                        tbl_depth += 1;
                        if tbl_depth == 1 {
                            cur_table = Some(ParsedTable { rows: Vec::new() });
                        } else if let Some(ref mut cell) = cur_cell {
                            cell.flush_paragraph();
                            cell.nested_tbl_depth += 1;
                            cell.nested_html.push_str(r#"<table class="table-inner">"#);
                        }
                    }
                    "tr" => {
                        if tbl_depth == 1 && cur_table.is_some() {
                            cur_row = Some(ParsedRow { cells: Vec::new() });
                        } else if let Some(ref mut cell) = cur_cell {
                            if cell.nested_tbl_depth > 0 {
                                cell.nested_html.push_str("<tr>");
                            }
                        }
                    }
                    "tc" => {
                        if tbl_depth == 1 && cur_row.is_some() {
                            cur_cell = Some(CellAcc::new());
                        } else if let Some(ref mut cell) = cur_cell {
                            if cell.nested_tbl_depth > 0 {
                                cell.nested_html.push_str("<td>");
                            }
                        }
                    }
                    "tcPr" => {
                        if tbl_depth == 1 {
                            if let Some(ref mut cell) = cur_cell {
                                cell.in_tcpr = true;
                            }
                        }
                    }
                    "vMerge" => {
                        if tbl_depth == 1 {
                            if let Some(ref mut cell) = cur_cell {
                                if cell.in_tcpr {
                                    let mut val = String::new();
                                    for a in e.attributes().flatten() {
                                        if local_name_str(a.key.as_ref()) == "val" {
                                            val = attr_utf8_value(&a);
                                        }
                                    }
                                    cell.vmerge = if val.eq_ignore_ascii_case("restart") {
                                        VMerge::Restart
                                    } else {
                                        VMerge::Continue
                                    };
                                }
                            }
                        }
                    }
                    "p" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.in_p = true;
                        }
                    }
                    "r" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.in_r = true;
                            cell.run_style = RunStyle::default();
                        }
                    }
                    "rPr" => {
                        if let Some(ref mut cell) = cur_cell {
                            if cell.in_r {
                                cell.in_rpr = true;
                            }
                        }
                    }
                    "b" | "i" | "u" | "strike" | "vertAlign" => {
                        if let Some(ref mut cell) = cur_cell {
                            if cell.in_rpr {
                                apply_run_prop(&mut cell.run_style, lname, e);
                            }
                        }
                    }
                    "t" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.in_text = true;
                        }
                    }
                    "blip" | "imagedata" => {
                        if let Some(ref mut cell) = cur_cell {
                            extract_image_rid(cell, e);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                if skip_depth > 0 {
                    buf.clear();
                    continue;
                }
                let qn = e.name();
                let lname = local_name_str(qn.as_ref());
                match lname {
                    "vMerge" => {
                        if tbl_depth == 1 {
                            if let Some(ref mut cell) = cur_cell {
                                if cell.in_tcpr {
                                    let mut val = String::new();
                                    for a in e.attributes().flatten() {
                                        if local_name_str(a.key.as_ref()) == "val" {
                                            val = attr_utf8_value(&a);
                                        }
                                    }
                                    cell.vmerge = if val.eq_ignore_ascii_case("restart") {
                                        VMerge::Restart
                                    } else {
                                        VMerge::Continue
                                    };
                                }
                            }
                        }
                    }
                    "b" | "i" | "u" | "strike" | "vertAlign" => {
                        if let Some(ref mut cell) = cur_cell {
                            if cell.in_rpr {
                                apply_run_prop(&mut cell.run_style, lname, e);
                            }
                        }
                    }
                    "br" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.run_html.push_str("<br/>");
                            cell.run_plain.push('\n');
                        }
                    }
                    "tab" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.run_html.push(' ');
                            cell.run_plain.push(' ');
                        }
                    }
                    "blip" | "imagedata" => {
                        if let Some(ref mut cell) = cur_cell {
                            extract_image_rid(cell, e);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(ref t)) => {
                if skip_depth == 0 {
                    if let Some(ref mut cell) = cur_cell {
                        if cell.in_text {
                            if let Ok(unesc) = t.unescape() {
                                cell.run_html.push_str(&html_escape(&unesc));
                                cell.run_plain.push_str(&unesc);
                            }
                        }
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let qn = e.name();
                let lname = local_name_str(qn.as_ref());
                if skip_depth > 0 {
                    skip_depth -= 1;
                    buf.clear();
                    continue;
                }
                match lname {
                    "t" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.in_text = false;
                        }
                    }
                    "rPr" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.in_rpr = false;
                        }
                    }
                    "r" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.flush_run();
                            cell.in_r = false;
                        }
                    }
                    "p" => {
                        if let Some(ref mut cell) = cur_cell {
                            cell.flush_paragraph();
                            cell.in_p = false;
                        }
                    }
                    "tcPr" => {
                        if tbl_depth == 1 {
                            if let Some(ref mut cell) = cur_cell {
                                cell.in_tcpr = false;
                            }
                        }
                    }
                    "tc" => {
                        if tbl_depth == 1 {
                            if let (Some(row), Some(cell)) = (&mut cur_row, cur_cell.take()) {
                                row.cells.push(cell.finish());
                            }
                        } else if let Some(ref mut cell) = cur_cell {
                            if cell.nested_tbl_depth > 0 {
                                cell.flush_run();
                                cell.nested_html.push_str("</td>");
                            }
                        }
                    }
                    "tr" => {
                        if tbl_depth == 1 {
                            if let (Some(tbl), Some(row)) = (&mut cur_table, cur_row.take()) {
                                tbl.rows.push(row);
                            }
                        } else if let Some(ref mut cell) = cur_cell {
                            if cell.nested_tbl_depth > 0 {
                                cell.nested_html.push_str("</tr>");
                            }
                        }
                    }
                    "tbl" => {
                        if tbl_depth == 1 {
                            if let Some(tbl) = cur_table.take() {
                                tables.push(tbl);
                            }
                        } else if let Some(ref mut cell) = cur_cell {
                            if cell.nested_tbl_depth > 0 {
                                cell.nested_html.push_str("</table>");
                                cell.nested_tbl_depth -= 1;
                                if cell.nested_tbl_depth == 0 {
                                    let nh = std::mem::take(&mut cell.nested_html);
                                    cell.paragraphs.push((nh, String::new()));
                                }
                            }
                        }
                        tbl_depth = tbl_depth.saturating_sub(1);
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    tables
}

fn apply_run_prop(style: &mut RunStyle, prop: &str, e: &quick_xml::events::BytesStart<'_>) {
    let mut val: Option<String> = None;
    for a in e.attributes().flatten() {
        if local_name_str(a.key.as_ref()) == "val" {
            val = Some(attr_utf8_value(&a));
        }
    }
    let truthy = !matches!(val.as_deref(), Some("0") | Some("false") | Some("none"));
    match prop {
        "b" => style.bold = truthy,
        "i" => style.italic = truthy,
        "u" => style.underline = truthy,
        "strike" => style.strike = truthy,
        "vertAlign" => match val.as_deref() {
            Some("superscript") => style.sup = true,
            Some("subscript") => style.sub = true,
            _ => {}
        },
        _ => {}
    }
}

fn extract_image_rid(cell: &mut CellAcc, e: &quick_xml::events::BytesStart<'_>) {
    for a in e.attributes().flatten() {
        let k = local_name_str(a.key.as_ref());
        if k == "embed" || k == "id" {
            let rid = attr_utf8_value(&a);
            if !rid.is_empty() {
                cell.img_rids.push(rid.clone());
                let token = format!("{{{{IMG:{rid}}}}}");
                if cell.nested_tbl_depth > 0 {
                    cell.nested_html.push_str(&token);
                } else {
                    cell.run_html.push_str(&token);
                }
                break;
            }
        }
    }
}

fn resolve_images_in_html(
    html: &str,
    media: &HashMap<String, EmbeddedMedia>,
    mode: &ImageOutputMode<'_>,
    jenis: i32,
    nomor: i32,
    saved_counter: &mut usize,
    written_cache: &mut HashMap<String, String>,
) -> Result<(String, usize), String> {
    let mut out = html.to_string();
    let mut count = 0usize;
    let marker = "{{IMG:";

    while let Some(start) = out.find(marker) {
        let rest = &out[start + marker.len()..];
        let Some(end_rel) = rest.find("}}") else {
            break;
        };
        let rid = rest[..end_rel].to_string();
        let full_token = format!("{{{{IMG:{rid}}}}}");

        let replacement = if let Some(m) = media.get(&rid) {
            count += 1;
            match mode {
                ImageOutputMode::DataUriPreview => {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(&m.bytes);
                    format!(
                        r#"<img src="data:{};base64,{}" style="max-width:100%;max-height:220px;" />"#,
                        m.mime, b64
                    )
                }
                ImageOutputMode::PersistToDisk {
                    uploads_root,
                    id_bank,
                } => {
                    let url_path = if let Some(cached) = written_cache.get(&rid) {
                        cached.clone()
                    } else {
                        let dir = uploads_root.join("bank_soal");
                        std::fs::create_dir_all(&dir)
                            .map_err(|e| format!("Gagal membuat folder uploads/bank_soal: {e}"))?;
                        let mut rng = rand::rngs::OsRng;
                        let mut rand_bytes = [0u8; 8];
                        rng.fill(&mut rand_bytes);
                        let rand_hex: String = rand_bytes
                            .iter()
                            .map(|b| format!("{b:02x}"))
                            .collect();
                        let fname = format!("img_{id_bank}_{jenis}_{nomor}_{rand_hex}.{}", m.ext);
                        let fpath = dir.join(&fname);
                        std::fs::write(&fpath, &m.bytes)
                            .map_err(|e| format!("Gagal menyimpan gambar soal {fname}: {e}"))?;
                        *saved_counter += 1;
                        let rel_url = format!("/uploads/bank_soal/{fname}");
                        written_cache.insert(rid.clone(), rel_url.clone());
                        rel_url
                    };
                    format!(r#"<img src="{url_path}" style="max-width:100%;" />"#)
                }
            }
        } else {
            String::new()
        };

        out = out.replacen(&full_token, &replacement, 1);
    }

    Ok((out, count))
}

fn cell_has_content(cell: &ParsedCell) -> bool {
    !cell.plain_text.trim().is_empty() || !cell.img_rids.is_empty()
}

fn is_header_row(row: &ParsedRow) -> bool {
    if row.cells.is_empty() {
        return true;
    }
    let c0 = row.cells[0].plain_text.trim().to_ascii_uppercase();
    let c1 = row
        .cells
        .get(1)
        .map(|c| c.plain_text.trim().to_ascii_uppercase())
        .unwrap_or_default();
    let c2 = row
        .cells
        .get(2)
        .map(|c| c.plain_text.trim().to_ascii_uppercase())
        .unwrap_or_default();
    let c3 = row
        .cells
        .get(3)
        .map(|c| c.plain_text.trim().to_ascii_uppercase())
        .unwrap_or_default();
    c0 == "NO"
        || c1 == "SOAL"
        || c2 == "JENIS"
        || c3 == "KODE"
        || c3 == "OPSI"
        || (c0.is_empty() && row.cells[0].vmerge == VMerge::Continue && c3 == "KODE")
}

/// Mem-parsing file Word `.docx` format standar Garuda CBT (`format_soal_akm.docx`)
/// mencakup seluruh 5 jenis soal: 1=PG, 2=PG Kompleks, 3=Menjodohkan, 4=Isian Singkat, 5=Esai.
pub fn parse_soal_docx(bytes: &[u8], mode: ImageOutputMode<'_>) -> Result<ParsedSoalBundle, String> {
    let archive = read_docx_archive(bytes)?;
    if archive.tables.is_empty() {
        return Err(
            "Tidak ditemukan tabel soal di dalam file .docx. Pastikan menggunakan template format_soal_akm.docx."
                .into(),
        );
    }

    let mut items = Vec::new();
    let mut total_skipped = 0usize;
    let mut count_pg = 0usize;
    let mut count_kompleks = 0usize;
    let mut count_jodohkan = 0usize;
    let mut count_isian = 0usize;
    let mut count_esai = 0usize;
    let mut embedded_images_count = 0usize;
    let mut saved_images = 0usize;
    let mut warnings = Vec::new();
    let mut written_cache = HashMap::new();

    for (t_idx, tbl) in archive.tables.iter().enumerate() {
        let data_rows: Vec<&ParsedRow> = tbl
            .rows
            .iter()
            .filter(|r| !is_header_row(r) && !r.cells.is_empty())
            .collect();
        if data_rows.is_empty() {
            continue;
        }

        // Deteksi jenis dominan dari tabel ini
        let mut table_jenis = 0i32;
        for r in &data_rows {
            if let Some(c2) = r.cells.get(2) {
                if let Ok(j) = c2.plain_text.trim().parse::<i32>() {
                    if (1..=5).contains(&j) {
                        table_jenis = j;
                        break;
                    }
                }
            }
        }
        if table_jenis == 0 {
            warnings.push(format!(
                "Tabel #{} dilewati karena kolom JENIS (1–5) tidak ditemukan.",
                t_idx + 1
            ));
            continue;
        }

        // Kelompokkan baris per butir soal menggunakan vMerge atau nomor baru
        let mut groups: Vec<Vec<&ParsedRow>> = Vec::new();
        for r in data_rows {
            let c0 = &r.cells[0];
            let starts_new = if table_jenis == 4 || table_jenis == 5 {
                true
            } else if c0.vmerge == VMerge::Restart {
                true
            } else if c0.vmerge == VMerge::Continue {
                false
            } else {
                !c0.plain_text.trim().is_empty()
            };

            if starts_new || groups.is_empty() {
                groups.push(vec![r]);
            } else if let Some(last) = groups.last_mut() {
                last.push(r);
            }
        }

        for grp in groups {
            let first = grp[0];
            let nomor_raw = first.cells[0].plain_text.trim();
            let jenis_row = first
                .cells
                .get(2)
                .and_then(|c| c.plain_text.trim().parse::<i32>().ok())
                .filter(|j| (1..=5).contains(j))
                .unwrap_or(table_jenis);

            let Some(soal_cell) = first.cells.get(1) else {
                continue;
            };
            if !cell_has_content(soal_cell) {
                total_skipped += 1;
                continue;
            }

            let nomor_soal = nomor_raw.parse::<i32>().unwrap_or_else(|_| match jenis_row {
                1 => (count_pg + 1) as i32,
                2 => (count_kompleks + 1) as i32,
                3 => (count_jodohkan + 1) as i32,
                4 => (count_isian + 1) as i32,
                _ => (count_esai + 1) as i32,
            });

            let mut item_imgs = 0usize;
            let (soal_html, ic) = resolve_images_in_html(
                &soal_cell.html,
                &archive.media,
                &mode,
                jenis_row,
                nomor_soal,
                &mut saved_images,
                &mut written_cache,
            )?;
            item_imgs += ic;

            match jenis_row {
                1 => {
                    let mut opsi_map: HashMap<String, String> = HashMap::new();
                    let mut kunci = String::new();
                    for r in &grp {
                        let (opt_c, val_c, key_c) = if r.cells.len() >= 6 {
                            (&r.cells[3], &r.cells[4], &r.cells[5])
                        } else if r.cells.len() >= 3 {
                            (&r.cells[0], &r.cells[1], &r.cells[2])
                        } else {
                            continue;
                        };
                        let letter = opt_c.plain_text.trim().to_ascii_uppercase();
                        if matches!(letter.as_str(), "A" | "B" | "C" | "D" | "E") {
                            let (oh, oic) = resolve_images_in_html(
                                &val_c.html,
                                &archive.media,
                                &mode,
                                1,
                                nomor_soal,
                                &mut saved_images,
                                &mut written_cache,
                            )?;
                            item_imgs += oic;
                            opsi_map.insert(letter.clone(), oh);
                            if key_c.plain_text.trim().eq_ignore_ascii_case("v") && kunci.is_empty() {
                                kunci = letter;
                            }
                        }
                    }
                    if kunci.is_empty() {
                        total_skipped += 1;
                        warnings.push(format!(
                            "PG No.{nomor_soal} dilewati karena belum memiliki tanda kunci 'v'."
                        ));
                        continue;
                    }
                    count_pg += 1;
                    embedded_images_count += item_imgs;
                    items.push(ParsedSoalRecord {
                        jenis: 1,
                        nomor_soal,
                        soal_html,
                        opsi_a: opsi_map.remove("A").unwrap_or_default(),
                        opsi_b: opsi_map.remove("B").unwrap_or_default(),
                        opsi_c: opsi_map.remove("C").unwrap_or_default(),
                        opsi_d: opsi_map.remove("D").unwrap_or_default(),
                        opsi_e: opsi_map.remove("E").unwrap_or_default(),
                        kunci_summary: kunci.clone(),
                        jawaban: kunci,
                        embedded_images: item_imgs,
                    });
                }
                2 => {
                    let mut opsi_json = Map::new();
                    let mut kuncis: Vec<String> = Vec::new();
                    for r in &grp {
                        let (opt_c, val_c, key_c) = if r.cells.len() >= 6 {
                            (&r.cells[3], &r.cells[4], &r.cells[5])
                        } else if r.cells.len() >= 3 {
                            (&r.cells[0], &r.cells[1], &r.cells[2])
                        } else {
                            continue;
                        };
                        let letter = opt_c.plain_text.trim().to_ascii_lowercase();
                        if !letter.is_empty() && cell_has_content(val_c) {
                            let (oh, oic) = resolve_images_in_html(
                                &val_c.html,
                                &archive.media,
                                &mode,
                                2,
                                nomor_soal,
                                &mut saved_images,
                                &mut written_cache,
                            )?;
                            item_imgs += oic;
                            opsi_json.insert(letter.clone(), Value::String(oh));
                            if key_c.plain_text.trim().eq_ignore_ascii_case("v")
                                && !kuncis.contains(&letter)
                            {
                                kuncis.push(letter);
                            }
                        }
                    }
                    if opsi_json.is_empty() || kuncis.is_empty() {
                        total_skipped += 1;
                        warnings.push(format!(
                            "PG Kompleks No.{nomor_soal} dilewati karena opsi atau kunci 'v' kosong."
                        ));
                        continue;
                    }
                    count_kompleks += 1;
                    embedded_images_count += item_imgs;
                    let summary = kuncis
                        .iter()
                        .map(|s| s.to_ascii_uppercase())
                        .collect::<Vec<_>>()
                        .join(", ");
                    items.push(ParsedSoalRecord {
                        jenis: 2,
                        nomor_soal,
                        soal_html,
                        opsi_a: Value::Object(opsi_json).to_string(),
                        opsi_b: String::new(),
                        opsi_c: String::new(),
                        opsi_d: String::new(),
                        opsi_e: String::new(),
                        jawaban: json!(kuncis).to_string(),
                        kunci_summary: summary,
                        embedded_images: item_imgs,
                    });
                }
                3 => {
                    let mut baris_entries: Vec<(String, String)> = Vec::new();
                    let mut kolom_entries: Vec<(String, String)> = Vec::new();
                    let mut kunci_map: BTreeMap<String, Vec<String>> = BTreeMap::new();

                    for r in &grp {
                        let (kb_c, b_c, kk_c, k_c, mk_b, mk_k) = if r.cells.len() >= 9 {
                            (
                                &r.cells[3],
                                &r.cells[4],
                                &r.cells[5],
                                &r.cells[6],
                                &r.cells[7],
                                &r.cells[8],
                            )
                        } else if r.cells.len() >= 6 {
                            (
                                &r.cells[0],
                                &r.cells[1],
                                &r.cells[2],
                                &r.cells[3],
                                &r.cells[4],
                                &r.cells[5],
                            )
                        } else {
                            continue;
                        };

                        let kd_b = kb_c.plain_text.trim().to_ascii_uppercase();
                        if !kd_b.is_empty() && cell_has_content(b_c) {
                            let (bh, bic) = resolve_images_in_html(
                                &b_c.html,
                                &archive.media,
                                &mode,
                                3,
                                nomor_soal,
                                &mut saved_images,
                                &mut written_cache,
                            )?;
                            item_imgs += bic;
                            baris_entries.push((kd_b, bh));
                        }

                        let kd_k = kk_c.plain_text.trim().to_ascii_uppercase();
                        if !kd_k.is_empty() && cell_has_content(k_c) {
                            let (kh, kic) = resolve_images_in_html(
                                &k_c.html,
                                &archive.media,
                                &mode,
                                3,
                                nomor_soal,
                                &mut saved_images,
                                &mut written_cache,
                            )?;
                            item_imgs += kic;
                            kolom_entries.push((kd_k, kh));
                        }

                        let map_b = mk_b.plain_text.trim().to_ascii_uppercase();
                        let map_k = mk_k.plain_text.trim().to_ascii_uppercase();
                        if !map_b.is_empty() && !map_k.is_empty() {
                            let targets: Vec<String> = map_k
                                .split(',')
                                .map(|s| s.trim().to_ascii_uppercase())
                                .filter(|s| !s.is_empty())
                                .collect();
                            if !targets.is_empty() {
                                kunci_map.insert(map_b, targets);
                            }
                        }
                    }

                    if baris_entries.is_empty() || kolom_entries.is_empty() || kunci_map.is_empty() {
                        total_skipped += 1;
                        warnings.push(format!(
                            "Menjodohkan No.{nomor_soal} dilewati karena baris, kolom, atau kunci pasangan tidak lengkap."
                        ));
                        continue;
                    }

                    // Bangun matriks JSON paritas persis Cbtbanksoal.php:1308-1364
                    let mut matrix: Vec<Vec<String>> = Vec::with_capacity(baris_entries.len() + 1);
                    let mut header_row = Vec::with_capacity(kolom_entries.len() + 1);
                    header_row.push("#".to_string());
                    for (_, kh) in &kolom_entries {
                        header_row.push(kh.clone());
                    }
                    matrix.push(header_row);

                    let mut has_multi_per_row = false;
                    for (kd_b, bh) in &baris_entries {
                        let mut mrow = Vec::with_capacity(kolom_entries.len() + 1);
                        mrow.push(bh.clone());
                        let targets = kunci_map.get(kd_b);
                        let mut ones = 0usize;
                        for (kd_k, _) in &kolom_entries {
                            let matched = targets.map(|v| v.contains(kd_k)).unwrap_or(false);
                            if matched {
                                ones += 1;
                                mrow.push("1".to_string());
                            } else {
                                mrow.push("0".to_string());
                            }
                        }
                        if ones > 1 {
                            has_multi_per_row = true;
                        }
                        matrix.push(mrow);
                    }

                    let model = if matrix.len() == matrix[0].len() {
                        "1"
                    } else {
                        "2"
                    };
                    let mtype = if has_multi_per_row { "1" } else { "2" };
                    let jw_obj = json!({
                        "model": model,
                        "type": mtype,
                        "jawaban": matrix
                    });
                    let summary = kunci_map
                        .iter()
                        .map(|(b, ks)| format!("{b}->{}", ks.join(",")))
                        .collect::<Vec<_>>()
                        .join("; ");

                    count_jodohkan += 1;
                    embedded_images_count += item_imgs;
                    items.push(ParsedSoalRecord {
                        jenis: 3,
                        nomor_soal,
                        soal_html,
                        opsi_a: String::new(),
                        opsi_b: String::new(),
                        opsi_c: String::new(),
                        opsi_d: String::new(),
                        opsi_e: String::new(),
                        jawaban: jw_obj.to_string(),
                        kunci_summary: summary,
                        embedded_images: item_imgs,
                    });
                }
                4 => {
                    let ans = first
                        .cells
                        .get(3)
                        .map(|c| c.plain_text.trim().to_string())
                        .unwrap_or_default();
                    if ans.is_empty() {
                        total_skipped += 1;
                        warnings.push(format!(
                            "Isian Singkat No.{nomor_soal} dilewati karena kunci jawaban kosong."
                        ));
                        continue;
                    }
                    count_isian += 1;
                    embedded_images_count += item_imgs;
                    items.push(ParsedSoalRecord {
                        jenis: 4,
                        nomor_soal,
                        soal_html,
                        opsi_a: String::new(),
                        opsi_b: String::new(),
                        opsi_c: String::new(),
                        opsi_d: String::new(),
                        opsi_e: String::new(),
                        kunci_summary: ans.clone(),
                        jawaban: ans,
                        embedded_images: item_imgs,
                    });
                }
                _ => {
                    let Some(ans_cell) = first.cells.get(3) else {
                        total_skipped += 1;
                        continue;
                    };
                    if !cell_has_content(ans_cell) {
                        total_skipped += 1;
                        warnings.push(format!(
                            "Esai No.{nomor_soal} dilewati karena rubrik/jawaban kosong."
                        ));
                        continue;
                    }
                    let (ans_html, aic) = resolve_images_in_html(
                        &ans_cell.html,
                        &archive.media,
                        &mode,
                        5,
                        nomor_soal,
                        &mut saved_images,
                        &mut written_cache,
                    )?;
                    item_imgs += aic;
                    let summary = ans_cell
                        .plain_text
                        .trim()
                        .chars()
                        .take(80)
                        .collect::<String>();
                    count_esai += 1;
                    embedded_images_count += item_imgs;
                    items.push(ParsedSoalRecord {
                        jenis: 5,
                        nomor_soal,
                        soal_html,
                        opsi_a: String::new(),
                        opsi_b: String::new(),
                        opsi_c: String::new(),
                        opsi_d: String::new(),
                        opsi_e: String::new(),
                        jawaban: ans_html,
                        kunci_summary: if summary.is_empty() {
                            "[Gambar/HTML]".into()
                        } else {
                            summary
                        },
                        embedded_images: item_imgs,
                    });
                }
            }
        }
    }

    Ok(ParsedSoalBundle {
        items,
        total_skipped,
        count_pg,
        count_kompleks,
        count_jodohkan,
        count_isian,
        count_esai,
        embedded_images_count,
        saved_images,
        warnings,
    })
}

pub fn build_docx_preview(filename: String, bytes: &[u8]) -> Result<DocxImportPreview, String> {
    let bundle = parse_soal_docx(bytes, ImageOutputMode::DataUriPreview)?;
    let items: Vec<DocxSoalPreviewItem> = bundle
        .items
        .into_iter()
        .map(|r| DocxSoalPreviewItem {
            jenis: r.jenis,
            nomor_soal: r.nomor_soal,
            soal_html: r.soal_html,
            opsi_a: r.opsi_a,
            opsi_b: r.opsi_b,
            opsi_c: r.opsi_c,
            opsi_d: r.opsi_d,
            opsi_e: r.opsi_e,
            jawaban: r.jawaban,
            kunci_summary: r.kunci_summary,
            embedded_images: r.embedded_images,
        })
        .collect();

    Ok(DocxImportPreview {
        filename,
        total_valid: items.len(),
        total_skipped: bundle.total_skipped,
        count_pg: bundle.count_pg,
        count_kompleks: bundle.count_kompleks,
        count_jodohkan: bundle.count_jodohkan,
        count_isian: bundle.count_isian,
        count_esai: bundle.count_esai,
        embedded_images_count: bundle.embedded_images_count,
        warnings: bundle.warnings,
        items,
    })
}

/// Parsing template `format_mapel.docx` (`NO | MATA PELAJARAN | KODE`)
pub fn parse_mapel_docx(bytes: &[u8]) -> Result<Vec<DocxMapelRow>, String> {
    let archive = read_docx_archive(bytes)?;
    let mut out = Vec::new();
    for tbl in &archive.tables {
        for (ri, r) in tbl.rows.iter().enumerate() {
            if ri == 0 || r.cells.len() < 3 {
                continue;
            }
            let nama = r.cells[1].plain_text.trim().to_string();
            let kode = r.cells[2].plain_text.trim().to_string();
            if !nama.is_empty() && !kode.is_empty() {
                out.push(DocxMapelRow {
                    nama_mapel: nama,
                    kode,
                });
            }
        }
    }
    Ok(out)
}

/// Parsing template `format_jurusan.docx` (`NO | JURUSAN | KODE`)
pub fn parse_jurusan_docx(bytes: &[u8]) -> Result<Vec<DocxJurusanRow>, String> {
    let archive = read_docx_archive(bytes)?;
    let mut out = Vec::new();
    for tbl in &archive.tables {
        for (ri, r) in tbl.rows.iter().enumerate() {
            if ri == 0 || r.cells.len() < 3 {
                continue;
            }
            let nama = r.cells[1].plain_text.trim().to_string();
            let kode = r.cells[2].plain_text.trim().to_string();
            if !nama.is_empty() && !kode.is_empty() {
                out.push(DocxJurusanRow {
                    nama_jurusan: nama,
                    kode_jurusan: kode,
                });
            }
        }
    }
    Ok(out)
}

/// Parsing template `format_guru.docx` (`NO | NAMA | NIP | KODE | USERNAME | PASSWORD | FOTO`)
pub fn parse_guru_docx(bytes: &[u8]) -> Result<Vec<DocxGuruRow>, String> {
    let archive = read_docx_archive(bytes)?;
    let mut out = Vec::new();
    for tbl in &archive.tables {
        for (ri, r) in tbl.rows.iter().enumerate() {
            if ri == 0 || r.cells.len() < 6 {
                continue;
            }
            let nama = r.cells[1].plain_text.trim().to_string();
            let nip = r.cells[2].plain_text.trim().to_string();
            let kode = r.cells[3].plain_text.trim().to_string();
            let username = r.cells[4].plain_text.trim().to_string();
            let password = r.cells[5].plain_text.trim().to_string();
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
    }
    Ok(out)
}

fn html_to_plain_for_docx(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag_buf = String::new();
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                tag_buf.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag_buf.trim().to_ascii_lowercase();
                if t.starts_with("br") || t.starts_with("/p") || t.starts_with("/div") || t.starts_with("/li") {
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                }
            }
            _ if in_tag => tag_buf.push(ch),
            _ => out.push(ch),
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&ndash;", "-")
        .replace("&mdash;", "-")
        .trim()
        .to_string()
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c == '\n' || c == '\r' || c == '\t' || (!c.is_control()) => out.push(c),
            _ => {}
        }
    }
    out
}

fn w_para(text: &str, bold: bool) -> String {
    let mut out = String::new();
    let lines: Vec<&str> = if text.is_empty() { vec![""] } else { text.split('\n').collect() };
    for line in lines {
        out.push_str("<w:p><w:r>");
        if bold {
            out.push_str("<w:rPr><w:b/></w:rPr>");
        }
        out.push_str("<w:t xml:space=\"preserve\">");
        out.push_str(&xml_escape(line));
        out.push_str("</w:t></w:r></w:p>");
    }
    out
}

fn w_cell(text: &str, vmerge: Option<&str>, bold: bool, shading: Option<&str>) -> String {
    let mut out = String::from("<w:tc><w:tcPr>");
    if let Some(vm) = vmerge {
        if vm == "restart" {
            out.push_str("<w:vMerge w:val=\"restart\"/>");
        } else {
            out.push_str("<w:vMerge/>");
        }
    }
    if let Some(shd) = shading {
        out.push_str(&format!("<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{shd}\"/>"));
    }
    out.push_str("</w:tcPr>");
    out.push_str(&w_para(text, bold));
    out.push_str("</w:tc>");
    out
}

fn w_tbl_open() -> &'static str {
    "<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>\
     <w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
     <w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
     <w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
     <w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
     <w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
     <w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"000000\"/>\
     </w:tblBorders></w:tblPr>"
}

/// Menghasilkan file Microsoft Word (`.docx`) 100% Pure-Rust berisi 5 tabel soal (paritas tombol "Download Soal" di legacy `detail.php`).
pub fn build_bank_soals_docx(detail: &BankDetailPayload) -> Result<Vec<u8>, String> {
    let mut body = String::with_capacity(32 * 1024);
    body.push_str(&w_para(
        &format!(
            "BANK SOAL: {} — {} (Tingkat {} | Guru: {})",
            detail.bank.bank_kode, detail.bank.nama_mapel, detail.bank.bank_level, detail.bank.nama_guru
        ),
        true,
    ));
    body.push_str(&w_para("", false));

    let pg: Vec<&SoalItem> = detail.soals.iter().filter(|s| s.jenis == 1).collect();
    let kom: Vec<&SoalItem> = detail.soals.iter().filter(|s| s.jenis == 2).collect();
    let jod: Vec<&SoalItem> = detail.soals.iter().filter(|s| s.jenis == 3).collect();
    let isi: Vec<&SoalItem> = detail.soals.iter().filter(|s| s.jenis == 4).collect();
    let ess: Vec<&SoalItem> = detail.soals.iter().filter(|s| s.jenis == 5).collect();

    // I. Pilihan Ganda
    body.push_str(&w_para("I. Soal Pilihan Ganda", true));
    body.push_str(w_tbl_open());
    body.push_str("<w:tr>");
    for h in ["NO", "SOAL", "JENIS", "OPSI", "JAWABAN", "KUNCI"] {
        body.push_str(&w_cell(h, None, true, Some("E2E8F0")));
    }
    body.push_str("</w:tr>");
    let opsi_max = detail.bank.opsi.clamp(3, 5) as usize;
    for s in pg {
        let soal_txt = html_to_plain_for_docx(&s.soal);
        let ans = s.jawaban.trim().to_ascii_uppercase();
        let opts = [
            ("A", html_to_plain_for_docx(&s.opsi_a)),
            ("B", html_to_plain_for_docx(&s.opsi_b)),
            ("C", html_to_plain_for_docx(&s.opsi_c)),
            ("D", html_to_plain_for_docx(&s.opsi_d)),
            ("E", html_to_plain_for_docx(&s.opsi_e)),
        ];
        let no_str = s.nomor_soal.to_string();
        for (oi, (lbl, txt)) in opts.iter().take(opsi_max).enumerate() {
            let vm = if oi == 0 { Some("restart") } else { Some("continue") };
            let kunci = if ans == *lbl { "V" } else { "" };
            body.push_str("<w:tr>");
            body.push_str(&w_cell(if oi == 0 { &no_str } else { "" }, vm, false, None));
            body.push_str(&w_cell(if oi == 0 { &soal_txt } else { "" }, vm, false, None));
            body.push_str(&w_cell(if oi == 0 { "1" } else { "" }, vm, false, None));
            body.push_str(&w_cell(lbl, None, false, None));
            body.push_str(&w_cell(txt, None, false, None));
            body.push_str(&w_cell(kunci, None, true, None));
            body.push_str("</w:tr>");
        }
    }
    body.push_str("</w:tbl>");
    body.push_str(&w_para("", false));

    // II. Pilihan Ganda Kompleks
    if !kom.is_empty() {
        body.push_str(&w_para("II. Soal Pilihan Ganda Kompleks", true));
        body.push_str(w_tbl_open());
        body.push_str("<w:tr>");
        for h in ["NO", "SOAL", "JENIS", "OPSI", "JAWABAN", "KUNCI"] {
            body.push_str(&w_cell(h, None, true, Some("E2E8F0")));
        }
        body.push_str("</w:tr>");
        for s in kom {
            let soal_txt = html_to_plain_for_docx(&s.soal);
            let mut opts: Vec<(String, String)> = Vec::new();
            if let Some(Value::Object(map)) = parse_json_or_php_serialized(&s.opsi_a) {
                let mut pairs: Vec<(String, String)> = map
                    .into_iter()
                    .map(|(k, v)| (k.to_ascii_uppercase(), html_to_plain_for_docx(v.as_str().unwrap_or(""))))
                    .collect();
                pairs.sort_by(|a, b| a.0.cmp(&b.0));
                opts = pairs;
            }
            if opts.is_empty() {
                opts.push(("A".into(), html_to_plain_for_docx(&s.opsi_a)));
            }
            let kunci_set: Vec<String> = parse_json_or_php_serialized(&s.jawaban)
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|v| v.as_str().map(|x| x.trim().to_ascii_uppercase()))
                .collect();
            let no_str = s.nomor_soal.to_string();
            for (oi, (lbl, txt)) in opts.iter().enumerate() {
                let vm = if oi == 0 { Some("restart") } else { Some("continue") };
                let kunci = if kunci_set.contains(lbl) { "V" } else { "" };
                body.push_str("<w:tr>");
                body.push_str(&w_cell(if oi == 0 { &no_str } else { "" }, vm, false, None));
                body.push_str(&w_cell(if oi == 0 { &soal_txt } else { "" }, vm, false, None));
                body.push_str(&w_cell(if oi == 0 { "2" } else { "" }, vm, false, None));
                body.push_str(&w_cell(lbl, None, false, None));
                body.push_str(&w_cell(txt, None, false, None));
                body.push_str(&w_cell(kunci, None, true, None));
                body.push_str("</w:tr>");
            }
        }
        body.push_str("</w:tbl>");
        body.push_str(&w_para("", false));
    }

    // III. Menjodohkan
    if !jod.is_empty() {
        body.push_str(&w_para("III. Soal Menjodohkan", true));
        body.push_str(w_tbl_open());
        body.push_str("<w:tr>");
        for h in [
            "NO",
            "SOAL",
            "JENIS",
            "KODE BARIS",
            "NAMA BARIS",
            "KODE KOLOM",
            "NAMA KOLOM",
            "KUNCI BARIS",
            "KUNCI KOLOM",
        ] {
            body.push_str(&w_cell(h, None, true, Some("E2E8F0")));
        }
        body.push_str("</w:tr>");
        for s in jod {
            let no_str = s.nomor_soal.to_string();
            let soal_txt = html_to_plain_for_docx(&s.soal);
            let mat = parse_json_or_php_serialized(&s.jawaban)
                .and_then(|v| v.get("jawaban").and_then(|x| x.as_array()).cloned())
                .unwrap_or_default();
            let cols: Vec<String> = mat
                .first()
                .and_then(|r| r.as_array())
                .map(|a| a.iter().skip(1).map(|v| html_to_plain_for_docx(v.as_str().unwrap_or(""))).collect())
                .unwrap_or_default();
            let rows_data: Vec<(String, Vec<String>)> = mat
                .iter()
                .skip(1)
                .filter_map(|r| r.as_array())
                .map(|a| {
                    let rname = html_to_plain_for_docx(a.first().and_then(|v| v.as_str()).unwrap_or(""));
                    let mut hits = Vec::new();
                    for (ci, cell) in a.iter().skip(1).enumerate() {
                        if cell.as_str() == Some("1") || cell.as_i64() == Some(1) {
                            hits.push(((b'A' + (ci as u8)) as char).to_string());
                        }
                    }
                    (rname, hits)
                })
                .collect();
            let n = rows_data.len().max(cols.len()).max(1);
            for i in 0..n {
                let vm = if i == 0 { Some("restart") } else { Some("continue") };
                let rcode = if i < rows_data.len() { (i + 1).to_string() } else { String::new() };
                let rname = rows_data.get(i).map(|x| x.0.as_str()).unwrap_or("");
                let ccode = if i < cols.len() { ((b'A' + (i as u8)) as char).to_string() } else { String::new() };
                let cname = cols.get(i).map(|x| x.as_str()).unwrap_or("");
                let kbaris = if i < rows_data.len() { (i + 1).to_string() } else { String::new() };
                let kkolom = rows_data
                    .get(i)
                    .map(|x| x.1.join(", "))
                    .unwrap_or_default();
                body.push_str("<w:tr>");
                body.push_str(&w_cell(if i == 0 { &no_str } else { "" }, vm, false, None));
                body.push_str(&w_cell(if i == 0 { &soal_txt } else { "" }, vm, false, None));
                body.push_str(&w_cell(if i == 0 { "3" } else { "" }, vm, false, None));
                body.push_str(&w_cell(&rcode, None, false, None));
                body.push_str(&w_cell(rname, None, false, None));
                body.push_str(&w_cell(&ccode, None, false, None));
                body.push_str(&w_cell(cname, None, false, None));
                body.push_str(&w_cell(&kbaris, None, true, None));
                body.push_str(&w_cell(&kkolom, None, true, None));
                body.push_str("</w:tr>");
            }
        }
        body.push_str("</w:tbl>");
        body.push_str(&w_para("", false));
    }

    // IV. Isian Singkat
    if !isi.is_empty() {
        body.push_str(&w_para("IV. Soal Isian Singkat", true));
        body.push_str(w_tbl_open());
        body.push_str("<w:tr>");
        for h in ["NO", "SOAL", "JENIS", "JAWABAN BENAR"] {
            body.push_str(&w_cell(h, None, true, Some("E2E8F0")));
        }
        body.push_str("</w:tr>");
        for s in isi {
            body.push_str("<w:tr>");
            body.push_str(&w_cell(&s.nomor_soal.to_string(), None, false, None));
            body.push_str(&w_cell(&html_to_plain_for_docx(&s.soal), None, false, None));
            body.push_str(&w_cell("4", None, false, None));
            body.push_str(&w_cell(&html_to_plain_for_docx(&s.jawaban), None, true, None));
            body.push_str("</w:tr>");
        }
        body.push_str("</w:tbl>");
        body.push_str(&w_para("", false));
    }

    // V. Essai / Uraian
    if !ess.is_empty() {
        body.push_str(&w_para("V. Soal Essai / Uraian", true));
        body.push_str(w_tbl_open());
        body.push_str("<w:tr>");
        for h in ["NO", "SOAL", "JENIS", "JAWABAN BENAR"] {
            body.push_str(&w_cell(h, None, true, Some("E2E8F0")));
        }
        body.push_str("</w:tr>");
        for s in ess {
            body.push_str("<w:tr>");
            body.push_str(&w_cell(&s.nomor_soal.to_string(), None, false, None));
            body.push_str(&w_cell(&html_to_plain_for_docx(&s.soal), None, false, None));
            body.push_str(&w_cell("5", None, false, None));
            body.push_str(&w_cell(&html_to_plain_for_docx(&s.jawaban), None, false, None));
            body.push_str("</w:tr>");
        }
        body.push_str("</w:tbl>");
    }

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>{body}<w:sectPr/></w:body>
</w:document>"#
    );

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#;

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default();
        zw.start_file("[Content_Types].xml", opts).map_err(|e| e.to_string())?;
        zw.write_all(content_types.as_bytes()).map_err(|e| e.to_string())?;
        zw.start_file("_rels/.rels", opts).map_err(|e| e.to_string())?;
        zw.write_all(root_rels.as_bytes()).map_err(|e| e.to_string())?;
        zw.start_file("word/_rels/document.xml.rels", opts).map_err(|e| e.to_string())?;
        zw.write_all(doc_rels.as_bytes()).map_err(|e| e.to_string())?;
        zw.start_file("word/document.xml", opts).map_err(|e| e.to_string())?;
        zw.write_all(document_xml.as_bytes()).map_err(|e| e.to_string())?;
        zw.finish().map_err(|e| e.to_string())?;
    }
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    #[test]
    fn parses_real_legacy_format_soal_akm_docx() {
        let path = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_soal_akm.docx");
        if !path.exists() {
            return;
        }
        let bytes = std::fs::read(path).expect("read legacy format_soal_akm.docx");
        let preview = build_docx_preview("format_soal_akm.docx".into(), &bytes)
            .expect("must parse real Garuda CBT template cleanly");

        assert!(preview.count_pg >= 1, "expected >=1 PG in template");
        assert!(preview.count_kompleks >= 1, "expected >=1 PG Kompleks");
        assert!(preview.count_jodohkan >= 1, "expected >=1 Menjodohkan");
        assert!(preview.count_isian >= 1, "expected >=1 Isian");
        assert!(preview.count_esai >= 1, "expected >=1 Esai");

        let pg1 = preview.items.iter().find(|i| i.jenis == 1).unwrap();
        assert_eq!(pg1.jawaban, "C");
        assert!(pg1.opsi_c.contains("Habibi"));

        let kom1 = preview.items.iter().find(|i| i.jenis == 2).unwrap();
        let kom_keys: Vec<String> = serde_json::from_str(&kom1.jawaban).unwrap();
        assert_eq!(kom_keys, vec!["b", "d", "e"]);

        let jod1 = preview.items.iter().find(|i| i.jenis == 3).unwrap();
        let jod_val: Value = serde_json::from_str(&jod1.jawaban).unwrap();
        assert_eq!(jod_val["type"].as_str(), Some("1"));
        assert!(jod_val["jawaban"].as_array().unwrap().len() >= 4);
    }

    #[test]
    fn parses_real_legacy_master_docx_templates() {
        let mapel_path = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_mapel.docx");
        if mapel_path.exists() {
            let rows = parse_mapel_docx(&std::fs::read(mapel_path).unwrap()).unwrap();
            assert!(!rows.is_empty());
            assert_eq!(rows[0].kode, "BIND");
        }
        let jur_path = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_jurusan.docx");
        if jur_path.exists() {
            let rows = parse_jurusan_docx(&std::fs::read(jur_path).unwrap()).unwrap();
            assert!(!rows.is_empty());
            assert_eq!(rows[0].kode_jurusan, "TKJ");
        }
        let guru_path = Path::new(r"C:\laragon\www\cbt\uploads\import\format\format_guru.docx");
        if guru_path.exists() {
            let rows = parse_guru_docx(&std::fs::read(guru_path).unwrap()).unwrap();
            assert!(!rows.is_empty());
            assert_eq!(rows[0].username, "saya");
        }
    }

    #[test]
    fn extracts_embedded_image_and_formatting_from_synthetic_docx() {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut cursor);
            let opts = SimpleFileOptions::default();
            zw.start_file("word/_rels/document.xml.rels", opts).unwrap();
            zw.write_all(
                br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>
</Relationships>"#,
            )
            .unwrap();
            zw.start_file("word/media/image1.png", opts).unwrap();
            zw.write_all(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])
                .unwrap();
            zw.start_file("word/document.xml", opts).unwrap();
            zw.write_all(
                br#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <w:body>
    <w:tbl>
      <w:tr>
        <w:tc><w:p><w:r><w:t>NO</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>SOAL</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>JENIS</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>OPSI</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>JAWABAN</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>KUNCI</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Perhatikan gambar</w:t></w:r><w:r><w:drawing><a:blip r:embed="rId9"/></w:drawing></w:r></w:p></w:tc>
        <w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>H</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t></w:r><w:r><w:t>O</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>V</w:t></w:r></w:p></w:tc>
      </w:tr>
      <w:tr>
        <w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc>
        <w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc>
        <w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc>
        <w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc>
        <w:tc><w:p><w:r><w:t>CO2</w:t></w:r></w:p></w:tc>
        <w:tc><w:p/></w:tc>
      </w:tr>
    </w:tbl>
  </w:body>
</w:document>"#,
            )
            .unwrap();
            zw.finish().unwrap();
        }
        let preview = build_docx_preview("test.docx".into(), cursor.get_ref()).unwrap();
        assert_eq!(preview.total_valid, 1);
        assert_eq!(preview.embedded_images_count, 1);
        assert!(preview.items[0].soal_html.contains("<b>Perhatikan gambar</b>"));
        assert!(preview.items[0].soal_html.contains("data:image/png;base64,"));
        assert_eq!(preview.items[0].opsi_a, "H<sub>2</sub>O");
        assert_eq!(preview.items[0].jawaban, "A");
    }

    #[test]
    fn exports_and_reimports_bank_soals_docx_roundtrip() {
        use cbt_shared::cbt::{BankDetailPayload, BankSoalRow, SoalItem};

        let detail = BankDetailPayload {
            bank: BankSoalRow {
                id_bank: 188,
                bank_kode: "KIMIA_X".into(),
                bank_nama: "Kimia X".into(),
                bank_level: "10".into(),
                bank_kelas_ids: vec![1],
                kelas_names: vec!["X-1".into()],
                bank_mapel_id: Some(56),
                nama_mapel: "Kimia".into(),
                bank_jurusan_id: 0,
                bank_guru_id: Some(9),
                nama_guru: "Guru Kimia".into(),
                opsi: 5,
                kkm: 75,
                jml_soal: 1,
                tampil_pg: 1,
                bobot_pg: 25,
                jml_kompleks: 1,
                tampil_kompleks: 1,
                bobot_kompleks: 25,
                jml_jodohkan: 1,
                tampil_jodohkan: 1,
                bobot_jodohkan: 20,
                jml_isian: 1,
                tampil_isian: 1,
                bobot_isian: 15,
                jml_esai: 1,
                tampil_esai: 1,
                bobot_esai: 15,
                total_tampil: 5,
                soal_terisi: 5,
                status: 1,
                status_soal: 1,
                soal_agama: "-".into(),
                dipakai_jadwal: 0,
                total_siswa: 0,
            },
            soals: vec![
                SoalItem {
                    id_soal: 1,
                    bank_id: 188,
                    mapel_id: 56,
                    jenis: 1,
                    nomor_soal: 1,
                    soal: "<p>Lambang unsur Emas adalah?</p>".into(),
                    opsi_a: "Ag".into(),
                    opsi_b: "Au".into(),
                    opsi_c: "Fe".into(),
                    opsi_d: "Cu".into(),
                    opsi_e: "Zn".into(),
                    jawaban: "B".into(),
                    tampilkan: 1,
                    id_tp_kurmer: None,
                    kode_tp: None,
                    level_kognitif: None,
                    skor_maksimal: None,
                    scoring_mode: None,
                    rubrik_penilaian: None,
                    penjelasan_kunci: None,
                    sumber_soal: None,
                },
                SoalItem {
                    id_soal: 2,
                    bank_id: 188,
                    mapel_id: 56,
                    jenis: 2,
                    nomor_soal: 1,
                    soal: "<p>Pilih gas mulia:</p>".into(),
                    opsi_a: r#"{"a":"Helium","b":"Oksigen","c":"Neon"}"#.into(),
                    opsi_b: String::new(),
                    opsi_c: String::new(),
                    opsi_d: String::new(),
                    opsi_e: String::new(),
                    jawaban: r#"["a","c"]"#.into(),
                    tampilkan: 1,
                    id_tp_kurmer: None,
                    kode_tp: None,
                    level_kognitif: None,
                    skor_maksimal: None,
                    scoring_mode: None,
                    rubrik_penilaian: None,
                    penjelasan_kunci: None,
                    sumber_soal: None,
                },
                SoalItem {
                    id_soal: 3,
                    bank_id: 188,
                    mapel_id: 56,
                    jenis: 3,
                    nomor_soal: 1,
                    soal: "<p>Jodohkan rumus kimia:</p>".into(),
                    opsi_a: String::new(),
                    opsi_b: String::new(),
                    opsi_c: String::new(),
                    opsi_d: String::new(),
                    opsi_e: String::new(),
                    jawaban: r##"{"model":"1","type":"2","jawaban":[["#","Air","Garam"],["H2O","1","0"],["NaCl","0","1"]]}"##.into(),
                    tampilkan: 1,
                    id_tp_kurmer: None,
                    kode_tp: None,
                    level_kognitif: None,
                    skor_maksimal: None,
                    scoring_mode: None,
                    rubrik_penilaian: None,
                    penjelasan_kunci: None,
                    sumber_soal: None,
                },
                SoalItem {
                    id_soal: 4,
                    bank_id: 188,
                    mapel_id: 56,
                    jenis: 4,
                    nomor_soal: 1,
                    soal: "<p>Nomor atom karbon adalah</p>".into(),
                    opsi_a: String::new(),
                    opsi_b: String::new(),
                    opsi_c: String::new(),
                    opsi_d: String::new(),
                    opsi_e: String::new(),
                    jawaban: "6".into(),
                    tampilkan: 1,
                    id_tp_kurmer: None,
                    kode_tp: None,
                    level_kognitif: None,
                    skor_maksimal: None,
                    scoring_mode: None,
                    rubrik_penilaian: None,
                    penjelasan_kunci: None,
                    sumber_soal: None,
                },
                SoalItem {
                    id_soal: 5,
                    bank_id: 188,
                    mapel_id: 56,
                    jenis: 5,
                    nomor_soal: 1,
                    soal: "<p>Jelaskan ikatan ion!</p>".into(),
                    opsi_a: String::new(),
                    opsi_b: String::new(),
                    opsi_c: String::new(),
                    opsi_d: String::new(),
                    opsi_e: String::new(),
                    jawaban: "<p>Serah terima elektron.</p>".into(),
                    tampilkan: 1,
                    id_tp_kurmer: None,
                    kode_tp: None,
                    level_kognitif: None,
                    skor_maksimal: None,
                    scoring_mode: None,
                    rubrik_penilaian: None,
                    penjelasan_kunci: None,
                    sumber_soal: None,
                },
            ],
            count_pg: 1,
            count_kompleks: 1,
            count_jodohkan: 1,
            count_isian: 1,
            count_esai: 1,
            total_siswa: 0,
        };

        let bytes = build_bank_soals_docx(&detail).expect("export docx must succeed");
        assert!(bytes.starts_with(b"PK"));
        let prev = build_docx_preview("roundtrip.docx".into(), &bytes)
            .expect("exported docx must re-import cleanly");
        assert_eq!(prev.count_pg, 1);
        assert_eq!(prev.count_kompleks, 1);
        assert_eq!(prev.count_jodohkan, 1);
        assert_eq!(prev.count_isian, 1);
        assert_eq!(prev.count_esai, 1);
        assert_eq!(prev.total_valid, 5);
    }
}
