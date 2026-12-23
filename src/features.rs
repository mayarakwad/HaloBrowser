//! Messages from the frame and our pages, downloads and extensions.

use std::path::PathBuf;

use crate::common::*;
use crate::ext;
use crate::store::{Download, Settings};
use serde_json::{Value, json};
use tao::window::ResizeDirection;

impl App {
    // ---------- downloads ----------

    pub fn download_started(&mut self, url: String, path: PathBuf) {
        eprintln!("download started: {url} -> {}", path.display());
        let id = self.next_download;
        self.next_download += 1;
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        self.store.downloads.insert(0, Download {
            id,
            url,
            path: path.display().to_string(),
            file,
            state: "downloading".into(),
            started: now_secs(),
            bytes: 0,
            total: 0,
            error: String::new(),
        });
        self.store.downloads.truncate(200);
        self.dirty = true;
        // The page that started a download stays where it was: put its address back and stop
        // its loading spinner (the address bar briefly showed the file's link).
        // A tab opened only to fetch this file has nothing to show: close it (as Chromium does).
        let url = self.store.downloads[0].url.clone();
        let mut blank = Vec::new();
        for t in self.tabs.iter_mut().filter(|t| t.url == url || t.opened == url) {
            if !t.shown {
                // opened for this file and never showed a page
                blank.push(t.id);
                continue;
            }
            let cur = t.view.as_ref().and_then(|v| v.url().ok()).unwrap_or_default();
            if t.url != url || cur.is_empty() || cur == "about:blank" {
                t.loading = false;
                continue;
            } else {
                t.url = cur;
            }
            t.loading = false;
        }
        for tid in blank {
            self.park_tab(tid, &url);
        }
        self.push();
        if self.store.settings.show_downloads_on_start {
            let _ = self.ui.evaluate_script("window.halo&&halo.cmd('dlpulse')");
        }
    }

    pub fn download_done(&mut self, url: String, path: Option<PathBuf>, ok: bool) {
        self.parked.remove(&url);
        self.last_load_done = 0; // let the page redraw before a test picture
        eprintln!("download done: {url} ok={ok} path={path:?}");
        let mut msg = None;
        if let Some(d) = self.store.downloads.iter_mut().find(|d| d.url == url && (d.state == "downloading" || d.state == "paused")) {
            d.state = if ok { "done".into() } else { "failed".into() };
            if let Some(p) = path {
                d.path = p.display().to_string();
                d.file = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(d.file.clone());
            }
            if let Ok(m) = std::fs::metadata(&d.path) {
                d.bytes = m.len();
            }
            if ok {
                d.total = d.bytes;
                msg = Some(format!("Downloaded {}", d.file));
            }
            // A stop is announced by download_stopped, which knows why (cancelled, blocked, network...).
        }
        if let Some(m) = msg {
            self.toast(&m);
        }
        self.dirty = true;
        self.push();
    }

    /// Take a tab off the strip but keep its page alive in the background until its
    /// download is finished (the engine stops a download whose page is closed).
    fn park_tab(&mut self, id: u32, url: &str) {
        let Some(i) = self.index(id) else { return };
        let mut t = self.tabs.remove(i);
        if let Some(v) = t.view.take() {
            let _ = v.set_visible(false);
            self.parked.insert(url.to_string(), v);
        }
        if self.tabs.is_empty() {
            self.new_tab(NEWTAB, true);
        } else if self.active == id {
            let next = self.tabs[i.min(self.tabs.len() - 1)].id;
            self.activate(next, true);
        }
        self.dirty = true;
    }

    /// Progress from the engine; shown at most about once a second (see poll_downloads).
    pub fn download_progress(&mut self, url: String, got: u64, total: u64) {
        if let Some(d) = self.store.downloads.iter_mut().find(|d| d.url == url && (d.state == "downloading" || d.state == "paused")) {
            d.bytes = got;
            d.total = total;
            self.dl_changed = true;
        }
    }

    /// The engine says why a download stopped.
    pub fn download_stopped(&mut self, url: String, kind: String, reason: String) {
        self.parked.remove(&url);
        self.last_load_done = 0;
        let mut msg = None;
        if let Some(d) = self
            .store
            .downloads
            .iter_mut()
            .find(|d| d.url == url && matches!(d.state.as_str(), "failed" | "downloading" | "paused"))
        {
            d.state = kind.clone();
            d.error = reason.clone();
            if kind != "cancelled" {
                msg = Some(format!("{}: {}", d.file, reason));
            }
        }
        if let Some(m) = msg {
            self.toast(&m);
        }
        self.dirty = true;
        self.push();
    }

