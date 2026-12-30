//! Hibernación, grupos guardados (Vault) y recuperación tras un cierre inesperado.
use super::*;
use std::os::windows::fs::OpenOptionsExt;

/// Una pestaña solo se descarga si no puede perder audio, una descarga o una protección manual.
pub fn can_unload(t: &Tab) -> bool {
    !t.private && !t.protected && !t.audio && t.downloads == 0 && allowed(&t.url)
}
fn pack<'a>(tabs: impl Iterator<Item = &'a Tab>) -> Vec<Value> {
    let mut seen: Vec<Rc<tabs::Group>> = vec![];
    tabs.filter(|t| !t.private && allowed(&t.url))
        .map(|t| {
            let mut v = json!({"url":t.url,"title":t.title,"protected":t.protected});
            if let Some(g) = &t.group {
                let id = seen.iter().position(|s| Rc::ptr_eq(s, g)).unwrap_or_else(|| {
                    seen.push(g.clone());
                    seen.len() - 1
                });
                v["group"] = json!({"id":id,"name":*g.name.borrow(),"color":g.color.get(),"shut":g.shut.get()});
            }
            v
        })
        .collect()
}
/// Letra que identifica una pestaña fijada hasta que llega su icono.
pub fn initial(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| {
            let host = u.host_str()?.trim_start_matches("www.");
            host.chars().next().map(|c| c.to_uppercase().to_string())
        })
        .unwrap_or_else(|| "·".into())
}
/// Crea pestañas sin motor web. WebView2 se inicia al seleccionarlas.
pub fn unpack(list: &Value) -> Vec<Tab> {
    let mut seen: Vec<(u64, Rc<tabs::Group>)> = vec![];
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let url = v["url"].as_str().filter(|u| allowed(u))?;
            let g = &v["group"];
            let group = g["id"].as_u64().map(|id| {
                if let Some(s) = seen.iter().find(|s| s.0 == id) {
                    return s.1.clone();
                }
                let color = g["color"].as_u64().unwrap_or(0) as usize;
                let new = tabs::Group::new(g["name"].as_str().unwrap_or(""), color, g["shut"].as_bool().unwrap_or(false));
                seen.push((id, new.clone()));
                new
            });
            Some(Tab {
                group,
                url: url.into(),
                title: v["title"].as_str().unwrap_or("").chars().take(100).collect(),
                protected: v["protected"].as_bool().unwrap_or(false),
                ..Default::default()
            })
        })
        .collect()
}
/// El archivo permanece abierto en exclusiva mientras vive esta instancia.
pub fn lock(root: &std::path::Path) -> Option<fs::File> {
    fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .share_mode(0)
        .open(root.join("instancia.lock"))
        .ok()
}
impl Tab {
    pub fn unloaded(&self) -> bool {
        self.view.is_none() && !self.url.is_empty()
    }
    /// En reposo o fuera de la memoria.
    pub fn asleep(&self) -> bool {
        self.sleep == 2 || self.unloaded()
    }
    pub fn unload(&mut self) {
        self.view = None;
        self.id = 0;
        self.sleep = 0;
        self.hidden = None;
        self.audio = false;
        self.loading = 0;
    }
}
impl App {
    pub fn hibernate(&mut self) -> usize {
        let active = self.active;
        let mut count = 0;
        for (n, t) in self.tabs.iter_mut().enumerate() {
            if n != active && t.view.is_some() && can_unload(t) {
                t.unload();
                count += 1;
            }
        }
        count
    }
    /// Las fijadas van siempre delante, sin cambiar cuál está seleccionada.
    pub fn order_tabs(&mut self) {
        let mut tabs: Vec<_> = std::mem::take(&mut self.tabs).into_iter().enumerate().collect();
        tabs.sort_by_key(|(_, t)| !t.fixed);
        self.active = tabs.iter().position(|(n, _)| *n == self.active).unwrap_or(0);
        self.tabs = tabs.into_iter().map(|(_, t)| t).collect();
    }
    pub unsafe fn fix_tab(&mut self, n: usize) -> bool {
        let count = self.tabs.iter().filter(|t| t.fixed).count();
        let Some(t) = self.tabs.get_mut(n) else {
            return true;
        };
        if !t.fixed && count >= 8 {
            return false;
        }
        t.fixed = !t.fixed;
        t.group = None;
        self.order_tabs();
        self.save_pins();
        true
    }
    pub unsafe fn save_pins(&mut self) {
        let all = self.tabs.iter().chain(self.mini.iter().map(|m| &m.tab));
        self.config["pins"] = json!(pack(all.filter(|t| t.fixed)));
        self.save();
    }
    pub fn rescue(&mut self) {
        let pins = unpack(&self.config["pins"]);
        self.active = pins.len().min(8);
        self.tabs.splice(
            0..0,
            pins.into_iter().take(8).map(|t| Tab { fixed: true, ..t }),
        );
        if self.lock.is_none() {
            return;
        }
        let Some(saved) = fs::read(self.root.join("session.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        else {
            return;
        };
        self.tabs.extend(unpack(&saved));
    }
    pub fn remember_session(&mut self) {
        // Sin historial tampoco se escriben direcciones de la sesión.
        if self.lock.is_none() {
            return;
        }
        let file = self.root.join("session.json");
        if !self.on("record") {
            if !self.session.is_empty() || file.exists() {
                let _ = fs::remove_file(file);
                self.session.clear();
            }
            return;
        }
        // Las fijadas ya se conservan en state.json.
        let all = self.tabs.iter().chain(self.mini.iter().map(|m| &m.tab));
        let list = pack(all.filter(|t| !t.fixed));
        let text = Value::Array(list).to_string();
        if text != self.session {
            let tmp = self.root.join("session.tmp");
            if fs::write(&tmp, &text)
                .and_then(|_| fs::rename(tmp, file))
                .is_ok()
            {
                self.session = text;
            }
        }
    }
    pub fn end_session(&self) {
        if self.lock.is_some() && !self.on("restore") {
            let _ = fs::remove_file(self.root.join("session.json"));
        }
    }
    pub unsafe fn vault_store(&mut self) {
        let stored = |t: &Tab| !t.private && !t.protected && !t.fixed && t.downloads == 0 && allowed(&t.url);
        let list = pack(self.tabs.iter().filter(|t| stored(t)));
        if list.is_empty() {
            self.notify("No hay pestañas que guardar. Las protegidas y las que están descargando se quedan abiertas.");
            return;
        }
        let mut t = SYSTEMTIME::default();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        let first = list[0]["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or(list[0]["url"].as_str())
            .unwrap_or("")
            .chars()
            .take(40)
            .collect::<String>();
        let name = format!(
            "{:02}/{:02} {:02}:{:02}  ·  {first}",
            t.wDay, t.wMonth, t.wHour, t.wMinute
        );
        let old = self.config["vault"].clone();
        let mut groups = old.as_array().cloned().unwrap_or_default();
        groups.insert(0, json!({"name":name,"tabs":list}));
        self.config["vault"] = json!(groups);
        // Las páginas solo se cierran cuando el grupo ya está en disco.
        if !self.save() {
            self.config["vault"] = old;
            return;
        }
        self.tabs.retain(|t| !stored(t));
        if self.tabs.iter().all(|t| t.fixed) {
            self.tabs.push(Tab::default());
        }
        self.active = self.tabs.len() - 1;
    }
    pub fn vault_open(&mut self, n: usize) {
        let tabs = unpack(&self.config["vault"][n]["tabs"]);
        if tabs.is_empty() {
            return;
        }
        if self.tabs.len() == 1 && self.tabs[0].url.is_empty() {
            self.tabs.clear();
        }
        self.active = self.tabs.len();
        self.tabs.extend(tabs);
    }
    /// Prueba de integración: descarga real de una vista, Vault y sesión en disco.
    pub unsafe fn verify_session(&mut self) {
        let url = self.tabs[0].url.clone();
        self.remember_session();
        assert!(fs::read_to_string(self.root.join("session.json")).unwrap().contains(&url));
        self.active = 1;
        self.tabs[0].protected = true;
        assert_eq!(self.hibernate(), 0);
        self.tabs[0].protected = false;
        assert_eq!(self.hibernate(), 1);
        assert!(self.tabs[0].unloaded());
        self.vault_store();
        assert!(self.tabs.iter().all(|t| t.url.is_empty()));
        let state = fs::read_to_string(self.root.join("state.json")).unwrap();
        assert!(state.contains("vault") && state.contains(&url));
        self.vault_open(0);
        assert!(self.tabs[self.active].url == url && self.tabs[self.active].unloaded());
        self.sync(false);
        assert!(self.tabs[self.active].view.is_some());
        let n = self.active;
        self.tabs.push(Tab::default());
        assert!(self.fix_tab(n) && self.active == 0 && self.tabs[0].fixed);
        self.handle(Close(0));
        assert!(self.tabs[0].fixed && self.tabs[0].url == url);
        self.remember_session();
        assert_eq!(fs::read_to_string(self.root.join("session.json")).unwrap(), "[]");
        assert!(self.fix_tab(0) && !self.tabs[0].fixed);
        self.end_session();
        assert!(!self.root.join("session.json").exists());
    }
    pub unsafe fn vault_menu(&self) {
        let mut items = vec![
            (
                "Guardar las pestañas abiertas y cerrarlas".to_owned(),
                VaultStore,
            ),
            (tr("Grupos guardados").to_uppercase(), NoneOp),
        ];
        let groups = self.config["vault"].as_array().map_or(&[][..], |v| v);
        for (n, g) in groups.iter().enumerate() {
            items.push((
                format!(
                    "{}  ·  {}  ·  {}",
                    tr("Abrir"),
                    g["name"].as_str().unwrap_or("Grupo"),
                    g["tabs"].as_array().map_or(0, Vec::len)
                ),
                VaultOpen(n),
            ));
        }
        if groups.is_empty() {
            items.push(("Todavía no hay grupos".into(), NoneOp));
        }
        for (n, g) in groups.iter().enumerate() {
            items.push((
                format!("{}  ·  {}…", tr("Eliminar"), g["name"].as_str().unwrap_or("Grupo")),
                VaultDrop(n),
            ));
        }
        menu(self.win.0, items);
    }
}
#[test]
fn unloading_is_safe() {
    let tab = || Tab {
        url: "https://example.org/".into(),
        ..Default::default()
    };
    assert!(can_unload(&tab()));
    assert!(!can_unload(&Tab { protected: true, ..tab() }));
    assert!(!can_unload(&Tab { private: true, ..tab() }));
    assert!(pack([Tab { private: true, ..tab() }].iter()).is_empty());
    assert!(!can_unload(&Tab { audio: true, ..tab() }));
    assert!(!can_unload(&Tab { downloads: 1, ..tab() }));
    assert!(!can_unload(&Tab::default()));
}
#[test]
fn groups_round_trip() {
    let tabs = [
        Tab { url: "https://example.org/a".into(), title: "A".into(), protected: true, ..Default::default() },
        Tab::default(),
    ];
    let mut list = pack(tabs.iter());
    let g = tabs::Group::new("Juegos", 3, true);
    let inside = || Tab { url: "https://example.org/b".into(), group: Some(g.clone()), ..Default::default() };
    let kept = unpack(&json!(pack([inside(), inside()].iter())));
    assert!(tabs::same(&kept[0].group, &kept[1].group));
    let k = kept[0].group.as_ref().unwrap();
    assert!(*k.name.borrow() == "Juegos" && k.color.get() == 3 && k.shut.get());
    list.push(json!({"url":"file:///C:/secreto"}));
    let back = unpack(&json!(list));
    assert_eq!(back.len(), 1);
    assert!(back[0].unloaded() && back[0].protected && back[0].title == "A");
    assert!(unpack(&json!("roto")).is_empty());
}
#[test]
fn pin_initials() {
    assert_eq!(initial("https://www.twitch.tv/"), "T");
    assert_eq!(initial("roto"), "·");
}
