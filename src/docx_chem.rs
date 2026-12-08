use crate::security::sanitize_soal_html;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

#[derive(Debug, Clone)]
pub struct ParsedWordSoal {
    pub pertanyaan: String,
    pub opsi_a: String,
    pub opsi_b: String,
    pub opsi_c: String,
    pub opsi_d: String,
    pub opsi_e: String,
    pub kunci: String,
    pub tipe: String,
}

/// Membaca berkas .docx (OOXML + Word Equation OMML sub/sup) dan mengekstrak soal kimia lengkap!
pub fn parse_docx_soal(bytes: &[u8]) -> Result<Vec<ParsedWordSoal>, String> {
    let cursor = Cursor::new(bytes);
    let mut zip = ZipArchive::new(cursor).map_err(|e| format!("Berkas .docx tidak valid: {e}"))?;

    let mut doc_xml = String::new();
    {
        let mut f = zip
            .by_name("word/document.xml")
            .map_err(|_| "word/document.xml tidak ditemukan di dalam .docx".to_string())?;
        f.read_to_string(&mut doc_xml)
            .map_err(|e| format!("Gagal membaca isi Word: {e}"))?;
    }

    let paragraphs = extract_paragraphs_html(&doc_xml);
    let mut hasil: Vec<ParsedWordSoal> = Vec::new();
    let mut cur: Option<ParsedWordSoal> = None;

    for p in paragraphs {
        let plain = strip_tags(&p).trim().to_string();
        if plain.is_empty() {
            continue;
        }
        let upper = plain.to_uppercase();
        if let Some(rest) = strip_prefix_ci(&p, "SOAL:") {
            if let Some(prev) = cur.take() {
                if !prev.pertanyaan.is_empty() {
                    hasil.push(prev);
                }
            }
            cur = Some(ParsedWordSoal {
                pertanyaan: sanitize_soal_html(rest.trim()),
                opsi_a: String::new(),
                opsi_b: String::new(),
                opsi_c: String::new(),
                opsi_d: String::new(),
                opsi_e: String::new(),
                kunci: "A".into(),
                tipe: "pg".into(),
            });
        } else if let Some(s) = cur.as_mut() {
            if let Some(v) = strip_opt(&p, "A") {
                s.opsi_a = sanitize_soal_html(v.trim());
            } else if let Some(v) = strip_opt(&p, "B") {
                s.opsi_b = sanitize_soal_html(v.trim());
            } else if let Some(v) = strip_opt(&p, "C") {
                s.opsi_c = sanitize_soal_html(v.trim());
            } else if let Some(v) = strip_opt(&p, "D") {
                s.opsi_d = sanitize_soal_html(v.trim());
            } else if let Some(v) = strip_opt(&p, "E") {
                s.opsi_e = sanitize_soal_html(v.trim());
            } else if upper.starts_with("KUNCI:") {
                let k = plain[6..].trim().to_uppercase();
                if !k.is_empty() {
                    s.kunci = k;
                }
            } else if upper.starts_with("TIPE:") {
                let t = plain[5..].trim().to_lowercase();
                if matches!(
                    t.as_str(),
                    "pg" | "pg_kompleks" | "benar_salah" | "isian_singkat" | "esai" | "menjodohkan"
                ) {
                    s.tipe = t;
                }
            } else if s.opsi_a.is_empty() {
                s.pertanyaan.push_str("<br>");
                s.pertanyaan.push_str(&sanitize_soal_html(p.trim()));
            }
        }
    }
    if let Some(last) = cur {
        if !last.pertanyaan.is_empty() {
            hasil.push(last);
        }
    }
    Ok(hasil)
}

