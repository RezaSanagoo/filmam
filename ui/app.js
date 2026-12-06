"use strict";

const { invoke, convertFileSrc } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const tauriDialog = window.__TAURI__.dialog;
const appWindow = window.__TAURI__.window.getCurrentWindow();

// ===================== state =====================
const S = {
  page: "home",
  detailId: null,
  titles: [],
  hiddenTitles: [],
  lock: { has_password: false, unlocked: false },
  stats: {},
  cont: [],
  prefs: loadPrefs(),
  q: "",
  filters: {
    movies: { genre: "", sort: "added", chips: new Set() },
    series: { genre: "", sort: "added", chips: new Set() },
    favorites: { genre: "", sort: "added", chips: new Set() },
    search: { genre: "", sort: "rating", chips: new Set() },
    hidden: { genre: "", sort: "added", chips: new Set() },
  },
  season: {},
  heroId: null,
  metaRunning: false,
};

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];
const content = $("#content");

// ===================== helpers =====================
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const icon = (name, cls = "") => `<svg class="i ${cls}"><use href="#i-${name}"/></svg>`;
const posterUrl = (name) => (name ? convertFileSrc(name, "poster") : "");
const nameOf = (t) => t.imdb_name || t.name;

const GENRES_FA = {
  Action: "اکشن", Adventure: "ماجراجویی", Animation: "انیمیشن", Biography: "زندگی‌نامه", Comedy: "کمدی",
  Crime: "جنایی", Documentary: "مستند", Drama: "درام", Family: "خانوادگی", Fantasy: "فانتزی",
  "Film-Noir": "نوآر", History: "تاریخی", Horror: "ترسناک", Music: "موسیقی", Musical: "موزیکال",
  Mystery: "معمایی", News: "خبری", "Reality-TV": "واقع‌نما", Romance: "عاشقانه", "Sci-Fi": "علمی‌تخیلی",
  Short: "کوتاه", Sport: "ورزشی", "Talk-Show": "گفتگو محور", Thriller: "هیجان‌انگیز", War: "جنگی", Western: "وسترن",
  "Game-Show": "مسابقه",
};
const genreFa = (g) => GENRES_FA[g] || g;
const genresOf = (t) => (t.genres ? t.genres.split(",").map((g) => g.trim()).filter(Boolean) : []);
const QUALITY = ["", "480p", "720p", "1080p", "4K"];

function fmtSize(b) {
  if (!b) return "۰";
  const u = ["بایت", "کیلوبایت", "مگابایت", "گیگابایت", "ترابایت"];
  let i = 0;
  while (b >= 1024 && i < u.length - 1) { b /= 1024; i++; }
  return `${b.toFixed(i >= 3 ? 1 : 0)} ${u[i]}`;
}
function fmtTime(sec) {
  sec = Math.max(0, Math.floor(sec || 0));
  const h = Math.floor(sec / 3600), m = Math.floor((sec % 3600) / 60), s = sec % 60;
  return h ? `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}` : `${m}:${String(s).padStart(2, "0")}`;
}
function fmtRuntime(min) {
  if (!min) return "";
  const h = Math.floor(min / 60), m = min % 60;
  return h ? `${h} ساعت${m ? ` و ${m} دقیقه` : ""}` : `${m} دقیقه`;
}
function fmtVotes(v) {
  if (!v) return "";
  if (v >= 1e6) return `${(v / 1e6).toFixed(1)}M`;
  if (v >= 1e3) return `${Math.round(v / 1e3)}K`;
  return String(v);
}
const yearsOf = (t) => (t.kind === "series" && t.year ? (t.end_year && t.end_year !== t.year ? `${t.year}–${t.end_year}` : `${t.year}`) : t.year || "");

function toast(msg, kind = "") {
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.textContent = msg;
  $("#toasts").append(el);
  setTimeout(() => el.remove(), kind === "err" ? 7000 : 4000);
}

async function call(cmd, args) {
  try {
    return await invoke(cmd, args);
  } catch (e) {
    toast(String(e), "err");
    throw e;
  }
}

function modal(html, { wide = false } = {}) {
  const wrap = document.createElement("div");
  wrap.className = "modal-wrap";
  wrap.innerHTML = `<div class="modal ${wide ? "wide" : ""}">${html}</div>`;
  const close = () => wrap.remove();
  wrap.addEventListener("mousedown", (e) => { if (e.target === wrap) close(); });
  wrap.addEventListener("keydown", (e) => { if (e.key === "Escape") { e.stopPropagation(); close(); } });
  $$("[data-close]", wrap).forEach((b) => b.addEventListener("click", close));
  document.body.append(wrap);
  setTimeout(() => $("input, select, button.primary", wrap)?.focus(), 30);
  return { el: wrap, close };
}

function confirmBox(text, okText = "بله") {
  return new Promise((resolve) => {
    const m = modal(`<header><h3>${esc(text)}</h3></header>
      <footer><button class="btn primary" data-ok>${esc(okText)}</button><button class="btn" data-close>انصراف</button></footer>`);
    $("[data-ok]", m.el).onclick = () => { m.close(); resolve(true); };
    $$("[data-close]", m.el).forEach((b) => b.addEventListener("click", () => resolve(false)));
  });
}

function setBackdrop(poster, backdrop) {
  const b = $("#backdrop");
  const pic = backdrop || poster;
  b.classList.toggle("sharp", !!backdrop);
  if (pic) {
    b.style.backgroundImage = `url("${posterUrl(pic)}")`;
    b.style.opacity = "";
  } else {
    b.style.opacity = "0";
  }
}

// ===================== data =====================
async function loadData() {
  const [titles, stats, cont, lock] = await Promise.all([invoke("titles_list", { hidden: false }), invoke("stats"), invoke("continue_list"), invoke("lock_status")]);
  S.lock = lock;
  S.hiddenTitles = lock.unlocked ? await invoke("titles_list", { hidden: true }).catch(() => []) : [];
  S.titles = titles;
  S.stats = stats;
  S.cont = cont;
  renderSidebar();
}

function renderSidebar() {
  const st = S.stats;
  $("#c-movies").textContent = st.movies || "";
  $("#c-series").textContent = st.series || "";
  const fav = S.titles.filter((t) => t.favorite).length;
  $("#c-fav").textContent = fav || "";
  $("#c-recent").textContent = S.cont.length || "";
  $("#c-hidden").innerHTML = S.lock.unlocked ? (st.hidden || "") : S.lock.has_password ? icon("lock") : "";
  $("#stats-card").innerHTML = st.files
    ? `<b>${st.movies}</b> فیلم · <b>${st.series}</b> سریال<br>${st.files} فایل · ${fmtSize(st.size)}${st.notfound ? `<br><span style="color:var(--warn)">${st.notfound} عنوان بدون اطلاعات IMDb</span>` : ""}`
    : "هنوز پوشه‌ای اضافه نشده است";
  $$(".nav-btn").forEach((b) => b.classList.toggle("active", b.dataset.page === (S.page === "detail" ? S.from : S.page)));
}

// ===================== cards =====================
function posterBox(t, { play = true } = {}) {
  const img = t.poster
    ? `<img src="${posterUrl(t.poster)}" alt="" loading="lazy" onload="this.classList.add('loaded')" onerror="this.remove()">`
    : "";
  const badges = [];
  if (S.prefs.showBadges) {
    if (t.q >= 3) badges.push(`<span>${QUALITY[t.q]}</span>`);
    if (t.dubbed) badges.push(`<span class="dub">دوبله</span>`);
    else if (t.subbed) badges.push(`<span>زیرنویس</span>`);
  }
  const progress = t.kind === "series" && t.files && t.watched ? Math.min(100, (t.watched / t.files) * 100) : t.watched && t.kind === "movie" ? 100 : 0;
  return `<div class="poster">
    <div class="ph">${icon(t.kind === "series" ? "tv" : "film")}<span>${esc(nameOf(t))}</span></div>
    ${img}
    ${S.prefs.showRating && t.rating ? `<div class="badge-rating">${icon("star", "fill")}${t.rating.toFixed(1)}</div>` : ""}
    ${t.favorite ? `<div class="fav-dot">${icon("heart", "fill")}</div>` : ""}
    <div class="badges">${badges.join("")}</div>
    ${play ? `<div class="shade"><button class="play-fab" data-play="${t.id}" title="پخش">${icon("play", "fill")}</button></div>` : ""}
    ${progress ? `<div class="watched-bar"><i style="width:${progress}%"></i></div>` : ""}
  </div>`;
}

function card(t) {
  const sub = [t.year, t.kind === "series" ? `${t.seasons || 1} فصل · ${t.files} قسمت` : genresOf(t).slice(0, 1).map(genreFa)[0]]
    .filter(Boolean)
    .map((x) => `<span>${esc(x)}</span>`)
    .join("<span>·</span>");
  return `<div class="card" tabindex="0" data-open="${t.id}">
    ${posterBox(t)}
    <div class="card-title" title="${esc(nameOf(t))}">${esc(nameOf(t))}</div>
    <div class="card-sub">${sub}</div>
  </div>`;
}

