/* DOSO Bench — Collapsible Policy Tree & Radical Minimal Client */
(() => {
  "use strict";

  const state = {
    view: "leaderboard",
    boardSub: "table",
    lbMode: "grouped",
    overview: null,
    tracks: [],
    trackMap: {},
    activeTrack: "all",
    leaderboard: [],
    expandedFamilies: new Set(),
    expandedModels: new Set(),
    selectedCompare: [],
    diffTrack: "locomotion",
    diffLineage: null,
    cmpIds: [],
    cmpNodes: [],
    cmpDetails: {},
    cmpScenarios: {},
    cmpCollapsedSecs: new Set(),
    cmpOnlyDiff: false,
    cmpScenOpen: true,
    cmpScenFilter: "diff",
    cmpScenSearch: "",
    cmpScenLimit: 40,
    cmpShowLineage: false,
    cmpShowVideo: false,
    arenaPair: null,
    arenaVoted: false,
    suitesTrack: "gaotai",
    suitesModel: "",
    suitesView: "list",
    suitesSuite: "all",
    suitesStatus: "all",
    suitesSearch: "",
    suitesPage: 1,
    suitesGalleryAll: [],
    uploadFile: null,
    jobsTimer: null,
  };

  const $ = (s) => document.querySelector(s);
  const $$ = (s) => Array.from(document.querySelectorAll(s));

  function esc(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function toast(msg) {
    const el = document.createElement("div");
    el.className = "toast-item";
    el.textContent = msg;
    $("#toast-stack").appendChild(el);
    setTimeout(() => el.remove(), 2200);
  }

  async function api(path, opts = {}) {
    const res = await fetch(path, opts);
    if (!res.ok) {
      let detail = `请求失败 (${res.status})`;
      try {
        const j = await res.json();
        if (j.detail) detail = j.detail;
      } catch (_) {}
      throw new Error(detail);
    }
    return res.json();
  }

  function shortDate(s) {
    const m = String(s || "").match(/\d{4}-(\d{2}-\d{2})/);
    return m ? m[1] : String(s || "").slice(0, 10);
  }

  function tierLabel(tier) {
    return tier === "FAIL" ? "未过" : esc(tier || "—");
  }

  function tierCell(tier) {
    const cls = ["L3", "L2", "L1", "FAIL"].includes(tier) ? tier : "L1";
    return `<span class="tier-cell"><i class="dot ${cls}"></i>${tierLabel(tier)}</span>`;
  }

  function statusTxt(st) {
    if (st === "PASS") return `<span class="st-txt ok">通过</span>`;
    if (st === "WARN") return `<span class="st-txt warn">警告</span>`;
    return `<span class="st-txt fail">失败</span>`;
  }

  function deltaTxt(val, invert = false, unit = "") {
    if (val === null || val === undefined) return "";
    const n = Number(val);
    if (!Number.isFinite(n) || Math.abs(n) < 0.05) return "";
    const good = invert ? n < 0 : n > 0;
    const sign = n > 0 ? "+" : "";
    const isInt = Math.abs(n - Math.round(n)) < 0.01;
    const formatted = isInt ? String(Math.round(n)) : n.toFixed(1);
    return `<span class="d-num ${good ? "up" : "down"}">${sign}${formatted}${unit}</span>`;
  }

  function tierColor(tier) {
    if (tier === "L3") return "var(--green)";
    if (tier === "L2") return "var(--accent-2)";
    if (tier === "L1") return "var(--amber)";
    return "var(--red)";
  }

  function fmtTime(sec) {
    if (!Number.isFinite(sec)) return "00:00";
    const s = Math.floor(sec);
    return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
  }

  /* ================= THEME & NAV ================= */
  function initTheme() {
    let saved = "dark";
    try { saved = localStorage.getItem("doso_theme_v4") || "dark"; } catch (_) {}
    applyTheme(saved);
    $("#btn-theme").addEventListener("click", () => {
      applyTheme(document.documentElement.getAttribute("data-theme") === "dark" ? "light" : "dark");
    });
  }

  function applyTheme(t) {
    document.documentElement.setAttribute("data-theme", t);
    try { localStorage.setItem("doso_theme_v4", t); } catch (_) {}
    $("#icon-sun").classList.toggle("hidden", t === "light");
    $("#icon-moon").classList.toggle("hidden", t !== "light");
  }

  function switchView(v) {
    state.view = v;
    $$(".nav-link").forEach((b) => b.classList.toggle("active", b.dataset.view === v));
    $$(".view").forEach((el) => el.classList.toggle("active", el.id === `view-${v}`));
    window.scrollTo({ top: 0, behavior: "instant" });
    if (v === "diff") loadDiffView();
    if (v === "arena") loadArenaView();
    if (v === "suites") loadSuitesView();
    if (v === "submit") {
      refreshSubmitParentOptions();
      loadJobs();
    }
  }

  function setBoardSub(sub) {
    state.boardSub = sub;
    $$("#board-subview-tabs .t-tab").forEach((b) => b.classList.toggle("active", b.dataset.sub === sub));
    $("#sub-table").classList.toggle("hidden", sub !== "table");
    $("#sub-pareto").classList.toggle("hidden", sub !== "pareto");
    $("#sub-team").classList.toggle("hidden", sub !== "team");
    $("#lb-filters").classList.toggle("hidden", sub === "team");
    if (sub === "pareto") renderPareto(state.leaderboard);
    if (sub === "team") loadTeamPanel();
  }

  function setLbMode(mode) {
    state.lbMode = mode;
    $$("#lb-mode-tabs .m-btn").forEach((b) => b.classList.toggle("active", b.dataset.mode === mode));
    $("#btn-toggle-all").classList.toggle("hidden", mode !== "grouped");
    $("#th-profile").textContent = mode === "grouped" ? "演化" : "六维";
    renderTable(state.leaderboard);
  }

  /* ================= OVERVIEW & TRACKS ================= */
  async function loadOverview() {
    const data = await api("/api/overview");
    state.overview = data;
    state.tracks = data.tracks || [];
    state.trackMap = Object.fromEntries(state.tracks.map((t) => [t.id, t]));
    $("#nav-job-dot").classList.toggle("hidden", !data.kpis.active_jobs);
    renderTrackBar();
    populateTrackSelects();
    updateHeading();
    if (state.boardSub === "team") loadTeamPanel();
  }

  function renderTrackBar() {
    const total = state.overview ? state.overview.kpis.submission_count : 0;
    const bar = $("#track-bar");
    bar.innerHTML = [
      `<button class="track-tab ${state.activeTrack === "all" ? "active" : ""}" data-track="all" type="button">全部 <span class="cnt">${total}</span></button>`,
      ...state.tracks.map(
        (t) => `<button class="track-tab ${state.activeTrack === t.id ? "active" : ""}" data-track="${esc(t.id)}" type="button">${esc(t.short_name)} <span class="cnt">${t.model_count}</span></button>`
      ),
    ].join("");
    bar.querySelectorAll(".track-tab").forEach((b) =>
      b.addEventListener("click", () => {
        state.activeTrack = b.dataset.track;
        state.expandedFamilies.clear();
        state.expandedModels.clear();
        renderTrackBar();
        loadLeaderboard();
      })
    );
  }

  function populateTrackSelects() {
    const opts = state.tracks.map((t) => `<option value="${esc(t.id)}">${esc(t.name)}</option>`).join("");
    for (const id of ["#diff-track-select", "#suites-track-select", "#submit-track"]) {
      const el = $(id);
      const cur = el.value;
      el.innerHTML = opts;
      if (cur && state.tracks.some((t) => t.id === cur)) el.value = cur;
    }
    if (state.tracks.some((t) => t.id === state.diffTrack)) $("#diff-track-select").value = state.diffTrack;
    if (state.tracks.some((t) => t.id === state.suitesTrack)) $("#suites-track-select").value = state.suitesTrack;

    const asel = $("#arena-track-select");
    const ca = asel.value || "all";
    asel.innerHTML = `<option value="all">随机赛道</option>` + opts;
    asel.value = ca === "all" || state.tracks.some((t) => t.id === ca) ? ca : "all";
  }

  function updateHeading() {
    if (!state.overview) return;
    const k = state.overview.kpis;
    if (state.activeTrack === "all") {
      $("#hero-heading").textContent = "运动评测";
      $("#hero-sub").textContent = `${k.track_count} 赛道 · ${k.submission_count} 模型 · ${k.total_scenarios} 场景`;
    } else {
      const t = state.trackMap[state.activeTrack];
      if (t) {
        $("#hero-heading").textContent = t.name;
        $("#hero-sub").textContent = `${t.robot_platform} · ${t.model_count} 模型 · ${t.core_count + t.ext_count + t.hidden_count} 场景`;
      }
    }
  }

  /* ================= POLICY FAMILY CLUSTERING & SPARKLINES ================= */
  function buildFamilies(items) {
    if (!items.length) return [];
    const byId = Object.fromEntries(items.map((m) => [m.id, m]));
    const uf = {};
    const find = (x) => {
      if (uf[x] === undefined) uf[x] = x;
      return uf[x] === x ? x : (uf[x] = find(uf[x]));
    };
    const unite = (a, b) => {
      const ra = find(a), rb = find(b);
      if (ra !== rb) uf[ra] = rb;
    };

    // 1. Connect parent -> child within same track
    items.forEach((m) => {
      find(m.id);
      if (m.parent_id && byId[m.parent_id] && byId[m.parent_id].track_id === m.track_id) {
        unite(m.id, m.parent_id);
      }
    });
    // 2. Also connect models sharing the exact same (track_id, sub_track)
    const bySub = {};
    items.forEach((m) => {
      if (!m.sub_track) return;
      const key = `${m.track_id}::${m.sub_track}`;
      if (bySub[key]) unite(m.id, bySub[key]);
      else bySub[key] = m.id;
    });

    const groups = {};
    items.forEach((m) => {
      const root = find(m.id);
      (groups[root] ||= []).push(m);
    });

    // Count families per track so single-family tracks get super crisp names
    const trackFamCount = {};
    Object.values(groups).forEach((list) => {
      const tid = list[0].track_id;
      trackFamCount[tid] = (trackFamCount[tid] || 0) + 1;
    });

    const sortKey = $("#lb-sort")?.value || "total_score";
    const scoreOf = (m) => {
      if (sortKey === "elo_rating") return Number(m.elo_rating || 0);
      if (sortKey === "hidden_score") return Number(m.hidden_score || 0);
      if (sortKey === "safety_score") return Number(m.safety_score || 0);
      return Number(m.total_score || 0);
    };

    const families = Object.entries(groups).map(([key, list]) => {
      // Chronological lineage order (oldest -> newest)
      const depthCache = {};
      const depth = (m, seen = new Set()) => {
        if (depthCache[m.id] !== undefined) return depthCache[m.id];
        if (!m.parent_id || !byId[m.parent_id] || seen.has(m.id)) return (depthCache[m.id] = 0);
        seen.add(m.id);
        return (depthCache[m.id] = depth(byId[m.parent_id], seen) + 1);
      };
      const chrono = [...list].sort((a, b) => depth(a) - depth(b) || String(a.created_at).localeCompare(String(b.created_at)));
      const versions = [...chrono].reverse(); // newest / leaf first
      const champion = [...list].sort((a, b) => scoreOf(b) - scoreOf(a))[0];
      const baseline = chrono[0];
      const totalGain = chrono.length > 1 ? Number(champion.total_score) - Number(baseline.total_score) : null;

      const tid = champion.track_id;
      const tName = champion.track_name || state.trackMap[tid]?.short_name || tid;
      const multi = (trackFamCount[tid] || 1) > 1;
      const sub = champion.sub_track || "";
      let title = tName;
      if (state.activeTrack !== "all") {
        title = sub || champion.name;
      } else if (multi && sub) {
        title = `${tName} · ${sub}`;
      }

      return {
        id: `fam_${key}`,
        track_id: tid,
        title,
        sub: !multi && state.activeTrack === "all" ? sub : "",
        champion,
        baseline,
        totalGain,
        chrono,
        versions,
        sortVal: sortKey === "created_at" ? String(versions[0].created_at) : scoreOf(champion),
      };
    });

    families.sort((a, b) => {
      if (sortKey === "created_at") return String(b.sortVal).localeCompare(String(a.sortVal));
      return Number(b.sortVal) - Number(a.sortVal);
    });
    return families;
  }

  function buildSparkline(chrono, champId) {
    const W = 72, H = 20, px = 4, py = 3;
    if (chrono.length === 1) {
      return `<svg class="spark-svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" title="${Number(chrono[0].total_score).toFixed(1)}">
        <line x1="${px}" y1="${H / 2}" x2="${W - px}" y2="${H / 2}" stroke="var(--line)" stroke-dasharray="2,3"/>
        <circle cx="${W / 2}" cy="${H / 2}" r="2.5" fill="var(--text-sec)"/>
      </svg>`;
    }
    const vals = chrono.map((m) => Number(m.total_score));
    const min = Math.min(...vals);
    const max = Math.max(...vals);
    const span = Math.max(4, max - min);
    const pts = chrono.map((m, i) => {
      const x = px + (i / (chrono.length - 1)) * (W - px * 2);
      const y = H - py - ((Number(m.total_score) - min) / span) * (H - py * 2);
      return { x, y, m };
    });
    const linePts = pts.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" ");
    const peak = pts.find((p) => p.m.id === champId) || pts[pts.length - 1];
    const rising = vals[vals.length - 1] >= vals[0];
    const stroke = rising ? "var(--accent)" : "var(--amber)";
    const title = `${vals[0].toFixed(1)} → ${vals[vals.length - 1].toFixed(1)}`;
    return `<svg class="spark-svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" title="${title}">
      <polyline points="${linePts}" fill="none" stroke="${stroke}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      <circle cx="${peak.x.toFixed(1)}" cy="${peak.y.toFixed(1)}" r="2.6" fill="${stroke}"/>
    </svg>`;
  }

  function buildMicroBars(m) {
    const t = state.trackMap[m.track_id];
    const labels = (t?.dim_labels || []).filter((d) => d.max > 0);
    if (!labels.length) {
      const vals = Object.values(m.dims || {}).filter((v) => Number(v) > 0);
      return `<div class="micro-bars">${vals.map((v) => `<i style="height:${Math.max(3, Math.min(16, Math.round((Number(v) / 25) * 16)))}px"></i>`).join("")}</div>`;
    }
    return `<div class="micro-bars">${labels
      .map((d) => {
        const v = Number((m.dims || {})[d.key] || 0);
        const h = Math.max(3, Math.round((Math.min(1, v / d.max)) * 16));
        return `<i style="height:${h}px" title="${esc(d.name)} ${v.toFixed(1)}/${d.max}"></i>`;
      })
      .join("")}</div>`;
  }

  function renderInlineShelfHtml(m) {
    const t = state.trackMap[m.track_id];
    const dimLabels = (t?.dim_labels || []).filter((d) => d.max > 0);
    const gateLabels = t?.gate_labels || [];

    const dimsHtml = dimLabels
      .map((d) => {
        const v = Number((m.dims || {})[d.key] || 0);
        const pct = Math.min(100, (v / d.max) * 100);
        return `
          <div class="s-dim">
            <span>${esc(d.name)}</span>
            <strong>${v.toFixed(1)}<span class="muted-xs">/${d.max}</span></strong>
            <div class="s-dim-bar"><i style="width:${pct.toFixed(0)}%"></i></div>
          </div>`;
      })
      .join("");

    const gatesHtml = Object.entries(m.gates || {})
      .map(([k, v], i) => `<span><i class="dot ${v.pass ? "L3" : "FAIL"}"></i>${esc(gateLabels[i] || k)} <em>${esc(v.value)}</em></span>`)
      .join("");

    return `
      <tr class="shelf-row" data-shelf="${esc(m.id)}">
        <td colspan="7">
          <div class="shelf-inner">
            ${m.notes ? `<div class="shelf-note">${esc(m.notes)}</div>` : ""}
            ${dimsHtml ? `<div class="shelf-grid">${dimsHtml}</div>` : ""}
            <div class="shelf-gates">
              ${gatesHtml}
              <span class="mono-xs muted">${m.peak_torque_nm} Nm · ${m.peak_regen_w} W · ${Number(m.infer_ms).toFixed(2)} ms</span>
            </div>
            <div class="shelf-foot">
              <div class="row-gap">
                ${m.parent_id ? `<button class="btn-pri btn-sm btn-sh-diff" data-track="${esc(m.track_id)}" data-base="${esc(m.parent_id)}" data-cand="${esc(m.id)}" type="button">对比父版本</button>` : ""}
                <button class="btn-txt btn-sh-drawer" data-id="${esc(m.id)}" type="button">完整画像与真机${m.real_test_count ? ` (${m.real_test_count})` : ""}</button>
                <a class="btn-txt muted" href="/api/submissions/${esc(m.id)}/hard-cases" download>导出难例</a>
                <button class="btn-txt muted btn-sh-cmp" data-id="${esc(m.id)}" type="button">加入对比</button>
              </div>
              <span class="mono-xs muted">隐藏 ${Number(m.hidden_score).toFixed(2)} · 安全 ${Number(m.safety_score).toFixed(1)}</span>
            </div>
          </div>
        </td>
      </tr>`;
  }

  /* ================= LEADERBOARD & PARETO ================= */
  async function loadLeaderboard() {
    const params = new URLSearchParams({
      track_id: state.activeTrack,
      tier: $("#lb-tier").value,
      sort_by: $("#lb-sort").value,
      search: $("#lb-search").value.trim(),
    });
    const data = await api(`/api/leaderboard?${params}`);
    state.leaderboard = data.items || [];
    updateHeading();

    // Auto-expand families when drilling into a single track or searching
    const hasSearch = $("#lb-search").value.trim().length > 0;
    if ((state.activeTrack !== "all" || hasSearch) && state.lbMode === "grouped") {
      buildFamilies(state.leaderboard).forEach((f) => state.expandedFamilies.add(f.id));
    }

    renderTable(state.leaderboard);
    if (state.boardSub === "pareto") renderPareto(state.leaderboard);
  }

  function renderTable(items) {
    const tbody = $("#lb-tbody");
    if (!items.length) {
      tbody.innerHTML = `<tr><td colspan="7" class="empty-cell">无匹配策略</td></tr>`;
      return;
    }

    if (state.lbMode === "flat") {
      tbody.innerHTML = items
        .map((m) => {
          const checked = state.selectedCompare.includes(m.id) ? "checked" : "";
          const open = state.expandedModels.has(m.id);
          const meta = (state.activeTrack === "all"
            ? [m.track_name, m.author, shortDate(m.created_at)]
            : [m.sub_track || m.robot, m.author, shortDate(m.created_at)]
          ).filter(Boolean).join(" · ");

          return `
            <tr class="row-click flat-ver-row ${open ? "ver-open" : ""}" data-mid="${esc(m.id)}">
              <td class="w-chk" onclick="event.stopPropagation()">
                <input type="checkbox" class="row-chk" data-id="${esc(m.id)}" ${checked} aria-label="对比" />
              </td>
              <td class="w-rk">${m.rank}</td>
              <td>
                <div class="sub-bar">
                  <div>
                    <div class="m-name">${esc(m.name)}</div>
                    <div class="m-sub">${esc(meta)}</div>
                  </div>
                  <div class="ver-acts" onclick="event.stopPropagation()">
                    ${m.parent_id ? `<button class="btn-txt muted btn-qdiff" data-track="${esc(m.track_id)}" data-base="${esc(m.parent_id)}" data-cand="${esc(m.id)}" type="button">对比上版</button>` : ""}
                  </div>
                </div>
              </td>
              <td class="w-spark">${buildMicroBars(m)}</td>
              <td class="num"><span class="sc-val">${Number(m.total_score).toFixed(2)}</span>${deltaTxt(m.parent_delta)}</td>
              <td class="num muted">${Number(m.elo_rating).toFixed(0)}</td>
              <td class="num">${tierCell(m.tier)}</td>
            </tr>
            ${open ? renderInlineShelfHtml(m) : ""}`;
        })
        .join("");
    } else {
      const families = buildFamilies(items);
      const allOpen = families.length > 0 && families.every((f) => state.expandedFamilies.has(f.id));
      $("#btn-toggle-all").textContent = allOpen ? "收起全部" : "展开全部";

      tbody.innerHTML = families
        .map((f, idx) => {
          const isOpen = state.expandedFamilies.has(f.id);
          const c = f.champion;
          const single = f.versions.length === 1;
          const singleOpen = single && state.expandedModels.has(c.id);

          const famRow = `
            <tr class="row-click fam-row ${isOpen || singleOpen ? "open" : ""}" data-fid="${esc(f.id)}" data-single-mid="${single ? esc(c.id) : ""}">
              <td class="w-chk"><span class="chev">▸</span></td>
              <td class="w-rk">${idx + 1}</td>
              <td>
                <div class="fam-head">
                  <span class="fam-title">${esc(f.title)}</span>
                  <span class="fam-champ">${esc(c.name)}</span>
                  ${f.versions.length > 1 ? `<span class="fam-cnt">${f.versions.length} 版</span>` : ""}
                </div>
              </td>
              <td class="w-spark">${buildSparkline(f.chrono, c.id)}</td>
              <td class="num"><span class="sc-val">${Number(c.total_score).toFixed(2)}</span>${deltaTxt(f.totalGain)}</td>
              <td class="num muted">${Number(c.elo_rating).toFixed(0)}</td>
              <td class="num">${tierCell(c.tier)}</td>
            </tr>`;

          if (single) {
            return famRow + (singleOpen ? renderInlineShelfHtml(c) : "");
          }
          if (!isOpen) return famRow;

          const verRows = f.versions
            .map((m, vi) => {
              const isLast = vi === f.versions.length - 1;
              const vOpen = state.expandedModels.has(m.id);
              const checked = state.selectedCompare.includes(m.id) ? "checked" : "";
              const isChamp = m.id === c.id;
              return `
                <tr class="row-click ver-row ${isLast && !vOpen ? "last-ver" : ""} ${vOpen ? "ver-open" : ""}" data-mid="${esc(m.id)}">
                  <td class="w-chk" onclick="event.stopPropagation()">
                    <input type="checkbox" class="row-chk" data-id="${esc(m.id)}" ${checked} aria-label="对比" />
                  </td>
                  <td class="w-rk"></td>
                  <td>
                    <div class="tree-cell">
                      <div class="ver-main">
                        <span class="ver-name">${esc(m.name)}</span>
                        ${isChamp ? `<span class="ver-sota">SOTA</span>` : ""}
                        <span class="ver-meta">${esc(m.author)} · ${shortDate(m.created_at)}</span>
                      </div>
                      <div class="ver-acts" onclick="event.stopPropagation()">
                        ${m.parent_id ? `<button class="btn-txt muted btn-qdiff" data-track="${esc(m.track_id)}" data-base="${esc(m.parent_id)}" data-cand="${esc(m.id)}" type="button">对比上版</button>` : ""}
                      </div>
                    </div>
                  </td>
                  <td class="w-spark">${buildMicroBars(m)}</td>
                  <td class="num"><span class="sc-val">${Number(m.total_score).toFixed(2)}</span>${deltaTxt(m.parent_delta)}</td>
                  <td class="num muted">${Number(m.elo_rating).toFixed(0)}</td>
                  <td class="num">${tierCell(m.tier)}</td>
                </tr>
                ${vOpen ? renderInlineShelfHtml(m) : ""}`;
            })
            .join("");

          return famRow + verRows;
        })
        .join("");
    }

    wireTableRows(tbody);
  }

  function wireTableRows(tbody) {
    tbody.querySelectorAll("tr.fam-row").forEach((tr) => {
      tr.addEventListener("click", () => {
        const smid = tr.dataset.singleMid;
        if (smid) {
          if (state.expandedModels.has(smid)) state.expandedModels.delete(smid);
          else state.expandedModels.add(smid);
        } else {
          const fid = tr.dataset.fid;
          if (state.expandedFamilies.has(fid)) state.expandedFamilies.delete(fid);
          else state.expandedFamilies.add(fid);
        }
        renderTable(state.leaderboard);
      });
    });

    tbody.querySelectorAll("tr[data-mid]").forEach((tr) => {
      tr.addEventListener("click", () => {
        const mid = tr.dataset.mid;
        if (state.expandedModels.has(mid)) state.expandedModels.delete(mid);
        else state.expandedModels.add(mid);
        renderTable(state.leaderboard);
      });
    });

    tbody.querySelectorAll(".row-chk").forEach((cb) => {
      cb.addEventListener("change", () => toggleCompare(cb.dataset.id, cb.checked));
    });
    tbody.querySelectorAll(".btn-qdiff, .btn-sh-diff").forEach((b) => {
      b.addEventListener("click", () => jumpToDiff(b.dataset.track, b.dataset.base, b.dataset.cand));
    });
    tbody.querySelectorAll(".btn-sh-drawer").forEach((b) => {
      b.addEventListener("click", () => openDrawer(b.dataset.id));
    });
    tbody.querySelectorAll(".btn-sh-cmp").forEach((b) => {
      b.addEventListener("click", () => {
        toggleCompare(b.dataset.id, true);
        toast("已加入对比");
      });
    });
  }

  function toggleCompare(id, on) {
    if (on) {
      if (!state.selectedCompare.includes(id)) {
        if (state.selectedCompare.length >= 4) state.selectedCompare.shift();
        state.selectedCompare.push(id);
      }
    } else {
      state.selectedCompare = state.selectedCompare.filter((x) => x !== id);
    }
    const dock = $("#compare-dock");
    if (!state.selectedCompare.length) {
      dock.classList.add("hidden");
    } else {
      dock.classList.remove("hidden");
      const names = state.selectedCompare.map((x) => state.leaderboard.find((m) => m.id === x)?.name || x);
      $("#compare-dock-info").textContent = names.length <= 2 ? names.join(" / ") : `已选 ${names.length} 个模型`;
      $("#btn-dock-go").disabled = state.selectedCompare.length < 2;
    }
    renderTable(state.leaderboard);
  }

  function renderPareto(items) {
    const stage = $("#pareto-stage");
    if (!items.length) {
      stage.innerHTML = `<div class="empty-cell">无数据</div>`;
      return;
    }
    const W = 960, H = 350;
    const pad = { l: 44, r: 24, t: 24, b: 34 };
    const xs = items.map((m) => Number(m.capability_score));
    const ys = items.map((m) => Number(m.safety_score));
    const minX = Math.max(35, Math.floor((Math.min(...xs) - 5) / 5) * 5);
    const maxX = Math.min(100, Math.ceil((Math.max(...xs) + 3) / 5) * 5);
    const minY = Math.max(35, Math.floor((Math.min(...ys) - 5) / 5) * 5);
    const maxY = Math.min(100, Math.ceil((Math.max(...ys) + 3) / 5) * 5);
    const sx = Math.max(10, maxX - minX);
    const sy = Math.max(10, maxY - minY);
    const px = (v) => pad.l + ((v - minX) / sx) * (W - pad.l - pad.r);
    const py = (v) => H - pad.b - ((v - minY) / sy) * (H - pad.t - pad.b);

    let grid = "";
    for (let i = 0; i <= 4; i++) {
      const gx = minX + (sx * i) / 4;
      const gy = minY + (sy * i) / 4;
      const xp = px(gx), yp = py(gy);
      grid += `<line x1="${xp.toFixed(1)}" y1="${pad.t}" x2="${xp.toFixed(1)}" y2="${H - pad.b}" stroke="var(--line)" stroke-dasharray="2,4"/>`;
      grid += `<text x="${xp.toFixed(1)}" y="${H - pad.b + 16}" text-anchor="middle" fill="var(--text-dim)" font-size="10.5" font-family="var(--font-mono)">${gx.toFixed(0)}</text>`;
      grid += `<line x1="${pad.l}" y1="${yp.toFixed(1)}" x2="${W - pad.r}" y2="${yp.toFixed(1)}" stroke="var(--line)" stroke-dasharray="2,4"/>`;
      grid += `<text x="${pad.l - 8}" y="${(yp + 3.5).toFixed(1)}" text-anchor="end" fill="var(--text-dim)" font-size="10.5" font-family="var(--font-mono)">${gy.toFixed(0)}</text>`;
    }

    const frontier = items.filter((m) => m.on_pareto).sort((a, b) => a.capability_score - b.capability_score);
    const frontSvg = frontier.length >= 2
      ? `<polyline points="${frontier.map((m) => `${px(m.capability_score).toFixed(1)},${py(m.safety_score).toFixed(1)}`).join(" ")}" fill="none" stroke="var(--accent)" stroke-width="1.6"/>`
      : "";

    const placed = [];
    const dots = items
      .map((m) => {
        const cx = px(m.capability_score), cy = py(m.safety_score);
        const fill = m.on_pareto ? "var(--accent)" : tierColor(m.tier);
        const r = m.on_pareto ? 5.5 : 4;
        let lbl = "";
        if (m.on_pareto) {
          let ly = cy - 11;
          if (placed.some((p) => Math.abs(p.x - cx) < 90 && Math.abs(p.y - ly) < 16)) ly = cy + 18;
          placed.push({ x: cx, y: ly });
          lbl = `<text x="${cx.toFixed(1)}" y="${ly.toFixed(1)}" text-anchor="middle" fill="var(--text)" font-size="11" font-weight="500">${esc(m.name)}</text>`;
        }
        return `
          <g class="p-dot" data-id="${esc(m.id)}" data-cx="${cx.toFixed(1)}" data-cy="${cy.toFixed(1)}" style="cursor:pointer">
            <circle cx="${cx.toFixed(1)}" cy="${cy.toFixed(1)}" r="${r}" fill="${fill}" stroke="var(--bg)" stroke-width="1.5"/>
            ${lbl}
          </g>`;
      })
      .join("");

    stage.innerHTML = `
      <svg class="pareto-svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid meet">
        ${grid}
        <line id="ch-x" x1="${pad.l}" y1="0" x2="${W - pad.r}" y2="0" stroke="var(--accent)" stroke-width="1" stroke-dasharray="2,4" opacity="0"/>
        <line id="ch-y" x1="0" y1="${pad.t}" x2="0" y2="${H - pad.b}" stroke="var(--accent)" stroke-width="1" stroke-dasharray="2,4" opacity="0"/>
        ${frontSvg}
        ${dots}
      </svg>
      <div class="pareto-tip hidden" id="pareto-tip"></div>`;

    const tip = $("#pareto-tip"), chX = $("#ch-x"), chY = $("#ch-y");
    const byId = Object.fromEntries(items.map((m) => [m.id, m]));
    stage.querySelectorAll(".p-dot").forEach((g) => {
      g.addEventListener("mouseenter", (e) => {
        const m = byId[g.dataset.id];
        if (!m) return;
        chX.setAttribute("y1", g.dataset.cy); chX.setAttribute("y2", g.dataset.cy); chX.setAttribute("opacity", "0.5");
        chY.setAttribute("x1", g.dataset.cx); chY.setAttribute("x2", g.dataset.cx); chY.setAttribute("opacity", "0.5");
        tip.innerHTML = `
          <div><strong>${esc(m.name)}</strong></div>
          <div class="muted-xs">${esc(m.track_name)} · ${esc(m.author)}</div>
          <div class="mono-xs" style="margin-top:4px">${Number(m.total_score).toFixed(2)} · Elo ${Number(m.elo_rating).toFixed(0)} · ${m.capability_score}/${m.safety_score}</div>`;
        tip.classList.remove("hidden");
        const rect = stage.getBoundingClientRect();
        tip.style.left = `${Math.min(rect.width - 190, Math.max(8, e.clientX - rect.left + 12))}px`;
        tip.style.top = `${Math.max(8, e.clientY - rect.top - 20)}px`;
      });
      g.addEventListener("mouseleave", () => {
        tip.classList.add("hidden");
        chX.setAttribute("opacity", "0"); chY.setAttribute("opacity", "0");
      });
      g.addEventListener("click", () => openDrawer(g.dataset.id));
    });
  }

  /* ================= TEAM ================= */
  async function loadTeamPanel() {
    if (!state.overview) return;
    const { contributors, records } = state.overview;
    $("#team-tbody").innerHTML = (contributors || [])
      .map(
        (c, i) => `
          <tr>
            <td class="w-rk">${i + 1}</td>
            <td><strong>${esc(c.author)}</strong> <span class="muted-xs">${c.track_count} 赛道</span></td>
            <td class="num">${c.sota_count}</td>
            <td class="num">${c.l3_count}</td>
            <td class="num">${c.submissions}</td>
            <td class="num" style="color:var(--accent);font-weight:600">${Number(c.points).toFixed(1)}</td>
          </tr>`
      )
      .join("");

    $("#records-list").innerHTML = (records || [])
      .map(
        (r) => `
          <div class="feed-item" data-id="${esc(r.submission_id)}">
            <div class="feed-top"><span>${esc(r.author)}</span><span class="mono-xs">${shortDate(r.created_at)}</span></div>
            <div class="feed-title">${esc(r.headline)}${r.delta_text ? `<span class="d-num up">${esc(r.delta_text)}</span>` : ""}</div>
          </div>`
      )
      .join("");
    $("#records-list").querySelectorAll(".feed-item").forEach((el) => el.addEventListener("click", () => openDrawer(el.dataset.id)));

    try {
      const wh = await api("/api/settings/webhook");
      $("#webhook-url").value = wh.webhook_url || "";
    } catch (_) {}
  }

  /* ================= RADAR SVG ================= */
  function buildRadarSvg(dims, series) {
    const active = (dims || []).filter((d) => d.max > 0);
    const n = active.length;
    if (n < 3) return "";
    const size = 256, cx = 128, cy = 128, R = 84;
    const ang = (i) => -Math.PI / 2 + (2 * Math.PI * i) / n;

    let rings = "";
    for (let lvl = 1; lvl <= 4; lvl++) {
      const r = (R * lvl) / 4;
      const pts = active.map((_, i) => `${(cx + r * Math.cos(ang(i))).toFixed(1)},${(cy + r * Math.sin(ang(i))).toFixed(1)}`).join(" ");
      rings += `<polygon points="${pts}" fill="none" stroke="var(--line)" stroke-width="1"/>`;
    }
    let axes = "";
    active.forEach((d, i) => {
      const x2 = cx + R * Math.cos(ang(i)), y2 = cy + R * Math.sin(ang(i));
      const lx = cx + (R + 22) * Math.cos(ang(i)), ly = cy + (R + 18) * Math.sin(ang(i));
      axes += `<line x1="${cx}" y1="${cy}" x2="${x2.toFixed(1)}" y2="${y2.toFixed(1)}" stroke="var(--line)" stroke-width="1"/>`;
      axes += `<text x="${lx.toFixed(1)}" y="${(ly + 3.5).toFixed(1)}" text-anchor="middle" fill="var(--text-sec)" font-size="10.5">${esc(d.name)}</text>`;
    });

    const polys = series
      .map((s) => {
        const coords = active.map((d, i) => {
          const r = R * Math.max(0, Math.min(1, Number((s.values || {})[d.key] || 0) / d.max));
          return [cx + r * Math.cos(ang(i)), cy + r * Math.sin(ang(i))];
        });
        return `<polygon points="${coords.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" ")}" fill="${s.fill}" stroke="${s.color}" stroke-width="1.6"/>`;
      })
      .join("");

    return `<svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">${rings}${axes}${polys}</svg>`;
  }

  /* ================= DRAWER ================= */
  async function openDrawer(subId) {
    $("#drawer-backdrop").classList.remove("hidden");
    $("#model-drawer").classList.remove("hidden");
    $("#drawer-title").textContent = "…";
    $("#drawer-sub").textContent = "";
    $("#drawer-body").innerHTML = "";

    try {
      const data = await api(`/api/submissions/${subId}`);
      const s = data.submission, t = data.track;
      $("#drawer-title").textContent = s.name;
      $("#drawer-sub").textContent = `${t.name} · ${s.author} · ${s.created_at} · ${tierLabel(s.tier)}`;

      const gatesHtml = Object.entries(s.gates || {})
        .map(([k, v], i) => `<div class="g-item"><b><i class="dot ${v.pass ? "L3" : "FAIL"}"></i>${esc((t.gate_labels || [])[i] || k)}</b><span>${esc(v.value)}</span></div>`)
        .join("");

      const failHtml = (data.failed_preview || []).length
        ? data.failed_preview.map((f) => `<div class="fail-row"><span>${esc(f.title)}</span>${statusTxt(f.status)}</div>`).join("")
        : `<span class="st-txt ok">全部通过</span>`;

      const rtHtml = (data.real_tests || []).length
        ? data.real_tests
            .map(
              (r) => `
                <div class="rt-item">
                  <div class="sub-bar">
                    <strong>${esc(r.venue)} · ${esc(r.harness_mode)}</strong>
                    <span class="st-txt ${r.outcome === "通过" ? "ok" : r.outcome === "有瑕疵" ? "warn" : "fail"}">${esc(r.outcome)}</span>
                  </div>
                  <div class="muted-xs" style="margin-top:2px">${esc(r.note)}</div>
                  <div class="mono-xs muted" style="margin-top:2px">${esc(r.tester)} · ${esc(r.created_at)}</div>
                </div>`
            )
            .join("")
        : `<div class="muted-xs">暂无记录</div>`;

      $("#drawer-body").innerHTML = `
        <div class="kv-strip">
          <div class="kv-col"><span>综合分</span><strong>${Number(s.total_score).toFixed(2)}</strong></div>
          <div class="kv-col"><span>隐藏分</span><strong>${Number(s.hidden_score).toFixed(2)}</strong></div>
          <div class="kv-col"><span>Elo</span><strong>${Number(s.elo_rating).toFixed(0)}</strong></div>
          <div class="kv-col"><span>通过</span><strong>${data.scenario_stats.pass}/${data.scenario_stats.total}</strong></div>
        </div>

        <div class="row-gap">
          ${data.parent ? `<button class="btn-pri btn-sm" id="drw-diff-parent" type="button">对比父版本</button>` : ""}
          <a class="btn-txt" href="/api/submissions/${esc(s.id)}/hard-cases" download>导出难例</a>
          <button class="btn-txt muted" id="drw-add-cmp" type="button">加入对比</button>
        </div>

        ${s.notes ? `<div class="muted-xs">${esc(s.notes)}</div>` : ""}

        <div class="drw-sec">
          <div class="drw-sec-h"><span>门禁</span><span class="mono-xs">${s.peak_torque_nm} Nm · ${s.peak_regen_w} W</span></div>
          <div class="gate-row">${gatesHtml}</div>
        </div>

        <div class="drw-sec">
          <div class="drw-sec-h"><span>六维</span><span class="mono-xs">${Number(s.infer_ms).toFixed(2)} ms</span></div>
          <div class="radar-box">${buildRadarSvg(t.dim_labels, [{ values: s.dims, color: "var(--accent)", fill: "rgba(56, 189, 248, 0.16)" }])}</div>
        </div>

        <div class="drw-sec">
          <div class="drw-sec-h"><span>异常项</span><span class="mono-xs">${data.scenario_stats.pass}/${data.scenario_stats.total}</span></div>
          <div>${failHtml}</div>
        </div>

        ${
          s.video_url
            ? `<div class="drw-sec">
                 <details class="drawer-vid-details">
                   <summary>▸ 展开评测实录</summary>
                   <video class="drawer-vid" src="${esc(s.video_url)}" controls playsinline muted loop preload="none"></video>
                 </details>
               </div>`
            : ""
        }

        <div class="drw-sec">
          <div class="drw-sec-h"><span>真机战绩</span></div>
          <div>${rtHtml}</div>
          <form class="rt-form" id="rt-add-form">
            <input type="text" id="rt-tester" class="bare-input" placeholder="测试员" required />
            <input type="text" id="rt-venue" class="bare-input" placeholder="场地" required />
            <select id="rt-harness" class="bare-select"><option value="护绳首测">护绳首测</option><option value="无保护">无保护</option><option value="吊装测试">吊装测试</option></select>
            <select id="rt-outcome" class="bare-select"><option value="通过">通过</option><option value="有瑕疵">有瑕疵</option><option value="摔倒中止">摔倒中止</option></select>
            <input type="text" id="rt-note" class="bare-input full" placeholder="实测结论" required />
            <button class="btn-pri btn-sm full" type="submit">登记</button>
          </form>
        </div>
      `;

      $("#drw-diff-parent")?.addEventListener("click", () => {
        closeDrawer();
        jumpToDiff(s.track_id, data.parent.id, s.id);
      });
      $("#drw-add-cmp")?.addEventListener("click", () => {
        toggleCompare(s.id, true);
        toast("已加入对比");
      });
      $("#rt-add-form")?.addEventListener("submit", async (e) => {
        e.preventDefault();
        await api(`/api/submissions/${s.id}/real-tests`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            tester: $("#rt-tester").value.trim(),
            venue: $("#rt-venue").value.trim(),
            harness_mode: $("#rt-harness").value,
            outcome: $("#rt-outcome").value,
            note: $("#rt-note").value.trim(),
          }),
        });
        toast("已登记");
        openDrawer(s.id);
        loadOverview();
      });
    } catch (err) {
      $("#drawer-body").innerHTML = `<span class="st-txt fail">${esc(err.message)}</span>`;
    }
  }

  function closeDrawer() {
    $("#drawer-backdrop").classList.add("hidden");
    $("#model-drawer").classList.add("hidden");
  }

  /* ================= MULTI-MODEL COMPARISON MATRIX TABLE ================= */
  function jumpToDiff(trackId, baseId, candId, extraIds = []) {
    state.diffTrack = trackId;
    if ($("#diff-track-select").querySelector(`option[value="${CSS.escape(trackId)}"]`)) {
      $("#diff-track-select").value = trackId;
    }
    const ids = [baseId, candId, ...extraIds].filter(Boolean);
    switchView("diff");
    loadDiffView(ids);
  }

  function pickLineagePreset(nodes) {
    if (!nodes.length) return [];
    const byId = Object.fromEntries(nodes.map((n) => [n.id, n]));
    const champ = [...nodes].sort((a, b) => Number(b.total_score) - Number(a.total_score))[0];
    const chain = [];
    let cur = champ;
    const seen = new Set();
    while (cur && !seen.has(cur.id)) {
      chain.unshift(cur.id);
      seen.add(cur.id);
      cur = cur.parent_id ? byId[cur.parent_id] : null;
    }
    if (chain.length >= 2) return chain.slice(-4);
    const sorted = [...nodes].sort((a, b) => Number(a.total_score) - Number(b.total_score));
    return sorted.slice(-Math.min(3, sorted.length)).map((n) => n.id);
  }

  function pickTop3Preset(nodes) {
    return [...nodes]
      .sort((a, b) => Number(b.total_score) - Number(a.total_score))
      .slice(0, Math.min(3, nodes.length))
      .map((n) => n.id);
  }

  async function loadDiffView(prefIds = null) {
    const tid = $("#diff-track-select").value || state.diffTrack;
    state.diffTrack = tid;
    const lin = await api(`/api/lineage?track_id=${encodeURIComponent(tid)}`);
    state.diffLineage = lin;
    state.cmpNodes = lin.nodes || [];
    state.cmpScenLimit = 40;

    const validIds = new Set(state.cmpNodes.map((n) => n.id));
    if (Array.isArray(prefIds) && prefIds.length) {
      const kept = prefIds.filter((id) => validIds.has(id));
      state.cmpIds = kept.length ? kept.slice(0, 5) : pickLineagePreset(state.cmpNodes);
    } else if (!state.cmpIds.length || !state.cmpIds.every((id) => validIds.has(id))) {
      state.cmpIds = pickLineagePreset(state.cmpNodes);
    }

    await refreshCompareMatrix();
  }

  async function ensureModelExtras(trackId, ids) {
    const missingDetails = ids.filter((id) => !state.cmpDetails[id]);
    const missingScens = ids.filter((id) => !state.cmpScenarios[id]);

    await Promise.all([
      ...missingDetails.map(async (id) => {
        try {
          state.cmpDetails[id] = await api(`/api/submissions/${encodeURIComponent(id)}`);
        } catch (_) {}
      }),
      ...missingScens.map(async (id) => {
        try {
          const p1 = await api(`/api/suites?track_id=${encodeURIComponent(trackId)}&model_id=${encodeURIComponent(id)}&page=1&page_size=200`);
          let all = p1.items || [];
          if (p1.total > all.length) {
            const p2 = await api(`/api/suites?track_id=${encodeURIComponent(trackId)}&model_id=${encodeURIComponent(id)}&page=2&page_size=200`);
            all = all.concat(p2.items || []);
          }
          state.cmpScenarios[id] = Object.fromEntries(all.map((it) => [it.scenario_id, it]));
        } catch (_) {
          state.cmpScenarios[id] = {};
        }
      }),
    ]);
  }

  async function refreshCompareMatrix() {
    const byId = Object.fromEntries(state.cmpNodes.map((n) => [n.id, n]));
    const cols = state.cmpIds.map((id) => byId[id]).filter(Boolean);
    if (!cols.length) {
      $("#cmp-thead").innerHTML = "";
      $("#cmp-tbody").innerHTML = `<tr><td class="empty-cell">暂无可对比模型</td></tr>`;
      return;
    }

    // Update "+ 添加对比" select with remaining models in track
    const chosen = new Set(state.cmpIds);
    const avail = state.cmpNodes.filter((n) => !chosen.has(n.id));
    const addSel = $("#cmp-add-select");
    addSel.innerHTML =
      `<option value="">+ 添加对比</option>` +
      avail.map((n) => `<option value="${esc(n.id)}">${esc(n.name)} · ${Number(n.total_score).toFixed(2)}</option>`).join("");
    addSel.classList.toggle("hidden", !avail.length || state.cmpIds.length >= 5);

    // Optional lineage & video panels
    if (state.diffLineage) renderLineage(state.diffLineage, cols[0].id, cols[cols.length - 1].id);
    const pairA = cols[0], pairB = cols[cols.length - 1];
    const hasVid = cols.length >= 2 && Boolean(pairA.video_url || pairB.video_url);
    $("#btn-toggle-cmp-video").classList.toggle("hidden", !hasVid);
    if (hasVid) {
      $("#diff-vid-pair-label").textContent = `${pairA.name}  vs  ${pairB.name}`;
      $("#diff-vid-a-title").textContent = pairA.name;
      $("#diff-vid-b-title").textContent = pairB.name;
      const va = $("#diff-vid-a"), vb = $("#diff-vid-b");
      const srcA = pairA.video_url || pairB.video_url;
      const srcB = pairB.video_url || pairA.video_url;
      if (va.getAttribute("src") !== srcA) va.src = srcA;
      if (vb.getAttribute("src") !== srcB) vb.src = srcB;
    } else {
      state.cmpShowVideo = false;
      $("#diff-video-panel").classList.add("hidden");
    }

    // Render core matrix immediately from in-memory nodes, then hydrate stats & scenarios
    renderCompareTable(cols);
    await ensureModelExtras(state.diffTrack, state.cmpIds);
    renderCompareTable(cols);
    renderScenarioMatrix(cols);
  }

  function renderCompareTable(cols) {
    const track = state.trackMap[state.diffTrack] || state.cmpDetails[cols[0].id]?.track || { dim_labels: [], gate_labels: [] };
    const bestScore = Math.max(...cols.map((m) => Number(m.total_score)));
    const allOpts = state.cmpNodes
      .map((n) => `<option value="${esc(n.id)}">${esc(n.name)} (${Number(n.total_score).toFixed(1)})</option>`)
      .join("");

    // Header row
    $("#cmp-thead").innerHTML = `
      <tr>
        <th><span class="muted-xs">对比项 · ${cols.length} 模型</span></th>
        ${cols
          .map((m, ci) => {
            const isBase = ci === 0;
            const isBest = cols.length > 1 && Number(m.total_score) === bestScore;
            return `
              <th class="cmp-col-head ${isBest ? "is-best" : isBase ? "is-base" : ""}">
                <div class="cmp-col-top">
                  <select class="cmp-col-select" data-ci="${ci}" aria-label="选择模型">${allOpts}</select>
                </div>
                <div class="cmp-col-meta">
                  <span>${esc(m.author)} · ${shortDate(m.created_at)}</span>
                  <span class="cmp-col-acts">
                    ${isBase ? `<span class="cmp-tag-base">基准</span>` : `<button class="cmp-col-btn btn-set-base" data-ci="${ci}" type="button">设基准</button>`}
                    ${isBest ? `<span class="cmp-tag-best">最优</span>` : ""}
                    ${cols.length > 2 ? `<button class="cmp-col-btn btn-rm-col" data-ci="${ci}" type="button" title="移除">×</button>` : ""}
                  </span>
                </div>
              </th>`;
          })
          .join("")}
      </tr>`;

    $("#cmp-thead").querySelectorAll(".cmp-col-select").forEach((sel) => {
      const ci = Number(sel.dataset.ci);
      sel.value = cols[ci].id;
      sel.addEventListener("change", () => {
        state.cmpIds[ci] = sel.value;
        // Deduplicate while keeping order
        state.cmpIds = [...new Set(state.cmpIds)];
        refreshCompareMatrix();
      });
    });
    $("#cmp-thead").querySelectorAll(".btn-set-base").forEach((b) =>
      b.addEventListener("click", () => {
        const ci = Number(b.dataset.ci);
        const [picked] = state.cmpIds.splice(ci, 1);
        state.cmpIds.unshift(picked);
        refreshCompareMatrix();
      })
    );
    $("#cmp-thead").querySelectorAll(".btn-rm-col").forEach((b) =>
      b.addEventListener("click", () => {
        const ci = Number(b.dataset.ci);
        state.cmpIds.splice(ci, 1);
        refreshCompareMatrix();
      })
    );

    const base = cols[0];
    const colSpan = cols.length + 1;

    const numRow = (label, subLabel, getter, opts = {}) => {
      const { digits = 2, invert = false, unit = "", hero = false, barMax = 0 } = opts;
      const vals = cols.map((m) => Number(getter(m)));
      const allSame = vals.every((v) => Math.abs(v - vals[0]) < 1e-4);
      if (state.cmpOnlyDiff && allSame) return "";
      const best = invert ? Math.min(...vals) : Math.max(...vals);
      const baseVal = vals[0];
      return `
        <tr>
          <td class="cmp-k">${esc(label)}${subLabel ? `<small>${esc(subLabel)}</small>` : ""}</td>
          ${cols
            .map((m, ci) => {
              const v = vals[ci];
              const isBest = !allSame && Math.abs(v - best) < 1e-4;
              const d = ci === 0 ? "" : deltaTxt(v - baseVal, invert, unit ? ` ${unit}` : "");
              const bar = barMax > 0 ? `<div class="cmp-dim-bar"><i style="width:${Math.min(100, (v / barMax) * 100).toFixed(0)}%"></i></div>` : "";
              return `<td class="cmp-v ${hero ? "hero-v" : ""} ${isBest ? "best-cell" : ""}">${v.toFixed(digits)}${unit ? ` <span class="muted-xs">${unit}</span>` : ""}${d}${bar}</td>`;
            })
            .join("")}
        </tr>`;
    };

    const secHeader = (id, title) => {
      const collapsed = state.cmpCollapsedSecs.has(id);
      return `<tr class="cmp-sec-row" data-sec="${id}"><td colspan="${colSpan}"><span class="cmp-sec-lbl">${collapsed ? "▸" : "▾"} ${title}</span></td></tr>`;
    };

    let html = "";

    // 1. Core Overview
    html += secHeader("overview", "核心总览");
    if (!state.cmpCollapsedSecs.has("overview")) {
      html += numRow("综合总分", "", (m) => m.total_score, { digits: 2, hero: true });
      html += numRow("隐藏盲测", "", (m) => m.hidden_score, { digits: 2 });
      html += numRow("安全姿态", "", (m) => m.safety_score, { digits: 1 });
      html += numRow("观感 Elo", "", (m) => m.elo_rating, { digits: 0 });

      const tiers = cols.map((m) => m.tier);
      if (!state.cmpOnlyDiff || new Set(tiers).size > 1) {
        html += `<tr><td class="cmp-k">认证等级</td>${cols.map((m) => `<td>${tierCell(m.tier)}</td>`).join("")}</tr>`;
      }

      const passRates = cols.map((m) => {
        const st = state.cmpDetails[m.id]?.scenario_stats;
        return st && st.total ? { pass: st.pass, total: st.total, pct: (st.pass / st.total) * 100 } : null;
      });
      if (passRates.some(Boolean)) {
        const bestPct = Math.max(...passRates.map((p) => (p ? p.pct : -1)));
        const allSamePct = passRates.every((p) => p && passRates[0] && Math.abs(p.pct - passRates[0].pct) < 0.01);
        if (!state.cmpOnlyDiff || !allSamePct) {
          html += `<tr><td class="cmp-k">场景通过</td>${passRates
            .map((p, ci) => {
              if (!p) return `<td class="cmp-v muted">—</td>`;
              const isBest = !allSamePct && Math.abs(p.pct - bestPct) < 0.01;
              const d = ci > 0 && passRates[0] ? deltaTxt(p.pass - passRates[0].pass) : "";
              return `<td class="cmp-v ${isBest ? "best-cell" : ""}">${p.pass}/${p.total} <span class="muted-xs">${p.pct.toFixed(0)}%</span>${d}</td>`;
            })
            .join("")}</tr>`;
        }
      }
    }

    // 2. 6-Dim Breakdown
    const activeDims = (track.dim_labels || []).filter((d) => d.max > 0);
    if (activeDims.length) {
      html += secHeader("dims", "六维分项");
      if (!state.cmpCollapsedSecs.has("dims")) {
        activeDims.forEach((d) => {
          html += numRow(d.name, `/${d.max}`, (m) => (m.dims || {})[d.key] || 0, { digits: 1, barMax: d.max });
        });
      }
    }

    // 3. Safety Gates
    const gateKeys = Object.keys(base.gates || {});
    if (gateKeys.length) {
      html += secHeader("gates", "安全门禁");
      if (!state.cmpCollapsedSecs.has("gates")) {
        const glabels = track.gate_labels || [];
        gateKeys.forEach((gk, idx) => {
          const vals = cols.map((m) => (m.gates || {})[gk]);
          const sigs = vals.map((g) => (g ? `${g.pass}:${g.value}` : "—"));
          if (state.cmpOnlyDiff && new Set(sigs).size === 1) return;
          html += `
            <tr>
              <td class="cmp-k">${esc(glabels[idx] || gk)}</td>
              ${vals
                .map((g) =>
                  g
                    ? `<td><span class="cmp-gate-v"><i class="dot ${g.pass ? "L3" : "FAIL"}"></i>${esc(g.value)}</span></td>`
                    : `<td class="cmp-v muted">—</td>`
                )
                .join("")}
            </tr>`;
        });
      }
    }

    // 4. Hardware & Real-World
    html += secHeader("hw", "硬件与真机");
    if (!state.cmpCollapsedSecs.has("hw")) {
      html += numRow("峰值力矩", "越低越优", (m) => m.peak_torque_nm, { digits: 1, invert: true, unit: "Nm" });
      html += numRow("母线回馈", "越低越优", (m) => m.peak_regen_w, { digits: 0, invert: true, unit: "W" });
      html += numRow("推理耗时", "越低越优", (m) => m.infer_ms, { digits: 2, invert: true, unit: "ms" });

      const rts = cols.map((m) => state.cmpDetails[m.id]?.real_tests || []);
      const rtStrs = rts.map((list) => (list.length ? `${list[0].outcome} (${list.length})` : "—"));
      if (!state.cmpOnlyDiff || new Set(rtStrs).size > 1) {
        html += `<tr><td class="cmp-k">真机战绩</td>${rts
          .map((list) => {
            if (!list.length) return `<td class="cmp-v muted">—</td>`;
            const o = list[0].outcome;
            const cls = o === "通过" ? "ok" : o === "有瑕疵" ? "warn" : "fail";
            return `<td><span class="st-txt ${cls}">${esc(o)}</span> <span class="mono-xs muted">${list.length} 次</span></td>`;
          })
          .join("")}</tr>`;
      }

      if (!state.cmpOnlyDiff) {
        html += `<tr><td class="cmp-k">改动说明</td>${cols.map((m) => `<td class="cmp-v note-v">${esc(m.notes || "—")}</td>`).join("")}</tr>`;
      }
    }

    $("#cmp-tbody").innerHTML = html || `<tr><td colspan="${colSpan}" class="empty-cell">所有对比项完全一致</td></tr>`;
    $("#cmp-tbody").querySelectorAll(".cmp-sec-row").forEach((tr) => {
      tr.addEventListener("click", () => {
        const s = tr.dataset.sec;
        if (state.cmpCollapsedSecs.has(s)) state.cmpCollapsedSecs.delete(s);
        else state.cmpCollapsedSecs.add(s);
        renderCompareTable(cols);
      });
    });
  }

  function renderScenarioMatrix(cols) {
    const rankSt = (s) => (s === "PASS" ? 2 : s === "WARN" ? 1 : 0);
    const scenMaps = cols.map((m) => state.cmpScenarios[m.id] || {});

    // Union of scenario IDs across compared models
    const allIds = new Set();
    const metaById = {};
    scenMaps.forEach((mp) => {
      Object.entries(mp).forEach(([sid, item]) => {
        allIds.add(sid);
        if (!metaById[sid]) metaById[sid] = item;
      });
    });

    const rows = [...allIds].sort().map((sid) => {
      const cells = scenMaps.map((mp) => mp[sid] || null);
      const baseR = cells[0] ? rankSt(cells[0].status) : -1;
      const statuses = cells.map((c) => (c ? c.status : ""));
      const hasDiff = new Set(statuses).size > 1;
      const improved = cells.slice(1).some((c) => c && baseR >= 0 && rankSt(c.status) > baseR);
      const regressed = cells.slice(1).some((c) => c && baseR >= 0 && rankSt(c.status) < baseR);
      return { sid, meta: metaById[sid], cells, baseR, hasDiff, improved, regressed };
    });

    const diffCnt = rows.filter((r) => r.hasDiff).length;
    const impCnt = rows.filter((r) => r.improved).length;
    const regCnt = rows.filter((r) => r.regressed).length;
    $("#cmp-scen-count").textContent = `${rows.length}`;
    $("#cnt-sdiff").textContent = diffCnt;
    $("#cnt-simproved").textContent = impCnt;
    $("#cnt-sregressed").textContent = regCnt;
    $("#cnt-sall").textContent = rows.length;

    const q = state.cmpScenSearch.trim().toLowerCase();
    const filtered = rows.filter((r) => {
      if (state.cmpScenFilter === "diff" && !r.hasDiff) return false;
      if (state.cmpScenFilter === "improved" && !r.improved) return false;
      if (state.cmpScenFilter === "regressed" && !r.regressed) return false;
      if (q) {
        const hay = `${r.sid} ${r.meta.title} ${r.meta.suite_name}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    $("#cmp-scen-thead").innerHTML = `
      <tr>
        <th>场景</th>
        ${cols.map((m, ci) => `<th>${esc(m.name)}${ci === 0 ? ` <span class="cmp-tag-base">基准</span>` : ""}</th>`).join("")}
      </tr>`;

    const tb = $("#cmp-scen-tbody");
    if (!filtered.length) {
      tb.innerHTML = `<tr><td colspan="${cols.length + 1}" class="empty-cell">该筛选下无场景</td></tr>`;
      return;
    }

    const shown = filtered.slice(0, state.cmpScenLimit);
    tb.innerHTML =
      shown
        .map(
          (r) => `
            <tr>
              <td class="cmp-k">${esc(r.meta.title)}<small>${esc(r.meta.suite_name)} · ${esc(r.sid)}</small></td>
              ${r.cells
                .map((c, ci) => {
                  if (!c) return `<td class="cmp-v muted">—</td>`;
                  const rnk = rankSt(c.status);
                  const chg = ci > 0 && r.baseR >= 0 ? (rnk > r.baseR ? "chg-up" : rnk < r.baseR ? "chg-down" : "") : "";
                  const scoreStr = Number.isFinite(Number(c.score)) ? Number(c.score).toFixed(0) : "";
                  return `<td><span class="sc-cell ${chg}">${statusTxt(c.status)} <span class="muted-xs">${scoreStr}</span></span></td>`;
                })
                .join("")}
            </tr>`
        )
        .join("") +
      (filtered.length > shown.length
        ? `<tr><td colspan="${cols.length + 1}" style="text-align:center;padding:12px 0"><button class="btn-txt" id="btn-scen-more" type="button">展开全部 ${filtered.length} 项场景</button></td></tr>`
        : "");

    $("#btn-scen-more")?.addEventListener("click", () => {
      state.cmpScenLimit = filtered.length;
      renderScenarioMatrix(cols);
    });
  }

  function renderLineage(lin, baseId, candId) {
    const box = $("#lineage-canvas");
    const nodes = lin.nodes || [];
    if (!nodes.length) {
      box.innerHTML = `<div class="empty-cell">无演化记录</div>`;
      return;
    }
    const byId = Object.fromEntries(nodes.map((n) => [n.id, n]));
    const kids = {}, roots = [];
    nodes.forEach((n) => {
      if (n.parent_id && byId[n.parent_id]) (kids[n.parent_id] ||= []).push(n);
      else roots.push(n);
    });

    const pos = {};
    let row = 0;
    function lay(node, depth) {
      const ch = kids[node.id] || [];
      pos[node.id] = { col: depth, row };
      if (!ch.length) row += 1;
      else ch.forEach((k, i) => { if (i > 0) row += 1; lay(k, depth + 1); });
    }
    roots.forEach((r, i) => { if (i > 0) row += 1; lay(r, 0); });

    const maxC = Math.max(...Object.values(pos).map((p) => p.col), 1);
    const maxR = Math.max(...Object.values(pos).map((p) => p.row), 0);
    const colW = 274, rowH = 82, cardW = 212, cardH = 56;
    const W = Math.max(760, (maxC + 1) * colW + 16);
    const H = (maxR + 1) * rowH + 16;

    const edgesSvg = (lin.edges || [])
      .map((e) => {
        const p1 = pos[e.from], p2 = pos[e.to];
        if (!p1 || !p2) return "";
        const x1 = 8 + p1.col * colW + cardW, y1 = 10 + p1.row * rowH + cardH / 2;
        const x2 = 8 + p2.col * colW, y2 = 10 + p2.row * rowH + cardH / 2;
        const mx = (x1 + x2) / 2;
        const col = e.delta >= 0 ? "var(--green)" : "var(--red)";
        return `
          <g class="lin-edge" data-from="${esc(e.from)}" data-to="${esc(e.to)}" style="cursor:pointer">
            <path d="M${x1},${y1} C${mx},${y1} ${mx},${y2} ${x2},${y2}" fill="none" stroke="${col}" stroke-width="1.4" opacity="0.7"/>
            <text x="${mx}" y="${(y1 + y2) / 2 - 5}" text-anchor="middle" fill="${col}" font-size="10.5" font-weight="600" font-family="var(--font-mono)">${e.delta >= 0 ? "+" : ""}${e.delta.toFixed(1)}</text>
          </g>`;
      })
      .join("");

    const selectedSet = new Set(state.cmpIds);
    const nodesSvg = nodes
      .map((n) => {
        const p = pos[n.id];
        const x = 8 + p.col * colW, y = 10 + p.row * rowH;
        const idx = state.cmpIds.indexOf(n.id);
        const isBase = idx === 0;
        const isIn = selectedSet.has(n.id);
        const stroke = isBase ? "var(--text)" : isIn ? "var(--accent)" : "var(--line)";
        const sw = isIn ? 1.5 : 1;
        const badge = isIn ? (isBase ? "基准" : `#${idx + 1}`) : "";
        return `
          <g class="lin-node" data-id="${esc(n.id)}" style="cursor:pointer">
            <rect x="${x}" y="${y}" width="${cardW}" height="${cardH}" rx="6" fill="var(--surface)" stroke="${stroke}" stroke-width="${sw}"/>
            <text x="${x + 10}" y="${y + 22}" fill="var(--text)" font-size="11.5" font-weight="500">${esc(n.name.slice(0, 22))}</text>
            <text x="${x + 10}" y="${y + 42}" fill="${tierColor(n.tier)}" font-size="12.5" font-weight="600" font-family="var(--font-mono)">${Number(n.total_score).toFixed(2)}</text>
            <text x="${x + 64}" y="${y + 42}" fill="var(--text-dim)" font-size="10.5">${tierLabel(n.tier)} · ${esc(n.author)}</text>
            ${badge ? `<text x="${x + cardW - 10}" y="${y + 20}" text-anchor="end" fill="${isBase ? "var(--text)" : "var(--accent)"}" font-size="10.5" font-weight="600" font-family="var(--font-mono)">${badge}</text>` : ""}
          </g>`;
      })
      .join("");

    box.innerHTML = `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">${edgesSvg}${nodesSvg}</svg>`;
    box.querySelectorAll(".lin-edge").forEach((el) =>
      el.addEventListener("click", () => {
        state.cmpIds = [el.dataset.from, el.dataset.to];
        refreshCompareMatrix();
      })
    );
    box.querySelectorAll(".lin-node").forEach((el) =>
      el.addEventListener("click", () => {
        const id = el.dataset.id;
        if (state.cmpIds.includes(id)) {
          if (state.cmpIds.length > 2) state.cmpIds = state.cmpIds.filter((x) => x !== id);
        } else {
          if (state.cmpIds.length >= 5) state.cmpIds.pop();
          state.cmpIds.push(id);
        }
        refreshCompareMatrix();
      })
    );
  }

  /* ================= ARENA ================= */
  async function loadArenaView() {
    await Promise.all([loadArenaPair(), loadArenaStandings()]);
  }

  async function loadArenaPair() {
    const tid = $("#arena-track-select").value || "all";
    state.arenaVoted = false;
    $("#arena-box-left").classList.remove("winner");
    $("#arena-box-right").classList.remove("winner");
    $("#arena-reveal-left").classList.add("hidden");
    $("#arena-reveal-right").classList.add("hidden");
    $("#arena-result-banner").classList.add("hidden");
    $$(".vote-btn").forEach((b) => (b.disabled = false));

    try {
      const p = await api(`/api/arena/pair?track_id=${encodeURIComponent(tid)}`);
      state.arenaPair = p;
      $("#arena-match-meta").textContent = `${p.track_name} · ${p.robot}`;
      const vl = $("#arena-vid-left"), vr = $("#arena-vid-right");
      vl.src = p.left.video_url;
      vr.src = p.right.video_url;
      vl.play().catch(() => {});
      vr.play().catch(() => {});
    } catch (err) {
      $("#arena-match-meta").textContent = err.message;
    }
  }

  async function voteArena(winner) {
    if (!state.arenaPair || state.arenaVoted) return;
    state.arenaVoted = true;
    $$(".vote-btn").forEach((b) => (b.disabled = true));
    try {
      const r = await api("/api/arena/vote", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          track_id: state.arenaPair.track_id,
          model_a_id: state.arenaPair.left.id,
          model_b_id: state.arenaPair.right.id,
          winner,
          voter: $("#arena-voter").value.trim() || "研发成员",
        }),
      });
      if (winner === "A") $("#arena-box-left").classList.add("winner");
      if (winner === "B") $("#arena-box-right").classList.add("winner");
      $("#arena-reveal-left").innerHTML = `${esc(r.left.name)} · ${Number(r.left.elo_rating).toFixed(0)}${deltaTxt(r.left.elo_delta)}`;
      $("#arena-reveal-right").innerHTML = `${esc(r.right.name)} · ${Number(r.right.elo_rating).toFixed(0)}${deltaTxt(r.right.elo_delta)}`;
      $("#arena-reveal-left").classList.remove("hidden");
      $("#arena-reveal-right").classList.remove("hidden");

      const bar = $("#arena-result-banner");
      bar.innerHTML = `<span>已计入 · ${esc(r.left.name)} vs ${esc(r.right.name)}</span><button class="btn-pri btn-sm" id="btn-arena-cont" type="button">下一组</button>`;
      bar.classList.remove("hidden");
      $("#btn-arena-cont").addEventListener("click", loadArenaPair);
      loadArenaStandings();
      loadOverview();
    } catch (err) {
      toast(err.message);
      state.arenaVoted = false;
      $$(".vote-btn").forEach((b) => (b.disabled = false));
    }
  }

  async function loadArenaStandings() {
    const tid = $("#arena-track-select").value || "all";
    const data = await api(`/api/arena/standings?track_id=${encodeURIComponent(tid)}`);
    $("#arena-total-votes").textContent = `${data.total_votes} 票`;
    $("#arena-standings-tbody").innerHTML = (data.items || [])
      .map((it) => {
        let gap = `<span class="st-txt muted">0</span>`;
        if (it.rank_gap >= 2) gap = `<span class="st-txt ok">+${it.rank_gap}</span>`;
        else if (it.rank_gap <= -2) gap = `<span class="st-txt fail">${it.rank_gap}</span>`;
        return `
          <tr class="row-click" data-id="${esc(it.id)}">
            <td class="w-rk">${it.elo_rank}</td>
            <td><div class="m-name">${esc(it.name)}</div><div class="m-sub">${esc(it.track_name)} · ${esc(it.author)} · ${it.elo_matches} 局</div></td>
            <td class="num sc-val">${Number(it.elo_rating).toFixed(1)}</td>
            <td class="num muted">${Number(it.total_score).toFixed(2)}</td>
            <td class="num">${gap}</td>
          </tr>`;
      })
      .join("");
    $("#arena-standings-tbody").querySelectorAll("tr.row-click").forEach((r) => r.addEventListener("click", () => openDrawer(r.dataset.id)));
  }

  /* ================= SUITES & 3D ================= */
  function setSuitesSubView(sv) {
    state.suitesView = sv;
    $$("#suites-view-tabs .t-tab").forEach((b) => b.classList.toggle("active", b.dataset.sv === sv));
    $("#suites-list-wrap").classList.toggle("hidden", sv !== "list");
    $("#suites-gallery-wrap").classList.toggle("hidden", sv !== "gallery");
  }

  async function loadSuitesView() {
    const params = new URLSearchParams({
      track_id: state.suitesTrack,
      suite: state.suitesSuite,
      status: state.suitesStatus,
      search: state.suitesSearch,
      model_id: state.suitesModel,
      page: String(state.suitesPage),
      page_size: "24",
    });
    const data = await api(`/api/suites?${params}`);
    const t = data.track;
    $("#suites-desc").textContent = `${t.core_count} 核心 · ${t.ext_count} 扩展 · ${t.hidden_count} 盲测`;

    const ms = $("#suites-model-select");
    ms.innerHTML = (data.models || []).map((m) => `<option value="${esc(m.id)}">${esc(m.name)} · ${Number(m.total_score).toFixed(2)}</option>`).join("");
    if (data.active_model_id) {
      state.suitesModel = data.active_model_id;
      ms.value = data.active_model_id;
    }

    $("#suites-chips").innerHTML =
      `<button class="s-link ${state.suitesSuite === "all" ? "active" : ""}" data-code="all" type="button">全部 ${data.total}</button>` +
      (data.suite_chips || [])
        .map((c) => `<button class="s-link ${state.suitesSuite === c.code ? "active" : ""}" data-code="${esc(c.code)}" type="button">${esc(c.name)} ${c.pass}/${c.total}</button>`)
        .join("");
    $("#suites-chips").querySelectorAll(".s-link").forEach((b) =>
      b.addEventListener("click", () => {
        state.suitesSuite = b.dataset.code;
        state.suitesPage = 1;
        loadSuitesView();
      })
    );

    $("#suites-tbody").innerHTML = (data.items || []).length
      ? data.items
          .map(
            (it) => `
              <tr>
                <td><div class="m-name">${esc(it.title)}</div><div class="m-sub mono-xs">${esc(it.scenario_id)}</div></td>
                <td class="muted-xs">${esc(it.suite_name)}</td>
                <td>${statusTxt(it.status)}</td>
                <td class="num">${Number(it.score).toFixed(1)}</td>
              </tr>`
          )
          .join("")
      : `<tr><td colspan="4" class="empty-cell">无场景</td></tr>`;

    const tp = Math.max(1, Math.ceil(data.total / data.page_size));
    $("#suites-pager").innerHTML = `
      <span class="mono-xs muted">${data.page} / ${tp}</span>
      <button class="btn-txt muted" id="pg-prev" ${data.page <= 1 ? "disabled" : ""} type="button">上一页</button>
      <button class="btn-txt muted" id="pg-next" ${data.page >= tp ? "disabled" : ""} type="button">下一页</button>`;
    $("#pg-prev")?.addEventListener("click", () => { state.suitesPage -= 1; loadSuitesView(); });
    $("#pg-next")?.addEventListener("click", () => { state.suitesPage += 1; loadSuitesView(); });

    state.suitesGalleryAll = data.gallery_3d || [];
    const hasGal = state.suitesGalleryAll.length > 0;
    $("#btn-sv-gallery").classList.toggle("hidden", !hasGal);
    if (!hasGal && state.suitesView === "gallery") setSuitesSubView("list");
    renderGallery();
  }

  function renderGallery() {
    $("#gallery-grid").innerHTML = state.suitesGalleryAll
      .map(
        (g, i) => `
          <div class="g-card" data-id="${esc(g.id)}">
            <img src="${esc(g.thumb_url)}" alt="${esc(g.title)}" loading="${i < 12 ? "eager" : "lazy"}" />
            <div class="g-title">${esc(g.title)}</div>
            <div class="g-desc">${esc(g.desc)}</div>
          </div>`
      )
      .join("");
    $("#gallery-grid").querySelectorAll(".g-card").forEach((c) =>
      c.addEventListener("click", () => {
        const g = state.suitesGalleryAll.find((x) => x.id === c.dataset.id);
        if (!g) return;
        $("#modal-scene-title").textContent = g.title;
        $("#modal-scene-desc").textContent = g.desc;
        $("#modal-scene-img").src = g.thumb_url;
        $("#modal-scene-group").textContent = g.group || "";
        const glb = $("#modal-scene-glb");
        glb.href = g.glb_url || g.thumb_url;
        glb.classList.toggle("hidden", !g.glb_url);
        $("#scene-modal-backdrop").classList.remove("hidden");
      })
    );
  }

  /* ================= SUBMIT & JOBS ================= */
  async function refreshSubmitParentOptions() {
    const tid = $("#submit-track").value || "locomotion";
    const data = await api(`/api/leaderboard?track_id=${encodeURIComponent(tid)}&sort_by=created_at`);
    $("#submit-parent").innerHTML =
      `<option value="">无</option>` +
      (data.items || []).map((m) => `<option value="${esc(m.id)}">${esc(m.name)} · ${Number(m.total_score).toFixed(2)}</option>`).join("");
    updateCliPreview();
  }

  function updateCliPreview() {
    const track = $("#submit-track").value || "locomotion";
    const ver = $("#submit-version").value.trim() || "v0.1";
    const author = $("#submit-author").value.trim() || "姓名";
    const parent = $("#submit-parent").value;
    $("#cli-cmd-preview").textContent = `doso-bench submit ./policy.tar.gz --track ${track} --version ${ver} --author ${author}${parent ? ` --parent ${parent}` : ""} --wait`;
  }

  async function loadJobs() {
    const data = await api("/api/jobs");
    const box = $("#jobs-list");
    if (!data.items || !data.items.length) {
      box.innerHTML = `<div class="empty-cell">暂无任务</div>`;
      return;
    }
    let active = false;
    box.innerHTML = data.items
      .map((j) => {
        if (!["completed", "failed"].includes(j.status)) active = true;
        const fillCls = j.status === "completed" ? "done" : j.status === "failed" ? "err" : "";
        const stCls = j.status === "completed" ? "ok" : j.status === "failed" ? "fail" : "muted";
        const logs = (j.logs || []).slice(-2).map((l) => `<div>[${esc(l.time)}] ${esc(l.msg)}</div>`).join("");
        return `
          <div class="job-item">
            <div class="job-top">
              <strong>${esc(j.name)}</strong>
              <span class="st-txt ${stCls}">${esc(j.stage_label)} ${j.progress}%</span>
            </div>
            <div class="muted-xs mono-xs">${esc(j.track_name)} · ${esc(j.author)} · ${esc(j.filename)}</div>
            <div class="job-bar"><div class="job-fill ${fillCls}" style="width:${j.progress}%"></div></div>
            <div class="job-log">${logs}</div>
            ${
              j.submission_id
                ? `<div class="row-gap" style="margin-top:6px">
                     <button class="btn-txt btn-jv" data-id="${esc(j.submission_id)}" type="button">详情</button>
                     ${j.parent_id ? `<button class="btn-txt muted btn-jd" data-track="${esc(j.track_id)}" data-base="${esc(j.parent_id)}" data-cand="${esc(j.submission_id)}" type="button">对比父版本</button>` : ""}
                   </div>`
                : ""
            }
          </div>`;
      })
      .join("");

    box.querySelectorAll(".btn-jv").forEach((b) => b.addEventListener("click", () => openDrawer(b.dataset.id)));
    box.querySelectorAll(".btn-jd").forEach((b) => b.addEventListener("click", () => jumpToDiff(b.dataset.track, b.dataset.base, b.dataset.cand)));

    if (active && !state.jobsTimer) {
      state.jobsTimer = setInterval(async () => {
        await loadJobs();
        await loadOverview();
        await loadLeaderboard();
      }, 850);
    } else if (!active && state.jobsTimer) {
      clearInterval(state.jobsTimer);
      state.jobsTimer = null;
      await loadOverview();
      await loadLeaderboard();
    }
  }

  /* ================= EVENTS ================= */
  function wire() {
    $$(".nav-link").forEach((b) => b.addEventListener("click", () => switchView(b.dataset.view)));
    $("#brand-home").addEventListener("click", () => switchView("leaderboard"));
    $("#btn-open-submit").addEventListener("click", () => switchView("submit"));
    $$("#board-subview-tabs .t-tab").forEach((b) => b.addEventListener("click", () => setBoardSub(b.dataset.sub)));
    $$("#lb-mode-tabs .m-btn").forEach((b) => b.addEventListener("click", () => setLbMode(b.dataset.mode)));

    $("#btn-toggle-all").addEventListener("click", () => {
      const fams = buildFamilies(state.leaderboard);
      const allOpen = fams.every((f) => state.expandedFamilies.has(f.id));
      if (allOpen) {
        state.expandedFamilies.clear();
        state.expandedModels.clear();
      } else {
        fams.forEach((f) => state.expandedFamilies.add(f.id));
      }
      renderTable(state.leaderboard);
    });

    for (const s of ["#lb-tier", "#lb-sort"]) $(s).addEventListener("change", loadLeaderboard);
    let lbTmr = null;
    $("#lb-search").addEventListener("input", () => {
      clearTimeout(lbTmr);
      lbTmr = setTimeout(loadLeaderboard, 160);
    });

    $("#btn-dock-clear").addEventListener("click", () => {
      state.selectedCompare = [];
      $("#compare-dock").classList.add("hidden");
      renderTable(state.leaderboard);
    });
    $("#btn-dock-go").addEventListener("click", () => {
      if (state.selectedCompare.length < 2) return;
      const [a, b, ...rest] = state.selectedCompare;
      const mB = state.leaderboard.find((x) => x.id === b) || state.leaderboard.find((x) => x.id === a);
      jumpToDiff(mB ? mB.track_id : "locomotion", a, b, rest);
    });

    $("#drawer-backdrop").addEventListener("click", closeDrawer);
    $("#btn-drawer-close").addEventListener("click", closeDrawer);
    $("#btn-modal-close").addEventListener("click", () => $("#scene-modal-backdrop").classList.add("hidden"));
    $("#scene-modal-backdrop").addEventListener("click", (e) => {
      if (e.target.id === "scene-modal-backdrop") $("#scene-modal-backdrop").classList.add("hidden");
    });

    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        closeDrawer();
        $("#scene-modal-backdrop").classList.add("hidden");
        return;
      }
      if (state.view !== "arena") return;
      if (["INPUT", "TEXTAREA", "SELECT"].includes(document.activeElement?.tagName)) return;
      const k = e.key.toLowerCase();
      if (k === "a") voteArena("A");
      else if (k === "d") voteArena("B");
      else if (k === "s") voteArena("TIE");
      else if (k === "f") voteArena("BOTH_BAD");
      else if (k === "n") loadArenaPair();
    });

    // Compare Matrix
    $("#diff-track-select").addEventListener("change", () => {
      state.cmpIds = [];
      loadDiffView();
    });
    $("#btn-cmp-lineage-preset").addEventListener("click", () => {
      state.cmpIds = pickLineagePreset(state.cmpNodes);
      refreshCompareMatrix();
    });
    $("#btn-cmp-top3-preset").addEventListener("click", () => {
      state.cmpIds = pickTop3Preset(state.cmpNodes);
      refreshCompareMatrix();
    });
    $("#cmp-add-select").addEventListener("change", () => {
      const id = $("#cmp-add-select").value;
      if (id && !state.cmpIds.includes(id) && state.cmpIds.length < 5) {
        state.cmpIds.push(id);
        refreshCompareMatrix();
      }
      $("#cmp-add-select").value = "";
    });
    $("#cmp-only-diff").addEventListener("change", () => {
      state.cmpOnlyDiff = $("#cmp-only-diff").checked;
      const byId = Object.fromEntries(state.cmpNodes.map((n) => [n.id, n]));
      renderCompareTable(state.cmpIds.map((id) => byId[id]).filter(Boolean));
    });
    $("#btn-toggle-lineage").addEventListener("click", () => {
      state.cmpShowLineage = !state.cmpShowLineage;
      $("#lineage-panel").classList.toggle("hidden", !state.cmpShowLineage);
      $("#btn-toggle-lineage").classList.toggle("muted", !state.cmpShowLineage);
    });
    $("#btn-toggle-cmp-video").addEventListener("click", () => {
      state.cmpShowVideo = !state.cmpShowVideo;
      $("#diff-video-panel").classList.toggle("hidden", !state.cmpShowVideo);
      $("#btn-toggle-cmp-video").classList.toggle("muted", !state.cmpShowVideo);
    });
    $("#btn-toggle-scen-sec").addEventListener("click", () => {
      state.cmpScenOpen = !state.cmpScenOpen;
      $("#cmp-scen-wrap").classList.toggle("hidden", !state.cmpScenOpen);
      $("#btn-toggle-scen-sec").firstChild.textContent = state.cmpScenOpen ? "▾ 逐场景对比 " : "▸ 逐场景对比 ";
    });
    $$("#cmp-scen-tabs .t-tab").forEach((b) =>
      b.addEventListener("click", () => {
        $$("#cmp-scen-tabs .t-tab").forEach((x) => x.classList.remove("active"));
        b.classList.add("active");
        state.cmpScenFilter = b.dataset.sf;
        state.cmpScenLimit = 40;
        const byId = Object.fromEntries(state.cmpNodes.map((n) => [n.id, n]));
        renderScenarioMatrix(state.cmpIds.map((id) => byId[id]).filter(Boolean));
      })
    );
    let cStmr = null;
    $("#cmp-scen-search").addEventListener("input", () => {
      clearTimeout(cStmr);
      cStmr = setTimeout(() => {
        state.cmpScenSearch = $("#cmp-scen-search").value;
        const byId = Object.fromEntries(state.cmpNodes.map((n) => [n.id, n]));
        renderScenarioMatrix(state.cmpIds.map((id) => byId[id]).filter(Boolean));
      }, 140);
    });

    const va = $("#diff-vid-a"), vb = $("#diff-vid-b"), scrub = $("#sync-scrubber");
    $("#btn-sync-play").addEventListener("click", () => {
      if (va.paused) {
        vb.currentTime = va.currentTime;
        va.play().catch(() => {}); vb.play().catch(() => {});
        $("#btn-sync-play").textContent = "暂停";
      } else {
        va.pause(); vb.pause();
        $("#btn-sync-play").textContent = "播放";
      }
    });
    $("#btn-sync-reset").addEventListener("click", () => {
      va.currentTime = 0; vb.currentTime = 0; scrub.value = "0";
      $("#sync-time-cur").textContent = "00:00";
    });
    $("#sync-speed").addEventListener("change", () => {
      const sp = Number($("#sync-speed").value);
      va.playbackRate = sp; vb.playbackRate = sp;
    });
    va.addEventListener("timeupdate", () => {
      if (va.duration > 0) {
        scrub.value = String(Math.round((va.currentTime / va.duration) * 1000));
        $("#sync-time-cur").textContent = fmtTime(va.currentTime);
        $("#sync-time-dur").textContent = fmtTime(va.duration);
      }
    });
    scrub.addEventListener("input", () => {
      if (va.duration > 0) {
        const t = (Number(scrub.value) / 1000) * va.duration;
        va.currentTime = t;
        if (vb.duration > 0) vb.currentTime = Math.min(vb.duration, t);
      }
    });

    // Arena
    $("#arena-track-select").addEventListener("change", loadArenaView);
    $("#btn-arena-next").addEventListener("click", loadArenaPair);
    $$(".vote-btn").forEach((b) => b.addEventListener("click", () => voteArena(b.dataset.winner)));

    // Suites
    $$("#suites-view-tabs .t-tab").forEach((b) => b.addEventListener("click", () => setSuitesSubView(b.dataset.sv)));
    $("#suites-track-select").addEventListener("change", () => {
      state.suitesTrack = $("#suites-track-select").value;
      state.suitesModel = ""; state.suitesSuite = "all"; state.suitesPage = 1;
      loadSuitesView();
    });
    $("#suites-model-select").addEventListener("change", () => { state.suitesModel = $("#suites-model-select").value; state.suitesPage = 1; loadSuitesView(); });
    let stmr = null;
    $("#suites-search").addEventListener("input", () => {
      clearTimeout(stmr);
      stmr = setTimeout(() => { state.suitesSearch = $("#suites-search").value.trim(); state.suitesPage = 1; loadSuitesView(); }, 160);
    });
    $$("#suites-status-tabs .t-tab").forEach((b) =>
      b.addEventListener("click", () => {
        $$("#suites-status-tabs .t-tab").forEach((x) => x.classList.remove("active"));
        b.classList.add("active");
        state.suitesStatus = b.dataset.st;
        state.suitesPage = 1;
        loadSuitesView();
      })
    );

    // Submit
    const dz = $("#dropzone"), fi = $("#submit-file");
    dz.addEventListener("click", () => fi.click());
    dz.addEventListener("dragover", (e) => { e.preventDefault(); dz.classList.add("dragover"); });
    dz.addEventListener("dragleave", () => dz.classList.remove("dragover"));
    dz.addEventListener("drop", (e) => { e.preventDefault(); dz.classList.remove("dragover"); if (e.dataTransfer.files.length) pickFile(e.dataTransfer.files[0]); });
    fi.addEventListener("change", () => { if (fi.files.length) pickFile(fi.files[0]); });

    $("#submit-track").addEventListener("change", refreshSubmitParentOptions);
    for (const id of ["#submit-version", "#submit-author", "#submit-parent"]) {
      $(id).addEventListener("input", updateCliPreview);
      $(id).addEventListener("change", updateCliPreview);
    }

    $("#submit-form").addEventListener("submit", async (e) => {
      e.preventDefault();
      if (!state.uploadFile) { toast("请先选择策略包"); return; }
      const fd = new FormData();
      fd.append("file", state.uploadFile);
      fd.append("track_id", $("#submit-track").value);
      fd.append("name", $("#submit-name").value.trim());
      fd.append("version", $("#submit-version").value.trim());
      fd.append("sub_track", $("#submit-subtrack").value.trim());
      fd.append("author", $("#submit-author").value.trim());
      fd.append("parent_id", $("#submit-parent").value);
      fd.append("notes", $("#submit-notes").value.trim());
      $("#btn-do-submit").disabled = true;
      try {
        await api("/api/jobs/submit", { method: "POST", body: fd });
        toast("已加入队列");
        state.uploadFile = null; fi.value = "";
        $("#dropzone-title").textContent = "选择或拖入策略包";
        $("#submit-form").reset();
        refreshSubmitParentOptions();
        await loadJobs();
      } catch (err) {
        toast(err.message);
      } finally {
        $("#btn-do-submit").disabled = false;
      }
    });

    $("#btn-refresh-jobs").addEventListener("click", loadJobs);
    $("#btn-copy-cli").addEventListener("click", () => { navigator.clipboard?.writeText($("#cli-cmd-preview").textContent); toast("已复制"); });

    // Webhook
    $("#btn-save-webhook").addEventListener("click", async () => {
      await api("/api/settings/webhook", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ webhook_url: $("#webhook-url").value.trim() }),
      });
      toast("已保存");
    });
    $("#btn-test-webhook").addEventListener("click", async () => {
      try { await api("/api/settings/webhook/test", { method: "POST" }); toast("已发送"); }
      catch (err) { toast(err.message); }
    });
  }

  function pickFile(f) {
    state.uploadFile = f;
    $("#dropzone-title").textContent = `${f.name} (${(f.size / 1024 / 1024).toFixed(2)} MB)`;
    if (!$("#submit-name").value.trim()) {
      $("#submit-name").value = f.name.replace(/\.(tar\.gz|tgz|zip|onnx)$/i, "").slice(0, 32);
    }
  }

  async function boot() {
    initTheme();
    wire();
    await loadOverview();
    await loadLeaderboard();
  }

  boot().catch((e) => toast(e.message));
})();
