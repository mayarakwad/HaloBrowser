# Halo browser — mechanics sheet

Rebuild of Thorium (Chromium 138.0.7204.303 fork) as a Rust browser shell.
Pages run on Blink + V8 through the WebView2 runtime; the frame is written in Rust (tao + wry) with an HTML/CSS interface.

## What the original does (evidence)

| Fact | Where it comes from |
|---|---|
| `thorium.exe` is only a launcher: it sets the working folder, loads `chrome.dll` with `LoadLibraryExW` from the `138.0.7204.303` folder and calls its `ChromeMain` export. All browser behaviour lives in `chrome.dll`. | function `0x140028e80` (main_dll_loader_win.cc), evidence ev_1894ce70… |
| Version `138.0.7204.303` | string in function `0x140028e80` |
| `chrome.dll` is 272 MB, above the analysis tools' 256 MiB limit; it was searched as raw bytes instead (not decompiled). | tool refusal (over_limit) |
| Google search template `{google:baseURL}search?q={searchTerms}&…` | byte scan of chrome.dll |
| Other engines carried: DuckDuckGo `duckduckgo.com/?q={searchTerms}` and more | byte scan of chrome.dll |
| New tab page is `chrome://newtab` | byte scan of chrome.dll |
| Thorium-specific options: "Thorium Rectangular Tabs UI", "Thorium Top Bar Icons", "Thorium Custom DNS Config", "Thorium Easter Eggs" | byte scan of chrome.dll |
| Engine switches compiled in: `enable-gpu-rasterization`, `enable-zero-copy`, `enable-parallel-downloading` | byte scan of chrome.dll |
| Zoom steps: Chromium's preset zoom factors 25 %…500 % | Chromium standard (estimated: the table could not be located in chrome.dll) |

## Rules the rebuild follows

- **Address bar**: text with a scheme opens as is; a single word that looks like a host (`name.tld`, `localhost`, an IPv4 address, optional port/path) opens as `https://` (`http://` for localhost/IP); anything else is searched.
- **Default search engine: Google** — `https://www.google.com/search?q=<terms>` (spaces → `+`). Choices: Google, DuckDuckGo, Bing, Brave Search, Ecosia.
- **Tabs**: new tabs open right after the current one. Closing the current tab selects the tab that takes its place (the one to its right, else the last). Closing the last tab closes the window (as Chromium). Up to 25 closed tabs can be reopened (Ctrl+Shift+T). Ctrl+1…8 jump to that tab, Ctrl+9 to the last one. Double-click or right-click a tab pins it; pinned tabs gather at the start. Drag to reorder.
- **Links that open a new window** become a foreground tab; sized pop-ups (sign-in windows) keep their own window.
- **Zoom**: steps 25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500 %.
- **Speed**:
  - Restored tabs come back asleep and only load when opened (fast start).
  - Sleeping tabs: a tab not viewed for 30 minutes (setting: never/5/15/30/60) is unloaded; the visible tab and tabs playing sound are never put to sleep.
  - The same Blink switches as the original: GPU rasterization, zero-copy, parallel downloading.
- **Interface** (1.2, minimal like Helium; 1.3 adds the blend, private window and spectrum edges below): flat greys, top tabs by default (new installs) or a vertical sidebar (248 px, compact 64 px with Ctrl+Shift+B); pill address bar with chips for mute, zoom and Reader; command bar (Ctrl+K) for tabs, commands and themes; address suggestions from open tabs, bookmarks and history (history keeps up to 2000 sites). Settings → Appearance → Interface switches to *Glass*, the earlier translucent frame over the theme background. The default theme *System* follows Windows' light/dark mode (read from the registry and from the page's colour scheme); every other theme keeps its own light/dark choice, its accent, and its background on the new tab page (and on the whole window in Glass). People who already had Halo keep their saved theme and tab position.
- **Themes and backgrounds**: 12 built-in themes (Aurora, Dynamic (animated), Storm, Sunset, Ocean, Forest, Midnight, Graphite, Rose, Lavender, Sand, Paper), your own picture as background (up to 25 MB) with light/dark text choice, accent colour, background dimming 0–70 %. The new tab page uses the same background.
- **Animations** (Settings → Motion, on by default): new tabs open a gap and glide in without bouncing (300 ms; tab rows are updated in place so the motion is never cut short), new tab pages show the theme colour instead of a white flash and fade in as one piece, closed tabs shrink away (170 ms), the chosen tab's accent bar grows, panels, the command bar and suggestions ease open with staggered rows, theme backgrounds cross-fade (700 ms), buttons react on hover/press, the logo spins faster while pages load, the loading bar shimmers, and the new tab page fades in with floating accent glows and a blinking clock colon. Turning it off stops all motion.
- **New tab page**: the Halo ring, a greeting ("Good *afternoon*." with the time of day in serif italic, as in the website's headings) with the time and date, search box (current engine, `Ctrl K` hint opens the command bar), up to 8 shortcuts (bookmarks first, then most visited sites, one per site, tinted in the ring's five colours), a one-line tip, Halo Shield's running total, Customize button.

