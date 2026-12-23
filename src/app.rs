//! The browser's tabs, page views and the frame's state.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::common::*;
use crate::store::{Page, SessionTab, Settings, Store};
use serde_json::{Value, json};
use wry::dpi::{LogicalPosition, LogicalSize as WLogicalSize};
use wry::{NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, Rect, WebView, WebViewBuilder};

impl App {
    pub fn index(&self, id: u32) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    pub fn content_bounds(&self) -> Rect {
        let (x, y, w, h) = self.rect;
        Rect {
            position: LogicalPosition::new(x, y).into(),
            size: WLogicalSize::new(w.max(1.0), h.max(1.0)).into(),
        }
    }

    /// Colour shown before a page paints: the theme's shade for our own pages
    /// (so a new tab never flashes white), white for websites (as Chromium).
    pub fn page_bg(&self, url: &str) -> wry::RGBA {
        if !is_internal(url) {
            return (255, 255, 255, 255);
        }
        backdrop(&self.store.settings, self.sys_dark)
    }

    pub fn build_view(&mut self, id: u32, url: &str, visible: bool, focus: bool) -> Option<WebView> {
        let (p1, p2, p3, p4, p5) =
            (self.proxy.clone(), self.proxy.clone(), self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let (sh1, sh2, sh3) = (self.shared.clone(), self.shared.clone(), self.shared.clone());
        let bounds = self.content_bounds();
        let bg = self.page_bg(url);
        let s = self.store.settings.clone();
        let boot = self.boot.clone();
        let mut builder = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_url(url)
            .with_background_color(bg)
            .with_bounds(bounds)
            .with_visible(visible)
            .with_focused(focus)
            .with_hotkeys_zoom(true)
            .with_clipboard(true)
            .with_autoplay(s.autoplay)
            .with_general_autofill_enabled(s.autofill)
            .with_initialization_script(CONTENT_JS)
            .with_custom_protocol("halo".into(), protocol(self.shared.clone()))
            .with_ipc_handler(move |req| {
                let _ = p1.send_event(Ev::Content(id, req.body().clone()));
            })
            .with_document_title_changed_handler(move |t| {
                let _ = p2.send_event(Ev::Title(id, t));
            })
            .with_navigation_handler(move |u| {
                // chrome:// and edge:// addresses open Halo's own pages instead.
                if let Some(target) = crate::pages::internal_target(&u) {
                    let _ = p3.send_event(Ev::GoInternal(id, target));
                    return false;
                }
                let https_only = sh1.lock().map(|s| s.settings.https_only).unwrap_or(false);
                if https_only {
                    if let Some(up) = https_upgrade(&u) {
                        let _ = p3.send_event(Ev::Upgrade(id, up));
                        return false;
                    }
                }
                let _ = p3.send_event(Ev::Nav(id, u));
                true
            })
            .with_on_page_load_handler(move |e, u| {
                let _ = p4.send_event(match e {
                    PageLoadEvent::Started => Ev::Nav(id, u),
                    PageLoadEvent::Finished => Ev::Loaded(id, u),
                });
            })
            .with_new_window_req_handler(move |u, f| {
                // Sized pop-ups (sign-in windows) keep their own window unless blocked;
                // links that open a new window become tabs.
                if f.size.is_some() {
                    let block = sh2.lock().map(|s| s.settings.block_popups).unwrap_or(false);
                    return if block { NewWindowResponse::Deny } else { NewWindowResponse::Allow };
                }
                let _ = p5.send_event(Ev::NewWindow(u));
                NewWindowResponse::Deny
            })
            .with_permission_handler(move |kind| {
                let s = match sh3.lock() {
                    Ok(s) => s.settings.clone(),
                    Err(_) => return PermissionResponse::Default,
                };
                let choice = match kind {
                    PermissionKind::Camera => s.perm_camera,
                    PermissionKind::Microphone => s.perm_microphone,
                    PermissionKind::Geolocation => s.perm_location,
                    PermissionKind::Notifications => s.perm_notifications,
                    PermissionKind::ClipboardRead => s.perm_clipboard,
                    PermissionKind::AutomaticDownloads => s.perm_downloads,
                    _ => "ask".into(),
                };
                match choice.as_str() {
                    "allow" => PermissionResponse::Allow,
                    "block" => PermissionResponse::Deny,
                    _ => PermissionResponse::Default,
                }
            });
        builder = downloads_to_halo(builder, self.shared.clone(), self.proxy.clone());
        if !s.javascript {
            builder = builder.with_javascript_disabled();
        }
        if !s.user_agent.trim().is_empty() {
            builder = builder.with_user_agent(s.user_agent.trim());
        }
        let builder = engine_options(builder, &boot);
        match builder.build_as_child(&self.window) {
            Ok(v) => {
                crate::dlwatch::watch(&v, self.proxy.clone(), self.dl_ops.clone());
                crate::engine::attach(&v, id, self.proxy.clone(), self.rules.clone());
                Some(v)
            }
            Err(e) => {
                eprintln!("could not open the page: {e}");
                None
            }
        }
    }

    // ---------- extension pop-ups and side panels ----------

    /// A page view for an extension's pop-up or side panel: the same engine profile as the tabs, so the
    /// extension is there, but with no tab behind it.
    fn build_panel_view(&mut self, url: &str, bounds: Rect, popup: bool, token: u64) -> Option<WebView> {
        let (p1, p2, p3) = (self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let boot = self.boot.clone();
        let edge = if popup { crate::panel::POPUP_EDGE_JS } else { "" };
        let init = format!("{}\n{}\n{edge}", crate::panel::page_js(&self.shown_page()), crate::panel::PANEL_JS);
        let builder = WebViewBuilder::new_with_web_context(&mut self.ctx)
            .with_url(url)
            .with_background_color((255, 255, 255, 255))
            .with_bounds(bounds)
            // a pop-up renders out of sight while it is measured; a side panel waits for its place
            .with_visible(popup)
            .with_focused(false)
            .with_hotkeys_zoom(!popup)
            .with_clipboard(true)
            .with_initialization_script(init)
            .with_ipc_handler(move |req| {
                let _ = p1.send_event(Ev::PanelMsg(token, req.body().clone()));
            })
            .with_navigation_handler(move |u| {
                // links that leave the extension open as tabs, not inside its little window
                if u.starts_with("http://") || u.starts_with("https://") {
                    let _ = p2.send_event(Ev::NewWindow(u));
                    return false;
                }
                true
            })
            .with_new_window_req_handler(move |u, f| {
                if f.size.is_some() {
                    return NewWindowResponse::Allow;
                }
                let _ = p3.send_event(Ev::NewWindow(u));
                NewWindowResponse::Deny
            });
        let builder = downloads_to_halo(builder, self.shared.clone(), self.proxy.clone());
        match engine_options(builder, &boot).build_as_child(&self.window) {
            Ok(v) => {
                crate::dlwatch::watch(&v, self.proxy.clone(), self.dl_ops.clone());
                crate::engine::attach(&v, PANEL_TAB, self.proxy.clone(), self.rules.clone());
                crate::engine::attach_panel(&v, token, popup, self.proxy.clone());
                Some(v)
            }
            Err(e) => {
                eprintln!("could not open the extension's window: {e}");
                None
            }
        }
    }

    /// The tab on screen, as JSON for the pages in pop-ups and panels.
    fn shown_page(&self) -> String {
        let t = self.index(self.active).map(|i| &self.tabs[i]);
        json!({ "url": t.map(|t| t.url.as_str()).unwrap_or(""), "title": t.map(|t| t.title.as_str()).unwrap_or("") }).to_string()
    }

    /// Keep the side panel told which tab is on screen.
    pub fn side_follow(&mut self) {
        if self.side.is_none() {
            return;
        }
        let now = self.shown_page();
        if let Some(s) = &mut self.side {
            if s.told != now {
                let _ = s.view.evaluate_script(&crate::panel::page_js(&now));
                s.told = now;
            }
        }
    }

    fn window_size(&self) -> (f64, f64) {
        let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor());
        (s.width, s.height)
    }

    /// Where a pop-up may be: the window below the toolbar.
    fn popup_area(&self) -> (f64, f64, f64, f64) {
        let (w, h) = self.window_size();
        let top = self.rect.1.max(0.0);
        (crate::panel::GAP, top, (w - 2.0 * crate::panel::GAP).max(1.0), (h - top - crate::panel::GAP).max(1.0))
    }

    /// Move the pop-up to its place (or, while it is still being measured, keep it out of sight).
    fn place_popup(&self) {
        let area = self.popup_area();
        let Some(p) = &self.popup else { return };
        let (x, y) = if p.shown { crate::panel::popup_origin(p.anchor, p.size, area) } else { (-20000.0, 0.0) };
        let _ = p.view.set_bounds(Rect {
            position: LogicalPosition::new(x, y).into(),
            size: WLogicalSize::new(p.size.0, p.size.1).into(),
        });
    }

    pub fn open_popup(&mut self, ext: &str, page: &str, anchor: Option<(f64, f64, f64, f64)>) {
        self.close_popup(false);
        let token = self.next_panel;
        self.next_panel += 1;
        let size = (380.0, 420.0);
        let off = Rect { position: LogicalPosition::new(-20000.0, 0.0).into(), size: WLogicalSize::new(size.0, size.1).into() };
        let url = format!("chrome-extension://{ext}/{page}");
        let Some(view) = self.build_panel_view(&url, off, true, token) else {
            self.toast("Couldn't open that extension's window");
            return;
        };
        let now = Instant::now();
        self.popup = Some(Popup {
            token,
            ext: ext.to_string(),
            view,
            anchor,
            size,
            shown: false,
            opened: now,
            shown_at: now,
            last_tick: now,
            measuring: false,
            stable: 0,
        });
        self.push();
    }

    /// `refocus`: give the keyboard back to the page (not when the focus already went somewhere else).
    pub fn close_popup(&mut self, refocus: bool) {
        let Some(p) = self.popup.take() else { return };
        self.popup_closed = Some((p.ext.clone(), Instant::now()));
        drop(p);
        if refocus {
            if let Some(v) = self.active_view() {
                let _ = v.focus();
            }
        }
        self.push();
    }

    /// Ask the open pop-up how big its content is (often while it loads, less often afterwards).
    pub fn popup_tick(&mut self) {
        let proxy = self.proxy.clone();
        let Some(p) = &mut self.popup else { return };
        let every = if p.opened.elapsed() < Duration::from_secs(3) { 90 } else { 400 };
        let since = p.last_tick.elapsed();
        // one question at a time; one that was never answered is given up after two seconds
        if since < Duration::from_millis(every) || (p.measuring && since < Duration::from_secs(2)) {
            return;
        }
        p.last_tick = Instant::now();
        p.measuring = true;
        let token = p.token;
        let asked = p.view.evaluate_script_with_callback(crate::panel::MEASURE_JS, move |r| {
            let (w, h) = crate::panel::parse_size(&r).unwrap_or((0.0, 0.0));
            let _ = proxy.send_event(Ev::PopupSize(token, w, h));
        });
        if asked.is_err() {
            p.measuring = false;
        }
    }

    pub fn popup_measured(&mut self, token: u64, w: f64, h: f64) {
        let area = self.popup_area();
        let Some(p) = &mut self.popup else { return };
        if p.token != token {
            return;
        }
        p.measuring = false;
        let mut changed = false;
        let known = w >= 1.0 && h >= 1.0;
        if known {
            let size = crate::panel::popup_size((w, h), (area.2, area.3));
            changed = (size.0 - p.size.0).abs() >= 1.0 || (size.1 - p.size.1).abs() >= 1.0;
            if changed {
                p.size = size;
                p.stable = 0;
            } else {
                p.stable += 1;
            }
        }
        // shown once the size holds still, or after a moment whatever it says
        let show = !p.shown && ((known && p.stable >= 1) || p.opened.elapsed() >= Duration::from_millis(1500));
        if show {
            p.shown = true;
            p.shown_at = Instant::now();
        }
        if changed || show {
            self.place_popup();
        }
        if show {
            if let Some(p) = &self.popup {
                let _ = p.view.focus();
            }
        }
    }

    /// Open an extension's side panel; pressed again for the same extension, close it.
    pub fn toggle_side_panel(&mut self, ext: &str, page: &str, name: &str) {
        self.close_popup(false);
        if self.side.as_ref().is_some_and(|s| s.ext == ext) {
            self.close_side_panel();
            return;
        }
        self.side = None;
        let token = self.next_panel;
        self.next_panel += 1;
        let hidden = Rect { position: LogicalPosition::new(-20000.0, 0.0).into(), size: WLogicalSize::new(400.0, 600.0).into() };
        let url = format!("chrome-extension://{ext}/{page}");
        let Some(view) = self.build_panel_view(&url, hidden, false, token) else {
            self.toast("Couldn't open that extension's side panel");
            self.push();
            return;
        };
        self.side = Some(SidePanel {
            token,
            ext: ext.to_string(),
            name: name.to_string(),
            page: page.to_string(),
            view,
            told: String::new(),
            want_focus: true,
            visible: false,
        });
        self.push();
        self.layout_side();
    }

    pub fn close_side_panel(&mut self) {
        if self.side.take().is_none() {
            return;
        }
        if let Some(v) = self.active_view() {
            let _ = v.focus();
        }
        self.push();
    }

    /// Put the side panel where the frame made room for it (no room: hidden, as in focus mode).
    pub fn layout_side(&mut self) {
        let (x, y, w, h) = self.side_rect;
        let Some(s) = &mut self.side else { return };
        if w < 2.0 || h < 2.0 {
            if s.visible {
                let _ = s.view.set_visible(false);
                s.visible = false;
            }
            return;
        }
        let _ = s.view.set_bounds(Rect { position: LogicalPosition::new(x, y).into(), size: WLogicalSize::new(w, h).into() });
        if !s.visible {
            let _ = s.view.set_visible(true);
            s.visible = true;
        }
        if s.want_focus {
            let _ = s.view.focus();
            s.want_focus = false;
        }
    }

    /// Close the pop-up and side panel of extensions that were removed or switched off.
    pub fn close_orphan_panels(&mut self) {
        let on: Vec<String> = self.store.extensions.iter().filter(|e| e.enabled).map(|e| e.id.clone()).collect();
        if self.popup.as_ref().is_some_and(|p| !on.contains(&p.ext)) {
            self.close_popup(true);
        }
        if self.side.as_ref().is_some_and(|p| !on.contains(&p.ext)) {
            self.close_side_panel();
        }
    }

    pub fn extensions_json(&self) -> Value {
        Value::Array(
            self.store
                .extensions
                .iter()
                .map(|e| {
                    json!({
                        "id": e.id, "name": e.name, "version": e.version, "description": e.description,
                        "enabled": e.enabled, "popup": !e.popup.is_empty(), "options": !e.options.is_empty(),
                        "icon": !e.icon.is_empty(), "store_id": e.store_id, "pinned": e.pinned,
                        "side_panel": !e.side_panel.is_empty(),
                    })
                })
                .collect(),
        )
    }

    pub fn push(&self) {
        if !self.ui_ready {
            return;
        }
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id, "title": t.title, "url": t.url, "loading": t.loading, "icon": t.icon,
                    "pinned": t.pinned, "media": t.media, "asleep": t.view.is_none() && t.id != self.active,
                    "zoom": t.zoom, "muted": t.muted, "readable": t.readable, "blocked": t.blocked, "tint": t.tint,
                })
            })
            .collect();
        let active_downloads = self.store.downloads.iter().filter(|d| d.state == "downloading").count();
        let (engine_name, _) = engine(&self.store.settings);
        let state = json!({
            "tabs": tabs, "active": self.active,
            "settings": self.store.settings, "bookmarks": self.store.bookmarks,
            "engine_name": engine_name,
            "downloads_active": active_downloads,
            "downloads_total": self.store.downloads.len(),
            "extensions": self.extensions_json(),
            "installing": self.installing,
            "account": crate::account::public(&self.store.account),
            "sys_dark": self.sys_dark,
            "shield": {
                "on": self.store.settings.shield,
                "total": self.store.shield_total,
                "kinds": self.store.shield_kinds,
                "week": self.store.shield_week(now_secs()),
                "off_sites": self.store.shield_off,
            },
            "recent_downloads": self.store.downloads.iter().take(12).map(|d| json!({
                "id": d.id, "file": d.file, "state": d.state, "bytes": d.bytes, "total": d.total, "error": d.error,
            })).collect::<Vec<Value>>(),
            "version": VERSION,
            "private": crate::private::on(),
            "popup": self.popup.as_ref().map(|p| p.ext.clone()),
            "side": self.side.as_ref().map(|p| json!({
                "ext": p.ext, "name": p.name,
                "icon": self.store.extensions.iter().any(|e| e.id == p.ext && !e.icon.is_empty()),
            })),
            "ext_confirm": self.pending_ext.first().map(|p| json!({
                "name": p.name, "version": p.version, "description": p.description, "icon": p.icon.is_some(),
                "lines": p.perms.lines, "broad": p.perms.broad, "update": p.update, "more": self.pending_ext.len() - 1,
                "store": !p.store_id.is_empty(),
            })),
            "perm_asks": self.perm_asks.iter().map(|a| json!({"id": a.id, "tab": a.tab, "site": a.site, "what": a.what})).collect::<Vec<Value>>(),
        });
        let _ = self.ui.evaluate_script(&format!("window.halo&&halo.update({state})"));
        self.push_pages();
    }

    /// State for our own Settings page (when one is open).
    pub fn push_pages(&self) {
        let pages: Vec<&Tab> = self.tabs.iter().filter(|t| t.url.starts_with(SETTINGS) && t.view.is_some()).collect();
        if pages.is_empty() {
            return;
        }
        let engines: Vec<Value> = ENGINES.iter().map(|e| json!({"id": e.0, "name": e.1})).collect();
        let state = json!({
            "settings": self.store.settings,
            "boot": {
                "hardware_acceleration": self.boot.hardware_acceleration,
                "proxy": self.boot.proxy,
                "extensions_enabled": self.boot.extensions_enabled,
                "safe_downloads": self.boot.safe_downloads,
            },
            "engines": engines,
            "downloads": self.store.downloads,
            "extensions": self.extensions_json(),
            "installing": self.installing,
            "ext_error": self.ext_error,
            "bookmarks": self.store.bookmarks.len(),
            "history": self.store.history.len(),
            "private": crate::private::on(),
            "shield_total": self.store.shield_total,
            "shield_kinds": self.store.shield_kinds,
            "shield_off": self.store.shield_off,
            "sys_dark": self.sys_dark,
            "version": VERSION,
            "data_dir": self.dir.display().to_string(),
            "default_download_dir": default_download_dir().display().to_string(),
            "installed": installed(),
            "account": crate::account::public(&self.store.account),
            "has_local": self.store.local_account.is_some(),
            "google": crate::account::google_configured(),
            "account_wait": self.account_wait,
            "account_error": self.account_error,
        });
        let js = format!("window.haloPage&&haloPage.update({state})");
        for t in pages {
            if let Some(v) = &t.view {
                let _ = v.evaluate_script(&js);
            }
        }
    }

    pub fn toast(&self, msg: &str) {
        let _ = self.ui.evaluate_script(&format!("window.halo&&halo.toast({})", Value::String(msg.to_string())));
    }

    pub fn refresh_shared(&self) {
        let (name, url) = engine(&self.store.settings);
        let data = json!({
            "settings": self.store.settings, "shortcuts": self.store.shortcuts(),
            "engine_name": name, "search_url": url, "private": crate::private::on(),
        });
        let mut s = self.shared.lock().unwrap();
        s.newtab_json = data.to_string();
        s.bg_mime = self.store.settings.bg_mime.clone();
        s.settings = self.store.settings.clone();
        s.ext_icons = self
            .store
            .extensions
            .iter()
            .filter(|e| !e.icon.is_empty())
            .map(|e| (e.id.clone(), PathBuf::from(&e.folder).join(&e.icon)))
            .collect();
        // the extension in "Add this extension?" is not added yet: its icon is served as "pending"
        if let Some(p) = self.pending_ext.first().and_then(|p| p.icon.clone()) {
            s.ext_icons.insert("pending".into(), p);
        }
    }

    pub fn refresh_newtabs(&self) {
        self.refresh_shared();
        for t in &self.tabs {
            if t.url.starts_with(NEWTAB) {
                if let Some(v) = &t.view {
                    let _ = v.evaluate_script("window.haloRefresh&&haloRefresh()");
                }
            }
        }
    }

    pub fn update_title(&self) {
        let t = self.index(self.active).map(|i| &self.tabs[i]);
        let brand = if crate::private::on() { "Halo (private)" } else { "Halo" };
        let title = match t {
            Some(t) if !t.title.is_empty() && !t.url.starts_with(NEWTAB) => format!("{} - {brand}", t.title),
            _ => brand.into(),
        };
        self.window.set_title(&title);
    }

    pub fn activate(&mut self, id: u32, focus: bool) {
        let Some(idx) = self.index(id) else { return };
        self.close_popup(false);
        self.active = id;
        for t in &self.tabs {
            if t.id != id {
                if let Some(v) = &t.view {
                    let _ = v.set_visible(false);
                }
            }
        }
        let show = !self.overlay;
        let focus = focus && !self.shot;
        if self.tabs[idx].view.is_none() {
            let url = self.tabs[idx].url.clone();
            let v = self.build_view(id, &url, show, focus);
            let t = &mut self.tabs[idx];
            t.view = v;
            t.loading = true;
            if t.zoom != 1.0 {
                if let Some(v) = &t.view {
                    let _ = v.zoom(t.zoom);
                }
            }
            if t.muted {
                if let Some(v) = &t.view {
                    crate::engine::set_muted(v, true);
                }
            }
        } else if let Some(v) = &self.tabs[idx].view {
            let _ = v.set_bounds(self.content_bounds());
            let _ = v.set_visible(show);
            if focus {
                let _ = v.focus();
            }
        }
        self.tabs[idx].last_active = Instant::now();
        self.update_title();
        self.push();
        self.dirty = true;
    }

    pub fn new_tab(&mut self, url: &str, activate: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let pos = if self.store.settings.new_tab_position == "end" {
            self.tabs.len()
        } else {
            self.index(self.active).map(|i| i + 1).unwrap_or(self.tabs.len())
        };
        let zoom = self.store.settings.default_zoom.clamp(0.25, 5.0);
        self.tabs.insert(pos, Tab::new(id, url, "", false, zoom));
        if activate {
            self.activate(id, true);
        } else {
            let v = self.build_view(id, url, false, false);
            let i = self.index(id).unwrap();
            if let Some(v) = &v {
                if zoom != 1.0 {
                    let _ = v.zoom(zoom);
                }
            }
            self.tabs[i].view = v;
            self.tabs[i].loading = true;
            self.push();
        }
        self.dirty = true;
        id
    }

    pub fn close_tab(&mut self, id: u32) {
        let Some(i) = self.index(id) else { return };
        self.perm_drop(id);
        let t = self.tabs.remove(i);
        if let Some(real) = crate::pages::failed_url(&t.url) {
            self.closed.push(SessionTab { url: real, title: String::new(), pinned: t.pinned });
        } else if !is_internal(&t.url) {
            self.closed.push(SessionTab { url: t.url.clone(), title: t.title.clone(), pinned: t.pinned });
            if self.closed.len() > 25 {
                self.closed.remove(0);
            }
        }
        drop(t);
        if self.tabs.is_empty() {
            if self.store.settings.close_with_last_tab {
                self.quit = true;
            } else {
                self.new_tab(NEWTAB, true);
            }
            return;
        }
        if self.active == id {
            let next = self.tabs[i.min(self.tabs.len() - 1)].id;
            self.activate(next, true);
        } else {
            self.push();
        }
        self.dirty = true;
    }

    pub fn navigate(&mut self, text: &str, in_new_tab: bool) {
        let url = resolve(&self.store.settings, text);
        self.open_url(&url, in_new_tab);
    }

    pub fn open_url(&mut self, url: &str, in_new_tab: bool) {
        // halo://history and halo://bookmarks open their panel on the Halo Bar.
        if url == HISTORY_URL || url == BOOKMARKS_URL {
            self.ui_cmd(if url == HISTORY_URL { "history" } else { "bookmarks" });
            return;
        }
        if in_new_tab {
            self.new_tab(url, true);
            return;
        }
        let Some(i) = self.index(self.active) else {
            self.new_tab(url, true);
            return;
        };
        self.tabs[i].url = url.to_string();
        self.tabs[i].loading = true;
        if let Some(v) = &self.tabs[i].view {
            let _ = v.load_url(url);
            if !self.shot {
                let _ = v.focus();
            }
        } else {
            self.activate(self.active, true);
        }
        self.push();
    }

    /// Open (or switch to) the Settings page at a section.
    pub fn open_settings(&mut self, section: &str) {
        let url = if section.is_empty() { SETTINGS.to_string() } else { format!("{SETTINGS}#{section}") };
        if let Some(t) = self.tabs.iter().find(|t| t.url.starts_with(SETTINGS)) {
            let id = t.id;
            self.activate(id, true);
            if let Some(i) = self.index(id) {
                if let Some(v) = &self.tabs[i].view {
                    let _ = v.evaluate_script(&format!(
                        "window.haloPage&&haloPage.go({})",
                        Value::String(section.into())
                    ));
                }
            }
        } else {
            self.new_tab(&url, true);
        }
    }

    pub fn home(&mut self) {
        let h = self.store.settings.home_url.trim().to_string();
        let url = if h.is_empty() { NEWTAB.to_string() } else { resolve(&self.store.settings, &h) };
        self.open_url(&url, false);
    }

    pub fn active_view(&self) -> Option<&WebView> {
        self.index(self.active).and_then(|i| self.tabs[i].view.as_ref())
    }

    pub fn focus_address(&self) {
        let _ = self.ui.focus();
        let _ = self.ui.evaluate_script("window.halo&&halo.cmd('focus')");
    }

    pub fn ui_cmd(&self, c: &str) {
        let _ = self.ui.focus();
        let _ = self.ui.evaluate_script(&format!("window.halo&&halo.cmd('{c}')"));
    }

    pub fn set_overlay(&mut self, on: bool) {
        self.overlay = on;
        if let Some(v) = self.active_view() {
            let _ = v.set_visible(!on);
            if !on && !self.shot {
                let _ = v.focus();
            }
        }
    }

    pub fn layout_views(&self) {
        let b = self.content_bounds();
        for t in &self.tabs {
            if let Some(v) = &t.view {
                let _ = v.set_bounds(b);
            }
        }
    }

    pub fn set_setting(&mut self, key: &str, value: Value) {
        let mut cur = serde_json::to_value(&self.store.settings).unwrap_or(json!({}));
        if let Some(obj) = cur.as_object_mut() {
            if obj.contains_key(key) {
                obj.insert(key.to_string(), value);
            }
        }
        if let Ok(s) = serde_json::from_value::<Settings>(cur) {
            self.store.settings = s;
        }
        let st = &mut self.store.settings;
        st.bg_dim = st.bg_dim.clamp(0.0, 0.7);
        st.default_zoom = st.default_zoom.clamp(0.25, 5.0);
        st.side_width = crate::panel::side_width(st.side_width, f64::MAX);
        if st.ui_style != "glass" {
            st.ui_style = "minimal".into();
        }
        if st.layout != "horizontal" {
            st.layout = "vertical".into();
        }
        self.dirty = true;
        self.sync_rules();
        self.push();
        self.refresh_newtabs();
    }

    /// Hand the Shield settings to the engine hooks.
    pub fn sync_rules(&self) {
        if let Ok(mut r) = self.rules.lock() {
            r.shield = self.store.settings.shield;
            r.shield_off = self.store.shield_off.iter().cloned().collect();
        }
    }

    pub fn set_background(&mut self, data_url: &str) {
        use base64::Engine;
        let Some((head, b64)) = data_url.split_once(',') else { return };
        let mime = head.trim_start_matches("data:").split(';').next().unwrap_or("image/jpeg").to_string();
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else { return };
        if std::fs::write(Store::bg_path(&self.dir), bytes).is_err() {
            return;
        }
        let st = &mut self.store.settings;
        st.custom_bg = true;
        st.bg_mime = mime;
        st.bg_version += 1;
        self.dirty = true;
        self.push();
        self.refresh_newtabs();
    }

    pub fn toggle_bookmark(&mut self) {
        let Some(i) = self.index(self.active) else { return };
        let (url, title) = (self.tabs[i].url.clone(), self.tabs[i].title.clone());
        if is_internal(&url) {
            return;
        }
        if let Some(p) = self.store.bookmarks.iter().position(|b| b.url == url) {
            self.store.bookmarks.remove(p);
        } else {
            self.store.bookmarks.push(Page { url, title });
        }
        self.dirty = true;
        self.push();
        self.refresh_shared();
    }

    pub fn suggest(&self, q: &str) {
        let q = q.to_lowercase();
        let hit = |u: &str, t: &str| u.to_lowercase().contains(&q) || t.to_lowercase().contains(&q);
        let mut out: Vec<Value> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for t in &self.tabs {
            if t.id != self.active && !is_internal(&t.url) && hit(&t.url, &t.title) && out.len() < 2 {
                out.push(json!({"kind":"tab","id":t.id,"title":t.title,"url":t.url}));
                seen.push(t.url.clone());
            }
        }
        for b in &self.store.bookmarks {
            if hit(&b.url, &b.title) && !seen.contains(&b.url) && out.len() < 4 {
                out.push(json!({"kind":"bookmark","title":b.title,"url":b.url}));
                seen.push(b.url.clone());
            }
        }
        let mut hist: Vec<&crate::store::Visit> =
            self.store.history.iter().filter(|v| hit(&v.url, &v.title)).collect();
        hist.sort_by(|a, b| b.count.cmp(&a.count).then(b.last.cmp(&a.last)));
        for v in hist {
            if out.len() >= 7 {
                break;
            }
            if !seen.contains(&v.url) {
                out.push(json!({"kind":"history","title":v.title,"url":v.url}));
                seen.push(v.url.clone());
            }
        }
        let _ = self.ui.evaluate_script(&format!("window.halo&&halo.suggestions({})", Value::Array(out)));
    }

    pub fn zoom(&mut self, d: i64) {
        let Some(i) = self.index(self.active) else { return };
        let cur = self.tabs[i].zoom;
        let z = match d {
            0 => 1.0,
            d if d > 0 => *ZOOM_STEPS.iter().find(|z| **z > cur + 1e-3).unwrap_or(&5.0),
            _ => *ZOOM_STEPS.iter().rev().find(|z| **z < cur - 1e-3).unwrap_or(&0.25),
        };
        self.tabs[i].zoom = z;
        if let Some(v) = &self.tabs[i].view {
            let _ = v.zoom(z);
        }
    }

    /// Put tabs to sleep (free their page) when unused for a while; never the
    /// visible tab or any tab playing sound.
    pub fn sleep_tabs(&mut self, force: bool) {
        let mins = self.store.settings.sleep_minutes;
        if mins == 0 && !force {
            return;
        }
        let limit = Duration::from_secs(mins as u64 * 60);
        let active = self.active;
        let mut changed = false;
        let mut slept = Vec::new();
        for t in self.tabs.iter_mut() {
            if t.id == active || t.view.is_none() || t.media {
                continue;
            }
            if force || t.last_active.elapsed() >= limit {
                t.view = None;
                t.loading = false;
                slept.push(t.id);
                changed = true;
            }
        }
        for id in slept {
            self.perm_drop(id);
        }
        if changed {
            self.push();
        }
    }

    /// A new private window: another copy of Halo that keeps nothing.
    pub fn new_private_window(&self) {
        match std::env::current_exe() {
            Ok(exe) => {
                let _ = std::process::Command::new(exe).arg("--private").spawn();
            }
            Err(_) => self.toast("Could not open a private window"),
        }
    }

    pub fn key(&mut self, cmd: &str) {
        match cmd {
            "newtab" => {
                self.new_tab(NEWTAB, true);
            }
            "close" => self.close_tab(self.active),
            "reopen" => {
                if let Some(t) = self.closed.pop() {
                    let id = self.new_tab(&t.url, true);
                    if let Some(i) = self.index(id) {
                        self.tabs[i].pinned = t.pinned;
                        self.tabs[i].title = t.title;
                    }
                    self.push();
                }
            }
            "newprivate" => self.new_private_window(),
            "focus" => self.focus_address(),
            "find" | "history" | "bookmarks" | "focusmode" | "shield" | "page" => self.ui_cmd(cmd),
            "reader" => self.reader(),
            "print" => {
                if let Some(v) = self.active_view() {
                    let _ = v.print();
                }
            }
            "viewsource" => {
                if let Some(i) = self.index(self.active) {
                    let u = self.tabs[i].url.clone();
                    if !is_internal(&u) {
                        self.new_tab(&format!("view-source:{u}"), true);
                    }
                }
            }
            "palette" => self.ui_cmd("palette"),
            "themes" => self.ui_cmd("themes"),
            "settings" => self.open_settings(""),
            "downloads" => self.open_settings("downloads"),
            "extensions" => self.open_settings("extensions"),
            "home" => self.home(),
            "sidebar" => {
                let c = !self.store.settings.collapsed;
                self.set_setting("collapsed", json!(c));
            }
            "next" | "prev" => {
                if let Some(i) = self.index(self.active) {
                    let n = self.tabs.len();
                    let j = if cmd == "next" { (i + 1) % n } else { (i + n - 1) % n };
                    let id = self.tabs[j].id;
                    self.activate(id, true);
                }
            }
            "bookmark" => self.toggle_bookmark(),
            "reload" => {
                if let Some(v) = self.active_view() {
                    let _ = v.reload();
                }
            }
            "back" => {
                if let Some(v) = self.active_view() {
                    let _ = v.evaluate_script("history.back()");
                }
            }
            "forward" => {
                if let Some(v) = self.active_view() {
                    let _ = v.evaluate_script("history.forward()");
                }
            }
            c if c.starts_with("tab") => {
                if let Ok(n) = c[3..].parse::<usize>() {
                    // Ctrl+9 always means the last tab, as in Chromium.
                    let j = if n == 9 { self.tabs.len().saturating_sub(1) } else { n.saturating_sub(1) };
                    if let Some(t) = self.tabs.get(j) {
                        let id = t.id;
                        self.activate(id, true);
                    }
                }
            }
            _ => {}
        }
    }


    // ---------- error pages ----------

    /// Show Halo's own page for an address that could not be opened (in place of the engine's).
    pub fn show_error(&mut self, id: u32, url: &str, kind: &str, code: &str) {
        let Some(i) = self.index(id) else { return };
        let web = ["http://", "https://", "file://", "ftp://"].iter().any(|p| url.starts_with(p));
        if !web || is_internal(url) {
            return;
        }
        // A file that is being downloaded is not an error.
        let downloading = self.store.downloads.iter().any(|d| d.url == url && matches!(d.state.as_str(), "downloading" | "paused"));
        if downloading || self.parked.contains_key(url) {
            return;
        }
        let page = crate::pages::error_url(kind, code, url);
        let t = &mut self.tabs[i];
        t.url = page.clone();
        t.loading = false;
        t.icon.clear();
        t.shown = true;
        if let Some(v) = &t.view {
            // Replace the failed entry so Back goes to the page before it.
            let _ = v.evaluate_script(&format!("location.replace({})", Value::String(page.clone())));
        }
        self.pending_error.push((id, page, Instant::now()));
        self.push();
    }

    /// If replacing the failed page didn't take, load the error page the plain way.
    pub fn check_pending_errors(&mut self) {
        if self.pending_error.is_empty() {
            return;
        }
        let list = std::mem::take(&mut self.pending_error);
        for (id, page, since) in list {
            let Some(i) = self.index(id) else { continue };
            let live = self.tabs[i].view.as_ref().and_then(|v| v.url().ok()).unwrap_or_default();
            if live == page || live.starts_with(crate::pages::ERROR_URL) {
                continue;
            }
            if since.elapsed() >= Duration::from_millis(900) {
                if let Some(v) = &self.tabs[i].view {
                    let _ = v.load_url(&page);
                }
            } else {
                self.pending_error.push((id, page, since));
            }
        }
    }

    // ---------- Halo Shield ----------

    pub fn shield_hit(&mut self, id: u32, kind: u8) {
        let k = (kind as usize).min(3);
        if let Some(i) = self.index(id) {
            self.tabs[i].blocked[k] += 1;
        }
        self.store.shield_hit(k, now_secs());
        self.shared.lock().unwrap().shield_total = self.store.shield_total;
        self.dl_changed = true;
        self.dirty = true;
    }

    /// Switch the Shield off (or on again) for the site of the page you are on.
    pub fn shield_site(&mut self, site: &str, off: bool) {
        let site = site.trim().to_lowercase();
        if site.is_empty() {
            return;
        }
        self.store.shield_off.retain(|s| *s != site);
        if off {
            self.store.shield_off.push(site);
        }
        self.dirty = true;
        self.sync_rules();
        self.push();
    }

    // ---------- page tools ----------

    pub fn reader(&self) {
        if let Some(v) = self.active_view() {
            let _ = v.evaluate_script(READER_JS);
        }
    }

    /// Find in page: dir 0 starts a new search, 1 and -1 go to the next / previous match.
    pub fn find(&mut self, q: &str, dir: i32) {
        self.find_text = q.to_string();
        let Some(v) = self.active_view() else { return };
        let js = format!("{FIND_JS};__haloFind({},{dir})", Value::String(q.to_string()));
        let p = self.proxy.clone();
        let _ = v.evaluate_script_with_callback(&js, move |r| {
            // the answer is a JSON string such as "2|5"
            let r = r.trim_matches('"');
            let (a, b) = r.split_once('|').unwrap_or(("0", "0"));
            let _ = p.send_event(Ev::Found(a.parse().unwrap_or(0), b.parse().unwrap_or(0)));
        });
    }

    pub fn find_clear(&mut self) {
        self.find_text.clear();
        if let Some(v) = self.active_view() {
            let _ = v.evaluate_script(&format!("{FIND_JS};window.__haloFindClear&&__haloFindClear()"));
        }
    }

    pub fn mute(&mut self, id: u32) {
        let Some(i) = self.index(id) else { return };
        let on = !self.tabs[i].muted;
        let ok = match &self.tabs[i].view {
            Some(v) => crate::engine::set_muted(v, on),
            None => true,
        };
        if ok {
            self.tabs[i].muted = on;
            self.push();
        }
    }

    /// Visited pages, newest first, for the History panel.
    pub fn history_list(&self, q: &str) {
        let q = q.trim().to_lowercase();
        let mut v: Vec<&crate::store::Visit> = self
            .store
            .history
            .iter()
            .filter(|h| q.is_empty() || h.url.to_lowercase().contains(&q) || h.title.to_lowercase().contains(&q))
            .collect();
        v.sort_by(|a, b| b.last.cmp(&a.last));
        let list: Vec<Value> = v
            .iter()
            .take(300)
            .map(|h| json!({"url": h.url, "title": h.title, "last": h.last, "count": h.count}))
            .collect();
        let _ = self.ui.evaluate_script(&format!(
            "window.halo&&halo.history({},{})",
            Value::Array(list),
            json!({"q": q, "now": now_secs(), "total": self.store.history.len()})
        ));
    }

    pub fn save(&mut self) {
        // Test runs and private windows never write the saved data.
        if self.shot || crate::private::on() {
            return;
        }
        let real: Vec<&Tab> =
            self.tabs.iter().filter(|t| !is_internal(&t.url) || crate::pages::is_error_page(&t.url)).collect();
        self.store.session = real
            .iter()
            .map(|t| SessionTab {
                url: crate::pages::failed_url(&t.url).unwrap_or_else(|| t.url.clone()),
                title: t.title.clone(),
                pinned: t.pinned,
            })
            .collect();
        self.store.session_active = real.iter().position(|t| t.id == self.active).unwrap_or(0);
        self.store.save(&self.dir);
        self.dirty = false;
        self.last_save = Instant::now();
    }

    pub fn on_exit(&mut self) {
        if self.store.settings.clear_history_on_exit {
            self.store.history.clear();
        }
        self.save();
        if self.restart {
            if let Ok(exe) = std::env::current_exe() {
                let mut c = std::process::Command::new(exe);
                if crate::private::on() {
                    c.arg("--private");
                }
                let _ = c.spawn();
            }
        }
        if crate::private::on() {
            crate::private::cleanup();
        }
    }
}