function contCard(c) {
  const pct = c.duration ? Math.min(100, (c.position / c.duration) * 100) : 0;
  const t = { ...c, id: c.id, kind: c.kind };
  const ep = c.episode != null ? `فصل ${c.season || 1} · قسمت ${c.episode}` : "";
  return `<div class="card wcard" tabindex="0" data-resume="${c.file_id}">
    <div class="poster">
      <div class="ph">${icon(c.kind === "series" ? "tv" : "film")}</div>
      ${c.poster ? `<img src="${posterUrl(c.poster)}" alt="" loading="lazy" onload="this.classList.add('loaded')" onerror="this.remove()">` : ""}
      <div class="shade" style="opacity:1;background:linear-gradient(to top, rgb(0 0 0 / .8), transparent 70%)"><button class="play-fab" data-resume="${c.file_id}">${icon("play", "fill")}</button></div>
      <div class="watched-bar"><i style="width:${pct}%"></i></div>
    </div>
    <div class="card-title">${esc(nameOf(t))}</div>
    <div class="card-sub"><span>${esc(ep)}</span>${ep ? "<span>·</span>" : ""}<span>${fmtTime(c.duration - c.position)} مانده</span></div>
  </div>`;
}

const findTitle = (id) => S.titles.find((x) => x.id === id) || S.hiddenTitles.find((x) => x.id === id);

// ===================== navigation =====================
const TITLES = { hidden: "بخش مخفی", home: "خانه", movies: "فیلم‌ها", series: "سریال‌ها", favorites: "علاقه‌مندی‌ها", recent: "ادامهٔ تماشا", folders: "پوشه‌ها", settings: "تنظیمات و ظاهر", search: "نتایج جستجو" };

function inHiddenArea(page, id) {
  return page === "hidden" || (page === "detail" && S.hiddenTitles.some((x) => x.id === id));
}

function go(page, opts = {}) {
  // Leaving the hidden section locks it again.
  if (S.prefs.autoLock && S.lock.unlocked && inHiddenArea(S.page, S.detailId) && !inHiddenArea(page, opts.id ?? S.detailId)) {
    invoke("lock_lock");
    S.lock.unlocked = false;
    S.hiddenTitles = [];
  }
  if (page !== "detail") S.from = page;
  S.page = page;
  if (opts.id != null) S.detailId = opts.id;
  if (page !== "search" && !opts.keepQuery) {
    S.q = "";
    $("#q").value = "";
  }
  render();
  content.scrollTop = 0;
}

function render() {
  $("#page-title").textContent = page_title();
  renderSidebar();
  const p = S.page;
  if (p !== "detail" && p !== "home") setBackdrop(null);
  ({ hidden: renderHidden, home: renderHome, movies: renderGrid, series: renderGrid, favorites: renderGrid, search: renderGrid, recent: renderRecent, folders: renderFolders, settings: renderSettings, detail: renderDetail }[p] || renderHome)();
}
function page_title() {
  if (S.page === "detail") {
    const t = findTitle(S.detailId);
    return t ? (t.kind === "series" ? "سریال" : "فیلم") : "";
  }
  return TITLES[S.page] || "";
}

// ===================== home =====================
function emptyLibrary() {
  return `<div class="empty">
    <div class="big">${icon("film")}</div>
    <h2>به فیلمام خوش آمدید</h2>
    <p>پوشه‌هایی را که فیلم و سریال‌هایتان در آن‌ها است اضافه کنید. فیلمام فایل‌ها را پیدا می‌کند، نام و فصل و قسمت را تشخیص می‌دهد و پوستر، امتیاز و خلاصهٔ داستان را از IMDb می‌گیرد.</p>
    <button class="btn primary lg" data-act="add-folder">${icon("plus")}افزودن پوشه</button>
  </div>`;
}

function pickHero() {
  const withPoster = S.titles.filter((t) => t.poster);
  if (!withPoster.length) return S.titles[0];
  const cur = withPoster.find((t) => t.id === S.heroId);
  if (cur) return cur;
  const good = withPoster.filter((t) => (t.rating || 0) >= 7 && !t.watched);
  const pool = good.length ? good : withPoster;
  const t = pool[Math.floor(Math.random() * pool.length)];
  S.heroId = t.id;
  return t;
}

function heroHtml(t, { detail = false, full = null } = {}) {
  const genres = genresOf(t).map((g) => `<span class="tag">${esc(genreFa(g))}</span>`).join("");
  const meta = [
    t.rating ? `<span class="imdb"><span class="logo">IMDb</span>${t.rating.toFixed(1)}<small>/۱۰ ${t.votes ? `(${fmtVotes(t.votes)} رأی)` : ""}</small></span>` : "",
    yearsOf(t) ? `<span class="dot">${yearsOf(t)}</span>` : "",
    t.runtime && t.kind === "movie" ? `<span class="dot">${fmtRuntime(t.runtime)}</span>` : "",
    t.kind === "series" ? `<span class="dot">${t.seasons || 1} فصل · ${t.files} قسمت</span>` : "",
    t.certificate ? `<span class="dot"><span class="tag outline ltr">${esc(t.certificate)}</span></span>` : "",
  ].filter(Boolean).join("");
  const src = full || t;
  const plot = src.plot_fa ? `<p class="plot fa">${esc(src.plot_fa)}</p>` : src.plot ? `<p class="plot">${esc(src.plot)}</p>` : "";
  const resume = full ? resumeTarget(full) : null;
  const playLabel = resume?.position > 30 ? `ادامه از ${fmtTime(resume.position)}` : t.kind === "series" && resume?.episode != null ? `پخش فصل ${resume.season || 1} قسمت ${resume.episode}` : "پخش";
  return `<div class="hero">
    ${posterBox(t, { play: false })}
    <div>
      ${detail ? "" : `<div class="eyebrow">${t.kind === "series" ? "سریال پیشنهادی" : "فیلم پیشنهادی"}</div>`}
      <h2>${esc(nameOf(t))}</h2>
      ${detail && t.imdb_name && t.imdb_name !== t.name ? `<div class="muted" style="margin:-4px 0 10px;font-size:.88em">نام فایل: ${esc(t.name)}</div>` : ""}
      <div class="meta">${meta}</div>
      ${genres ? `<div class="chips" style="margin-bottom:16px">${genres}</div>` : ""}
      ${plot}
      ${detail && full ? facts(full) : ""}
      <div class="actions">
        ${detail
          ? `<button class="btn primary lg" data-act="play-main">${icon("play", "fill")}${esc(playLabel)}</button>
             <button class="btn lg glass" data-act="play-ext" title="پخش با پخش‌کنندهٔ پیش‌فرض ویندوز">${icon("external")}پخش با برنامهٔ سیستم</button>
             <button class="btn lg glass icon ${t.favorite ? "on" : ""}" data-act="fav" title="علاقه‌مندی">${icon("heart", t.favorite ? "fill" : "")}</button>
             <button class="btn lg glass icon" data-act="more" title="ویرایش و تطبیق">${icon("edit")}</button>`
          : `<button class="btn primary lg" data-play="${t.id}">${icon("play", "fill")}پخش</button>
             <button class="btn lg glass" data-open="${t.id}">جزئیات</button>
             <button class="btn lg glass icon" data-act="shuffle" title="پیشنهاد دیگر">${icon("shuffle")}</button>`}
      </div>
    </div>
  </div>`;
}

function facts(full) {
  const rows = [];
  if (full.directors) rows.push([full.kind === "series" ? "سازنده" : "کارگردان", full.directors]);
  if (full.cast_names) rows.push(["بازیگران", full.cast_names]);
  if (!rows.length) return "";
  return `<dl class="facts">${rows.map(([k, v]) => `<dt>${k}</dt><dd class="ltr" style="text-align:right">${esc(v)}</dd>`).join("")}</dl>`;
}

function renderHome() {
  if (!S.titles.length) {
    setBackdrop(null);
    content.innerHTML = emptyLibrary();
    return;
  }
  const hero = pickHero();
  setBackdrop(hero.poster, hero.backdrop);
  const by = (f, n = 24) => [...S.titles].sort(f).slice(0, n);
  const recentAdded = by((a, b) => (b.added_at || "").localeCompare(a.added_at || "") || b.id - a.id);
  const top = by((a, b) => (b.rating || 0) - (a.rating || 0)).filter((t) => t.rating);
  const series = by((a, b) => (b.last_played || b.added_at || "").localeCompare(a.last_played || a.added_at || "")).filter((t) => t.kind === "series");
  const dubbed = S.titles.filter((t) => t.dubbed && t.kind === "movie").slice(0, 24);
  const unwatched = S.titles.filter((t) => !t.watched && t.kind === "movie" && (t.rating || 0) >= 7.5).slice(0, 24);
  const row = (title, list, more) =>
    list.length
      ? `<div class="row"><div class="row-head"><h2>${title}</h2>${more ? `<button class="btn sm ghost" data-go="${more}">همه ${icon("arrow")}</button>` : ""}</div><div class="strip">${list.map(card).join("")}</div></div>`
      : "";
  content.innerHTML = `${heroHtml(hero)}
    ${S.cont.length ? `<div class="row"><div class="row-head"><h2>ادامهٔ تماشا</h2></div><div class="strip wide">${S.cont.map(contCard).join("")}</div></div>` : ""}
    ${row("تازه‌های کتابخانه", recentAdded)}
    ${row("بهترین امتیازها در IMDb", top)}
    ${row("سریال‌ها", series, "series")}
    ${row("هنوز ندیده‌اید", unwatched)}
    ${row("فیلم‌های دوبله", dubbed)}`;
}

// ===================== grid pages =====================
const CHIPS = [
  ["dub", "دوبله"],
  ["sub", "زیرنویس"],
  ["unwatched", "دیده‌نشده"],
  ["hd", "1080p به بالا"],
  ["nometa", "بدون اطلاعات"],
];

