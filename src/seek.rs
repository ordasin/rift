//! Buscador elegido por el usuario.
use super::*;

/// Nombre, dirección a la que se añade la búsqueda, y dominio y ruta con los que se reconoce.
pub const ALL: [(&str, &str, &str, &str); 6] = [
    ("DuckDuckGo", "https://duckduckgo.com/", "duckduckgo.com", "/"),
    ("Google", "https://www.google.com/search", "google.", "/search"),
    ("Bing", "https://www.bing.com/search", "bing.com", "/search"),
    ("Brave Search", "https://search.brave.com/search", "search.brave.com", "/search"),
    ("Ecosia", "https://www.ecosia.org/search", "ecosia.org", "/search"),
    ("Qwant", "https://www.qwant.com/", "qwant.com", "/"),
];
thread_local! {static NOW: Cell<usize> = const { Cell::new(0) };}
pub fn set(n: usize) {
    NOW.with(|c| c.set(n.min(ALL.len() - 1)));
}
pub fn name() -> &'static str {
    ALL[NOW.with(Cell::get)].0
}
pub fn url(text: &str) -> String {
    let mut u = Url::parse(ALL[NOW.with(Cell::get)].1).unwrap();
    u.query_pairs_mut().append_pair("q", text);
    u.to_string()
}
/// Una búsqueda anterior se ofrece por su texto, no por la dirección del buscador.
pub fn text(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    let host = u.host_str()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    ALL.iter().find(|e| {
        // Google cambia de dominio según el país.
        let same = if e.2.ends_with('.') { host.starts_with(e.2) } else { host == e.2 };
        same && u.path() == e.3
    })?;
    let q = u.query_pairs().find(|(k, _)| k == "q")?.1.into_owned();
    (!q.trim().is_empty()).then_some(q)
}
#[test]
fn engines() {
    for n in 0..ALL.len() {
        set(n);
        assert_eq!(text(&url("a & b")).as_deref(), Some("a & b"), "{}", name());
    }
    set(0);
    assert_eq!(text("https://www.google.es/search?q=x&hl=es").as_deref(), Some("x"));
    assert!(text("https://www.google.com/maps?q=x").is_none());
    assert!(text("https://example.org/search?q=x").is_none());
}