/// Downloads started by a page view go to Halo's own list (and the folder chosen in Settings),
/// not to the engine's own download window.
fn downloads_to_halo<'a>(
    builder: WebViewBuilder<'a>,
    shared: std::sync::Arc<std::sync::Mutex<Shared>>,
    proxy: tao::event_loop::EventLoopProxy<Ev>,
) -> WebViewBuilder<'a> {
    let done = proxy.clone();
    builder
        .with_download_started_handler(move |url, path| {
            let s = shared.lock().map(|s| s.settings.clone()).unwrap_or_default();
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "download".into());
            let dir = if s.download_dir.trim().is_empty() {
                path.parent().map(Path::to_path_buf).unwrap_or_default()
            } else {
                PathBuf::from(s.download_dir.trim())
            };
            if s.ask_download {
                match rfd::FileDialog::new().set_directory(&dir).set_file_name(&name).save_file() {
                    Some(p) => *path = p,
                    None => return false,
                }
            } else {
                let _ = std::fs::create_dir_all(&dir);
                *path = unique_path(dir.join(&name));
            }
            let _ = proxy.send_event(Ev::DlStart(url, path.clone()));
            true
        })
        .with_download_completed_handler(move |url, path, ok| {
            let _ = done.send_event(Ev::DlDone(url, path, ok));
        })
}

/// Whether this copy of Halo is the one installed by the setup wizard.
fn installed() -> bool {
    #[cfg(windows)]
    {
        crate::setup::running_installed()
    }
    #[cfg(not(windows))]
    {
        false
    }
}
