/* ============================================================================
 * CBT Garuda — Komponen Tabel Data Responsif Modular (5 Prinsip Desain Mobile)
 * 1. Scroll + Sticky Kolom Identitas Utama (Desktop/Tablet overflow-x: auto)
 * 2. Prioritas Kolom: PENTING (primary, status, summary) vs SEKUNDER (secondary)
 * 3. Table -> Card di Mobile (<= 768px, optimal 390px, geser samping 0px)
 * 4. Expand Detail (Progressive Disclosure / Accordion tap buka/tutup)
 * 5. Ramah Jempol (Sticky Search & Filter + seluruh target sentuh >= 44px)
 * ============================================================================ */
(function () {
  "use strict";

  var PRIMARY_RE = /(nama|judul|kode\s*&|bank|jadwal|ekstra|jurusan|tahun|pelajaran|pengumuman|aktivitas|akun)/i;
  var STATUS_RE = /(status|peran|kelas|ruang|jam ke)/i;
  var SUMMARY_RE = /(jumlah|nilai|skor|butir|peserta|kkm|anggota|token|kapasitas|durasi|diproses|terjawab)/i;
  var ACTION_RE = /(aksi|tindakan|kelola|import)/i;
  var NO_RE = /^(no\.?|#)$/i;

  function computeInitials(text) {
    var clean = (text || "").replace(/[^A-Za-z0-9\s]/g, " ").trim();
    if (!clean) return "DT";
    var parts = clean.split(/\s+/).filter(Boolean);
    if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
    return (parts[0][0] + parts[1][0]).toUpperCase();
  }

  function inferColumnMeta(ths) {
    var cols = [];
    var hasPrimary = false;
    ths.forEach(function (th, idx) {
      var label = (th.textContent || "").replace(/\s+/g, " ").trim();
      var explicit = (th.getAttribute("data-priority") || "").toLowerCase();
      var isCheckbox = !!th.querySelector('input[type="checkbox"]');
      var role = "secondary";

      if (isCheckbox) {
        role = "checkbox";
      } else if (explicit) {
        role = explicit;
        if (role === "primary") hasPrimary = true;
      } else if (NO_RE.test(label)) {
        role = "number";
      } else if (ACTION_RE.test(label)) {
        role = "action";
      } else if (!hasPrimary && PRIMARY_RE.test(label)) {
        role = "primary";
        hasPrimary = true;
      } else if (STATUS_RE.test(label)) {
        role = "status";
      } else if (SUMMARY_RE.test(label)) {
        role = "summary";
      }
      cols.push({ idx: idx, label: label, role: role, th: th });
    });

    if (!hasPrimary) {
      for (var i = 0; i < cols.length; i++) {
        if (cols[i].role !== "checkbox" && cols[i].role !== "number" && cols[i].role !== "action") {
          cols[i].role = "primary";
          break;
        }
      }
    }
    return cols;
  }

  function extractTitleAndSub(td) {
    if (!td) return { title: "-", sub: "" };
    var strong = td.querySelector("strong, a");
    var muted = td.querySelector(".text-muted, small");
    var title = strong ? strong.textContent.replace(/\s+/g, " ").trim() : td.textContent.replace(/\s+/g, " ").trim();
    var sub = muted ? muted.textContent.replace(/\s+/g, " ").trim() : "";
    if (sub && title.indexOf(sub) !== -1 && title !== sub) {
      title = title.replace(sub, "").trim();
    }
    return { title: title || "-", sub: sub };
  }

  function cloneActionProxy(origCell, container) {
    if (!origCell) return;
    var items = origCell.querySelectorAll("a, button");
    items.forEach(function (origEl) {
      if (origEl.tagName === "A") {
        var a = document.createElement("a");
        a.href = origEl.getAttribute("href") || "#";
        a.className = origEl.className;
        if (origEl.getAttribute("hx-boost") === "false") a.setAttribute("hx-boost", "false");
        a.innerHTML = origEl.innerHTML;
        container.appendChild(a);
      } else {
        var b = document.createElement("button");
        b.type = "button";
        b.className = origEl.className;
        b.innerHTML = origEl.innerHTML;
        if (origEl.disabled) b.disabled = true;
        b.addEventListener("click", function (ev) {
          ev.stopPropagation();
          origEl.click();
        });
        container.appendChild(b);
      }
    });
  }

  function enhanceTable(table) {
    if (!table || table.dataset.rtEnhanced === "1" || table.dataset.rtSkip === "1") return;
    var thead = table.querySelector("thead");
    var tbody = table.querySelector("tbody");
    if (!thead || !tbody) return;

    var ths = Array.prototype.slice.call(thead.querySelectorAll("tr:first-child th"));
    if (ths.length < 3) return;

    // Jika tabel memiliki form input/select di dalam baris (seperti atur sesi per siswa),
    // cukup aktifkan Prinsip 1 (Sticky Kolom Identitas) agar kontrol form tetap utuh.
    var hasInlineControls = !!tbody.querySelector('select, input:not([type="checkbox"]):not([type="hidden"])');

    table.dataset.rtEnhanced = "1";
    var cols = inferColumnMeta(ths);
    var primaryCol = cols.find(function (c) { return c.role === "primary"; }) || cols[0];
    var statusCols = cols.filter(function (c) { return c.role === "status"; }).slice(0, 1);
    var summaryCols = cols.filter(function (c) { return c.role === "summary"; }).slice(0, 1);
    var checkCol = cols.find(function (c) { return c.role === "checkbox"; });
    var actionCols = cols.filter(function (c) { return c.role === "action"; });

    // Prinsip 1: Scroll + Sticky pada kolom identitas utama di desktop/tablet
    if (primaryCol && primaryCol.th) {
      primaryCol.th.classList.add("rt-sticky-col");
      tbody.querySelectorAll("tr").forEach(function (tr) {
        var td = tr.children[primaryCol.idx];
        if (td && !td.hasAttribute("colspan")) td.classList.add("rt-sticky-col");
      });
    }

    var wrap = table.closest(".table-wrap") || table.parentElement;
    if (!wrap) return;

    var allRows = Array.prototype.slice.call(tbody.querySelectorAll("tr"));
    var dataRows = allRows.filter(function (tr) {
      var tds = tr.children;
      return !(tds.length === 1 && tds[0].hasAttribute("colspan"));
    });

    if (hasInlineControls) {
      attachPagination(table, wrap, null, dataRows, null);
      return;
    }

    wrap.classList.add("rt-has-cards");

    var existingCards = wrap.parentElement && wrap.parentElement.querySelector('.rt-mobile-list[data-rt-for]');
    if (existingCards && existingCards.previousElementSibling === wrap) existingCards.remove();

    var list = document.createElement("div");
    list.className = "rt-mobile-list";
    list.setAttribute("data-rt-for", "table");

    var cardRows = [];
    allRows.forEach(function (tr) {
      var tds = Array.prototype.slice.call(tr.children);
      // Baris kosong (colspan)
      if (tds.length === 1 && tds[0].hasAttribute("colspan")) {
        var empty = document.createElement("div");
        empty.className = "rt-empty-card";
        empty.innerHTML = tds[0].innerHTML;
        list.appendChild(empty);
        return;
      }

      var primaryTd = tds[primaryCol.idx];
      var idInfo = extractTitleAndSub(primaryTd);
      var card = document.createElement("article");
      card.className = "rt-card";
      if (tr.hasAttribute("data-cari")) card.setAttribute("data-cari", tr.getAttribute("data-cari"));

      // Header Kartu (Accordion Trigger >= 44px)
      var head = document.createElement("div");
      head.className = "rt-card-head";
      head.setAttribute("role", "button");
      head.setAttribute("tabindex", "0");
      head.setAttribute("aria-expanded", "false");

      // Kiri atas: checkbox opsional + avatar inisial + judul & subjudul
      var left = document.createElement("div");
      left.className = "rt-card-left";

      if (checkCol && tds[checkCol.idx]) {
        var origChk = tds[checkCol.idx].querySelector('input[type="checkbox"]');
        if (origChk) {
          var chkWrap = document.createElement("label");
          chkWrap.className = "rt-check-tap";
          chkWrap.setAttribute("aria-label", "Pilih " + idInfo.title);
          var mChk = document.createElement("input");
          mChk.type = "checkbox";
          mChk.checked = origChk.checked;
          mChk.disabled = origChk.disabled;
          mChk.addEventListener("click", function (ev) { ev.stopPropagation(); });
          mChk.addEventListener("change", function () {
            origChk.checked = mChk.checked;
            origChk.dispatchEvent(new Event("change", { bubbles: true }));
          });
          origChk.addEventListener("change", function () { mChk.checked = origChk.checked; });
          chkWrap.addEventListener("click", function (ev) { ev.stopPropagation(); });
          chkWrap.appendChild(mChk);
          left.appendChild(chkWrap);
        }
      }

      var avatar = document.createElement("div");
      avatar.className = "rt-avatar";
      avatar.textContent = computeInitials(idInfo.title);
      left.appendChild(avatar);

      var titleWrap = document.createElement("div");
      titleWrap.className = "rt-card-id";
      var tEl = document.createElement("div");
      tEl.className = "rt-card-title";
      tEl.textContent = idInfo.title;
      titleWrap.appendChild(tEl);
      if (idInfo.sub) {
        var sEl = document.createElement("div");
        sEl.className = "rt-card-sub";
        sEl.textContent = idInfo.sub;
        titleWrap.appendChild(sEl);
      }
      left.appendChild(titleWrap);
      head.appendChild(left);

      // Kanan atas: status/badge + ringkasan nilai + panah buka/tutup
      var right = document.createElement("div");
      right.className = "rt-card-right";

      var highlights = document.createElement("div");
      highlights.className = "rt-card-highlights";
      if (statusCols.length && tds[statusCols[0].idx]) {
        var badge = tds[statusCols[0].idx].querySelector(".badge");
        var stWrap = document.createElement("div");
        stWrap.className = "rt-card-status";
        if (badge) {
          stWrap.innerHTML = badge.outerHTML;
        } else {
          var stTxt = tds[statusCols[0].idx].textContent.replace(/\s+/g, " ").trim();
          if (stTxt && stTxt !== "—") stWrap.innerHTML = '<span class="badge badge-info">' + stTxt + '</span>';
        }
        highlights.appendChild(stWrap);
      }
      if (summaryCols.length && tds[summaryCols[0].idx]) {
        var sumTxt = tds[summaryCols[0].idx].textContent.replace(/\s+/g, " ").trim();
        if (sumTxt) {
          var sumEl = document.createElement("div");
          sumEl.className = "rt-card-summary";
          sumEl.textContent = sumTxt;
          highlights.appendChild(sumEl);
        }
      }
      right.appendChild(highlights);
      right.insertAdjacentHTML(
        "beforeend",
        '<svg class="rt-card-chevron" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><polyline points="6 9 12 15 18 9"/></svg>'
      );
      head.appendChild(right);
      card.appendChild(head);

      // Bagian Detail (Kolom Sekunder + Aksi) — Tersembunyi secara default (Prinsip 4)
      var body = document.createElement("div");
      body.className = "rt-card-body";
      body.hidden = true;

      var grid = document.createElement("dl");
      grid.className = "rt-detail-grid";

      var skipIdxs = {};
      skipIdxs[primaryCol.idx] = true;
      if (checkCol) skipIdxs[checkCol.idx] = true;
      cols.forEach(function (c) {
        if (c.role === "number" || c.role === "action") skipIdxs[c.idx] = true;
      });

      cols.forEach(function (c) {
        if (skipIdxs[c.idx]) return;
        var td = tds[c.idx];
        if (!td) return;
        var txt = td.textContent.replace(/\s+/g, " ").trim();
        if (!txt) return;
        var pair = document.createElement("div");
        pair.className = "rt-detail-item";
        var dt = document.createElement("dt");
        dt.textContent = c.label || "Info";
        var dd = document.createElement("dd");
        dd.innerHTML = td.innerHTML;
        pair.appendChild(dt);
        pair.appendChild(dd);
        grid.appendChild(pair);
      });

      if (grid.children.length > 0) body.appendChild(grid);

      // Tombol aksi & tautan primer
      var acts = document.createElement("div");
      acts.className = "rt-card-actions";
      var primaryLink = primaryTd && primaryTd.querySelector("a[href]");
      if (primaryLink && !actionCols.some(function (ac) { return tds[ac.idx] && tds[ac.idx].querySelector('a[href="' + primaryLink.getAttribute("href") + '"]'); })) {
        var openA = document.createElement("a");
        openA.href = primaryLink.getAttribute("href");
        openA.className = "btn btn-secondary btn-sm";
        openA.textContent = "Buka Detail";
        acts.appendChild(openA);
      }
      actionCols.forEach(function (ac) {
        cloneActionProxy(tds[ac.idx], acts);
      });
      if (acts.children.length > 0) body.appendChild(acts);

      card.appendChild(body);

      function toggleCard() {
        var open = body.hidden;
        body.hidden = !open;
        card.classList.toggle("is-open", open);
        head.setAttribute("aria-expanded", open ? "true" : "false");
      }
      head.addEventListener("click", toggleCard);
      head.addEventListener("keydown", function (ev) {
        if (ev.key === "Enter" || ev.key === " ") {
          ev.preventDefault();
          toggleCard();
        }
      });

      list.appendChild(card);
      cardRows.push(card);
    });

    wrap.insertAdjacentElement("afterend", list);
    attachPagination(table, wrap, list, dataRows, cardRows);
  }

  function attachPagination(table, wrap, mobileList, dataRows, cardRows) {
    if (table.getAttribute("data-no-paginate") === "1") return;
    if (!dataRows || dataRows.length <= 10) return;

    var anchor = mobileList || wrap;
    if (anchor.nextElementSibling && anchor.nextElementSibling.classList.contains("rt-pager")) {
      anchor.nextElementSibling.remove();
    }

    var defaultSize = parseInt(table.getAttribute("data-per-page") || "10", 10);
    if (!defaultSize || defaultSize < 5) defaultSize = 10;
    var state = { page: 1, perPage: defaultSize };

    var pager = document.createElement("div");
    pager.className = "rt-pager no-print";

    var left = document.createElement("div");
    left.className = "rt-pager-left";

    var sizeLabel = document.createElement("label");
    sizeLabel.className = "rt-pager-size-wrap";
    sizeLabel.innerHTML = '<span>Tampilkan</span>';
    var sizeSel = document.createElement("select");
    sizeSel.className = "select rt-pager-size";
    sizeSel.setAttribute("data-no-search", "1");
    sizeSel.setAttribute("aria-label", "Jumlah baris per halaman");
    [10, 25, 50, 100, 0].forEach(function (n) {
      var opt = document.createElement("option");
      opt.value = String(n);
      opt.textContent = n === 0 ? "Semua" : String(n);
      if (n === defaultSize) opt.selected = true;
      sizeSel.appendChild(opt);
    });
    sizeLabel.appendChild(sizeSel);
    left.appendChild(sizeLabel);

    var info = document.createElement("div");
    info.className = "rt-pager-info";
    left.appendChild(info);

    var nav = document.createElement("div");
    nav.className = "rt-pager-nav";

    pager.appendChild(left);
    pager.appendChild(nav);
    anchor.insertAdjacentElement("afterend", pager);

    function getActiveIndices() {
      var idxs = [];
      for (var i = 0; i < dataRows.length; i++) {
        // Hormati baris yang disembunyikan oleh filter client-side (bukan pagination)
        if (dataRows[i].dataset.rtFilteredOut === "1") continue;
        idxs.push(i);
      }
      return idxs;
    }

    function buildPageNumbers(current, total) {
      if (total <= 7) {
        var all = [];
        for (var i = 1; i <= total; i++) all.push(i);
        return all;
      }
      var pages = [1];
      var start = Math.max(2, current - 1);
      var end = Math.min(total - 1, current + 1);
      if (start > 2) pages.push("...");
      for (var p = start; p <= end; p++) pages.push(p);
      if (end < total - 1) pages.push("...");
      pages.push(total);
      return pages;
    }

    function renderPage(scrollToTop) {
      var active = getActiveIndices();
      var total = active.length;
      var perPage = state.perPage === 0 ? Math.max(1, total) : state.perPage;
      var totalPages = Math.max(1, Math.ceil(total / perPage));
      if (state.page > totalPages) state.page = totalPages;
      if (state.page < 1) state.page = 1;

      var startIdx = (state.page - 1) * perPage;
      var endIdx = Math.min(total, startIdx + perPage);
      var visibleSet = {};
      for (var k = startIdx; k < endIdx; k++) visibleSet[active[k]] = true;

      for (var i = 0; i < dataRows.length; i++) {
        var hide = !visibleSet[i];
        dataRows[i].classList.toggle("rt-page-hidden", hide);
        if (cardRows && cardRows[i]) {
          cardRows[i].classList.toggle("rt-page-hidden", hide);
        }
      }

      if (total === 0) {
        info.textContent = "Menampilkan 0 data";
      } else {
        info.textContent = "Menampilkan " + (startIdx + 1) + "–" + endIdx + " dari " + total + " data";
      }

      nav.innerHTML = "";
      if (totalPages <= 1) return;

      function addBtn(label, targetPage, disabled, isActive, aria) {
        var b = document.createElement("button");
        b.type = "button";
        b.className = "rt-page-btn" + (isActive ? " is-active" : "");
        b.textContent = label;
        if (aria) b.setAttribute("aria-label", aria);
        if (disabled) {
          b.disabled = true;
        } else {
          b.addEventListener("click", function () {
            state.page = targetPage;
            renderPage(true);
          });
        }
        nav.appendChild(b);
      }

      addBtn("«", 1, state.page === 1, false, "Halaman pertama");
      addBtn("‹", state.page - 1, state.page === 1, false, "Halaman sebelumnya");

      buildPageNumbers(state.page, totalPages).forEach(function (item) {
        if (item === "...") {
          var dots = document.createElement("span");
          dots.className = "rt-page-dots";
          dots.textContent = "…";
          nav.appendChild(dots);
        } else {
          addBtn(String(item), item, false, item === state.page, "Halaman " + item);
        }
      });

      addBtn("›", state.page + 1, state.page === totalPages, false, "Halaman berikutnya");
      addBtn("»", totalPages, state.page === totalPages, false, "Halaman terakhir");

      if (scrollToTop && wrap.getBoundingClientRect) {
        var rect = wrap.getBoundingClientRect();
        if (rect.top < 70) {
          window.scrollTo({ top: Math.max(0, window.scrollY + rect.top - 84), behavior: "smooth" });
        }
      }
    }

    sizeSel.addEventListener("change", function () {
      state.perPage = parseInt(sizeSel.value, 10) || 0;
      state.page = 1;
      renderPage(false);
    });

    table._rtPaginateRefresh = function () {
      state.page = 1;
      renderPage(false);
    };

    renderPage(false);
  }

  function enhanceStickyFilters(root) {
    var scope = root || document;
    scope.querySelectorAll("form.filter-bar").forEach(function (bar) {
      if (bar.dataset.rtFilterBound === "1") return;
      var items = Array.prototype.slice.call(bar.querySelectorAll(":scope > .filter-item"));
      if (items.length <= 1) return;
      bar.dataset.rtFilterBound = "1";
      bar.classList.add("rt-collapsible-filter");
      items.slice(1).forEach(function (it) { it.classList.add("rt-extra-filter"); });

      var btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-secondary rt-filter-toggle";
      btn.setAttribute("aria-expanded", "false");
      btn.innerHTML = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3"/></svg><span>Filter (' + (items.length - 1) + ')</span>';
      btn.addEventListener("click", function () {
        var open = bar.classList.toggle("is-filter-open");
        btn.setAttribute("aria-expanded", open ? "true" : "false");
      });
      var firstItem = items[0];
      if (firstItem && firstItem.nextSibling) {
        bar.insertBefore(btn, firstItem.nextSibling);
      } else {
        bar.appendChild(btn);
      }
    });
  }

  function enhanceAllTables(root) {
    var scope = root || document;
    scope.querySelectorAll("table.table").forEach(enhanceTable);
    enhanceStickyFilters(scope);
  }

  // ============================================================================
  // API Modular Dapat Dipakai Ulang untuk Sumber Data JSON Apa Pun
  // ============================================================================
  var DEMO_CONFIG = {
    searchPlaceholder: "Cari nama, kode, atau kategori...",
    filterKey: "status",
    filterLabel: "Semua Status",
    columns: [
      { key: "nama", label: "Identitas", subKey: "kode", priority: "primary" },
      { key: "status", label: "Status", priority: "status", badgeMap: { Aktif: "badge-ok", Menunggu: "badge-warn", Nonaktif: "badge-muted" } },
      { key: "nilai", label: "Ringkasan", priority: "summary" },
      { key: "kategori", label: "Kategori", priority: "secondary" },
      { key: "tanggal", label: "Tanggal", priority: "secondary" },
      { key: "keterangan", label: "Keterangan", priority: "secondary" }
    ],
    rows: [
      { kode: "ITEM-001", nama: "Contoh Data Pertama", status: "Aktif", nilai: "92,5", kategori: "Kategori A", tanggal: "08/12/2026", keterangan: "Data contoh modular siap diganti sumber API/DB" },
      { kode: "ITEM-002", nama: "Contoh Data Kedua", status: "Menunggu", nilai: "84,0", kategori: "Kategori B", tanggal: "08/12/2026", keterangan: "Mendukung 5 prinsip responsif mobile" },
      { kode: "ITEM-003", nama: "Contoh Data Ketiga", status: "Nonaktif", nilai: "76,0", kategori: "Kategori A", tanggal: "07/12/2026", keterangan: "Tap kartu pada mobile untuk melihat detail" }
    ]
  };

  function mount(containerOrSelector, userConfig) {
    var host = typeof containerOrSelector === "string" ? document.querySelector(containerOrSelector) : containerOrSelector;
    if (!host) return null;
    var cfg = Object.assign({}, DEMO_CONFIG, userConfig || {});
    var state = { q: "", filter: "" };

    function render() {
      var kw = state.q.trim().toLowerCase();
      var filtered = (cfg.rows || []).filter(function (row) {
        if (state.filter && cfg.filterKey && String(row[cfg.filterKey] || "") !== state.filter) return false;
        if (!kw) return true;
        return cfg.columns.some(function (c) {
          return String(row[c.key] || "").toLowerCase().indexOf(kw) !== -1 ||
                 (c.subKey && String(row[c.subKey] || "").toLowerCase().indexOf(kw) !== -1);
        });
      });

      var filterVals = [];
      if (cfg.filterKey) {
        (cfg.rows || []).forEach(function (r) {
          var v = String(r[cfg.filterKey] || "");
          if (v && filterVals.indexOf(v) === -1) filterVals.push(v);
        });
      }

      var html = '<div class="card">';
      html += '<div class="filter-bar rt-sticky-bar">';
      html += '<div class="filter-item grow"><input type="search" class="input rt-mod-q" value="' + state.q.replace(/"/g, "&quot;") + '" placeholder="' + (cfg.searchPlaceholder || "Cari data...") + '"></div>';
      if (filterVals.length) {
        html += '<div class="filter-item"><select class="select rt-mod-f" data-no-search="1"><option value="">' + (cfg.filterLabel || "Semua") + '</option>';
        filterVals.forEach(function (v) {
          html += '<option value="' + v + '"' + (state.filter === v ? ' selected' : '') + '>' + v + '</option>';
        });
        html += '</select></div>';
      }
      html += '</div>';
      html += '<div class="table-wrap"><table class="table"><thead><tr>';
      cfg.columns.forEach(function (c) {
        html += '<th data-priority="' + (c.priority || "secondary") + '">' + c.label + '</th>';
      });
      html += '</tr></thead><tbody>';
      if (!filtered.length) {
        html += '<tr><td colspan="' + cfg.columns.length + '" class="text-muted">Tidak ada data yang cocok.</td></tr>';
      } else {
        filtered.forEach(function (r) {
          html += '<tr>';
          cfg.columns.forEach(function (c) {
            var val = r[c.key] != null ? String(r[c.key]) : "—";
            if (c.priority === "primary") {
              var sub = c.subKey && r[c.subKey] ? '<div class="text-muted mono">' + r[c.subKey] + '</div>' : '';
              html += '<td><strong>' + val + '</strong>' + sub + '</td>';
            } else if (c.badgeMap && c.badgeMap[val]) {
              html += '<td><span class="badge ' + c.badgeMap[val] + '">' + val + '</span></td>';
            } else {
              html += '<td>' + val + '</td>';
            }
          });
          html += '</tr>';
        });
      }
      html += '</tbody></table></div></div>';
      host.innerHTML = html;

      var qInp = host.querySelector(".rt-mod-q");
      var fSel = host.querySelector(".rt-mod-f");
      if (qInp) {
        qInp.addEventListener("input", function () {
          state.q = qInp.value;
          var pos = qInp.selectionStart;
          render();
          var nextQ = host.querySelector(".rt-mod-q");
          if (nextQ) { nextQ.focus(); try { nextQ.setSelectionRange(pos, pos); } catch (_) {} }
        });
      }
      if (fSel) {
        fSel.addEventListener("change", function () { state.filter = fSel.value; render(); });
      }
      enhanceAllTables(host);
    }

    render();
    return {
      updateRows: function (newRows) { cfg.rows = newRows || []; render(); },
      refresh: render
    };
  }

  window.CBTResponsiveTable = {
    enhance: enhanceAllTables,
    mount: mount,
    DEMO_CONFIG: DEMO_CONFIG
  };

  document.addEventListener("DOMContentLoaded", function () { enhanceAllTables(document); });
  document.body.addEventListener("htmx:afterSwap", function (evt) { enhanceAllTables(evt.target); });
})();
