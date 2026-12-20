// Shared look for the browser frame, the new tab page, Settings and the error page.
//
// Two interface styles (Settings → Appearance):
//   minimal  flat, quiet greys like Helium; the theme only brings light/dark and the accent
//            (and, on the new tab page, its background)
//   glass    the classic translucent frame over the theme's background
window.HALO_THEMES = [
  // "system" follows Windows' light/dark setting.
  { id: 'system', name: 'System', dark: 'auto', flat: true, accent: '#8b7cf6',
    bg: 'linear-gradient(115deg,#f0f0f4 50%,#18181c 50%)' },
  { id: 'aurora', name: 'Aurora', dark: true, accent: '#5eead4',
    bg: 'radial-gradient(1100px 650px at 8% 0%, rgba(94,234,212,.38), transparent 60%), radial-gradient(900px 700px at 95% 25%, rgba(129,140,248,.45), transparent 60%), radial-gradient(800px 500px at 50% 110%, rgba(236,72,153,.25), transparent 60%), linear-gradient(135deg,#070b18,#101a33 55%,#0b1222)' },
  { id: 'dynamic', name: 'Dynamic', dark: true, accent: '#c4b5fd', animated: true,
    bg: 'linear-gradient(120deg,#1e1b4b,#4c1d95,#0e7490,#065f46,#1e1b4b)' },
  { id: 'storm', name: 'Storm', dark: true, accent: '#60a5fa',
    bg: 'radial-gradient(900px 600px at 80% 10%, rgba(96,165,250,.35), transparent 60%), linear-gradient(160deg,#0b1120,#1e3a8a 60%,#312e81)' },
  { id: 'sunset', name: 'Sunset', dark: true, accent: '#fdba74',
    bg: 'radial-gradient(900px 500px at 50% 120%, rgba(251,146,60,.7), transparent 65%), linear-gradient(170deg,#1f1335 0%,#5b1f4f 50%,#c2410c 100%)' },
  { id: 'ocean', name: 'Ocean', dark: true, accent: '#38bdf8',
    bg: 'radial-gradient(1000px 600px at 20% 100%, rgba(14,165,233,.45), transparent 60%), linear-gradient(185deg,#020617,#0c4a6e 65%,#0e7490)' },
  { id: 'forest', name: 'Forest', dark: true, accent: '#86efac',
    bg: 'radial-gradient(900px 600px at 85% 0%, rgba(163,230,53,.25), transparent 60%), linear-gradient(150deg,#03140b,#14532d 55%,#365314)' },
  { id: 'midnight', name: 'Midnight', dark: true, accent: '#a5b4fc',
    bg: 'radial-gradient(2px 2px at 20% 30%, #fff8, transparent), radial-gradient(1.5px 1.5px at 70% 20%, #fff7, transparent), radial-gradient(1.5px 1.5px at 40% 70%, #fff6, transparent), radial-gradient(2px 2px at 85% 60%, #fff6, transparent), radial-gradient(1px 1px at 10% 85%, #fff8, transparent), linear-gradient(180deg,#05060c,#0d1020)' },
  { id: 'graphite', name: 'Graphite', dark: true, flat: true, accent: '#e4e4e7', bg: 'linear-gradient(180deg,#1c1c1f,#141416)' },
  { id: 'rose', name: 'Rose', dark: false, accent: '#e11d48',
    bg: 'radial-gradient(900px 600px at 0% 0%, rgba(251,113,133,.35), transparent 60%), linear-gradient(135deg,#fff1f2,#fecdd3 55%,#fbcfe8)' },
  { id: 'lavender', name: 'Lavender', dark: false, accent: '#7c3aed',
    bg: 'radial-gradient(900px 600px at 100% 0%, rgba(167,139,250,.35), transparent 60%), linear-gradient(135deg,#f5f3ff,#ddd6fe 60%,#e0e7ff)' },
  { id: 'sand', name: 'Sand', dark: false, accent: '#b45309', bg: 'linear-gradient(160deg,#fefce8,#fde68a 70%,#fcd34d)' },
  { id: 'paper', name: 'Paper', dark: false, flat: true, accent: '#2563eb', bg: 'linear-gradient(180deg,#f7f7f8,#ececef)' }
];

