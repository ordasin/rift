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
 pub static JOBS: RefCell<Vec<std::thread::JoinHandle<()>>> = const { RefCell::new(vec![]) };
 pub static HOT: Cell<Option<usize>>=const{Cell::new(None)};
 static WHEEL: Cell<i32>=const{Cell::new(0)};
 /// El usuario está moviendo un borde de la ventana.
 static SIZING: Cell<bool>=const{Cell::new(false)};
 static DOWN: Cell<Option<usize>>=const{Cell::new(None)};
}
fn hit(x: i32, y: i32) -> Option<usize> {
    SCENE.with_borrow(|s| {
        s.labels.iter().enumerate().rposition(|(i, (r, _, _, _, _, a))| {
            // Las filas de una lista solo existen dentro de ella, y pueden estar en movimiento.
            let flow = s.looks.get(&i).is_some_and(|l| l.flow);
            if flow && !s.list.is_some_and(|l| y >= l.top && y < l.bottom) {
                return false;
            }
            let y = if flow { y - anim::rolled() } else { y };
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
        CaptureMenu => "Capturar la página · Ctrl + Shift + S",
        Settings => "Ajustes · Ctrl + ,",
        Section(n) => settings::SECTIONS[*n].0,
        Downloads => "Descargas · Ctrl + J",
        Library(true) => "Favoritos · Ctrl + B",
        Library(false) => "Historial · Ctrl + H",
        Favorite => "Añadir o quitar favorito · Ctrl + D",
        Protect => "Mantener activa esta pestaña",
        Pin => "Mantener la ventana encima",
        Game => "Modo Gaming",
        Boost => "Activar Gaming, hibernar pestañas y minimizar",
        Hibernate => "Descargar pestañas inactivas de la memoria",
        Suspend => "Pausar pestañas inactivas",
        Vault => "Guardar o abrir grupos de pestañas",
        Submit => "Buscar o navegar",
        ZoomMenu => "Tamaño de la página",
        GroupFold(_) => "Plegar o desplegar el grupo",
        DownCancel(_) => "Cancelar la descarga",
        DownFolder(_) => "Abrir carpeta",
        DownDrop(_) => "Quitar de la lista",
        Panel(1) => "Rendimiento",
        Float => "Sacar el vídeo a una ventana flotante",
        Dock => "Devolver el vídeo a su pestaña",
        _ => return None,
    })
}
/// El ratón lleva un momento quieto sobre un botón de la barra.
/// Reloj de lo que aparece al dejar el ratón encima de algo.
const HOVER: usize = 79;
unsafe fn show_tip(hwnd: HWND) {
    if let Some(n) = over_tab() {
        queue(Peek(n));
        return;
    }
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
            (l.0.top < BAR || matches!(l.5, Boost | Hibernate | Suspend | Vault | DownCancel(_) | DownDrop(_) | DownFolder(1..)) && !s.rows.contains_key(&i))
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
/// Pestaña de la barra que señala el ratón.
pub fn over_tab() -> Option<usize> {
    let i = HOT.with(Cell::get)?;
    SCENE.with_borrow(|s| tab_at(s.labels.get(i)?))
}
fn tab_at(l: &Label) -> Option<usize> {
    if let (Select(n), 4) = (&l.5, l.0.top) { Some(*n) } else { None }
}
#[derive(Clone, Copy)]
struct Press {
    n: usize,
    /// Dónde se pulsó y dónde estaba la pestaña.
    x: i32,
    left: i32,
    live: bool,
    /// Se ha pedido un cambio de orden que aún no se ha dibujado.
    wait: bool,
}
thread_local! {static PRESS: Cell<Option<Press>> = const { Cell::new(None) };}
pub fn dragging() -> bool {
    PRESS.get().is_some_and(|p| p.live)
}
/// La pestaña arrastrada ya está en su nuevo sitio.
pub unsafe fn dropped(n: usize) {
    if let Some(p) = PRESS.get().filter(|p| p.live) {
        PRESS.set(Some(Press { n, wait: false, ..p }));
        anim::regrip(n);
    }
}
/// Mueve la pestaña con el ratón y cambia el orden al pasar sobre otra.
unsafe fn drag(hwnd: HWND, x: i32) -> bool {
    let Some(mut p) = PRESS.get() else { return false };
    let next = SCENE.with_borrow(|s| {
        let all: Vec<(RECT, usize)> = s.labels.iter().filter_map(|l| Some((l.0, tab_at(l)?))).collect();
        let (r, _) = *all.iter().find(|t| t.1 == p.n)?;
        if !p.live && ((x - p.x).abs() < 7 || all.len() < 2) {
            return None;
        }
        p.live = true;
        let wide = r.right - r.left;
        let alike = |t: &&(RECT, usize)| (t.0.right - t.0.left < 50) == (wide < 50);
        let fold = |l: &Label| matches!(l.5, GroupFold(_));
        let chips = || s.labels.iter().filter(|l| wide > 50 && fold(l));
        let low = all.iter().filter(alike).map(|t| t.0.left).chain(chips().map(|l| l.0.left)).min()?;
        let high = all.iter().filter(alike).map(|t| t.0.right).chain(chips().map(|l| l.0.right)).max()?;
        let left = (p.left + x - p.x).clamp(low, (high - wide).max(low));
        anim::carry(p.n, left - r.left);
        let mid = left + wide / 2;
        let inside = |r: &RECT| (r.left..r.right).contains(&mid);
        let mut to = all.iter().filter(alike).find(|t| inside(&t.0)).map(|t| t.1);
        // Un grupo plegado se salta entero.
        for l in chips() {
            let GroupFold(m) = l.5 else { continue };
            if all.iter().any(|t| t.1 == m) {
                continue;
            }
            // La etiqueta es estrecha: cuenta el borde de la pestaña, no su centro.
            let half = (l.0.left + l.0.right) / 2;
            if p.n > m && left < half {
                to = Some(m);
                break;
            }
            if p.n < m && left + wide > half {
                // Justo antes de la siguiente a la vista o al final de todo.
                let next = all.iter().map(|t| t.1).filter(|n| *n > m).min();
                to = Some(next.map_or(usize::MAX, |n| n - 1));
            }
        }
        // En el borde de su grupo, seguir tirando la saca de él.
        let over = p.left + x - p.x > high - wide + 50;
        let own = chips().any(|l| p.left + x - p.x < l.0.left - 8 && matches!(l.5, GroupFold(m) if m == p.n));
        if to.is_none_or(|t| t == p.n) && wide > 50 && (over || own) {
            return Some(Some(p.n));
        }
        Some(to.filter(|t| *t != p.n))
    });
    let Some(to) = next else { return p.live };
    if let Some(to) = to.filter(|_| !p.wait) {
        p.wait = true;
        queue(TabMove(p.n, to));
    }
    PRESS.set(Some(p));
    DOWN.with(|v| v.set(None));
    pop::hide(pop::TIP);
    pop::hide(pop::CARD);
    InvalidateRect(hwnd, &SCENE.with_borrow(|s| rect(0, 0, s.width, 44)), 0);
    true
}
unsafe fn let_go(hwnd: HWND) -> bool {
    let live = PRESS.take().is_some_and(|p| p.live);
    if live {
        anim::release(hwnd);
    }
    live
}
/// Ancho de un texto con la letra de la ventana.
pub unsafe fn measure(s: &str, size: i32) -> i32 {
    let f = font(size);
    let dc = GetDC(null_mut());
    let old = SelectObject(dc, f);
    let w: Vec<u16> = s.encode_utf16().collect();
    let mut out = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut out);
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    DeleteObject(f);
    out.cx
}
unsafe fn hover(hwnd: HWND, next: Option<usize>) {
    let prev = HOT.with(|v| v.replace(next));
    if prev == next {
        return;
    }
    // La espera cuenta desde que se entra: un ratón nunca está quieto del todo.
    match next {
        Some(_) => SetTimer(hwnd, HOVER, 400, None),
        None => KillTimer(hwnd, HOVER) as usize,
    };
    SCENE.with_borrow(|s| {
        for i in [prev, next].into_iter().flatten() {
            if let Some(row) = s.labels.get(i) {
                InvalidateRect(hwnd, &row.0, 0);
            }
        }
        pop::hide(pop::TIP);
        // De una pestaña a otra, la vista previa cambia sin esperar.
        match next.and_then(|i| s.labels.get(i)).and_then(tab_at) {
            Some(n) => {
                queue(Snap);
                if pop::shown(pop::CARD) {
                    queue(Peek(n));
                }
            }
            None => pop::hide(pop::CARD),
        }
        anim::hover(hwnd, next);
        // Quien pasa por un acceso o una pestaña dormida va a necesitar el motor web.
        if next.and_then(|i| s.labels.get(i)).is_some_and(|l| matches!(l.5, Go(_) | Select(_))) {
            queue(Warm);
        }
        let tip = next
            .and_then(|i| s.labels.get(i))
            .and_then(|l| tip(&l.5))
            .unwrap_or("Navegador");
        SetWindowTextW(hwnd, wide(&format!("RIFT   /   {}", tr(tip))).as_ptr());
    });
}
/// Tras desplazar la lista, el ratón está sobre otra fila sin haberse movido.
pub unsafe fn settle_mouse(hwnd: HWND) {
    let mut p = POINT::default();
    if cfg!(feature = "probe") || GetCursorPos(&mut p) == 0 || WindowFromPoint(p) != hwnd {
        return;
    }
    ScreenToClient(hwnd, &mut p);
    hover(hwnd, hit(p.x, p.y));
}
pub const BAR: i32 = 96;
const ARRIVED: u32 = WM_APP + 79;
/// Llega la imagen reducida de una pestaña: cuál, tamaño y píxeles.
pub const SHOT: u32 = WM_APP + 81;
/// Color sacado del fondo: para qué fondo y cuál. 0 si no tiene ninguno.
pub const TONE: u32 = WM_APP + 83;
pub type Shot = (usize, i32, i32, Vec<u32>);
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
    /// Segunda línea con una explicación.
    pub detail: Option<String>,
    /// Cabecera de una sección de ajustes.
    pub banner: bool,
    /// Icono fino y sin placa, y cabecera sin tarjeta.
    pub slim: bool,
    /// Con sombra: se lee sobre cualquier fondo.
    pub shadow: bool,
    pub icon: &'static str,
    /// Color propio de su sección de ajustes.
    pub tint: Option<u32>,
    pub pic: Option<Rc<design::Picture>>,
    /// Lado de esa imagen, si no es el normal.
    pub big: i32,
    /// Fila de una tarjeta: si es la primera y si es la última.
    pub joined: Option<(bool, bool)>,
    /// Muestra de color y si es la elegida.
    pub dot: Option<(u32, bool)>,
    /// Miniatura de un tema o de un fondo, si está en uso y su color.
    pub thumb: Option<(Option<Rc<design::Picture>>, bool, u32)>,
    /// Fila de una lista que se desplaza, y si le sigue otra.
    pub flow: bool,
    pub more: bool,
    /// Tirador de esa lista: cuánto se mueve por cada píxel de contenido.
    pub thumbed: f32,
    /// Progreso de una descarga, de 0 a 1.
    pub done: Option<f32>,
    /// Marcador de la sección abierta.
    pub rail: bool,
}
#[derive(Default)]
pub struct Scene {
    pub looks: Looks,
    pub theme: usize,
    pub gaming: bool,
    /// Zona visible de la lista de ajustes y de la columna de secciones.
    pub list: Option<RECT>,
    pub rail: Option<RECT>,
    pub section: usize,
    /// Filas que quedan fuera de la vista.
    pub room: usize,
    /// Alto de cada una.
    pub step: i32,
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
    pub tabs: Tabs,
    pub width: i32,
    pub height: i32,
    pub color: u32,
    pub home: bool,
    pub photo: Option<PathBuf>,
    /// Fondo generado: cuál y con qué color.
    pub scene: Option<(usize, u32)>,
    /// Versión desenfocada del fondo listo.
    frost: RefCell<Option<(scene::Frost, Rc<design::Picture>)>>,
    /// Cristal del panel abierto y su zona.
    pane: Cell<(HBITMAP, i32, i32, i32)>,
    owner: HWND,
    /// Número del fondo elegido, el que está dibujado y lo último que se encargó.
    pub turn: usize,
    drawn: Cell<usize>,
    asked: Cell<(usize, i32, i32)>,
    thumbs: std::collections::HashMap<(usize, u32), Rc<design::Picture>>,
    /// Fondo ya escalado y su tamaño. Solo existe mientras se ve el inicio.
    ready: Cell<(HBITMAP, i32, i32)>,
    pub labels: Vec<Label>,
    pub bg: u32,
}
/// Zona, texto, tamaño, color, fondo y acción.
pub type Label = (RECT, String, i32, u32, u32, Action);
pub type Looks = std::collections::HashMap<usize, Look>;
/// Icono, si suena, si es la abierta y si está dormida.
pub type Tabs = std::collections::HashMap<usize, (Option<Rc<design::Picture>>, bool, bool, bool)>;
thread_local! {pub static SCENE:RefCell<Scene>=RefCell::new(Scene::default());}
pub fn rgb(n: u32) -> u32 {
    (n >> 16) | (n & 0xff00) | ((n & 255) << 16)
}
/// Suavizado en las dos direcciones, sin los bordes de colores de ClearType.
const SMOOTH: u32 = 4;
const CLEAR: u32 = 5;
/// La letra de Windows 11 está pensada para tamaños pequeños. Windows 10 no la trae.
fn modern() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        let dir = std::env::var_os("SystemRoot").map(PathBuf::from);
        dir.is_some_and(|d| d.join("Fonts\\SegUIVar.ttf").is_file())
    })
}
/// Un tamaño negativo pide negrita.
/// Tamaño del reloj fino, que lleva su propia letra.
pub const THIN: i32 = 84;
pub unsafe fn font(size: i32) -> HFONT {
    let (face, weight, quality) = match (lang::target() == "zh-CN", size < 0) {
        (true, true) => ("Microsoft YaHei UI", 850, SMOOTH),
        (true, false) => ("Microsoft YaHei UI", 450, CLEAR),
        (_, true) => ("Segoe UI", 850, SMOOTH),
        _ if size == THIN => ("Segoe UI Light", 300, SMOOTH),
        _ if modern() => ("Segoe UI Variable Text", 400, SMOOTH),
        _ => ("Segoe UI", 450, CLEAR),
    };
    CreateFontW(
        -size.abs(),
        0,
        0,
        0,
        weight,
        (size < -20) as u32,
        0,
        0,
        1,
        0,
        0,
        quality,
        0,
        wide(face).as_ptr(),
    )
}
/// Recorte que termina con la fila que lo pidió.
struct Cut(HDC, i32);
impl Drop for Cut {
    fn drop(&mut self) {
        unsafe { RestoreDC(self.0, self.1) };
    }
}
/// Letras ya creadas, por tamaño. Los iconos van aparte, a partir de `ICONS`.
type Fonts = std::collections::HashMap<i32, HFONT>;
const ICONS: i32 = 1000;
thread_local! {static FONTS: RefCell<(&'static str, Fonts)> = RefCell::default();}
unsafe fn drop_fonts(all: Fonts) {
    for f in all.into_values() {
        DeleteObject(f);
    }
}
/// Se guardan entre un dibujo y el siguiente: crearlas cada vez costaba más que usarlas.
unsafe fn borrow_fonts() -> Fonts {
    let (lang, all) = FONTS.take();
    if lang == lang::target() {
        return all;
    }
    drop_fonts(all);
    Fonts::default()
}
unsafe fn return_fonts(all: Fonts) {
    // Al estirar la ventana cambian los tamaños: que no se acumulen.
    if all.len() > 40 {
        return drop_fonts(all);
    }
    let (_, other) = FONTS.replace((lang::target(), all));
    drop_fonts(other);
}
unsafe fn icons(all: &mut Fonts, size: i32) -> HFONT {
    *all.entry(ICONS + size).or_insert_with(|| glyphs(size))
}
pub unsafe fn glyphs(size: i32) -> HFONT {
    let name = wide("Segoe MDL2 Assets");
    CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, SMOOTH, 0, name.as_ptr())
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
/// Cambia el fondo del inicio. El anterior sigue a la vista hasta que el nuevo está listo.
/// Sin foto ni escena se libera toda su memoria.
pub unsafe fn wallpaper(hwnd: HWND, path: Option<&std::path::Path>, scene: Option<(usize, u32)>) {
    SCENE.with_borrow_mut(|s| {
        s.owner = hwnd;
        s.turn += 1;
        s.photo = path.map(Into::into);
        s.scene = scene;
        if path.is_none() && scene.is_none() {
            s.clear();
            s.thumbs.clear();
            anim::resized();
        }
    });
}
/// El hilo de trabajo ha terminado un fondo.
unsafe fn arrived(hwnd: HWND, done: scene::Done) {
    let (w, h) = done.size;
    let mut old = None;
    let used = SCENE.with_borrow(|s| {
        if s.turn != done.turn || (s.width, s.height) != (w, h) || !s.pictured() {
            s.asked.set((0, 0, 0));
            return false;
        }
        // Al cambiar solo de tamaño no hay nada que fundir.
        if s.drawn.get() != done.turn {
            old = seen(hwnd, rect(0, 0, w, h));
        }
        let bmp = bitmap(&done.pixels, w, h);
        DeleteObject(s.ready.replace((bmp, w, h)).0);
        s.drop_pane();
        let (fw, fh) = done.frost.size;
        s.frost.replace(design::Picture::pixels(&done.frost.pixels, fw, fh).map(|p| (done.frost, p)));
        s.drawn.set(done.turn);
        true
    });
    if used {
        anim::fade(hwnd, vec![(rect(0, 0, w, h), old, 260.)]);
    }
    InvalidateRect(hwnd, null_mut(), 0);
}
/// Imagen en memoria directa: GDI, GDI+ y RIFT trabajan sobre los mismos píxeles sin copiarlos.
#[derive(Clone, Copy)]
pub struct Canvas {
    pub bmp: HBITMAP,
    pub bits: *mut u32,
    pub w: i32,
    pub h: i32,
}
impl Canvas {
    pub unsafe fn new(w: i32, h: i32) -> Self {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        Self { bmp, bits: bits.cast(), w, h }
    }
    pub unsafe fn free(self) {
        DeleteObject(self.bmp);
    }
}
thread_local! {
    /// Memoria del dibujo. Solo se conserva mientras algo se mueve.
    static BUFFER: Cell<Option<Canvas>> = const { Cell::new(None) };
}
/// Nada se mueve: la memoria del dibujo se devuelve.
pub unsafe fn rest() {
    if let Some(c) = BUFFER.take() {
        c.free();
    }
}
unsafe fn buffer(w: i32, h: i32) -> Canvas {
    match BUFFER.take() {
        Some(c) if c.w >= w && c.h >= h => c,
        old => {
            if let Some(c) = old {
                c.free();
            }
            Canvas::new(w, h)
        }
    }
}
/// Fondo que se conserva: lo guarda Windows fuera de la memoria de RIFT.
unsafe fn bitmap(p: &[u32], w: i32, h: i32) -> HBITMAP {
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let screen = GetDC(null_mut());
    let bmp = CreateCompatibleBitmap(screen, w, h);
    SetDIBits(screen, bmp, 0, h as u32, p.as_ptr().cast(), &info, DIB_RGB_COLORS);
    ReleaseDC(null_mut(), screen);
    bmp
}
/// Lo que se ve ahora mismo en una zona de la ventana.
pub unsafe fn seen(hwnd: HWND, r: RECT) -> Option<Canvas> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return None;
    }
    let c = Canvas::new(w, h);
    let dc = GetDC(hwnd);
    let mem = CreateCompatibleDC(dc);
    let old = SelectObject(mem, c.bmp);
    BitBlt(mem, 0, 0, w, h, dc, r.left, r.top, SRCCOPY);
    GdiFlush();
    SelectObject(mem, old);
    DeleteDC(mem);
    ReleaseDC(hwnd, dc);
    Some(c)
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
        if GdipCreateSolidFill(bg, &mut brush) == 0 {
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
pub fn cover(iw: i32, ih: i32, w: i32, h: i32) -> (i32, i32) {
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
    /// Memoria y procesador: el número y, detrás, su gráfica de los últimos minutos. El color avisa si suben.
    unsafe fn meter(
        &self,
        dc: HDC,
        r: RECT,
        g: &[perf::Gauge; 2],
        heat: f32,
        fonts: &mut Fonts,
    ) {
        for (n, (name, value, _, alert)) in g.iter().enumerate() {
            let (at, size) = [(0, 104), (110, 84)][n];
            let cell = rect(r.left + at, r.top, size, r.bottom - r.top);
            let color = [self.color, 0xffb52e, 0xff4a4a][*alert as usize];
            let base = design::mix(design::BARS[self.theme], 0xffffff, 6 + (heat * 7.) as u32);
            design::round(dc, cell, 10., base, None);
            design::spark(dc, cell, &self.samples, n == 0, color);
            let flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
            let small = *fonts.entry(11).or_insert_with(|| font(11));
            let bold = *fonts.entry(-14).or_insert_with(|| font(-14));
            let mut a = rect(cell.left + 9, cell.top, size - 18, cell.bottom - cell.top);
            let old = SelectObject(dc, small);
            SetTextColor(dc, rgb(0xb4b4c0));
            DrawTextW(dc, wide(name).as_ptr(), -1, &mut a, flags);
            SelectObject(dc, bold);
            SetTextColor(dc, rgb(if *alert > 0 { design::mix(color, 0xffffff, 25) } else { 0xffffff }));
            DrawTextW(dc, wide(value).as_ptr(), -1, &mut a, flags | DT_RIGHT);
            SelectObject(dc, old);
        }
    }
    /// Ajuste con icono en una placa de color, explicación y control a la derecha.
    #[allow(clippy::too_many_arguments)]
    unsafe fn setting(
        &self,
        dc: HDC,
        r: &RECT,
        i: usize,
        look: &Look,
        text: &str,
        (bg, heat): (u32, f32),
        fonts: &mut Fonts,
    ) {
        let (_, name, size, fg, _, action) = &self.labels[i];
        let accent = if matches!(action, Action::Clear | Action::ForgetSites | Action::ForgetPasswords) { 0xff5a5a } else { look.tint.unwrap_or(self.color) };
        let side = if look.banner { 40 } else { 32 };
        let mid = (r.top + r.bottom) / 2;
        let mut b = rect(r.left + 12, mid - side / 2, side, side);
        let glow = (heat * 22.) as u32;
        if look.banner && !look.slim {
            // El icono de la sección, enorme y casi transparente, asoma por la derecha.
            let huge = icons(fonts, 92);
            let old = SelectObject(dc, huge);
            let saved = SaveDC(dc);
            IntersectClipRect(dc, r.left, r.top + 1, r.right - 2, r.bottom - 1);
            SetTextColor(dc, rgb(design::mix(design::mix(design::TILE[self.theme], accent, 34), 0xffffff, 7)));
            let mut b = rect(r.right - 112, r.top - 6, 100, 100);
            DrawTextW(dc, wide(look.icon).as_ptr(), -1, &mut b, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_CENTER);
            RestoreDC(dc, saved);
            SelectObject(dc, old);
        }
        if look.pic.is_none() && !look.slim {
            design::shape(dc, b, if look.banner { 13. } else { 10. }, 0xff000000 | design::mix(accent, 0xffffff, 10 + glow / 2), Some(0xff000000 | design::mix(accent, 0x000000, 34 - glow)), None);
        }
        let old = SelectObject(dc, icons(fonts, if look.banner { 20 } else if look.slim { 18 } else { 15 }));
        let flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS;
        // El color se reserva para lo que está activo o bajo el ratón. Borrar va siempre en rojo.
        let quiet = if accent == 0xff5a5a { 0xf07070 } else if let Some(c) = look.tint { design::mix(c, 0xffffff, 22 + glow) } else { design::mix(0xc4c4ce, self.color, (heat * 100.) as u32) };
        SetTextColor(dc, rgb(if look.slim { quiet } else { 0xffffff }));
        if let Some(pic) = &look.pic {
            // El logo propio de un programa va sin placa.
            pic.draw(dc, b.left as f32, b.top as f32, side as f32);
        } else {
            DrawTextW(dc, wide(look.icon).as_ptr(), -1, &mut b, flags | DT_CENTER);
        }
        let mut end = r.right - 14;
        match self.rows.get(&i) {
            Some(Some(settings::Side::Switch(on))) => {
                design::switch(dc, r.right - 50, mid - 9, anim::knob(i, *on), self.color);
                end = r.right - 58;
            }
            Some(Some(settings::Side::Value(v))) if v == "›" => {
                SelectObject(dc, icons(fonts, 11));
                SetTextColor(dc, rgb(design::mix(0x8c8c98, self.color, (heat * 100.) as u32)));
                let mut b = rect(r.right - 30 + (heat * 3.) as i32, r.top, 18, r.bottom - r.top);
                DrawTextW(dc, wide("\u{e76c}").as_ptr(), -1, &mut b, flags | DT_CENTER);
                SelectObject(dc, old);
                end = r.right - 34;
            }
            Some(Some(settings::Side::Value(v))) => {
                // El valor va en una pastilla: se ve que es lo que cambia al pulsar.
                let v = wide(&tr(v));
                let f = *fonts.entry(13).or_insert_with(|| font(13));
                SelectObject(dc, f);
                let mut size = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(dc, v.as_ptr(), v.len() as i32 - 1, &mut size);
                let w = (size.cx + 20).min((r.right - r.left) / 2);
                let mut b = rect(r.right - w - 12, mid - 13, w, 26);
                let live = !matches!(action, Action::NoneOp);
                design::round(dc, b, 13., design::mix(bg, if live && !look.slim { self.color } else { 0xffffff }, if live { 9 + glow / 2 } else { 5 }), None);
                SetTextColor(dc, rgb(if live { 0xf0f0f6 } else { 0xb4b4c0 }));
                b.left += 6;
                b.right -= 6;
                DrawTextW(dc, v.as_ptr(), -1, &mut b, flags | DT_CENTER);
                end = r.right - w - 18;
            }
            Some(Some(settings::Side::Button(room))) => end = r.right - room,
            _ => {}
        }
        let left = if look.banner && look.slim { r.left + 2 } else { r.left + 12 + side + 12 };
        let mut mid = mid;
        if let Some(done) = look.done {
            // El texto sube un poco y deja sitio a la barra.
            mid -= 6;
            let (y, all) = (mid as f32 + 23., (end - left) as f32);
            let track = design::mix(bg, 0xffffff, 12);
            design::form(dc, (left as f32, y, all, 4.), 2., 0xff000000 | track, None, None);
            let part = (all * anim::reach(i, done, 260.)).max(4.);
            design::form(dc, (left as f32, y, part, 4.), 2., 0xff000000 | self.color, None, None);
        }
        let f = *fonts.entry(*size).or_insert_with(|| font(*size));
        SelectObject(dc, f);
        SetTextColor(dc, rgb(*fg));
        let mut b = if look.banner && look.slim { rect(left, mid - 23, end - left, 25) } else { rect(left, mid - 20, end - left, 21) };
        DrawTextW(dc, wide(name).as_ptr(), -1, &mut b, flags);
        let f = *fonts.entry(12).or_insert_with(|| font(12));
        SelectObject(dc, f);
        SetTextColor(dc, rgb(if look.banner && !look.slim { design::mix(accent, 0xffffff, 72) } else { 0xa2a2ae }));
        let mut b = rect(left, mid + if look.banner && look.slim { 4 } else { 1 }, end - left, 17);
        DrawTextW(dc, wide(text).as_ptr(), -1, &mut b, flags);
        SelectObject(dc, old);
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
    pub fn pictured(&self) -> bool {
        self.home && (self.photo.is_some() || self.scene.is_some())
    }
    unsafe fn drop_pane(&self) {
        DeleteObject(self.pane.take().0);
    }
    unsafe fn clear(&self) {
        DeleteObject(self.ready.take().0);
        self.drop_pane();
        self.frost.take();
        self.drawn.set(0);
        self.asked.set((0, 0, 0));
    }
    /// Imagen de una zona de la ventana, sin lo que se mueve en ese momento.
    pub unsafe fn capture(&self, r: RECT) -> Canvas {
        let image = Canvas::new(r.right - r.left, r.bottom - r.top);
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, image.bmp);
        SetViewportOrgEx(dc, -r.left, -r.top, null_mut());
        anim::hold(true);
        self.paint(dc, &r);
        anim::hold(false);
        SelectObject(dc, old);
        DeleteDC(dc);
        image
    }
    /// La marca viaja de una pestaña a otra.
    pub unsafe fn draw_mark(&self, dc: HDC) {
        let by = self.tabs.iter().find(|t| t.1 .2).map_or(0, |t| anim::shift(*t.0));
        if let Some(x) = anim::mark().map(|x| x + by as f32) {
            let small = self.labels.iter().any(|l| matches!(l.5, Select(n) if l.0.top == 4 && l.0.right - l.0.left < 50 && self.tabs.get(&n).is_some_and(|t| t.2)));
            let w = if small { 14. } else { 26. };
            design::form(dc, (x - w / 2., 4., w, 3.), 1.5, 0xff000000 | self.color, None, None);
        }
    }
    /// Fondo del panel abierto: cristal en el inicio y color liso sobre una página.
    pub unsafe fn draw_pane(&self, dc: HDC, r: RECT) {
        let (x, w, h) = (self.body, self.width - self.body, self.height - BAR);
        let frost = self.frost.borrow();
        let Some((frost, _)) = frost.as_ref().filter(|_| self.pictured() && w > 0 && h > 0) else {
            fill(dc, r, design::BARS[self.theme].max(1));
            return;
        };
        if (self.pane.get().1, self.pane.get().2, self.pane.get().3) != (x, w, h) {
            let p = frost.glass((self.width, self.height), rect(x, BAR, w, h), design::BARS[self.theme], 184);
            self.drop_pane();
            self.pane.set((bitmap(&p, w, h), x, w, h));
        }
        let mem = CreateCompatibleDC(dc);
        let old = SelectObject(mem, self.pane.get().0);
        BitBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, mem, r.left - x, r.top - BAR, SRCCOPY);
        SelectObject(mem, old);
        DeleteDC(mem);
        fill(dc, rect(x, BAR, 1, h), design::mix(design::NAV[self.theme], 0xffffff, 12));
    }
    /// Miniatura de un tema (0-3) o de un fondo generado.
    pub unsafe fn thumb(&mut self, kind: usize, accent: u32) -> Option<Rc<design::Picture>> {
        let key = (kind, if kind < scene::FIRST { 0 } else { accent });
        if let Some(p) = self.thumbs.get(&key) {
            return Some(p.clone());
        }
        let photos: [&[u8]; 3] = [
            include_bytes!("../assets/mini0.jpg"),
            include_bytes!("../assets/mini1.jpg"),
            include_bytes!("../assets/mini2.jpg"),
        ];
        let p = if let Some(bytes) = photos.get(kind) {
            design::Picture::stream(windows::Win32::UI::Shell::SHCreateMemStream(Some(bytes))?)?
        } else if kind < scene::FIRST {
            design::Picture::pixels(&[0x0b0b0d; 4], 2, 2)?
        } else {
            design::Picture::pixels(&scene::render(kind - scene::FIRST, 132, 88, accent), 132, 88)?
        };
        // Al probar colores no se acumulan miniaturas.
        if self.thumbs.len() > 40 {
            self.thumbs.clear();
        }
        self.thumbs.insert(key, p.clone());
        Some(p)
    }
    /// Copia el fondo listo. Si falta o ha cambiado, lo encarga y sigue con lo que haya.
    unsafe fn backdrop(&self, dc: HDC, w: i32, h: i32) {
        let (bmp, bw, bh) = self.ready.get();
        let fits = self.drawn.get() == self.turn && (bw, bh) == (w, h);
        let sizing = SIZING.with(Cell::get) && !bmp.is_null();
        if !fits && !sizing && self.asked.get() != (self.turn, w, h) {
            self.asked.set((self.turn, w, h));
            let order = scene::Order {
                turn: self.turn,
                size: (w, h),
                photo: self.photo.clone(),
                view: self.scene,
                bars: [design::BARS[self.theme], design::NAV[self.theme]],
            };
            let hwnd = self.owner as isize;
            let job = std::thread::spawn(move || {
                let done = Box::into_raw(Box::new(order.work()));
                if PostMessageW(hwnd as HWND, ARRIVED, 0, done as isize) == 0 {
                    drop(Box::from_raw(done));
                }
            });
            JOBS.with_borrow_mut(|j| {
                j.retain(|j| !j.is_finished());
                j.push(job);
            });
        }
        if bmp.is_null() {
            return;
        }
        let mem = CreateCompatibleDC(dc);
        let old = SelectObject(mem, bmp);
        if (bw, bh) == (w, h) {
            BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        } else {
            // Vista rápida hasta que llega la de este tamaño.
            SetStretchBltMode(dc, COLORONCOLOR);
            StretchBlt(dc, 0, 0, w, BAR, mem, 0, 0, bw, BAR, SRCCOPY);
            let (x, y) = cover(bw, (bh - BAR).max(1), w, (h - BAR).max(1));
            let (left, top) = ((bw - x) / 2, BAR + (bh - BAR - y) / 2);
            StretchBlt(dc, 0, BAR, w, h - BAR, mem, left, top, x, y, SRCCOPY);
        }
        SelectObject(mem, old);
        DeleteDC(mem);
    }
    /// Dibuja solo lo que toca `clip`: pasar el ratón por un botón no repinta el fondo.
    /// Zonas que cambian respecto a la distribución anterior. Nada si los elementos no son los mismos.
    /// El panel lateral no cuenta: se dibuja aparte.
    pub fn changes(&self, labels: &[Label], tabs: &Tabs, looks: &Looks) -> Option<Vec<RECT>> {
        fn outside(all: &[Label], body: i32) -> Vec<(usize, &Label)> {
            all.iter().enumerate().filter(|(_, l)| l.0.top < BAR || l.0.left < body).collect()
        }
        fn face(looks: &Looks, i: usize) -> Option<(Option<*const design::Picture>, Option<&str>)> {
            looks.get(&i).map(|l| (l.pic.as_ref().map(Rc::as_ptr), l.letter.as_deref()))
        }
        let spot = |r: &RECT| (r.left, r.top, r.right, r.bottom);
        let (old, new) = (outside(labels, self.body), outside(&self.labels, self.body));
        if old.len() != new.len() || tabs.len() != self.tabs.len() {
            return None;
        }
        let mut out = vec![];
        for ((i, a), (j, b)) in old.into_iter().zip(new) {
            if spot(&a.0) != spot(&b.0) || std::mem::discriminant(&a.5) != std::mem::discriminant(&b.5) {
                return None;
            }
            let same = match &b.5 {
                Select(n) => {
                    let tab = |t: &Tabs| t.get(n).map(|t| (t.0.as_ref().map(Rc::as_ptr), t.1, t.2, t.3));
                    // La raya que separa dos pestañas depende de la siguiente.
                    let next = |t: &Tabs| t.get(&(n + 1)).map(|t| t.2);
                    tab(tabs) == tab(&self.tabs) && next(tabs) == next(&self.tabs)
                }
                _ => true,
            };
            if !same || face(looks, i) != face(&self.looks, j) || (&a.1, a.2, a.3, a.4) != (&b.1, b.2, b.3, b.4) {
                // La abierta se une a la barra y sobresale por los lados.
                let tab = matches!(b.5, Select(_)) && b.0.top == 4;
                out.push(if tab { rect(b.0.left - 8, 4, b.0.right - b.0.left + 16, 40) } else { b.0 });
            }
        }
        Some(out)
    }
    pub unsafe fn paint(&self, dc: HDC, clip: &RECT) {
        let bar_only = clip.bottom <= BAR;
        let w = self.width;
        let h = self.height;
        let ground = anim::drawing();
        let flat = if let anim::Ground::Flat(c) = ground { Some(c) } else { None };
        let pictured = self.pictured() && h > BAR && flat.is_none();
        // El fondo listo ya trae la barra: rellenar antes sería dibujar dos veces.
        if let Some(c) = flat {
            fill(dc, *clip, c);
        } else if !pictured || self.ready.get().0.is_null() {
            fill(dc, rect(0, 0, w, h), self.bg);
            fill(dc, rect(0, 0, w, BAR), design::BARS[self.theme]);
            fill(dc, rect(0, 44, w, 52), design::NAV[self.theme]);
        }
        if self.home && !bar_only && !pictured && flat.is_none() {
            design::curves(dc, self.body, h)
        }
        if pictured {
            self.backdrop(dc, w, h);
        }
        let frost = if self.pictured() && h > BAR { self.frost.borrow().as_ref().map(|f| f.1.clone()) } else { None };
        let whole = rect(0, 0, w, h);
        if self.progress > 0 && !self.home {
            let done = self.width as f32 * anim::bar() / 100.;
            fill(dc, rect(0, BAR - 3, done as i32, 3), self.color);
        }
        SetBkMode(dc, TRANSPARENT as _);
        let mut fonts = borrow_fonts();
        let icon_font = icons(&mut fonts, 17);
        let plain = Look::default();
        let labels: &[Label] = if ground == anim::Ground::Bare { &[] } else { &self.labels };
        // La pestaña que se arrastra va encima de las demás.
        let grip = anim::grip();
        let top = |l: &Label| grip.is_some() && l.0.top < 44 && matches!(&l.5, Select(n) | Close(n) if Some(*n) == grip);
        let below = labels.iter().enumerate().filter(|l| !top(l.1));
        for (i, (r, label, size, fg, base, action)) in below.chain(labels.iter().enumerate().filter(|l| top(l.1))) {
            let by = if let (Select(n) | Close(n), true) = (action, r.top < 44) { anim::shift(*n) } else { 0 };
            let look = self.looks.get(&i).unwrap_or(&plain);
            let down = if look.flow {
                anim::rolled()
            } else if look.thumbed > 0. {
                -(anim::rolled() as f32 * look.thumbed).round() as i32
            } else {
                0
            };
            let r = &rect(r.left + by, r.top + down, r.right - r.left, r.bottom - r.top);
            let lifted = grip.is_some() && matches!(action, Select(n) if r.top == 4 && Some(*n) == grip);
            let base = &if lifted && *base == 0 { design::PIN[self.theme] } else { *base };
            let selected =
                matches!(action,Select(n) if r.top==4 &&self.tabs.get(n).is_some_and(|t|t.2));
            let (side, foot) = if selected { (8, 4) } else { (0, 0) };
            if r.left - side >= clip.right
                || r.right + side <= clip.left
                || r.top >= clip.bottom
                || r.bottom + foot <= clip.top
            {
                continue;
            }
            if look.rail {
                let y = r.top as f32 + anim::rail(self.section) * 50.;
                let color = design::mix(design::TILE[self.theme], 0xffffff, 5);
                design::form(dc, (r.left as f32 + 5., y, 44., 44.), 12., 0xff000000 | color, None, None);
                design::form(dc, (r.left as f32, y + 12., 3., 20.), 1.5, 0xff000000 | self.color, None, None);
                continue;
            }
            let mut _cut = None;
            if let (true, Some(l)) = (look.flow, &self.list) {
                if r.bottom <= l.top || r.top >= l.bottom {
                    continue;
                }
                if r.top < l.top || r.bottom > l.bottom {
                    _cut = Some(Cut(dc, SaveDC(dc)));
                    IntersectClipRect(dc, l.left, l.top + 1, l.right, l.bottom - 1);
                }
            }
            let idle = selected || matches!(action, NoneOp | Focus | Search | Chart(_));
            let heat = if idle { 0. } else { anim::heat(i) };
            let over = heat > 0.5;
            let hot = if DOWN.with(Cell::get) == Some(i) {
                0x585860
            } else if matches!(action, Close(_) | Quit) {
                0xc02a36
            } else {
                design::mix(0x46464f, self.color, 10)
            };
            // Sin color propio, el resalte aparece sobre lo que haya detrás.
            let veil = ((heat * 235.) as u32) << 24 | hot;
            let bg = &if *base == 0 || look.tile { *base } else { design::mix(*base, hot, (heat * 100.) as u32) };
            if r.top == 52 && matches!(label.as_str(), "←" | "→" | "↻" | "⌂") {
                navigation_icon(dc, r, label, if over { 0xffffff } else { *fg }, if heat > 0. { veil } else { 0 });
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
            if let Some((pic, on, color)) = &look.thumb {
                let card = rect(r.left, r.top, r.right - r.left, r.bottom - r.top - 20);
                if let Some(pic) = pic {
                    let edge = if *on { 0xff000000 | self.color } else { 0x26ffffff + (((heat * 110.) as u32) << 24) };
                    design::paper(dc, card, 10., pic, card, 0, edge);
                    if *on {
                        let ring = rect(card.left + 1, card.top + 1, card.right - card.left - 2, card.bottom - card.top - 2);
                        design::paper(dc, ring, 9., pic, card, 0, 0xff000000 | self.color);
                    }
                }
                if matches!(action, Set("theme", _)) {
                    design::round(dc, rect(card.left + 7, card.bottom - 9, 16, 3), 1.5, *color, None);
                }
                let f = *fonts.entry(*size).or_insert_with(|| font(*size));
                let old = SelectObject(dc, f);
                SetTextColor(dc, rgb(if *on || over { 0xffffff } else { 0xb8b8c4 }));
                let mut b = rect(r.left - 2, card.bottom + 1, r.right - r.left + 4, 18);
                let flags = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS;
                DrawTextW(dc, wide(label).as_ptr(), -1, &mut b, flags);
                SelectObject(dc, old);
                continue;
            }
            if let (Panel(1), Some(g), true) = (action, &self.gauges, r.top == 5 && r.right - r.left > 100) {
                self.meter(dc, *r, g, heat, &mut fonts);
                continue;
            }
            let shortcut = look.tile;
            if let Some((begins, ends)) = look.joined {
                // Solo se redondean las esquinas exteriores de la tarjeta.
                let saved = SaveDC(dc);
                IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
                let mut whole = *r;
                whole.top -= if begins { 0 } else { 20 };
                whole.bottom += if ends { 0 } else { 20 };
                let solid = if frost.is_some() { 0xb4000000 } else { 0xff000000 };
                design::shape(dc, whole, 14., solid | *bg, None, None);
                RestoreDC(dc, saved);
                if !ends {
                    let line = design::mix(*bg, 0xffffff, 7);
                    let inset = if look.detail.is_some() { 56 } else { 38 };
                    fill(dc, rect(r.left + inset, r.bottom - 1, r.right - r.left - inset - 12, 1), line);
                }
            } else if look.banner && look.slim {
            } else if look.banner {
                let solid = |c| 0xff000000 | c;
                let low = design::mix(design::TILE[self.theme], look.tint.unwrap_or(self.color), 10);
                design::shape(dc, *r, 16., solid(*bg), Some(solid(low)), None);
            } else if look.glass && r.bottom - r.top > 300 {
                self.draw_pane(dc, *r);
            } else if let (true, Some(f)) = (look.glass, &frost) {
                // Cristal esmerilado: el fondo desenfocado, un tinte y un filo de luz.
                {
                    // Los accesos se iluminan con el color de su web, no con el del tema.
                    let own = if shortcut { 0xffffff } else { self.color };
                    let warm = design::mix(0x121217, own, (heat * if shortcut { 6. } else { 22. }) as u32);
                    let light = design::mix(0xffffff, own, (heat * 100.) as u32);
                    let edge = 0x22000000 + (((heat * 120.) as u32) << 24) | light;
                    design::paper(dc, *r, if shortcut { 20. } else { 19. }, f, whole, if shortcut { 0x74000000 } else { 0x8c000000 } | warm, edge);
                }
            } else if selected {
                // La pestaña abierta y la fila de la dirección son una misma pieza.
                let private = !label.is_empty() && *base == 0x46285e;
                let light = if private { 0xa0804cb8 } else { 0x24ffffff };
                let area = rect(r.left, r.top, r.right - r.left, 44 - r.top);
                design::tab(dc, area, frost.as_ref().map(|f| (&**f, whole)), design::NAV[self.theme], light);
            } else if look.flow && look.detail.is_some() {
            } else if *base == 0 && heat > 0. && matches!(action, Select(_)) && r.top == 4 {
                design::shape(dc, *r, 11., ((heat * 26.) as u32) << 24 | 0xffffff, None, None);
            } else if *base == 0 && heat > 0. {
                design::shape(dc, *r, 12., veil, None, None);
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
            if shortcut {
                // Un brillo del color de cada web sube desde abajo al señalarla.
                let tone = look.pic.as_ref().map_or(self.color, |p| if p.3 == 0 { 0xc8c8d4 } else { p.3 });
                let (low, edge) = ((22. + heat * 100.) as u32, (heat * 190.) as u32);
                design::shape(dc, *r, 20., tone, Some(low << 24 | tone), None);
                if edge > 0 {
                    design::rim(dc, *r, 20., edge << 24 | tone);
                }
            }
            if let (false, Select(n)) = (selected, action) {
                let quiet = self.tabs.get(&(n + 1)).is_some_and(|t| !t.2);
                if r.top == 4 && r.right - r.left > 50 && quiet && !over {
                    fill(dc, rect(r.right - 1, 15, 1, 14), 0x3a3a42);
                }
            }
            if let Some(text) = &look.detail {
                let mut face = *bg;
                if look.flow {
                    // La tarjeta está debajo: la fila solo pone su resalte y su raya.
                    face = design::TILE[self.theme];
                    if heat > 0. {
                        let area = rect(r.left + 4, r.top + 4, r.right - r.left - 8, r.bottom - r.top - 8);
                        design::shape(dc, area, 11., ((heat * 22.) as u32) << 24 | 0xffffff, None, None);
                    }
                    if look.more {
                        fill(dc, rect(r.left + 56, r.bottom - 1, r.right - r.left - 68, 1), design::mix(face, 0xffffff, 7));
                    }
                }
                self.setting(dc, r, i, look, text, (face, heat), &mut fonts);
                continue;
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
                // Icono y nombre van centrados juntos, también en las tarjetas bajas.
                let low = r.bottom - r.top < 80;
                let (icon, gap) = if low { (26, 5) } else { (32, 8) };
                let start = r.top + (r.bottom - r.top - icon - gap - 18) / 2;
                let size = icon as f32 + heat * 4.;
                let x = (r.left + r.right) as f32 / 2. - size / 2.;
                let y = start as f32 + (icon as f32 - size) / 2.;
                if let Some(pic) = &look.pic {
                    pic.draw(dc, x, y, size);
                } else {
                    let mut b = rect(x.round() as i32, y.round() as i32, size.round() as i32, size.round() as i32);
                    let tint = design::mix(0x26262e, self.color, if look.letter.is_some() { 45 } else { 0 });
                    design::form(dc, (x, y, size, size), size / 2., 0xff000000 | tint, None, None);
                    let sign = look.letter.as_deref().unwrap_or("\u{e710}");
                    let big = *fonts.entry(-16).or_insert_with(|| font(-16));
                    SelectObject(dc, if look.letter.is_some() { big } else { icon_font });
                    DrawTextW(dc, wide(sign).as_ptr(), -1, &mut b, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    SelectObject(dc, f);
                }
                area.top = start + icon + gap;
                area.bottom = area.top + 18;
                area.left += 3;
                area.right -= 3;
            }
            if let Select(n) = action {
                if r.top == 4 && r.right - r.left < 50 {
                    if let Some((Some(pic), _, _, asleep)) = self.tabs.get(n) {
                        let (x, y) = ((r.left + 9) as f32, (r.top + 9) as f32);
                        if *asleep { pic.faded(dc, x, y, 18.) } else { pic.draw(dc, x, y, 18.) }
                        SelectObject(dc, old);
                        continue;
                    }
                } else if r.top == 4 {
                    align = DT_LEFT;
                    area.left += 10;
                    area.right -= 28;
                    if let Some((pic, audio, _, asleep)) = self.tabs.get(n) {
                        let (x, y) = (area.left as f32, (r.top + 10) as f32);
                        if let Some(pic) = pic {
                            if *asleep { pic.faded(dc, x, y, 16.) } else { pic.draw(dc, x, y, 16.) }
                            area.left += 23;
                        } else if let Some(letter) = &look.letter {
                            let back = design::mix(design::TILE[self.theme], 0xffffff, if *asleep { 4 } else { 14 });
                            design::form(dc, (x, y, 16., 16.), 5., 0xff000000 | back, None, None);
                            let tiny = *fonts.entry(-10).or_insert_with(|| font(-10));
                            SelectObject(dc, tiny);
                            let mut b = rect(area.left, r.top + 10, 16, 16);
                            DrawTextW(dc, wide(letter).as_ptr(), -1, &mut b, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                            SelectObject(dc, f);
                            area.left += 23;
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
            if let Some(pic) = look.pic.as_ref().filter(|_| !shortcut) {
                let side = if look.big > 0 { look.big } else { 16 };
                pic.draw(dc, (r.left + 11) as f32, ((r.top + r.bottom - side) / 2) as f32, side as f32);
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
                        design::switch(dc, r.right - 47, (r.top + r.bottom) / 2 - 9, anim::knob(i, *on), self.color);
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
                    _ => {}
                }
            }
            if look.shadow {
                design::shadow(dc, label, area);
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
        if clip.top < 44 && !anim::held() {
            self.draw_mark(dc);
        }
        return_fonts(fonts);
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
            for kind in [pop::LIST, pop::TOAST, pop::TIP, pop::CARD] {
                pop::hide(kind);
            }
            queue(Unlist);
            DefWindowProcW(hwnd, msg, wp, lp)
        }
 WM_ACTIVATE => {
            if let Some(s) = pop::late() {
                queue(Notice(s));
            }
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
                let image = buffer(w, h);
                let old = SelectObject(buf, image.bmp);
                SetViewportOrgEx(buf, -r.left, -r.top, null_mut());
                if !anim::replay(buf, r, s, &image) {
                    s.paint(buf, r);
                }
                SetViewportOrgEx(buf, 0, 0, null_mut());
                BitBlt(dc, r.left, r.top, w, h, buf, 0, 0, SRCCOPY);
                SelectObject(buf, old);
                if anim::busy() || SIZING.with(Cell::get) {
                    BUFFER.set(Some(image));
                } else {
                    image.free();
                }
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
            for kind in [pop::LIST, pop::TOAST, pop::TIP, pop::CARD] {
                pop::hide(kind);
            }
            queue(Unlist);
            SIZING.with(|v| v.set(msg == WM_ENTERSIZEMOVE));
            InvalidateRect(hwnd, null_mut(), 0);
            0
        }
        WM_MOUSEWHEEL => {
            // Una muesca son tres filas. Los paneles táctiles mandan trozos pequeños que se suman.
            let turn = WHEEL.get() - (wp >> 16) as i16 as i32;
            WHEEL.set(turn % 40);
            if turn / 40 != 0 {
                queue(Scroll(turn / 40));
            }
            0
        }
        WM_RBUTTONUP => {
            if let Some(i) = hit(lp as i16 as i32, (lp >> 16) as i16 as i32) {
                SCENE.with_borrow(|s| {
                    if let Some(n) = s.looks.get(&i).and_then(|l| l.site) {
                        queue(SiteMenu(n));
                    }
                    if let GroupFold(n) = s.labels[i].5 {
                        queue(GroupMenu(n));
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
        // Botón central: cierra la pestaña o abre el acceso en otra.
        WM_MBUTTONUP => {
            if let Some(i) = hit(lp as i16 as i32, (lp >> 16) as i16 as i32) {
                SCENE.with_borrow(|s| match &s.labels[i].5 {
                    Select(n) | Close(n) if s.labels[i].0.top < 44 => queue(Close(*n)),
                    Go(u) => queue(Open(address(u))),
                    _ => {}
                });
            }
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let index = hit(lp as i16 as i32, (lp >> 16) as i16 as i32);
            if msg == WM_MOUSEMOVE && drag(hwnd, lp as i16 as i32) {
                return 0;
            }
            hover(hwnd, index);
            if index.is_some() {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                let mut track = TRACKMOUSEEVENT {cbSize:size_of::<TRACKMOUSEEVENT>() as u32,dwFlags:TME_LEAVE,hwndTrack:hwnd,dwHoverTime:0};
// La variante de prueba simula el ratón: el de verdad está en otro sitio.
                if !cfg!(feature = "probe") {
                    TrackMouseEvent(&mut track);
                }
            }
            if msg != WM_MOUSEMOVE {
                KillTimer(hwnd, HOVER);
                pop::hide(pop::TIP);
                pop::hide(pop::CARD);
            }
            if msg == WM_LBUTTONDOWN && index.is_some() {
                let x = lp as i16 as i32;
                let tab = SCENE.with_borrow(|s| index.and_then(|i| Some((tab_at(&s.labels[i])?, s.labels[i].0.left))));
                PRESS.set(tab.map(|(n, left)| Press { n, x, left, live: false, wait: false }));
                DOWN.with(|v| v.set(index));
                SetCapture(hwnd);
            }
            if msg == WM_LBUTTONUP {
                let down = DOWN.with(|v| v.take());
                let moved = let_go(hwnd);
                ReleaseCapture();
                if down == index && !moved {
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
        0x02A3 /* WM_MOUSELEAVE */ => {hover(hwnd,None);0}
        WM_CAPTURECHANGED => {
            let_go(hwnd);
            DOWN.with(|v| v.set(None));
            0
        }
        WM_COPYDATA => system::receive(lp) as isize,
        WM_CLOSE => {
            queue(Action::Quit);
            0
        }
        ARRIVED => {
            arrived(hwnd, *Box::from_raw(lp as *mut scene::Done));
            0
        }
        SHOT => {
            let (id, w, h, p) = *Box::from_raw(lp as *mut Shot);
            if let Some(pic) = design::Picture::pixels(&p, w, h) {
                queue(Action::Shot(id, pic));
            }
            0
        }
        shots::TAKEN => {
            queue(Action::Taken(Rc::new(*Box::from_raw(lp as *mut shots::Taken))));
            0
        }
        TONE => {
            queue(Action::Tone(wp, (lp > 0).then_some(lp as u32 & 0xffffff)));
            0
        }
        anim::FRAME => {
            anim::tick(hwnd);
            0
        }
        // Solo en la variante de prueba: elige lo que ofrecen los menús, que no se pueden pulsar desde fuera.
        #[cfg(feature = "probe")]
        0x805A => {
            queue(match wp {
                1 => ZoomTo(lp as usize),
                2 => Zoom(lp as i32),
                3 => GroupNew(lp as usize),
                4 => GroupAdd(lp as usize & 0xff, lp as usize >> 8),
                5 => GroupOut(lp as usize),
                6 => GroupTint(lp as usize & 0xff, lp as usize >> 8),
                7 => GroupFree(lp as usize),
                8 => GroupClose(lp as usize),
                9 => GroupMenu(lp as usize),
                10 => TabMenu(lp as usize),
                11 => Peek(lp as usize),
                12 => Snap,
                13 => Select(lp as usize),
                15 => ForgetSites,
                16 => Game,
                17 => Capture(lp & 1 != 0, lp & 2 != 0),
                18 => Toggle("match"),
                19 => Set("clock", lp as usize),
                20 => Set("theme", lp as usize),
                21 => Set("wall", lp as usize),
                14 => Open(format!("http://localhost:{lp}/hola")),
                _ => NoneOp,
            });
            0
        }
        WM_TIMER if wp == 78 => {
            queue(Action::Watch);
            0
        }
        WM_TIMER if wp == HOVER => {
            KillTimer(hwnd, HOVER);
            if !dragging() {
                show_tip(hwnd);
            }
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
#[test]
fn only_changes_are_drawn() {
    let mut s = Scene::default();
    s.add(rect(0, 4, 90, 36), "Uno", 14, 1, 0, Select(0));
    s.add(rect(90, 4, 90, 36), "Dos", 14, 1, 0, Select(1));
    let (old, tabs) = (s.labels.clone(), s.tabs.clone());
    assert!(s.changes(&old, &tabs, &Looks::new()).unwrap().is_empty());
    s.labels[1].1 = "Tres".into();
    let zones = s.changes(&old, &tabs, &Looks::new()).unwrap();
    // Con margen para las curvas que unen la abierta a la barra.
    assert!(zones.len() == 1 && zones[0].left == 82 && zones[0].right == 188);
    s.labels[0].0.right += 1;
    assert!(s.changes(&old, &tabs, &Looks::new()).is_none());
    s.labels.pop();
    assert!(s.changes(&old, &tabs, &Looks::new()).is_none());
}
#[test]
fn panels_are_apart() {
    let mut s = Scene { body: 500, ..Default::default() };
    s.add(rect(0, 200, 90, 36), "Inicio", 14, 1, 0, Home);
    let old = s.labels.clone();
    s.add(rect(520, 200, 90, 36), "Fila del panel", 14, 1, 0, Help);
    assert!(s.changes(&old, &Tabs::new(), &Looks::new()).unwrap().is_empty());
}
