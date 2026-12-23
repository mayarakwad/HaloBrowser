<p align="center"><img src="branding/halo-logo-128.png" width="96" alt="Halo logo"></p>

# Halo

A fast, light web browser for Windows, written in Rust.

**[⬇ Download the latest version](https://github.com/mayarakwad/HaloBrowser/releases/latest)** — get `HaloSetup.exe` and open it.

Pages are drawn by **Blink** and run on the **V8** JavaScript engine (through the Microsoft Edge WebView2 runtime that ships with Windows 10 and 11). Everything around the page — tabs, address bar, themes, settings, downloads and extensions — is Halo's own code.

## Features

- **Minimal interface** — a flat, quiet frame in the spirit of Helium: top tabs (or a side tab list), a pill address bar, no chrome you don't need. It follows Windows' light or dark mode by default. The earlier translucent look is still there as *Settings → Appearance → Interface → Glass*.
- **Private window** — Ctrl+Shift+N (or the mask button at the bottom of the Halo Bar) opens a separate Halo window in a violet look that keeps no history, cookies, form data, sign-ins or session, and deletes its temporary profile when it closes. Your bookmarks and settings are still available.
- **One surface** — the tabs, toolbar and Halo Bar share one colour that takes a little of the page you are on (its theme colour or background), so the window feels like part of the site. Spectrum edges, a comet loading bar, a ring-coloured glow on the address bar and command bar, and monospace labels carry the look of the Halo website. *Settings → Appearance → Blend with the page* turns the tint off.
- **Halo Bar** — a slim bar on the right with Halo's own controls: **Halo Shield**, **page tools** (Reader mode, find in page, zoom, mute, copy link, print, view source, focus mode), **bookmarks**, **history**, **downloads** and **extensions**. Pin an extension to put its button on the bar. Panels slide out next to the page, so nothing covers it.
- **Halo Shield** — stops requests to well-known ad, tracking, fingerprinting and cryptominer hosts before they load, with live counts per page and over time, and a per-site off switch.
- **Halo's own pages** — no more Chromium or Edge screens: "can't reach this page", offline, certificate warnings, HTTP errors and crashes all show a Halo page with plain words, a retry that happens by itself when the connection comes back, and a *Did you mean…?* for mistyped addresses. `chrome://settings`, `edge://history` and friends open Halo's own pages.
- **Reader mode, focus mode, find in page** — Ctrl+Alt+R turns an article into calm text (light, sepia or dark), F11 hides the toolbar and tabs, Ctrl+F finds and highlights every match.
- **Command bar** — Ctrl+K searches open tabs and runs any command.
- **Themes and backgrounds** — 12 built-in themes plus *System*, your own picture as the background, accent colours and dimming. The new tab page uses the same look.
- **Google search by default** — or DuckDuckGo, Bing, Brave Search, Ecosia, Startpage, Qwant, Kagi, or your own engine.
- **Speed** — reopened tabs load only when you open them, unused tabs go to sleep to free memory (tabs playing sound stay awake), and GPU rasterization and zero-copy are switched on.
- **Extensions** — add them from the Chrome Web Store (its “Add to Chrome” button becomes “Add to Halo”), from a link, a .crx/.zip file, or an unpacked folder. Halo asks first, in its own window, and lists in plain words what the extension will be able to do. One-click ad blocking with uBlock Origin Lite.
- **Pop-ups and side panels** — an extension’s button opens its window right beside it, or its side panel docked next to the page (drag the edge to resize).
- **No other browser's windows** — the extension question, the camera / microphone / location question (a bar under the toolbar) and the right-click menu are Halo's own or trimmed of Microsoft's extras (Share, Copilot, Bing search…).
- **Downloads** — a downloads list (Ctrl+J) with open, show in folder, retry, and a choice of save location.
- **Settings** (Ctrl+,) — appearance, start-up and home page, search and address bar, tabs, privacy and security (HTTPS-only, pop-up blocking, clear on quit), site permissions (camera, microphone, location, notifications…), downloads, extensions, system (graphics acceleration, proxy, user agent) and about.
- **Accounts** — sign in with Google or create a Halo account, in the setup wizard or Settings → Account (see [google/README.md](google/README.md) to turn on Google sign-in; the settings are in Google Cloud's **Google Auth Platform**).
- **Animations** — smooth tab, panel and theme transitions, with a switch to turn them off.

## Requirements

- Windows 10 or 11 (64-bit)
- The Microsoft Edge WebView2 Runtime (already installed on Windows 11 and most Windows 10 PCs; otherwise get the “Evergreen” runtime from Microsoft)
- To build it yourself: [Rust](https://rustup.rs) 1.85 or newer with the MSVC toolchain

## Install

Download **HaloSetup.exe** from the [Releases page](https://github.com/mayarakwad/HaloBrowser/releases/latest) and open it. Windows may say *Windows protected your PC* because Halo isn't code-signed yet: click **More info → Run anyway**. The setup wizard:

1. welcomes you (and offers to update an existing install, keeping your data),
2. asks where to install (default `%LOCALAPPDATA%\Programs\Halo`) and whether to add Start menu and desktop shortcuts and register Halo as a web browser,
3. lets you pick a starting theme, side or top tabs, and a search engine,
4. installs — no administrator rights needed,
5. offers to open Halo and to make it your default browser.

Halo then appears in Windows' **Installed apps**, where you can uninstall it (you choose whether to keep your bookmarks and settings). Settings → About Halo also has *Make default* and *Uninstall* buttons.

## Build and run

```
cargo build --release
target\release\halo-browser.exe
```

You can also pass addresses to open: `halo-browser.exe example.com`.

To make the installer, copy the release build and name it `HaloSetup.exe` (the same program opens the setup wizard when its name contains *setup*):

```
copy target\release\halo-browser.exe dist\HaloSetup.exe
```

Every push to GitHub builds Halo automatically (see the **Actions** tab); the finished `HaloSetup.exe` is attached to each run as a download.

## Publishing a release

See [RELEASING.md](RELEASING.md) for a step-by-step guide. In short: publish a release on GitHub with a tag like `v0.2.0` and GitHub builds and attaches `HaloSetup.exe` automatically.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| Ctrl+T / Ctrl+W | New tab / close tab |
| Ctrl+Shift+N | New private window |
| Ctrl+Shift+T | Reopen closed tab |
| Ctrl+L, Alt+D, F6 | Address bar |
| Ctrl+K | Command bar |
| Ctrl+Tab, Ctrl+Shift+Tab | Next / previous tab |
| Ctrl+1…8, Ctrl+9 | Go to tab, last tab |
| Ctrl+D | Bookmark the page |
| Ctrl+J | Downloads |
| Ctrl+H | History (in the Halo Bar) |
| Ctrl+Shift+O | Bookmarks (in the Halo Bar) |
| Ctrl+F | Find in page |
| Ctrl+Alt+R | Reader mode |
| F11 | Focus mode (hide the toolbar and tabs) |
| Ctrl+, | Settings |
| Ctrl+Shift+B | Compact sidebar |
| F5 / Ctrl+R | Reload |
| Ctrl+plus / minus / 0 | Zoom |

## Where your data lives

Settings, bookmarks, history, the session and downloads list are kept in `%LOCALAPPDATA%\HaloBrowser\state.json`; the page engine's data (cookies, cache, extensions) is in `%LOCALAPPDATA%\HaloBrowser\WebData`.

## Project layout

| Path | What it is |
|---|---|
| `src/main.rs` | Start-up, window, event loop, `--screenshot` option |
| `src/common.rs` | Shared types, address rules, search engines, built-in pages |
| `src/app.rs` | Tabs, page views, sleeping tabs, zoom, session |
| `src/features.rs` | Messages from the interface, downloads, extensions |
| `src/engine.rs` | Hooks into the page engine: Halo error pages, certificate warnings, Halo Shield blocking, mute, zoom |
| `src/private.rs` | Private windows: the temporary profile, its lock file and the sweep of old ones (unit tested) |
| `src/pages.rs` | What `chrome://` addresses become and how failures map to Halo's error pages (unit tested) |
| `src/shield.rs` | The Halo Shield host list and matching (unit tested) |
| `src/perms.rs` | An extension's permissions in plain words, for the “Add this extension?” window (unit tested) |
| `src/panel.rs` | Extension pop-up and side panel sizes, places and page scripts (unit tested) |
| `src/ext.rs` | Chrome Web Store download, unpacking, the engine's extension list |
| `src/store.rs` | Settings and saved data |
| `src/capture.rs` | Window screenshot (used by `--screenshot <file.png>`) |
| `src/setup.rs`, `src/setup.html` | Setup wizard and uninstaller |
| `branding/` | The Halo logo: PNG pictures (16–1024 px), `halo.ico` and `halo-logo.svg` (made with `--export-logo <folder>`) |
| `src/logo.rs` | Draws the logo (used for the program icon, the window icon and the logo files) |
| `build.rs` | Draws the app icon and adds it, with version details, to the program |
| `src/ui.html` | The browser frame (tabs, toolbar, Halo Bar and its panels) |
| `src/error.html` | Halo's error page |
| `src/reader.js`, `src/find.js` | Reader mode and find in page (run inside the page) |
| `src/settings.html` | The Settings page (`halo://settings`) |
| `src/newtab.html`, `src/themes.js` | New tab page and themes |
| `MECHANICS.md`, `mechanics.json` | The rules and numbers the browser follows |

## Developer options

- `--screenshot <file.png>` — start, draw, save a picture of the window and exit (uses a separate temporary profile).
- `--setup` / `--uninstall` — open the setup wizard or the uninstaller.
- `--private` — open a private window (what Ctrl+Shift+N does).
- `--theme <id>` and `--layout vertical|horizontal` — start with a given look.
- `--install-ext <store id>` — add a Chrome Web Store extension at start (for testing).