// The look of a private window. Not in the list: it is chosen by the window, never by the person.
window.HALO_PRIVATE_THEME = { id: 'private', name: 'Private', dark: true, flat: true, private: true, accent: '#b79cff',
  bg: 'radial-gradient(900px 600px at 15% 0%, rgba(124,92,255,.35), transparent 60%), radial-gradient(800px 600px at 90% 100%, rgba(183,156,255,.22), transparent 60%), linear-gradient(160deg,#0d0a16,#1a1330 60%,#120d20)' };

window.haloTheme = function (id) {
  if (id === 'private') return window.HALO_PRIVATE_THEME;
  return window.HALO_THEMES.find(t => t.id === id) || window.HALO_THEMES[0];
};

window.haloSystemDark = function () {
  try { return window.matchMedia('(prefers-color-scheme: dark)').matches; } catch (e) { return true; }
};

// Call back when Windows switches between light and dark.
window.haloOnScheme = function (cb) {
  try { window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', cb); } catch (e) {}
};

// Is this look dark? (the picture's text choice, Windows' mode for "system", otherwise the theme's own)
window.haloIsDark = function (s) {
  const t = window.haloTheme(s.theme);
  if (s.custom_bg) return !!s.custom_dark;
  return t.dark === 'auto' ? window.haloSystemDark() : !!t.dark;
};

// The flat greys of the minimal style. Chosen to sit together: frame < field < card on dark, the reverse on light.
const FLAT = {
  dark:  { chrome: '#18181c', page: '#121216', field: '#25252b', card: '#1c1c22', fg: '#ececf0', dim: '#9b9ba6', line: 'rgba(255,255,255,.08)', hover: 'rgba(255,255,255,.07)', active: '#2b2b32' },
  light: { chrome: '#f0f0f4', page: '#fafafc', field: '#e4e4ea', card: '#ffffff', fg: '#1b1b20', dim: '#6a6a75', line: 'rgba(0,0,0,.09)', hover: 'rgba(0,0,0,.06)', active: '#ffffff' },
  private: { chrome: '#15111f', page: '#0e0b15', field: '#221c33', card: '#1a1526', fg: '#ece8f6', dim: '#a298bd', line: 'rgba(190,170,255,.13)', hover: 'rgba(190,170,255,.09)', active: '#2a2342' }
};
// The Halo ring's colours as gradients: soft for lines and glows, deeper for text.
const SPEC = 'linear-gradient(100deg,#ffd9a0,#ffb3c7 28%,#c4b5ff 56%,#9fd8ff 80%,#a8f0d4)';
const SPEC_STRONG = 'linear-gradient(100deg,#f4a259,#ee6c9b 38%,#8b7cf6 68%,#3ea6e8)';
const SPEC_PRIVATE = 'linear-gradient(100deg,#7c5cff,#b79cff 50%,#e4d6ff)';

// Paint a root element with the chosen theme.
//   where: 'frame' (the browser frame), 'newtab', or anything else (Settings, error page).
window.haloApplyTheme = function (el, s, where) {
  const t = window.haloTheme(s.theme);
  const dark = window.haloIsDark(s);
  const glass = s.ui_style === 'glass';
  const accent = s.accent || t.accent;
  // A translucent look needs a picture or a gradient behind it: the "system" theme borrows one.
  const gt = t.id === 'system' ? window.haloTheme(dark ? 'aurora' : 'lavender') : t;
  // Is the background a picture or a gradient (and the surfaces glass), or flat grey?
  const fancy = glass || (where === 'newtab' && (!!s.custom_bg || !t.flat));
  const F = t.private ? FLAT.private : dark ? FLAT.dark : FLAT.light;
  const st = el.style;

  let bg, gdark;
  if (fancy) {
    bg = s.custom_bg ? 'url(http://halo.localhost/bg?v=' + (s.bg_version || 0) + ') center / cover no-repeat, #111' : gt.bg;
    gdark = s.custom_bg ? !!s.custom_dark : !!gt.dark;
  } else {
    bg = where === 'frame' ? F.chrome : F.page;
    gdark = dark;
  }
  el.classList.toggle('private', !!t.private);
  el.classList.toggle('dark', gdark);
  el.classList.toggle('light', !gdark);
  el.classList.toggle('flat', !glass);
  el.classList.toggle('glass', glass);
  el.classList.toggle('pictured', fancy);
  el.classList.toggle('animated', fancy && !s.custom_bg && !!gt.animated);
  st.setProperty('--bg', bg);
  st.setProperty('--accent', accent);
  st.setProperty('--onaccent', window.haloOnAccent(accent));
  st.setProperty('--dim', fancy ? String(s.bg_dim || 0) : '0'); // dimming only makes sense over a picture or gradient

  if (fancy) {
    st.setProperty('--fg', gdark ? '#f4f4f5' : '#18181b');
    st.setProperty('--fg-dim', gdark ? 'rgba(244,244,245,.62)' : 'rgba(24,24,27,.6)');
    st.setProperty('--glass', gdark ? 'rgba(18,18,24,.42)' : 'rgba(255,255,255,.55)');
    st.setProperty('--glass-strong', gdark ? 'rgba(20,20,28,.82)' : 'rgba(255,255,255,.9)');
    st.setProperty('--hover', gdark ? 'rgba(255,255,255,.08)' : 'rgba(0,0,0,.06)');
    st.setProperty('--active', gdark ? 'rgba(255,255,255,.16)' : 'rgba(255,255,255,.85)');
    st.setProperty('--border', gdark ? 'rgba(255,255,255,.10)' : 'rgba(0,0,0,.08)');
  } else {
    st.setProperty('--fg', F.fg);
    st.setProperty('--fg-dim', F.dim);
    st.setProperty('--glass', F.card);
    st.setProperty('--glass-strong', F.card);
    st.setProperty('--hover', F.hover);
    st.setProperty('--active', F.active);
    st.setProperty('--border', F.line);
  }
  // The ring's colours for edges, glows and the loading bar.
  st.setProperty('--spec', t.private ? SPEC_PRIVATE : SPEC);
  st.setProperty('--spec-strong', t.private ? SPEC_PRIVATE : SPEC_STRONG);
  st.setProperty('--glow', gdark ? (t.private ? '.2' : '.14') : '.1');
  st.setProperty('--mono', '"Cascadia Mono","Cascadia Code",Consolas,ui-monospace,monospace');
  // Surfaces of the flat frame (the glass look leaves the frame see-through).
  st.setProperty('--chrome', glass ? 'transparent' : F.chrome);
  st.setProperty('--field', glass ? 'var(--glass)' : F.field);
  st.setProperty('--card', F.card);
  st.setProperty('--page', F.page);
  st.setProperty('--line', F.line);

  if (!document.getElementById('halo-flat-style')) {
    const css = document.createElement('style');
    css.id = 'halo-flat-style';
    css.textContent = 'body.flat:not(.pictured) *{-webkit-backdrop-filter:none!important;backdrop-filter:none!important}';
    document.head.appendChild(css);
  }
};

// Text colour that reads on the accent (black on light accents, white on dark ones).
window.haloOnAccent = function (hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex || '');
  if (!m) return '#111';
  const n = parseInt(m[1], 16), r = n >> 16, g = (n >> 8) & 255, b = n & 255;
  return (0.299 * r + 0.587 * g + 0.114 * b) > 150 ? '#111' : '#fff';
};
