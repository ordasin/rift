//! Idioma de la interfaz. El texto en español identifica cada mensaje.
use super::*;
use std::collections::HashMap;

/// Nombre propio, código para Windows y las webs, y código de Google Traductor.
pub const ALL: [(&str, &str, &str); 10] = [
    ("Español", "es-ES", "es"),
    ("English", "en-US", "en"),
    ("Português", "pt-PT", "pt"),
    ("Français", "fr-FR", "fr"),
    ("Deutsch", "de-DE", "de"),
    ("Italiano", "it-IT", "it"),
    ("Català", "ca-ES", "ca"),
    ("Polski", "pl-PL", "pl"),
    ("Русский", "ru-RU", "ru"),
    ("简体中文", "zh-CN", "zh-CN"),
];
const TEXTS: &str = include_str!("langs.txt");
thread_local! {
    static NOW: Cell<usize> = const { Cell::new(0) };
    /// Solo se carga el idioma en uso. En español queda vacío.
    static MAP: RefCell<HashMap<String, String>> = RefCell::default();
}
fn load(n: usize) -> HashMap<String, String> {
    let clean = |s: &str| s.replace("\\n", "\n");
    TEXTS
        .lines()
        .filter_map(|l| Some((clean(l.split('|').next()?), clean(l.split('|').nth(n)?))))
        .collect()
}
fn system() -> usize {
    let mut b = [0u16; 85];
    let n = unsafe {
        windows_sys::Win32::Globalization::GetUserDefaultLocaleName(b.as_mut_ptr(), 85)
    };
    pick(&String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]))
}
/// Idioma más cercano al de Windows. Los que faltan pasan a inglés.
fn pick(code: &str) -> usize {
    let base = code.split('-').next().unwrap_or("");
    ALL.iter()
        .position(|l| l.1.split('-').next() == Some(base))
        .unwrap_or(1)
}
/// `choice` es 0 para seguir a Windows, o la posición más uno. Devuelve si ha cambiado.
pub fn set(choice: usize) -> bool {
    let n = if (1..=ALL.len()).contains(&choice) { choice - 1 } else { system() };
    if NOW.with(|c| c.replace(n)) == n {
        return false;
    }
    MAP.set(if n == 0 { HashMap::new() } else { load(n) });
    true
}
pub fn index() -> usize {
    NOW.with(Cell::get)
}
pub fn code() -> &'static str {
    ALL[NOW.with(Cell::get)].1
}
pub fn target() -> &'static str {
    ALL[NOW.with(Cell::get)].2
}
pub fn tr(s: &str) -> String {
    MAP.with_borrow(|m| {
        if let Some(t) = m.get(s) {
            return t.clone();
        }
        // «Historial · Ctrl + H»: el atajo es igual en todos.
        if let Some((a, b)) = s.split_once(" · Ctrl") {
            if let Some(t) = m.get(a) {
                return format!("{t} · Ctrl{b}");
            }
        }
        s.to_owned()
    })
}
/// Traduce y rellena cada `{}` en orden.
pub fn fill(s: &str, values: &[&str]) -> String {
    let text = tr(s);
    let mut parts = text.split("{}");
    let mut out = parts.next().unwrap_or("").to_owned();
    for (n, p) in parts.enumerate() {
        out += values.get(n).unwrap_or(&"");
        out += p;
    }
    out
}
pub fn date(t: &SYSTEMTIME) -> String {
    let style = match target() {
        "es" | "pt" => "dddd, d 'de' MMMM",
        "en" => "dddd, MMMM d",
        "de" => "dddd, d. MMMM",
        "zh-CN" => "M月d日 dddd",
        _ => "dddd, d MMMM",
    };
    let mut b = [0u16; 100];
    let n = unsafe {
        windows_sys::Win32::Globalization::GetDateFormatEx(
            wide(code()).as_ptr(),
            0,
            t,
            wide(style).as_ptr(),
            b.as_mut_ptr(),
            100,
            null_mut(),
        )
    };
    let s = String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    let mut c = s.chars();
    c.next()
        .map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
#[test]
fn every_text_is_complete() {
    let mut keys = std::collections::HashSet::new();
    for l in TEXTS.lines() {
        let parts: Vec<_> = l.split('|').collect();
        assert_eq!(parts.len(), ALL.len(), "{l}");
        assert!(keys.insert(parts[0]), "repetido: {l}");
        for p in &parts {
            assert!(!p.trim().is_empty(), "{l}");
            assert_eq!(p.matches("{}").count(), parts[0].matches("{}").count(), "{l}");
        }
    }
}
#[test]
fn changes_language() {
    assert_eq!((pick("en-GB"), pick("pt-BR"), pick("ja-JP")), (1, 2, 1));
    set(1);
    assert_eq!(tr("Ajustes"), "Ajustes");
    assert!(set(2) && !set(2));
    assert_eq!(tr("Ajustes · Ctrl + ,"), "Settings · Ctrl + ,");
    assert_eq!(fill("Descargando {}", &["a.zip"]), "Downloading a.zip");
    assert_eq!(tr("Una web cualquiera"), "Una web cualquiera");
    set(1);
}
