//! Parser kompatibilitas ganda (JSON + PHP `serialize()`) untuk membaca kolom legacy
//! seperti `cbt_bank_soal.bank_kelas`, `jabatan_guru.mapel_kelas`, `cbt_siswa.jawaban`,
//! `cbt_siswa.pelanggaran`, dan `cbt_soal.opsi_a` secara non-destruktif.

use serde_json::{Map, Value};

/// Mem-parsing string JSON atau PHP `serialize()` menjadi `serde_json::Value`.
pub fn parse_json_or_php_serialized(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') || trimmed.starts_with('"') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            return Some(v);
        }
    }
    let mut cursor = PhpCursor::new(trimmed.as_bytes());
    cursor.parse_value()
}

/// Ekstrak daftar `kelas_id` dari format lama (`a:2:{i:0;a:1:{s:8:"kelas_id";s:2:"12";}}`)
/// maupun format baru JSON (`[{"kelas_id":"12"}]` atau `["12","13"]` atau `[12,13]`).
pub fn extract_kelas_ids(raw: &str) -> Vec<i32> {
    let Some(val) = parse_json_or_php_serialized(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match val {
        Value::Array(arr) => {
            for item in arr {
                collect_kelas_id(&item, &mut out);
            }
        }
        Value::Object(map) => {
            for (_, item) in map {
                collect_kelas_id(&item, &mut out);
            }
        }
        _ => {}
    }
    out
}

fn collect_kelas_id(item: &Value, out: &mut Vec<i32>) {
    match item {
        Value::Number(n) => {
            if let Some(id) = n.as_i64() {
                out.push(id as i32);
            }
        }
        Value::String(s) => {
            if let Ok(id) = s.trim().parse::<i32>() {
                out.push(id);
            }
        }
        Value::Object(obj) => {
            if let Some(k) = obj.get("kelas_id").or_else(|| obj.get("kelas")) {
                collect_kelas_id(k, out);
            }
        }
        _ => {}
    }
}

const MAX_PHP_DEPTH: usize = 32;
const MAX_PHP_NODES: usize = 100_000;

struct PhpCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
    nodes: usize,
}

impl<'a> PhpCursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            depth: 0,
            nodes: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn read_until(&mut self, delim: u8) -> Option<&'a str> {
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos] != delim {
            self.pos += 1;
        }
        if self.pos >= self.bytes.len() {
            return None;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        self.pos += 1; // skip delim
        Some(s)
    }

    fn parse_value(&mut self) -> Option<Value> {
        if self.depth >= MAX_PHP_DEPTH || self.nodes >= MAX_PHP_NODES {
            return None;
        }
        self.nodes += 1;
        let tag = self.peek()?;
        self.pos += 1;
        match tag {
            b'N' => {
                if self.consume(b';') {
                    Some(Value::Null)
                } else {
                    None
                }
            }
            b'b' => {
                if !self.consume(b':') {
                    return None;
                }
                let s = self.read_until(b';')?;
                Some(Value::Bool(s == "1"))
            }
            b'i' => {
                if !self.consume(b':') {
                    return None;
                }
                let s = self.read_until(b';')?;
                let n = s.parse::<i64>().ok()?;
                Some(Value::Number(n.into()))
            }
            b'd' => {
                if !self.consume(b':') {
                    return None;
                }
                let s = self.read_until(b';')?;
                let f = s.parse::<f64>().ok()?;
                serde_json::Number::from_f64(f).map(Value::Number)
            }
            b's' => {
                if !self.consume(b':') {
                    return None;
                }
                let len_str = self.read_until(b':')?;
                let len: usize = len_str.parse().ok()?;
                if !self.consume(b'"') {
                    return None;
                }
                if self.pos + len > self.bytes.len() {
                    return None;
                }
                let slice = &self.bytes[self.pos..self.pos + len];
                self.pos += len;
                if !self.consume(b'"') || !self.consume(b';') {
                    return None;
                }
                let text = String::from_utf8_lossy(slice).into_owned();
                Some(Value::String(text))
            }
            b'a' => {
                if !self.consume(b':') {
                    return None;
                }
                let count: usize = self.read_until(b':')?.parse().ok()?;
                self.parse_kv_block(count)
            }
            b'O' => {
                if !self.consume(b':') {
                    return None;
                }
                let cls_len: usize = self.read_until(b':')?.parse().ok()?;
                if !self.consume(b'"') || self.pos + cls_len > self.bytes.len() {
                    return None;
                }
                self.pos += cls_len;
                if !self.consume(b'"') || !self.consume(b':') {
                    return None;
                }
                let count: usize = self.read_until(b':')?.parse().ok()?;
                self.parse_kv_block(count)
            }
            _ => None,
        }
    }

    fn parse_kv_block(&mut self, count: usize) -> Option<Value> {
        if !self.consume(b'{') {
            return None;
        }
        // Cegah alokasi OOM (DoS) dari nilai count palsu seperti a:999999999:{
        let remaining = self.bytes.len().saturating_sub(self.pos);
        if count > remaining / 4 || count > MAX_PHP_NODES {
            return None;
        }
        self.depth += 1;
        let mut entries = Vec::with_capacity(count.min(4096));
        let mut sequential = true;
        for idx in 0..count {
            let Some(k) = self.parse_value() else {
                self.depth -= 1;
                return None;
            };
            let Some(v) = self.parse_value() else {
                self.depth -= 1;
                return None;
            };
            if k.as_i64() != Some(idx as i64) {
                sequential = false;
            }
            entries.push((k, v));
        }
        self.depth -= 1;
        if !self.consume(b'}') {
            return None;
        }
        if sequential {
            Some(Value::Array(entries.into_iter().map(|(_, v)| v).collect()))
        } else {
            let mut map = Map::new();
            for (k, v) in entries {
                let key = match k {
                    Value::String(s) => s,
                    Value::Number(n) => n.to_string(),
                    other => other.to_string(),
                };
                map.insert(key, v);
            }
            Some(Value::Object(map))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_php_serialized_bank_kelas() {
        let raw = r#"a:2:{i:0;a:1:{s:8:"kelas_id";s:2:"12";}i:1;a:1:{s:8:"kelas_id";s:2:"15";}}"#;
        assert_eq!(extract_kelas_ids(raw), vec![12, 15]);
    }

    #[test]
    fn parses_json_bank_kelas_variants() {
        assert_eq!(
            extract_kelas_ids(r#"[{"kelas_id":"7"},{"kelas_id":"9"}]"#),
            vec![7, 9]
        );
        assert_eq!(extract_kelas_ids(r#"["3","4"]"#), vec![3, 4]);
    }

    #[test]
    fn rejects_oom_and_deep_php_serialized_payloads() {
        assert!(parse_json_or_php_serialized("a:999999999:{").is_none());
        let deep = "a:1:{i:0;".repeat(64) + "N;" + &"}".repeat(64);
        assert!(parse_json_or_php_serialized(&deep).is_none());
    }
}