function filtered(page) {
  const f = S.filters[page];
  let list = page === "hidden" ? S.hiddenTitles : S.titles;
  if (page === "movies") list = list.filter((t) => t.kind === "movie");
  if (page === "series") list = list.filter((t) => t.kind === "series");
  if (page === "favorites") list = list.filter((t) => t.favorite);
  const q = S.q.trim().toLowerCase();
  if (q) {
    const words = q.split(/\s+/);
    list = list.filter((t) => {
      const hay = `${t.name} ${t.imdb_name || ""} ${t.year || ""} ${t.genres || ""} ${genresOf(t).map(genreFa).join(" ")}`.toLowerCase();
      return words.every((w) => hay.includes(w));
    });
  }
  if (f.genre) list = list.filter((t) => genresOf(t).includes(f.genre));
  const c = f.chips;
  if (c.has("dub")) list = list.filter((t) => t.dubbed);
  if (c.has("sub")) list = list.filter((t) => t.subbed);
  if (c.has("unwatched")) list = list.filter((t) => !t.watched || (t.kind === "series" && t.watched < t.files));
  if (c.has("hd")) list = list.filter((t) => t.q >= 3);
  if (c.has("nometa")) list = list.filter((t) => t.meta === "notfound" || t.meta === "pending");
  const sorts = {
    added: (a, b) => (b.added_at || "").localeCompare(a.added_at || "") || b.id - a.id,
    rating: (a, b) => (b.rating || 0) - (a.rating || 0),
    year: (a, b) => (b.year || 0) - (a.year || 0),
    name: (a, b) => nameOf(a).localeCompare(nameOf(b), "fa"),
    played: (a, b) => (b.last_played || "").localeCompare(a.last_played || ""),
  };
  return [...list].sort(sorts[f.sort] || sorts.added);
}

function renderGrid() {
  const page = S.page;
  const f = S.filters[page];
  const list = filtered(page);
  const base = page === "hidden" ? S.hiddenTitles : S.titles;
  const genres = [...new Set(base.filter((t) => page !== "movies" || t.kind === "movie").filter((t) => page !== "series" || t.kind === "series").flatMap(genresOf))].sort((a, b) => genreFa(a).localeCompare(genreFa(b), "fa"));
  if (!base.length) {
    content.innerHTML = page === "hidden"
      ? `${hiddenBar()}<div class="empty"><div class="big">${icon("lock")}</div><h2>بخش مخفی خالی است</h2><p>در صفحهٔ هر فیلم یا سریال، از دکمهٔ ویرایش گزینهٔ «انتقال به بخش مخفی» را بزنید.</p></div>`
      : emptyLibrary();
    return;
  }
  const sorts = [["added", "تازه‌ها"], ["rating", "امتیاز"], ["year", "سال"], ["name", "نام"], ["played", "اخیراً دیده"]];
  content.innerHTML = `${page === "hidden" ? hiddenBar() : ""}<div class="toolbar">
      <select class="input" id="f-genre" style="width:170px"><option value="">همهٔ ژانرها</option>${genres.map((g) => `<option value="${esc(g)}" ${g === f.genre ? "selected" : ""}>${esc(genreFa(g))}</option>`).join("")}</select>
      <div class="chips">${CHIPS.map(([k, l]) => `<button class="chip ${f.chips.has(k) ? "on" : ""}" data-chip="${k}">${l}</button>`).join("")}</div>
      <div class="grow"></div>
      <span class="muted" style="font-size:.86em">${list.length} عنوان</span>
      <div class="seg">${sorts.map(([k, l]) => `<button class="${f.sort === k ? "on" : ""}" data-sort="${k}">${l}</button>`).join("")}</div>
    </div>
    ${list.length ? `<div class="grid">${list.map(card).join("")}</div>` : `<div class="empty"><h2>چیزی پیدا نشد</h2><p>فیلترها یا جستجو را تغییر دهید.</p></div>`}`;
  $("#f-genre").onchange = (e) => { f.genre = e.target.value; renderGrid(); };
  $$("[data-chip]").forEach((b) => (b.onclick = () => { const k = b.dataset.chip; f.chips.has(k) ? f.chips.delete(k) : f.chips.add(k); renderGrid(); }));
  $$("[data-sort]").forEach((b) => (b.onclick = () => { f.sort = b.dataset.sort; renderGrid(); }));
}

function renderRecent() {
  content.innerHTML = S.cont.length
    ? `<div class="grid" style="grid-template-columns:repeat(auto-fill,minmax(calc(var(--card-w)*1.9),1fr))">${S.cont.map(contCard).join("")}</div>`
    : `<div class="empty"><div class="big">${icon("clock")}</div><h2>چیزی برای ادامه نیست</h2><p>فیلم‌ها و قسمت‌هایی که در پخش‌کنندهٔ داخلی نیمه‌کاره رها کنید، اینجا می‌آیند.</p></div>`;
}

// ===================== detail =====================
let detailFull = null;

function resumeTarget(full) {
  const files = full.files;
  if (!files.length) return null;
  const started = files.filter((f) => !f.watched && f.position > 30).sort((a, b) => (b.last_played || "").localeCompare(a.last_played || ""))[0];
  if (started) return started;
  if (full.kind === "series") {
    const lastWatched = files.reduce((acc, f, i) => (f.watched ? i : acc), -1);
    return files[lastWatched + 1] || files[0];
  }
  // Movies with several versions: prefer the best quality.
  const q = (f) => QUALITY.indexOf(f.quality || "");
  return [...files].sort((a, b) => q(b) - q(a))[0];
}

async function renderDetail() {
  const id = S.detailId;
  let full;
  try {
    full = await invoke("title_get", { id });
  } catch {
    go(S.from || "home");
    return;
  }
  if (S.page !== "detail" || S.detailId !== id) return;
  detailFull = full;
  const t = { ...(findTitle(id) || {}), ...full, files: full.files.length };
  t.seasons = new Set(full.files.map((f) => f.season || 1)).size;
  setBackdrop(t.poster, t.backdrop);
  const isSeries = t.kind === "series";
  let body = "";
  if (isSeries) {
    const seasons = [...new Set(full.files.map((f) => f.season || 1))].sort((a, b) => a - b);
    const target = resumeTarget(full);
    let cur = S.season[id] ?? (target?.season || seasons[0]);
    if (!seasons.includes(cur)) cur = seasons[0];
    S.season[id] = cur;
    const eps = full.files.filter((f) => (f.season || 1) === cur);
    body = `<div class="section-title">قسمت‌ها <span class="muted" style="font-weight:400;font-size:.8em">${full.files.filter((f) => f.watched).length} از ${full.files.length} دیده شده</span></div>
      ${seasons.length > 1 ? `<div class="season-tabs">${seasons.map((s) => `<button class="chip ${s === cur ? "on" : ""}" data-season="${s}">فصل ${s}</button>`).join("")}</div>` : ""}
      <div class="list">${eps.map((f) => fileRow(f, true)).join("")}</div>`;
  } else {
    body = `<div class="section-title">${full.files.length > 1 ? `نسخه‌ها (${full.files.length})` : "فایل"}</div><div class="list">${full.files.map((f) => fileRow(f, false)).join("")}</div>`;
  }
  content.innerHTML = `<div class="detail">
    <button class="btn sm ghost back" data-act="back">${icon("arrow")}بازگشت</button>
    ${heroHtml(t, { detail: true, full })}
    ${t.meta === "notfound" ? `<div class="panel" style="display:flex;align-items:center;gap:14px;padding:14px 18px"><div style="flex:1"><b>اطلاعات این عنوان در IMDb پیدا نشد.</b><div class="muted" style="font-size:.86em">نام انگلیسی را جستجو کنید یا لینک IMDb آن را بچسبانید.</div></div><button class="btn primary" data-act="match">${icon("search")}تطبیق با IMDb</button></div>` : ""}
    ${body}
  </div>`;
  $$("[data-season]").forEach((b) => (b.onclick = () => { S.season[id] = +b.dataset.season; renderDetail(); }));
}

function fileRow(f, isEp) {
  const pct = f.duration ? Math.min(100, (f.position / f.duration) * 100) : 0;
  const tags = [
    f.quality ? `<span class="tag">${f.quality}</span>` : "",
    f.dubbed ? `<span class="tag accent">دوبله</span>` : "",
    f.subbed ? `<span class="tag">زیرنویس چسبیده</span>` : "",
    f.has_sub ? `<span class="tag">فایل زیرنویس</span>` : "",
    `<span class="tag outline">${fmtSize(f.size)}</span>`,
    f.watched ? `<span class="tag" style="color:var(--ok)">${icon("check")}دیده شده</span>` : "",
  ].join("");
  const num = isEp ? (f.episode_end ? `${f.episode}-${f.episode_end}` : f.episode ?? "؟") : icon("film");
  const title = isEp ? `قسمت ${f.episode ?? "؟"}${f.episode_end ? ` تا ${f.episode_end}` : ""}` : f.name;
  return `<div class="item ${f.watched ? "watched" : ""}">
    <button class="num" data-playfile="${f.id}" title="پخش"><span class="nn">${num}</span><svg class="i fill pi"><use href="#i-play"/></svg></button>
    <div style="min-width:0">
      <div class="name">${esc(title)}</div>
      ${isEp ? `<div class="path" title="${esc(f.path)}">${esc(f.name)}</div>` : `<div class="path" title="${esc(f.path)}">${esc(f.path)}</div>`}
      <div class="tags">${tags}</div>
      ${pct > 0 && !f.watched ? `<div class="bar"><i style="width:${pct}%"></i></div>` : ""}
    </div>
    <div class="acts">
      <button class="btn sm icon ghost" data-extfile="${f.id}" title="پخش با برنامهٔ سیستم">${icon("external")}</button>
      <button class="btn sm icon ghost" data-watch="${f.id}" data-w="${f.watched ? 0 : 1}" title="${f.watched ? "علامت ندیده" : "علامت دیده‌شده"}">${icon(f.watched ? "x" : "check")}</button>
      <button class="btn sm icon ghost" data-reveal="${f.id}" title="نمایش در پوشه">${icon("folder")}</button>
    </div>
  </div>`;
}

