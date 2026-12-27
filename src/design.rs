use super::*;
use windows::{core::Interface, Win32::System::Com::IStream};
use windows_sys::Win32::Graphics::GdiPlus::*;
pub const SITES: [(&str, &str); 4] = [
    ("Discord", "discord.com/app"),
    ("YouTube", "youtube.com"),
    ("Twitch", "twitch.tv"),
    ("Steam", "store.steampowered.com"),
];
pub const THEMES: [&str; 4] = ["Carbon", "Phantom", "Ice", "OLED"];
pub const ACCENTS: [u32; 4] = [0xff4035, 0xb18aff, 0x68dafa, 0xf5f5f5];
pub const BARS: [u32; 4] = [0x131315, 0x171323, 0x0d1b25, 0x000000];
pub struct Picture(
    pub *mut GpImage,
    #[allow(dead_code)] Option<IStream>,
    /// Necesita un fondo claro para distinguirse sobre la barra.
    bool,
);
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                GdipDisposeImage(self.0);
            }
        }
    }
}
impl Picture {
    pub unsafe fn stream(data: IStream) -> Option<Rc<Self>> {
        let mut pic = null_mut();
        if GdipLoadImageFromStream(data.as_raw(), &mut pic) != 0 {
            return None;
        }
        Some(Rc::new(Self(pic, Some(data), dark(pic))))
    }
    pub unsafe fn draw(&self, dc: HDC, x: i32, y: i32, size: i32) {
        let mut g = null_mut();
        if self.2 {
            round(dc, rect(x - 2, y - 2, size + 4, size + 4), 4., 0xe9e9ee, None);
        }
        if !self.0.is_null() && GdipCreateFromHDC(dc, &mut g) == 0 {
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipDrawImageRectI(g, self.0, x, y, size, size);
            GdipDeleteGraphics(g);
        }
    }
}
/// Luminosidad media de los píxeles visibles, con una muestra de 16 × 16 al recibir el icono.
unsafe fn dark(pic: *mut GpImage) -> bool {
    let (mut w, mut h) = (0, 0);
    GdipGetImageWidth(pic, &mut w);
    GdipGetImageHeight(pic, &mut h);
    let mut colors = vec![];
    for n in 0..256u32 {
        let mut c = 0;
        let (x, y) = ((n % 16) * w / 16, (n / 16) * h / 16);
        if GdipBitmapGetPixel(pic.cast(), x as i32, y as i32, &mut c) == 0 {
            colors.push(c);
        }
    }
    mostly_dark(&colors)
}
fn mostly_dark(argb: &[u32]) -> bool {
    let seen: Vec<_> = argb.iter().filter(|c| *c >> 24 > 100).collect();
    let sum: u32 = seen.iter().map(|c| luma(**c)).sum();
    !seen.is_empty() && sum / (seen.len() as u32) < 60
}
pub fn luma(c: u32) -> u32 {
    ((c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114) / 1000
}
#[test]
fn dark_icons() {
    assert!(mostly_dark(&[0xff181717, 0, 0]));
    assert!(!mostly_dark(&[0xffff0000, 0xffffffff]));
    assert!(!mostly_dark(&[0, 0x10000000]));
}
/// Tema oscuro, esquinas redondeadas y sin el filo que dibuja Windows 11 alrededor.
/// Windows 10 ignora los dos últimos ajustes.
pub unsafe fn corners(hwnd: HWND) {
    use windows_sys::Win32::Graphics::Dwm::*;
    for (key, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, 1),
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
    ] {
        DwmSetWindowAttribute(hwnd, key as u32, &value as *const u32 as _, 4);
    }
}
/// Rectángulo redondeado con bordes suavizados.
pub unsafe fn round(dc: HDC, r: RECT, radius: f32, color: u32, edge: Option<u32>) {
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    // Sin borde se alinea al píxel. Con borde, el trazo de 1 px queda dentro del rectángulo.
    let inset = if edge.is_some() {
        1.
    } else {
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        0.
    };
    let (x, y) = (r.left as f32, r.top as f32);
    let w = (r.right - r.left) as f32 - inset;
    let h = (r.bottom - r.top) as f32 - inset;
    let d = (radius * 2.).min(w).min(h);
    let mut path = null_mut();
    if w > 0. && h > 0. && GdipCreatePath(FillModeWinding, &mut path) == 0 {
        GdipAddPathArc(path, x, y, d, d, 180., 90.);
        GdipAddPathArc(path, x + w - d, y, d, d, 270., 90.);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0., 90.);
        GdipAddPathArc(path, x, y + h - d, d, d, 90., 90.);
        GdipClosePathFigure(path);
        let mut brush = null_mut();
        if GdipCreateSolidFill(0xff000000 | color, &mut brush) == 0 {
            GdipFillPath(g, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
        }
        let mut pen = null_mut();
        if let Some(c) = edge {
            if GdipCreatePen1(0xff000000 | c, 1., UnitPixel, &mut pen) == 0 {
                GdipDrawPath(g, pen, path);
                GdipDeletePen(pen);
            }
        }
        GdipDeletePath(path);
    }
    GdipDeleteGraphics(g);
}
pub unsafe fn switch(dc: HDC, x: i32, y: i32, on: bool, color: u32) {
    round(dc, rect(x, y, 36, 19), 9.5, if on { color } else { 0x53535a }, None);
    let knob = if on && luma(color) > 180 { 0x101010 } else { 0xffffff };
    round(dc, rect(x + if on { 19 } else { 3 }, y + 3, 13, 13), 6.5, knob, None);
}
pub unsafe fn assets(root: &std::path::Path) {
    let dir = root.join("design05");
    let _ = fs::create_dir_all(&dir);
    let items: [(&str, &[u8]); 6] = [
        ("discord.png", include_bytes!("../assets/discord.png")),
        ("youtube.ico", include_bytes!("../assets/youtube.ico")),
        ("twitch.png", include_bytes!("../assets/twitch.png")),
        ("steam.ico", include_bytes!("../assets/steam.ico")),
        ("phantom.png", include_bytes!("../assets/phantom.png")),
        ("ice.png", include_bytes!("../assets/ice.png")),
    ];
    for (i, (name, bytes)) in items.iter().enumerate() {
        let path = dir.join(name);
        if !path.exists() {
            let _ = fs::write(&path, bytes);
        }
        if i < 4 {
            let mut p = null_mut();
            GdipLoadImageFromFile(wide(&path.to_string_lossy()).as_ptr(), &mut p);
            SCENE.with_borrow_mut(|s| s.icons.push(Picture(p, None, false)));
        }
    }
}
pub unsafe fn logo(dc: HDC, r: RECT, small: bool) {
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let mut brush = null_mut();
    GdipCreateSolidFill(0xfffafafa, &mut brush);
    let scale = ((r.right - r.left) as f32 / if small { 118. } else { 402. })
        .min((r.bottom - r.top) as f32 / 100.);
    let x = (r.left + r.right) as f32 / 2. - scale * if small { 59. } else { 201. };
    let y = (r.top + r.bottom) as f32 / 2. - scale * 50.;
    for path in [
        &[
            (24, 0),
            (126, 0),
            (137, 14),
            (112, 52),
            (85, 52),
            (115, 84),
            (76, 84),
            (44, 48),
            (67, 32),
            (94, 32),
            (102, 19),
            (44, 19),
        ][..],
        &[(0, 100), (39, 27), (67, 27), (36, 82)],
        &[(114, 84), (159, 0), (192, 0), (147, 84)],
        &[
            (151, 100),
            (203, 0),
            (295, 0),
            (278, 20),
            (225, 20),
            (219, 33),
            (266, 33),
            (248, 53),
            (208, 53),
            (194, 79),
        ],
        &[
            (276, 23),
            (302, 0),
            (402, 0),
            (377, 23),
            (346, 23),
            (317, 79),
            (273, 100),
            (314, 23),
        ],
    ] {
        if small && path[0].0 >= 114 {
            break;
        }
        let points: Vec<Point> = path
            .iter()
            .map(|(a, b)| Point {
                X: (x + *a as f32 * scale).round() as _,
                Y: (y + *b as f32 * scale).round() as _,
            })
            .collect();
        GdipFillPolygonI(
            g,
            brush.cast(),
            points.as_ptr(),
            points.len() as _,
            FillModeWinding,
        );
    }
    GdipDeleteBrush(brush.cast());
    GdipDeleteGraphics(g);
}
pub unsafe fn curves(dc: HDC, w: i32, h: i32) {
    let pen = CreatePen(PS_SOLID, 1, rgb(0x28282c));
    let old = SelectObject(dc, pen);
    for j in 0..15 {
        let pts: Vec<POINT> = (0..=w / 4)
            .map(|i| {
                let a = (i * 4) as f64 / w as f64;
                let wave = (a * 8. + j as f64 * 0.04).cos() * 26. + (a * 21.).sin() * 14.;
                POINT {
                    x: i * 4,
                    y: h - 32 - j * 5 + wave as i32 - ((a - 0.5).abs() * 140.) as i32,
                }
            })
            .collect();
        Polyline(dc, pts.as_ptr(), pts.len() as _);
    }
    SelectObject(dc, old);
    DeleteObject(pen);
}
pub unsafe fn graph(dc: HDC, r: RECT, values: &[(f64, usize)], ram: bool, color: u32) {
    let points: Vec<f64> = values
        .iter()
        .map(|p| if ram { p.1 as f64 } else { p.0 })
        .collect();
    let peak = points
        .iter()
        .copied()
        .fold(if ram { 64. } else { 1. }, f64::max);
    let pen = CreatePen(PS_SOLID, 2, rgb(color));
    let old = SelectObject(dc, pen);
    let coords: Vec<POINT> = points
        .iter()
        .enumerate()
        .map(|(i, v)| POINT {
            x: r.left + 12 + (r.right - r.left - 24) * i as i32 / (points.len() as i32 - 1).max(1),
            y: r.bottom - 9 - ((r.bottom - r.top - 19) as f64 * v / peak) as i32,
        })
        .collect();
    if coords.len() > 1 {
        Polyline(dc, coords.as_ptr(), coords.len() as _);
    } else if let Some(p) = coords.first() {
        MoveToEx(dc, p.x, p.y, null_mut());
        LineTo(dc, r.right - 12, p.y);
    }
    SelectObject(dc, old);
    DeleteObject(pen);
}
pub fn suggestions(input: &str, config: &Value) -> Vec<String> {
    let term = input.trim().to_lowercase();
    if term.is_empty() {
        return vec![];
    }
    let mut found = Vec::new();
    for s in entries(config, "favorites")
        .into_iter()
        .chain(entries(config, "history"))
        .chain(SITES.iter().map(|(_, url)| format!("https://{url}")))
    {
        if s.to_lowercase().contains(&term) && !found.contains(&s) {
            found.push(s);
            if found.len() == 4 {
                break;
            }
        }
    }
    found
}
#[test]
fn local_search() {
    let c = json!({"favorites":["https://twitch.tv"],"history":["https://twitch.tv"]});
    assert_eq!(suggestions("Twi", &c), ["https://twitch.tv"]);
    assert!(suggestions(" ", &c).is_empty());
}
pub fn now() -> (String, String) {
    let mut t = SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    (
        format!("{:02}:{:02}", t.wHour, t.wMinute),
        format!(
            "{}, {} de {}",
            [
                "Domingo",
                "Lunes",
                "Martes",
                "Miércoles",
                "Jueves",
                "Viernes",
                "Sábado"
            ][t.wDayOfWeek as usize],
            t.wDay,
            [
                "",
                "enero",
                "febrero",
                "marzo",
                "abril",
                "mayo",
                "junio",
                "julio",
                "agosto",
                "septiembre",
                "octubre",
                "noviembre",
                "diciembre"
            ][t.wMonth as usize]
        ),
    )
}
pub unsafe fn edge(hwnd: HWND, lp: isize, margin: i32) -> Option<isize> {
    if IsZoomed(hwnd) != 0 {
        return None;
    }
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    let x = lp as i16 as i32;
    let y = (lp >> 16) as i16 as i32;
    let side = if x < r.left + margin {
        -1
    } else if x >= r.right - margin {
        1
    } else {
        0
    };
    let end = if y < r.top + margin {
        -1
    } else if y >= r.bottom - margin {
        1
    } else {
        0
    };
    Some(match (side, end) {
        (-1, -1) => HTTOPLEFT,
        (1, -1) => HTTOPRIGHT,
        (-1, 1) => HTBOTTOMLEFT,
        (1, 1) => HTBOTTOMRIGHT,
        (0, -1) => HTTOP,
        (0, 1) => HTBOTTOM,
        (-1, 0) => HTLEFT,
        (1, 0) => HTRIGHT,
        _ => return None,
    } as isize)
}
pub unsafe fn max_area(hwnd: HWND, lp: isize) {
    let mut m = MONITORINFO::default();
    m.cbSize = size_of::<MONITORINFO>() as _;
    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m) != 0 {
        let p = &mut *(lp as *mut MINMAXINFO);
        let r = m.rcWork;
        p.ptMaxPosition = POINT {
            x: r.left - m.rcMonitor.left,
            y: r.top - m.rcMonitor.top,
        };
        p.ptMaxSize = POINT {
            x: r.right - r.left,
            y: r.bottom - r.top,
        };
    }
}
impl App {
    pub fn drawer(&self, s: &mut Scene, w: i32, h: i32, accent: u32) {
        let x = w + 16;
        let width = s.width - w - 32;
        let white = 0xf5f5fa;
        let soft = 0xbcbcc8;
        let tile = [0x27272c, 0x29233f, 0x1a3244, 0x19191b][s.theme];
        s.add(
            rect(w, BAR, s.width - w, h - BAR),
            "",
            14,
            white,
            BARS[s.theme].max(1),
            NoneOp,
        );
        let custom = self.panel == 2;
        let settings = self.panel == 3;
        s.add(
            rect(x, BAR + 10, width - 40, 36),
            if settings {
                "Ajustes"
            } else if custom {
                "Personalizar"
            } else {
                "Rendimiento"
            },
            -21,
            white,
            0,
            NoneOp,
        );
        s.add(
            rect(w + width - 18, BAR + 10, 34, 32),
            "×",
            20,
            soft,
            0,
            Panel(0),
        );
        if settings {
            self.settings_rows(s, x, width, h, accent, tile);
        } else if custom {
            let y = BAR + 56;
            for (i, name) in THEMES.iter().enumerate() {
                let active = i == s.theme;
                s.add(
                    rect(
                        x + (i as i32 % 2) * (width / 2 + 3),
                        y + 46 * (i as i32 / 2),
                        width / 2 - 4,
                        38,
                    ),
                    format!("{}  {name}", if active { "●" } else { "○" }),
                    -15,
                    if active { 0x101010 } else { ACCENTS[i] },
                    if active { accent } else { tile },
                    Set("theme", i),
                );
            }
            for (n, (label, action)) in [
                ("Elegir imagen…", Choose),
                ("Color del tema…", Accent),
                ("Fondo del tema", Set("wall", 0)),
                ("Reloj y fecha", Toggle("no_clock")),
                ("Sugerencias locales", Toggle("no_suggest")),
                ("Mostrar consumo", Toggle("meter")),
                ("Más ajustes", Settings),
            ]
            .into_iter()
            .enumerate()
            {
                let mark = match action {
                    Toggle(k) => {
                        if self.on(k) == (k == "meter") {
                            "✓  "
                        } else {
                            "○  "
                        }
                    }
                    _ => "",
                };
                s.add(
                    rect(x, y + 100 + n as i32 * 38, width, 33),
                    format!("{mark}{label}"),
                    14,
                    white,
                    tile,
                    action,
                );
            }
        } else {
            let mut y = BAR + 55;
            s.add(
                rect(x, y, width, 34),
                if self.gaming() {
                    "●   Gaming activo"
                } else {
                    "○   Activar Gaming"
                },
                -14,
                if self.gaming() { accent } else { white },
                tile,
                Game,
            );
            y += 43;
            let gh = if h < 620 { 34 } else { 56 };
            for ram in [false, true] {
                let label = if ram {
                    format!("RAM     {} MiB", self.meter.private >> 20)
                } else {
                    format!("CPU     {:.1} %", self.meter.cpu)
                };
                s.add(rect(x, y, width, 24), label, -14, white, 0, NoneOp);
                s.add(rect(x, y + 26, width, gh), "", 14, accent, tile, Chart(ram));
                y += gh + 32;
            }
            s.add(
                rect(x, y, width, 28),
                format!(
                    "{} en reposo   ·   {} hibernadas",
                    self.tabs.iter().filter(|t| t.sleep == 2).count(),
                    self.tabs.iter().filter(|t| t.unloaded()).count()
                ),
                14,
                soft,
                0,
                AllTabs,
            );
            y += 32;
            let count = ((h - y - 104) / 37).max(0) as usize;
            for (n, t) in self
                .tabs
                .iter()
                .enumerate()
                .skip((self.active + 1).saturating_sub(count))
                .take(count)
            {
                let title = if !t.title.is_empty() {
                    &t.title
                } else if t.url.is_empty() {
                    "Nueva pestaña"
                } else {
                    &t.url
                };
                let status = if t.protected {
                    "◆"
                } else if t.sleep == 2 {
                    "Zz"
                } else if t.unloaded() {
                    "☾"
                } else if t.audio {
                    "♫"
                } else if n == self.active {
                    "●"
                } else {
                    "·"
                };
                s.add(
                    rect(x, y, width, 32),
                    format!("{status}   {title}"),
                    14,
                    if n == self.active { accent } else { white },
                    tile,
                    Select(n),
                );
                y += 37;
            }
            let third = (width - 12) / 3;
            for (n, (label, action)) in [
                ("Suspender", Suspend),
                ("Hibernar", Hibernate),
                ("Vault", Vault),
            ]
            .into_iter()
            .enumerate()
            {
                s.add(
                    rect(x + n as i32 * (third + 6), h - 92, third, 34),
                    label,
                    14,
                    white,
                    tile,
                    action,
                );
            }
            s.add(
                rect(x, h - 50, width, 36),
                "RIFT Boost",
                -15,
                0x101010,
                accent,
                Boost,
            );
        }
    }
}
/// Aclara los colores muy oscuros: el acento se usa como texto y como fondo de botones.
pub fn legible(color: u32) -> u32 {
    let mut c = [color >> 16 & 255, color >> 8 & 255, color & 255];
    while c[0] * 299 + c[1] * 587 + c[2] * 114 < 110_000 {
        for v in &mut c {
            *v += (255 - *v).div_ceil(8);
        }
    }
    c[0] << 16 | c[1] << 8 | c[2]
}
#[test]
fn accents_stay_readable() {
    assert_eq!(legible(0x68dafa), 0x68dafa);
    for c in [0, 0x0000ff, 0x400000] {
        assert_ne!(legible(c), c);
    }
}
pub unsafe fn pick_color(hwnd: HWND, current: u32) -> Option<u32> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut custom = ACCENTS.map(rgb).to_vec();
    custom.resize(16, 0xffffff);
    let mut dialog = CHOOSECOLORW::default();
    dialog.lStructSize = size_of::<CHOOSECOLORW>() as u32;
    dialog.hwndOwner = hwnd;
    dialog.rgbResult = rgb(current);
    dialog.lpCustColors = custom.as_mut_ptr();
    dialog.Flags = CC_FULLOPEN | CC_RGBINIT;
    (ChooseColorW(&mut dialog) != 0).then(|| rgb(dialog.rgbResult))
}
pub unsafe fn pick(hwnd: HWND) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut name = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW::default();
    let filter = wide("Imágenes PNG, JPG y BMP\0*.png;*.jpg;*.jpeg;*.bmp\0");
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = hwnd;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = name.as_mut_ptr();
    dialog.nMaxFile = name.len() as u32;
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut dialog) == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &name[..name.iter().position(|v| *v == 0)?],
    )))
}
thread_local! {static EDIT_PROC: Cell<isize>=const{Cell::new(0)};}
pub unsafe fn field(hwnd: HWND) {
    let old = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, edit_proc as *const () as isize);
    EDIT_PROC.with(|p| p.set(old));
}
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let old: WNDPROC = std::mem::transmute(EDIT_PROC.with(Cell::get));
    let n = CallWindowProcW(old, hwnd, msg, wp, lp);
    if msg == WM_PAINT && GetWindowTextLengthW(hwnd) == 0 {
        let dc = GetDC(hwnd);
        let f = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
        let prev = SelectObject(dc, f);
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        SetTextColor(dc, rgb(0xb8b8c2));
        SetBkMode(dc, TRANSPARENT as _);
        r.left += 3;
        DrawTextW(
            dc,
            wide("Buscar o escribir una URL").as_ptr(),
            -1,
            &mut r,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(dc, prev);
        ReleaseDC(hwnd, dc);
    }
    n
}