    /// Show download and Shield progress gathered since the last tick.
    pub fn poll_downloads(&mut self) {
        if self.dl_changed {
            self.dl_changed = false;
            self.push();
        }
        self.check_pending_errors();
    }

    // ---------- extensions ----------

    pub fn ext_refresh(&self) {
        let p = self.proxy.clone();
        if let Err(e) = ext::list(
            &self.ui,
            Box::new(move |v| {
                let _ = p.send_event(Ev::ExtList(v));
            }),
        ) {
            eprintln!("extensions: {e}");
        }
    }

    pub fn ext_install_store(&mut self, text: &str) {
        let Some(id) = ext::store_id_from(text) else {
            self.ext_error = "That doesn't look like a Chrome Web Store address or extension id.".into();
            self.push();
            return;
        };
        if !self.boot.extensions_enabled {
            self.ext_error = if crate::private::on() {
                "Extensions are not available in a private window.".into()
            } else {
                "Extensions are switched off in Settings (System). Turn them on and restart.".into()
            };
            self.toast(&self.ext_error.clone());
            self.push();
            return;
        }
        if self.installing.contains(&id) {
            return;
        }
        self.installing.push(id.clone());
        self.ext_error.clear();
        self.push();
        let dest = ext::extensions_dir(&self.dir).join(&id);
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let r = ext::download_crx(&id).and_then(|b| ext::unpack(&b, &dest)).map(|_| dest);
            let _ = p.send_event(Ev::ExtUnpacked(id, r));
        });
    }

    fn ext_install_file(&mut self) {
        let Some(file) = rfd::FileDialog::new()
            .add_filter("Extension package", &["crx", "zip"])
            .set_title("Choose an extension package")
            .pick_file()
        else {
            return;
        };
        let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let dest = ext::extensions_dir(&self.dir).join(format!("{}-{}", ext::safe_folder_name(&stem), now_secs()));
        let r = std::fs::read(&file).map_err(|e| e.to_string()).and_then(|b| ext::unpack(&b, &dest)).map(|_| dest);
        self.ext_unpacked(String::new(), r);
    }

    fn ext_load_unpacked(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("Choose the extension's folder (with manifest.json)").pick_folder() {
            if !dir.join("manifest.json").exists() {
                self.ext_error = "That folder has no manifest.json, so it isn't an extension.".into();
                self.push();
                return;
            }
            self.ext_unpacked(String::new(), Ok(dir));
        }
    }

    /// An extension is unpacked: Halo asks (in its own window) before it is added.
    pub fn ext_unpacked(&mut self, store_id: String, r: Result<PathBuf, String>) {
        self.installing.retain(|i| *i != store_id);
        match r {
            Ok(folder) => {
                let m = ext::read_manifest(&folder);
                let name = if m.name.is_empty() {
                    folder.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Extension".into())
                } else {
                    m.name.clone()
                };
                let icon = Some(m.icon.as_str()).filter(|i| !i.is_empty()).map(|i| folder.join(i)).filter(|p| p.exists());
                let update = !store_id.is_empty() && self.store.extensions.iter().any(|x| x.store_id == store_id);
                let discard = folder.starts_with(ext::extensions_dir(&self.dir));
                self.pending_ext.retain(|p| p.folder != folder);
                self.pending_ext.push(PendingExt {
                    store_id,
                    perms: ext::permissions_of(&folder),
                    folder,
                    name,
                    version: m.version,
                    description: m.description,
                    icon,
                    discard,
                    update,
                });
                self.refresh_shared();
            }
            Err(e) => {
                eprintln!("extension failed: {e}");
                self.toast("Couldn't add that extension");
                self.ext_error = e;
            }
        }
        self.push();
    }

    /// The answer to Halo's "Add this extension?" window.
    pub fn ext_confirm(&mut self, yes: bool) {
        if self.pending_ext.is_empty() {
            return;
        }
        let p = self.pending_ext.remove(0);
        if yes {
            self.ext_register(p.store_id, p.folder);
        } else if p.discard && !p.update {
            let _ = std::fs::remove_dir_all(&p.folder);
        }
        self.refresh_shared();
        self.push();
    }

    /// Give an unpacked extension to the engine.
    fn ext_register(&mut self, store_id: String, folder: PathBuf) {
        if !store_id.is_empty() && !self.installing.contains(&store_id) {
            self.installing.push(store_id.clone());
        }
        let p = self.proxy.clone();
        let (sid, f2) = (store_id.clone(), folder.clone());
        if let Err(e) = ext::add(
            &self.ui,
            &folder,
            Box::new(move |res| {
                let _ = p.send_event(Ev::ExtAdded(sid, f2, res));
            }),
        ) {
            self.installing.retain(|i| *i != store_id);
            self.ext_error = e;
        }
        self.push();
    }

    // ---------- permission questions ----------

    pub fn perm_asked(&mut self, tab: u32, id: u64, site: String, what: String) {
        self.perm_asks.push(PermAsk { tab, id, site, what });
        self.push();
    }

    /// The person answered a permission bar. `remember` keeps the answer for that site.
    pub fn perm_answer(&mut self, id: u64, allow: bool, remember: bool) {
        crate::engine::answer_permission(id, allow, remember);
        self.perm_asks.retain(|a| a.id != id);
        self.push();
    }

    /// A tab went away or moved on: its questions are answered "no" (and not remembered).
    pub fn perm_drop(&mut self, tab: u32) {
        let gone: Vec<u64> = self.perm_asks.iter().filter(|a| a.tab == tab).map(|a| a.id).collect();
        if gone.is_empty() {
            return;
        }
        for id in gone {
            crate::engine::answer_permission(id, false, false);
        }
        self.perm_asks.retain(|a| a.tab != tab);
    }

    pub fn ext_added(&mut self, store_id: String, folder: PathBuf, r: Result<ext::EngineExt, String>) {
        self.installing.retain(|i| *i != store_id);
        match r {
            Ok(e) => {
                let m = ext::read_manifest(&folder);
                let name = if m.name.is_empty() { e.name.clone() } else { m.name.clone() };
                self.store.extensions.retain(|x| x.id != e.id);
                self.store.extensions.push(crate::store::Extension {
                    id: e.id.clone(),
                    name: name.clone(),
                    version: m.version,
                    description: m.description,
                    folder: folder.display().to_string(),
                    store_id,
                    enabled: e.enabled,
                    popup: m.popup,
                    side_panel: m.side_panel,
                    options: m.options,
                    icon: m.icon,
                    pinned: true,
                });
                self.ext_error.clear();
                self.toast(&format!("Added {name}"));
                println!("extension added: {} id={} folder={}", name, e.id, folder.display());
                self.dirty = true;
                self.refresh_shared();
            }
            Err(e) => {
                eprintln!("extension failed: {e}");
                self.ext_error = e;
            }
        }
        self.push();
        self.ext_refresh();
    }

    pub fn ext_list(&mut self, list: Vec<ext::EngineExt>) {
        // Keep our records in step with what the engine has.
        self.store.extensions.retain(|x| list.iter().any(|e| e.id == x.id));
        for e in list {
            if let Some(x) = self.store.extensions.iter_mut().find(|x| x.id == e.id) {
                x.enabled = e.enabled;
            } else if e.name.starts_with("Microsoft ") {
                // The engine's own built-in helpers (PDF viewer, clipboard): not the person's.
                continue;
            } else {
                self.store.extensions.push(crate::store::Extension {
                    id: e.id,
                    name: e.name,
                    enabled: e.enabled,
                    ..Default::default()
                });
            }
        }
        // What each one can open is read from its files again (an update may change it, and ones added
        // by an earlier Halo have no side panel recorded yet).
        for x in self.store.extensions.iter_mut().filter(|x| !x.folder.is_empty()) {
            let folder = PathBuf::from(&x.folder);
            if folder.join("manifest.json").is_file() {
                let m = ext::read_manifest(&folder);
                x.popup = m.popup;
                x.options = m.options;
                x.side_panel = m.side_panel;
            }
        }
        self.close_orphan_panels();
        self.dirty = true;
        self.refresh_shared();
        self.push();
    }

    fn ext_remove(&mut self, id: &str) {
        let ours = ext::extensions_dir(&self.dir);
        let folder = self.store.extensions.iter().find(|x| x.id == id).map(|x| PathBuf::from(&x.folder));
        let p = self.proxy.clone();
        let _ = ext::remove(
            &self.ui,
            id.to_string(),
            Box::new(move || {
                if let Some(f) = folder {
                    if f.starts_with(&ours) && f != ours {
                        let _ = std::fs::remove_dir_all(&f);
                    }
                }
                let _ = p.send_event(Ev::ExtChanged);
            }),
        );
    }

    /// Open something of an extension. `kind`: "auto" (its button: pop-up, else side panel, else options),
    /// "popup", "panel" or "options". `frame` means a button of the frame was pressed: a pop-up then opens
    /// as its own small window at `anchor`; asked for from the Settings page it opens in a tab.
    fn ext_open(&mut self, id: &str, kind: &str, frame: bool, anchor: Option<(f64, f64, f64, f64)>) {
        let Some(x) = self.store.extensions.iter().find(|x| x.id == id) else { return };
        let x = x.clone();
        // pressing the button of the open pop-up closes it (the press already took its focus away)
        let again = self.popup.as_ref().is_some_and(|p| p.ext == x.id)
            || self.popup_closed.take().is_some_and(|(e, at)| e == x.id && at.elapsed().as_millis() < 400);
        if !x.enabled {
            self.toast(&format!("{} is off. Turn it on in the Extensions panel.", x.name));
            return;
        }
        let popup = !x.popup.is_empty() && (kind == "popup" || kind == "auto");
        if popup && frame {
            if again {
                self.close_popup(true);
            } else {
                self.open_popup(&x.id, &x.popup, anchor);
            }
            return;
        }
        if !popup && !x.side_panel.is_empty() && (kind == "panel" || kind == "auto") {
            self.toggle_side_panel(&x.id, &x.side_panel, &x.name);
            return;
        }
        let page = if popup { &x.popup } else { &x.options };
        if page.is_empty() {
            self.toast(&format!("{} has no page to open; it works in the background.", x.name));
            return;
        }
        let url = format!("chrome-extension://{}/{}", x.id, page);
        self.new_tab(&url, true);
    }

    /// A message from a page in an extension's pop-up or side panel.
    pub fn on_panel(&mut self, token: u64, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let popup = self.popup.as_ref().is_some_and(|p| p.token == token);
        let side = self.side.as_ref().is_some_and(|p| p.token == token);
        if !popup && !side {
            return;
        }
        match v["t"].as_str().unwrap_or("") {
            "esc" if popup => self.close_popup(true),
            "key" => {
                let cmd = v["cmd"].as_str().unwrap_or("");
                if matches!(cmd, "newtab" | "focus" | "next" | "prev" | "newprivate") {
                    let cmd = cmd.to_string();
                    self.close_popup(false);
                    self.key(&cmd);
                }
            }
            _ => {}
        }
    }

    // ---------- accounts ----------

    fn signed_in(&mut self, r: Result<crate::store::Account, String>) {
        self.account_wait = false;
        match r {
            Ok(a) => {
                self.account_error.clear();
                if a.kind == "local" {
                    self.store.local_account = Some(a.clone());
                }
                let msg = format!("Signed in as {}", if a.name.is_empty() { &a.email } else { &a.name });
                self.store.account = Some(a);
                self.dirty = true;
                self.toast(&msg);
            }
            Err(e) => self.account_error = e,
        }
        self.push();
    }

    // ---------- messages ----------

    pub fn on_ui(&mut self, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let id = v["id"].as_u64().unwrap_or(0) as u32;
        let cmd = s("cmd");
        match cmd.as_str() {
            "ready" => {
                self.ui_ready = true;
                self.push();
            }
            "pageReady" => self.push_pages(),
            "rect" => {
                let f = |k: &str| v[k].as_f64().unwrap_or(0.0);
                let rect = (f("x"), f("y"), f("w"), f("h"));
                // the window or the panels changed shape: a pop-up would be left in the wrong place
                if rect != self.rect {
                    self.close_popup(false);
                }
                self.rect = rect;
                self.layout_views();
            }
            "navigate" => self.navigate(&s("text"), v["newTab"].as_bool().unwrap_or(false)),
            "newtab" => {
                let url = s("url");
                self.new_tab(if url.is_empty() { NEWTAB } else { &url }, true);
            }
            "open" => {
                let url = resolve(&self.store.settings, &s("url"));
                self.open_url(&url, v["newTab"].as_bool().unwrap_or(false));
            }
            "close" => self.close_tab(id),
            "activate" => self.activate(id, true),
            "back" | "forward" | "reload" | "home" => self.key(&cmd),
            "stop" => {
                if let Some(v) = self.active_view() {
                    let _ = v.evaluate_script("window.stop()");
                }
            }
            "key" => self.key(&s("key")),
            "openSettings" => self.open_settings(&s("section")),
            "pin" => {
                if let Some(i) = self.index(id) {
                    let mut t = self.tabs.remove(i);
                    t.pinned = !t.pinned;
                    // pinned tabs gather at the start of the strip
                    let pos = self.tabs.iter().take_while(|x| x.pinned).count();
                    self.tabs.insert(pos, t);
                    self.dirty = true;
                    self.push();
                }
            }
            "move" => {
                let before = v["before"].as_u64().unwrap_or(0) as u32;
                if let (Some(i), Some(_)) = (self.index(id), self.index(before)) {
                    if id != before {
                        let t = self.tabs.remove(i);
                        let j = self.index(before).unwrap();
                        self.tabs.insert(j, t);
                        self.dirty = true;
                        self.push();
                    }
                }
            }
            "setting" => self.set_setting(&s("key"), v["value"].clone()),
            "resetSettings" => {
                let keep = (self.store.settings.bg_version, self.store.settings.bg_mime.clone());
                self.store.settings = Settings::default();
                self.store.settings.bg_version = keep.0;
                self.store.settings.bg_mime = keep.1;
                self.dirty = true;
                self.push();
                self.refresh_newtabs();
            }
            "bgimage" => self.set_background(&s("data")),
            "bookmark" => self.toggle_bookmark(),
            "unbookmark" => {
                let url = s("url");
                self.store.bookmarks.retain(|b| b.url != url);
                self.dirty = true;
                self.push();
                self.refresh_shared();
            }
            "overlay" => {
                let on = v["on"].as_bool().unwrap_or(false);
                if on {
                    self.close_popup(false);
                }
                self.set_overlay(on);
            }
            "suggest" => self.suggest(&s("q")),
            "clearHistory" => {
                self.store.history.clear();
                self.closed.clear();
                self.dirty = true;
                self.refresh_newtabs();
                self.push();
            }
            "clearSiteData" => {
                let _ = self.ui.clear_all_browsing_data();
                self.toast("Cookies and site data cleared");
            }
            "sleepOthers" => self.sleep_tabs(true),
            "zoom" => self.zoom(v["d"].as_i64().unwrap_or(0)),
            "focusContent" => {
                if let Some(v) = self.active_view() {
                    let _ = v.focus();
                }
            }
            // downloads
            "pickDownloadDir" => {
                if let Some(d) = rfd::FileDialog::new().set_title("Choose where downloads are saved").pick_folder() {
                    self.set_setting("download_dir", json!(d.display().to_string()));
                }
            }
            "openDownload" | "showDownload" => {
                let did = v["id"].as_u64().unwrap_or(0);
                if let Some(d) = self.store.downloads.iter().find(|d| d.id == did) {
                    open_path(&d.path, cmd == "showDownload");
                }
            }
            "removeDownload" => {
                let did = v["id"].as_u64().unwrap_or(0);
                self.store.downloads.retain(|d| d.id != did);
                self.dirty = true;
                self.push();
            }
            "retryDownload" => {
                let did = v["id"].as_u64().unwrap_or(0);
                if let Some(d) = self.store.downloads.iter().find(|d| d.id == did) {
                    let url = d.url.clone();
                    self.store.downloads.retain(|d| d.id != did);
                    // Fetch it again in a background tab, which closes itself once the
                    // download starts; the page you're on (e.g. Settings) stays put.
                    self.new_tab(&url, false);
                    self.push();
                }
            }
            "pauseDownload" | "resumeDownload" | "cancelDownload" => {
                let did = v["id"].as_u64().unwrap_or(0);
                let action = cmd.trim_end_matches("Download").to_string();
                if let Some(d) = self.store.downloads.iter_mut().find(|d| d.id == did) {
                    if crate::dlwatch::control(&self.dl_ops, &d.url, &action) {
                        match action.as_str() {
                            "pause" => d.state = "paused".into(),
                            "resume" => d.state = "downloading".into(),
                            _ => {}
                        }
                    } else if action == "resume" {
                        d.state = "failed".into();
                        d.error = "Can't continue this download; try Retry".into();
                    }
                    self.dirty = true;
                }
                self.push();
            }
            "clearDownloads" => {
                self.store.downloads.retain(|d| d.state == "downloading");
                self.dirty = true;
                self.push();
            }
            "openDownloadsFolder" => {
                let d = self.store.settings.download_dir.trim().to_string();
                let d = if d.is_empty() { default_download_dir().display().to_string() } else { d };
                open_path(&d, false);
            }
            // extensions
            "installExt" => self.ext_install_store(&s("store")),
            "installExtFile" => self.ext_install_file(),
            "extConfirm" => self.ext_confirm(v["yes"].as_bool().unwrap_or(false)),
            "permAnswer" => self.perm_answer(v["id"].as_u64().unwrap_or(0), v["allow"].as_bool().unwrap_or(false), v["remember"].as_bool().unwrap_or(true)),
            "loadUnpacked" => self.ext_load_unpacked(),
            "removeExt" => self.ext_remove(&s("ext")),
            "toggleExt" => {
                let p = self.proxy.clone();
                let _ = ext::enable(
                    &self.ui,
                    s("ext"),
                    v["on"].as_bool().unwrap_or(true),
                    Box::new(move || {
                        let _ = p.send_event(Ev::ExtChanged);
                    }),
                );
            }
            "openExt" => {
                let f = |k: &str| v["anchor"][k].as_f64();
                let anchor = f("x").zip(f("y")).zip(f("w").zip(f("h"))).map(|((x, y), (w, h))| (x, y, w, h));
                self.ext_open(&s("ext"), &s("kind"), v["frame"].as_bool().unwrap_or(false), anchor);
            }
            "closePopup" => self.close_popup(false),
            "closeSide" => self.close_side_panel(),
            "reloadSide" => {
                if let Some(p) = &mut self.side {
                    p.told.clear();
                    let _ = p.view.evaluate_script("location.reload()");
                }
            }
            "sideTab" => {
                if let Some((ext, page)) = self.side.as_ref().map(|p| (p.ext.clone(), p.page.clone())) {
                    self.close_side_panel();
                    self.new_tab(&format!("chrome-extension://{ext}/{page}"), true);
                }
            }
            "sideRect" => {
                let f = |k: &str| v[k].as_f64().unwrap_or(0.0);
                self.side_rect = (f("x"), f("y"), f("w"), f("h"));
                self.layout_side();
            }
            "openExtFolder" => {
                let want = s("ext");
                if let Some(x) = self.store.extensions.iter().find(|x| x.id == want) {
                    open_path(&x.folder, false);
                }
            }
            // Halo Bar
            "mute" => self.mute(id),
            "reader" => self.reader(),
            "find" => self.find(&s("q"), v["dir"].as_i64().unwrap_or(0) as i32),
            "findClear" => self.find_clear(),
            "print" | "viewsource" => self.key(&cmd),
            "shieldSite" => self.shield_site(&s("site"), v["off"].as_bool().unwrap_or(true)),
            "newPrivate" => self.new_private_window(),
            "historyList" => self.history_list(&s("q")),
            "removeHistory" => {
                let url = s("url");
                self.store.history.retain(|h| h.url != url);
                self.dirty = true;
                self.refresh_shared();
                self.history_list(&s("q"));
            }
            "pinExt" => {
                let want = s("ext");
                let on = v["on"].as_bool().unwrap_or(true);
                if let Some(x) = self.store.extensions.iter_mut().find(|x| x.id == want) {
                    x.pinned = on;
                    self.dirty = true;
                    self.push();
                }
            }
            "certProceed" => {
                // Only from our own error page; the choice lasts until Halo is closed.
                let u = s("url");
                let host = crate::shield::host_of(&u);
                if !host.is_empty() && (u.starts_with("https://") || u.starts_with("wss://")) {
                    if let Ok(mut r) = self.rules.lock() {
                        r.cert_ok.insert(host);
                    }
                    self.open_url(&u, false);
                }
            }
            "scheme" => {
                let dark = v["dark"].as_bool().unwrap_or(true);
                if dark != self.sys_dark {
                    self.sys_dark = dark;
                    self.push();
                    self.refresh_newtabs();
                }
            }
            "defaultApps" => {
                #[cfg(windows)]
                crate::setup::open_default_apps();
            }
            "uninstallHalo" => {
                #[cfg(windows)]
                crate::setup::start_uninstaller();
            }
            // accounts
            "google" => {
                if !self.account_wait {
                    self.account_wait = true;
                    self.account_error.clear();
                    self.account_cancel.store(false, std::sync::atomic::Ordering::SeqCst);
                    let (p, c) = (self.proxy.clone(), self.account_cancel.clone());
                    std::thread::spawn(move || {
                        let p2 = p.clone();
                        let on_url = move |u: String| {
                            let _ = p2.send_event(Ev::GoogleUrl(u));
                        };
                        let _ = p.send_event(Ev::Account(crate::account::google_sign_in(c, &on_url)));
                    });
                    self.push();
                }
            }
            "googleAgain" => {
                if self.account_url.starts_with("https://accounts.google.com/") {
                    crate::account::open_in_browser(&self.account_url);
                }
            }
            "googleCancel" => self.account_cancel.store(true, std::sync::atomic::Ordering::SeqCst),
            "createAccount" => {
                let r = crate::account::create_local(&s("name"), &s("email"), &s("password"));
                self.signed_in(r);
            }
            "login" => {
                let r = crate::account::log_in_local(self.store.local_account.as_ref(), &s("email"), &s("password"));
                self.signed_in(r);
            }
            "signOut" => {
                self.store.account = None;
                self.account_error.clear();
                self.dirty = true;
                self.toast("Signed out");
                self.push();
            }
            "forgetLocal" => {
                self.store.local_account = None;
                if self.store.account.as_ref().map(|a| a.kind == "local").unwrap_or(false) {
                    self.store.account = None;
                }
                self.dirty = true;
                self.push();
            }
            "restart" => {
                self.restart = true;
                self.quit = true;
            }
            "win" => match s("action").as_str() {
                "min" => self.window.set_minimized(true),
                "max" => self.window.set_maximized(!self.window.is_maximized()),
                "close" => self.quit = true,
                "drag" => {
                    let _ = self.window.drag_window();
                }
                "resize" => {
                    let dir = match s("dir").as_str() {
                        "n" => ResizeDirection::North,
                        "s" => ResizeDirection::South,
                        "e" => ResizeDirection::East,
                        "w" => ResizeDirection::West,
                        "ne" => ResizeDirection::NorthEast,
                        "nw" => ResizeDirection::NorthWest,
                        "se" => ResizeDirection::SouthEast,
                        _ => ResizeDirection::SouthWest,
                    };
                    let _ = self.window.drag_resize_window(dir);
                }
                _ => {}
            },
            _ => {}
        }
    }

    pub fn on_content(&mut self, id: u32, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let Some(i) = self.index(id) else { return };
        match v["t"].as_str().unwrap_or("") {
            "key" => {
                let cmd = v["cmd"].as_str().unwrap_or("").to_string();
                self.key(&cmd);
            }
            // Only our own pages may change settings.
            "ui" if is_internal(&self.tabs[i].url) => {
                let m = v["m"].to_string();
                self.on_ui(&m);
            }
            // The Chrome Web Store's own install button: only from the store itself.
            "ext" => {
                let url = self.tabs[i].url.clone();
                if url.starts_with("https://chromewebstore.google.com/") || url.starts_with("https://chrome.google.com/webstore") {
                    if let Some(sid) = ext::store_id_from(v["id"].as_str().unwrap_or("")) {
                        self.ext_install_store(&sid);
                    }
                }
            }
            "icon" => {
                let href = v["href"].as_str().unwrap_or("");
                if href.len() < 2048 && (href.starts_with("http") || href.starts_with("data:image") || href.is_empty()) {
                    self.tabs[i].icon = href.to_string();
                    self.push();
                }
            }
            "media" => {
                self.tabs[i].media = v["on"].as_bool().unwrap_or(false);
                self.push();
            }
            "article" => {
                self.tabs[i].readable = v["on"].as_bool().unwrap_or(false);
                self.push();
            }
            "tint" => {
                let c = v["c"].as_str().unwrap_or("");
                let ok = c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit());
                self.tabs[i].tint = if ok { c.to_lowercase() } else { String::new() };
                self.push();
            }
            "url" => {
                if let Some(h) = v["href"].as_str() {
                    self.tabs[i].url = h.to_string();
                    self.dirty = true;
                    self.push();
                }
            }
            _ => {}
        }
    }

    pub fn handle(&mut self, e: Ev) {
        match e {
            Ev::Ui(m) => self.on_ui(&m),
            Ev::Content(id, m) => self.on_content(id, &m),
            Ev::Title(id, t) => {
                if let Some(i) = self.index(id) {
                    let url = self.tabs[i].url.clone();
                    // a real title means a real page is showing (not a placeholder while loading)
                    if !t.is_empty() && t != "about:blank" && !url.contains(t.as_str()) {
                        self.tabs[i].shown = true;
                    }
                    self.tabs[i].title = t.clone();
                    if !is_internal(&url) {
                        self.store.set_title(&url, &t);
                    }
                    self.update_title();
                    self.push();
                    self.dirty = true;
                }
            }
            Ev::Nav(id, u) => {
                if let Some(i) = self.index(id) {
                    let bg = self.page_bg(&u);
                    let t = &mut self.tabs[i];
                    if !t.loading {
                        // a new page starts: its Shield count and Reader button start again
                        t.blocked = [0; 4];
                        t.readable = false;
                        t.tint.clear();
                    }
                    let moved = t.url != u;
                    if moved {
                        t.icon.clear();
                        t.media = false;
                        if is_internal(&t.url) != is_internal(&u) {
                            if let Some(v) = &t.view {
                                let _ = v.set_background_color(bg);
                            }
                        }
                    }
                    t.url = u;
                    t.loading = true;
                    if moved {
                        self.perm_drop(id);
                    }
                    self.push();
                }
            }
            Ev::Upgrade(id, u) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].url = u.clone();
                    if let Some(v) = &self.tabs[i].view {
                        let _ = v.load_url(&u);
                    }
                    self.push();
                }
            }
            Ev::Loaded(id, u) => {
                if let Some(i) = self.index(id) {
                    let t = &mut self.tabs[i];
                    t.url = u.clone();
                    t.loading = false;
                    let title = t.title.clone();
                    if !is_internal(&u) && (u.starts_with("http://") || u.starts_with("https://")) && !crate::private::on() {
                        self.store.visit(&u, &title, now_secs());
                        self.refresh_shared();
                    }
                    self.last_load_done = 0;
                    self.update_title();
                    self.push();
                    self.dirty = true;
                }
            }
            Ev::NewWindow(u) => {
                self.close_popup(false);
                self.new_tab(&u, true);
            }
            Ev::PanelMsg(token, m) => self.on_panel(token, &m),
            Ev::PanelGone(token) => {
                if self.popup.as_ref().is_some_and(|p| p.token == token) {
                    self.close_popup(true);
                } else if self.side.as_ref().is_some_and(|p| p.token == token) {
                    self.close_side_panel();
                }
            }
            Ev::PanelBlur(token) => {
                // the engine moves focus about while the window first appears: that is not a click elsewhere
                if self.popup.as_ref().is_some_and(|p| p.token == token && p.shown && p.shown_at.elapsed().as_millis() > 250) {
                    self.close_popup(false);
                }
            }
            Ev::PopupSize(token, w, h) => self.popup_measured(token, w, h),
            Ev::DlStart(url, path) => self.download_started(url, path),
            Ev::DlDone(url, path, ok) => self.download_done(url, path, ok),
            Ev::DlProgress(url, got, total) => self.download_progress(url, got, total),
            Ev::DlStopped(url, kind, reason) => self.download_stopped(url, kind, reason),
            Ev::ExtUnpacked(id, r) => self.ext_unpacked(id, r),
            Ev::ExtAdded(id, folder, r) => self.ext_added(id, folder, r),
            Ev::ExtList(list) => self.ext_list(list),
            Ev::ExtChanged => self.ext_refresh(),
            Ev::Account(r) => self.signed_in(r),
            Ev::GoogleUrl(u) => self.account_url = u,
            Ev::NavFailed(id, url, kind, code) => self.show_error(id, &url, &kind, &code),
            Ev::HttpStatus(id, url, code) => {
                // A website's own error page (with words on it) is left alone; an empty answer gets Halo's page.
                if let Some(v) = self.index(id).and_then(|i| self.tabs[i].view.as_ref()) {
                    let p = self.proxy.clone();
                    let js = "(function(){var b=document.body;if(!b)return '1';var t=(b.innerText||'').trim().length;\
                        var m=b.querySelectorAll('img,video,canvas,svg,iframe,object,embed,input,button').length;\
                        return (t===0&&m===0)?'1':'0'})()";
                    let _ = v.evaluate_script_with_callback(js, move |r| {
                        let _ = p.send_event(Ev::BlankPage(id, url.clone(), code, r.trim_matches('"') == "1"));
                    });
                }
            }
            Ev::BlankPage(id, url, code, blank) => {
                if blank {
                    self.show_error(id, &url, "http", &format!("HTTP_{code}"));
                }
            }
            Ev::Shielded(id, kind) => self.shield_hit(id, kind),
            Ev::Zoomed(id, z) => {
                if let Some(i) = self.index(id) {
                    self.tabs[i].zoom = z;
                    self.push();
                }
            }
            Ev::GoInternal(id, target) => {
                let url = resolve(&self.store.settings, &target);
                if url == HISTORY_URL || url == BOOKMARKS_URL {
                    self.open_url(&url, false);
                } else if let Some(i) = self.index(id) {
                    self.tabs[i].url = url.clone();
                    if let Some(v) = &self.tabs[i].view {
                        let _ = v.load_url(&url);
                    }
                    self.push();
                }
            }
            Ev::PermAsk(tab, id, site, what) => {
                // a question from a side panel is shown over the tab you are on
                let tab = if tab == PANEL_TAB { self.active } else { tab };
                self.perm_asked(tab, id, site, what);
            }
            Ev::Found(cur, total) => {
                let _ = self.ui.evaluate_script(&format!("window.halo&&halo.found({cur},{total})"));
            }
        }
    }
}
