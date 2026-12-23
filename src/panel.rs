//! Extension pop-ups and side panels: the pure parts (sizes, places, which page a side panel shows)
//! and the small scripts that run inside those pages.
//!
//! No dependencies, so it can be tested on its own:
//! `rustc --edition 2024 --test src/panel.rs -o /tmp/panel && /tmp/panel`

/// A rectangle as (x, y, width, height) in logical pixels.
pub type Rect4 = (f64, f64, f64, f64);

/// What Chrome allows for an extension pop-up: at least 25 px, at most 800 × 600.
pub const POPUP_MIN: f64 = 25.0;
pub const POPUP_MAX: (f64, f64) = (800.0, 600.0);
/// Space kept between a pop-up and the window edge, and between the pop-up and its button.
pub const GAP: f64 = 8.0;
/// Side panel width limits (the person can drag the edge).
pub const SIDE_MIN: f64 = 280.0;
pub const SIDE_MAX: f64 = 720.0;
pub const SIDE_DEFAULT: f64 = 400.0;

/// The size a pop-up gets for what its page measured, kept inside the window.
pub fn popup_size(content: (f64, f64), free: (f64, f64)) -> (f64, f64) {
    let fit = |v: f64, max: f64, free: f64| {
        let v = if v.is_finite() { v } else { POPUP_MIN };
        v.clamp(POPUP_MIN, max).min(free.max(POPUP_MIN)).round()
    };
    (fit(content.0, POPUP_MAX.0, free.0), fit(content.1, POPUP_MAX.1, free.1))
}

/// Where a pop-up's top-left corner goes. It opens to the left of the button that was pressed with the
/// top edges level (the Halo Bar is on the right); with no room on the left it opens to the right of it.
/// Without a button it sits in the top-right corner of `area`. Always inside `area`.
pub fn popup_origin(anchor: Option<Rect4>, size: (f64, f64), area: Rect4) -> (f64, f64) {
    let (ax, ay, aw, ah) = area;
    let (w, h) = size;
    let (x, y) = match anchor {
        Some((bx, by, bw, _)) => {
            let left = bx - GAP - w;
            (if left >= ax { left } else { bx + bw + GAP }, by)
        }
        None => (ax + aw - w - GAP, ay + GAP),
    };
    (x.clamp(ax, (ax + aw - w).max(ax)), y.clamp(ay, (ay + ah - h).max(ay)))
}

/// A side panel's width: what was asked for, inside the limits and never more than `room` allows.
pub fn side_width(want: f64, room: f64) -> f64 {
    let want = if want.is_finite() && want > 0.0 { want } else { SIDE_DEFAULT };
    want.clamp(SIDE_MIN, SIDE_MAX).min(room.max(SIDE_MIN))
}

/// The page a side panel shows. The manifest's own `side_panel.default_path` wins. Extensions that choose the
/// page later in code (`chrome.sidePanel.setOptions`) are found by their files: with the "sidePanel"
/// permission, the shallowest .html file whose path says "side panel" or "sidebar".
pub fn side_panel_page(default_path: &str, has_permission: bool, files: &[String]) -> String {
    let d = default_path.trim().trim_start_matches('/');
    if !d.is_empty() {
        return d.to_string();
    }
    if !has_permission {
        return String::new();
    }
    let says_panel = |f: &str| {
        let lower = f.to_lowercase();
        if !(lower.ends_with(".html") || lower.ends_with(".htm")) {
            return false;
        }
        let flat: String = lower.chars().filter(|c| !matches!(c, '_' | '-' | ' ')).collect();
        flat.contains("sidepanel") || flat.contains("sidebar")
    };
    files
        .iter()
        .filter(|f| says_panel(f))
        .min_by_key(|f| (f.matches('/').count(), f.len()))
        .map(|f| f.trim_start_matches('/').to_string())
        .unwrap_or_default()
}

/// What `MEASURE_JS` answers (`"412,300"`, with or without the quotes the engine puts round a text).
pub fn parse_size(answer: &str) -> Option<(f64, f64)> {
    let (w, h) = answer.trim().trim_matches('"').split_once(',')?;
    let (w, h) = (w.trim().parse::<f64>().ok()?, h.trim().parse::<f64>().ok()?);
    (w.is_finite() && h.is_finite() && w >= 0.0 && h >= 0.0).then_some((w, h))
}

