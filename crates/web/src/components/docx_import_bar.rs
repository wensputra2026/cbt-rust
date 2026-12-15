use crate::api::api_post_multipart;
use crate::state::AppContext;
use cbt_shared::cbt::MasterDocxImportResult;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{FormData, HtmlInputElement};

#[component]
pub fn DocxImportBar(
    label: &'static str,
    endpoint: &'static str,
    template_href: &'static str,
    template_filename: &'static str,
    #[prop(optional)] xlsx_endpoint: Option<&'static str>,
    #[prop(optional)] xlsx_template_href: Option<&'static str>,
    #[prop(optional)] xlsx_template_filename: Option<&'static str>,
    msg: RwSignal<Option<(bool, String)>>,
    on_done: Callback<()>,
) -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let busy_docx = RwSignal::new(false);
    let busy_xlsx = RwSignal::new(false);

    view! {
        <div style="display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:0.6rem; padding:0.65rem 0.9rem; margin-bottom:1rem; background:#f8fafc; border:1px solid var(--border); border-radius:10px;">
            <div style="display:flex; align-items:center; gap:0.5rem; flex-wrap:wrap;">
                <strong style="font-size:0.84rem;">{label}</strong>
                <a href=template_href download=template_filename class="btn btn-sm btn-outline">
                    "Template .docx"
                </a>
                {xlsx_template_href.map(|href| view! {
                    <a href=href download=xlsx_template_filename.unwrap_or("template.xlsx") class="btn btn-sm btn-outline">
                        "Template .xlsx"
                    </a>
                })}
            </div>
            <div style="display:flex; align-items:center; gap:0.45rem; flex-wrap:wrap;">
                <label class="btn btn-sm btn-primary" style="cursor:pointer; margin:0;">
                    {move || if busy_docx.get() { "Mengimpor .docx..." } else { "Import .docx" }}
                    <input
                        type="file"
                        accept=".docx,application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                        style="display:none;"
                        disabled=move || busy_docx.get()
                        on:change=move |ev| {
                            let Some(target) = ev.target() else { return; };
                            let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return; };
                            let Some(files) = input.files() else { return; };
                            let Some(file) = files.get(0) else { return; };
                            input.set_value("");
                            let csrf = ctx.csrf_token();
                            busy_docx.set(true);
                            spawn_local(async move {
                                let Ok(fd) = FormData::new() else {
                                    busy_docx.set(false);
                                    return;
                                };
                                let _ = fd.append_with_blob_and_filename("file", &file, &file.name());
                                match api_post_multipart::<MasterDocxImportResult>(endpoint, &fd, csrf.as_deref()).await {
                                    Ok(res) if res.success => {
                                        let text = res.data.map(|r| {
                                            format!(
                                                "{} (Total baris: {}, Berhasil: {}, Dilewati: {})",
                                                res.message, r.total_rows, r.inserted, r.skipped
                                            )
                                        }).unwrap_or(res.message);
                                        msg.set(Some((true, text)));
                                        on_done.run(());
                                    }
                                    Ok(res) => msg.set(Some((false, res.message))),
                                    Err(e) => msg.set(Some((false, e))),
                                }
                                busy_docx.set(false);
                            });
                        }
                    />
                </label>
                {xlsx_endpoint.map(|xep| view! {
                    <label class="btn btn-sm btn-success" style="cursor:pointer; margin:0;">
                        {move || if busy_xlsx.get() { "Mengimpor .xlsx..." } else { "Import Excel (.xlsx)" }}
                        <input
                            type="file"
                            accept=".xlsx,.xls,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,application/vnd.ms-excel"
                            style="display:none;"
                            disabled=move || busy_xlsx.get()
                            on:change=move |ev| {
                                let Some(target) = ev.target() else { return; };
                                let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return; };
                                let Some(files) = input.files() else { return; };
                                let Some(file) = files.get(0) else { return; };
                                input.set_value("");
                                let csrf = ctx.csrf_token();
                                busy_xlsx.set(true);
                                spawn_local(async move {
                                    let Ok(fd) = FormData::new() else {
                                        busy_xlsx.set(false);
                                        return;
                                    };
                                    let _ = fd.append_with_blob_and_filename("file", &file, &file.name());
                                    match api_post_multipart::<MasterDocxImportResult>(xep, &fd, csrf.as_deref()).await {
                                        Ok(res) if res.success => {
                                            let text = res.data.map(|r| {
                                                format!(
                                                    "{} (Total baris: {}, Berhasil: {}, Dilewati: {})",
                                                    res.message, r.total_rows, r.inserted, r.skipped
                                                )
                                            }).unwrap_or(res.message);
                                            msg.set(Some((true, text)));
                                            on_done.run(());
                                        }
                                        Ok(res) => msg.set(Some((false, res.message))),
                                        Err(e) => msg.set(Some((false, e))),
                                    }
                                    busy_xlsx.set(false);
                                });
                            }
                        />
                    </label>
                })}
            </div>
        </div>
    }
}