function editMenu() {
  const t = detailFull;
  const m = modal(`<header><h3>ویرایش «${esc(nameOf(t))}»</h3><button class="btn icon ghost" data-close>${icon("x")}</button></header>
    <div class="body">
      <button class="btn" data-m="match">${icon("search")}تطبیق دستی با IMDb (اگر اطلاعات اشتباه است)</button>
      <button class="btn" data-m="refresh" ${t.imdb_id ? "" : "disabled"}>${icon("refresh")}دریافت دوبارهٔ اطلاعات و پوستر</button>
      <button class="btn" data-m="poster">${icon("image")}انتخاب پوستر از روی کامپیوتر</button>
      <button class="btn" data-m="imdb" ${t.imdb_id ? "" : "disabled"}>${icon("external")}باز کردن صفحهٔ IMDb</button>
      <button class="btn" data-m="hide">${icon(t.hidden ? "unlock" : "lock")}${t.hidden ? "خارج کردن از بخش مخفی" : "انتقال به بخش مخفی (با رمز)"}</button>
      <button class="btn" data-m="watched">${icon("eye")}علامت همه به‌عنوان ${t.files.every((f) => f.watched) ? "ندیده" : "دیده‌شده"}</button>
      <hr style="border:0;border-top:1px solid var(--line);width:100%;margin:2px 0">
      <div style="display:grid;grid-template-columns:1fr 110px 130px;gap:10px;align-items:end">
        <label class="field"><span>نام (برای جستجو)</span><input class="input" id="e-name" value="${esc(t.name)}"></label>
        <label class="field"><span>سال</span><input class="input ltr" id="e-year" value="${t.year || ""}" inputmode="numeric"></label>
        <label class="field"><span>نوع</span><select class="input" id="e-kind"><option value="movie" ${t.kind === "movie" ? "selected" : ""}>فیلم</option><option value="series" ${t.kind === "series" ? "selected" : ""}>سریال</option></select></label>
      </div>
      <button class="btn danger" data-m="clear" ${t.imdb_id ? "" : "disabled"}>${icon("trash")}حذف اطلاعات IMDb این عنوان</button>
    </div>
    <footer><button class="btn primary" data-m="save">ذخیره</button><button class="btn" data-close>بستن</button></footer>`);
  const act = async (what) => {
    try {
      if (what === "match") { m.close(); return matchDialog(t); }
      if (what === "refresh") { toast("در حال دریافت…"); await call("meta_apply", { titleId: t.id, imdbId: t.imdb_id }); toast("به‌روز شد", "ok"); }
      if (what === "poster") {
        const path = await tauriDialog.open({ multiple: false, filters: [{ name: "تصویر", extensions: ["jpg", "jpeg", "png", "webp"] }] });
        if (!path) return;
        await call("poster_set_file", { titleId: t.id, path });
      }
      if (what === "imdb") return call("open_imdb", { imdbId: t.imdb_id });
      if (what === "hide") {
        m.close();
        if (!(await ensureUnlocked())) return;
        await call("title_set_hidden", { id: t.id, hidden: !t.hidden });
        toast(t.hidden ? "از بخش مخفی خارج شد" : "به بخش مخفی منتقل شد", "ok");
        await loadData();
        return go(t.hidden ? "hidden" : S.from === "hidden" ? "home" : S.from || "home");
      }
      if (what === "watched") await call("title_set_watched", { id: t.id, watched: !t.files.every((f) => f.watched) });
      if (what === "clear") { if (!(await confirmBox("اطلاعات و پوستر این عنوان پاک شود؟"))) return; await call("meta_clear", { titleId: t.id }); }
      if (what === "save") {
        const name = $("#e-name", m.el).value;
        const y = parseInt(toLatin($("#e-year", m.el).value), 10);
        const kind = $("#e-kind", m.el).value;
        await call("title_rename", { id: t.id, name, year: Number.isFinite(y) ? y : null });
        if (kind !== t.kind) await call("title_set_kind", { id: t.id, kind });
        if (name !== t.name && !t.imdb_id) { m.close(); await refresh(); return matchDialog({ ...t, name }); }
      }
      m.close();
      await refresh();
    } catch { /* toast already shown */ }
  };
  $$("[data-m]", m.el).forEach((b) => (b.onclick = () => act(b.dataset.m)));
}

const toLatin = (s) => String(s).replace(/[۰-۹]/g, (d) => "۰۱۲۳۴۵۶۷۸۹".indexOf(d)).replace(/[٠-٩]/g, (d) => "٠١٢٣٤٥٦٧٨٩".indexOf(d));

function matchDialog(t) {
  const m = modal(`<header><h3>تطبیق «${esc(nameOf(t))}» با IMDb</h3><button class="btn icon ghost" data-close>${icon("x")}</button></header>
    <div class="body">
      <div style="display:flex;gap:10px">
        <input class="input ltr" id="m-q" style="flex:1" value="${esc(t.name)}${t.year ? " " + t.year : ""}" placeholder="نام انگلیسی یا لینک IMDb">
        <button class="btn primary" id="m-go">${icon("search")}جستجو</button>
      </div>
      <div class="muted" style="font-size:.84em">نام انگلیسی فیلم را بنویسید یا لینک صفحهٔ آن در IMDb را بچسبانید. سپس روی پوستر درست کلیک کنید.</div>
      <div class="cands" id="m-res"></div>
    </div>`, { wide: true });
  const search = async () => {
    const q = $("#m-q", m.el).value.trim();
    if (!q) return;
    const res = $("#m-res", m.el);
    res.innerHTML = `<div class="muted">در حال جستجو…</div>`;
    let list;
    try { list = await invoke("meta_search", { query: q }); } catch (e) { res.innerHTML = `<div style="color:var(--danger)">${esc(e)}</div>`; return; }
    if (!list.length) { res.innerHTML = `<div class="muted">نتیجه‌ای نبود. نام را کوتاه‌تر یا انگلیسی بنویسید.</div>`; return; }
    res.innerHTML = list.map((c, i) => `<button class="cand" data-i="${i}">
      <div class="poster"><div class="ph">${icon(c.kind === "series" ? "tv" : "film")}</div>${c.image ? `<img src="${esc(c.image)}" onload="this.classList.add('loaded')" onerror="this.remove()">` : ""}</div>
      <div class="t"><b title="${esc(c.name)}">${esc(c.name)}</b><small>${c.year || ""} · ${c.kind === "series" ? "سریال" : c.kind === "movie" ? "فیلم" : "سایر"}</small></div></button>`).join("");
    $$(".cand", res).forEach((b) => (b.onclick = async () => {
      const c = list[+b.dataset.i];
      res.innerHTML = `<div class="muted">در حال دریافت اطلاعات «${esc(c.name)}»…</div>`;
      try {
        await invoke("meta_apply", { titleId: t.id, imdbId: c.id });
        if ((c.kind === "series" || c.kind === "movie") && c.kind !== t.kind) await invoke("title_set_kind", { id: t.id, kind: c.kind }).catch(() => {});
        m.close();
        toast(`اطلاعات «${c.name}» ذخیره شد`, "ok");
        await refresh();
      } catch (e) {
        res.innerHTML = `<div style="color:var(--danger)">${esc(e)}</div>`;
      }
    }));
  };
  $("#m-go", m.el).onclick = search;
  $("#m-q", m.el).addEventListener("keydown", (e) => { if (e.key === "Enter") search(); });
  search();
}

