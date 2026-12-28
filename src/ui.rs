use super::*;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT};
/// Fila de un menú ya preparada para dibujarse.
struct Line {
    text: String,
    key: String,
    on: bool,
    checked: bool,
    line: bool,
    sub: bool,
}
thread_local! {static MENU:RefCell<Vec<Line>>=RefCell::default();}
use windows_sys::Win32::Graphics::GdiPlus::*;
thread_local! {
 static HOT: Cell<Option<usize>>=const{Cell::new(None)};
 /// El usuario está moviendo un borde de la ventana.
 static SIZING: Cell<bool>=const{Cell::new(false)};
 static DOWN: Cell<Option<usize>>=const{Cell::new(None)};
}
fn hit(x: i32, y: i32) -> Option<usize> {
    SCENE.with_borrow(|s| {
        s.labels.iter().rposition(|(r, _, _, _, _, a)| {
            !matches!(a, NoneOp | Clock | Chart(_))
                && x >= r.left
                && x < r.right
                && y >= r.top
                && y < r.bottom
        })
    })
}
fn tip(a: &Action) -> Option<&'static str> {
    Some(match a {
        Back => "Atrás",
        Forward => "Adelante",
        Reload => "Recargar · F5",
        Home => "Inicio",
        New => "Nueva pestaña · Ctrl + T",
        AllTabs => "Todas las pestañas",
        Close(_) => "Cerrar pestaña · Ctrl + W",
        Settings => "Ajustes · Ctrl + ,",
        Downloads => "Descargas · Ctrl + J",
        Library(true) => "Favoritos · Ctrl + B",
        Library(false) => "Historial · Ctrl + H",
        Favorite => "Añadir o quitar favorito · Ctrl + D",
        Protect => "Mantener activa esta pestaña",
        Pin => "Mantener la ventana encima",
        Game => "Suspender pestañas inactivas",
        Boost => "Activar Gaming, hibernar pestañas y minimizar",
        Hibernate => "Descargar pestañas inactivas de la memoria",
        Suspend => "Pausar pestañas inactivas",
        Vault => "Guardar o abrir grupos de pestañas",
        Submit => "Buscar o navegar",
        DownCancel(_) => "Cancelar la descarga",
        DownFolder(_) => "Mostrar en la carpeta",
        Panel(1) => "Rendimiento",
        Float => "Sacar el vídeo a una ventana flotante",
        Dock => "Devolver el vídeo a su pestaña",
        _ => return None,
    })
}
/// El ratón lleva un momento quieto sobre un botón de la barra.
unsafe fn show_tip(hwnd: HWND) {
    let found = HOT.with(Cell::get).and_then(|i| {
        SCENE.with_borrow(|s| {
            let l = s.labels.get(i)?;
            let long = matches!(l.5, Select(_)) && l.1.chars().count() > 14;
            let text = match tip(&l.5) {
                Some(t) => tr(t),
                None if long && l.0.top < BAR => l.1.clone(),
                _ => return None,
            };
            // En los paneles, el nombre ya está escrito en la fila.
            (l.0.top < BAR || matches!(l.5, Boost | Hibernate | Suspend | Vault | DownCancel(_) | DownFolder(1..)) && !s.rows.contains_key(&i))
                .then_some((l.0, text))
        })
    });
    if let Some((r, text)) = found {
        let below = r.top < BAR;
        let mut p = POINT {
            x: (r.left + r.right) / 2,
            y: if below { r.bottom + 6 } else { r.top - 36 },
        };
        ClientToScreen(hwnd, &mut p);
        pop::tip(hwnd, p.x, p.y, &text);
    }
}
unsafe fn hover(hwnd: HWND, next: Option<usize>) {
    let prev = HOT.with(|v| v.replace(next));
    if prev == next {
        return;
    }
    SCENE.with_borrow(|s| {
        for i in [prev, next].into_iter().flatten() {
            if let Some(row) = s.labels.get(i) {
                InvalidateRect(hwnd, &row.0, 0);
            }
        }
        pop::hide(pop::TIP);
        let tip = next
            .and_then(|i| s.labels.get(i))
            .and_then(|l| tip(&l.5))
            .unwrap_or("Navegador");
        SetWindowTextW(hwnd, wide(&format!("RIFT   /   {}", tr(tip))).as_ptr());
    });
}
pub const BAR: i32 = 96;
/// Aspecto añadido a una etiqueta. Lo que no se indica se dibuja como siempre.
#[derive(Default)]
pub struct Look {
    /// Deja ver el fondo del inicio.
    pub glass: bool,
    /// Acceso del inicio, su posición y la letra que lo identifica si no hay icono.
    pub tile: bool,
    pub site: Option<usize>,
    pub letter: Option<String>,
    pub left: bool,
    pub icon: &'static str,
    pub pic: Option<Rc<design::Picture>>,
    /// Fila de una tarjeta: si es la primera y si es la última.
    pub joined: Option<(bool, bool)>,
    /// Muestra de color y si es la elegida.
    pub dot: Option<(u32, bool)>,
    /// Tema que representa y si está en uso.
    pub theme: Option<(usize, bool)>,
}
#[derive(Default)]
pub struct Scene {
    pub looks: std::collections::HashMap<usize, Look>,
    pub theme: usize,
    pub gaming: bool,
    /// Filas de ajustes por índice de etiqueta. `None` es un encabezado de sección.
    pub rows: std::collections::HashMap<usize, Option<settings::Side>>,
    pub progress: u8,
    /// Porcentaje de las descargas en curso.
    pub down: Option<i32>,
    pub body: i32,
    pub icons: Vec<Rc<design::Picture>>,
    pub gauges: Option<[perf::Gauge; 2]>,
    /// Iconos de los accesos añadidos, por dominio.
    pub extra: std::collections::HashMap<String, Rc<design::Picture>>,
    pub samples: Vec<(f64, usize)>,
    pub tabs: std::collections::HashMap<usize, (Option<Rc<design::Picture>>, bool, bool)>,
    pub width: i32,
    pub height: i32,
    pub color: u32,
    pub home: bool,
    pub image: *mut GpImage,
    /// Fondo ya escalado y su tamaño. Solo existe mientras se ve el inicio.
    ready: Cell<(HBITMAP, i32, i32)>,
    pub labels: Vec<(RECT, String, i32, u32, u32, Action)>,
    pub bg: u32,
}
thread_local! {pub static SCENE:RefCell<Scene>=RefCell::new(Scene::default());}
pub fn rgb(n: u32) -> u32 {
    (n >> 16) | (n & 0xff00) | ((n & 255) << 16)
}
pub unsafe fn font(size: i32) -> HFONT {
    CreateFontW(
        -size.abs(),
        0,
        0,
        0,
        if size < 0 { 850 } else { 450 },
        (size < -20) as u32,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(if lang::target() == "zh-CN" { "Microsoft YaHei UI" } else { "Segoe UI" }).as_ptr(),
    )
}
pub unsafe fn glyphs(size: i32) -> HFONT {
    let name = wide("Segoe MDL2 Assets");
    CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, name.as_ptr())
}
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub unsafe fn fill(dc: HDC, r: RECT, color: u32) {
    let brush = CreateSolidBrush(rgb(color));
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}
pub unsafe fn wallpaper(path: Option<&std::path::Path>) {
    SCENE.with_borrow_mut(|s| {
        if !s.image.is_null() {
            GdipDisposeImage(s.image);
            s.image = null_mut()
        }
        DeleteObject(s.ready.take().0);
        if let Some(p) = path {
            GdipLoadImageFromFile(wide(&p.to_string_lossy()).as_ptr(), &mut s.image);
        }
    });
}
unsafe fn navigation_icon(dc: HDC, r: &RECT, icon: &str, fg: u32, bg: u32) {
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let x = (r.left + r.right) as f32 / 2.;
    let y = (r.top + r.bottom) as f32 / 2.;
    if bg != 0 {
        let mut brush = null_mut();
        if GdipCreateSolidFill(0xff000000 | bg, &mut brush) == 0 {
            GdipFillEllipse(g, brush.cast(), x - 16., y - 16., 32., 32.);
            GdipDeleteBrush(brush.cast());
        }
    }
    let mut p = null_mut();
    if GdipCreatePen1(0xff000000 | fg, 1.9, UnitPixel, &mut p) == 0 {
        GdipSetPenLineCap197819(p, LineCapRound, LineCapRound, 0);
        let line = |a: f32, b: f32, c: f32, d: f32| {
            GdipDrawLine(g, p, x + a, y + b, x + c, y + d);
        };
        match icon {
            "←" | "→" => {
                let d = if icon == "←" { 1. } else { -1. };
                line(-7. * d, 0., 7. * d, 0.);
                line(-7. * d, 0., -0.5 * d, -6.5);
                line(-7. * d, 0., -0.5 * d, 6.5);
            }
            "↻" => {
                GdipDrawArc(g, p, x - 6.8, y - 6.8, 13.6, 13.6, 15., 308.);
                line(5.8, -7.7, 5.8, -3.6);
                line(5.8, -3.6, 1.7, -3.6);
            }
            _ => {
                line(-7., -1., 0., -7.);
                line(0., -7., 7., -1.);
                for d in [-1., 1.] {
                    line(6. * d, -1.7, 6. * d, 6.5);
                    line(6. * d, 6.5, 2. * d, 6.5);
                    line(2. * d, 6.5, 2. * d, 1.5);
                }
                line(-2., 1.5, 2., 1.5);
            }
        }
        GdipDeletePen(p);
    }
    GdipDeleteGraphics(g);
}
/// Zona centrada de una imagen que llena un hueco sin deformarse.
fn cover(iw: i32, ih: i32, w: i32, h: i32) -> (i32, i32) {
    let scale = (w as f64 / iw as f64).max(h as f64 / ih as f64);
    (
        ((w as f64 / scale) as i32).clamp(1, iw),
        ((h as f64 / scale) as i32).clamp(1, ih),
    )
}
#[test]
fn cover_keeps_ratio() {
    assert_eq!(cover(1600, 900, 800, 450), (1600, 900));
    assert_eq!(cover(1600, 900, 900, 900), (900, 900));
    assert_eq!(cover(1000, 1000, 500, 250), (1000, 500));
}
impl Scene {
    /// Memoria y procesador: dos datos, cada uno con su barra. El color avisa si suben.
    unsafe fn meter(
        &self,
        dc: HDC,
        r: RECT,
        g: &[perf::Gauge; 2],
        over: bool,
        fonts: &mut std::collections::HashMap<i32, HFONT>,
    ) {
        let base = design::mix(design::BARS[self.theme], 0xffffff, if over { 14 } else { 6 });
        design::round(dc, r, 12., base, None);
        let half = (r.right - r.left) / 2;
        for (n, (name, value, level, alert)) in g.iter().enumerate() {
            let mut a = rect(r.left + n as i32 * half + 11, r.top + 4, half - 22, 20);
            let color = [self.color, 0xffb52e, 0xff4a4a][*alert as usize];
            let flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
            let small = *fonts.entry(11).or_insert_with(|| font(11));
            let old = SelectObject(dc, small);
            SetTextColor(dc, rgb(0xa8a8b4));
            DrawTextW(dc, wide(name).as_ptr(), -1, &mut a, flags);
            let bold = *fonts.entry(-13).or_insert_with(|| font(-13));
            SelectObject(dc, bold);
            SetTextColor(dc, rgb(if *alert > 0 { color } else { 0xf5f5fa }));
            DrawTextW(dc, wide(value).as_ptr(), -1, &mut a, flags | DT_RIGHT);
            SelectObject(dc, old);
            let width = a.right - a.left;
            let bar = rect(a.left, r.bottom - 9, width, 3);
            design::round(dc, bar, 1.5, design::mix(base, 0xffffff, 16), None);
            let full = ((width as f64 * level) as i32).clamp(3, width);
            design::round(dc, rect(bar.left, bar.top, full, 3), 1.5, color, None);
        }
        fill(dc, rect(r.left + half, r.top + 10, 1, 16), design::mix(base, 0xffffff, 12));
    }
    pub fn add(
        &mut self,
        r: RECT,
        label: impl Into<String>,
        size: i32,
        fg: u32,
        bg: u32,
        action: Action,
    ) {
        let label = label.into();
        // El título de una página se respeta aunque coincida con un texto de RIFT.
        let own = !matches!(action, Select(_)) || label == "Nueva pestaña";
        let label = if own { tr(&label) } else { label };
        self.labels.push((r, label, size, fg, bg, action))
    }
    /// Ajusta el aspecto de la última etiqueta añadida.
    pub fn look(&mut self, f: impl FnOnce(&mut Look)) {
        f(self.looks.entry(self.labels.len() - 1).or_default())
    }
    /// Escalar la imagen es lo más caro del inicio: se hace una vez por tamaño.
    unsafe fn backdrop(&self, dc: HDC, w: i32, h: i32) {
        let (mut bmp, mut bw, mut bh) = self.ready.get();
        let sizing = SIZING.with(Cell::get) && !bmp.is_null();
        let mem = CreateCompatibleDC(dc);
        // Al abrir un panel basta con recortar el fondo que ya está listo.
        let crop = bh == h && w < bw && !bmp.is_null();
        if (bw, bh) != (w, h) && !sizing && !crop {
            DeleteObject(bmp);
            let screen = GetDC(null_mut());
            bmp = CreateCompatibleBitmap(screen, w, h);
            ReleaseDC(null_mut(), screen);
            (bw, bh) = (w, h);
            self.ready.set((bmp, w, h));
            let old = SelectObject(mem, bmp);
            let (mut a, mut b, mut g) = (0, 0, null_mut());
            GdipGetImageWidth(self.image, &mut a);
            GdipGetImageHeight(self.image, &mut b);
            if a > 0 && b > 0 && GdipCreateFromHDC(mem, &mut g) == 0 {
                let (x, y) = cover(a as i32, b as i32, w, h);
                GdipDrawImageRectRectI(
                    g,
                    self.image,
                    0,
                    0,
                    w,
                    h,
                    (a as i32 - x) / 2,
                    (b as i32 - y) / 2,
                    x,
                    y,
                    UnitPixel,
                    null_mut(),
                    0,
                    null_mut(),
                );
                design::shade(g, w, h);
                GdipDeleteGraphics(g);
            }
            SelectObject(mem, old);
        }
        let old = SelectObject(mem, bmp);
        if bh == h && w <= bw {
            BitBlt(dc, 0, BAR, w, h, mem, (bw - w) / 2, 0, SRCCOPY);
        } else {
            // Vista rápida mientras se arrastra el borde. Al soltarlo se rehace con calidad.
            let (x, y) = cover(bw, bh, w, h);
            SetStretchBltMode(dc, COLORONCOLOR);
            StretchBlt(
                dc,
                0,
                BAR,
                w,
                h,
                mem,
                (bw - x) / 2,
                (bh - y) / 2,
                x,
                y,
                SRCCOPY,
            );
        }
        SelectObject(mem, old);
        DeleteDC(mem);
    }
    /// Dibuja solo lo que toca `clip`: pasar el ratón por un botón no repinta el fondo.
    unsafe fn paint(&self, dc: HDC, clip: &RECT) {
        let bar_only = clip.bottom <= BAR;
        let side_only = clip.left >= self.body;
        let w = self.width;
        let h = self.height;
        fill(dc, rect(0, 0, w, h), self.bg);
        fill(dc, rect(0, 0, w, BAR), design::BARS[self.theme]);
        fill(
            dc,
            rect(0, 44, w, 52),
            [0x19191c, 0x211933, 0x122839, 0x070707][self.theme],
        );
        let w = self.body;
        if self.home && !bar_only && self.theme == 3 && self.image.is_null() {
            design::curves(dc, w, h)
        }
        if !side_only && !bar_only && self.home && !self.image.is_null() && h > BAR {
            self.backdrop(dc, w, h - BAR);
        }
        if self.progress > 0 && !self.home {
            let done = self.width * self.progress as i32 / 100;
            fill(dc, rect(0, BAR - 3, done, 3), self.color);
        }
        SetBkMode(dc, TRANSPARENT as _);
        let mut fonts = std::collections::HashMap::new();
        let icon_font = glyphs(17);
        let plain = Look::default();
        for (i, (r, label, size, fg, base, action)) in self.labels.iter().enumerate() {
            if r.left >= clip.right
                || r.right <= clip.left
                || r.top >= clip.bottom
                || r.bottom <= clip.top
            {
                continue;
            }
            let look = self.looks.get(&i).unwrap_or(&plain);
            let over = HOT.with(Cell::get) == Some(i)
                && !matches!(action, Focus | Search)
                && !matches!(action, NoneOp);
            let bg = &if over {
                if DOWN.with(Cell::get) == Some(i) {
                    0x585860
                } else if matches!(action, Close(_) | Quit) {
                    0xc02a36
                } else {
                    0x404048
                }
            } else {
                *base
            };
            if r.top == 52 && matches!(label.as_str(), "←" | "→" | "↻" | "⌂") {
                navigation_icon(dc, r, label, if over { 0xffffff } else { *fg }, *bg);
                continue;
            }
            if matches!(action, Home) && r.top == 10 {
                design::logo(dc, *r, true);
                continue;
            }
            if *size == -86 {
                design::logo(dc, *r, false);
                continue;
            }
            let selected =
                matches!(action,Select(n) if r.top==4 &&self.tabs.get(n).is_some_and(|t|t.2));
            if let Some((c, on)) = look.dot {
                let (x, y) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                if on || over {
                    let ring = if on { 0xf5f5fa } else { 0x6a6a74 };
                    design::round(dc, rect(x - 14, y - 14, 28, 28), 14., ring, None);
                    design::round(dc, rect(x - 12, y - 12, 24, 24), 12., design::BARS[self.theme], None);
                }
                design::round(dc, rect(x - 9, y - 9, 18, 18), 9., c, None);
                continue;
            }
            if let Some((n, on)) = look.theme {
                let accent = design::ACCENTS[n];
                let top = design::mix(design::BARS[n], accent, if over { 48 } else { 34 });
                let low = design::mix(design::BARS[n], accent, 5);
                let solid = |c| 0xff000000 | c;
                let edge = on.then_some(self.color);
                design::shape(dc, *r, 14., solid(top), Some(solid(low)), edge);
                design::round(dc, rect(r.left + 12, r.bottom - 14, 22, 4), 2., accent, None);
                if on {
                    let old = SelectObject(dc, icon_font);
                    SetTextColor(dc, rgb(0xffffff));
                    let mut b = rect(r.right - 32, r.top + 6, 24, 24);
                    DrawTextW(dc, wide("\u{e73e}").as_ptr(), -1, &mut b, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    SelectObject(dc, old);
                }
            }
            if let (Panel(1), Some(g), true) = (action, &self.gauges, r.top == 4 && r.right - r.left > 100) {
                self.meter(dc, *r, g, over, &mut fonts);
                continue;
            }
            let shortcut = look.tile;
            if look.theme.is_some() {
            } else if let Some((begins, ends)) = look.joined {
                // Solo se redondean las esquinas exteriores de la tarjeta.
                let saved = SaveDC(dc);
                IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
                let mut whole = *r;
                whole.top -= if begins { 0 } else { 20 };
                whole.bottom += if ends { 0 } else { 20 };
                design::round(dc, whole, 14., *bg, None);
                RestoreDC(dc, saved);
                if !ends {
                    let line = design::mix(*bg, 0xffffff, 7);
                    fill(dc, rect(r.left + 38, r.bottom - 1, r.right - r.left - 50, 1), line);
                }
            } else if look.glass && !self.image.is_null() {
                let tint = if over { 0xd23a3a44 } else { 0xb0131318 };
                design::shape(dc, *r, if shortcut { 20. } else { 19. }, tint, None, None);
            } else if *bg != 0 {
                let field = matches!(action, Focus | Search);
                let edge = field;
                let stroke = 0x98989e;
                // Los paneles laterales llegan hasta el borde de la ventana.
                if r.bottom - r.top > 300 && r.right - r.left > 200 {
                    fill(dc, *r, *bg);
                } else {
                    design::round(
                        dc,
                        *r,
                        if field {
                            19.
                        } else if shortcut {
                            18.
                        } else {
                            12.
                        },
                        *bg,
                        edge.then_some(stroke),
                    );
                }
            }
            if selected {
                // Marca del acento bajo la pestaña abierta, en lugar de un contorno.
                let w = if r.right - r.left < 50 { 14 } else { 26 };
                let x = (r.left + r.right - w) / 2;
                design::round(dc, rect(x, r.bottom - 4, w, 3), 1.5, self.color, None);
            } else if let Select(n) = action {
                let quiet = self.tabs.get(&(n + 1)).is_some_and(|t| !t.2);
                if r.top == 4 && r.right - r.left > 50 && quiet && !over {
                    fill(dc, rect(r.right - 1, 15, 1, 14), 0x3a3a42);
                }
            }
            if let (Downloads, Some(n), true) = (action, self.down, r.top < BAR) {
                let (x, y) = (r.left + 6, r.bottom - 5);
                let all = r.right - r.left - 12;
                design::round(dc, rect(x, y, all, 3), 1.5, 0x4a4a52, None);
                design::round(dc, rect(x, y, (all * n / 100).max(3), 3), 1.5, self.color, None);
            }
            if let Chart(ram) = action {
                let mut area = *r;
                area.top += 32;
                design::graph(dc, area, &self.samples, *ram, self.color);
                continue;
            }
            let f = if label.starts_with(|c: char| c as u32 >= 0xe000 && c as u32 <= 0xf8ff) {
                icon_font
            } else {
                *fonts.entry(*size).or_insert_with(|| font(*size))
            };
            let old = SelectObject(dc, f);
            SetTextColor(dc, rgb(*fg));
            let mut area = *r;
            area.left += 3;
            area.right -= 3;
            let mut align = DT_CENTER;
            if matches!(action, Clock) {
                align = DT_LEFT;
            }
            if matches!(action, Focus) {
                area.right = area.left + 42;
            }
            if shortcut {
                let size = if over { 36 } else { 32 };
                let x = (r.left + r.right - size) / 2;
                let y = r.top + (r.bottom - r.top - 55) / 2 + (32 - size) / 2;
                if let Some(pic) = &look.pic {
                    pic.draw(dc, x, y, size);
                } else {
                    let mut b = rect(x, y, size, size);
                    let tint = design::mix(0x26262e, self.color, if look.letter.is_some() { 45 } else { 0 });
                    design::round(dc, b, size as f32 / 2., tint, None);
                    let sign = look.letter.as_deref().unwrap_or("\u{e710}");
                    let big = *fonts.entry(-16).or_insert_with(|| font(-16));
                    SelectObject(dc, if look.letter.is_some() { big } else { icon_font });
                    DrawTextW(dc, wide(sign).as_ptr(), -1, &mut b, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    SelectObject(dc, f);
                }
                area.top += 40;
            }
            if let Select(n) = action {
                if r.top == 4 && r.right - r.left < 50 {
                    if let Some(pic) = self.tabs.get(n).and_then(|t| t.0.as_ref()) {
                        pic.draw(dc, r.left + 9, r.top + 9, 18);
                        SelectObject(dc, old);
                        continue;
                    }
                } else if r.top == 4 {
                    align = DT_LEFT;
                    area.left += 10;
                    area.right -= 28;
                    if let Some((pic, audio, _)) = self.tabs.get(n) {
                        if let Some(pic) = pic {
                            pic.draw(dc, area.left, r.top + 10, 16);
                            area.left += 22;
                        }
                        if *audio {
                            let mut b = rect(area.right - 19, r.top, 19, 36);
                            DrawTextW(
                                dc,
                                wide("♫").as_ptr(),
                                -1,
                                &mut b,
                                DT_SINGLELINE | DT_CENTER | DT_VCENTER,
                            );
                            area.right -= 20;
                        }
                    }
                }
            }
            if look.left {
                align = DT_LEFT;
                area.left += 5;
            }
            if look.theme.is_some() {
                align = DT_LEFT;
                area.left += 9;
                area.bottom -= 12;
            }
            if let Some(pic) = look.pic.as_ref().filter(|_| !shortcut) {
                pic.draw(dc, r.left + 11, (r.top + r.bottom) / 2 - 8, 16);
                area.left += 26;
            } else if !look.icon.is_empty() {
                SelectObject(dc, icon_font);
                let mut b = rect(r.left + 8, r.top, 24, r.bottom - r.top);
                if look.joined.is_some() {
                    SetTextColor(dc, rgb(if over { 0xf5f5fa } else { 0xa6a6b2 }));
                } else {
                    b.left += 5;
                    b.right += 5;
                    SetTextColor(dc, rgb(self.color));
                }
                DrawTextW(dc, wide(look.icon).as_ptr(), -1, &mut b, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(dc, f);
                SetTextColor(dc, rgb(*fg));
                area.left += 26;
            }
            if let Some(side) = self.rows.get(&i) {
                align = DT_LEFT;
                area.left += if side.is_some() { 9 } else { 5 };
                match side {
                    Some(settings::Side::Switch(on)) => {
                        design::switch(dc, r.right - 47, (r.top + r.bottom) / 2 - 9, *on, self.color);
                        area.right -= 50;
                    }
                    Some(settings::Side::Value(v)) => {
                        let v = &tr(v);
                        let mut b = *r;
                        b.right -= 12;
                        SetTextColor(dc, rgb(0xbcbcc8));
                        DrawTextW(
                            dc,
                            wide(v).as_ptr(),
                            -1,
                            &mut b,
                            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );
                        SetTextColor(dc, rgb(*fg));
                        area.right -= 14 + v.chars().map(|c| if c as u32 > 0x2e80 { 15 } else { 8 }).sum::<i32>();
                    }
                    None => {}
                }
            }
            if matches!(action, Game) && r.top == 6 {
                design::switch(dc, r.right - 42, r.top + 7, self.gaming, self.color);
                area.right -= 39;
            }
            DrawTextW(
                dc,
                wide(label).as_ptr(),
                -1,
                &mut area,
                align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            SelectObject(dc, old);
        }
        DeleteObject(icon_font);
        for f in fonts.values() {
            DeleteObject(*f);
        }
    }
}
pub unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_NCCALCSIZE => 0,
        // Sin esto, Windows pinta su marco gris clásico al activar la ventana o cambiar su orden.
        WM_NCPAINT => 0,
        WM_NCACTIVATE => 1,

 WM_NCHITTEST=>{if let Some(e)=design::edge(hwnd,lp,5){return e}
 let mut p=POINT{x:lp as i16 as i32,y:(lp>>16)as i16 as i32};ScreenToClient(hwnd,&mut p);
 if p.y<44&&hit(p.x,p.y).is_none(){HTCAPTION as _}else{HTCLIENT as _}},
 WM_COMMAND if (wp>>16)==0x300&&lp!=0=>{queue(Typed(lp as usize));0},
 WM_COMMAND if (wp>>16)==0x200&&lp!=0=>{queue(Unlist);0},
 WM_MEASUREITEM => {
            let m = &mut *(lp as *mut MEASUREITEMSTRUCT);
            MENU.with_borrow(|a| {
                let Some(l) = a.get(m.itemData) else { return };
                m.itemHeight = if l.line { 9 } else { 32 };
                let dc = GetDC(null_mut());
                let f = font(14);
                let old = SelectObject(dc, f);
                let mut w = 0;
                for s in [&l.text, &l.key] {
                    let s: Vec<u16> = s.encode_utf16().collect();
                    let mut size = SIZE { cx: 0, cy: 0 };
                    GetTextExtentPoint32W(dc, s.as_ptr(), s.len() as i32, &mut size);
                    w += size.cx;
                }
                SelectObject(dc, old);
                DeleteObject(f);
                ReleaseDC(null_mut(), dc);
                m.itemWidth = (w + if l.key.is_empty() { 60 } else { 96 }).clamp(230, 620) as u32;
            });
            1
        }
        WM_DRAWITEM => {
            let d = &*(lp as *const DRAWITEMSTRUCT);
            let (dc, r) = (d.hDC, d.rcItem);
            fill(dc, r, 0x1b1b20);
            MENU.with_borrow(|a| {
                let Some(l) = a.get(d.itemData) else { return };
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                if l.line {
                    fill(dc, rect(r.left + 12, r.top + 4, w - 24, 1), 0x34343c);
                    return;
                }
                if d.itemState & 1 != 0 && l.on {
                    design::round(dc, rect(r.left + 4, r.top + 1, w - 8, h - 2), 9., 0x34343e, None);
                }
                let f = font(14);
                let old = SelectObject(dc, f);
                SetBkMode(dc, TRANSPARENT as _);
                let flags = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
                let mut b = rect(r.left + 16, r.top, w - 32, h);
                SetTextColor(dc, rgb(0x8a8a96));
                let right = if l.sub { "\u{203a}" } else if l.checked { "✓" } else { &l.key };
                DrawTextW(dc, wide(right).as_ptr(), -1, &mut b, flags | DT_RIGHT);
                SetTextColor(dc, rgb(if l.on { 0xf5f5fa } else { 0x7a7a84 }));
                DrawTextW(dc, wide(&l.text).as_ptr(), -1, &mut b, flags);
                SelectObject(dc, old);
                DeleteObject(f);
            });
            // Windows añadiría encima su propia flecha en los submenús.
            ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom);
            1
        }
        // Mientras un menú espera, Windows entrega aquí su ventana.
        WM_ENTERIDLE if wp == 2 && lp != 0 => {
            design::corners(lp as HWND);
            0
        }
 WM_ACTIVATE if wp & 0xffff == 0 => {
            // Al pasar a otra aplicación no queda nada de RIFT por delante.
            for kind in [pop::LIST, pop::TOAST, pop::TIP] {
                pop::hide(kind);
            }
            queue(Unlist);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
 WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            SCENE.with_borrow(|s| {
                let r = &ps.rcPaint;
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                if w <= 0 || h <= 0 || s.width <= 0 {
                    return;
                }
                let buf = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, w, h);
                let old = SelectObject(buf, bmp);
                SetViewportOrgEx(buf, -r.left, -r.top, null_mut());
                s.paint(buf, r);
                SetViewportOrgEx(buf, 0, 0, null_mut());
                BitBlt(dc, r.left, r.top, w, h, buf, 0, 0, SRCCOPY);
                SelectObject(buf, old);
                DeleteObject(bmp);
                DeleteDC(buf);
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, rgb(0xfafafa));
            SetBkColor(wp as HDC, rgb(0x101012));SetDCBrushColor(wp as HDC,rgb(0x101012));GetStockObject(DC_BRUSH) as isize
        }
        WM_GETMINMAXINFO => {
            design::max_area(hwnd,lp);let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 700, y: 530 };
            0
        }
        WM_SIZE => {
            if !(SIZING.with(Cell::get) && live_layout()) {
                queue(Action::Layout);
            }
            0
        }
        WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
            for kind in [pop::LIST, pop::TOAST, pop::TIP] {
                pop::hide(kind);
            }
            queue(Unlist);
            SIZING.with(|v| v.set(msg == WM_ENTERSIZEMOVE));
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_MOUSEWHEEL => {
            queue(Scroll(if (wp >> 16) as i16 > 0 { -3 } else { 3 }));
            0
        }
        WM_RBUTTONUP => {
            if let Some(i) = hit(lp as i16 as i32, (lp >> 16) as i16 as i32) {
                SCENE.with_borrow(|s| {
                    if let Some(n) = s.looks.get(&i).and_then(|l| l.site) {
                        queue(SiteMenu(n));
                    }
                    if matches!(s.labels[i].5, New) {
                        queue(NewMenu);
                    }
                    if let Select(n) | Close(n) = &s.labels[i].5 {
                        if s.labels[i].0.top < 44 {
                            queue(TabMenu(*n));
                        }
                    }
                });
            }
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let index = hit(lp as i16 as i32, (lp >> 16) as i16 as i32);
            hover(hwnd, index);
            if index.is_some() {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                let mut track = TRACKMOUSEEVENT {cbSize:size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE|TME_HOVER,hwndTrack:hwnd,dwHoverTime:450};
TrackMouseEvent(&mut track);
            }
            if msg != WM_MOUSEMOVE {
                pop::hide(pop::TIP);
            }
            if msg == WM_LBUTTONDOWN && index.is_some() {
                DOWN.with(|v| v.set(index));
                SetCapture(hwnd);
            }
            if msg == WM_LBUTTONUP {
                let down = DOWN.with(|v| v.take());
                ReleaseCapture();
                if down == index {
                    if let Some(i) = index {
                        SCENE.with_borrow(|s| queue(s.labels[i].5.clone()));
                    }
                }
                queue(Unlist);
            }
            if msg != WM_MOUSEMOVE {
                if let Some(i) = index {
                    SCENE.with_borrow(|s| {
                        InvalidateRect(hwnd, &s.labels[i].0, 0);
                    });
                }
            }
            0
        }
        0x02A1 /* WM_MOUSEHOVER */ => {show_tip(hwnd);0}
        0x02A3 /* WM_MOUSELEAVE */ => {hover(hwnd,None);0}
        WM_CAPTURECHANGED => {
            DOWN.with(|v| v.set(None));
            0
        }
        WM_COPYDATA => system::receive(lp) as isize,
        WM_CLOSE => {
            queue(Action::Quit);
            0
        }
        WM_TIMER if wp == 77 => {
            queue(Action::Tick);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn build(items: &[engine::Entry], ids: &mut Vec<i32>) -> HMENU {
    let m = CreatePopupMenu();
    for e in items {
        let sub = !e.children.is_empty();
        let n = MENU.with_borrow_mut(|v| {
            v.push(Line {
                text: e.label.clone(),
                key: e.key.clone(),
                on: e.on,
                checked: e.checked,
                line: e.line,
                sub,
            });
            v.len() - 1
        });
        ids.push(e.command);
        let state = if e.on { 0 } else { MF_GRAYED };
        if sub {
            let child = build(&e.children, ids);
            AppendMenuW(m, MF_OWNERDRAW | MF_POPUP | state, child as usize, n as *const u16);
        } else {
            AppendMenuW(m, MF_OWNERDRAW | state, n + 1, n as *const u16);
        }
    }
    m
}
/// Muestra un menú junto al ratón y devuelve la orden elegida.
pub unsafe fn web_menu(hwnd: HWND, items: &[engine::Entry]) -> Option<i32> {
    pop::hide(pop::TIP);
    MENU.with_borrow_mut(Vec::clear);
    let mut ids = vec![];
    let m = build(items, &mut ids);
    let back = CreateSolidBrush(rgb(0x1b1b20));
    let info = MENUINFO {
        cbSize: size_of::<MENUINFO>() as u32,
        fMask: MIM_BACKGROUND | MIM_APPLYTOSUBMENUS | MIM_STYLE,
        dwStyle: MNS_NOCHECK,
        hbrBack: back,
        ..Default::default()
    };
    SetMenuInfo(m, &info);
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
    let n = TrackPopupMenu(m, flags, p.x, p.y, 0, hwnd, null_mut());
    DestroyMenu(m);
    DeleteObject(back);
    (n > 0).then(|| ids[n as usize - 1])
}
pub unsafe fn menu(hwnd: HWND, items: Vec<(String, Action)>) {
    let rows: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(n, (s, a))| engine::Entry {
            label: tr(s),
            on: !matches!(a, NoneOp),
            command: n as i32,
            ..Default::default()
        })
        .collect();
    if let Some(n) = web_menu(hwnd, &rows) {
        queue(items[n as usize].1.clone())
    }
}
