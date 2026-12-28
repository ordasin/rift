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
    /// Copia en memoria: GDI+ dejaría bloqueado el archivo mientras lo usa.
    pub unsafe fn file(path: &std::path::Path) -> Option<Rc<Self>> {
        let bytes = fs::read(path).ok()?;
        Self::stream(windows::Win32::UI::Shell::SHCreateMemStream(Some(&bytes))?)
    }
    pub unsafe fn save(&self, path: &std::path::Path) {
        // Codificador PNG de GDI+.
        let png = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        GdipSaveImageToFile(self.0, wide(&path.to_string_lossy()).as_ptr(), &png, null_mut());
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
    shape(dc, r, radius, 0xff000000 | color, None, edge)
}
/// Como `round`, con transparencia (ARGB) y un segundo color opcional para un degradado vertical.
pub unsafe fn shape(
    dc: HDC,
    r: RECT,
    radius: f32,
    top: u32,
    bottom: Option<u32>,
    edge: Option<u32>,
) {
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
        if let Some(end) = bottom {
            let b = gradient(r, top, end);
            GdipFillPath(g, b.cast(), path);
            GdipDeleteBrush(b.cast());
        } else if GdipCreateSolidFill(top, &mut brush) == 0 {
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
unsafe fn gradient(r: RECT, top: u32, bottom: u32) -> *mut GpLineGradient {
    let area = RectF {
        X: r.left as f32,
        // Un píxel de margen evita la línea que GDI+ repite en el borde.
        Y: r.top as f32 - 1.,
        Width: (r.right - r.left).max(1) as f32,
        Height: (r.bottom - r.top).max(1) as f32 + 2.,
    };
    let mut b = null_mut();
    GdipCreateLineBrushFromRect(
        &area,
        top,
        bottom,
        LinearGradientModeVertical,
        WrapModeTileFlipXY,
        &mut b,
    );
    b
}
/// Oscurece los bordes superior e inferior del fondo para que la hora y los botones se lean.
pub unsafe fn shade(g: *mut GpGraphics, w: i32, h: i32) {
    let deep = (h / 4).min(180);
    for (r, a, b) in [
        (rect(0, 0, w, deep), 0x66000000, 0),
        (rect(0, h - deep, w, deep), 0, 0x77000000),
    ] {
        let brush = gradient(r, a, b);
        GdipFillRectangleI(g, brush.cast(), r.left, r.top, w, deep);
        GdipDeleteBrush(brush.cast());
    }
}
/// Mezcla dos colores. `n` va de 0 (solo `a`) a 100 (solo `b`).
pub fn mix(a: u32, b: u32, n: u32) -> u32 {
    let c = |s: u32| ((a >> s & 255) * (100 - n) + (b >> s & 255) * n) / 100;
    c(16) << 16 | c(8) << 8 | c(0)
}
#[test]
fn mixes_colors() {
    assert_eq!(mix(0x102030, 0xffffff, 0), 0x102030);
    assert_eq!(mix(0x102030, 0xffffff, 100), 0xffffff);
    assert_eq!(mix(0, 0x640064, 50), 0x320032);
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
            SCENE.with_borrow_mut(|s| s.icons.push(Rc::new(Picture(p, None, false))));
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
    let (x, w) = (r.left as f32 + 12., (r.right - r.left - 24) as f32);
    let (floor, tall) = (r.bottom as f32 - 9., (r.bottom - r.top - 14) as f32);
    let spot = |i: usize, v: f64| PointF {
        X: x + w * i as f32 / (points.len().max(2) - 1) as f32,
        Y: floor - tall * (v / peak) as f32,
    };
    let mut line: Vec<PointF> = points.iter().enumerate().map(|(i, v)| spot(i, *v)).collect();
    let Some(last) = points.last() else {
        return;
    };
    if line.len() == 1 {
        line.push(spot(1, *last));
    }
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let mut path = null_mut();
    if GdipCreatePath(FillModeWinding, &mut path) == 0 {
        GdipAddPathLine2(path, line.as_ptr(), line.len() as i32);
        GdipAddPathLine(path, x + w, floor, x, floor);
        GdipClosePathFigure(path);
        let b = gradient(r, 0x70000000 | color, color & 0xffffff);
        GdipFillPath(g, b.cast(), path);
        GdipDeleteBrush(b.cast());
        GdipDeletePath(path);
    }
    let mut pen = null_mut();
    if GdipCreatePen1(0xff000000 | color, 2., UnitPixel, &mut pen) == 0 {
        GdipSetPenLineJoin(pen, LineJoinRound);
        GdipDrawLines(g, pen, line.as_ptr(), line.len() as i32);
        GdipDeletePen(pen);
    }
    GdipDeleteGraphics(g);
}
/// Dirección sin adornos, para leer y comparar.
pub fn plain(url: &str) -> String {
    let s = url.split_once("://").map_or(url, |p| p.1);
    let s = s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/');
    // `form_urlencoded` descifra los %C3%B3. El signo + de una ruta debe seguir igual.
    let safe = s.replace('+', "%2B").replace('&', "%26");
    let text = url::form_urlencoded::parse(safe.as_bytes())
        .next()
        .map_or(String::new(), |(k, v)| {
            if v.is_empty() { k.into_owned() } else { format!("{k}={v}") }
        });
    if text.is_empty() { s.into() } else { text }
}
/// Icono incluido en RIFT para las webs de los accesos, sin tener que cargar la página.
pub fn known(s: &Scene, url: &str) -> Option<Rc<Picture>> {
    let host = sites::host(url);
    let n = SITES
        .iter()
        .position(|(_, u)| u.split('/').next() == Some(&host[..]));
    n.and_then(|n| s.icons.get(n))
        .or_else(|| s.extra.get(&host))
        .cloned()
}
/// La primera fila es siempre lo escrito. Después, pestañas abiertas, favoritos, historial y accesos.
pub fn suggestions(
    input: &str,
    config: &Value,
    tabs: &[Tab],
    active: usize,
    max: usize,
) -> Vec<pop::Hit> {
    use pop::{Hit, Kind};
    let typed = input.trim();
    let term = typed.to_lowercase();
    if term.is_empty() {
        return vec![];
    }
    let direct = seek::text(&address(typed)).is_none();
    let mut hits = vec![Hit {
        kind: if direct { Kind::Web } else { Kind::Search },
        text: typed.into(),
        note: if direct { "Abrir la dirección".into() } else { lang::fill("Buscar en {}", &[seek::name()]) },
        pic: None,
        action: Go(typed.into()),
    }];
    let title = |u: &str| config["titles"][u].as_str().unwrap_or("").to_owned();
    let words: Vec<&str> = term.split_whitespace().collect();
    let mut found: Vec<(u8, Hit)> = vec![];
    let mut seen = std::collections::HashSet::new();
    let sources = tabs
        .iter()
        .enumerate()
        .filter(|(n, t)| *n != active && !t.private && allowed(&t.url))
        .map(|(n, t)| (Kind::Tab, t.url.clone(), t.title.clone(), Some((n, t.icon.clone()))))
        .chain(entries(config, "favorites").into_iter().map(|u| {
            let t = title(&u);
            (Kind::Star, u, t, None)
        }))
        .chain(entries(config, "history").into_iter().map(|u| {
            let t = title(&u);
            (Kind::Clock, u, t, None)
        }))
        .chain(
            sites::list(config)
                .into_iter()
                .map(|(n, u)| (Kind::Web, u, n, None)),
        );
    for (kind, url, title, tab) in sources {
        let old = seek::text(&url).filter(|_| kind != Kind::Tab);
        let address = plain(&url);
        let (text, note) = match (&old, title.is_empty()) {
            (Some(q), _) => (q.clone(), "Búsqueda anterior".to_owned()),
            (_, false) => (title, address.clone()),
            _ => (address.clone(), String::new()),
        };
        let name = text.to_lowercase();
        let place = if old.is_some() { String::new() } else { address.to_lowercase() };
        if !words.iter().all(|w| name.contains(w) || place.contains(w))
            || (old.is_some() && name == term)
            || !seen.insert(if old.is_some() { format!("?{name}") } else { place.clone() })
        {
            continue;
        }
        let rank = if place.starts_with(&term) || name.starts_with(&term) {
            0
        } else if name.split_whitespace().any(|w| w.starts_with(words[0])) {
            1
        } else {
            2
        };
        let (action, icon) = match tab {
            Some((n, icon)) => (Select(n), icon),
            None => (Go(url), None),
        };
        let pic = icon.or_else(|| SCENE.with_borrow(|s| known(s, &place)));
        found.push((
            rank,
            Hit { kind: if old.is_some() { Kind::Search } else { kind }, text, note, pic, action },
        ));
    }
    found.sort_by_key(|f| f.0);
    hits.extend(found.into_iter().map(|f| f.1).take(max.saturating_sub(1)));
    hits
}
#[test]
fn local_search() {
    let c = json!({
        "favorites":["https://twitch.tv"],
        "history":["https://twitch.tv/","https://duckduckgo.com/?q=twitter+rust","https://es.wikipedia.org/wiki/Programaci%C3%B3n"],
        "titles":{"https://es.wikipedia.org/wiki/Programaci%C3%B3n":"Programación - Wikipedia"}
    });
    let ask = |s: &str| suggestions(s, &c, &[], 0, 6);
    let hits = ask("Twi");
    assert_eq!(hits.len(), 3);
    assert!(hits[0].kind == pop::Kind::Search && hits[1].kind == pop::Kind::Star);
    assert_eq!(hits[2].text, "twitter rust");
    assert_eq!(ask("wiki programación")[1].text, "Programación - Wikipedia");
    assert_eq!(ask("ejemplo.org")[0].kind, pop::Kind::Web);
    assert!(ask(" ").is_empty());
    let tabs = [Tab { url: "https://twitch.tv/".into(), ..Default::default() }, Tab::default()];
    let hits = suggestions("twitch", &c, &tabs, 1, 6);
    assert!(matches!(hits[1].action, Select(0)));
    assert_eq!(hits.len(), 2);
}
#[test]
fn readable_addresses() {
    assert_eq!(plain("https://www.a.org/b%C3%B3/"), "a.org/bó");
    assert_eq!(plain("https://a.org/?v=1&t=2+3"), "a.org/?v=1&t=2+3");
}
pub fn now() -> (String, String) {
    let mut t = SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    (
        format!("{:02}:{:02}", t.wHour, t.wMinute),
        lang::date(&t),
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
            rect(x - 8, BAR + 12, width - 40, 36),
            if settings {
                "Ajustes"
            } else if self.panel == 4 {
                "Descargas"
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
        s.look(|l| l.left = true);
        s.add(rect(w + width - 18, BAR + 12, 34, 34), "\u{e711}", 20, soft, 0, Panel(0));
        if settings {
            self.settings_rows(s, x, width, h, accent, tile);
        } else if custom {
            self.custom_rows(s, x, width, h, tile);
        } else if self.panel == 4 {
            self.down_rows(s, x, width, h, accent, tile);
        } else {
            self.performance_rows(s, x, width, h, accent, tile);
        }
    }
    fn custom_rows(&self, s: &mut Scene, x: i32, width: i32, h: i32, tile: u32) {
        let white = 0xf5f5fa;
        let tall = if h < 660 { 46 } else { 68 };
        let mut y = BAR + 58;
        for (i, name) in THEMES.iter().enumerate() {
            s.add(
                rect(
                    x + (i as i32 % 2) * (width / 2 + 4),
                    y + (tall + 8) * (i as i32 / 2),
                    width / 2 - 4,
                    tall,
                ),
                *name,
                -15,
                white,
                BARS[i].max(1),
                Set("theme", i),
            );
            s.look(|l| l.theme = Some((i, i == s_theme(self))));
        }
        y += 2 * (tall + 8) + 4;
        // Color de acento: siete tonos y un selector libre.
        let step = width / 8;
        let now = s.color;
        for (n, c) in PALETTE.iter().enumerate() {
            s.add(rect(x + n as i32 * step, y, step, 32), "", 14, *c, 0, Set("accent", *c as usize));
            s.look(|l| l.dot = Some((*c, *c == now)));
        }
        s.add(rect(x + 7 * step, y, step, 32), "\u{e710}", 14, white, 0, Accent);
        y += 40;
        let flip = |k: &'static str| Some(settings::Side::Switch(self.on(k) == (k == "meter")));
        let open = || Some(settings::Side::Value("\u{203a}".into()));
        let rows = vec![
            ("Elegir imagen…", "\u{eb9f}", open(), Choose),
            ("Usar fondo del tema", "\u{e790}", open(), Set("wall", 0)),
            ("Reloj y fecha", "\u{e823}", flip("no_clock"), Toggle("no_clock")),
            ("Sugerencias locales", "\u{e721}", flip("no_suggest"), Toggle("no_suggest")),
            ("Mostrar consumo", "\u{e9d9}", flip("meter"), Toggle("meter")),
            ("Más ajustes", "\u{e713}", open(), Settings),
        ];
        let count = rows.len();
        for (n, (name, icon, side, action)) in rows.into_iter().enumerate() {
            s.rows.insert(s.labels.len(), side);
            s.add(rect(x, y + n as i32 * 37, width, 37), name, 14, white, tile, action);
            s.look(|l| {
                l.icon = icon;
                l.joined = Some((n == 0, n + 1 == count));
            });
        }
    }
    fn performance_rows(&self, s: &mut Scene, x: i32, width: i32, h: i32, accent: u32, tile: u32) {
        let white = 0xf5f5fa;
        let mut y = BAR + 58;
        s.rows
            .insert(s.labels.len(), Some(settings::Side::Switch(self.gaming())));
        s.add(rect(x, y, width, 40), "Modo Gaming", 14, white, tile, Game);
        s.look(|l| {
            l.icon = "\u{e7fc}";
            l.joined = Some((true, true));
        });
        y += 48;
        let gh = if h < 620 { 34 } else { 58 };
        for ram in [false, true] {
            s.add(rect(x, y, width, gh + 32), "", 14, accent, tile, Chart(ram));
            s.rows.insert(
                s.labels.len(),
                Some(settings::Side::Value(if ram {
                    format!("{} MiB", self.meter.private >> 20)
                } else {
                    format!("{:.1} %", self.meter.cpu)
                })),
            );
            let name = if ram { "Memoria" } else { "Procesador" };
            s.add(rect(x, y + 2, width, 30), name, -14, white, 0, NoneOp);
            y += gh + 40;
        }
        let sleeping = self.tabs.iter().filter(|t| t.sleep == 2).count();
        let stored = self.tabs.iter().filter(|t| t.unloaded()).count();
        s.rows.insert(
            s.labels.len(),
            Some(settings::Side::Value(lang::fill("{} en reposo · {} hib.", &[&sleeping.to_string(), &stored.to_string()]))),
        );
        s.add(rect(x, y, width, 30), "Pestañas", -14, white, 0, AllTabs);
        y += 34;
        let count = (((h - y - 104) / 37).max(0) as usize).min(self.tabs.len());
        let skip = (self.active + 1).saturating_sub(count);
        for (k, (n, t)) in self.tabs.iter().enumerate().skip(skip).take(count).enumerate() {
            let title = if !t.title.is_empty() {
                t.title.clone()
            } else if t.url.is_empty() {
                "Nueva pestaña".into()
            } else {
                plain(&t.url)
            };
            let status = if t.protected {
                "Protegida"
            } else if t.sleep == 2 {
                "Reposo"
            } else if t.unloaded() {
                "Hibernada"
            } else if t.audio {
                "Sonando"
            } else {
                ""
            };
            s.rows
                .insert(s.labels.len(), Some(settings::Side::Value(status.into())));
            s.add(
                rect(x, y, width, 37),
                title,
                14,
                if n == self.active { accent } else { white },
                tile,
                Select(n),
            );
            let pic = t.icon.clone().or_else(|| known(s, &t.url));
            s.look(|l| {
                l.icon = "\u{e774}";
                l.pic = pic;
                l.joined = Some((k == 0, k + 1 == count));
            });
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
                rect(x + n as i32 * (third + 6), h - 96, third, 36),
                label,
                14,
                white,
                tile,
                action,
            );
        }
        s.add(rect(x, h - 52, width, 38), "RIFT Boost", -15, 0x101010, accent, Boost);
    }
}
fn s_theme(app: &App) -> usize {
    app.num("theme").min(3)
}
/// Tonos de acento de un clic.
pub const PALETTE: [u32; 7] = [
    0xff4035, 0xff9f43, 0xffd166, 0x3ddc84, 0x68dafa, 0xb18aff, 0xff6fae,
];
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
            wide(&tr("Buscar o escribir una URL")).as_ptr(),
            -1,
            &mut r,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(dc, prev);
        ReleaseDC(hwnd, dc);
    }
    n
}
