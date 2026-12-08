use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use rust_xlsxwriter::{Format, Workbook};

/// Menghasilkan respons HTTP unduhan Microsoft Excel (.xlsx) resmi dengan format kepala tabel rapi.
pub fn xlsx_response(filename: &str, sheet_name: &str, headers: &[&str], rows: &[Vec<String>]) -> Response {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let _ = ws.set_name(sheet_name);

    let hdr_fmt = Format::new()
        .set_bold()
        .set_background_color(0x0F766E)
        .set_font_color(0xFFFFFF);

    for (col, h) in headers.iter().enumerate() {
        let _ = ws.write_string_with_format(0, col as u16, *h, &hdr_fmt);
    }

    for (r_idx, row) in rows.iter().enumerate() {
        for (c_idx, val) in row.iter().enumerate() {
            let _ = ws.write_string((r_idx + 1) as u32, c_idx as u16, val);
        }
    }
    ws.autofit();

    match wb.save_to_buffer() {
        Ok(buf) => (
            StatusCode::OK,
            [
                (
                    header::CONTENT_TYPE,
                    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string(),
                ),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{filename}\""),
                ),
            ],
            buf,
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Gagal menyusun berkas Excel: {e}"),
        )
            .into_response(),
    }
}