// ===================== folders =====================
async function renderFolders() {
  const folders = await invoke("folders_list");
  if (S.page !== "folders") return;
  const hintSel = (f) => `<select class="input" data-hint="${f.id}" style="width:150px">
    ${[["auto", "تشخیص خودکار"], ["movie", "فقط فیلم"], ["series", "فقط سریال"]].map(([k, l]) => `<option value="${k}" ${f.hint === k ? "selected" : ""}>${l}</option>`).join("")}</select>`;
  content.innerHTML = `<div class="panel">
      <div style="display:flex;align-items:center;gap:12px;margin-bottom:18px">
        <div style="flex:1"><h3>پوشه‌های کتابخانه</h3><p class="muted" style="margin:4px 0 0;font-size:.88em">زیرپوشه‌ها هم خوانده می‌شوند. اگر پوشه‌ای فقط سریال یا فقط فیلم دارد، نوعش را مشخص کنید تا تشخیص دقیق‌تر شود.</p></div>
        <button class="btn primary" data-act="add-folder">${icon("plus")}افزودن پوشه</button>
      </div>
      ${folders.length ? folders.map((f) => `<div class="folder ${f.exists ? "" : "missing"}">
        <div class="ic">${icon("folder")}</div>
        <div style="min-width:0"><b title="${esc(f.path)}">${esc(f.path)}</b>
          <small>${f.exists ? `${f.files} فایل · ${fmtSize(f.size)}${f.last_scan ? ` · آخرین اسکن ${esc(f.last_scan)}` : ""}` : "پیدا نشد (دیسک وصل نیست؟)"}</small></div>
        ${hintSel(f)}
        <div style="display:flex;gap:4px"><button class="btn icon ghost" data-del-folder="${f.id}" title="حذف از کتابخانه">${icon("trash")}</button></div>
      </div>`).join("") : `<div class="muted" style="padding:20px 0;text-align:center">هنوز پوشه‌ای اضافه نشده است.</div>`}
    </div>
    <div class="panel">
      <h3>اطلاعات IMDb</h3>
      <p class="muted">امتیاز، ژانر، خلاصهٔ داستان و بازیگران از IMDb گرفته می‌شود. اگر کلید TMDB را در تنظیمات وارد کنید، پوستر، تصویر پس‌زمینه و خلاصهٔ فارسی از TMDB گرفته می‌شود و نام‌های فارسی هم پیدا می‌شوند.</p>
      <div style="display:flex;gap:10px;flex-wrap:wrap">
        <button class="btn primary" data-act="meta-missing">${icon("download")}دریافت برای عنوان‌های جدید${S.stats.pending ? ` (${S.stats.pending})` : ""}</button>
        <button class="btn" data-act="meta-retry">${icon("refresh")}تلاش دوباره برای پیدانشده‌ها${S.stats.notfound ? ` (${S.stats.notfound})` : ""}</button>
        <button class="btn" data-act="meta-all">${icon("refresh")}به‌روزرسانی همه (امتیازها)</button>
        <button class="btn" data-act="meta-tmdb">${icon("image")}پوستر و پس‌زمینه از TMDB${S.stats.no_tmdb ? ` (${S.stats.no_tmdb})` : ""}</button>
      </div>
    </div>`;
  $$("[data-hint]").forEach((s) => (s.onchange = async () => {
    toast("در حال اسکن دوباره…");
    await call("folder_set_hint", { id: +s.dataset.hint, hint: s.value });
    await refresh();
    maybeFetchMeta();
  }));
  $$("[data-del-folder]").forEach((b) => (b.onclick = async () => {
    if (!(await confirmBox("این پوشه از کتابخانه حذف شود؟ (فایل‌ها پاک نمی‌شوند)", "حذف"))) return;
    await call("folder_remove", { id: +b.dataset.delFolder });
    await refresh();
  }));
}

async function addFolder() {
  const path = await tauriDialog.open({ directory: true, multiple: false, title: "پوشهٔ فیلم‌ها را انتخاب کنید" });
  if (!path) return;
  const m = modal(`<header><h3>این پوشه چه دارد؟</h3></header>
    <div class="body"><div class="ltr muted" style="text-align:right">${esc(path)}</div>
      <div class="seg" id="h-seg" style="align-self:flex-start"><button class="on" data-h="auto">هر دو (خودکار)</button><button data-h="movie">فقط فیلم</button><button data-h="series">فقط سریال</button></div></div>
    <footer><button class="btn primary" id="h-ok">افزودن و اسکن</button><button class="btn" data-close>انصراف</button></footer>`);
  let hint = "auto";
  $$("[data-h]", m.el).forEach((b) => (b.onclick = () => { hint = b.dataset.h; $$("[data-h]", m.el).forEach((x) => x.classList.toggle("on", x === b)); }));
  $("#h-ok", m.el).onclick = async () => {
    $("#h-ok", m.el).disabled = true;
    $("#h-ok", m.el).textContent = "در حال اسکن…";
    try {
      const r = await invoke("folder_add", { path, hint });
      m.close();
      toast(`${r.files} فایل پیدا شد، ${r.titles} عنوان جدید`, "ok");
      await refresh();
      maybeFetchMeta();
    } catch (e) {
      toast(String(e), "err");
      m.close();
    }
  };
}

// ===================== IMDb fetch =====================
async function maybeFetchMeta() {
  const s = await invoke("settings_get");
  if (s.auto_meta === "0") return;
  if ((await invoke("stats")).pending > 0) startMeta("pending");
}

async function startMeta(mode) {
  const started = await call("meta_fetch", { mode });
  if (!started) toast("دریافت اطلاعات در حال انجام است");
}

listen("meta-progress", (e) => {
  const p = e.payload;
  S.metaRunning = true;
  $("#meta-card").classList.remove("hidden");
  $("#meta-bar").style.width = `${p.total ? (p.done / p.total) * 100 : 0}%`;
  $("#meta-text").textContent = `${p.done + 1}/${p.total} · ${p.name}`;
  // Show new posters as they arrive, without disturbing the page too often.
  if (p.done && p.done % 6 === 0) softRefresh();
});
listen("meta-done", async (e) => {
  const p = e.payload;
  S.metaRunning = false;
  $("#meta-card").classList.add("hidden");
  if (p.error) toast(p.error, "err");
  else if (p.total) toast(`اطلاعات ${p.found} عنوان از ${p.total} دریافت شد`, "ok");
  await refresh();
});

async function softRefresh() {
  await loadData();
  if (["movies", "series", "favorites", "search"].includes(S.page)) renderGrid();
  else if (S.page === "home" && content.scrollTop < 50) renderHome();
}

async function refresh() {
  await loadData();
  render();
}

// ===================== settings =====================
const ACCENTS = [["crimson", 352, 78], ["amber", 38, 92], ["teal", 172, 66], ["blue", 218, 82], ["violet", 262, 72], ["rose", 330, 76], ["lime", 86, 70]];

async function renderSettings() {
  const s = await invoke("settings_get");
  if (S.page !== "settings") return;
  const p = S.prefs;
  const seg = (key, opts) => `<div class="seg">${opts.map(([v, l]) => `<button class="${String(p[key]) === String(v) ? "on" : ""}" data-pref="${key}" data-v="${v}">${l}</button>`).join("")}</div>`;
  const tog = (key) => `<label class="toggle"><input type="checkbox" data-tog="${key}" ${p[key] ? "checked" : ""}><i></i></label>`;
  const row = (title, sub, ctl) => `<div class="set-row"><div class="lbl"><b>${title}</b>${sub ? `<small>${sub}</small>` : ""}</div>${ctl}</div>`;
  content.innerHTML = `<div style="max-width:860px">
    <div class="panel"><h3>ظاهر</h3><p class="muted">همهٔ رنگ‌های برنامه از رنگ اصلی ساخته می‌شوند.</p>
      ${row("پوسته", "", seg("theme", [["dark", "تیره"], ["light", "روشن"], ["auto", "مثل ویندوز"]]))}
      ${row("رنگ اصلی", "", `<div class="swatches">${ACCENTS.map(([k, h, sat]) => `<button class="swatch ${p.accent === k && p.hue == null ? "on" : ""}" data-accent="${k}" style="background:hsl(${h} ${sat}% 55%)" title="${k}"></button>`).join("")}</div>`)}
      ${row("رنگ دلخواه", "با لغزنده هر رنگی را انتخاب کنید", `<input type="range" class="hue-range" id="hue" min="0" max="360" value="${p.hue ?? ACCENTS.find((a) => a[0] === p.accent)?.[1] ?? 352}"><button class="btn sm ghost" id="hue-reset" ${p.hue == null ? "disabled" : ""}>پیش‌فرض</button>`)}
      ${row("اندازهٔ متن", "", seg("size", [["sm", "کوچک"], ["md", "متوسط"], ["lg", "بزرگ"]]))}
      ${row("اندازهٔ پوسترها", "", seg("cards", [["sm", "کوچک"], ["md", "متوسط"], ["lg", "بزرگ"]]))}
      ${row("گوشه‌ها", "", seg("radius", [["sq", "تیز"], ["md", "متوسط"], ["round", "گرد"]]))}
      ${row("پس‌زمینهٔ محو پوستر", "پوستر فیلم به‌صورت محو پشت صفحه", tog("blur"))}
      ${row("انیمیشن‌ها", "", tog("motion"))}
      ${row("نمایش امتیاز روی پوستر", "", tog("showRating"))}
      ${row("نمایش کیفیت و دوبله روی پوستر", "", tog("showBadges"))}
    </div>
    <div class="panel"><h3>پخش</h3><p class="muted">پخش‌کنندهٔ داخلی بیشتر فایل‌های MP4 و MKV با تصویر H.264 را پخش می‌کند. برای فایل‌هایی با صدای AC3/DTS، چند صدا (دوبله و اصلی) یا HEVC بهتر است با برنامهٔ سیستم (مثل VLC یا PotPlayer) پخش شوند.</p>
      ${row("پخش‌کنندهٔ پیش‌فرض", "", seg("player", [["internal", "داخلی فیلمام"], ["system", "برنامهٔ پیش‌فرض ویندوز"]]))}
      ${row("پخش خودکار قسمت بعد", "در سریال‌ها", tog("autoNext"))}
      ${row("پرش عقب و جلو", "دکمه‌های پلیر و کلیدهای ← →", seg("skip", [[5, "۵ ثانیه"], [10, "۱۰ ثانیه"], [15, "۱۵ ثانیه"], [30, "۳۰ ثانیه"], [60, "۱ دقیقه"]]))}
    </div>
    <div class="panel"><h3>اینترنت و IMDb</h3><p class="muted">اگر IMDb باز نمی‌شود، آدرس پروکسی (مثلاً برنامهٔ VPN روی <span class="ltr">127.0.0.1:10809</span>) را وارد کنید. خالی بماند از تنظیم پروکسی ویندوز استفاده می‌شود.</p>
      ${row("پروکسی", "", `<input class="input ltr" id="proxy" style="width:240px" placeholder="127.0.0.1:10809" value="${esc(s.proxy || "")}"><button class="btn" id="proxy-test">آزمایش</button><button class="btn primary" id="proxy-save">ذخیره</button>`)}
      ${row("کلید TMDB", "برای پوستر، پس‌زمینه و خلاصهٔ فارسی. رایگان از themoviedb.org ← Settings ← API", `<input class="input ltr" id="tmdb" style="width:240px" placeholder="API Key یا Read Access Token" value="${esc(s.tmdb_key || "")}"><button class="btn" id="tmdb-test">آزمایش</button><button class="btn primary" id="tmdb-save">ذخیره</button>`)}
      ${row("دریافت خودکار اطلاعات", "بعد از اسکن، برای عنوان‌های جدید", `<label class="toggle"><input type="checkbox" id="auto-meta" ${s.auto_meta === "0" ? "" : "checked"}><i></i></label>`)}
    </div>
    <div class="panel"><h3>بخش مخفی</h3><p class="muted">عنوان‌های مخفی فقط با رمز دیده می‌شوند.</p>
      ${row("قفل خودکار", "با بیرون رفتن از بخش مخفی دوباره قفل شود", tog("autoLock"))}
      ${row("رمز", S.lock.has_password ? "رمز گذاشته شده است" : "هنوز رمزی گذاشته نشده", S.lock.has_password ? `<button class="btn" id="cp">تغییر رمز</button>` : `<button class="btn" data-go="hidden">گذاشتن رمز</button>`)}
    </div>
    <div class="panel"><h3>دربارهٔ فیلمام</h3><p class="muted" style="margin:0">نسخهٔ ۰٫۲ · کلیدهای میانبر پخش‌کننده: فاصله (پخش/مکث)، ← → (پرش)، ↑ ↓ (صدا)، X (سرعت ۲ برابر)، [ ] (کم و زیاد کردن سرعت)، C (زیرنویس)، G و H (جلو و عقب بردن زیرنویس)، F (تمام‌صفحه)، N (قسمت بعد)، Esc (بستن).</p></div>
  </div>`;
  $$("[data-pref]").forEach((b) => (b.onclick = () => setPref(b.dataset.pref, b.dataset.v)));
  $$("[data-tog]").forEach((c) => (c.onchange = () => setPref(c.dataset.tog, c.checked)));
  $$("[data-accent]").forEach((b) => (b.onclick = () => { S.prefs.hue = null; setPref("accent", b.dataset.accent); }));
  $("#hue").oninput = (e) => { S.prefs.hue = +e.target.value; savePrefs(S.prefs); applyPrefs(S.prefs); $$(".swatch").forEach((x) => x.classList.remove("on")); $("#hue-reset").disabled = false; };
  $("#hue-reset").onclick = () => { S.prefs.hue = null; setPref("accent", S.prefs.accent); };
  $("#proxy-test").onclick = async () => {
    toast("در حال آزمایش…");
    try { const n = await invoke("proxy_test", { proxy: $("#proxy").value }); toast(n ? "اتصال به IMDb برقرار است" : "IMDb پاسخ داد اما نتیجه‌ای نبود", "ok"); } catch (e) { toast(String(e), "err"); }
  };
  $("#proxy-save").onclick = async () => { await call("settings_set", { key: "proxy", value: $("#proxy").value }); toast("ذخیره شد", "ok"); };
  $("#tmdb-test").onclick = async () => {
    toast("در حال آزمایش…");
    try { const ok = await invoke("tmdb_test", { key: $("#tmdb").value }); toast(ok ? "کلید TMDB کار می‌کند" : "TMDB پاسخ داد اما نتیجه‌ای نبود", ok ? "ok" : ""); } catch (e) { toast(String(e), "err"); }
  };
  $("#tmdb-save").onclick = async () => {
    await call("settings_set", { key: "tmdb_key", value: $("#tmdb").value });
    toast("ذخیره شد. برای گرفتن پوسترهای TMDB به صفحهٔ پوشه‌ها بروید.", "ok");
  };
  $("#cp") && ($("#cp").onclick = changePassword);
  $("#auto-meta").onchange = (e) => call("settings_set", { key: "auto_meta", value: e.target.checked ? "1" : "0" });
}