## Private window and blend (1.3)

- **Private window** (Ctrl+Shift+N, the mask button at the bottom of the Halo Bar, the command bar, Settings → Privacy & security): starts another copy of Halo with `--private`. That copy reads the bookmarks and settings but writes nothing: no history, session, downloads list or settings are saved (the one place saved data is written is skipped), the extensions are off, and the history, session and downloads it shows start empty. Every view runs in the engine's InPrivate mode on a temporary profile folder `%TEMP%\HaloPrivate-<process id>` that holds a lock file for as long as the window is open; the folder is deleted when the window closes, and a later private window sweeps any folder whose lock nobody holds (crash, files Windows still had open). Downloaded files and bookmarks made in it are kept (as in other browsers). The window has its own violet look (a *Private* pill by the tabs, violet ring and glow) and a new tab page that says what it does and does not hide.
- **Blend**: the page reports its theme colour (or, failing that, its background colour) to the frame. The tabs, toolbar and Halo Bar mix 14 % of it into the frame colour (20 % on dark; loud colours are toned down by up to half), with the address bar and panels shifted to match, fading over 450 ms. Halo's own pages and the Glass style keep the plain frame. Turn off with Settings → Appearance → Blend with the page.
- **Spectrum edges** (the Halo ring's gold, rose, lilac, sky and mint): the active tab's bar, the loading bar (a comet with a glow), the address bar and command bar edge, the open Halo Bar item, the Shield counters; faint glows in the window corners; monospace micro-labels. In a private window the spectrum is violet.

## Halo Bar and panels (1.2)

- A 44 px rail on the right of the page (Settings → Appearance → Halo Bar; on by default) with: Halo Shield (badge = requests stopped on this page), Page tools, Bookmarks, History, Downloads (badge = running downloads), Extensions, then the pinned extensions, then Themes.
- Panels open in a 320 px dock beside the page: the page area shrinks instead of being covered. Esc or the × closes it. The command bar, address suggestions and the theme panel still cover the page (they hide it while open).
- **Page tools**: Reader mode, find in page (Enter / Shift+Enter, match count), zoom − / + / reset, copy link, print, mute tab, view source, pin tab, focus mode, sleep other tabs, duplicate tab.
- **Focus mode** (F11 or the command bar): hides the tab strip, toolbar and Halo Bar; a thin strip with the window buttons and *Exit focus mode* stays.
- **Reader mode** (Ctrl+Alt+R, the *Reader* chip in the address bar appears when the page looks like an article): the part of the page with the most paragraph text is shown, cleaned, in an isolated overlay with title, byline, reading time, light / sepia / dark and A− / A+; Esc closes it. Nothing is sent anywhere.
- **Find in page** uses the CSS Custom Highlight API inside the page (all matches yellow, the current one orange).
- Shortcuts added: Ctrl+F find, Ctrl+H history, Ctrl+Shift+O bookmarks, Ctrl+Alt+R Reader, F11 focus mode.

## Halo Shield (1.2)

- Blocks sub-resource requests (not the page you are on) to a built-in list of about 140 ad, tracker, fingerprinting and cryptominer hosts, matched on the host and its sub-domains. The page itself is never blocked, and neither is a request from a site to its own host (so a site that *is* a listed company keeps working).
- The list is deliberately conservative (no tag managers, no analytics dashboards, no CDNs) so pages don't break. For full ad blocking, uBlock Origin Lite is one click away in Settings → Privacy & security.
- Counters: per page (reset when a new page loads), all time, and the last seven days; shown in the Halo Bar's Shield panel, Settings → Privacy & security, and the new tab page.
- Off switch for everything (Settings) and for one site (Shield panel; listed in Settings where it can be turned on again). Takes effect on the next load.

## Halo's own questions (1.3.1)

- The engine would ask "Add *name* to Microsoft Edge?" when the Chrome Web Store's own install button is pressed. Halo takes that over inside the store page (`CONTENT_JS`): `chrome.webstorePrivate.beginInstall*` / `install` are replaced (answering "user cancelled" so the store resets), a capture-phase click on "Add to Chrome" is caught as a fallback, and the label reads "Add to Halo". Both send `{t:'ext', id}`; Halo only accepts it from a tab that is on the store itself.
- Every install (store, link, file, unpacked folder) is unpacked first and then waits in `App.pending_ext`. The frame shows "Add *name* to Halo?" with the extension's icon, version and what it can do (`perms.rs`, from the manifest's permissions, host permissions and content-script sites). Add hands the folder to the engine; Cancel deletes what was downloaded (never a folder the person picked, never the files of an extension already added). Escape cancels.
- Permission questions: the engine's `PermissionRequested` event is handled in `engine.rs` after wry's own handler. If Settings already said allow or block, nothing changes; if it is still undecided, the request is held (deferral) and Halo shows a bar under the toolbar (page stays visible, only shrinks). Allow / Block are remembered by the engine for that site; the ✕ answers "no" without remembering. A tab that navigates, sleeps or closes answers "no". Kinds Halo has no words for keep the engine's own pop-up.
- The right-click menu keeps the engine's ordinary items; entries whose name or label mention Microsoft, Edge, Bing, Copilot, Share, Web capture, Collections, Immersive Reader or Read aloud are removed, with stray separators (`pages::is_foreign_menu_item`, `separators_to_drop`).
- Still the engine's own: the PDF viewer, DevTools (F12), print preview, JavaScript alert / confirm dialogs, the sign-in dialog of password-protected sites, and the SmartScreen warning for dangerous sites (turn it off in Settings → Privacy & security).

