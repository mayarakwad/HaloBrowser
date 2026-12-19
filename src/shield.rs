//! Halo Shield: a built-in list of well-known advertising, tracking, fingerprinting and
//! crypto-mining hosts that are stopped before they load.
//!
//! The list is deliberately conservative: only hosts that exist to serve ads or to watch you.
//! Hosts that also serve real products (analytics dashboards, sign-in widgets, CDNs) are never
//! listed, or only through their tracking-only sub-hosts, so sites keep working. It does not
//! replace a full content blocker such as uBlock Origin Lite (Settings → Privacy & security);
//! the two work together.
//!
//! Nothing here depends on the page engine, so it can be tested on its own.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind {
    Ads = 0,
    Trackers = 1,
    Fingerprinting = 2,
    Miners = 3,
}

impl Kind {
    pub fn index(self) -> usize {
        self as usize
    }
}

use Kind::{Ads as A, Fingerprinting as F, Miners as M, Trackers as T};

/// (host, kind). A host also covers all its sub-hosts: `doubleclick.net` blocks `ad.doubleclick.net`.
const LIST: &[(&str, Kind)] = &[
    // Advertising networks and exchanges
    ("doubleclick.net", A), ("googlesyndication.com", A), ("googleadservices.com", A), ("adservice.google.com", A),
    ("2mdn.net", A), ("adnxs.com", A), ("adsrvr.org", A), ("adform.net", A),
    ("amazon-adsystem.com", A), ("criteo.com", A), ("criteo.net", A), ("casalemedia.com", A), ("openx.net", A),
    ("pubmatic.com", A), ("rubiconproject.com", A), ("smartadserver.com", A), ("taboola.com", A),
    ("outbrain.com", A), ("revcontent.com", A), ("mgid.com", A), ("teads.tv", A), 
    ("moatads.com", A), ("adsafeprotected.com", A), ("serving-sys.com", A), ("yieldmo.com", A),
    ("sharethrough.com", A), ("indexww.com", A), ("bidswitch.net", A), ("contextweb.com", A), ("lijit.com", A),
    ("33across.com", A), ("triplelift.com", A), ("gumgum.com", A), ("spotxchange.com", A), ("spotx.tv", A),
    ("tapad.com", A), ("bluekai.com", A), ("exelator.com", A), ("krxd.net", A), ("rlcdn.com", A),
    ("demdex.net", A), ("everesttech.net", A), ("adsymptotic.com", A), ("simpli.fi", A), ("yieldlab.net", A),
    ("ads-twitter.com", A), ("an.facebook.com", A), ("adtechus.com", A), ("popads.net", A), ("propellerads.com", A), ("exoclick.com", A),
    ("juicyads.com", A), ("trafficjunky.net", A), ("clickadu.com", A), ("adcolony.com", A), ("inmobi.com", A),
    ("addthis.com", A), ("addthisedge.com", A), ("sharethis.com", A), ("zedo.com", A), ("adroll.com", A),
    ("quantserve.com", A), ("quantcount.com", A),
    // Analytics and behaviour tracking
    ("google-analytics.com", T), ("scorecardresearch.com", T), ("chartbeat.com", T), ("chartbeat.net", T),
    ("static.hotjar.com", T), ("script.hotjar.com", T), ("vars.hotjar.com", T), ("in.hotjar.com", T),
    ("api.mixpanel.com", T), ("mxpnl.com", T), ("api.segment.io", T), ("cdn.segment.com", T),
    ("api.amplitude.com", T), ("api2.amplitude.com", T), ("cdn.amplitude.com", T),
    ("heapanalytics.com", T), ("rs.fullstory.com", T), ("edge.fullstory.com", T),
    ("cdn.mouseflow.com", T), ("o2.mouseflow.com", T), ("clarity.ms", T), ("bat.bing.com", T),
    ("analytics.twitter.com", T), ("px.ads.linkedin.com", T), ("snap.licdn.com", T),
    ("analytics.tiktok.com", T), ("ct.pinterest.com", T), ("trk.pinterest.com", T), ("tr.snapchat.com", T),
    ("sc-static.net", T), ("nr-data.net", T), ("script.crazyegg.com", T), ("luckyorange.com", T),
    ("luckyorange.net", T), ("inspectlet.com", T), ("rec.smartlook.com", T), ("web-sdk.smartlook.com", T),
    ("lr-ingest.io", T), ("static.getclicky.com", T), ("in.getclicky.com", T), ("c.statcounter.com", T),
    ("omtrdc.net", T), ("2o7.net", T), ("pixel.facebook.com", T), ("stats.wp.com", T), ("pixel.wp.com", T),
    ("track.hubspot.com", T), ("trackcmp.net", T), ("bounceexchange.com", T), ("mc.yandex.ru", T), ("counter.yadro.ru", T), ("top-fwz1.mail.ru", T), ("hit.gemius.pl", T),
    ("imrworldwide.com", T), ("comscore.com", T), ("voicefive.com", T), ("sitemeter.com", T),
    // Fingerprinting
    ("fpjs.io", F), ("fpcdn.io", F), ("iesnare.com", F), ("bluecava.com", F), ("deviceatlas.com", F),
    // Cryptominers
    ("coinhive.com", M), ("coin-hive.com", M), ("authedmine.com", M), ("cryptoloot.pro", M),
    ("crypto-loot.com", M), ("minero.cc", M), ("webminepool.com", M), ("coinimp.com", M), ("jsecoin.com", M),
    ("coinerra.com", M), ("browsermine.com", M), ("minemytraffic.com", M), ("webmine.cz", M),
    ("hashing.win", M), ("monerominer.rocks", M), ("moneroocean.stream", M),
];

