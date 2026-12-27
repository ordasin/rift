use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
thread_local! {
 static HOT: Cell<Option<usize>>=const{Cell::new(None)};
 static DOWN: Cell<Option<usize>>=const{Cell::new(None)};
}
fn hit(x: i32, y: i32) -> Option<usize> {
    SCENE.with_borrow(|s| {
        s.labels.iter().rposition(|(r, _, _, _, _, a)| {
            !matches!(a, NoneOp) && x >= r.left && x < r.right && y >= r.top && y < r.bottom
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
            Some(Submit) => "Buscar o navegar",
            _ => "Navegador",
        };
        SetWindowTextW(hwnd, wide(&format!("RIFT   /   {tip}")).as_ptr());
    });
}
pub const BAR: i32 = 96;
pub struct Scene {
    pub width: i32,
    pub height: i32,
    pub color: u32,
    pub home: bool,
    pub image: *mut GpImage,
    pub labels: Vec<(RECT, String, i32, u32, u32, Action)>,
    pub bg: u32,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            color: 0,
            home: true,
            image: null_mut(),
            labels: vec![],
            bg: 0,
        }
    }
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
    unsafe fn paint(&self, dc: HDC, bar_only: bool) {
        let w = self.width;
        let h = self.height;
        fill(dc, rect(0, 0, w, h), self.bg);
        fill(dc, rect(0, 0, w, BAR), 0x111115);
        fill(dc, rect(0, 44, w, 52), 0x202026);
        if !bar_only && self.home && !self.image.is_null() && h > BAR {
            let (mut a, mut b, mut g) = (0, 0, null_mut());
            GdipGetImageWidth(self.image, &mut a);
            GdipGetImageHeight(self.image, &mut b);
            if a > 0 && b > 0 && GdipCreateFromHDC(dc, &mut g) == 0 {
                let scale = (w as f64 / a as f64).max((h - BAR) as f64 / b as f64);
                let x = (w as f64 / scale) as i32;
                let y = ((h - BAR) as f64 / scale) as i32;
                GdipDrawImageRectRectI(
                    g,
                    self.image,
                    0,
                    BAR,
                    w,
                    h - BAR,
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
            let over = HOT.with(Cell::get) == Some(i)
                && !matches!(action, Focus | Search)
                && !matches!(action, NoneOp);
            let bg = &if over {
                if DOWN.with(Cell::get) == Some(i) {
                    0x585860
                } else if matches!(action, Close(_)) {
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
            if *bg != 0 {
                let brush = CreateSolidBrush(rgb(*bg));
                let old = SelectObject(dc, brush);
                let pen = SelectObject(dc, GetStockObject(NULL_PEN));
                let curve = if matches!(action, Focus | Search) {
                    38
                } else {
                    14
                };
                RoundRect(dc, r.left, r.top, r.right, r.bottom, curve, curve);
                SelectObject(dc, pen);
                SelectObject(dc, old);
                DeleteObject(brush);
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
            DrawTextW(
                dc,
                wide(label).as_ptr(),
                -1,
                &mut area,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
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
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            SCENE.with_borrow(|s| {
                let h = if s.home && ps.rcPaint.bottom > BAR {
                    s.height
                } else {
                    BAR
                };
                if s.width <= 0 || h <= 0 {
                    return;
                }
                let buf = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, s.width, h);
                let old = SelectObject(buf, bmp);
                s.paint(buf, h == BAR);
                BitBlt(dc, 0, 0, s.width, h, buf, 0, 0, SRCCOPY);
                SelectObject(buf, old);
                DeleteObject(bmp);
                DeleteDC(buf);
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, rgb(0xfafafa));
            SetBkColor(wp as HDC, 0);
            GetStockObject(BLACK_BRUSH) as isize
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 630, y: 490 };
            0
        }
        WM_SIZE => {
            queue(Action::Layout);
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let index = hit(lp as i16 as i32, (lp >> 16) as i16 as i32);
            hover(hwnd, index);
            if index.is_some() {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                SetTimer(hwnd, 78, 100, None);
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
        WM_TIMER if wp == 78 => {
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            if WindowFromPoint(p) != hwnd || HOT.with(Cell::get).is_none() {
                KillTimer(hwnd, 78);
                hover(hwnd, None)
            }
            0
        }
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
    let m = CreatePopupMenu();
    for (i, (s, _)) in items.iter().enumerate() {
        AppendMenuW(
            m,
            if matches!(items[i].1, NoneOp) {
                MF_GRAYED
            } else {
                MF_STRING
            },
            i + 1,
            wide(&s.replace('&', "&&")).as_ptr(),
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