#[component]
pub fn ExcelImportBar(
    label: &'static str,
    endpoint: &'static str,
    template_href: &'static str,
    template_filename: &'static str,
    #[prop(optional)] export_href: Option<&'static str>,
    msg: RwSignal<Option<(bool, String)>>,
    on_done: Callback<()>,
) -> impl IntoView {
    let ctx = expect_context::<AppContext>();
    let busy = RwSignal::new(false);

    view! {
        <div style="display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:0.6rem; padding:0.65rem 0.9rem; margin-bottom:1rem; background:#f8fafc; border:1px solid var(--border); border-radius:10px;">
            <div style="display:flex; align-items:center; gap:0.5rem; flex-wrap:wrap;">
                <strong style="font-size:0.84rem;">{label}</strong>
                <a href=template_href download=template_filename class="btn btn-sm btn-outline">
                    "Download Template .xlsx"
                </a>
                {export_href.map(|eh| view! {
                    <a href=eh target="_blank" class="btn btn-sm btn-outline">
                        "Ekspor Data (.xlsx)"
                    </a>
                })}
            </div>
            <label class="btn btn-sm btn-success" style="cursor:pointer; margin:0;">
                {move || if busy.get() { "Mengimpor Excel..." } else { "Import Excel (.xlsx)" }}
                <input
                    type="file"
                    accept=".xlsx,.xls,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,application/vnd.ms-excel"
                    style="display:none;"
                    disabled=move || busy.get()
                    on:change=move |ev| {
                        let Some(target) = ev.target() else { return; };
                        let Ok(input) = target.dyn_into::<HtmlInputElement>() else { return; };
                        let Some(files) = input.files() else { return; };
                        let Some(file) = files.get(0) else { return; };
                        input.set_value("");
                        let csrf = ctx.csrf_token();
                        busy.set(true);
                        spawn_local(async move {
                            let Ok(fd) = FormData::new() else {
                                busy.set(false);
                                return;
                            };
                            let _ = fd.append_with_blob_and_filename("file", &file, &file.name());
                            match api_post_multipart::<MasterDocxImportResult>(endpoint, &fd, csrf.as_deref()).await {
                                Ok(res) if res.success => {
                                    let text = res.data.map(|r| {
                                        format!(
                                            "{} (Total baris: {}, Berhasil: {}, Dilewati: {})",
                                            res.message, r.total_rows, r.inserted, r.skipped
                                        )
                                    }).unwrap_or(res.message);
                                    msg.set(Some((true, text)));
                                    on_done.run(());
                                }
                                Ok(res) => msg.set(Some((false, res.message))),
                                Err(e) => msg.set(Some((false, e))),
                            }
                            busy.set(false);
                        });
                    }
                />
            </label>
        </div>
    }
}
