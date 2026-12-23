//! Shared types, constants and helpers.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::store::{SessionTab, Settings, Store};
use tao::event_loop::EventLoopProxy;
use tao::window::{Icon, Window};
use wry::http::{Request, Response, header::CONTENT_TYPE};
use wry::{ProxyConfig, ProxyEndpoint, WebContext, WebView, WebViewBuilder, WebViewId};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NEWTAB: &str = "http://halo.localhost/newtab";
pub const SETTINGS: &str = "http://halo.localhost/settings";
pub const UI_URL: &str = "http://halo.localhost/ui";
/// Pages that open a panel on the Halo Bar instead of a tab.
pub const HISTORY_URL: &str = "http://halo.localhost/history";
pub const BOOKMARKS_URL: &str = "http://halo.localhost/bookmarks";
const UI_HTML: &str = include_str!("ui.html");
const NEWTAB_HTML: &str = include_str!("newtab.html");
const SETTINGS_HTML: &str = include_str!("settings.html");
const ERROR_HTML: &str = include_str!("error.html");
pub const THEMES_JS: &str = include_str!("themes.js");
/// Reader mode and find-in-page, run inside the page on request.
pub const READER_JS: &str = include_str!("reader.js");
pub const FIND_JS: &str = include_str!("find.js");

/// Engine switches handed to Blink/V8. The same switches are compiled into the
/// original (GPU rasterization, zero-copy uploads, parallel downloading).
pub const BROWSER_ARGS: &str = "--enable-features=ParallelDownloading --enable-gpu-rasterization --enable-zero-copy";

/// Engine features switched off. SmartScreen (download and site safety checks) stays on
/// unless the person turns it off in Settings.
fn disabled_features(boot: &Settings) -> String {
    let mut f = vec!["msWebOOUI", "msPdfOOUI"];
    if !boot.safe_downloads {
        f.push("msSmartScreenProtection");
    }
    format!("--disable-features={}", f.join(","))
}

/// Chromium's preset zoom steps (zoom in/out move to the next one).
pub const ZOOM_STEPS: [f64; 17] = [
    0.25, 0.333, 0.5, 0.667, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 5.0,
];

/// Search engines (id, name, address with {q}); Google is the default.
pub const ENGINES: [(&str, &str, &str); 8] = [
    ("google", "Google", "https://www.google.com/search?q={q}"),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q={q}"),
    ("bing", "Bing", "https://www.bing.com/search?q={q}"),
    ("brave", "Brave Search", "https://search.brave.com/search?q={q}"),
    ("ecosia", "Ecosia", "https://www.ecosia.org/search?q={q}"),
    ("startpage", "Startpage", "https://www.startpage.com/do/search?query={q}"),
    ("qwant", "Qwant", "https://www.qwant.com/?q={q}"),
    ("kagi", "Kagi", "https://kagi.com/search?q={q}"),
];

/// The search engine in use: its name and address with {q}.
pub fn engine(s: &Settings) -> (String, String) {
    if s.engine == "custom" && s.custom_engine_url.contains("%s") {
        let name =
            if s.custom_engine_name.trim().is_empty() { "your search engine".into() } else { s.custom_engine_name.clone() };
        return (name, s.custom_engine_url.replace("%s", "{q}"));
    }
    let e = ENGINES.iter().find(|e| e.0 == s.engine).unwrap_or(&ENGINES[0]);
    (e.1.to_string(), e.2.to_string())
}

