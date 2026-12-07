"use strict";
// Loaded in <head> so the saved look applies before the first paint.

const DEFAULT_PREFS = {
  lang: "fa",         // fa | en
  theme: "dark",      // dark | light | auto
  accent: "crimson",  // crimson | amber | teal | blue | violet | rose | lime
  hue: null,          // custom accent hue (0-360) or null for the preset
  size: "md",         // text size: sm | md | lg
  cards: "md",        // poster size: sm | md | lg
  radius: "md",       // corners: sq | md | round
  blur: true,         // blurred poster behind pages
  motion: true,       // animations
  player: "mpv",      // mpv (Filmam player) | internal (simple, in the window) | system
  audioLang: "fa",    // fa: prefer Persian dub | orig: original track
  subLang: "fa",      // fa | en | none
  fullscreen: true,   // mpv opens full screen
  showRating: true,
  showBadges: true,
  autoNext: true,
  skip: 10,           // seconds for the back/forward buttons and arrow keys
  subSize: 100,       // subtitle size, percent
  subColor: "#ffffff",
  subBg: 45,          // subtitle background opacity, percent
  subPos: 90,         // subtitle line, percent from the top
  subFont: "peyda",   // peyda | tahoma | arial
};

const PREFS_KEY = "filmam.prefs";

function loadPrefs() {
  try {
    const p = { ...DEFAULT_PREFS, ...JSON.parse(localStorage.getItem(PREFS_KEY) || "{}") };
    // 0.4: the new mpv player replaces the old default.
    if (!p.v4) { if (p.player === "internal") p.player = "mpv"; p.v4 = true; }
    return p;
  } catch {
    return { ...DEFAULT_PREFS };
  }
}

function savePrefs(p) {
  localStorage.setItem(PREFS_KEY, JSON.stringify(p));
}

const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

function applyPrefs(p) {
  const root = document.documentElement;
  root.dataset.theme = p.theme === "auto" ? (darkQuery.matches ? "dark" : "light") : p.theme;
  root.dataset.accent = p.accent;
  root.dataset.size = p.size;
  root.dataset.cards = p.cards;
  root.dataset.radius = p.radius;
  root.dataset.blur = p.blur ? "on" : "off";
  root.dataset.motion = p.motion ? "on" : "off";
  if (p.hue != null) root.style.setProperty("--h", p.hue);
  else root.style.removeProperty("--h");
}

applyPrefs(loadPrefs());
