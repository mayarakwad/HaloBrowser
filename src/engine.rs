//! Hooks into the page engine, one set per page view:
//!
//! * Halo's own error pages: the engine's "This site can't be reached" screens are switched
//!   off and every failed load is reported to Halo, which shows its own page instead;
//! * certificate warnings, shown as a Halo page too (with an explicit "continue anyway");
//! * Halo Shield: requests to known ad, tracking, fingerprinting and mining hosts are stopped;
//! * tab muting and the page's real zoom level;
//! * Halo's own questions: a page asking for the camera, location… is shown as a bar in Halo (not the
//!   engine's pop-up), and the engine's right-click menu loses Microsoft's own extras (Share, Copilot…).
//!
//! Everything here only runs on Windows (WebView2); elsewhere the functions do nothing.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use tao::event_loop::EventLoopProxy;
use wry::WebView;

use crate::common::Ev;

/// Rules the hooks read (they run on the engine's callbacks) and the app changes.
#[derive(Default)]
pub struct Rules {
    /// Halo Shield on or off.
    pub shield: bool,
    /// Sites where the Shield is switched off.
    pub shield_off: HashSet<String>,
    /// Hosts the person chose to open despite a certificate warning (this session only).
    pub cert_ok: HashSet<String>,
    /// Hosts that just failed a certificate check, with the engine's error number.
    pub cert_seen: HashMap<String, i32>,
}

pub type SharedRules = Arc<Mutex<Rules>>;

pub fn new_rules() -> SharedRules {
    Arc::new(Mutex::new(Rules::default()))
}

