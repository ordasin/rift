use super::*;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT};
thread_local! {static MENU:RefCell<Vec<String>>=RefCell::default();}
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
        let tip = match next.and_then(|i| s.labels.get(i)).map(|r| &r.5) {
            Some(Back) => "Atrás",
            Some(Forward) => "Adelante",
            Some(Reload) => "Recargar · F5",
            Some(Home) => "Inicio",
            Some(New) => "Nueva pestaña · Ctrl + T",
            Some(AllTabs) => "Todas las pestañas",
            Some(Close(_)) => "Cerrar pestaña · Ctrl + W",
            Some(Settings) => "Ajustes",
            Some(Downloads) => "Descargas · Ctrl + J",
            Some(Library(true)) => "Favoritos · Ctrl + B",
            Some(Library(false)) => "Historial · Ctrl + H",
            Some(Favorite) => "Añadir o quitar favorito · Ctrl + D",
            Some(Protect) => "Mantener activa esta pestaña",
            Some(Pin) => "Mantener la ventana encima",
            Some(Game) => "Suspender pestañas inactivas",
            Some(Boost) => "Activar Gaming, hibernar pestañas y minimizar",
            Some(Hibernate) => "Descargar pestañas inactivas de la memoria",
            Some(Suspend) => "Pausar pestañas inactivas",
            Some(Vault) => "Guardar o abrir grupos de pestañas",
            Some(Submit) => "Buscar o navegar",
            _ => "Navegador",
        };
        SetWindowTextW(hwnd, wide(&format!("RIFT   /   {tip}")).as_ptr());
    });
}
pub const BAR: i32 = 96;
#[derive(Default)]
pub struct Scene {
    pub theme: usize,
    pub gaming: bool,
    /// Filas de ajustes por índice de etiqueta. `None` es un encabezado de sección.
    pub rows: std::collections::HashMap<usize, Option<settings::Side>>,
    pub progress: u8,
    pub body: i32,
    pub icons: Vec<design::Picture>,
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
        wide("Segoe UI").as_ptr(),
    )
}
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
unsafe fn fill(dc: HDC, r: RECT, color: u32) {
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
    pub fn add(
        &mut self,
        r: RECT,
        label: impl Into<String>,
        size: i32,
        fg: u32,
        bg: u32,
        action: Action,
    ) {
        self.labels.push((r, label.into(), size, fg, bg, action))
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
        let icon_font = CreateFontW(
            -17,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe MDL2 Assets").as_ptr(),
        );
        for (i, (r, label, size, fg, base, action)) in self.labels.iter().enumerate() {
            if r.left >= clip.right
                || r.right <= clip.left
                || r.top >= clip.bottom
                || r.bottom <= clip.top
            {
                continue;
            }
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
            let shortcut = matches!(action, Go(_)) && r.bottom - r.top >= 60;
            if *bg != 0 {
                let field = matches!(action, Focus | Search);
                let edge = selected || field;
                let stroke = if selected {
                    self.color
                } else {
                    0x98989e
                };
                // Los paneles laterales llegan hasta el borde de la ventana.
                if r.bottom - r.top > 300 {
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
            if let Chart(ram) = action {
                design::graph(dc, *r, &self.samples, *ram, self.color);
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
                if let Some(n) = design::SITES.iter().position(|(name, _)| name == label) {
                    if let Some(icon) = self.icons.get(n) {
                        icon.draw(
                            dc,
                            (r.left + r.right) / 2 - 16,
                            r.top + (r.bottom - r.top - 55) / 2,
                            32,
                        );
                    }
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
            if let Some(side) = self.rows.get(&i) {
                align = DT_LEFT;
                area.left += if side.is_some() { 9 } else { 0 };
                match side {
                    Some(settings::Side::Switch(on)) => {
                        design::switch(dc, r.right - 46, r.top + 7, *on, self.color);
                        area.right -= 50;
                    }
                    Some(settings::Side::Value(v)) => {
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
                        area.right -= 14 + 8 * v.chars().count() as i32;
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
        WM_NCCALCSIZE=>0,
 WM_NCHITTEST=>{if let Some(e)=design::edge(hwnd,lp,5){return e}
 let mut p=POINT{x:lp as i16 as i32,y:(lp>>16)as i16 as i32};ScreenToClient(hwnd,&mut p);
 if p.y<44&&hit(p.x,p.y).is_none(){HTCAPTION as _}else{HTCLIENT as _}},
 WM_COMMAND if (wp>>16)==0x300&&lp!=0=>{queue(Typed(lp as usize));0},
 WM_MEASUREITEM=>{let m=&mut*(lp as *mut MEASUREITEMSTRUCT);m.itemHeight=29;m.itemWidth=MENU.with_borrow(|a|a.iter().map(|s|s.chars().count()as u32*8+32).max().unwrap_or(230).clamp(240,600));1},
 WM_DRAWITEM=>{let d=&*(lp as *const DRAWITEMSTRUCT);let dc=d.hDC;let mut r=d.rcItem;fill(dc,r,if d.itemState&1!=0{0x383842}else{0x18181e});let f=font(14);let old=SelectObject(dc,f);r.left+=12;r.right-=12;SetTextColor(dc,if d.itemState&6!=0{0xaaaab0}else{0xffffff});SetBkMode(dc,TRANSPARENT as _);
 MENU.with_borrow(|a|{if let Some(name)=a.get(d.itemData){DrawTextW(dc,wide(name).as_ptr(),-1,&mut r,DT_VCENTER|DT_SINGLELINE|DT_LEFT|DT_END_ELLIPSIS|DT_NOPREFIX);}});
 SelectObject(dc,old);DeleteObject(f);1},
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
                let mut track = TRACKMOUSEEVENT {cbSize:size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE,hwndTrack:hwnd,dwHoverTime:0};
TrackMouseEvent(&mut track);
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
        0x02A3 /* WM_MOUSELEAVE */ => {hover(hwnd,None);0}
        WM_CAPTURECHANGED => {
            DOWN.with(|v| v.set(None));
            0
        }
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
pub unsafe fn menu(hwnd: HWND, items: Vec<(String, Action)>) {
    MENU.with_borrow_mut(|v| *v = items.iter().map(|(s, _)| s.clone()).collect());
    let m = CreatePopupMenu();
    for (i, (_, _)) in items.iter().enumerate() {
        AppendMenuW(
            m,
            if matches!(items[i].1, NoneOp) {
                MF_GRAYED | MF_OWNERDRAW
            } else {
                MF_OWNERDRAW
            },
            i + 1,
            i as *const u16,
        );
    }
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    let choice = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        p.x,
        p.y,
        0,
        hwnd,
        null_mut(),
    );
    DestroyMenu(m);
    if choice > 0 {
        queue(items[choice as usize - 1].1.clone())
    }
}