/// Runs in every page: browser shortcuts, favicon, sound and in-page address changes.
pub const CONTENT_JS: &str = r#"(function(){
if (window.top !== window || window.__halo) return; window.__halo = 1;
const post = m => { try { window.ipc.postMessage(JSON.stringify(m)); } catch (e) {} };
addEventListener('keydown', e => {
  const c = e.ctrlKey || e.metaKey, k = (e.key || '').toLowerCase(); let cmd = null;
  if (c && !e.shiftKey && !e.altKey && k === 't') cmd = 'newtab';
  else if (c && e.shiftKey && k === 't') cmd = 'reopen';
  else if (c && !e.shiftKey && k === 'w') cmd = 'close';
  else if ((c && k === 'l') || (e.altKey && k === 'd') || k === 'f6') cmd = 'focus';
  else if (c && !e.shiftKey && k === 'k') cmd = 'palette';
  else if (c && e.shiftKey && k === 'b') cmd = 'sidebar';
  else if (c && e.shiftKey && !e.altKey && k === 'n') cmd = 'newprivate';
  else if (c && k === 'tab') cmd = e.shiftKey ? 'prev' : 'next';
  else if (c && !e.shiftKey && !e.altKey && k === 'd') cmd = 'bookmark';
  else if (c && !e.shiftKey && !e.altKey && k === 'j') cmd = 'downloads';
  else if (c && !e.shiftKey && !e.altKey && k === ',') cmd = 'settings';
  else if (c && !e.shiftKey && !e.altKey && k === 'f') cmd = 'find';
  else if (c && !e.shiftKey && !e.altKey && k === 'h') cmd = 'history';
  else if (c && e.shiftKey && !e.altKey && k === 'o') cmd = 'bookmarks';
  else if (c && e.altKey && !e.shiftKey && k === 'r') cmd = 'reader';
  else if (!c && !e.shiftKey && !e.altKey && k === 'f11') cmd = 'focusmode';
  else if (c && !e.shiftKey && !e.altKey && /^[1-9]$/.test(k)) cmd = 'tab' + k;
  if (cmd) { e.preventDefault(); e.stopImmediatePropagation(); post({ t: 'key', cmd }); }
}, true);
function icon() {
  const l = document.querySelector('link[rel~="icon"][href],link[rel="apple-touch-icon"][href]');
  const h = l ? l.href : (location.protocol.indexOf('http') === 0 && location.hostname !== 'halo.localhost' ? location.origin + '/favicon.ico' : '');
  post({ t: 'icon', href: h });
}
addEventListener('DOMContentLoaded', icon); addEventListener('load', icon);
const media = () => post({ t: 'media', on: Array.from(document.querySelectorAll('video,audio')).some(m => !m.paused && !m.muted && m.volume > 0) });
['play', 'pause', 'ended', 'volumechange', 'emptied'].forEach(ev => document.addEventListener(ev, media, true));
const url = () => { post({ t: 'url', href: location.href }); setTimeout(() => { try { tint(); } catch (e) {} }, 400); };
// Does this page look like an article? (the Reader button appears in the address bar)
let wasReadable = null;
function readable() {
  try {
    if (location.hostname === 'halo.localhost') return;
    const scope = document.querySelector('article, [role=main], main') || document.body;
    if (!scope) return;
    const ps = Array.from(scope.querySelectorAll('p')).filter(p => (p.innerText || '').trim().length > 80);
    const words = ps.reduce((n, p) => n + p.innerText.trim().split(/\s+/).length, 0);
    const on = ps.length >= 3 && words >= 250;
    if (on !== wasReadable) { wasReadable = on; post({ t: 'article', on }); }
  } catch (e) {}
}
addEventListener('load', () => { readable(); setTimeout(readable, 2500); });
// The page's own colour, so the window frame can blend a little of it in.
let lastTint = null;
function tint() {
  try {
    if (location.hostname === 'halo.localhost') return;
    let c = '';
    const metas = Array.from(document.querySelectorAll('meta[name="theme-color"]'));
    const m = metas.find(x => x.media && matchMedia(x.media).matches) || metas.find(x => !x.media) || metas[0];
    if (m && m.content) c = m.content;
    if (!c) {
      for (const el of [document.body, document.documentElement]) {
        if (!el) continue;
        const bg = getComputedStyle(el).backgroundColor;
        if (bg && bg !== 'transparent' && !/,\s*0\)$/.test(bg)) { c = bg; break; }
      }
    }
    let hex = '';
    if (c) { const cv = document.createElement('canvas').getContext('2d'); cv.fillStyle = '#000'; cv.fillStyle = c; if (/^#[0-9a-f]{6}$/i.test(cv.fillStyle)) hex = cv.fillStyle; }
    if (hex !== lastTint) { lastTint = hex; post({ t: 'tint', c: hex }); }
  } catch (e) {}
}
addEventListener('DOMContentLoaded', tint); addEventListener('load', () => { tint(); setTimeout(tint, 1500); });
for (const f of ['pushState', 'replaceState']) { const o = history[f]; history[f] = function () { const r = o.apply(this, arguments); url(); return r; }; }
addEventListener('popstate', url); addEventListener('hashchange', url);
// Chrome Web Store: its own "Add to Chrome" button would open the engine's "Add to Microsoft Edge?"
// window. Halo takes the install over and asks in its own window instead.
if (/^https:\/\/(chromewebstore\.google\.com|chrome\.google\.com)$/.test(location.origin)) {
  const ask = id => { if (/^[a-p]{32}$/.test(id || '')) post({ t: 'ext', id }); };
  const idHere = () => { const m = /\/([a-p]{32})(?:[\/?#]|$)/.exec(location.pathname); return m ? m[1] : ''; };
  // the store's install calls: tell Halo, and answer as if the person had pressed Cancel
  const fake = a => {
    const d = a[0], cb = a.filter(x => typeof x === 'function').pop();
    ask(typeof d === 'string' ? d : (d && d.id) || idHere());
    if (cb) setTimeout(() => { try { cb('user_cancelled'); } catch (e) {} }, 0);
    return Promise.resolve('user_cancelled');
  };
  let patched = false;
  const patch = () => {
    try {
      const w = window.chrome && window.chrome.webstorePrivate;
      if (!w) return;
      for (const n of ['beginInstallWithManifest3', 'beginInstallWithManifest2', 'beginInstall', 'install']) {
        if (typeof w[n] !== 'function' || w[n].__halo) continue;
        const f = (...a) => fake(a); f.__halo = 1;
        try { w[n] = f; } catch (e) {}
        if (w[n] !== f) { try { Object.defineProperty(w, n, { value: f, configurable: true, writable: true }); } catch (e) {} }
      }
      patched = true;
    } catch (e) {}
  };
  patch();
  let tries = 0; const iv = setInterval(() => { patch(); if (patched || ++tries > 100) clearInterval(iv); }, 100);
  // and if the page's own button still gets through, catch the click itself
  document.addEventListener('click', e => {
    try {
      const b = e.target && e.target.closest && e.target.closest('button,[role=button],a');
      if (!b || !/^\s*add to (chrome|edge|halo)\s*$/i.test(b.innerText || b.textContent || '')) return;
      const id = idHere(); if (!id) return;
      e.preventDefault(); e.stopImmediatePropagation(); ask(id);
    } catch (e2) {}
  }, true);
  // the store says "Add to Chrome": here it says "Add to Halo"
  const relabel = () => {
    try {
      const w = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) {
        const t = n.nodeValue;
        if (t && /^\s*Add to (Chrome|Edge)\s*$/.test(t) && n.parentElement && n.parentElement.closest('button,[role=button],a')) n.nodeValue = t.replace(/Chrome|Edge/, 'Halo');
      }
    } catch (e) {}
  };
  let tm = 0;
  new MutationObserver(() => { clearTimeout(tm); tm = setTimeout(relabel, 120); }).observe(document, { childList: true, subtree: true, characterData: true });
}
})();"#;

pub enum Ev {
    Ui(String),
    Content(u32, String),
    Title(u32, String),
    Nav(u32, String),
    Loaded(u32, String),
    NewWindow(String),
    Upgrade(u32, String),
    DlStart(String, PathBuf),
    DlDone(String, Option<PathBuf>, bool),
    /// address, bytes received, total bytes (0 = unknown)
    DlProgress(String, u64, u64),
    /// address, cancelled / blocked / failed, reason in plain words
    DlStopped(String, String, String),
    ExtUnpacked(String, Result<PathBuf, String>),
    ExtAdded(String, PathBuf, Result<crate::ext::EngineExt, String>),
    ExtList(Vec<crate::ext::EngineExt>),
    ExtChanged,
    Account(Result<crate::store::Account, String>),
    GoogleUrl(String),
    /// tab, address, kind, code: a page could not be shown (Halo shows its own error page)
    NavFailed(u32, String, String, String),
    /// tab, address, status: the website answered with an error status
    HttpStatus(u32, String, i32),
    /// tab, kind: Halo Shield stopped a request
    Shielded(u32, u8),
    /// tab, zoom: the page's zoom changed
    Zoomed(u32, f64),
    /// tab, halo:// address: a chrome:// or edge:// address was opened
    GoInternal(u32, String),
    /// current match, number of matches (find in page)
    Found(i32, i32),
    /// tab, its address, the HTTP status it came with, and whether the page that came with it is empty
    BlankPage(u32, String, i32, bool),
    /// tab, request number, website, what it wants ("use your camera"): a page asks for a permission
    PermAsk(u32, u64, String, String),
    /// pop-up or side panel (by its number), text: a page in it sent a message
    PanelMsg(u64, String),
    /// pop-up or side panel (by its number): the page closed itself (`window.close()`)
    PanelGone(u64),
    /// pop-up (by its number): the keyboard focus went somewhere else
    PanelBlur(u64),
    /// pop-up (by its number), width, height: what its content measured (0, 0 = could not tell)
    PopupSize(u64, f64, f64),
}

/// Stands in for the tab number in events from an extension's pop-up or side panel (no tab has it).
pub const PANEL_TAB: u32 = u32::MAX;

/// An extension's pop-up: a small page view that opens beside the button that was pressed.
pub struct Popup {
    pub token: u64,
    pub ext: String,
    pub view: WebView,
    /// The button it opened from (x, y, width, height), when there is one.
    pub anchor: Option<(f64, f64, f64, f64)>,
    pub size: (f64, f64),
    /// Out of sight (outside the window) while it is measured, then moved into place.
    pub shown: bool,
    pub opened: Instant,
    pub shown_at: Instant,
    pub last_tick: Instant,
    pub measuring: bool,
    /// Measurements in a row that gave the same size.
    pub stable: u32,
}

/// An extension's side panel: a page view docked beside the page (the page shrinks).
pub struct SidePanel {
    pub token: u64,
    pub ext: String,
    pub name: String,
    pub page: String,
    pub view: WebView,
    /// The tab the panel was last told about.
    pub told: String,
    /// Give the keyboard focus to the panel as soon as it is in place.
    pub want_focus: bool,
    pub visible: bool,
}

/// An extension that is unpacked and waits for the person's yes (Halo's own "Add this extension?" window).
pub struct PendingExt {
    pub store_id: String,
    pub folder: PathBuf,
    pub name: String,
    pub version: String,
    pub description: String,
    pub icon: Option<PathBuf>,
    pub perms: crate::perms::Described,
    /// Throw the folder away on "Cancel" (not for a folder the person picked themselves).
    pub discard: bool,
    /// The extension is already added: this would replace it with the version just fetched.
    pub update: bool,
}

/// A page asking for a permission, shown as a bar under the toolbar until it is answered.
pub struct PermAsk {
    pub tab: u32,
    pub id: u64,
    pub site: String,
    pub what: String,
}

/// What the page handlers (which may run on other threads) need to read.
pub struct Shared {
    pub newtab_json: String,
    pub bg_mime: String,
    pub dir: PathBuf,
    pub settings: Settings,
    pub ext_icons: HashMap<String, PathBuf>,
    /// Requests Halo Shield has stopped so far (shown on the new tab page).
    pub shield_total: u64,
}

pub struct Tab {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub icon: String,
    pub loading: bool,
    pub pinned: bool,
    pub media: bool,
    pub zoom: f64,
    pub muted: bool,
    /// The page looks like an article (Reader mode makes sense).
    pub readable: bool,
    /// The page's own colour (its theme colour or background), as `#rrggbb`; empty when unknown.
    /// The window frame blends a little of it in.
    pub tint: String,
    /// Stopped by Halo Shield on this page: ads, trackers, fingerprinting, miners.
    pub blocked: [u32; 4],
    pub view: Option<WebView>,
    pub last_active: Instant,
    /// The address the tab was opened with, and whether it has shown a real page since.
    pub opened: String,
    pub shown: bool,
}

impl Tab {
    pub fn new(id: u32, url: &str, title: &str, pinned: bool, zoom: f64) -> Tab {
        Tab {
            id,
            url: url.into(),
            title: title.into(),
            icon: String::new(),
            loading: false,
            pinned,
            media: false,
            zoom,
            muted: false,
            readable: false,
            tint: String::new(),
            blocked: [0; 4],
            view: None,
            last_active: Instant::now(),
            opened: url.into(),
            shown: !title.is_empty(),
        }
    }
}

pub struct App {
    pub window: Window,
    pub ui: WebView,
    pub ctx: WebContext,
    pub proxy: EventLoopProxy<Ev>,
    pub shared: Arc<Mutex<Shared>>,
    pub dir: PathBuf,
    pub store: Store,
    /// Settings as they were at start (engine switches, proxy).
    pub boot: Settings,
    pub tabs: Vec<Tab>,
    pub active: u32,
    pub next_id: u32,
    pub rect: (f64, f64, f64, f64),
    pub overlay: bool,
    pub ui_ready: bool,
    pub closed: Vec<SessionTab>,
    pub dirty: bool,
    pub last_save: Instant,
    pub last_sleep_check: Instant,
    pub shot: bool,
    pub quit: bool,
    pub restart: bool,
    pub last_load_done: u64,
    pub installing: Vec<String>,
    /// Extensions waiting for the person to say yes, and permission questions waiting for an answer.
    pub pending_ext: Vec<PendingExt>,
    pub perm_asks: Vec<PermAsk>,
    pub ext_error: String,
    pub next_download: u64,
    /// Google sign-in in progress (and how to cancel it), and the last sign-in problem.
    pub account_cancel: Arc<std::sync::atomic::AtomicBool>,
    pub account_wait: bool,
    pub account_error: String,
    pub account_url: String,
    /// Running downloads (for pause / resume / cancel) and whether the list changed.
    pub dl_ops: crate::dlwatch::Ops,
    pub dl_changed: bool,
    /// Hidden page views kept alive until their download finishes (closing one would stop it).
    pub parked: std::collections::HashMap<String, WebView>,
    /// Shield and certificate rules the engine hooks read.
    pub rules: crate::engine::SharedRules,
    /// Windows is in dark mode (reported by the frame).
    pub sys_dark: bool,
    /// Find in page: the last search text.
    pub find_text: String,
    /// Error pages being put in place: tab, address of the error page, since when.
    pub pending_error: Vec<(u32, String, Instant)>,
    /// The extension pop-up and side panel that are open, where the frame says the side panel goes,
    /// and the last pop-up that closed (so pressing its button again closes it instead of reopening it).
    pub popup: Option<Popup>,
    pub side: Option<SidePanel>,
    pub side_rect: (f64, f64, f64, f64),
    pub popup_closed: Option<(String, Instant)>,
    pub next_panel: u64,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Windows is set to dark mode for apps (the "system" theme follows this).
#[cfg(windows)]
pub fn system_dark() -> bool {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
        .map(|v| v == 0)
        .unwrap_or(true)
}

#[cfg(not(windows))]
pub fn system_dark() -> bool {
    true
}

/// Whether the look is dark: the picture's text choice, Windows' mode for the "system" theme,
/// otherwise the theme's own.
pub fn is_dark(s: &Settings, sys_dark: bool) -> bool {
    if s.custom_bg {
        return s.custom_dark;
    }
    match s.theme.as_str() {
        "system" => sys_dark,
        "rose" | "lavender" | "sand" | "paper" => false,
        _ => true,
    }
}

/// The colour shown before the frame or one of our pages paints (so nothing flashes white).
/// Minimal look: flat greys. Glass look: the deep blue of the translucent frame.
pub fn backdrop(s: &Settings, sys_dark: bool) -> wry::RGBA {
    let dark = is_dark(s, sys_dark);
    match (s.ui_style == "glass", dark) {
        (true, true) => (14, 16, 30, 255),
        (true, false) => (244, 242, 248, 255),
        (false, true) => (24, 24, 28, 255),
        (false, false) => (240, 240, 244, 255),
    }
}

pub fn is_internal(url: &str) -> bool {
    url.is_empty() || url.starts_with("http://halo.localhost/")
}

fn encode_query(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// A file on this computer (`C:\folder\page.pdf`, `\\server\share\a.htm`), as Windows
/// passes it when you open a .pdf, .htm, .html, .xhtml… file with Halo.
pub fn is_local_path(t: &str) -> bool {
    let b = t.as_bytes();
    (b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
        || t.starts_with(r"\\")
}

/// The file:/// address of a file on this computer.
pub fn file_url(path: &str) -> String {
    let p = path.replace('\\', "/");
    let mut out = String::new();
    for b in p.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    if out.starts_with("//") { format!("file:{out}") } else { format!("file:///{out}") }
}

/// Address bar rule: a web address opens, a file on this computer opens, anything else is searched.
pub fn resolve(settings: &Settings, text: &str) -> String {
    let t = text.trim().trim_matches('"');
    if t.is_empty() {
        return NEWTAB.into();
    }
    if is_local_path(t) {
        return file_url(t);
    }
    // chrome://, edge:// and about: addresses open Halo's own pages instead of another browser's.
    if let Some(target) = crate::pages::internal_target(t) {
        return if target.starts_with("halo://") { resolve(settings, &target) } else { target };
    }
    let lower = t.to_lowercase();
    if let Some(rest) = lower.strip_prefix("halo://") {
        let rest = rest.trim_end_matches('/');
        // halo://settings/downloads opens that section of the Settings page
        if let Some(section) = rest.strip_prefix("settings/") {
            return format!("{SETTINGS}#{section}");
        }
        return format!("http://halo.localhost/{rest}");
    }
    for p in ["http://", "https://", "file://", "about:", "data:", "view-source:", "extension://", "chrome-extension://"] {
        if lower.starts_with(p) {
            return t.into();
        }
    }
    if !t.contains(char::is_whitespace) {
        let hostport = t.split(['/', '?', '#']).next().unwrap_or("");
        let host = hostport.split(':').next().unwrap_or("");
        if host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok() {
            return format!("http://{t}");
        }
        if let Some(tld) = host.rsplit('.').next() {
            if host.contains('.')
                && !host.starts_with('.')
                && tld.len() >= 2
                && tld.chars().all(|c| c.is_ascii_alphabetic())
                && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
            {
                return format!("https://{t}");
            }
        }
    }
    engine(settings).1.replace("{q}", &encode_query(t))
}

/// HTTPS-only mode: plain http addresses on the public web are opened over https.
pub fn https_upgrade(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let host = rest.split(['/', ':', '?', '#']).next().unwrap_or("");
    let local = host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.parse::<std::net::Ipv4Addr>().map(|ip| ip.is_private() || ip.is_loopback()).unwrap_or(false)
        || !host.contains('.');
    if local { None } else { Some(format!("https://{rest}")) }
}

fn proxy_config(s: &str) -> Option<ProxyConfig> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let (socks, rest) = if let Some(r) = s.strip_prefix("socks5://") {
        (true, r)
    } else {
        (false, s.strip_prefix("http://").unwrap_or(s))
    };
    let (host, port) = rest.trim_end_matches('/').rsplit_once(':')?;
    if host.is_empty() || port.parse::<u16>().is_err() {
        return None;
    }
    let ep = ProxyEndpoint { host: host.to_string(), port: port.to_string() };
    Some(if socks { ProxyConfig::Socks5(ep) } else { ProxyConfig::Http(ep) })
}

fn mime_of(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}

/// Serves our own pages (frame, new tab, settings), the background picture and extension icons.
pub fn protocol(
    shared: Arc<Mutex<Shared>>,
) -> impl Fn(WebViewId, Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> + Send + Sync + 'static {
    move |_id, req| {
        let path = req.uri().path().to_string();
        let query = req.uri().query().unwrap_or("").to_string();
        let html = "text/html; charset=utf-8".to_string();
        let (status, mime, body): (u16, String, Cow<'static, [u8]>) = match path.as_str() {
            "/ui" => (200, html, Cow::Borrowed(UI_HTML.as_bytes())),
            "/newtab" => (200, html, Cow::Borrowed(NEWTAB_HTML.as_bytes())),
            "/settings" => (200, html, Cow::Borrowed(SETTINGS_HTML.as_bytes())),
            "/error" => (200, html, Cow::Borrowed(ERROR_HTML.as_bytes())),
            "/themes.js" => (200, "text/javascript; charset=utf-8".into(), Cow::Borrowed(THEMES_JS.as_bytes())),
            "/newtab.json" => {
                let s = shared.lock().unwrap();
                let mut v: serde_json::Value = serde_json::from_str(&s.newtab_json).unwrap_or_else(|_| serde_json::json!({}));
                v["shield_total"] = serde_json::json!(s.shield_total);
                (200, "application/json".into(), Cow::Owned(v.to_string().into_bytes()))
            }
            "/bg" => {
                let (dir, mime) = {
                    let s = shared.lock().unwrap();
                    (s.dir.clone(), s.bg_mime.clone())
                };
                match std::fs::read(Store::bg_path(&dir)) {
                    Ok(b) => (200, mime, Cow::Owned(b)),
                    Err(_) => (404, "text/plain".into(), Cow::Borrowed(b"no picture".as_slice())),
                }
            }
            "/exticon" => {
                let id = query.strip_prefix("id=").unwrap_or("").to_string();
                let p = shared.lock().unwrap().ext_icons.get(&id).cloned();
                match p.and_then(|p| std::fs::read(&p).ok().map(|b| (b, p))) {
                    Some((b, p)) => (200, mime_of(&p).into(), Cow::Owned(b)),
                    None => (404, "text/plain".into(), Cow::Borrowed(b"no icon".as_slice())),
                }
            }
            _ => (404, "text/plain".into(), Cow::Borrowed(b"not found".as_slice())),
        };
        Response::builder()
            .status(status)
            .header(CONTENT_TYPE, mime)
            .header("Cache-Control", "no-store")
            .header("Access-Control-Allow-Origin", "*")
            .body(body)
            .unwrap()
    }
}

pub fn app_icon() -> Option<Icon> {
    // The same logo as the program file and the exported logo pictures.
    Icon::from_rgba(crate::logo::draw(32), 32, 32).ok()
}

/// Options every web view must share (they all live in one engine process).
pub fn engine_options<'a>(b: WebViewBuilder<'a>, boot: &Settings) -> WebViewBuilder<'a> {
    let b = match proxy_config(&boot.proxy) {
        Some(p) => b.with_proxy_config(p),
        None => b,
    };
    // A private window runs every view in the engine's InPrivate mode.
    let b = b.with_incognito(crate::private::on());
    #[cfg(windows)]
    let b = {
        use wry::WebViewBuilderExtWindows;
        let mut args = format!("{} {BROWSER_ARGS}", disabled_features(boot));
        if !boot.hardware_acceleration {
            args.push_str(" --disable-gpu --disable-gpu-compositing");
        }
        b.with_additional_browser_args(args).with_browser_extensions_enabled(boot.extensions_enabled)
    };
    b
}

pub fn unique_path(p: PathBuf) -> PathBuf {
    if !p.exists() {
        return p;
    }
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("download").to_string();
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
    for n in 1..1000 {
        let c = dir.join(format!("{stem} ({n}){ext}"));
        if !c.exists() {
            return c;
        }
    }
    p
}

/// Open a file or folder with Windows, or show it selected in its folder.
pub fn open_path(p: &str, reveal: bool) {
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("explorer");
        if reveal {
            c.arg(format!("/select,{p}"));
        } else {
            c.arg(p);
        }
        let _ = c.spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = (p, reveal);
    }
}

pub fn default_download_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Downloads"))
        .unwrap_or_else(std::env::temp_dir)
}

pub fn data_dir(shot: bool) -> PathBuf {
    let base = std::env::var_os(if shot { "TEMP" } else { "LOCALAPPDATA" })
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join(if shot { "HaloBrowserShot" } else { "HaloBrowser" });
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_files_open_instead_of_searching() {
        let s = Settings::default();
        assert_eq!(resolve(&s, r"C:\Users\Sam\My Files\report.pdf"), "file:///C:/Users/Sam/My%20Files/report.pdf");
        assert_eq!(resolve(&s, "\"D:\\web\\index.xhtml\""), "file:///D:/web/index.xhtml");
        assert_eq!(resolve(&s, r"\\server\share\page.htm"), "file://server/share/page.htm");
        assert!(resolve(&s, "example.com").starts_with("https://example.com"));
        assert!(resolve(&s, "rust tutorial").starts_with("https://www.google.com/search?q=rust+tutorial"));
    }
}
