//! Copia los favoritos de otros navegadores. Solo lee, y solo cuando el usuario lo pide.
use super::*;

/// Archivos de favoritos que hay en este equipo, con un nombre para el menú.
fn found() -> Vec<(String, PathBuf)> {
    let dir = |k| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
    let (local, roaming) = (dir("LOCALAPPDATA"), dir("APPDATA"));
    let mut all = vec![];
    for (name, root) in [
        ("Chrome", local.join("Google/Chrome/User Data")),
        ("Edge", local.join("Microsoft/Edge/User Data")),
        ("Brave", local.join("BraveSoftware/Brave-Browser/User Data")),
        ("Vivaldi", local.join("Vivaldi/User Data")),
        ("Opera", roaming.join("Opera Software/Opera Stable")),
        ("Opera GX", roaming.join("Opera Software/Opera GX Stable")),
    ] {
        let mut files = vec![root.join("Bookmarks")];
        for e in fs::read_dir(&root).into_iter().flatten().flatten() {
            let folder = e.file_name().to_string_lossy().into_owned();
            if folder == "Default" || folder.starts_with("Profile ") {
                files.push(e.path().join("Bookmarks"));
            }
        }
        files.retain(|f| f.exists());
        let many = files.len() > 1;
        for f in files {
            let folder = f.parent().and_then(|p| p.file_name()).unwrap_or_default();
            all.push((
                if many { format!("{name} ({})", folder.to_string_lossy()) } else { name.into() },
                f,
            ));
        }
    }
    all
}
fn collect(v: &Value, out: &mut Vec<(String, String)>) {
    if let Some(u) = v["url"].as_str().filter(|u| allowed(u)) {
        let title = v["name"].as_str().unwrap_or("").chars().take(100).collect();
        out.push((u.into(), title));
    }
    for c in v["children"].as_array().into_iter().flatten() {
        collect(c, out);
    }
}
fn read(path: &std::path::Path) -> Vec<(String, String)> {
    let Some(v) = fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return vec![];
    };
    let mut out = vec![];
    for key in ["bookmark_bar", "other", "synced"] {
        collect(&v["roots"][key], &mut out);
    }
    out
}
/// Añade al final los que faltan, sin tocar los que ya había. Devuelve cuántos son nuevos.
fn merge(c: &mut Value, list: Vec<(String, String)>) -> usize {
    let mut all = entries(c, "favorites");
    let mut seen: std::collections::HashSet<_> = all.iter().cloned().collect();
    if !c["titles"].is_object() {
        c["titles"] = json!({});
    }
    let before = all.len();
    for (url, title) in list {
        if !seen.insert(url.clone()) {
            continue;
        }
        if !title.is_empty() {
            c["titles"][&url] = json!(title);
        }
        all.push(url);
    }
    c["favorites"] = json!(all);
    all.len() - before
}
impl App {
    pub unsafe fn import_menu(&self) {
        let items: Vec<_> = found()
            .into_iter()
            .map(|(name, path)| (format!("{name}   ·   {}", read(&path).len()), Import(path)))
            .collect();
        if items.is_empty() {
            self.notify("No se han encontrado favoritos de Chrome, Edge, Brave, Vivaldi ni Opera.");
        } else {
            menu(self.win.0, items);
        }
    }
    pub unsafe fn import(&mut self, path: &std::path::Path) {
        let n = merge(&mut self.config, read(path));
        if self.save() {
            self.notify(&lang::fill("Favoritos nuevos: {}", &[&n.to_string()]));
        }
    }
}
#[test]
fn bookmarks() {
    let v = json!({"children":[
        {"type":"url","name":"A","url":"https://a.org/"},
        {"type":"folder","children":[{"url":"https://b.org/","name":"B"},{"url":"javascript:x","name":"no"}]}
    ]});
    let mut list = vec![];
    collect(&v, &mut list);
    assert_eq!(list.len(), 2);
    let mut c = json!({"favorites":["https://b.org/"]});
    assert_eq!(merge(&mut c, list.clone()), 1);
    assert_eq!(entries(&c, "favorites"), ["https://b.org/", "https://a.org/"]);
    assert_eq!(c["titles"]["https://a.org/"], "A");
    assert_eq!(merge(&mut c, list), 0);
}
