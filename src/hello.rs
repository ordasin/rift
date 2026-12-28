//! La primera vez que se abre RIFT: buscador, tema y lo básico.
use super::*;
use windows_sys::Win32::{Graphics::GdiPlus::*, System::LibraryLoader::GetModuleHandleW};

const W: i32 = 880;
const H: i32 = 620;
/// Ancho de la portada, a la izquierda, y zona de los ajustes.
const COVER: i32 = 308;
const X: i32 = COVER + 32;
const WIDE: i32 = W - X - 32;
const PANEL: u32 = 0x141418;
const LINE: u32 = 0x2b2b33;
const WM_MOUSELEAVE: u32 = 0x2a3;
/// Letra y degradado de cada buscador, en el orden de `seek::ALL`. Google lleva su dibujo.
const MARKS: [(&str, u32, u32); 6] = [
    ("D", 0xf0713f, 0xcf4420),
    ("", 0xffffff, 0xeceef2),
    ("b", 0x23b8b0, 0x0c6a8c),
    ("B", 0xff6a3a, 0xe03a16),
    ("e", 0x4aa860, 0x26713a),
    ("Q", 0x7a78ff, 0x4a45dc),
];
/// Nombre, explicación, icono, color y ajuste.
const SWITCHES: [(&str, &str, &str, u32, &str); 4] = [
    ("Bloquear anuncios", "Corta anuncios y rastreadores", "\u{ea18}", 0xe08a1e, "ads"),
    ("Recuperar mis pestañas", "Vuelve a cargar la última sesión", "\u{e777}", 0x8f6bff, "restore"),
    ("Detectar juegos", "Activa Gaming al abrir un juego", "\u{e7fc}", 0x23b26d, "auto"),
    ("Guardar historial", "Solo en este equipo", "\u{e81c}", 0x3d8bff, "record"),
];
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Engine(usize),
    Theme(usize),
    Switch(usize),
    Main,
    Close,
}
const SPOTS: usize = MARKS.len() + design::THEMES.len() + SWITCHES.len() + 2;
impl Hit {
    fn spot(self) -> usize {
        let (a, b) = (MARKS.len(), MARKS.len() + design::THEMES.len());
        match self {
            Hit::Engine(n) => n,
            Hit::Theme(n) => a + n,
            Hit::Switch(n) => b + n,
            Hit::Main => b + SWITCHES.len(),
            Hit::Close => b + SWITCHES.len() + 1,
        }
    }
    fn all() -> impl Iterator<Item = Hit> {
        (0..MARKS.len())
            .map(Hit::Engine)
            .chain((0..design::THEMES.len()).map(Hit::Theme))
            .chain((0..SWITCHES.len()).map(Hit::Switch))
            .chain([Hit::Main, Hit::Close])
    }
    fn area(self) -> RECT {
        match self {
            Hit::Engine(n) => rect(X + n as i32 % 3 * 172, 58 + n as i32 / 3 * 60, 164, 52),
            Hit::Theme(n) => rect(X + n as i32 * 64, 220, 60, 62),
            Hit::Switch(n) => rect(X, 326 + n as i32 * 54, WIDE, 54),
            Hit::Main => rect(W - 32 - 188, 558, 188, 44),
            Hit::Close => rect(W - 48, 0, 48, 40),
        }
    }
    fn at(x: i32, y: i32) -> Option<Hit> {
        Hit::all().find(|h| {
            let r = h.area();
            x >= r.left && x < r.right && y >= r.top && y < r.bottom
        })
    }
}
#[derive(Default)]
struct Show {
    engine: usize,
    theme: usize,
    on: [bool; SWITCHES.len()],
    knob: [f32; SWITCHES.len()],
    heat: [f32; SPOTS],
    hot: Option<Hit>,
    /// Lo pulsado, a la espera de que RIFT lo aplique.
    asked: Vec<Action>,
    dirty: bool,
    end: bool,
    /// Color que se deja atrás al cambiar de tema, y cuánto falta: de 0 a 1.
    past: u32,
    turn: f32,
    /// La portada hay que volver a dibujarla.
    repaint: bool,
}
thread_local! {static NOW: RefCell<Option<Show>> = const { RefCell::new(None) };}
fn with<T>(f: impl FnOnce(&mut Show) -> T) -> Option<T> {
    NOW.with(|n| n.try_borrow_mut().ok().and_then(|mut n| n.as_mut().map(f)))
}
struct Fonts {
    title: HFONT,
    body: HFONT,
    bold: HFONT,
    tiny: HFONT,
    icon: HFONT,
    big: HFONT,
    row: HFONT,
    glyph: HFONT,
}
impl Drop for Fonts {
    fn drop(&mut self) {
        for f in [self.title, self.body, self.bold, self.tiny, self.icon, self.big, self.row, self.glyph] {
            unsafe { DeleteObject(f) };
        }
    }
}
unsafe fn text(dc: HDC, s: &str, mut r: RECT, font: HFONT, color: u32, flags: u32) {
    let old = SelectObject(dc, font);
    SetTextColor(dc, rgb(color));
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    SelectObject(dc, old);
}
/// La G de Google, con sus cuatro colores.
unsafe fn google(dc: HDC, r: RECT) {
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (cx, cy, k) = ((r.left + r.right) as f32 / 2., (r.top + r.bottom) as f32 / 2., 6.4);
    let parts = [(0xffea4335, 194., 124.), (0xfffbbc05, 148., 48.), (0xff34a853, 46., 104.), (0xff4285f4, -2., 50.)];
    for (color, from, sweep) in parts {
        let mut pen = null_mut();
        if GdipCreatePen1(color, 3.4, UnitPixel, &mut pen) == 0 {
            GdipDrawArc(g, pen, cx - k, cy - k, 2. * k, 2. * k, from, sweep);
            GdipDeletePen(pen);
        }
    }
    let mut brush = null_mut();
    if GdipCreateSolidFill(0xff4285f4, &mut brush) == 0 {
        GdipFillRectangle(g, brush.cast(), cx, cy - 1.6, k + 1.6, 3.3);
        GdipDeleteBrush(brush.cast());
    }
    GdipDeleteGraphics(g);
}
unsafe fn melt(to: HDC, from: HDC, w: i32, n: f32) {
    let f = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: (n.clamp(0., 1.) * 255.).round() as u8,
        AlphaFormat: 0,
    };
    AlphaBlend(to, 0, 0, w, H, from, 0, 0, w, H, f);
}
/// Portada con el fondo del tema, más oscura por abajo para que se lea el texto.
unsafe fn sky(to: &Canvas, theme: usize) {
    if to.bits.is_null() {
        return;
    }
    // RIFT ya tiene puesto el tema: si lleva foto, es la suya. La franja de la barra sobra.
    let path = SCENE.with_borrow(|s| s.photo.clone());
    let photo = path.and_then(|p| scene::photo(&p, COVER, H + BAR));
    let (p, base) = match photo {
        Some(p) => (p[(BAR * COVER) as usize..].to_vec(), 26),
        // OLED es negro: solo un reflejo.
        None if design::VIEW[theme].is_none() => (scene::render(0, COVER, H, design::ACCENTS[theme]), 70),
        None => (scene::render(design::VIEW[theme].unwrap_or(0), COVER, H, design::ACCENTS[theme]), 12),
    };
    let out = std::slice::from_raw_parts_mut(to.bits, p.len());
    for (y, (row, old)) in out.chunks_mut(COVER as usize).zip(p.chunks(COVER as usize)).enumerate() {
        let shade = base + (y as u32 * (76u32.max(base + 20) - base) / H as u32);
        for (o, c) in row.iter_mut().zip(old) {
            *o = design::mix(*c & 0xffffff, 0x08080b, shade);
        }
    }
}
impl Show {
    fn accent(&self) -> u32 {
        design::mix(self.past, design::ACCENTS[self.theme], (anim::ease(self.turn) * 100.) as u32)
    }
    fn press(&mut self, h: Hit) {
        self.dirty = true;
        match h {
            Hit::Engine(n) => {
                self.engine = n;
                self.asked.push(Set("engine", n));
            }
            Hit::Theme(n) if n != self.theme => {
                (self.past, self.turn, self.repaint) = (self.accent(), 0., true);
                self.theme = n;
                self.asked.push(Set("theme", n));
            }
            Hit::Theme(_) => {}
            Hit::Switch(n) => {
                self.on[n] = !self.on[n];
                self.asked.push(Toggle(SWITCHES[n].4));
            }
            Hit::Main | Hit::Close => self.end = true,
        }
    }
    /// Lleva cada valor a su destino. Dice si algo se sigue moviendo.
    fn step(&mut self, dt: f32) -> bool {
        let hot = self.hot.map(Hit::spot);
        let goals = (0..SPOTS).map(|n| hot == Some(n)).chain(self.on);
        let mut busy = self.turn < 1.;
        self.turn = (self.turn + dt / 340.).min(1.);
        for (v, on) in self.heat.iter_mut().chain(self.knob.iter_mut()).zip(goals) {
            let to = on as u8 as f32;
            if *v != to {
                *v += (to - *v) * (1. - (-dt / 55.).exp());
                if (*v - to).abs() < 0.01 {
                    *v = to;
                }
                busy = true;
            }
        }
        busy
    }
    /// Lo que va sobre la portada.
    unsafe fn cover(&self, dc: HDC, f: &Fonts) {
        let accent = self.accent();
        design::logo(dc, rect(44, 74, COVER - 88, 64), false);
        design::round(dc, rect(36, 424, 30, 4), 2., accent, None);
        let wrap = |s: &str, mut r: RECT, font, color| {
            let old = SelectObject(dc, font);
            SetTextColor(dc, rgb(color));
            DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT);
            let h = r.bottom - r.top;
            r.right = COVER - 28;
            DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, DT_WORDBREAK | DT_NOPREFIX);
            SelectObject(dc, old);
            h
        };
        let h = wrap(&tr("Prepara RIFT a tu gusto"), rect(36, 440, COVER - 64, 0), f.title, 0xffffff);
        wrap(&tr("Puedes cambiarlo cuando quieras en Ajustes."), rect(36, 450 + h, COVER - 64, 0), f.body, 0xc6c6d0);
    }
    unsafe fn draw(&self, dc: HDC, f: &Fonts) {
        let accent = self.accent();
        let ink = |c: u32| if design::luma(c) > 150 { 0x101012 } else { 0xffffff };
        let heat = |h: Hit| self.heat[h.spot()];
        let heads = [("Buscador", "Se usa al escribir en la barra", 20), ("Tema", "", 182), ("Ajustes", "", 290)];
        for (name, about, y) in heads {
            let name = tr(name);
            text(dc, &name, rect(X, y, 300, 28), f.big, 0xffffff, 0);
            if !about.is_empty() {
                let mut m = RECT::default();
                let old = SelectObject(dc, f.big);
                DrawTextW(dc, wide(&name).as_ptr(), -1, &mut m, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(dc, old);
                text(dc, &tr(about), rect(X + m.right + 12, y + 1, WIDE - m.right - 44, 28), f.tiny, 0x8e8e9a, 0);
            }
        }
        for (n, (letter, top, low)) in MARKS.iter().enumerate() {
            let h = Hit::Engine(n);
            let (r, on) = (h.area(), n == self.engine);
            let base = design::mix(if on { design::mix(0x1e1e24, accent, 14) } else { 0x1e1e24 }, 0xffffff, (heat(h) * 6.) as u32);
            let edge = if on { accent } else { design::mix(LINE, 0xffffff, (heat(h) * 14.) as u32) };
            design::round(dc, r, 12., base, Some(edge));
            let mark = rect(r.left + 11, r.top + 11, 30, 30);
            design::shape(dc, mark, 9., 0xff000000 | top, Some(0xff000000 | low), None);
            if letter.is_empty() {
                google(dc, mark);
            } else {
                text(dc, letter, rect(mark.left, mark.top, 30, 29), f.bold, 0xffffff, DT_CENTER);
            }
            let room = if on { 84 } else { 60 };
            text(dc, seek::ALL[n].0, rect(r.left + 50, r.top, 164 - room, 51), f.row, 0xf5f5fa, 0);
            if on {
                let dot = rect(r.right - 27, r.top + 18, 16, 16);
                design::round(dc, dot, 8., accent, None);
                text(dc, "\u{e73e}", dot, f.icon, ink(accent), DT_CENTER);
            }
        }
        for (n, name) in design::THEMES.iter().enumerate() {
            let h = Hit::Theme(n);
            let (r, on) = (h.area(), n == self.theme);
            let card = rect(r.left, r.top, 60, 42);
            let kind = design::VIEW[n].map_or(n, |v| v + scene::FIRST);
            let pic = SCENE.with_borrow_mut(|s| s.thumb(kind, design::ACCENTS[n]));
            if let Some(pic) = pic {
                if on {
                    // Un hueco entre la imagen y el aro.
                    design::round(dc, card, 11., accent, None);
                    design::round(dc, rect(card.left + 2, card.top + 2, 56, 38), 9., PANEL, None);
                    let inner = rect(card.left + 4, card.top + 4, 52, 34);
                    design::paper(dc, inner, 7., &pic, inner, 0, 0);
                } else {
                    let edge = design::mix(LINE, 0xffffff, (heat(h) * 45.) as u32);
                    design::paper(dc, card, 11., &pic, card, 0, 0xff000000 | edge);
                }
            }
            let color = if on { 0xffffff } else { design::mix(0x9a9aa6, 0xffffff, (heat(h) * 60.) as u32) };
            text(dc, name, rect(r.left - 2, card.bottom + 3, 64, 18), f.tiny, color, DT_CENTER);
        }
        let all = rect(X, 326, WIDE, 54 * SWITCHES.len() as i32);
        design::round(dc, all, 14., 0x1e1e24, Some(LINE));
        for (n, (name, about, icon, tint, _)) in SWITCHES.iter().enumerate() {
            let h = Hit::Switch(n);
            let r = h.area();
            if n > 0 {
                ui::fill(dc, rect(r.left + 58, r.top, WIDE - 74, 1), LINE);
            }
            let light = (heat(h) * 14.) as u32;
            design::shape(dc, rect(r.left + 5, r.top + 5, WIDE - 10, 45), 10., light << 24 | 0xffffff, None, None);
            let tile = rect(r.left + 14, r.top + 11, 32, 32);
            let (top, low) = (design::mix(*tint, 0xffffff, 14), design::mix(*tint, 0, 22));
            design::shape(dc, tile, 9., 0xff000000 | top, Some(0xff000000 | low), None);
            text(dc, icon, tile, f.glyph, 0xffffff, DT_CENTER);
            text(dc, &tr(name), rect(r.left + 58, r.top + 7, WIDE - 130, 22), f.row, 0xf5f5fa, 0);
            text(dc, &tr(about), rect(r.left + 58, r.top + 27, WIDE - 130, 18), f.tiny, 0x9696a2, 0);
            let (x, y, k) = (r.right - 56, r.top + 16, self.knob[n]);
            design::round(dc, rect(x, y, 40, 22), 11., design::mix(0x43434d, accent, (k * 100.) as u32), None);
            let knob = design::mix(0xffffff, ink(accent), (k * 100.) as u32);
            design::round(dc, rect(x + 3 + (k * 18.).round() as i32, y + 3, 16, 16), 8., knob, None);
        }
        let (r, h) = (Hit::Main.area(), heat(Hit::Main));
        for n in 1..=3 {
            let g = (n as f32 * (2. + 1.6 * h)) as i32;
            design::shape(dc, rect(r.left - g, r.top - g, 188 + 2 * g, 44 + 2 * g), 22. + g as f32, ((9. + 9. * h) as u32) << 24 | accent, None, None);
        }
        let (up, low) = (design::mix(accent, 0xffffff, 10 + (h * 12.) as u32), design::mix(accent, 0, 12 - (h * 10.) as u32));
        design::shape(dc, r, 22., 0xff000000 | up, Some(0xff000000 | low), None);
        text(dc, &tr("Empezar"), rect(r.left, r.top, 188, 43), f.bold, ink(accent), DT_CENTER);
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            // Lo dibuja el bucle: aquí solo se anota que hace falta.
            ValidateRect(hwnd, null_mut());
            with(|s| s.dirty = true);
            return 0;
        }
        WM_NCHITTEST => {
            // Se arrastra desde cualquier sitio que no sea un botón.
            let mut r = RECT::default();
            GetWindowRect(hwnd, &mut r);
            return if Hit::at(x - r.left, y - r.top).is_some() { HTCLIENT as isize } else { HTCAPTION as isize };
        }
        WM_NCMOUSEMOVE | WM_MOUSELEAVE => {
            with(|s| s.hot = None);
        }
        WM_MOUSEMOVE => {
            with(|s| s.hot = Hit::at(x, y));
            if !cfg!(feature = "probe") {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut t);
            }
            return 0;
        }
        WM_LBUTTONUP => {
            if let Some(h) = Hit::at(x, y) {
                with(|s| s.press(h));
            }
            return 0;
        }
        WM_KEYDOWN => {
            let last = MARKS.len() - 1;
            match wp as u16 {
                VK_RETURN | VK_ESCAPE => with(|s| s.end = true),
                VK_RIGHT | VK_DOWN => with(|s| s.press(Hit::Engine(if s.engine == last { 0 } else { s.engine + 1 }))),
                VK_LEFT | VK_UP => with(|s| s.press(Hit::Engine(if s.engine == 0 { last } else { s.engine - 1 }))),
                _ => None,
            };
            return 0;
        }
        WM_SETCURSOR if lp as u16 as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        WM_CLOSE => {
            with(|s| s.end = true);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
impl App {
    /// Se enseña una sola vez, sobre RIFT ya abierto: cada cambio se ve al momento.
    /// Dice si hay que seguir abierto.
    pub unsafe fn hello(&mut self) -> bool {
        let owner = self.win.0;
        let module = GetModuleHandleW(null_mut());
        let class = wide("RiftHello");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        });
        let on = SWITCHES.map(|s| self.on(s.4));
        NOW.set(Some(Show {
            engine: self.num("engine").min(MARKS.len() - 1),
            theme: self.num("theme").min(design::LAST),
            on,
            knob: on.map(|v| v as u8 as f32),
            dirty: true,
            past: design::ACCENTS[self.num("theme").min(design::LAST)],
            turn: 1.,
            repaint: true,
            ..Default::default()
        }));
        let mut o = RECT::default();
        GetWindowRect(owner, &mut o);
        let (x, y) = ((o.left + o.right - W) / 2, ((o.top + o.bottom - H) / 2).max(0));
        let title = wide("RIFT");
        let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_POPUP, x, y, W, H, owner, null_mut(), module, null_mut());
        if hwnd.is_null() {
            NOW.set(None);
            return true;
        }
        design::corners(hwnd);
        let fonts = Fonts {
            title: font(-26),
            body: font(14),
            bold: font(-15),
            tiny: font(12),
            icon: ui::glyphs(10),
            big: font(-17),
            row: font(14),
            glyph: ui::glyphs(16),
        };
        // Página, fondo, y portada anterior y actual.
        let made = [Canvas::new(W, H), Canvas::new(W, H), Canvas::new(COVER, H), Canvas::new(COVER, H)];
        let dcs = made.each_ref().map(|c| {
            let dc = CreateCompatibleDC(null_mut());
            SetBkMode(dc, TRANSPARENT as _);
            (dc, SelectObject(dc, c.bmp))
        });
        let [page, back, before, after] = dcs.map(|d| d.0);
        let moves = anim::allowed();
        let mut pace = anim::Pace::new(hwnd);
        let mut last = Instant::now();
        let mut born: Option<Instant> = None;
        let (mut shown, mut quit, mut alive) = (false, false, true);
        EnableWindow(owner, 0);
        'run: loop {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    quit = true;
                    break 'run;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // Primero lo elegido aquí y después lo que RIFT tenga pendiente.
            for a in with(|s| std::mem::take(&mut s.asked)).unwrap_or_default() {
                alive &= self.handle(a);
            }
            while let Some(a) = QUEUE.with_borrow_mut(|q| q.pop_front()) {
                alive &= self.handle(a);
            }
            if self.stale.is_some() {
                self.refresh();
            }
            if !alive || with(|s| s.end) != Some(false) {
                break;
            }
            let dt = last.elapsed().as_secs_f32() * 1000.;
            last = Instant::now();
            let busy = with(|s| {
                let mut busy = s.step(if moves { dt.min(40.) } else { 1e4 });
                let life = born.map_or(0., |t| anim::past(t, 460.));
                let t = if moves { anim::ease(life) } else { 1. };
                busy |= t < 1.;
                if busy || std::mem::take(&mut s.dirty) {
                    if std::mem::take(&mut s.repaint) {
                        BitBlt(before, 0, 0, COVER, H, after, 0, 0, SRCCOPY);
                        GdiFlush();
                        sky(&made[3], s.theme);
                    }
                    ui::fill(back, rect(0, 0, W, H), PANEL);
                    BitBlt(back, 0, 0, COVER, H, before, 0, 0, SRCCOPY);
                    melt(back, after, COVER, anim::ease(s.turn));
                    BitBlt(page, 0, 0, W, H, back, 0, 0, SRCCOPY);
                    // La portada sube y los ajustes entran desde la derecha.
                    SetViewportOrgEx(page, 0, (22. * (1. - t)).round() as i32, null_mut());
                    s.cover(page, &fonts);
                    SetViewportOrgEx(page, (26. * (1. - t)).round() as i32, 0, null_mut());
                    s.draw(page, &fonts);
                    SetViewportOrgEx(page, 0, 0, null_mut());
                    GdiFlush();
                    let c = design::mix(0x9a9aa6, 0xffffff, (s.heat[Hit::Close.spot()] * 100.) as u32);
                    let from = if t < 1. {
                        melt(back, page, W, t);
                        back
                    } else {
                        page
                    };
                    text(from, "\u{e8bb}", Hit::Close.area(), fonts.icon, c, DT_CENTER);
                    let dc = GetDC(hwnd);
                    BitBlt(dc, 0, 0, W, H, from, 0, 0, SRCCOPY);
                    ReleaseDC(hwnd, dc);
                    GdiFlush();
                }
                busy
            });
            if !shown {
                shown = true;
                born = Some(Instant::now());
                ShowWindow(hwnd, if cfg!(feature = "probe") { SW_SHOWNA } else { SW_SHOW });
                if cfg!(not(feature = "probe")) {
                    SetForegroundWindow(hwnd);
                    SetFocus(hwnd);
                }
                with(|s| s.dirty = true);
                continue;
            }
            if busy == Some(true) {
                pace.wait();
            } else {
                // En reposo no gasta nada: espera al siguiente aviso.
                WaitMessage();
                last = Instant::now();
            }
        }
        // Antes de destruirla: si no, Windows activaría otra aplicación.
        EnableWindow(owner, 1);
        DestroyWindow(hwnd);
        for ((dc, old), c) in dcs.into_iter().zip(made) {
            SelectObject(dc, old);
            DeleteDC(dc);
            c.free();
        }
        NOW.set(None);
        if quit {
            PostQuitMessage(0);
        } else {
            if let Some(c) = self.config.as_object_mut() {
                c.remove("hello");
            }
            self.save();
        }
        alive
    }
}
#[test]
fn every_spot_is_its_own() {
    assert_eq!(MARKS.len(), seek::ALL.len());
    let all: Vec<Hit> = Hit::all().collect();
    assert_eq!(all.len(), SPOTS);
    for (n, h) in all.iter().enumerate() {
        let r = h.area();
        assert_eq!(h.spot(), n);
        assert!(r.left >= 0 && r.right <= W && r.top >= 0 && r.bottom <= H);
        assert!(Hit::at((r.left + r.right) / 2, (r.top + r.bottom) / 2) == Some(*h));
    }
}
