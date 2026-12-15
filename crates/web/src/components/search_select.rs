use leptos::prelude::*;
use web_sys::{HtmlElement, HtmlInputElement, KeyboardEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub disabled: bool,
}

impl SelectOption {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled: false,
        }
    }

    pub fn with_disabled(
        value: impl Into<String>,
        label: impl Into<String>,
        disabled: bool,
    ) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            disabled,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct PopoverRect {
    left: f64,
    top: f64,
    width: f64,
    open_up: bool,
}

fn compute_popover_rect(trigger: &HtmlElement) -> PopoverRect {
    let rect = trigger.get_bounding_client_rect();
    let win_w = web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(1280.0);
    let win_h = web_sys::window()
        .and_then(|w| w.inner_height().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(800.0);

    let width = rect.width().max(220.0).min((win_w - 24.0).max(220.0));
    let mut left = rect.left();
    if left + width > win_w - 12.0 {
        left = (win_w - width - 12.0).max(12.0);
    }
    let space_below = win_h - rect.bottom();
    let open_up = space_below < 260.0 && rect.top() > 260.0;
    let top = if open_up {
        (rect.top() - 6.0).max(12.0)
    } else {
        (rect.bottom() + 4.0).min((win_h - 40.0).max(12.0))
    };
    PopoverRect {
        left,
        top,
        width,
        open_up,
    }
}

/// Dropdown tunggal dengan fitur pencarian langsung (100% pure Rust/Leptos, pengganti Select2).
/// Menggunakan positioning `fixed` berbasis `getBoundingClientRect` agar tidak pernah terpotong
/// di dalam tabel (`overflow-x: auto`), modal, maupun kartu.
#[component]
pub fn SearchSelect(
    #[prop(into)] options: Signal<Vec<SelectOption>>,
    #[prop(into)] value: Signal<String>,
    on_change: Callback<String>,
    #[prop(default = "-- Pilih --")] placeholder: &'static str,
    #[prop(default = "Cari...")] search_placeholder: &'static str,
    #[prop(default = Signal::derive(|| false), into)] disabled: Signal<bool>,
    #[prop(default = "")] class: &'static str,
    #[prop(default = "")] style: &'static str,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let highlight = RwSignal::new(0usize);
    let pop_rect = RwSignal::new(PopoverRect::default());
    let trigger_ref = NodeRef::<leptos::html::Button>::new();
    let search_ref = NodeRef::<leptos::html::Input>::new();

    let selected_label = Memo::new(move |_| {
        let cur = value.get();
        options
            .get()
            .into_iter()
            .find(|o| o.value == cur)
            .map(|o| o.label)
    });

    let filtered = Memo::new(move |_| {
        let q = search.get().trim().to_ascii_lowercase();
        let all = options.get();
        if q.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|o| {
                    o.label.to_ascii_lowercase().contains(&q)
                        || o.value.to_ascii_lowercase().contains(&q)
                })
                .collect()
        }
    });

    Effect::new(move |_| {
        if open.get() {
            highlight.set(0);
            if let Some(inp) = search_ref.get() {
                let hi: &HtmlInputElement = &inp;
                let _ = hi.focus();
            }
        }
    });

    let toggle_open = move |_| {
        if disabled.get_untracked() {
            return;
        }
        let next = !open.get_untracked();
        if next {
            if let Some(btn) = trigger_ref.get() {
                let hel: &HtmlElement = &btn;
                pop_rect.set(compute_popover_rect(hel));
            }
            search.set(String::new());
        }
        open.set(next);
    };

    let on_keydown = move |ev: KeyboardEvent| {
        let key = ev.key();
        match key.as_str() {
            "Escape" => {
                ev.prevent_default();
                open.set(false);
            }
            "ArrowDown" => {
                ev.prevent_default();
                let len = filtered.get_untracked().len();
                if len > 0 {
                    highlight.update(|h| *h = (*h + 1) % len);
                }
            }
            "ArrowUp" => {
                ev.prevent_default();
                let len = filtered.get_untracked().len();
                if len > 0 {
                    highlight.update(|h| *h = if *h == 0 { len - 1 } else { *h - 1 });
                }
            }
            "Enter" => {
                ev.prevent_default();
                let list = filtered.get_untracked();
                let idx = highlight.get_untracked();
                let chosen = list
                    .get(idx)
                    .filter(|o| !o.disabled)
                    .or_else(|| list.iter().find(|o| !o.disabled));
                if let Some(opt) = chosen {
                    on_change.run(opt.value.clone());
                    open.set(false);
                }
            }
            _ => {}
        }
    };

    let wrap_cls = if class.is_empty() {
        "ss-wrap".to_string()
    } else {
        format!("ss-wrap {class}")
    };

    view! {
        <div class=wrap_cls style=style>
            <button
                node_ref=trigger_ref
                type="button"
                class=move || if open.get() { "ss-trigger open" } else { "ss-trigger" }
                disabled=move || disabled.get()
                on:click=toggle_open
            >
                <span class=move || if selected_label.get().is_some() { "ss-val" } else { "ss-val placeholder" }>
                    {move || selected_label.get().unwrap_or_else(|| placeholder.to_string())}
                </span>
                <span class="ss-caret">"▾"</span>
            </button>

            <Show when=move || open.get()>
                <div class="ss-backdrop" on:click=move |_| open.set(false)></div>
                <div
                    class="ss-menu"
                    style=move || {
                        let r = pop_rect.get();
                        let transform = if r.open_up { "translateY(-100%)" } else { "none" };
                        format!(
                            "left:{:.1}px; top:{:.1}px; width:{:.1}px; transform:{};",
                            r.left, r.top, r.width, transform
                        )
                    }
                >
                    <div class="ss-search-box">
                        <input
                            node_ref=search_ref
                            type="text"
                            class="ss-search-input"
                            placeholder=search_placeholder
                            prop:value=move || search.get()
                            on:input=move |ev| {
                                search.set(event_target_value(&ev));
                                highlight.set(0);
                            }
                            on:keydown=on_keydown
                        />
                    </div>
                    <div class="ss-list">
                        {move || {
                            let items = filtered.get();
                            let cur_val = value.get();
                            let hi = highlight.get();
                            if items.is_empty() {
                                return view! { <div class="ss-empty">"Tidak ditemukan hasil cocok"</div> }.into_any();
                            }
                            items.into_iter().enumerate().map(|(i, opt)| {
                                let is_sel = opt.value == cur_val;
                                let is_hi = i == hi && !opt.disabled;
                                let cls = match (opt.disabled, is_sel, is_hi) {
                                    (true, _, _) => "ss-opt disabled",
                                    (false, true, _) => "ss-opt selected",
                                    (false, false, true) => "ss-opt highlighted",
                                    (false, false, false) => "ss-opt",
                                };
                                let v_click = opt.value.clone();
                                let is_dis = opt.disabled;
                                view! {
                                    <button
                                        type="button"
                                        class=cls
                                        disabled=is_dis
                                        on:click=move |_| {
                                            if !is_dis {
                                                on_change.run(v_click.clone());
                                                open.set(false);
                                            }
                                        }
                                    >
                                        <span class="ss-opt-lbl">{opt.label}</span>
                                        {is_sel.then(|| view! { <span class="ss-check">"✓"</span> })}
                                    </button>
                                }
                            }).collect_view().into_any()
                        }}
                    </div>
                </div>
            </Show>
        </div>
    }
}

