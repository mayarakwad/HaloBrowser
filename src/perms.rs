//! What an extension may do, in plain words, for Halo's own "Add this extension?" window.
//! (The engine would show its own Microsoft Edge window for this; Halo shows its own.)
//!
//! Pure text work with no dependencies, so it can be tested on its own.

/// What the extension can do, ready to show.
#[derive(Debug, Default, PartialEq)]
pub struct Described {
    /// One plain sentence per thing the extension can do, widest access first.
    pub lines: Vec<String>,
    /// It can read and change every website you open.
    pub broad: bool,
}

/// A match pattern that covers every website (`<all_urls>`, `*://*/*`, `https://*/*`…).
fn all_sites(p: &str) -> bool {
    let p = p.trim();
    if p == "<all_urls>" {
        return true;
    }
    let Some((scheme, rest)) = p.split_once("://") else { return false };
    matches!(scheme, "*" | "http" | "https") && (rest == "*/*" || rest == "*" || rest == "*/")
}

/// The website a match pattern points at (`https://*.example.com/path` becomes `example.com`).
fn site_of(p: &str) -> Option<String> {
    let (scheme, rest) = p.trim().split_once("://")?;
    if !matches!(scheme, "*" | "http" | "https") {
        return None;
    }
    let host = rest.split('/').next()?.trim_start_matches("*.").trim_start_matches("www.");
    if host.is_empty() || host == "*" || host.contains('*') {
        return None;
    }
    Some(host.to_string())
}

/// Is this entry of `permissions` really a website pattern (older extensions list sites there)?
pub fn is_site_pattern(p: &str) -> bool {
    p == "<all_urls>" || p.contains("://")
}

/// Turn an extension's permission names and website patterns into plain sentences.
/// `sites` holds every website pattern it asks for (host permissions and the pages its
/// content scripts run on).
pub fn describe(permissions: &[String], sites: &[String]) -> Described {
    let mut out = Described::default();

    // 1. websites
    if sites.iter().any(|s| all_sites(s)) {
        out.broad = true;
        out.lines.push("Read and change all your data on all websites".into());
    } else {
        let mut names: Vec<String> = Vec::new();
        for s in sites {
            if let Some(h) = site_of(s) {
                if !names.contains(&h) {
                    names.push(h);
                }
            }
        }
        match names.len() {
            0 => {}
            1..=3 => out.lines.push(format!("Read and change your data on {}", names.join(", "))),
            n => out.lines.push(format!("Read and change your data on {n} websites")),
        }
    }

    // 2. everything else, in a fixed order
    let has = |name: &str| permissions.iter().any(|p| p == name);
    let table: [(&[&str], &str); 24] = [
        (&["debugger"], "Use the page debugger, which gives it full control over pages"),
        (&["nativeMessaging"], "Talk to other programs on your computer"),
        (&["history", "webNavigation"], "Read your browsing history"),
        (&["tabs"], "See the titles and addresses of your open tabs"),
        (&["tabGroups"], "See and organize your tab groups"),
        (&["bookmarks"], "Read and change your bookmarks"),
        (&["downloads"], "Manage your downloads"),
        (&["downloads.open"], "Open the files you download"),
        (&["notifications"], "Show notifications"),
        (&["geolocation"], "Know your location"),
        (&["clipboardRead"], "Read what you copy and paste"),
        (&["clipboardWrite"], "Change what you copy and paste"),
        (&["management"], "Manage your other extensions"),
        (&["proxy"], "Control how Halo connects to the internet"),
        (&["privacy"], "Change your privacy settings"),
        (&["contentSettings"], "Change what sites may do, such as use the camera or your location"),
        (&["browsingData"], "Delete your browsing data"),
        (&["topSites"], "See the sites you visit most"),
        (&["sessions"], "See your recently closed tabs"),
        (&["declarativeNetRequest"], "Block content on any page"),
        (&["tabCapture", "pageCapture"], "Record or save what is on a tab"),
        (&["desktopCapture"], "Record your screen"),
        (&["identity.email"], "Know your email address"),
        (&["webRequestBlocking"], "Change the requests that pages make"),
    ];
    for (names, line) in table {
        if names.iter().any(|n| has(n)) {
            out.lines.push(line.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn all_websites_is_broad() {
        for p in ["<all_urls>", "*://*/*", "https://*/*", "http://*/*"] {
            let d = describe(&[], &v(&[p]));
            assert!(d.broad, "{p}");
            assert_eq!(d.lines, v(&["Read and change all your data on all websites"]));
        }
    }

    #[test]
    fn a_few_sites_are_named() {
        let d = describe(&[], &v(&["https://*.claude.ai/*", "https://www.example.com/a/*", "https://claude.ai/x"]));
        assert!(!d.broad);
        assert_eq!(d.lines, v(&["Read and change your data on claude.ai, example.com"]));
    }

    #[test]
    fn many_sites_are_counted() {
        let s: Vec<String> = (0..5).map(|i| format!("https://site{i}.com/*")).collect();
        assert_eq!(describe(&[], &s).lines, v(&["Read and change your data on 5 websites"]));
    }

    #[test]
    fn other_schemes_are_not_websites() {
        let d = describe(&[], &v(&["file:///*", "chrome://favicon/*"]));
        assert!(d.lines.is_empty() && !d.broad);
    }

    #[test]
    fn the_claude_extension_in_the_screenshot() {
        let d = describe(
            &v(&["debugger", "downloads", "notifications", "nativeMessaging", "tabGroups", "storage", "activeTab"]),
            &v(&["<all_urls>"]),
        );
        assert!(d.broad);
        assert_eq!(
            d.lines,
            v(&[
                "Read and change all your data on all websites",
                "Use the page debugger, which gives it full control over pages",
                "Talk to other programs on your computer",
                "See and organize your tab groups",
                "Manage your downloads",
                "Show notifications",
            ])
        );
    }

    #[test]
    fn quiet_permissions_say_nothing() {
        let d = describe(&v(&["storage", "activeTab", "alarms", "contextMenus", "scripting"]), &[]);
        assert!(d.lines.is_empty() && !d.broad);
    }

    #[test]
    fn site_patterns_are_told_apart() {
        assert!(is_site_pattern("<all_urls>") && is_site_pattern("https://a.com/*"));
        assert!(!is_site_pattern("tabs") && !is_site_pattern("downloads.open"));
    }
}
