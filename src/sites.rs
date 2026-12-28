//! Accesos del inicio: elegir, ordenar, renombrar y conservar su icono.
use super::*;

pub const MAX: usize = 8;
pub fn list(c: &Value) -> Vec<(String, String)> {
    let Some(own) = c["sites"].as_array() else {
        return design::SITES
            .iter()
            .map(|(n, u)| (n.to_string(), format!("https://{u}")))
            .collect();
    };
    own.iter()
        .filter_map(|v| Some((v[0].as_str()?.to_owned(), v[1].as_str()?.to_owned())))
        .filter(|(_, u)| allowed(u))
        .take(MAX)
        .collect()
}
pub fn host(url: &str) -> String {
    design::plain(url).split('/').next().unwrap_or("").to_owned()
}
/// Nombre corto: el título si cabe y, si no, el dominio.
fn label(title: &str, url: &str) -> String {
    let title = title.trim();
    if !title.is_empty() && title.chars().count() <= 16 {
        return title.into();
    }
    let host = host(url);
    let parts: Vec<_> = host.split('.').collect();
    let name = parts[parts.len().saturating_sub(2)];
    let mut c = name.chars();
    c.next()
        .map_or(host.clone(), |f| f.to_uppercase().chain(c).collect())
}
#[test]
fn site_list() {
    assert_eq!(list(&json!({})).len(), 4);
    let c = json!({"sites":[["A","https://a.org/"],["B","file:///c"],[1,2],"x"]});
    assert_eq!(list(&c), [("A".into(), "https://a.org/".into())]);
    assert!(list(&json!({"sites":[]})).is_empty());
    assert_eq!(label("", "https://www.github.com/x"), "Github");
    assert_eq!(label("Mi web", "https://a.org"), "Mi web");
}
impl App {
    fn icon_file(&self, host: &str) -> PathBuf {
        let safe: String = host
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || ".-".contains(c) { c } else { '_' })
            .collect();
        self.root.join("icons").join(format!("{safe}.png"))
    }
    pub unsafe fn site_icons(&self) {
        for (_, url) in list(&self.config) {
            let host = host(&url);
            if let Some(pic) = design::Picture::file(&self.icon_file(&host)) {
                SCENE.with_borrow_mut(|s| s.extra.insert(host, pic));
            }
        }
    }
    /// Guarda el icono de una web del inicio la primera vez que llega.
    pub unsafe fn site_icon(&self, url: &str, pic: &Rc<design::Picture>) {
        let host = host(url);
        if SCENE.with_borrow(|s| design::known(s, url).is_some())
            || !list(&self.config).iter().any(|(_, u)| self::host(u) == host)
        {
            return;
        }
        let file = self.icon_file(&host);
        let _ = fs::create_dir_all(self.root.join("icons"));
        pic.save(&file);
        SCENE.with_borrow_mut(|s| s.extra.insert(host, pic.clone()));
    }
    unsafe fn store_sites(&mut self, v: Vec<(String, String)>) {
        self.config["sites"] = json!(v.iter().map(|(n, u)| json!([n, u])).collect::<Vec<_>>());
        self.save();
    }
    unsafe fn site_push(&mut self, name: String, url: String) -> bool {
        let mut v = list(&self.config);
        if v.iter().any(|(_, u)| design::plain(u) == design::plain(&url)) {
            self.notify("Esta web ya está en el inicio.");
            return false;
        }
        if v.len() >= MAX {
            self.notify("Puedes tener hasta 8 accesos.");
            return false;
        }
        v.push((name, url));
        self.store_sites(v);
        true
    }
    pub unsafe fn site_new(&mut self) {
        let text = "Dirección de la web que quieres en el inicio:";
        let Some(typed) = ask::input(self.win.0, text, "") else {
            return;
        };
        let url = address(&typed);
        // Un texto suelto se convertiría en una búsqueda.
        if seek::text(&url).is_some() {
            self.notify("Dirección no válida.");
            return;
        }
        let icon = self
            .tabs
            .iter()
            .find(|t| host(&t.url) == host(&url))
            .and_then(|t| t.icon.clone());
        if self.site_push(label("", &url), url.clone()) {
            if let Some(pic) = icon {
                self.site_icon(&url, &pic);
            }
        }
    }
    pub unsafe fn site_tab(&mut self, n: usize) {
        let Some((url, title, icon)) = self
            .tabs
            .get(n)
            .map(|t| (t.url.clone(), t.title.clone(), t.icon.clone()))
        else {
            return;
        };
        if allowed(&url) && self.site_push(label(&title, &url), url.clone()) {
            if let Some(pic) = icon {
                self.site_icon(&url, &pic);
            }
        }
    }
    pub unsafe fn site_menu(&self, n: usize) {
        let count = list(&self.config).len();
        let when = |ok, a| if ok { a } else { NoneOp };
        let mut items = vec![
            ("Mover a la izquierda".to_owned(), when(n > 0, SiteMove(n, false))),
            ("Mover a la derecha".into(), when(n + 1 < count, SiteMove(n, true))),
            ("Cambiar nombre…".into(), SiteName(n)),
            ("Quitar del inicio".into(), SiteDrop(n)),
        ];
        if self.config["sites"].is_array() {
            items.push(("Restaurar los accesos".into(), SiteReset));
        }
        menu(self.win.0, items);
    }
    pub unsafe fn site_edit(&mut self, a: Action) {
        let mut v = list(&self.config);
        match a {
            SiteMove(n, right) => {
                let to = if right { n + 1 } else { n.wrapping_sub(1) };
                if n >= v.len() || to >= v.len() {
                    return;
                }
                v.swap(n, to);
            }
            SiteDrop(n) if n < v.len() => {
                v.remove(n);
            }
            SiteName(n) if n < v.len() => {
                let Some(name) = ask::input(self.win.0, "Nombre del acceso:", &v[n].0) else {
                    return;
                };
                v[n].0 = name.chars().take(24).collect();
            }
            SiteReset => {
                self.config["sites"] = Value::Null;
                self.save();
                return;
            }
            _ => return,
        }
        self.store_sites(v);
    }
}