/// Multi-select dengan pencarian langsung dan chip/tag yang dapat dihapus (paritas Select2 `multiple`).
#[component]
pub fn MultiSearchSelect(
    #[prop(into)] options: Signal<Vec<SelectOption>>,
    #[prop(into)] selected: Signal<Vec<String>>,
    on_change: Callback<Vec<String>>,
    #[prop(default = "Pilih satu atau lebih...")] placeholder: &'static str,
    #[prop(default = "Cari pilihan...")] search_placeholder: &'static str,
    #[prop(default = Signal::derive(|| false), into)] disabled: Signal<bool>,
    #[prop(default = "")] class: &'static str,
    #[prop(default = "")] style: &'static str,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let search = RwSignal::new(String::new());
    let pop_rect = RwSignal::new(PopoverRect::default());
    let trigger_ref = NodeRef::<leptos::html::Div>::new();
    let search_ref = NodeRef::<leptos::html::Input>::new();

    let filtered = Memo::new(move |_| {
        let q = search.get().trim().to_ascii_lowercase();
        let all = options.get();
        if q.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|o| {
                    o.label.to_ascii_lowercase().contains(&q)
                        || o.value.to_ascii_lowercase().contains(&q)
                })
                .collect()
        }
    });

    Effect::new(move |_| {
        if open.get() {
            if let Some(inp) = search_ref.get() {
                let hi: &HtmlInputElement = &inp;
                let _ = hi.focus();
            }
        }
    });

    let toggle_open = move |_| {
        if disabled.get_untracked() {
            return;
        }
        let next = !open.get_untracked();
        if next {
            if let Some(div) = trigger_ref.get() {
                let hel: &HtmlElement = &div;
                pop_rect.set(compute_popover_rect(hel));
            }
            search.set(String::new());
        }
        open.set(next);
    };

    let toggle_item = Callback::new(move |val: String| {
        let mut cur = selected.get_untracked();
        if let Some(pos) = cur.iter().position(|x| x == &val) {
            cur.remove(pos);
        } else {
            cur.push(val);
        }
        on_change.run(cur);
    });

    let wrap_cls = if class.is_empty() {
        "ss-wrap".to_string()
    } else {
        format!("ss-wrap {class}")
    };

    view! {
        <div class=wrap_cls style=style>
            <div
                node_ref=trigger_ref
                class=move || {
                    let mut c = String::from("ss-multi-trigger");
                    if open.get() { c.push_str(" open"); }
                    if disabled.get() { c.push_str(" disabled"); }
                    c
                }
                on:click=toggle_open
            >
                <div class="ss-tags">
                    {move || {
                        let sel = selected.get();
                        let all_opts = options.get();
                        if sel.is_empty() {
                            return view! { <span class="ss-val placeholder">{placeholder}</span> }.into_any();
                        }
                        sel.into_iter().map(|val| {
                            let lbl = all_opts
                                .iter()
                                .find(|o| o.value == val)
                                .map(|o| o.label.clone())
                                .unwrap_or_else(|| val.clone());
                            let v_rem = val.clone();
                            view! {
                                <span class="ss-tag">
                                    <span>{lbl}</span>
                                    <button
                                        type="button"
                                        class="ss-tag-x"
                                        title="Hapus pilihan"
                                        on:click=move |ev| {
                                            ev.stop_propagation();
                                            if !disabled.get_untracked() {
                                                toggle_item.run(v_rem.clone());
                                            }
                                        }
                                    >"×"</button>
                                </span>
                            }
                        }).collect_view().into_any()
                    }}
                </div>
                <span class="ss-caret">"▾"</span>
            </div>

            <Show when=move || open.get()>
                <div class="ss-backdrop" on:click=move |_| open.set(false)></div>
                <div
                    class="ss-menu"
                    style=move || {
                        let r = pop_rect.get();
                        let transform = if r.open_up { "translateY(-100%)" } else { "none" };
                        format!(
                            "left:{:.1}px; top:{:.1}px; width:{:.1}px; transform:{};",
                            r.left, r.top, r.width, transform
                        )
                    }
                >
                    <div class="ss-search-box" style="display:flex; gap:0.35rem; align-items:center;">
                        <input
                            node_ref=search_ref
                            type="text"
                            class="ss-search-input"
                            style="flex:1;"
                            placeholder=search_placeholder
                            prop:value=move || search.get()
                            on:input=move |ev| search.set(event_target_value(&ev))
                            on:keydown=move |ev: KeyboardEvent| {
                                if ev.key() == "Escape" {
                                    ev.prevent_default();
                                    open.set(false);
                                }
                            }
                        />
                        <button
                            type="button"
                            class="btn btn-sm btn-outline"
                            style="padding:0.25rem 0.5rem; font-size:0.72rem;"
                            on:click=move |_| open.set(false)
                        >"Selesai"</button>
                    </div>
                    <div class="ss-list">
                        {move || {
                            let items = filtered.get();
                            let cur = selected.get();
                            if items.is_empty() {
                                return view! { <div class="ss-empty">"Tidak ditemukan hasil cocok"</div> }.into_any();
                            }
                            items.into_iter().map(|opt| {
                                let is_sel = cur.contains(&opt.value);
                                let cls = if opt.disabled {
                                    "ss-opt disabled"
                                } else if is_sel {
                                    "ss-opt selected"
                                } else {
                                    "ss-opt"
                                };
                                let v_click = opt.value.clone();
                                let is_dis = opt.disabled;
                                view! {
                                    <button
                                        type="button"
                                        class=cls
                                        disabled=is_dis
                                        on:click=move |_| {
                                            if !is_dis {
                                                toggle_item.run(v_click.clone());
                                            }
                                        }
                                    >
                                        <span class="ss-chk">{if is_sel { "☑" } else { "☐" }}</span>
                                        <span class="ss-opt-lbl">{opt.label}</span>
                                    </button>
                                }
                            }).collect_view().into_any()
                        }}
                    </div>
                </div>
            </Show>
        </div>
    }
}
