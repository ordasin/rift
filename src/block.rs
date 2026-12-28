//! Bloqueador: decide por dominio, sin leer el contenido de las páginas.
use super::*;
use std::collections::HashSet;

const LIST: &str = include_str!("ads.txt");
/// Se aplica al crear cada documento: retira los huecos que dejan los anuncios bloqueados.
pub const TIDY: &str = r#"(()=>{try{const s=new CSSStyleSheet();s.replaceSync(`
ins.adsbygoogle,[id^="google_ads_iframe"],[id^="div-gpt-ad"],[id^="taboola-"],.OUTBRAIN,
.trc_rbox_container,iframe[src*="doubleclick.net"],iframe[src*="googlesyndication.com"],
iframe[src*="amazon-adsystem.com"],amp-ad,amp-embed[type="taboola"],
ytd-ad-slot-renderer,ytd-promoted-sparkles-web-renderer,#masthead-ad,#player-ads{display:none!important}`);
document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}catch{}})()"#;

fn parse(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or(""))
        .flat_map(str::split_whitespace)
        // Admite también las formas habituales: ||dominio^ y https://dominio/
        .map(|d| {
            let d = d.trim_start_matches("||").trim_end_matches('^');
            let d = d.split_once("://").map_or(d, |p| p.1);
            let d = d.split('/').next().unwrap_or("");
            d.trim_start_matches("*.").trim_matches('.').to_lowercase()
        })
        .filter(|d| {
            d.contains('.') && d.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
        })
}
/// Lista incluida más la del usuario, con un límite para no frenar cada solicitud.
pub fn domains(own: &str) -> HashSet<String> {
    parse(LIST).chain(parse(own).take(1000)).collect()
}
pub fn matches(list: &HashSet<String>, url: &str) -> bool {
    let Some(host) = Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.trim_end_matches('.').to_owned()))
    else {
        return false;
    };
    let mut rest = &host[..];
    loop {
        if list.contains(rest) {
            return true;
        }
        match rest.split_once('.') {
            Some((_, up)) => rest = up,
            None => return false,
        }
    }
}
#[test]
fn blocks_by_domain() {
    let list = domains("# mía\n||molesto.example^\nhttps://otro.example/x\nroto\n127.0.0.1:80");
    assert!(list.len() > 250);
    for u in [
        "https://a.doubleclick.net/ad",
        "https://popads.net/",
        "https://x.molesto.example/a.js",
        "https://otro.example/",
    ] {
        assert!(matches(&list, u), "{u}");
    }
    for u in [
        "https://notdoubleclick.net/",
        "https://example.org/doubleclick.net",
        "https://www.google.com/",
        "https://www.youtube.com/",
        "https://www.twitch.tv/",
        "https://discord.com/app",
        "https://store.steampowered.com/",
        "https://duckduckgo.com/?q=a",
        "https://github.com/",
        "https://login.live.com/",
        "https://roto/",
    ] {
        assert!(!matches(&list, u), "{u}");
    }
}
