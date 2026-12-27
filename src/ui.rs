use super::*;
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT};
thread_local! {static MENU:RefCell<Vec<String>>=RefCell::default();}
use windows_sys::Win32::Graphics::GdiPlus::*;
thread_local! {
 static HOT: Cell<Option<usize>>=const{Cell::new(None)};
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
    pub body: i32,
    pub icons: Vec<design::Picture>,
    pub samples: Vec<(f64, usize)>,
    pub tabs: std::collections::HashMap<usize, (Option<Rc<design::Picture>>, bool, bool)>,
    pub width: i32,
    pub height: i32,
    pub color: u32,
    pub home: bool,
    pub image: *mut GpImage,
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
    unsafe fn paint(&self, dc: HDC, bar_only: bool, side_only: bool) {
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
                let brush = CreateSolidBrush(rgb(*bg));
                let old = SelectObject(dc, brush);
                let edge = selected || shortcut || matches!(action, Search | Focus | Panel(2));
                let stroke = CreatePen(
                    PS_SOLID,
                    1,
                    rgb(if selected {
                        self.color
                    } else if matches!(action, Focus | Search) {
                        0x98989e
                    } else {
                        0x47474e
                    }),
                );
                let pen = SelectObject(
                    dc,
                    if edge {
                        stroke
                    } else {
                        GetStockObject(NULL_PEN)
                    },
                );
                let curve = if matches!(action, Focus | Search) {
                    38
                } else {
                    14
                };
                RoundRect(dc, r.left, r.top, r.right, r.bottom, curve, curve);
                SelectObject(dc, pen);
                SelectObject(dc, old);
                DeleteObject(brush);
                DeleteObject(stroke);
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
                if r.top == 4 {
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
            if matches!(action, Game) && r.top == 6 {
                let x = r.right - 42;
                let y = r.top + 7;
                let br = CreateSolidBrush(rgb(if self.gaming { self.color } else { 0x53535a }));
                let old_br = SelectObject(dc, br);
                let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
                RoundRect(dc, x, y, x + 36, y + 19, 19, 19);
                SelectObject(dc, GetStockObject(WHITE_BRUSH));
                if self.gaming && self.theme == 3 {
                    SelectObject(dc, GetStockObject(BLACK_BRUSH));
                }
                let dx = if self.gaming { 18 } else { 3 };
                Ellipse(dc, x + dx, y + 3, x + dx + 14, y + 16);
                SelectObject(dc, old_br);
                SelectObject(dc, old_pen);
                DeleteObject(br);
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
                let h = if ps.rcPaint.bottom > BAR {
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
                s.paint(buf, h == BAR,ps.rcPaint.left>=s.body);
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
            SetBkColor(wp as HDC, rgb(0x101012));SetDCBrushColor(wp as HDC,rgb(0x101012));GetStockObject(DC_BRUSH) as isize
        }
        WM_GETMINMAXINFO => {
            design::max_area(hwnd,lp);let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 700, y: 530 };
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
