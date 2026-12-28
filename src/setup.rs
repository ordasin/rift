//! Ventana para instalar y desinstalar RIFT.
use super::*;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

const W: i32 = 760;
const H: i32 = 520;
const ACCENT: u32 = 0xff4035;
const WM_MOUSELEAVE: u32 = 0x2a3;
/// El avance se ve al menos este tiempo, aunque copiar tarde menos.
const SHOWN: f32 = 1100.;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// Primera vez que se abre RIFT.
    First,
    /// Desde los ajustes, con RIFT en marcha.
    Later,
    Remove,
}
#[derive(Clone, Copy, PartialEq)]
pub enum End {
    Closed,
    Skip,
    Done,
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Ask,
    Work,
    Done,
    Failed,
}
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Main,
    Second,
    Switch,
    Close,
    /// Abre la lista de idiomas.
    Tongue,
    Lang(usize),
}
const SPOTS: usize = 5 + lang::ALL.len();
impl Hit {
    fn spot(self) -> usize {
        match self {
            Hit::Main => 0,
            Hit::Second => 1,
            Hit::Switch => 2,
            Hit::Close => 3,
            Hit::Tongue => 4,
            Hit::Lang(n) => 5 + n,
        }
    }
}
struct Show {
    kind: Kind,
    page: Page,
    born: Instant,
    since: Instant,
    /// Interruptor: acceso en el escritorio o borrar los datos.
    on: bool,
    knob: f32,
    hot: Option<Hit>,
    heat: [f32; SPOTS],
    list: bool,
    drop: f32,
    /// Idioma elegido aquí. Sin tocarlo se sigue el de Windows.
    lang: Option<usize>,
    bar: f32,
    areas: Vec<(RECT, Hit)>,
    end: Option<End>,
    move_it: bool,
}
thread_local! {static NOW: RefCell<Option<Show>> = const { RefCell::new(None) };}