function setPref(key, value) {
  if (typeof DEFAULT_PREFS[key] === "number" && typeof value === "string") value = Number(value);
  S.prefs[key] = value;
  savePrefs(S.prefs);
  applyPrefs(S.prefs);
  renderSettings();
}
darkQuery.addEventListener("change", () => applyPrefs(S.prefs));

// ===================== player =====================
let player = null;

async function playTitle(id, external = false) {
  const full = await call("title_get", { id });
  const f = resumeTarget(full);
  if (!f) return toast("فایلی برای پخش نیست", "err");
  playFile(f.id, external);
}

async function playFile(fileId, external = false) {
  if (external || S.prefs.player === "system") {
    await call("file_play_external", { id: fileId });
    setTimeout(refreshQuiet, 800);
    return;
  }
  let info;
  try { info = await call("file_play_info", { id: fileId }); } catch { return; }
  openPlayer(info);
}

async function refreshQuiet() {
  await loadData();
  if (S.page === "detail") renderDetail();
  else if (S.page === "home") renderHome();
}

const SUB_COLORS = ["#ffffff", "#ffe066", "#7df9ff", "#a6ff8f", "#ffb3d9"];
const SUB_FONTS = { peyda: "Peyda, Tahoma, sans-serif", tahoma: "Tahoma, sans-serif", arial: "Arial, sans-serif" };

/** Subtitle look from the preferences, as a ::cue rule. */
function applySubStyle() {
  let st = $("#cue-style");
  if (!st) {
    st = document.createElement("style");
    st.id = "cue-style";
    document.head.append(st);
  }
  const p = S.prefs;
  const rem = (1.7 * p.subSize) / 100;
  st.textContent = `.player video::cue { font-size: ${rem}rem; color: ${p.subColor}; font-family: ${SUB_FONTS[p.subFont] || SUB_FONTS.peyda};
    background: rgb(0 0 0 / ${p.subBg / 100}); text-shadow: 0 0 4px #000, 0 0 2px #000; }`;
}