#[cfg(windows)]
pub fn attach(view: &WebView, id: u32, proxy: EventLoopProxy<Ev>, rules: SharedRules) {
    use std::cell::RefCell;
    use std::rc::Rc;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{
        ContextMenuRequestedEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
        PermissionRequestedEventHandler, ProcessFailedEventHandler, ServerCertificateErrorDetectedEventHandler,
        WebResourceRequestedEventHandler, ZoomFactorChangedEventHandler, take_pwstr,
    };
    use windows::core::{BOOL, Interface, PWSTR, w};
    use wry::WebViewExtWindows;

    let wv = view.webview();

    // 1. No engine error pages: a failed load leaves a blank page and Halo shows its own.
    unsafe {
        if let Ok(settings) = wv.Settings() {
            let _ = settings.SetIsBuiltInErrorPageEnabled(false);
        }
    }

    // What each navigation was asked to open (the engine's own "source" can already be the old page).
    let wanted: Rc<RefCell<HashMap<u64, String>>> = Rc::new(RefCell::new(HashMap::new()));
    let mut token = 0i64;
    let w1 = wanted.clone();
    let starting = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            let (mut nav, mut uri) = (0u64, PWSTR::null());
            unsafe {
                let _ = args.NavigationId(&mut nav);
                if args.Uri(&mut uri).is_ok() {
                    let mut m = w1.borrow_mut();
                    if m.len() > 64 {
                        m.clear();
                    }
                    m.insert(nav, take_pwstr(uri));
                }
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = wv.add_NavigationStarting(&starting, &mut token);
    }

    // 2. Failed loads (and blank HTTP error answers).
    let (p, r, w2) = (proxy.clone(), rules.clone(), wanted.clone());
    let completed = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
        let (Some(wv), Some(args)) = (sender, args) else { return Ok(()) };
        let (mut ok, mut status, mut nav) = (BOOL::default(), COREWEBVIEW2_WEB_ERROR_STATUS::default(), 0u64);
        unsafe {
            let _ = args.IsSuccess(&mut ok);
            let _ = args.WebErrorStatus(&mut status);
            let _ = args.NavigationId(&mut nav);
        }
        let asked = w2.borrow_mut().remove(&nav);
        let url = asked.filter(|u| !u.is_empty()).unwrap_or_else(|| source(&wv));
        if ok.as_bool() {
            if let Ok(a2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                let mut code = 0i32;
                unsafe {
                    let _ = a2.HttpStatusCode(&mut code);
                }
                if code >= 400 {
                    let _ = p.send_event(Ev::HttpStatus(id, url, code));
                }
            }
            return Ok(());
        }
        // A certificate problem the engine just told us about wins over the generic status.
        let host = crate::shield::host_of(&url);
        let seen = r.lock().ok().and_then(|mut r| r.cert_seen.remove(&host));
        if let Some(f) = crate::pages::classify(seen.unwrap_or(status.0)) {
            let _ = p.send_event(Ev::NavFailed(id, url, f.kind.into(), f.code.into()));
        }
        Ok(())
    }));
    unsafe {
        let _ = wv.add_NavigationCompleted(&completed, &mut token);
    }

    // 3. A page that crashed.
    let p = proxy.clone();
    let failed = ProcessFailedEventHandler::create(Box::new(move |sender, args| {
        let (Some(wv), Some(args)) = (sender, args) else { return Ok(()) };
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        unsafe {
            let _ = args.ProcessFailedKind(&mut kind);
        }
        if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
            let _ = p.send_event(Ev::NavFailed(id, source(&wv), "crash".into(), "RENDER_PROCESS_GONE".into()));
        }
        Ok(())
    }));
    unsafe {
        let _ = wv.add_ProcessFailed(&failed, &mut token);
    }

    // 4. Certificate problems: stop the load and let Halo explain, unless the person chose to continue.
    if let Ok(wv14) = wv.cast::<ICoreWebView2_14>() {
        let r = rules.clone();
        let cert = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut uri, mut status) = (PWSTR::null(), COREWEBVIEW2_WEB_ERROR_STATUS::default());
            unsafe {
                let _ = args.RequestUri(&mut uri);
                let _ = args.ErrorStatus(&mut status);
            }
            let host = crate::shield::host_of(&take_pwstr(uri));
            let allowed = r.lock().map(|r| r.cert_ok.contains(&host)).unwrap_or(false);
            unsafe {
                if allowed {
                    let _ = args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW);
                } else {
                    if let Ok(mut r) = r.lock() {
                        r.cert_seen.insert(host, status.0);
                    }
                    let _ = args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL);
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv14.add_ServerCertificateErrorDetected(&cert, &mut token);
        }
    }

    // 5. Halo Shield: one filter per listed host; the handler decides (first-party and exceptions pass).
    if let Ok(env) = wv.cast::<ICoreWebView2_2>().and_then(|w| unsafe { w.Environment() }) {
        let (p, r) = (proxy.clone(), rules.clone());
        let shield = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
            let (Some(wv), Some(args)) = (sender, args) else { return Ok(()) };
            let on = r.lock().map(|r| r.shield).unwrap_or(false);
            if !on {
                return Ok(());
            }
            let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            unsafe {
                let _ = args.ResourceContext(&mut ctx);
            }
            // Pages themselves (also those in frames) are never refused: only what they pull in.
            if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                return Ok(());
            }
            let uri = unsafe {
                let req = args.Request()?;
                let mut s = PWSTR::null();
                req.Uri(&mut s)?;
                take_pwstr(s)
            };
            let host = crate::shield::host_of(&uri);
            let Some(kind) = crate::shield::lookup(&host) else { return Ok(()) };
            let page = crate::shield::host_of(&source(&wv));
            let first_party = !page.is_empty() && (crate::shield::same_site(&host, &page) || crate::shield::same_site(&page, &host));
            let excepted = r.lock().map(|r| r.shield_off.iter().any(|s| crate::shield::same_site(&page, s))).unwrap_or(false);
            if first_party || excepted {
                return Ok(());
            }
            unsafe {
                let resp = env.CreateWebResourceResponse(None::<&windows::Win32::System::Com::IStream>, 403, w!("Blocked by Halo Shield"), w!(""))?;
                args.SetResponse(&resp)?;
            }
            let _ = p.send_event(Ev::Shielded(id, kind.index() as u8));
            Ok(())
        }));
        unsafe {
            for pat in crate::shield::patterns() {
                let wide: Vec<u16> = pat.encode_utf16().chain(std::iter::once(0)).collect();
                let _ = wv.AddWebResourceRequestedFilter(windows::core::PCWSTR(wide.as_ptr()), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
            }
            let _ = wv.add_WebResourceRequested(&shield, &mut token);
        }
    }

    // 6. The page's real zoom level (Ctrl+wheel, Ctrl+plus/minus), so the address bar can show it.
    let p = proxy.clone();
    let zoom = ZoomFactorChangedEventHandler::create(Box::new(move |ctrl, _| {
        if let Some(c) = ctrl {
            let mut z = 1.0f64;
            unsafe {
                let _ = c.ZoomFactor(&mut z);
            }
            let _ = p.send_event(Ev::Zoomed(id, z));
        }
        Ok(())
    }));
    unsafe {
        let _ = view.controller().add_ZoomFactorChanged(&zoom, &mut token);
    }

    // 7. A page asks for a permission (camera, microphone, location…) and the person's settings say "ask":
    //    Halo shows its own bar instead of the engine's pop-up. The answer is held until the person decides.
    let p = proxy;
    let ask = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        // "Allow" or "Block" in Settings was already applied: only an open question is left.
        let mut state = COREWEBVIEW2_PERMISSION_STATE::default();
        unsafe { args.State(&mut state)? };
        if state != COREWEBVIEW2_PERMISSION_STATE_DEFAULT {
            return Ok(());
        }
        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
        unsafe { args.PermissionKind(&mut kind)? };
        // Kinds Halo has no words for keep the engine's own pop-up.
        let Some(what) = permission_words(kind) else { return Ok(()) };
        let uri = unsafe {
            let mut s = PWSTR::null();
            args.Uri(&mut s)?;
            take_pwstr(s)
        };
        let site = crate::shield::host_of(&uri);
        let deferral = unsafe { args.GetDeferral()? };
        let n = NEXT_ASK.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        ASKS.with(|a| a.borrow_mut().insert(n, (args.clone(), deferral)));
        let _ = p.send_event(Ev::PermAsk(id, n, site, what.into()));
        Ok(())
    }));
    unsafe {
        let _ = wv.add_PermissionRequested(&ask, &mut token);
    }

    // 8. The right-click menu keeps its ordinary items; Microsoft's own extras are taken out.
    if let Ok(wv11) = wv.cast::<ICoreWebView2_11>() {
        let menu = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            unsafe {
                let items = args.MenuItems()?;
                let mut n = 0u32;
                items.Count(&mut n)?;
                for i in (0..n).rev() {
                    let item = items.GetValueAtIndex(i)?;
                    let (mut name, mut label) = (PWSTR::null(), PWSTR::null());
                    item.Name(&mut name)?;
                    item.Label(&mut label)?;
                    if crate::pages::is_foreign_menu_item(&take_pwstr(name), &take_pwstr(label)) {
                        items.RemoveValueAtIndex(i)?;
                    }
                }
                // no separator left at an end or twice in a row
                items.Count(&mut n)?;
                let mut seps = Vec::new();
                for i in 0..n {
                    let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND::default();
                    items.GetValueAtIndex(i)?.Kind(&mut kind)?;
                    seps.push(kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR);
                }
                for i in crate::pages::separators_to_drop(&seps) {
                    items.RemoveValueAtIndex(i as u32)?;
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv11.add_ContextMenuRequested(&menu, &mut token);
        }
    }
}