## Extension pop-ups and side panels (1.4)

- An extension's button (pinned on the Halo Bar, or in the Extensions panel) opens its pop-up as a small window beside the button, as other browsers do under their toolbar. The window is as big as the page's content asks for, up to 800 × 600, and follows it while it changes. Esc, a click anywhere else, pressing the button again or `window.close()` closes it; links in it open as tabs.
- An extension with a side panel (and no pop-up) opens it docked beside the page, which shrinks to make room. The panel has its own header (reload, open in a tab, close) and a left edge you can drag; the width is remembered. It stays while you switch tabs. The page it shows is the manifest's `side_panel.default_path`, or, for extensions that choose it in code, the page in their folder named like a side panel.
- Both are page views in the same engine profile as the tabs, so the extension runs in them. What the extension can learn about your tabs from there is up to the engine (WebView2), and `chrome.sidePanel.open()` called by an extension on its own is not handled.

## Halo's own pages (1.2)

- The engine's built-in error pages are switched off. A failed page load becomes `halo.localhost/error` with the failed address in it; the address bar still shows the failed address, Reload and Back work, and the failed address is what a saved session keeps.
- Kinds: offline, site not found (with *Did you mean…?* for typos in common sites), connection refused / cut / too slow / unreachable, too many redirects, sign-in required, bad response, certificate problems, tab crashed, HTTP 4xx/5xx with an empty body (a page with content is shown as the site sent it), and *not part of Halo* for unknown internal addresses.
- Offline-type errors retry by themselves when Windows reports the connection is back.
- Certificate errors stop the load; *Advanced → Continue (unsafe)* allows that host for this session only.
- `chrome://`, `edge://`, `about:`, `brave://`, `opera://`, `vivaldi://` addresses are translated: settings (and its sections), new tab, history and bookmarks open Halo's own pages; anything else shows the *not part of Halo* page. `about:blank` is left alone.

## Settings page (halo://settings, Ctrl+,)

Sections in the style of privacy-first Chromium browsers such as Helium (the exact Helium option list was not available to check; every option below is implemented, values estimated):

- **Appearance**: interface style (Minimal / Glass), Halo Bar, theme, top/side tabs, compact sidebar, toolbar density (comfortable/compact), corners (rounded/square), bookmarks bar, home button, animations, default page zoom (67–200 %), new tab greeting and shortcuts.
- **On start-up & home**: continue where I left off (default) / new tab / home page; home page address (empty = new tab page).
- **Search & address bar**: Google (default), DuckDuckGo, Bing, Brave Search, Ecosia, Startpage, Qwant, Kagi, or a custom engine (address with `%s`); suggestions on/off; full addresses on/off (default off: `https://` and `www.` hidden until you click the address bar).
- **Tabs**: new tabs next to the current one (default) or at the end; close window with last tab (default on, as Chromium); sleeping tabs (never/5/15/30/60/120 min); sleep others now.
- **Privacy & security**: Halo Shield (on/off, counters, sites where it is off), one-click ad and tracker blocking (uBlock Origin Lite from the Chrome Web Store), HTTPS-only (public `http://` addresses are reopened over `https://`; localhost, private IPs and single-word hosts are left alone), block pop-up windows, JavaScript, autoplay, form autofill (new tabs), clear history on quit, clear cookies and site data on quit (done at the next start, before any site loads), clear now buttons.
- **Site permissions**: camera, microphone, location, notifications, clipboard reading, multiple downloads — Ask (engine prompt) / Allow / Block, applied live.
- **Downloads**: list (newest first, up to 200) with bytes received, open, show in folder, retry, remove, clear; location (default the Windows Downloads folder), ask where to save each file, highlight the downloads button. Files that already exist get " (1)", " (2)"… A blank tab that only started a download closes itself.
- **Extensions**: add from a Chrome Web Store link or id (downloaded as a CRX for Chromium 138.0.7204.303, unpacked, loaded into the engine profile), "Add to Halo" button in the address bar on Web Store pages, install from a .crx/.zip, load unpacked folder, on/off, remove, open the pop-up, side panel or options page, popular list. The engine's built-in Microsoft helpers are hidden.
- **System** (after restart): graphics acceleration, allow extensions, proxy (`http://host:port` or `socks5://host:port`); custom user agent for new tabs; Restart now.
- **About**: version, engine (Chromium version read from the engine), data folder, reset settings.