fn extract_paragraphs_html(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    let mut cur_p = String::new();
    let mut in_p = false;
    let mut in_t = false;
    let mut cur_vert = String::new();
    let mut is_bold = false;
    let mut is_italic = false;
    let mut omml_sub = false;
    let mut omml_sup = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                match name.as_str() {
                    "p" => {
                        in_p = true;
                        cur_p.clear();
                    }
                    "r" => {
                        cur_vert.clear();
                        is_bold = false;
                        is_italic = false;
                    }
                    "t" => in_t = true,
                    "sub" => omml_sub = true,
                    "sup" => omml_sup = true,
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                match name.as_str() {
                    "b" => is_bold = true,
                    "i" => is_italic = true,
                    "br" if in_p => cur_p.push_str("<br>"),
                    "vertAlign" => {
                        for a in e.attributes().flatten() {
                            if a.key.local_name().as_ref() == b"val" {
                                cur_vert = String::from_utf8_lossy(&a.value).to_string();
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) if in_p && in_t => {
                let txt = String::from_utf8_lossy(e.as_ref()).to_string();
                let mut piece = txt
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                if is_bold {
                    piece = format!("<strong>{piece}</strong>");
                }
                if is_italic {
                    piece = format!("<em>{piece}</em>");
                }
                if cur_vert == "subscript" || omml_sub {
                    piece = format!("<sub>{piece}</sub>");
                } else if cur_vert == "superscript" || omml_sup {
                    piece = format!("<sup>{piece}</sup>");
                }
                cur_p.push_str(&piece);
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                match name.as_str() {
                    "p" => {
                        in_p = false;
                        out.push(cur_p.clone());
                        cur_p.clear();
                    }
                    "t" => in_t = false,
                    "sub" => omml_sub = false,
                    "sup" => omml_sup = false,
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let plain = strip_tags(s);
    if plain.trim_start().to_uppercase().starts_with(prefix) {
        if let Some(idx) = s.to_uppercase().find(prefix) {
            return Some(&s[idx + prefix.len()..]);
        }
    }
    None
}

fn strip_opt<'a>(s: &'a str, letter: &str) -> Option<&'a str> {
    let p1 = format!("{letter}.");
    let p2 = format!("{letter})");
    strip_prefix_ci(s, &p1).or_else(|| strip_prefix_ci(s, &p2))
}

/// Menghasilkan berkas template resmi Microsoft Word (.docx) berisi contoh soal Rumus Kimia!
pub fn build_chemistry_docx_template() -> Result<Vec<u8>, String> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default();

        zip.start_file("[Content_Types].xml", opts).map_err(|e| e.to_string())?;
        zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#,
        ).map_err(|e| e.to_string())?;

        zip.start_file("_rels/.rels", opts).map_err(|e| e.to_string())?;
        zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#,
        ).map_err(|e| e.to_string())?;

        zip.start_file("word/document.xml", opts).map_err(|e| e.to_string())?;
        zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    <w:p><w:r><w:t>SOAL: Perhatikan reaksi netralisasi berikut: H</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t></w:r><w:r><w:t>SO</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>4</w:t></w:r><w:r><w:t> + 2 NaOH &#8594; Na</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t></w:r><w:r><w:t>SO</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>4</w:t></w:r><w:r><w:t> + 2 H</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>2</w:t></w:r><w:r><w:t>O. Ion sulfat memiliki muatan...</w:t></w:r></w:p>
    <w:p><w:r><w:t>A. SO</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>4</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>2-</w:t></w:r></w:p>
    <w:p><w:r><w:t>B. SO</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>3</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>2-</w:t></w:r></w:p>
    <w:p><w:r><w:t>C. HSO</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>4</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>-</w:t></w:r></w:p>
    <w:p><w:r><w:t>D. S</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>2-</w:t></w:r></w:p>
    <w:p><w:r><w:t>E. Na</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>+</w:t></w:r></w:p>
    <w:p><w:r><w:t>KUNCI: A</w:t></w:r></w:p>
  </w:body>
</w:document>"#,
        ).map_err(|e| e.to_string())?;
        zip.finish().map_err(|e| e.to_string())?;
    }
    Ok(buf.into_inner())
}
