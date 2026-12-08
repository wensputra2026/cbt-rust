/* CBT Garuda — Skrip SPA, Toast, Modal Konfirmasi Global, Ikon Mata, Searchable Select & Editor Kimia */
(function () {
  "use strict";

  // 1. Toast Notifikasi Melayang (Anti-dobel dengan jeda deduplikasi)
  var lastToastMsg = "";
  var lastToastAt = 0;
  function showToast(msg, isErr) {
    if (!msg) return;
    var now = Date.now();
    if (msg === lastToastMsg && (now - lastToastAt) < 1200) return;
    lastToastMsg = msg;
    lastToastAt = now;
    var stack = document.getElementById("toast-stack");
    if (!stack) {
      stack = document.createElement("div");
      stack.id = "toast-stack";
      stack.className = "toast-stack";
      document.body.appendChild(stack);
    }
    var item = document.createElement("div");
    item.className = "toast-item" + (isErr ? " err" : "");
    item.textContent = msg;
    stack.appendChild(item);
    setTimeout(function () {
      item.style.opacity = "0";
      setTimeout(function () { item.remove(); }, 250);
    }, 4200);
  }

  function scanFlashToasts(root) {
    var scope = root || document;
    var alerts = scope.querySelectorAll("[data-toast]");
    alerts.forEach(function (el) {
      if (el.dataset.toasted === "1") return;
      el.dataset.toasted = "1";
      showToast(el.getAttribute("data-toast"), el.getAttribute("data-toast-type") === "err");
    });
  }

  // 2. Ikon Mata SVG Universal pada Semua Input Kata Sandi
  var SVG_EYE_OPEN = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>';
  var SVG_EYE_OFF = '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24"/><line x1="1" y1="1" x2="23" y2="23"/></svg>';

  function enhancePasswords(root) {
    var scope = root || document;
    scope.querySelectorAll('input[type="password"]').forEach(function (inp) {
      if (inp.dataset.eyeAttached === "1") return;
      inp.dataset.eyeAttached = "1";
      var wrap = document.createElement("div");
      wrap.className = "pw-wrap";
      inp.parentNode.insertBefore(wrap, inp);
      wrap.appendChild(inp);
      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "pw-eye";
      btn.setAttribute("aria-label", "Tampilkan atau sembunyikan kata sandi");
      btn.innerHTML = SVG_EYE_OPEN;
      btn.addEventListener("click", function () {
        var show = inp.type === "password";
        inp.type = show ? "text" : "password";
        btn.innerHTML = show ? SVG_EYE_OFF : SVG_EYE_OPEN;
      });
      wrap.appendChild(btn);
    });
  }

  // 3. Modal Konfirmasi Global (data-konfirmasi)
  var pendingForm = null;
  function initConfirmModal() {
    var modal = document.getElementById("modal-konfirmasi-global");
    if (!modal || modal.dataset.bound === "1") return;
    modal.dataset.bound = "1";
    var btnCancel = document.getElementById("btn-konf-batal");
    var btnOk = document.getElementById("btn-konf-ya");
    if (btnCancel) {
      btnCancel.addEventListener("click", function () {
        modal.hidden = true;
        pendingForm = null;
      });
    }
    if (btnOk) {
      btnOk.addEventListener("click", function () {
        modal.hidden = true;
        if (pendingForm) {
          var f = pendingForm;
          pendingForm = null;
          f.dataset.confirmed = "1";
          f.submit();
        }
      });
    }
  }

  document.addEventListener("submit", function (e) {
    var form = e.target;
    if (!form || !form.getAttribute) return;
    var msg = form.getAttribute("data-konfirmasi");
    if (msg && form.dataset.confirmed !== "1") {
      e.preventDefault();
      var modal = document.getElementById("modal-konfirmasi-global");
      var text = document.getElementById("teks-konf-global");
      if (modal && text) {
        text.textContent = msg;
        pendingForm = form;
        modal.hidden = false;
      } else if (window.confirm(msg)) {
        form.dataset.confirmed = "1";
        form.submit();
      }
    }
  });

  // 4. Sinkronisasi Menu Aktif & Accordion Otomatis Sidebar saat navigasi SPA (htmx hx-boost)
  function syncSidebarActive() {
    var marker = document.getElementById("spa-page-meta");
    if (!marker) return;
    var active = marker.getAttribute("data-menu") || "";
    var title = marker.getAttribute("data-title");
    if (title) document.title = title + " — CBT Garuda";
    var activeGrp = null;
    document.querySelectorAll(".sidebar .nav-link[data-menu]").forEach(function (a) {
      if (a.getAttribute("data-menu") === active) {
        a.classList.add("active");
        activeGrp = a.closest("details.nav-group");
      } else {
        a.classList.remove("active");
      }
    });
    document.querySelectorAll(".sidebar details.nav-group").forEach(function (g) {
      g.open = (g === activeGrp);
    });
    var sb = document.getElementById("sidebar-utama");
    if (sb) sb.classList.remove("open");
  }

  function initSidebarAccordion() {
    var groups = document.querySelectorAll(".sidebar details.nav-group");
    groups.forEach(function (g) {
      if (g.dataset.accBound === "1") return;
      g.dataset.accBound = "1";
      g.addEventListener("toggle", function () {
        if (!g.open) return;
        groups.forEach(function (other) {
          if (other !== g && other.open) other.open = false;
        });
      });
    });
  }

  // 5. Editor Rumus Kimia (WYSIWYG sub/sup/simbol + copy-paste Word)
  function enhanceChemEditors(root) {
    var scope = root || document;
    scope.querySelectorAll("[data-chem-editor]").forEach(function (box) {
      if (box.dataset.chemBound === "1") return;
      box.dataset.chemBound = "1";
      var targetId = box.getAttribute("data-chem-target");
      var textarea = document.getElementById(targetId);
      if (!textarea) return;
      box.innerHTML = textarea.value || "";
      var sync = function () { textarea.value = box.innerHTML; };
      box.addEventListener("input", sync);
      box.addEventListener("blur", sync);
      var toolbar = box.previousElementSibling;
      if (toolbar && toolbar.classList.contains("chem-toolbar")) {
        toolbar.querySelectorAll("[data-cmd]").forEach(function (btn) {
          btn.addEventListener("click", function (ev) {
            ev.preventDefault();
            box.focus();
            var cmd = btn.getAttribute("data-cmd");
            var val = btn.getAttribute("data-val") || null;
            if (cmd === "insertHTML") {
              document.execCommand("insertHTML", false, val);
            } else {
              document.execCommand(cmd, false, val);
            }
            sync();
          });
        });
      }
    });
  }

  // 6. Searchable Select Otomatis untuk Semua Dropdown Data Banyak (Zero-CDN Portal)
  var DATA_SELECT_RE = /^(mata_pelajaran_id|mapel|kelas_id|kelas|wali_kelas_guru_id|pembina_guru_id|guru_id|jadwal_ujian_id|jadwal|bank_soal_id|ruang_ujian_id|sesi_waktu_id|jenis_ujian_id|siswa_id)$/i;
  var FIXED_SELECT_RE = /^(jenis_kelamin|semester|status_publikasi|format_penomoran|tingkat|target_peran|jenjang|peran|tipe_soal)$/i;
  var activePopover = null;

  function closeSearchablePopover(restoreFocus) {
    if (!activePopover) return;
    var p = activePopover;
    activePopover = null;
    if (p.trigger) p.trigger.classList.remove("is-open");
    if (p.el && p.el.parentNode) p.el.parentNode.removeChild(p.el);
    if (restoreFocus && p.trigger) p.trigger.focus();
  }

  function openSearchablePopover(sel, trigger, valSpan) {
    if (activePopover && activePopover.sel === sel) {
      closeSearchablePopover(true);
      return;
    }
    closeSearchablePopover(false);

    var pop = document.createElement("div");
    pop.className = "ss-popover";
    pop.setAttribute("role", "listbox");

    var sBox = document.createElement("div");
    sBox.className = "ss-search-box";
    sBox.innerHTML = '<svg class="ss-search-ic" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>';
    var sInp = document.createElement("input");
    sInp.type = "search";
    sInp.className = "ss-search";
    sInp.placeholder = "Ketik untuk mencari...";
    sInp.autocomplete = "off";
    sBox.appendChild(sInp);
    pop.appendChild(sBox);

    var list = document.createElement("div");
    list.className = "ss-list";
    pop.appendChild(list);

    var footer = document.createElement("div");
    footer.className = "ss-count";
    pop.appendChild(footer);

    var allOpts = Array.prototype.slice.call(sel.options);
    var hlIdx = 0;
    var visibleOpts = [];

    function pickOption(opt) {
      sel.value = opt.value;
      valSpan.textContent = opt.textContent.trim();
      valSpan.classList.toggle("is-placeholder", opt.value === "" || opt.value === "0");
      sel.dispatchEvent(new Event("change", { bubbles: true }));
      closeSearchablePopover(true);
    }

    function renderList(query) {
      var tokens = (query || "").trim().toLowerCase().split(/\s+/).filter(Boolean);
      visibleOpts = allOpts.filter(function (o) {
        if (o.disabled && o.hidden) return false;
        if (!tokens.length) return true;
        var txt = (o.textContent || "").toLowerCase();
        return tokens.every(function (tk) { return txt.indexOf(tk) !== -1; });
      });
      list.innerHTML = "";
      if (!visibleOpts.length) {
        var emp = document.createElement("div");
        emp.className = "ss-empty";
        emp.textContent = "Tidak ada data yang cocok.";
        list.appendChild(emp);
        footer.textContent = "0 dari " + allOpts.length + " pilihan";
        return;
      }
      if (hlIdx >= visibleOpts.length) hlIdx = 0;
      visibleOpts.forEach(function (opt, idx) {
        var row = document.createElement("div");
        row.className = "ss-option" + (opt.value === sel.value ? " is-selected" : "") + (idx === hlIdx ? " is-hl" : "");
        row.setAttribute("role", "option");
        var lbl = document.createElement("span");
        lbl.textContent = opt.textContent.trim();
        row.appendChild(lbl);
        if (opt.value === sel.value) {
          row.insertAdjacentHTML("beforeend", '<svg class="ss-check" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4"><polyline points="20 6 9 17 4 12"/></svg>');
        }
        row.addEventListener("mousedown", function (ev) {
          ev.preventDefault();
          pickOption(opt);
        });
        list.appendChild(row);
      });
      footer.textContent = visibleOpts.length === allOpts.length
        ? allOpts.length + " pilihan tersedia"
        : visibleOpts.length + " dari " + allOpts.length + " cocok";
    }

    function updateHighlight() {
      var rows = list.querySelectorAll(".ss-option");
      rows.forEach(function (r, i) { r.classList.toggle("is-hl", i === hlIdx); });
      if (rows[hlIdx]) rows[hlIdx].scrollIntoView({ block: "nearest" });
    }

    sInp.addEventListener("input", function () {
      hlIdx = 0;
      renderList(sInp.value);
    });
    sInp.addEventListener("keydown", function (ev) {
      if (ev.key === "ArrowDown") {
        ev.preventDefault();
        if (visibleOpts.length) { hlIdx = (hlIdx + 1) % visibleOpts.length; updateHighlight(); }
      } else if (ev.key === "ArrowUp") {
        ev.preventDefault();
        if (visibleOpts.length) { hlIdx = (hlIdx - 1 + visibleOpts.length) % visibleOpts.length; updateHighlight(); }
      } else if (ev.key === "Enter") {
        ev.preventDefault();
        if (visibleOpts[hlIdx]) pickOption(visibleOpts[hlIdx]);
      } else if (ev.key === "Escape") {
        ev.preventDefault();
        closeSearchablePopover(true);
      }
    });

    document.body.appendChild(pop);
    renderList("");

    // Posisi presisi mengikuti viewport (otomatis ke atas jika dekat tepi bawah)
    var rect = trigger.getBoundingClientRect();
    var popW = Math.max(rect.width, 240);
    var maxLeft = window.innerWidth - popW - 10;
    var left = Math.max(10, Math.min(rect.left, maxLeft));
    var spaceBelow = window.innerHeight - rect.bottom;
    var estH = Math.min(320, pop.offsetHeight || 290);
    pop.style.width = popW + "px";
    pop.style.left = left + "px";
    if (spaceBelow < estH && rect.top > estH) {
      pop.style.top = Math.max(8, rect.top - estH - 4) + "px";
    } else {
      pop.style.top = (rect.bottom + 4) + "px";
    }

    trigger.classList.add("is-open");
    activePopover = { sel: sel, trigger: trigger, el: pop };
    setTimeout(function () { sInp.focus(); }, 10);
  }

  function enhanceSearchableSelects(root) {
    var scope = root || document;
    scope.querySelectorAll("select").forEach(function (sel) {
      if (sel.dataset.ssEnhanced === "1" || sel.multiple || sel.dataset.noSearch === "1") return;
      var nm = sel.getAttribute("name") || "";
      if (FIXED_SELECT_RE.test(nm)) return;
      var shouldEnhance = sel.options.length >= 6 || DATA_SELECT_RE.test(nm) || sel.dataset.searchable === "1";
      if (!shouldEnhance) return;

      sel.dataset.ssEnhanced = "1";
      var wrap = document.createElement("div");
      var isCompact = (sel.getAttribute("style") || "").indexOf("0.78rem") !== -1 || !!sel.closest("td");
      wrap.className = "ss-wrap" + (isCompact ? " ss-compact" : "");
      sel.parentNode.insertBefore(wrap, sel);
      sel.classList.add("ss-native");
      sel.tabIndex = -1;
      wrap.appendChild(sel);

      var trigger = document.createElement("button");
      trigger.type = "button";
      trigger.className = "ss-trigger";
      trigger.setAttribute("aria-haspopup", "listbox");

      var valSpan = document.createElement("span");
      valSpan.className = "ss-value";
      var selOpt = sel.options[sel.selectedIndex] || sel.options[0];
      valSpan.textContent = selOpt ? selOpt.textContent.trim() : "-- Pilih --";
      if (!selOpt || selOpt.value === "" || selOpt.value === "0") valSpan.classList.add("is-placeholder");

      trigger.appendChild(valSpan);
      trigger.insertAdjacentHTML("beforeend", '<svg class="ss-arrow" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="6 9 12 15 18 9"/></svg>');
      wrap.appendChild(trigger);

      trigger.addEventListener("click", function () {
        openSearchablePopover(sel, trigger, valSpan);
      });
      trigger.addEventListener("keydown", function (ev) {
        if (ev.key === "ArrowDown" || ev.key === "Enter" || ev.key === " ") {
          ev.preventDefault();
          openSearchablePopover(sel, trigger, valSpan);
        }
      });
      sel.addEventListener("change", function () {
        var cur = sel.options[sel.selectedIndex];
        if (cur) {
          valSpan.textContent = cur.textContent.trim();
          valSpan.classList.toggle("is-placeholder", cur.value === "" || cur.value === "0");
        }
      });
    });
  }

  document.addEventListener("mousedown", function (e) {
    if (!activePopover) return;
    if (activePopover.el.contains(e.target) || activePopover.trigger.contains(e.target)) return;
    closeSearchablePopover(false);
  });
  window.addEventListener("resize", function () { closeSearchablePopover(false); });
  window.addEventListener("scroll", function (e) {
    if (activePopover && e.target && activePopover.el.contains(e.target)) return;
    closeSearchablePopover(false);
  }, true);

  // Mobile sidebar toggle
  document.addEventListener("click", function (e) {
    var btn = e.target.closest("#btn-toggle-sidebar");
    if (btn) {
      var sb = document.getElementById("sidebar-utama");
      if (sb) sb.classList.toggle("open");
    }
  });

  // SPA HTMX Hooks
  document.body.addEventListener("htmx:beforeRequest", function () {
    closeSearchablePopover(false);
    var bar = document.getElementById("spa-progress");
    if (bar) bar.classList.add("aktif");
  });
  document.body.addEventListener("htmx:afterSwap", function (evt) {
    var bar = document.getElementById("spa-progress");
    if (bar) {
      bar.style.width = "100%";
      setTimeout(function () { bar.classList.remove("aktif"); bar.style.width = "0"; }, 220);
    }
    syncSidebarActive();
    enhancePasswords(evt.target);
    scanFlashToasts(evt.target);
    enhanceChemEditors(evt.target);
    enhanceSearchableSelects(evt.target);
  });

  document.addEventListener("DOMContentLoaded", function () {
    initConfirmModal();
    initSidebarAccordion();
    syncSidebarActive();
    enhancePasswords(document);
    scanFlashToasts(document);
    enhanceChemEditors(document);
    enhanceSearchableSelects(document);
  });

  window.CBTGaruda = {
    showToast: showToast,
    get ResponsiveTable() { return window.CBTResponsiveTable; }
  };
})();