// Permission questions waiting for the person (engine objects, so they stay on the window's thread).
#[cfg(windows)]
thread_local! {
    static ASKS: std::cell::RefCell<HashMap<u64, (
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PermissionRequestedEventArgs,
        webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral,
    )>> = std::cell::RefCell::new(HashMap::new());
}
#[cfg(windows)]
static NEXT_ASK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// What a page is asking for, in plain words after "wants to".
#[cfg(windows)]
fn permission_words(kind: webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PERMISSION_KIND) -> Option<&'static str> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    Some(match kind {
        COREWEBVIEW2_PERMISSION_KIND_CAMERA => "use your camera",
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "use your microphone",
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "know your location",
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "show notifications",
        COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS => "use your motion and light sensors",
        COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS => "download several files",
        COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE => "change files and folders on your computer",
        COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES => "use your MIDI devices",
        COREWEBVIEW2_PERMISSION_KIND_LOCAL_FONTS => "see the fonts installed on your computer",
        COREWEBVIEW2_PERMISSION_KIND_WINDOW_MANAGEMENT => "see and place windows on all your screens",
        _ => return None,
    })
}

/// The person answered a permission bar (or the page went away): let the page know.
#[cfg(windows)]
pub fn answer_permission(id: u64, allow: bool, remember: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::Interface;
    let Some((args, deferral)) = ASKS.with(|a| a.borrow_mut().remove(&id)) else { return };
    unsafe {
        let _ = args.SetState(if allow { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY });
        if !remember {
            if let Ok(a3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                let _ = a3.SetSavesInProfile(false);
            }
        }
        let _ = deferral.Complete();
    }
}

#[cfg(not(windows))]
pub fn answer_permission(_id: u64, _allow: bool, _remember: bool) {}

#[cfg(not(windows))]
pub fn attach(_view: &WebView, _id: u32, _proxy: EventLoopProxy<Ev>, _rules: SharedRules) {}

/// Extra hooks for an extension's pop-up or side panel (on top of `attach`): the page closing itself
/// (`window.close()`), and for a pop-up the keyboard focus going elsewhere, which closes it.
#[cfg(windows)]
pub fn attach_panel(view: &WebView, token: u64, blur_closes: bool, proxy: EventLoopProxy<Ev>) {
    use webview2_com::{FocusChangedEventHandler, WindowCloseRequestedEventHandler};
    use wry::WebViewExtWindows;
    let mut t = 0i64;
    let p = proxy.clone();
    let close = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
        let _ = p.send_event(Ev::PanelGone(token));
        Ok(())
    }));
    unsafe {
        let _ = view.webview().add_WindowCloseRequested(&close, &mut t);
    }
    if blur_closes {
        let lost = FocusChangedEventHandler::create(Box::new(move |_, _| {
            let _ = proxy.send_event(Ev::PanelBlur(token));
            Ok(())
        }));
        unsafe {
            let _ = view.controller().add_LostFocus(&lost, &mut t);
        }
    }
}

#[cfg(not(windows))]
pub fn attach_panel(_view: &WebView, _token: u64, _blur_closes: bool, _proxy: EventLoopProxy<Ev>) {}

#[cfg(windows)]
fn source(wv: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2) -> String {
    let mut p = windows::core::PWSTR::null();
    unsafe {
        if wv.Source(&mut p).is_ok() { webview2_com::take_pwstr(p) } else { String::new() }
    }
}

/// Mute or unmute the sound of one page view. False when the engine can't.
#[cfg(windows)]
pub fn set_muted(view: &WebView, muted: bool) -> bool {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows::core::Interface;
    use wry::WebViewExtWindows;
    match view.webview().cast::<ICoreWebView2_8>() {
        Ok(w) => unsafe { w.SetIsMuted(muted).is_ok() },
        Err(_) => false,
    }
}

#[cfg(not(windows))]
pub fn set_muted(_view: &WebView, _muted: bool) -> bool {
    false
}
