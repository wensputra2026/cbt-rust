use leptos::prelude::*;

#[component]
pub fn ModuleQueuedPage(#[prop(into)] title: String, #[prop(into)] legacy_ref: String) -> impl IntoView {
    view! {
        <div class="card">
            <div class="card-header">{title.clone()}</div>
            <div class="card-body">
                <div class="alert alert-info">
                    <strong>"Status Migrasi Fase 4: Dalam Antrean Implementasi"</strong>
                    <p style="margin-top:0.35rem;">
                        "Menu ini sudah terdaftar pada inventaris paritas ("<code>{legacy_ref}</code>
                        ") dan akan dimigrasikan penuh secara bertahap pada Fase 4 sesuai "
                        <code>"docs/migration-mapping.md"</code>"."
                    </p>
                </div>
            </div>
        </div>
    }
}