/// Runs in the pop-up page: how big does its content want to be? Like Chrome's pop-up sizing, the width is
/// what the content needs (its widest line, or the width the page itself sets) up to 800, the height is
/// what the content needs at that width up to 600. The page's own style is put back straight away.
pub const MEASURE_JS: &str = r#"(function(){try{
var d=document,de=d.documentElement,b=d.body;if(!de||!b)return '';
var vw=window.innerWidth,vh=window.innerHeight,keep=de.getAttribute('style');
// a size the page gives in pixels stands; "auto" and percentages are what the content needs
var map=de.computedStyleMap(),px=function(k){var v=map.get(k);return !!v&&v.unit==='px';};
var fw=px('width'),fh=px('height');
if(!fw)de.style.setProperty('width','max-content','important');
if(!fh)de.style.setProperty('height','auto','important');
var w=Math.ceil(de.getBoundingClientRect().width);w=Math.max(25,Math.min(800,w));
if(!fw)de.style.setProperty('width',w+'px','important');
var h=Math.ceil(de.getBoundingClientRect().height);
var sw=de.scrollWidth,sh=de.scrollHeight;
if(sw>Math.max(vw,w))w=Math.min(800,sw);
if(sh>Math.max(vh,h))h=sh;
if(keep===null)de.removeAttribute('style');else de.setAttribute('style',keep);
return Math.round(w)+','+Math.round(h);
}catch(e){return '';}})()"#;

/// Runs in every pop-up and side panel page (they are Halo's own windows, not tabs): Esc closes a pop-up and
/// the shortcuts that act on the browser (new tab, address bar, switch tab) still work.
pub const PANEL_JS: &str = r#"(function(){
if (window.top !== window || window.__haloPanel) return; window.__haloPanel = 1;
const post = m => { try { window.ipc.postMessage(JSON.stringify(m)); } catch (e) {} };
addEventListener('keydown', e => {
  const c = e.ctrlKey || e.metaKey, k = (e.key || '').toLowerCase(); let cmd = null;
  if (c && !e.shiftKey && !e.altKey && k === 't') cmd = 'newtab';
  else if ((c && !e.shiftKey && !e.altKey && k === 'l') || (e.altKey && !c && k === 'd') || k === 'f6') cmd = 'focus';
  else if (c && k === 'tab') cmd = e.shiftKey ? 'prev' : 'next';
  else if (c && e.shiftKey && !e.altKey && k === 'n') cmd = 'newprivate';
  if (cmd) { e.preventDefault(); e.stopImmediatePropagation(); post({ t: 'key', cmd }); }
}, true);
// Every view is its own "window" to the engine, so "the active tab of this window" would be the pop-up or panel
// itself. Extensions mean the page you are looking at: answer with the tab Halo says is on screen.
const T = location.protocol === 'chrome-extension:' && window.chrome && window.chrome.tabs;
if (T && T.query) {
  const real = T.query.bind(T);
  const shown = () => { try { return JSON.parse(sessionStorage.getItem('__haloPage')) || window.__haloPage; } catch (e) { return window.__haloPage; } };
  const thisWindow = q => !!q && q.active === true && (q.currentWindow === true || q.lastFocusedWindow === true || q.windowId === -2);
  T.query = function (q, done) {
    if (!thisWindow(q)) return done ? real(q, done) : real(q);
    const answer = real({}).then(all => {
      const page = shown() || {};
      const same = all.filter(t => page.url && (t.url === page.url || t.pendingUrl === page.url));
      const tab = same.find(t => t.title === page.title) || same[same.length - 1];
      return tab ? [tab] : real(q);
    });
    if (typeof done === 'function') { answer.then(done); return; }
    return answer;
  };
}
addEventListener('keydown', e => {
  if (e.key === 'Escape' && !e.ctrlKey && !e.shiftKey && !e.altKey && !e.metaKey && !e.defaultPrevented) post({ t: 'esc' });
});
})();"#;

/// Tells a pop-up or panel page which tab is on screen (`page` is JSON: `{"url":…,"title":…}`); kept for
/// reloads of the panel.
pub fn page_js(page: &str) -> String {
    format!("window.__haloPage={page};try{{sessionStorage.setItem('__haloPage',JSON.stringify(window.__haloPage))}}catch(e){{}}")
}

