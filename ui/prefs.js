"use strict";
// Loaded in <head> so the saved look applies before the first paint.

const DEFAULT_PREFS = {
  theme: "dark",      // dark | light | auto
  accent: "crimson",  // crimson | amber | teal | blue | violet | rose | lime
  hue: null,          // custom accent hue (0-360) or null for the preset
  size: "md",         // text size: sm | md | lg
  cards: "md",        // poster size: sm | md | lg
  radius: "md",       // corners: sq | md | round
  blur: true,         // blurred poster behind pages
  motion: true,       // animations
  player: "internal", // internal | system
  showRating: true,
  showBadges: true,
  autoNext: true,
  skip: 10,           // seconds for the back/forward buttons and arrow keys
  subSize: 100,       // subtitle size, percent
  subColor: "#ffffff",
  subBg: 45,          // subtitle background opacity, percent
  subPos: 90,         // subtitle line, percent from the top
  subFont: "peyda",   // peyda | tahoma | arial
  autoLock: true,     // lock the hidden section when leaving it
};

const PREFS_KEY = "filmam.prefs";

function loadPrefs() {
  try {
    return { ...DEFAULT_PREFS, ...JSON.parse(localStorage.getItem(PREFS_KEY) || "{}") };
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
