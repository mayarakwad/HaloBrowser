//! Halo's own pages: what `chrome://` and `edge://` addresses turn into, and the plain-words
//! error pages that replace the engine's "This site can't be reached" screens.
//!
//! Nothing here depends on the page engine, so it can be tested on its own.

/// The error page (served by Halo itself). Query: `k` kind, `c` code, `u` the address that failed.
pub const ERROR_URL: &str = "http://halo.localhost/error";

/// Why a page could not be shown. `kind` picks the words on the error page, `code` is the
/// short technical name shown under "Details".
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Failure {
    pub kind: &'static str,
    pub code: &'static str,
}

/// Turn the engine's web error status (the numbers of `COREWEBVIEW2_WEB_ERROR_STATUS`) into a
/// failure. `None` means "not an error worth a page" (the person pressed Stop, or a download took over).
pub fn classify(status: i32) -> Option<Failure> {
    let f = |kind, code| Some(Failure { kind, code });
    match status {
        1 => f("cert", "CERT_COMMON_NAME_INVALID"),
        2 => f("cert", "CERT_DATE_INVALID"),
        3 => f("cert", "CLIENT_CERT_ERROR"),
        4 => f("cert", "CERT_REVOKED"),
        5 => f("cert", "CERT_AUTHORITY_INVALID"),
        6 => f("unreachable", "ADDRESS_UNREACHABLE"),
        7 => f("timeout", "TIMED_OUT"),
        8 => f("bad", "INVALID_HTTP_RESPONSE"),
        9 => f("reset", "CONNECTION_ABORTED"),
        10 => f("reset", "CONNECTION_RESET"),
        11 => f("offline", "INTERNET_DISCONNECTED"),
        12 => f("refused", "CONNECTION_REFUSED"),
        13 => f("dns", "NAME_NOT_RESOLVED"),
        14 => None,
        15 => f("redirect", "TOO_MANY_REDIRECTS"),
        17 | 18 => f("auth", "AUTH_REQUIRED"),
        _ => f("bad", "FAILED"),
    }
}