fn over(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}
unsafe fn width(dc: HDC, s: &str, font: HFONT) -> i32 {
    let old = SelectObject(dc, font);
    let mut r = RECT::default();
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
    SelectObject(dc, old);
    r.right
}
unsafe fn text(dc: HDC, s: &str, mut r: RECT, font: HFONT, color: u32, flags: u32) {
    let old = SelectObject(dc, font);
    SetTextColor(dc, rgb(color));
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | DT_NOPREFIX);
    SelectObject(dc, old);
}
struct Fonts {
    title: HFONT,
    body: HFONT,
    bold: HFONT,
    tiny: HFONT,
    icon: HFONT,
    small: HFONT,
    big: HFONT,
}
impl Fonts {
    unsafe fn new() -> Self {
        Self { title: font(-28), body: font(15), bold: font(-16), tiny: font(-11), icon: ui::glyphs(11), small: ui::glyphs(16), big: ui::glyphs(30) }
    }
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.title, self.body, self.bold, self.tiny, self.icon, self.small, self.big] {
            unsafe { DeleteObject(f) };
        }
    }
}
impl Show {
    fn go(&mut self, page: Page) {
        self.page = page;
        self.since = Instant::now();
        self.hot = None;
        self.heat = [0.; SPOTS];
        self.list = false;
    }
    fn hot(&self, h: Hit) -> f32 {
        self.heat[h.spot()]
    }
    /// Lleva cada valor hacia su destino. `dt` en milisegundos: igual a cualquier frecuencia.
    fn step(&mut self, dt: f32) {
        let near = |v: &mut f32, to: f32, ms: f32| *v += (to - *v) * (1. - (-dt / ms).exp());
        let hot = self.hot.map(Hit::spot);
        for (n, v) in self.heat.iter_mut().enumerate() {
            near(v, (hot == Some(n)) as u8 as f32, 55.);
        }
        near(&mut self.drop, self.list as u8 as f32, 50.);
        near(&mut self.knob, self.on as u8 as f32, 60.);
        let to = match self.page {
            Page::Work => anim::past(self.since, SHOWN) * 0.94,
            Page::Done => 1.,
            _ => 0.,
        };
        near(&mut self.bar, to, 90.);
    }
    /// Nada se mueve, aparte del fondo.
    fn calm(&self) -> bool {
        let hot = self.hot.map(Hit::spot);
        let still = |v: f32, on: bool| (v - on as u8 as f32).abs() < 0.01;
        self.page != Page::Work
            && self.since.elapsed().as_millis() > 600
            && still(self.knob, self.on)
            && still(self.drop, self.list)
            && self.heat.iter().enumerate().all(|(n, v)| still(*v, hot == Some(n)))
    }
    fn words(&self) -> (&'static str, &'static str) {
        let remove = self.kind == Kind::Remove;
        match self.page {
            Page::Ask if remove => ("¿Desinstalar RIFT de este equipo?", "Se quitarán el programa y sus accesos directos."),
            Page::Ask => ("Instalar RIFT en este equipo", "Con acceso en el menú Inicio y desinstalador. No necesita permisos de administrador."),
            Page::Work if remove => ("Desinstalando…", ""),
            Page::Work => ("Instalando…", ""),
            Page::Done if remove => ("RIFT se ha desinstalado", ""),
            Page::Done if self.kind == Kind::First => ("RIFT está instalado", "Ya puedes borrar el archivo que descargaste."),
            Page::Done => ("RIFT está instalado", "Ábrelo desde el menú Inicio la próxima vez. Al cerrar esta ventana de RIFT podrás borrar el archivo que descargaste."),
            Page::Failed if remove => ("No se pudo quitar todo", "Cierra RIFT y vuelve a intentarlo."),
            Page::Failed => ("No se pudo instalar RIFT", "Puedes seguir usándolo sin instalar."),
        }
    }
    fn buttons(&self) -> (Option<&'static str>, Option<&'static str>) {
        let remove = self.kind == Kind::Remove;
        match self.page {
            Page::Ask if remove => (Some("Desinstalar"), Some("Cancelar")),
            Page::Ask => (Some("Instalar"), Some("Usar sin instalar")),
            Page::Work => (None, None),
            Page::Done if self.kind == Kind::First => (Some("Abrir RIFT"), None),
            Page::Done => (Some("Aceptar"), None),
            Page::Failed if remove => (Some("Aceptar"), None),
            Page::Failed => (Some("Reintentar"), Some("Usar sin instalar")),
        }
    }
    /// Textos y botones de la pantalla actual, bajados `dy` píxeles.
    unsafe fn page(&mut self, dc: HDC, f: &Fonts, dy: i32) {
        self.areas.clear();
        self.areas.push((rect(W - 52, 0, 52, 44), Hit::Close));
        let mid = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
        let (title, detail) = self.words();
        let done = self.page == Page::Done;
        let top = if done { 278 } else { 214 };
        text(dc, &tr(title), rect(30, top + dy, W - 60, 42), f.title, 0xffffff, mid);
        if !detail.is_empty() {
            let r = rect(50, top + 48 + dy, W - 100, 44);
            text(dc, &tr(detail), r, f.body, 0xc4c4cf, DT_CENTER | DT_WORDBREAK);
        }
        if done {
            // La marca crece un poco al aparecer.
            let t = anim::ease(anim::past(self.since, 420.));
            let size = (44. + 20. * t) as i32;
            let r = rect((W - size) / 2, 234 - size / 2 + dy, size, size);
            design::shape(dc, rect(r.left - 8, r.top - 8, size + 16, size + 16), size as f32 / 2. + 8., 0x2a000000 | ACCENT, None, None);
            design::round(dc, r, size as f32 / 2., ACCENT, None);
            text(dc, "\u{e73e}", r, f.big, 0xffffff, mid);
        }
        if self.page == Page::Work {
            let r = rect(210, 296 + dy, W - 420, 8);
            design::shape(dc, r, 4., 0x30ffffff, None, None);
            let w = ((r.right - r.left) as f32 * self.bar) as i32;
            if w >= 8 {
                design::round(dc, rect(r.left, r.top, w, 8), 4., ACCENT, None);
            }
        }
        if self.page == Page::Ask {
            let remove = self.kind == Kind::Remove;
            let label = tr(if remove { "Borrar también mis datos" } else { "Acceso directo en el escritorio" });
            let r = rect(190, if remove { 306 } else { 316 } + dy, W - 380, if remove { 66 } else { 48 });
            let light = 0x16 + (self.hot(Hit::Switch) * 14.) as u32;
            design::shape(dc, r, 16., light << 24 | 0xffffff, None, None);
            let line = rect(r.left + 20, r.top + if remove { 9 } else { 14 }, r.right - r.left - 90, 20);
            text(dc, &label, line, f.body, 0xf2f2f7, DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
            if remove {
                let below = rect(line.left, line.top + 24, r.right - r.left - 90, 28);
                let color = design::mix(0xa6a6b2, 0xff8a80, (self.knob * 100.) as u32);
                text(dc, &tr("Favoritos, historial y sesiones. No se puede deshacer."), below, f.tiny, color, DT_WORDBREAK);
            }
            let (x, y) = (r.right - 62, (r.top + r.bottom) / 2 - 11);
            design::round(dc, rect(x, y, 42, 22), 11., design::mix(0x4a4a54, ACCENT, (self.knob * 100.) as u32), None);
            design::round(dc, rect(x + 3 + (self.knob * 20.).round() as i32, y + 3, 16, 16), 8., 0xffffff, None);
            self.areas.push((r, Hit::Switch));
        }
        let (main, second) = self.buttons();
        if let Some(label) = main {
            let label = tr(label);
            let tag = (self.page == Page::Ask && self.kind != Kind::Remove).then(|| tr("Recomendado"));
            let w = width(dc, &label, f.bold);
            let extra = tag.as_ref().map_or(0, |t| width(dc, t, f.tiny) + 20);
            let gap = if extra > 0 { 12 } else { 0 };
            let all = w + gap + extra;
            let size = (all + 56).max(220);
            let r = rect((W - size) / 2, 398 + dy, size, 50);
            let h = self.hot(Hit::Main);
            // Resplandor: tres capas que crecen al pasar el ratón.
            for n in 1..=3 {
                let g = (n as f32 * (3. + 2. * h)) as i32;
                let a = (14. + 12. * h) as u32;
                design::shape(dc, rect(r.left - g, r.top - g, size + 2 * g, 50 + 2 * g), 25. + g as f32, a << 24 | ACCENT, None, None);
            }
            let up = design::mix(design::mix(ACCENT, 0xffffff, 12), 0xffffff, (h * 14.) as u32);
            let low = design::mix(design::mix(ACCENT, 0, 12), 0xffffff, (h * 10.) as u32);
            design::shape(dc, r, 25., 0xff000000 | up, Some(0xff000000 | low), None);
            let x = r.left + (size - all) / 2;
            text(dc, &label, rect(x, r.top, w + 4, 48), f.bold, 0xffffff, DT_VCENTER | DT_SINGLELINE);
            if let Some(t) = tag {
                let chip = rect(x + w + gap, r.top + 14, extra, 22);
                design::shape(dc, chip, 11., 0x46000000, None, None);
                text(dc, &t, chip, f.tiny, 0xffffff, mid);
            }
            self.areas.push((r, Hit::Main));
        }
        if let Some(label) = second {
            let label = tr(label);
            let size = width(dc, &label, f.body) + 44;
            let r = rect((W - size) / 2, 460 + dy, size, 36);
            let h = self.hot(Hit::Second);
            design::shape(dc, r, 18., ((h * 28.) as u32) << 24 | 0xffffff, None, None);
            text(dc, &label, r, f.body, design::mix(0xb8b8c4, 0xffffff, (h * 100.) as u32), mid);
            self.areas.push((r, Hit::Second));
        }
    }
    fn speaks(&self) -> bool {
        self.kind != Kind::Remove && self.page == Page::Ask
    }
    /// Idioma actual y, si está abierta, la lista por encima de lo demás.
    unsafe fn tongues(&mut self, dc: HDC, f: &Fonts) {
        if !self.speaks() {
            return;
        }
        let name = lang::ALL[lang::index()].0;
        let r = rect(16, 12, width(dc, name, f.body) + 74, 34);
        let light = 0x14 + (self.hot(Hit::Tongue).max(self.drop) * 20.) as u32;
        design::shape(dc, r, 17., light << 24 | 0xffffff, None, None);
        let line = DT_VCENTER | DT_SINGLELINE;
        text(dc, "\u{e774}", rect(r.left + 14, r.top, 20, 34), f.small, 0xf2f2f7, line);
        text(dc, name, rect(r.left + 38, r.top, r.right - r.left, 33), f.body, 0xf2f2f7, line);
        text(dc, "\u{e70d}", rect(r.right - 26, r.top + 1, 20, 34), f.icon, 0xb8b8c4, line);
        if self.list {
            // Con la lista abierta, lo de debajo no recibe clics.
            self.areas.retain(|a| a.1 == Hit::Close);
        }
        self.areas.push((r, Hit::Tongue));
        if self.drop < 0.02 {
            return;
        }
        let rows = lang::ALL.len().div_ceil(2) as i32;
        let full = rows * 38 + 16;
        let tall = (full as f32 * self.drop) as i32;
        let area = rect(16, 52, 316, tall);
        design::shape(dc, area, 16., 0xff1b1b21, None, Some(0x3a3a44));
        let saved = SaveDC(dc);
        IntersectClipRect(dc, area.left, area.top, area.right, area.bottom - 4);
        for (n, l) in lang::ALL.iter().enumerate() {
            let r = rect(24 + (n as i32 / rows) * 152, 60 + (n as i32 % rows) * 38, 148, 36);
            if r.bottom > area.bottom {
                continue;
            }
            let on = n == lang::index();
            let h = self.hot(Hit::Lang(n));
            let a = if on { 0x38000000 | ACCENT } else { ((h * 26.) as u32) << 24 | 0xffffff };
            design::shape(dc, r, 10., a, None, None);
            text(dc, l.0, rect(r.left + 14, r.top, 130, 35), f.body, if on { 0xffffff } else { 0xd8d8e0 }, line);
            if self.list {
                self.areas.push((r, Hit::Lang(n)));
            }
        }
        RestoreDC(dc, saved);
    }
    fn press(&mut self, h: Hit) {
        if self.list && !matches!(h, Hit::Tongue | Hit::Lang(_)) {
            self.list = false;
            return;
        }
        match (h, self.page) {
            (_, Page::Work) => {}
            (Hit::Tongue, _) => self.list = !self.list,
            (Hit::Lang(n), _) => {
                self.list = false;
                self.lang = Some(n + 1);
                if lang::set(n + 1) {
                    self.since = Instant::now();
                }
            }
            (Hit::Switch, _) => self.on = !self.on,
            (Hit::Second, _) => self.end = Some(End::Skip),
            (Hit::Close, Page::Done) if self.kind == Kind::First => self.end = Some(End::Closed),
            (Hit::Close, p) => self.end = Some(if p == Page::Done { End::Done } else { End::Closed }),
            (Hit::Main, Page::Done) => self.end = Some(End::Done),
            (Hit::Main, Page::Failed) if self.kind == Kind::Remove => self.end = Some(End::Closed),
            (Hit::Main, _) => self.move_it = true,
        }
    }
}
fn with<T>(f: impl FnOnce(&mut Show) -> T) -> Option<T> {
    NOW.with(|n| n.try_borrow_mut().ok().and_then(|mut n| n.as_mut().map(f)))
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    let at = |x, y| with(|s| s.areas.iter().find(|a| over(&a.0, x, y)).map(|a| a.1)).flatten();
    match msg {
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST => {
            // Se arrastra desde cualquier sitio que no sea un botón.
            let mut r = RECT::default();
            GetWindowRect(hwnd, &mut r);
            let hit = at(x - r.left, y - r.top);
            // Fuera de la lista, un clic la cierra.
            let open = with(|s| s.list) == Some(true);
            return if hit.is_some() || open { HTCLIENT as isize } else { HTCAPTION as isize };
        }
        WM_NCMOUSEMOVE | WM_NCMOUSELEAVE => {
            with(|s| s.hot = None);
        }
        WM_MOUSEMOVE => {
            let h = at(x, y);
            with(|s| s.hot = h);
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
            return 0;
        }
        WM_MOUSELEAVE => {
            with(|s| s.hot = None);
            return 0;
        }
        WM_LBUTTONUP => {
            if let Some(h) = at(x, y) {
                with(|s| s.press(h));
            } else {
                with(|s| s.list = false);
            }
            return 0;
        }
        WM_KEYDOWN => {
            match wp as u16 {
                VK_RETURN => with(|s| s.press(Hit::Main)),
                VK_ESCAPE => with(|s| s.press(Hit::Close)),
                VK_SPACE => with(|s| if s.page == Page::Ask { s.press(Hit::Switch) }),
                _ => None,
            };
            return 0;
        }
        WM_SETCURSOR if lp as u16 as u32 == HTCLIENT && with(|s| s.hot.is_some()) == Some(true) => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        WM_CLOSE => {
            with(|s| s.press(Hit::Close));
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
unsafe fn sky(kind: usize, accent: u32) -> Canvas {
    let c = Canvas::new(W, H);
    if !c.bits.is_null() {
        let p = scene::render(kind, W, H, accent);
        std::ptr::copy_nonoverlapping(p.as_ptr(), c.bits, p.len());
    }
    c
}
/// Enseña la ventana. `job` hace el trabajo en otro hilo y recibe el interruptor.
pub unsafe fn show(owner: HWND, kind: Kind, job: fn(bool) -> bool) -> (End, Option<usize>) {
    let module = GetModuleHandleW(null_mut());
    let class = wide("RiftSetup");
    RegisterClassW(&WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: module,
        hIcon: LoadIconW(module, 101usize as *const u16),
        lpszClassName: class.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    });
    let mut o = RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) };
    if !owner.is_null() {
        GetWindowRect(owner, &mut o);
    }
    let now = Instant::now();
    NOW.set(Some(Show {
        kind,
        page: Page::Ask,
        born: now,
        since: now,
        on: kind != Kind::Remove,
        knob: (kind != Kind::Remove) as u8 as f32,
        hot: None,
        heat: [0.; SPOTS],
        list: false,
        drop: 0.,
        lang: None,
        bar: 0.,
        areas: vec![],
        end: None,
        move_it: false,
    }));
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        wide("RIFT").as_ptr(),
        WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
        (o.left + o.right - W) / 2,
        (o.top + o.bottom - H) / 2,
        W,
        H,
        owner,
        null_mut(),
        module,
        null_mut(),
    );
    if hwnd.is_null() {
        NOW.set(None);
        return (End::Skip, None);
    }
    design::corners(hwnd);
    let mut fonts = Fonts::new();
    let mut spoken = lang::index();
    // Dos versiones del mismo cielo que se funden sin parar: parece que respira.
    let (calm, live) = (sky(1, ACCENT), sky(1, 0xff7a35));
    let (page, out) = (Canvas::new(W, H), Canvas::new(W, H));
    let screen = GetDC(null_mut());
    let dcs: Vec<HDC> = [calm, live, page, out]
        .iter()
        .map(|c| {
            let dc = CreateCompatibleDC(screen);
            SelectObject(dc, c.bmp);
            SetBkMode(dc, TRANSPARENT as _);
            dc
        })
        .collect();
    ReleaseDC(null_mut(), screen);
    let melt = |to: HDC, from: HDC, n: f32| {
        let f = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (n.clamp(0., 1.) * 255.).round() as u8,
            AlphaFormat: 0,
        };
        AlphaBlend(to, 0, 0, W, H, from, 0, 0, W, H, f);
    };
    let moves = anim::allowed();
    let mut pace = anim::Pace::new(hwnd);
    let mut work: Option<Receiver<bool>> = None;
    let mut last = Instant::now();
    let mut shown = false;
    if !owner.is_null() {
        EnableWindow(owner, 0);
    }
    let mut quit = false;
    let end = 'run: loop {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                quit = true;
                break 'run End::Closed;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(e) = with(|s| s.end).flatten() {
            break e;
        }
        if with(|s| std::mem::take(&mut s.move_it)) == Some(true) {
            let on = with(|s| {
                s.go(Page::Work);
                s.bar = 0.;
                s.on
            });
            let (tx, rx) = channel();
            let on = on.unwrap_or(false);
            std::thread::spawn(move || {
                use windows_sys::Win32::System::Com::*;
                CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _);
                let ok = job(on);
                CoUninitialize();
                let _ = tx.send(ok);
            });
            work = Some(rx);
        }
        let waited = with(|s| s.page == Page::Work && s.since.elapsed().as_secs_f32() * 1000. >= SHOWN);
        if let (Some(true), Some(rx)) = (waited, &work) {
            let ok = match rx.try_recv() {
                Ok(ok) => Some(ok),
                Err(TryRecvError::Disconnected) => Some(false),
                Err(TryRecvError::Empty) => None,
            };
            if let Some(ok) = ok {
                work = None;
                with(|s| s.go(if ok { Page::Done } else { Page::Failed }));
            }
        }
        if spoken != lang::index() {
            // El chino usa otra letra.
            spoken = lang::index();
            fonts = Fonts::new();
        }
        let dt = last.elapsed().as_secs_f32() * 1000.;
        last = Instant::now();
        with(|s| {
            s.step(if moves { dt.min(50.) } else { 1e4 });
            let life = s.born.elapsed().as_secs_f32();
            let (sky, buffer, out) = (dcs[0], dcs[2], dcs[3]);
            BitBlt(out, 0, 0, W, H, sky, 0, 0, SRCCOPY);
            if moves {
                melt(out, dcs[1], 0.5 - 0.5 * (life * 0.9).cos());
            }
            // El logo es siempre el mismo y no cambia de sitio entre pantallas.
            BitBlt(buffer, 0, 0, W, H, out, 0, 0, SRCCOPY);
            let t = if moves { anim::ease(anim::past(s.born, 520.)) } else { 1. };
            design::logo(buffer, rect(170, 66 + (14. * (1. - t)) as i32, W - 340, 105), false);
            text(buffer, "\u{e8bb}", rect(W - 52, 0, 52, 44), fonts.icon, design::mix(0x9a9aa6, 0xffffff, (s.hot(Hit::Close) * 100.) as u32), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            text(buffer, env!("CARGO_PKG_VERSION"), rect(18, H - 28, 120, 20), fonts.tiny, 0x8a8a96, DT_SINGLELINE);
            GdiFlush();
            melt(out, buffer, t);
            BitBlt(buffer, 0, 0, W, H, out, 0, 0, SRCCOPY);
            let t = if moves { anim::ease(anim::past(s.since, 340.)) } else { 1. };
            s.page(buffer, &fonts, (18. * (1. - t)).round() as i32);
            GdiFlush();
            melt(out, buffer, t);
            s.tongues(out, &fonts);
        });
        if !shown {
            shown = true;
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
        }
        let dc = GetDC(hwnd);
        BitBlt(dc, 0, 0, W, H, dcs[3], 0, 0, SRCCOPY);
        ReleaseDC(hwnd, dc);
        GdiFlush();
        if IsIconic(hwnd) != 0 || !moves || with(|s| s.calm()) == Some(true) {
            // Solo respira el fondo, muy despacio: no hace falta seguir al monitor.
            MsgWaitForMultipleObjects(0, null_mut(), 0, 33, QS_ALLINPUT);
        } else {
            pace.wait();
        }
    };
    // Antes de destruirla: si no, Windows activaría otra aplicación.
    if !owner.is_null() {
        EnableWindow(owner, 1);
    }
    DestroyWindow(hwnd);
    for dc in dcs {
        DeleteDC(dc);
    }
    for c in [calm, live, page, out] {
        c.free();
    }
    let lang = NOW.take().and_then(|s| s.lang);
    if quit {
        PostQuitMessage(0);
    }
    (end, lang)
}