/// Pop-ups only: a thin edge so the window stands out from the page behind it. A constructed style sheet is
/// used because the extension's own content security policy may forbid an inline <style>.
pub const POPUP_EDGE_JS: &str = r#"(function(){
const edge = () => { try {
  const s = new CSSStyleSheet();
  s.replaceSync('html::after{content:"";position:fixed;left:0;top:0;right:0;bottom:0;border:1px solid rgba(128,128,128,.45);pointer-events:none;z-index:2147483647;box-sizing:border-box}');
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, s];
} catch (e) {} };
if (document.readyState === 'loading') addEventListener('DOMContentLoaded', edge); else edge();
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_size_follows_chrome_limits() {
        assert_eq!(popup_size((350.0, 420.0), (1000.0, 900.0)), (350.0, 420.0));
        assert_eq!(popup_size((3.0, 2.0), (1000.0, 900.0)), (25.0, 25.0));
        assert_eq!(popup_size((2000.0, 2000.0), (1500.0, 1500.0)), (800.0, 600.0));
        // a small window wins over what the page wants
        assert_eq!(popup_size((700.0, 590.0), (500.0, 300.0)), (500.0, 300.0));
        // nonsense from the page
        assert_eq!(popup_size((f64::NAN, f64::INFINITY), (500.0, 300.0)), (25.0, 25.0));
    }

    #[test]
    fn popup_opens_left_of_its_button_inside_the_window() {
        let area = (0.0, 90.0, 1200.0, 700.0);
        // the button is on the Halo Bar: pop-up to its left, tops level
        assert_eq!(popup_origin(Some((1150.0, 200.0, 32.0, 32.0)), (300.0, 400.0), area), (842.0, 200.0));
        // too tall for the space under the button: moved up
        assert_eq!(popup_origin(Some((1150.0, 600.0, 32.0, 32.0)), (300.0, 400.0), area), (842.0, 390.0));
        // a button near the left edge: the pop-up opens to its right
        assert_eq!(popup_origin(Some((20.0, 120.0, 32.0, 32.0)), (300.0, 200.0), area), (60.0, 120.0));
        // no button: top-right corner
        assert_eq!(popup_origin(None, (300.0, 200.0), area), (892.0, 98.0));
        // never outside, even for a pop-up as big as the area
        assert_eq!(popup_origin(Some((1150.0, 200.0, 32.0, 32.0)), (1300.0, 800.0), area), (0.0, 90.0));
    }

    #[test]
    fn side_width_stays_between_the_limits() {
        assert_eq!(side_width(0.0, 900.0), SIDE_DEFAULT);
        assert_eq!(side_width(100.0, 900.0), SIDE_MIN);
        assert_eq!(side_width(5000.0, 900.0), SIDE_MAX);
        assert_eq!(side_width(500.0, 350.0), 350.0);
        assert_eq!(side_width(500.0, 100.0), SIDE_MIN);
        assert_eq!(side_width(f64::NAN, 900.0), SIDE_DEFAULT);
    }

    fn files(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn side_panel_page_comes_from_the_manifest_first() {
        assert_eq!(side_panel_page("/panel/index.html", false, &files(&["sidepanel.html"])), "panel/index.html");
        assert_eq!(side_panel_page("  side.html ", true, &[]), "side.html");
    }

    #[test]
    fn side_panel_page_is_found_by_its_name_when_the_code_chooses_it() {
        let f = files(&["popup.html", "options.html", "src/sidepanel/index.html", "sidepanel.html", "assets/sidepanel-ab12.js"]);
        assert_eq!(side_panel_page("", true, &f), "sidepanel.html");
        assert_eq!(side_panel_page("", true, &files(&["src/side_panel/index.html"])), "src/side_panel/index.html");
        assert_eq!(side_panel_page("", true, &files(&["Side-Bar.HTML"])), "Side-Bar.HTML");
        // needs the permission, and an .html page
        assert_eq!(side_panel_page("", false, &f), "");
        assert_eq!(side_panel_page("", true, &files(&["popup.html", "sidepanel.js"])), "");
    }

    #[test]
    fn measured_sizes_are_read_with_or_without_quotes() {
        assert_eq!(parse_size("\"412,300\""), Some((412.0, 300.0)));
        assert_eq!(parse_size("412,300"), Some((412.0, 300.0)));
        assert_eq!(parse_size("\"\""), None);
        assert_eq!(parse_size("null"), None);
        assert_eq!(parse_size("a,b"), None);
        assert_eq!(parse_size("-5,10"), None);
    }
}
