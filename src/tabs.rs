//! Barra de pestañas: orden, grupos con nombre y color, y vista previa.
use super::*;

/// Lo comparten sus pestañas. Desaparece con la última.
pub struct Group {
    pub name: RefCell<String>,
    pub color: Cell<usize>,
    /// Plegado: solo se ve su etiqueta.
    pub shut: Cell<bool>,
}
impl Group {
    pub fn new(name: &str, color: usize, shut: bool) -> Rc<Self> {
        Rc::new(Self {
            name: RefCell::new(name.chars().take(24).collect()),
            color: Cell::new(color % design::PALETTE.len()),
            shut: Cell::new(shut),
        })
    }
    pub fn tint(&self) -> u32 {
        design::PALETTE[self.color.get()]
    }
}
pub fn same(a: &Option<Rc<Group>>, b: &Option<Rc<Group>>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if Rc::ptr_eq(a, b))
}
const COLORS: [&str; 7] = ["Rojo", "Naranja", "Amarillo", "Verde", "Azul", "Morado", "Rosa"];
/// Orden en el que las fijadas van delante y cada grupo queda junto.
fn gathered(tabs: &[Tab]) -> Vec<usize> {
    let mut out: Vec<usize> = (0..tabs.len()).filter(|n| tabs[*n].fixed).collect();
    for n in 0..tabs.len() {
        if out.contains(&n) {
            continue;
        }
        out.push(n);
        for m in n + 1..tabs.len() {
            if !tabs[m].fixed && same(&tabs[n].group, &tabs[m].group) {
                out.push(m);
            }
        }
    }
    out
}
/// Grupo de una pestaña que acaba de llegar a `n`: el de sus vecinas si está entre dos del mismo.
fn landed(tabs: &[Tab], n: usize) -> Option<Rc<Group>> {
    let side = |m: Option<usize>| m.and_then(|m| tabs.get(m)).and_then(|t| t.group.clone());
    let (left, right) = (side(n.checked_sub(1)), side(Some(n + 1)));
    let own = &tabs[n].group;
    if same(&left, &right) {
        return left;
    }
    let alone = tabs.iter().filter(|t| same(&t.group, own)).count() < 2;
    own.clone().filter(|_| alone || same(own, &left) || same(own, &right))
}
impl App {
    /// `order` dice qué pestaña antigua ocupa cada sitio.
    fn arrange(&mut self, order: Vec<usize>) {
        self.active = order.iter().position(|n| *n == self.active).unwrap_or(0);
        let mut old: Vec<_> = std::mem::take(&mut self.tabs).into_iter().map(Some).collect();
        self.tabs = order.iter().filter_map(|n| old[*n].take()).collect();
        self.slide.set(Some(order));
    }
    /// Mantiene juntos los grupos y a la vista la pestaña abierta.
    pub fn tidy(&mut self) {
        if self.tabs.iter().all(|t| t.group.is_none()) {
            return;
        }
        for t in self.tabs.iter_mut().filter(|t| t.fixed) {
            t.group = None;
        }
        if let Some(g) = &self.tabs[self.active].group {
            g.shut.set(false);
        }
        let order = gathered(&self.tabs);
        if order.iter().enumerate().any(|(a, b)| a != *b) {
            self.arrange(order);
        }
    }
    pub unsafe fn move_tab(&mut self, from: usize, to: usize) {
        let count = self.tabs.len();
        let to = to.min(count - 1);
        if from >= count || to >= count || self.tabs[from].fixed != self.tabs[to].fixed {
            return;
        }
        if from == to {
            let own = self.tabs[to].group.clone();
            let mates = self.tabs.iter().filter(|t| same(&t.group, &own)).count();
            let next = self.tabs.get(to + 1).and_then(|t| t.group.clone());
            let edge = !same(&own, &self.tabs[to.max(1) - 1].group) || !same(&own, &next);
            if mates > 1 && edge {
                self.tabs[to].group = None;
                self.slide.set(Some((0..count).collect()));
            }
            return;
        }
        let mut order: Vec<usize> = (0..count).collect();
        let n = order.remove(from);
        order.insert(to, n);
        self.arrange(order);
        if self.tabs[to].fixed {
            self.save_pins();
        } else {
            self.tabs[to].group = landed(&self.tabs, to);
        }
    }
    /// Pestañas a la vista entre las no fijadas.
    fn seen(&self) -> Vec<usize> {
        let open = |t: &Tab| t.group.as_ref().is_none_or(|g| !g.shut.get());
        (0..self.tabs.len()).filter(|n| !self.tabs[*n].fixed && open(&self.tabs[*n])).collect()
    }
    pub unsafe fn strip(&self, s: &mut Scene, mut x: i32, end: i32, colors: (u32, u32), theme: usize) {
        let (white, muted) = colors;
        let pins = self.tabs.iter().take_while(|t| t.fixed).count();
        let private = tr("Pestaña privada");
        // Cada grupo lleva delante su etiqueta.
        let mut chips = vec![];
        for (n, t) in self.tabs.iter().enumerate().skip(pins) {
            let Some(g) = t.group.as_ref().filter(|_| !same(&t.group, &self.tabs[n.max(1) - 1].group)) else {
                continue;
            };
            let count = self.tabs.iter().filter(|v| same(&v.group, &t.group)).count();
            let name = g.name.borrow().clone();
            let text = match (g.shut.get(), name.is_empty()) {
                (true, true) => count.to_string(),
                (true, false) => format!("{name} · {count}"),
                _ => name,
            };
            let width = (ui::measure(&text, -12) + 20).clamp(24, 130);
            chips.push((n, text, width, g.clone()));
        }
        let seen = self.seen();
        let room = end - 64 - x - chips.iter().map(|c| c.2 + 4).sum::<i32>();
        let slots = (room / 135).max(1) as usize;
        let at = seen.iter().position(|n| *n == self.active).unwrap_or(0);
        // Mientras se arrastra, la barra no se desplaza bajo el ratón.
        let first = if ui::dragging() { self.first.get() } else { (at + 1).saturating_sub(slots) };
        self.first.set(first);
        let width = (room / seen.len().clamp(1, slots) as i32).clamp(110, 206);
        let shown = seen.get(first..(first + slots).min(seen.len())).unwrap_or(&[]);
        let limit = shown.last().copied().unwrap_or(pins);
        let begin = shown.first().copied().unwrap_or(pins);
        let mut line: Option<(i32, u32)> = None;
        let close = |s: &mut Scene, line: &mut Option<(i32, u32)>, x: i32| {
            if let Some((from, color)) = line.take() {
                s.add(rect(from, 41, x - from - 4, 2), "", 13, 0, color, NoneOp);
            }
        };
        let mut last = &None;
        for (n, tab) in self.tabs.iter().enumerate().skip(pins) {
            if !same(last, &tab.group) {
                close(s, &mut line, x);
            }
            last = &tab.group;
            let (chip, visible) = (chips.iter().find(|c| c.0 == n), shown.contains(&n));
            if let Some((_, text, wide, g)) = chip {
                // Una etiqueta fuera de la parte visible solo se ve si alguna de las suyas está dentro.
                let inside = shown.iter().any(|m| same(&self.tabs[*m].group, &tab.group));
                if (inside || g.shut.get() && (n > begin || first == 0) && (n < limit || first + slots >= seen.len())) && x + wide < end {
                    s.add(rect(x, 10, *wide, 24), text, -12, 0x101014, g.tint(), GroupFold(n));
                    line = (!g.shut.get()).then_some((x, g.tint()));
                    x += wide + 4;
                }
            }
            if !visible {
                continue;
            }
            let name = if !tab.title.is_empty() {
                &tab.title
            } else if tab.url.is_empty() {
                if tab.private { &private } else { "Nueva pestaña" }
            } else {
                &tab.url
            };
            let prefix = if tab.private {
                "◐  "
            } else if tab.protected {
                "◆  "
            } else {
                ""
            };
            let active = n == self.active;
            let icon = design::icon(s, &tab.url, &tab.icon);
            // Sin logo todavía, su inicial: así todas se distinguen.
            let letter = (icon.is_none() && !tab.url.is_empty()).then(|| session::initial(&tab.url));
            let asleep = !active && tab.asleep();
            s.tabs.insert(n, (icon, tab.audio, active, asleep));
            s.add(
                rect(x, 4, width - 4, 36),
                format!("{prefix}{name}"),
                14,
                if active { white } else if asleep { 0x8c8c98 } else { muted },
                if tab.private {
                    if active { 0x46285e } else { 0x2a1c38 }
                } else if active {
                    design::ACTIVE[theme]
                } else {
                    0
                },
                Select(n),
            );
            s.look(|l| l.letter = letter);
            s.add(rect(x + width - 32, 9, 24, 26), "\u{e711}", 13, muted, 0, Close(n));
            x += width;
        }
        close(s, &mut line, x);
        s.add(rect(x, 5, 32, 34), "\u{e710}", 20, white, 0, New);
        if slots < seen.len() {
            s.add(rect(x + 33, 5, 30, 34), "\u{e70d}", 18, muted, 0, AllTabs)
        }
    }
    /// Entradas del menú de una pestaña.
    pub fn group_items(&self, n: usize) -> Vec<(String, Action)> {
        let own = &self.tabs[n].group;
        let mut items = vec![];
        if self.tabs[n].fixed {
            return items;
        }
        if own.is_some() {
            items.push(("Sacar del grupo".to_owned(), GroupOut(n)));
        } else {
            items.push(("Nuevo grupo con esta pestaña".to_owned(), GroupNew(n)));
        }
        let mut last = &None;
        for (m, t) in self.tabs.iter().enumerate() {
            if let Some(g) = t.group.as_ref().filter(|_| !same(&t.group, last) && !same(&t.group, own)) {
                items.push((lang::fill("Añadir al grupo {}", &[&title(g)]), GroupAdd(n, m)));
            }
            last = &t.group;
        }
        items
    }
    pub unsafe fn group_menu(&self, n: usize) {
        let Some(g) = self.tabs.get(n).and_then(|t| t.group.as_ref()) else {
            return;
        };
        let mut items = vec![("Cambiar nombre…".to_owned(), GroupName(n))];
        for (c, name) in COLORS.iter().enumerate() {
            items.push((format!("{}   {}", if c == g.color.get() { "●" } else { "○" }, tr(name)), GroupTint(n, c)));
        }
        items.push(("Desagrupar".into(), GroupFree(n)));
        items.push(("Cerrar grupo".into(), GroupClose(n)));
        menu(self.win.0, items);
    }
    pub unsafe fn group_edit(&mut self, a: Action) {
        let (GroupNew(n) | GroupAdd(n, _) | GroupOut(n) | GroupFold(n) | GroupName(n) | GroupTint(n, _) | GroupFree(n) | GroupClose(n)) = a
        else {
            return;
        };
        if n >= self.tabs.len() || self.tabs[n].fixed {
            return;
        }
        let own = self.tabs[n].group.clone();
        match a {
            GroupNew(_) => {
                // El primer color que no use otro grupo.
                let used = |c: &usize| self.tabs.iter().any(|t| t.group.as_ref().is_some_and(|g| g.color.get() == *c));
                let color = (0..COLORS.len()).map(|c| (c + 4) % COLORS.len()).find(|c| !used(c)).unwrap_or(4);
                self.tabs[n].group = Some(Group::new("", color, false));
                self.layout();
                self.name_group(n);
            }
            GroupAdd(_, m) => {
                let Some(g) = self.tabs.get(m).and_then(|t| t.group.clone()) else { return };
                self.tabs[n].group = Some(g);
            }
            GroupOut(_) => {
                // Sale por detrás para no partir el grupo.
                let end = self.tabs.iter().rposition(|t| same(&t.group, &own)).unwrap_or(n);
                self.move_tab(n, end);
                self.tabs[end].group = None;
            }
            GroupFold(_) => {
                let Some(g) = &own else { return };
                g.shut.set(!g.shut.get());
                if g.shut.get() && same(&self.tabs[self.active].group, &own) {
                    // La abierta queda dentro: se pasa a la más cercana que siga a la vista.
                    let near = self.seen().into_iter().min_by_key(|m| m.abs_diff(self.active));
                    let near = near.or_else(|| self.tabs.iter().position(|t| t.fixed));
                    self.active = near.unwrap_or_else(|| {
                        self.tabs.push(Tab::default());
                        self.tabs.len() - 1
                    });
                }
            }
            GroupName(_) => self.name_group(n),
            GroupTint(_, c) => own.iter().for_each(|g| g.color.set(c % COLORS.len())),
            GroupFree(_) => self.tabs.iter_mut().filter(|t| same(&t.group, &own)).for_each(|t| t.group = None),
            GroupClose(_) => {
                for m in (0..self.tabs.len()).rev().filter(|m| same(&self.tabs[*m].group, &own)) {
                    queue(Close(m));
                }
            }
            _ => {}
        }
    }
    unsafe fn name_group(&self, n: usize) {
        let Some(g) = &self.tabs[n].group else { return };
        let now = g.name.borrow().clone();
        if let Some(name) = ask::input(self.win.0, "Nombre del grupo:", &now) {
            *g.name.borrow_mut() = name.trim().chars().take(24).collect();
        }
    }
    /// Quien se acerca a otra pestaña puede marcharse de esta: es el momento de retratarla.
    pub unsafe fn snap(&self) {
        let t = &self.tabs[self.active];
        let recent = t.shot.as_ref().is_some_and(|s| s.1.elapsed().as_secs() < 3);
        if let Some(v) = t.view.as_ref().filter(|_| !recent && !t.private && t.loading == 0 && self.peeks()) {
            engine::snapshot(v, self.win.0, t.id);
        }
    }
    /// Quien cambia con el teclado no pasa por la barra: cada página se retrata una vez al poco de abrirse.
    pub unsafe fn snap_new(&self) {
        if self.tabs[self.active].shot.is_none() && IsIconic(self.win.0) == 0 {
            self.snap();
        }
    }
    /// Archivo con la imagen de una página. El nombre no dice cuál es.
    fn shot_file(&self, url: &str) -> Option<PathBuf> {
        let name = update::sha256(url.as_bytes())?;
        Some(self.root.join("vistas").join(&name[..24]).with_extension("png"))
    }
    /// Al cerrar se guardan las imágenes de lo que se volverá a abrir y se borran las demás.
    pub unsafe fn keep_shots(&self) {
        let dir = self.root.join("vistas");
        if self.lock.is_none() {
            return;
        }
        if !self.on("record") || self.on("no_peek") {
            let _ = fs::remove_dir_all(dir);
            return;
        }
        let _ = fs::create_dir_all(&dir);
        let mut keep = vec![];
        for t in self.tabs.iter().filter(|t| !t.private && allowed(&t.url) && (t.fixed || self.on("restore"))) {
            let Some(file) = self.shot_file(&t.url) else { continue };
            if let Some((pic, _)) = &t.shot {
                pic.save(&file);
            }
            keep.push(file);
        }
        for f in fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()) {
            if !keep.contains(&f) {
                let _ = fs::remove_file(f);
            }
        }
    }
    /// Logos de las pestañas que se van a restaurar: se ven aunque la web no se haya abierto aún.
    fn logo_file(&self, url: &str) -> Option<PathBuf> {
        let name = update::sha256(sites::host(url).as_bytes())?;
        Some(self.root.join("logos").join(&name[..24]).with_extension("png"))
    }
    pub unsafe fn keep_logos(&self) {
        let dir = self.root.join("logos");
        if self.lock.is_none() {
            return;
        }
        if !self.on("record") {
            let _ = fs::remove_dir_all(dir);
            return;
        }
        let _ = fs::create_dir_all(&dir);
        let mut keep = vec![];
        for t in self.tabs.iter().filter(|t| !t.private && allowed(&t.url) && (t.fixed || self.on("restore"))) {
            let Some(file) = self.logo_file(&t.url).filter(|f| !keep.contains(f)) else { continue };
            if let Some(pic) = &t.icon {
                pic.save(&file);
            }
            keep.push(file);
        }
        for f in fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()) {
            if !keep.contains(&f) {
                let _ = fs::remove_file(f);
            }
        }
    }
    pub unsafe fn load_logos(&mut self) {
        for n in 0..self.tabs.len() {
            if self.tabs[n].icon.is_none() && allowed(&self.tabs[n].url) {
                self.tabs[n].icon = self.logo_file(&self.tabs[n].url).and_then(|f| design::Picture::file(&f));
            }
        }
    }
    fn peeks(&self) -> bool {
        !self.on("no_peek") && !self.gaming()
    }
    /// Vista previa de la pestaña que señala el ratón.
    pub unsafe fn peek(&self, n: usize) {
        let place = SCENE.with_borrow(|s| s.labels.iter().find(|l| l.0.top == 4 && matches!(l.5, Select(m) if m == n)).map(|l| (l.0, l.1.clone())));
        let (Some((r, label)), Some(t)) = (place, self.tabs.get(n)) else {
            return;
        };
        if self.on("no_peek") {
            // Sin vista previa, al menos el nombre que no cabe.
            if label.chars().count() > 14 {
                let mut p = POINT { x: (r.left + r.right) / 2, y: r.bottom + 6 };
                ClientToScreen(self.win.0, &mut p);
                pop::tip(self.win.0, p.x, p.y, &label);
            }
            return;
        }
        let title = if !t.title.is_empty() {
            t.title.clone()
        } else if t.url.is_empty() {
            tr(if t.private { "Pestaña privada" } else { "Nueva pestaña" })
        } else {
            t.url.clone()
        };
        let host = if allowed(&t.url) { sites::host(&t.url) } else { String::new() };
        let pic = match &t.shot {
            _ if n == self.active || t.private || !self.peeks() => None,
            Some(s) => Some(s.0.clone()),
            // Aún no se ha abierto desde que arrancó RIFT: vale la de la última vez.
            None => self.shot_file(&t.url).and_then(|f| design::Picture::file(&f)),
        };
        let mut p = POINT { x: r.left, y: r.bottom + 8 };
        ClientToScreen(self.win.0, &mut p);
        pop::card(self.win.0, p.x, p.y, &title, &host, pic);
    }
}
fn title(g: &Group) -> String {
    let name = g.name.borrow();
    if name.is_empty() { tr(COLORS[g.color.get()]) } else { name.clone() }
}
#[test]
fn groups_stay_together() {
    let (a, b) = (Group::new("A", 0, false), Group::new("B", 9, false));
    assert_eq!(b.color.get(), 2);
    let tab = |g: Option<&Rc<Group>>| Tab { group: g.cloned(), ..Default::default() };
    let mut v = vec![tab(Some(&a)), tab(None), tab(Some(&a)), Tab { fixed: true, ..tab(None) }, tab(Some(&b))];
    assert_eq!(gathered(&v), [3, 0, 2, 1, 4]);
    v = vec![tab(Some(&a)), tab(None), tab(Some(&a)), tab(Some(&b)), tab(None)];
    // Entre dos del mismo grupo entra en él; una suelta entre distintos, no.
    assert!(landed(&v, 1).is_some_and(|g| Rc::ptr_eq(&g, &a)));
    assert!(landed(&v, 4).is_none());
    // La única de su grupo lo conserva allá donde vaya.
    assert!(landed(&v, 3).is_some_and(|g| Rc::ptr_eq(&g, &b)));
    v = vec![tab(Some(&a)), tab(Some(&a)), tab(None), tab(Some(&a))];
    assert!(landed(&v, 0).is_some() && landed(&v, 3).is_none());
}