function openPlayer(info) {
  closePlayer(true);
  applySubStyle();
  const el = document.createElement("div");
  el.className = "player";
  el.tabIndex = -1;
  const skip = S.prefs.skip;
  el.innerHTML = `
    <div class="ptop">
      <button class="btn glass icon" data-p="close" title="بستن (Esc)">${icon("x")}</button>
      <div class="t"><b>${esc(info.title)}</b><small>${esc(info.subtitle || info.path.split(/[\\/]/).pop())}</small></div>
      <button class="btn glass speed" data-p="speed" title="سرعت دو برابر (X)">۲x</button>
      <button class="btn glass" data-p="subs" title="زیرنویس (C)">${icon("cc")}زیرنویس</button>
      ${info.prev ? `<button class="btn glass" data-p="prev">قسمت قبل</button>` : ""}
      ${info.next ? `<button class="btn glass" data-p="next">قسمت بعد ${icon("skip")}</button>` : ""}
      <button class="btn glass" data-p="ext" title="پخش با برنامهٔ سیستم">${icon("external")}برنامهٔ سیستم</button>
      <button class="btn glass icon" data-p="fs" title="تمام‌صفحه (F)">${icon("tv")}</button>
    </div>
    <div class="pside" dir="ltr">
      <button class="btn glass pbtn" data-p="back" title="${skip} ثانیه عقب (←)">${icon("back")}<span class="n">${skip}</span></button>
      <button class="btn glass big" data-p="toggle" title="پخش/مکث (فاصله)"><svg class="i fill" data-pp><use href="#i-play"/></svg></button>
      <button class="btn glass pbtn" data-p="fwd" title="${skip} ثانیه جلو (→)">${icon("fwd")}<span class="n">${skip}</span></button>
    </div>
    <video controls autoplay preload="auto"></video>`;
  document.body.append(el);
  const v = $("video", el);
  const urls = [];
  const subs = []; // { label, track }
  let delay = 0;
  const orig = new WeakMap(); // cue → [start, end]

  const addTrack = (s) => {
    const url = URL.createObjectURL(new Blob([s.vtt], { type: "text/vtt" }));
    urls.push(url);
    const tr = document.createElement("track");
    tr.kind = "subtitles";
    tr.label = s.label;
    tr.srclang = s.lang;
    tr.src = url;
    v.append(tr);
    const entry = { label: s.label, el: tr };
    subs.push(entry);
    tr.addEventListener("load", () => fixCues(tr.track));
    return subs.length - 1;
  };
  // Moves cues by the delay and puts them at the chosen height.
  const fixCues = (track) => {
    if (!track?.cues) return;
    for (const c of track.cues) {
      if (!orig.has(c)) orig.set(c, [c.startTime, c.endTime]);
      const [a, b] = orig.get(c);
      c.startTime = Math.max(0, a + delay);
      c.endTime = Math.max(0, b + delay);
      c.snapToLines = false;
      c.line = S.prefs.subPos;
      c.align = "center";
    }
  };
  let current = -1;
  const setSubs = (idx) => {
    current = idx;
    subs.forEach((s, i) => (s.el.track.mode = i === idx ? "showing" : "disabled"));
    if (idx >= 0) {
      // Cues exist only once the track is not disabled.
      setTimeout(() => fixCues(subs[idx]?.el.track), 50);
    }
    const sel = $("[data-sub-sel]", el);
    if (sel) sel.value = idx;
  };
  info.subs.forEach(addTrack);

  v.src = convertFileSrc(info.path);
  let resumed = false;
  v.addEventListener("loadedmetadata", () => {
    if (!resumed && info.position > 30 && info.position < v.duration - 30) {
      v.currentTime = info.position;
      osd(`ادامه از ${fmtTime(info.position)}`);
    }
    resumed = true;
    setSubs(subs.length ? 0 : -1);
  });
  v.addEventListener("error", () => {
    const box = document.createElement("div");
    box.className = "perr";
    box.innerHTML = `<div class="empty" style="padding:0"><div class="big">${icon("film")}</div></div>
      <h2 style="margin:0">پخش‌کنندهٔ داخلی نمی‌تواند این فایل را پخش کند</h2>
      <p>قالب تصویر یا صدای این فایل (مثلاً HEVC، AC3 یا DTS) در پخش‌کنندهٔ داخلی پشتیبانی نمی‌شود. آن را با برنامهٔ سیستم پخش کنید.</p>
      <div style="display:flex;gap:10px"><button class="btn primary lg" data-p="ext">${icon("external")}پخش با برنامهٔ سیستم</button><button class="btn glass lg" data-p="close">بستن</button></div>`;
    el.append(box);
    bind(box);
  });
  const ppIcon = () => $("[data-pp] use", el)?.setAttribute("href", v.paused ? "#i-play" : "#i-pause");
  v.addEventListener("play", ppIcon);
  v.addEventListener("pause", ppIcon);

  let lastSave = 0;
  const save = (force) => {
    if (!v.duration || !isFinite(v.duration)) return;
    const now = Date.now();
    if (!force && now - lastSave < 5000) return;
    lastSave = now;
    invoke("file_progress", { id: info.id, position: v.currentTime, duration: v.duration }).catch(() => {});
  };
  v.addEventListener("timeupdate", () => save(false));
  v.addEventListener("pause", () => save(true));
  v.addEventListener("ended", () => {
    save(true);
    if (info.next && S.prefs.autoNext) nextUp();
  });
  const nextUp = () => {
    let n = 8;
    const box = document.createElement("div");
    box.className = "next-up";
    box.innerHTML = `<div>قسمت بعد تا <b data-n>${n}</b> ثانیهٔ دیگر</div><button class="btn primary sm" data-p="next">پخش الان</button><button class="btn glass sm" data-x>لغو</button>`;
    el.append(box);
    bind(box);
    const timer = setInterval(() => { n--; const b = $("[data-n]", box); if (b) b.textContent = n; if (n <= 0) { clearInterval(timer); playFile(info.next); } }, 1000);
    $("[data-x]", box).onclick = () => { clearInterval(timer); box.remove(); };
    player.timers.push(timer);
  };
  const osd = (text) => {
    $(".osd", el)?.remove();
    const o = document.createElement("div");
    o.className = "osd";
    o.textContent = text;
    el.append(o);
    setTimeout(() => o.remove(), 1100);
  };
  const seek = (sec) => {
    v.currentTime = Math.max(0, Math.min((v.duration || 0) - 1, v.currentTime + sec));
    osd(`${sec > 0 ? "+" : "−"}${Math.abs(sec)} ثانیه`);
  };
  const setSpeed = (r) => {
    v.playbackRate = Math.round(Math.max(0.25, Math.min(4, r)) * 100) / 100;
    $("[data-p=speed]", el).classList.toggle("on", v.playbackRate !== 1);
    $("[data-p=speed]", el).textContent = v.playbackRate === 1 ? "۲x" : `${v.playbackRate}x`;
    osd(`سرعت ${v.playbackRate}x`);
  };
  const setDelay = (d) => {
    delay = Math.round(d * 10) / 10;
    subs.forEach((s) => fixCues(s.el.track));
    const b = $("[data-delay]", el);
    if (b) b.textContent = `${delay > 0 ? "+" : ""}${delay.toFixed(1)}s`;
    osd(`تأخیر زیرنویس ${delay > 0 ? "+" : ""}${delay.toFixed(1)} ثانیه`);
  };

  // ---------- subtitle panel ----------
  const subPanel = () => {
    const old = $(".psub", el);
    if (old) return old.remove();
    const p = S.prefs;
    const box = document.createElement("div");
    box.className = "psub";
    box.innerHTML = `
      <label><span>زیرنویس</span><select class="input" data-sub-sel><option value="-1">بدون زیرنویس</option>${subs.map((s, i) => `<option value="${i}" ${i === current ? "selected" : ""}>${esc(s.label)}</option>`).join("")}</select></label>
      <button class="btn glass" data-sub-file>${icon("folder")}انتخاب فایل زیرنویس…</button>
      <label><span>اندازه</span><input type="range" min="50" max="220" step="5" value="${p.subSize}" data-sp="subSize"></label>
      <label><span>ارتفاع</span><input type="range" min="5" max="95" value="${100 - p.subPos}" data-sp="subPos"></label>
      <label><span>پس‌زمینه</span><input type="range" min="0" max="100" step="5" value="${p.subBg}" data-sp="subBg"></label>
      <label><span>رنگ</span><div class="swatches">${SUB_COLORS.map((c) => `<button class="swatch ${p.subColor === c ? "on" : ""}" data-sc="${c}" style="background:${c}"></button>`).join("")}</div></label>
      <label><span>فونت</span><select class="input" data-sf>${Object.keys(SUB_FONTS).map((f) => `<option value="${f}" ${p.subFont === f ? "selected" : ""}>${{ peyda: "پیدا", tahoma: "Tahoma", arial: "Arial" }[f]}</option>`).join("")}</select></label>
      <label><span>هم‌زمانی</span><div class="delay" dir="ltr">
        <button class="btn glass sm" data-dl="-0.5">−0.5</button><button class="btn glass sm" data-dl="-0.1">−0.1</button>
        <b data-delay>${delay > 0 ? "+" : ""}${delay.toFixed(1)}s</b>
        <button class="btn glass sm" data-dl="0.1">+0.1</button><button class="btn glass sm" data-dl="0.5">+0.5</button>
        </div></label>
      <button class="btn glass sm" data-dl="0" style="align-self:flex-start">صفر کردن هم‌زمانی</button>`;
    el.append(box);
    $("[data-sub-sel]", box).onchange = (e) => setSubs(+e.target.value);
    $("[data-sub-file]", box).onclick = async () => {
      const path = await tauriDialog.open({ multiple: false, filters: [{ name: "زیرنویس", extensions: ["srt", "vtt", "ass", "ssa"] }] });
      if (!path) return;
      try {
        const s = await invoke("subtitle_load", { fileId: info.id, path });
        const i = addTrack(s);
        setSubs(i);
        box.remove();
        subPanel();
        osd("زیرنویس اضافه شد");
      } catch (e) { toast(String(e), "err"); }
    };
    $$("[data-sp]", box).forEach((r) => (r.oninput = () => {
      // The height slider counts from the bottom; cues count from the top.
      S.prefs[r.dataset.sp] = r.dataset.sp === "subPos" ? 100 - r.value : +r.value;
      savePrefs(S.prefs);
      applySubStyle();
      if (r.dataset.sp === "subPos") subs.forEach((s) => fixCues(s.el.track));
    }));
    $$("[data-sc]", box).forEach((b) => (b.onclick = () => {
      S.prefs.subColor = b.dataset.sc; savePrefs(S.prefs); applySubStyle();
      $$("[data-sc]", box).forEach((x) => x.classList.toggle("on", x === b));
    }));
    $("[data-sf]", box).onchange = (e) => { S.prefs.subFont = e.target.value; savePrefs(S.prefs); applySubStyle(); };
    $$("[data-dl]", box).forEach((b) => (b.onclick = () => setDelay(+b.dataset.dl === 0 ? 0 : delay + +b.dataset.dl)));
  };

  let idleTimer;
  const wake = () => { el.classList.remove("idle"); clearTimeout(idleTimer); idleTimer = setTimeout(() => { if (!v.paused && !$(".psub", el)) el.classList.add("idle"); }, 2600); };
  el.addEventListener("mousemove", wake);
  wake();
  const toggleFs = async () => { const fs = await appWindow.isFullscreen(); await appWindow.setFullscreen(!fs); };
  const bind = (root) => {
    $$("[data-p]", root).forEach((b) => {
      const what = b.dataset.p;
      b.onclick = () => {
        if (what === "close") closePlayer();
        if (what === "next") playFile(info.next);
        if (what === "prev") playFile(info.prev);
        if (what === "fs") toggleFs();
        if (what === "back") seek(-S.prefs.skip);
        if (what === "fwd") seek(S.prefs.skip);
        if (what === "toggle") v.paused ? v.play() : v.pause();
        if (what === "speed") setSpeed(v.playbackRate === 1 ? 2 : 1);
        if (what === "subs") subPanel();
        if (what === "ext") { save(true); v.pause(); closePlayer(); playFile(info.id, true); }
      };
    });
  };
  bind($(".ptop", el));
  bind($(".pside", el));
  const onKey = (e) => {
    if (e.target.tagName === "SELECT" || e.target.tagName === "INPUT" && e.target.type !== "range") return;
    if ($(".modal-wrap")) return;
    const k = e.key.toLowerCase();
    const code = e.code;
    if (k === "escape") {
      e.preventDefault();
      if ($(".psub", el)) return $(".psub", el).remove();
      appWindow.isFullscreen().then((fs) => (fs ? appWindow.setFullscreen(false) : closePlayer()));
    }
    else if (k === " " || code === "KeyK") { e.preventDefault(); v.paused ? v.play() : v.pause(); osd(v.paused ? "مکث" : "پخش"); }
    else if (k === "arrowright") { e.preventDefault(); seek(S.prefs.skip); }
    else if (k === "arrowleft") { e.preventDefault(); seek(-S.prefs.skip); }
    else if (k === "arrowup") { e.preventDefault(); v.volume = Math.min(1, v.volume + 0.1); osd(`صدا ${Math.round(v.volume * 100)}٪`); }
    else if (k === "arrowdown") { e.preventDefault(); v.volume = Math.max(0, v.volume - 0.1); osd(`صدا ${Math.round(v.volume * 100)}٪`); }
    else if (code === "KeyF") { e.preventDefault(); toggleFs(); }
    else if (code === "KeyN" && info.next) playFile(info.next);
    else if (code === "KeyM") { v.muted = !v.muted; osd(v.muted ? "بی‌صدا" : "صدا"); }
    else if (code === "KeyX") setSpeed(v.playbackRate === 1 ? 2 : 1);
    else if (code === "BracketRight") setSpeed(v.playbackRate + 0.25);
    else if (code === "BracketLeft") setSpeed(v.playbackRate - 0.25);
    else if (code === "KeyC") subPanel();
    else if (code === "KeyG") setDelay(delay - 0.1);
    else if (code === "KeyH") setDelay(delay + 0.1);
    wake();
  };
  document.addEventListener("keydown", onKey, true);
  v.addEventListener("dblclick", toggleFs);
  player = { el, v, urls, onKey, save, timers: [] };
  el.focus();
}