fn table() -> &'static HashMap<&'static str, Kind> {
    static T: OnceLock<HashMap<&'static str, Kind>> = OnceLock::new();
    T.get_or_init(|| LIST.iter().copied().collect())
}

/// The host part of an address (no scheme, port, path or user info), lowercase.
pub fn host_of(uri: &str) -> String {
    let rest = uri.split_once("://").map(|(_, r)| r).unwrap_or(uri);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or("");
    let host = match auth.strip_prefix('[') {
        Some(v6) => format!("[{}]", v6.split(']').next().unwrap_or("")),
        None => auth.split(':').next().unwrap_or("").to_string(),
    };
    host.trim_end_matches('.').to_lowercase()
}

/// Which kind of blocked host `host` is (itself or one of its parents is on the list).
pub fn lookup(host: &str) -> Option<Kind> {
    let t = table();
    let mut h = host;
    loop {
        if let Some(k) = t.get(h) {
            return Some(*k);
        }
        match h.split_once('.') {
            Some((_, rest)) if rest.contains('.') => h = rest,
            _ => return None,
        }
    }
}

/// URL patterns for the engine's request filter, one per listed host. `*://*host/*` also catches
/// look-alikes such as `notdoubleclick.net`; the request handler checks with `lookup` and lets those pass.
pub fn patterns() -> Vec<String> {
    LIST.iter().map(|(h, _)| format!("*://*{h}/*")).collect()
}

/// Whether the page `page_host` is `site` or one of its sub-sites (for "Shield off on this site").
pub fn same_site(page_host: &str, site: &str) -> bool {
    !site.is_empty() && (page_host == site || page_host.ends_with(&format!(".{site}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_and_sub_hosts_are_found() {
        assert_eq!(lookup("doubleclick.net"), Some(Kind::Ads));
        assert_eq!(lookup("ad.doubleclick.net"), Some(Kind::Ads));
        assert_eq!(lookup("a.b.google-analytics.com"), Some(Kind::Trackers));
        assert_eq!(lookup("coinhive.com"), Some(Kind::Miners));
        assert_eq!(lookup("fpjs.io"), Some(Kind::Fingerprinting));
    }

    #[test]
    fn look_alikes_and_real_products_are_left_alone() {
        assert_eq!(lookup("notdoubleclick.net"), None);
        assert_eq!(lookup("doubleclick.net.example.com"), None);
        assert_eq!(lookup("google.com"), None);
        assert_eq!(lookup("analytics.google.com"), None, "the analytics dashboard must keep working");
        assert_eq!(lookup("hotjar.com"), None);
        assert_eq!(lookup("insights.hotjar.com"), None);
        assert_eq!(lookup("static.hotjar.com"), Some(Kind::Trackers));
        assert_eq!(lookup("connect.facebook.net"), None, "sign-in widgets keep working");
        assert_eq!(lookup("localhost"), None);
        assert_eq!(lookup(""), None);
    }

    #[test]
    fn hosts_are_read_from_addresses() {
        assert_eq!(host_of("https://Ad.DoubleClick.net:443/pixel?x=1"), "ad.doubleclick.net");
        assert_eq!(host_of("http://user:pw@example.com/a"), "example.com");
        assert_eq!(host_of("https://example.com./"), "example.com");
        assert_eq!(host_of("https://[::1]:8080/x"), "[::1]");
        assert_eq!(host_of("example.com/path"), "example.com");
    }

    #[test]
    fn patterns_cover_each_host_and_its_sub_hosts() {
        let p = patterns();
        assert!(p.contains(&"*://*doubleclick.net/*".to_string()));
        assert!(p.iter().all(|s| s.starts_with("*://*") && s.ends_with("/*")));
        assert_eq!(p.len(), LIST.len());
    }

    #[test]
    fn exceptions_match_the_site_and_its_sub_sites() {
        assert!(same_site("news.example.com", "example.com"));
        assert!(same_site("example.com", "example.com"));
        assert!(!same_site("badexample.com", "example.com"));
        assert!(!same_site("example.com", ""));
    }

    #[test]
    fn every_listed_host_is_lowercase_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (h, _) in LIST {
            assert_eq!(*h, h.to_lowercase(), "{h}");
            assert!(seen.insert(*h), "duplicate {h}");
        }
    }
}