/// Percent-encode like JavaScript's `encodeURIComponent`.
pub fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'!' | b'*' | b'\'' | b'(' | b')' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Undo `pct_encode` (and `+` as a space, as in a query string).
pub fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let h = |c: u8| (c as char).to_digit(16);
                match (h(b[i + 1]), h(b[i + 2])) {
                    (Some(a), Some(c)) => {
                        out.push((a * 16 + c) as u8);
                        i += 3;
                    }
                    _ => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The address of the error page for `url`.
pub fn error_url(kind: &str, code: &str, url: &str) -> String {
    format!("{ERROR_URL}?k={}&c={}&u={}", pct_encode(kind), pct_encode(code), pct_encode(url))
}

pub fn is_error_page(url: &str) -> bool {
    url.starts_with(ERROR_URL) && matches!(url.as_bytes().get(ERROR_URL.len()), None | Some(b'?') | Some(b'#'))
}

/// The address that failed, from an error page address (None if `url` is not one).
pub fn failed_url(url: &str) -> Option<String> {
    if !is_error_page(url) {
        return None;
    }
    let query = url.split_once('?')?.1.split('#').next().unwrap_or("");
    query.split('&').find_map(|kv| kv.strip_prefix("u=")).map(pct_decode)
}

/// Where a `chrome://`, `edge://` or `about:` address goes inside Halo. Addresses that only make
/// sense in another browser (flags, net-internals, sync…) open the "not available" page.
///
/// Returns a `halo://` address (see `common::resolve`), or `None` when `url` is not such an address.
pub fn internal_target(url: &str) -> Option<String> {
    let lower = url.trim().to_lowercase();
    let rest = ["chrome://", "edge://", "about:", "chrome-search://local-ntp", "brave://", "opera://", "vivaldi://", "helium://"]
        .iter()
        .find_map(|p| lower.strip_prefix(p).map(|r| (*p, r)))?;
    let (prefix, rest) = rest;
    if prefix == "about:" && (rest.is_empty() || rest == "blank" || rest.starts_with("blank#") || rest.starts_with("blank?") || rest.starts_with("srcdoc")) {
        return None;
    }
    if prefix == "chrome-search://local-ntp" {
        return Some("halo://newtab".into());
    }
    let rest = rest.trim_start_matches('/');
    let mut parts = rest.splitn(2, ['/', '?', '#']);
    let name = parts.next().unwrap_or("");
    let sub = parts.next().unwrap_or("").trim_matches('/');
    let section = |s: &str| format!("halo://settings/{s}");
    Some(match name {
        "" | "newtab" | "new-tab-page" | "new-tab-page-third-party" | "welcome" | "start" => "halo://newtab".into(),
        "settings" | "preferences" => match sub.split(['/', '?']).next().unwrap_or("") {
            "" => "halo://settings".into(),
            "privacy" | "security" | "cookies" | "content" | "siteData" | "safety" | "clearbrowserdata" => section("privacy"),
            "search" | "searchengines" => section("search"),
            "appearance" | "fonts" => section("appearance"),
            "downloads" => section("downloads"),
            "extensions" => section("extensions"),
            "onstartup" => section("startup"),
            "system" => section("system"),
            "help" | "about" => section("about"),
            "people" | "syncsetup" | "manageprofile" | "profiles" => section("account"),
            _ => "halo://settings".into(),
        },
        "history" | "history-sync" => "halo://history".into(),
        "bookmarks" | "bookmarks-manager" => "halo://bookmarks".into(),
        "downloads" => section("downloads"),
        "extensions" | "extensions-internals" => section("extensions"),
        "version" | "about" | "help" | "components" | "management" => section("about"),
        "privacy" | "privacy-sandbox" => section("privacy"),
        _ => {
            return Some(error_url("internal", &format!("{prefix}{name}"), url.trim()));
        }
    })
}

/// Is this entry of the engine's right-click menu one of Microsoft's extras (Share, Web capture,
/// Copilot, Bing search, Collections…)? Halo removes those and keeps the ordinary items.
pub fn is_foreign_menu_item(name: &str, label: &str) -> bool {
    let t = format!("{} {}", name, label).to_lowercase();
    [
        "bing", "edge", "microsoft", "copilot", "share", "web capture", "webcapture", "web select", "webselect",
        "collections", "immersive", "read aloud", "readaloud", "search the web", "searchweb",
    ]
    .iter()
    .any(|k| t.contains(k))
}

/// After items were removed from a menu: which separators to take out too (leading, trailing and
/// doubled ones). `is_separator` has one entry per item; the answer is highest index first.
pub fn separators_to_drop(is_separator: &[bool]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut kept_any = false;
    let mut last_was_sep = false;
    for (i, &sep) in is_separator.iter().enumerate() {
        if sep {
            if !kept_any || last_was_sep {
                out.push(i);
            } else {
                last_was_sep = true;
            }
        } else {
            kept_any = true;
            last_was_sep = false;
        }
    }
    // a separator kept just before the end goes too
    let mut i = is_separator.len();
    while i > 0 {
        i -= 1;
        if !is_separator[i] {
            break;
        }
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out.sort_unstable_by(|a, b| b.cmp(a));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_error_numbers_become_plain_kinds() {
        assert_eq!(classify(13), Some(Failure { kind: "dns", code: "NAME_NOT_RESOLVED" }));
        assert_eq!(classify(11).unwrap().kind, "offline");
        assert_eq!(classify(12).unwrap().kind, "refused");
        assert_eq!(classify(7).unwrap().kind, "timeout");
        assert_eq!(classify(2).unwrap().kind, "cert");
        assert_eq!(classify(14), None, "Stop must not show an error page");
        assert_eq!(classify(99).unwrap().kind, "bad");
    }

    #[test]
    fn percent_coding_round_trips() {
        for s in ["https://example.com/a b?x=1&y=ü#z", "a+b", "100%", "%zz", "日本語"] {
            assert_eq!(pct_decode(&pct_encode(s)), s, "{s}");
        }
        assert_eq!(pct_decode("a+b%20c"), "a b c");
        assert_eq!(pct_decode("50%"), "50%");
    }

    #[test]
    fn error_page_addresses_carry_the_failed_address() {
        let u = error_url("dns", "NAME_NOT_RESOLVED", "https://nope.example/path?q=a b&r=1");
        assert!(is_error_page(&u));
        assert_eq!(failed_url(&u).as_deref(), Some("https://nope.example/path?q=a b&r=1"));
        assert!(!is_error_page("http://halo.localhost/errors"));
        assert!(!is_error_page("https://example.com/error"));
        assert_eq!(failed_url("http://halo.localhost/newtab"), None);
    }

    #[test]
    fn other_browsers_pages_open_halo_pages() {
        assert_eq!(internal_target("chrome://settings").as_deref(), Some("halo://settings"));
        assert_eq!(internal_target("edge://settings/privacy").as_deref(), Some("halo://settings/privacy"));
        assert_eq!(internal_target("chrome://history/").as_deref(), Some("halo://history"));
        assert_eq!(internal_target("EDGE://Downloads").as_deref(), Some("halo://settings/downloads"));
        assert_eq!(internal_target("chrome://newtab").as_deref(), Some("halo://newtab"));
        assert_eq!(internal_target("about:version").as_deref(), Some("halo://settings/about"));
        assert_eq!(internal_target("chrome://extensions").as_deref(), Some("halo://settings/extensions"));
        assert_eq!(internal_target("about:blank"), None);
        assert_eq!(internal_target("https://example.com"), None);
        assert_eq!(internal_target("chrome-extension://abc/popup.html"), None);
        let flags = internal_target("chrome://flags").unwrap();
        assert!(is_error_page(&flags));
        assert!(flags.contains("k=internal"));
    }

    #[test]
    fn microsoft_extras_leave_the_menu() {
        for (n, l) in [("share", "Share"), ("webCapture", "Web capture"), ("other", "Search Bing for \"x\""), ("other", "Ask Copilot"),
                       ("other", "Add page to Collections"), ("other", "Open in Microsoft Edge")] {
            assert!(is_foreign_menu_item(n, l), "{n} {l}");
        }
        for (n, l) in [("back", "Back"), ("saveAs", "Save as"), ("copy", "Copy"), ("selectAll", "Select all"),
                       ("inspectElement", "Inspect"), ("openLinkInNewWindow", "Open link in new window")] {
            assert!(!is_foreign_menu_item(n, l), "{n} {l}");
        }
    }

    #[test]
    fn stray_separators_are_removed() {
        // item, sep, (removed item), sep, item, sep
        assert_eq!(separators_to_drop(&[false, true, true, false, true]), vec![4, 2]);
        assert_eq!(separators_to_drop(&[true, false, true, false]), vec![0]);
        assert_eq!(separators_to_drop(&[false, false]), Vec::<usize>::new());
        assert_eq!(separators_to_drop(&[true, true]), vec![1, 0]);
    }
}