function closePlayer(silent = false) {
  if (!player) return;
  player.save(true);
  player.v.pause();
  player.v.removeAttribute("src");
  player.v.load();
  player.urls.forEach((u) => URL.revokeObjectURL(u));
  player.timers.forEach(clearInterval);
  document.removeEventListener("keydown", player.onKey, true);
  player.el.remove();
  player = null;
  appWindow.isFullscreen().then((fs) => fs && appWindow.setFullscreen(false));
  if (!silent) setTimeout(refreshQuiet, 300);
}

// ===================== hidden section =====================
function hiddenBar() {
  return `<div class="toolbar" style="margin-bottom:8px"><span class="tag accent">${icon("unlock")}باز است</span><span class="muted" style="font-size:.86em">این عنوان‌ها در خانه، جستجو و فهرست‌ها نشان داده نمی‌شوند.</span><div class="grow"></div><button class="btn" data-act="lock">${icon("lock")}قفل کردن</button></div>`;
}

/** Asks for the password (or to set one) and opens the hidden section. Resolves true when open. */
function ensureUnlocked() {
  if (S.lock.unlocked) return Promise.resolve(true);
  return new Promise((resolve) => {
    const first = !S.lock.has_password;
    const m = modal(`<header><h3>${first ? "گذاشتن رمز برای بخش مخفی" : "رمز بخش مخفی"}</h3><button class="btn icon ghost" data-close>${icon("x")}</button></header>
      <form class="body" id="lk">
        ${first ? `<div class="muted" style="font-size:.88em;line-height:1.8">این رمز برای دیدن عنوان‌های مخفی لازم است. آن را فراموش نکنید.</div>` : ""}
        <input class="input" type="password" id="lk1" placeholder="رمز" autocomplete="off">
        ${first ? `<input class="input" type="password" id="lk2" placeholder="تکرار رمز" autocomplete="off">` : ""}
        <div id="lk-err" style="color:var(--danger);font-size:.88em"></div>
      </form>
      <footer><button class="btn primary" id="lk-ok">${first ? "ذخیرهٔ رمز" : "باز کردن"}</button><button class="btn" data-close>انصراف</button></footer>`);
    let done = false;
    const finish = (v) => { if (!done) { done = true; resolve(v); } };
    $$("[data-close]", m.el).forEach((b) => b.addEventListener("click", () => finish(false)));
    const submit = async (e) => {
      e?.preventDefault();
      const p1 = $("#lk1", m.el).value;
      try {
        if (first) {
          if (p1 !== $("#lk2", m.el).value) throw "دو رمز یکی نیستند";
          await invoke("lock_set_password", { old: null, new: p1 });
        } else {
          await invoke("lock_unlock", { password: p1 });
        }
        S.lock = { has_password: true, unlocked: true };
        S.hiddenTitles = await invoke("titles_list", { hidden: true });
        m.close();
        finish(true);
      } catch (err) {
        $("#lk-err", m.el).textContent = String(err);
        $("#lk1", m.el).select();
      }
    };
    $("#lk", m.el).onsubmit = submit;
    $("#lk-ok", m.el).onclick = submit;
    $("#lk1", m.el).addEventListener("keydown", (e) => { if (e.key === "Enter") submit(e); });
  });
}

function renderHidden() {
  if (S.lock.unlocked) return renderGrid();
  setBackdrop(null);
  content.innerHTML = `<div class="lockbox">
    <div class="big">${icon("lock")}</div>
    <h2>بخش مخفی</h2>
    <p>${S.lock.has_password ? "برای دیدن عنوان‌های این بخش رمز را وارد کنید." : "فیلم‌ها و سریال‌هایی را که نمی‌خواهید همه ببینند اینجا بگذارید. اول یک رمز انتخاب کنید."}</p>
    <button class="btn primary lg" id="open-hidden">${icon("unlock")}${S.lock.has_password ? "وارد کردن رمز" : "گذاشتن رمز"}</button>
  </div>`;
  $("#open-hidden").onclick = async () => { if (await ensureUnlocked()) { renderSidebar(); renderGrid(); } };
}

function changePassword() {
  const m = modal(`<header><h3>تغییر رمز بخش مخفی</h3></header>
    <div class="body">
      <input class="input" type="password" id="cp0" placeholder="رمز فعلی">
      <input class="input" type="password" id="cp1" placeholder="رمز جدید">
      <input class="input" type="password" id="cp2" placeholder="تکرار رمز جدید">
    </div>
    <footer><button class="btn primary" id="cp-ok">تغییر رمز</button><button class="btn" data-close>انصراف</button></footer>`);
  $("#cp-ok", m.el).onclick = async () => {
    if ($("#cp1", m.el).value !== $("#cp2", m.el).value) return toast("دو رمز جدید یکی نیستند", "err");
    try {
      await call("lock_set_password", { old: $("#cp0", m.el).value, new: $("#cp1", m.el).value });
      m.close();
      toast("رمز تغییر کرد", "ok");
    } catch { /* shown */ }
  };
}

// ===================== events =====================
document.addEventListener("click", async (e) => {
  const t = e.target.closest("[data-play],[data-resume],[data-open],[data-go],[data-act],[data-playfile],[data-extfile],[data-watch],[data-reveal],.nav-btn");
  if (!t) return;
  if (t.closest(".player, .modal-wrap") && !t.matches("[data-act]")) return;
  const d = t.dataset;
  if (t.classList.contains("nav-btn")) return go(d.page);
  if (d.play) { e.stopPropagation(); return playTitle(+d.play); }
  if (d.resume) { e.stopPropagation(); return playFile(+d.resume); }
  if (d.playfile) return playFile(+d.playfile);
  if (d.extfile) return playFile(+d.extfile, true);
  if (d.reveal) return call("file_reveal", { id: +d.reveal });
  if (d.watch) { await call("file_set_watched", { id: +d.watch, watched: d.w === "1" }); return refreshQuiet(); }
  if (d.open) return go("detail", { id: +d.open });
  if (d.go) return go(d.go);
  switch (d.act) {
    case "add-folder": return addFolder();
    case "shuffle": S.heroId = null; return renderHome();
    case "back": return go(S.from || "home");
    case "play-main": { const f = resumeTarget(detailFull); return f && playFile(f.id); }
    case "play-ext": { const f = resumeTarget(detailFull); return f && playFile(f.id, true); }
    case "fav": await call("title_set_favorite", { id: detailFull.id, favorite: !detailFull.favorite }); await loadData(); return renderDetail();
    case "more": return editMenu();
    case "match": return matchDialog(detailFull);
    case "meta-missing": return startMeta("pending");
    case "meta-all": return startMeta("all");
    case "meta-tmdb": return startMeta("tmdb");
    case "lock": await invoke("lock_lock"); await loadData(); return render();
    case "meta-retry": {
      // Put «not found» titles back in the queue, then fetch.
      const ids = S.titles.filter((x) => x.meta === "notfound").map((x) => x);
      for (const x of ids) await invoke("title_rename", { id: x.id, name: x.name, year: x.year ?? null }).catch(() => {});
      return startMeta("pending");
    }
  }
});

document.addEventListener("keydown", (e) => {
  if (e.target.closest?.(".card") && e.key === "Enter") e.target.closest(".card").click();
});

$("#meta-stop").onclick = () => invoke("meta_cancel");

let searchTimer;
$("#q").addEventListener("input", (e) => {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(() => {
    S.q = e.target.value;
    if (!["movies", "series", "favorites", "search"].includes(S.page)) {
      if (!S.q.trim()) return;
      S.from = "search";
      S.page = "search";
      $("#page-title").textContent = TITLES.search;
      renderSidebar();
    } else if (S.page === "search" && !S.q.trim()) {
      return go("home");
    }
    setBackdrop(null);
    renderGrid();
  }, 160);
});
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k" && !player) { e.preventDefault(); $("#q").focus(); $("#q").select(); }
});

$("#btn-rescan").onclick = async () => {
  const b = $("#btn-rescan");
  b.disabled = true;
  try {
    const r = await call("scan_all");
    toast(`اسکن تمام شد: ${r.added} فایل جدید${r.removed ? `، ${r.removed} فایل حذف‌شده` : ""}`, "ok");
    await refresh();
    maybeFetchMeta();
  } finally {
    b.disabled = false;
  }
};

// ===================== start =====================
(async () => {
  await loadData();
  go("home");
  // Pick up new files quietly on start.
  invoke("scan_all")
    .then(async (r) => {
      if (r.added || r.removed) await refresh();
      maybeFetchMeta();
    })
    .catch(() => {});
})();