## Setup wizard and uninstaller

- The same program is the installer: named `HaloSetup.exe` (any name containing "setup" or "install") or started with `--setup`, it opens the wizard; `--uninstall` opens the uninstaller.
- Steps: Welcome (offers to update an existing install) → Location (default `%LOCALAPPDATA%\Programs\Halo`, Start menu shortcut, desktop shortcut, register as a web browser — all on by default) → Look (theme with System preselected, top/side tabs with top tabs preselected, search engine with Google preselected) → Install (progress) → Finish (open Halo now, make default browser).
- Per-user install, no administrator rights: copies the program as `Halo.exe`, writes the "Installed apps" entry (name, version, icon, size, install date, uninstall command) and, when chosen, the browser registration (http/https and .htm/.html/.pdf/.svg/.webp) so Windows' Default apps can pick Halo.
- Updating moves a running older copy aside (`Halo.old.exe`) instead of failing.
- Uninstall removes shortcuts, the browser registration and the "Installed apps" entry, optionally the browsing data, then the program folder once the uninstaller has closed (only a folder named Halo).
- Without the WebView2 runtime the installer explains what is missing and opens Microsoft's download page.
- The program carries its icon (16–256 px) and version details.

## Accounts

- Setup wizard step 2 "Account" (Welcome → Account → Location → Look → Install → Finish) and Settings → Account; a person button in the toolbar shows the signed-in picture or initial.
- **Continue with Google**: OAuth 2.0 for desktop apps — the person signs in in their own web browser; Google returns to a one-time `http://127.0.0.1:<port>` address; PKCE (S256) and a random state protect it; scopes `openid email profile`; waits up to 5 minutes, can be cancelled. Halo keeps only name, email and picture address — no Google tokens.
- The Google client comes from the first `google/*.json` file (a "Desktop app" OAuth client) or the `HALO_GOOGLE_CLIENT_JSON` setting at build time; without it the button is shown greyed out. The file is git-ignored; GitHub builds read it from the `GOOGLE_CLIENT_JSON` secret.
- **Halo account** (on this computer): name, email, password of at least 8 characters, stored as a salted SHA-256 hash stretched 120,000 times; log in again after signing out; can be removed in Settings.
- Signing in or out never deletes bookmarks, history or settings.

## Files on this computer

- The installer registers Halo for .htm, .html, .shtml, .xhtml, .svg, .webp and .pdf, so Windows lists it under *Open with* and Default apps.
- A file path Windows passes (`C:\folder\file.pdf`, `\\server\share\page.htm`, with or without quotes) opens as a `file:///` page instead of being searched; typing such a path in the address bar does the same. PDFs open in the engine's PDF viewer (zoom, search, print, save).


## Downloads (1.1.3)

- Progress comes from the engine itself: bytes received and total size, shown about once a second as `x MB of y MB (n%)` with a progress bar (an animated bar when the size is unknown).
- Pause, Resume and Cancel for running downloads; finished ones have Open and Show in folder; cancelled or failed ones have Retry, which fetches again in a hidden background tab (the page you're on, e.g. Settings, stays).
- Why a download stopped is shown in plain words: Cancelled, Blocked (harmful file, Windows policy, virus check), disk full, no permission, network dropped/timed out, website refused, file gone.
- A tab opened only to fetch a file is taken off the tab strip but kept alive in the background until the download ends (closing it would stop the download). A page that starts a download keeps its own address and stops its loading spinner.
- Microsoft Defender SmartScreen checks downloads and sites (Settings → Privacy & security; on by default; takes effect after a restart).

