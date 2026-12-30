#![windows_subsystem = "windows"]
mod anim;
mod ask;
mod block;
mod design;
mod down;
mod engine;
mod hello;
mod import;
mod install;
mod lang;
mod scene;
mod safe;
mod seek;
mod system;
mod update;
mod mini;
mod perf;
mod pop;
mod session;
mod settings;
mod setup;
mod shots;
mod stage;
mod tabs;
mod sites;
mod ui;
use raw_window_handle::*;
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    fs,
    mem::size_of,
    path::PathBuf,
    ptr::null_mut,
    rc::Rc,
    time::Instant,
};
use lang::tr;
use ui::*;
use wry::{MemoryUsageLevel, WebViewBuilderExtWindows, WebViewExtWindows};
/// La variante de prueba abre el puerto de depuración. Nunca se distribuye.
#[cfg(feature = "probe")]
const BROWSER_ARGS: &str = "--enable-low-end-device-mode --js-flags=--optimize-for-size --remote-debugging-port=9333 --mute-audio";
#[cfg(not(feature = "probe"))]
const BROWSER_ARGS: &str = "--enable-low-end-device-mode --js-flags=--optimize-for-size";
fn bench() -> bool {
    static MODE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| std::env::args().any(|a| a == "--bench" || a == "--base"))
}
fn base() -> bool {
    std::env::args().any(|a| a == "--base")
}
use url::Url;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use wry::{WebContext, WebView, WebViewBuilder};
use Action::*;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
struct Window(HWND);
impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let raw = Win32WindowHandle::new(std::num::NonZeroIsize::new(self.0 as _).unwrap());
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(raw)) })
    }
}
#[derive(Clone)]
enum Action {
    NoneOp,
    Quit,
    Layout,
    Tick,
    New,
    Close(usize),
    Select(usize),
    Go(String),
    Back,
    Forward,
    Reload,
    Home,
    Focus,
    Submit,
    Search,
    Pin,
    Game,
    Protect,
    Settings,
    Section(usize),
    Toggle(&'static str),
    Set(&'static str, usize),
    Favorite,
    Library(bool),
    Clear,
    Downloads,
    /// Es probable que se abra una web: el motor empieza a prepararse.
    Warm,
    /// Se ha abierto RIFT otra vez: se enseña esta ventana.
    Raise,
    Changed(usize),
    Title(usize, String),
    Open(String),
    Paused(usize, bool),
    AllTabs,
    Help,
    Verify,
    VideoFull(usize, bool),
    /// F11: la página ocupa todo el monitor.
    Wide,
    /// Ventana que abre una página, todavía conectada con ella.
    Popup(usize, String, Rc<engine::Popup>),
    /// La propia página pide cerrarse.
    Shut(usize),
    /// El motor web se ha cerrado: las páginas se vuelven a cargar.
    Crashed,
    Minimize,
    Maximize,
    Choose,
    Panel(u8),
    Clock,
    Chart(bool),
    Suspend,
    Typed(usize),
    Dismiss,
    Audio(usize, bool),
    Favicon(usize, Option<Rc<design::Picture>>),
    Float,
    Dock,
    Download(usize, bool),
    /// Una página pide descargar varios archivos.
    Permit(Rc<engine::Permit>),
    /// Revisa las descargas en curso.
    Watch,
    /// Una descarga espera a que se decida si se conserva.
    Held(usize),
    Hibernate,
    Boost,
    Vault,
    VaultStore,
    VaultOpen(usize),
    VaultDrop(usize),
    Ghost,
    Alpha(i32),
    Loading(usize, u8),
    TabMenu(usize),
    FixTab(usize),
    Accent,
    Scroll(i32),
    /// Cierra la lista de sugerencias sin tocar lo demás.
    Unlist,
    Notice(String),
    /// Lleva una pestaña a la versión segura o limpia de lo que iba a abrir.
    Reroute(usize, String),
    Progress,
    DownOpen(usize),
    DownFolder(usize),
    DownCancel(usize),
    DownDrop(usize),
    DownClear,
    OwnList,
    Translate(usize),
    Languages,
    /// Enlace que una página abre en otra pestaña.
    Link(usize, String),
    /// Enlace que llega de otro programa.
    External(String),
    /// Más grande, más pequeño o a su tamaño (0).
    Zoom(i32),
    /// Tamaño fijo, elegido en el menú.
    ZoomTo(usize),
    ZoomMenu,
    /// Una página ha cambiado de tamaño.
    Zoomed(usize, usize),
    ForgetPasswords,
    ForgetSites,
    DownPlace,
    /// De un sitio a otro de la barra.
    TabMove(usize, usize),
    Snap,
    Peek(usize),
    Shot(usize, Rc<design::Picture>),
    GroupNew(usize),
    /// Pestaña y otra que ya está en el grupo.
    GroupAdd(usize, usize),
    GroupOut(usize),
    GroupFold(usize),
    GroupMenu(usize),
    GroupName(usize),
    GroupTint(usize, usize),
    GroupFree(usize),
    GroupClose(usize),
    NewPrivate,
    NewMenu,
    Reopen,
    Engines,
    ImportMenu,
    Import(PathBuf),
    MakeDefault,
    Install,
    WebMenu(Rc<engine::PageMenu>),
    CaptureMenu,
    /// Página entera, y si va al portapapeles.
    Capture(bool, bool),
    Taken(Rc<shots::Taken>),
    /// Color del fondo que se pidió con ese número.
    Tone(usize, Option<u32>),
    SiteNew,
    SiteTab(usize),
    SiteMenu(usize),
    SiteMove(usize, bool),
    SiteName(usize),
    SiteDrop(usize),
    SiteReset,
}
thread_local! {static QUEUE:RefCell<std::collections::VecDeque<Action>>=RefCell::default();}
thread_local! {
    /// Disponible solo mientras se reparte un mensaje, cuando nadie más usa la aplicación.
    static APP: Cell<*const App> = const { Cell::new(null_mut()) };
}
fn queue(a: Action) {
    let first = QUEUE.with_borrow_mut(|q| {
        q.push_back(a);
        q.len() == 1
    });
    if first {
        // Despierta el bucle: un mensaje enviado, no publicado, no lo haría avanzar.
        unsafe {
            PostThreadMessageW(
                windows_sys::Win32::System::Threading::GetCurrentThreadId(),
                WM_NULL,
                0,
                0,
            );
        }
    }
}
/// Mientras se arrastra un borde, Windows retiene el bucle principal y la cola no avanza.
unsafe fn live_layout() -> bool {
    let app = APP.with(Cell::get);
    if !app.is_null() {
        (*app).layout();
    }
    !app.is_null()
}
fn host(url: &str) -> Option<String> {
    Url::parse(url).ok()?.host_str().map(String::from)
}
/// Tamaño siguiente al actual, con los mismos pasos que otros navegadores.
fn zoom_step(now: usize, up: bool) -> usize {
    const ALL: [usize; 17] = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500];
    let next = if up { ALL.iter().find(|n| **n > now) } else { ALL.iter().rev().find(|n| **n < now) };
    *next.unwrap_or(&now)
}
#[test]
fn zoom_steps() {
    assert_eq!((zoom_step(100, true), zoom_step(100, false)), (110, 90));
    assert_eq!((zoom_step(500, true), zoom_step(25, false)), (500, 25));
    assert_eq!((zoom_step(95, true), zoom_step(95, false)), (100, 90));
    assert_eq!(host("https://a.es/b?c").as_deref(), Some("a.es"));
}
const PREVIOUS: usize = usize::MAX - 1;
const LAST: usize = usize::MAX - 2;
/// Pestaña a la que lleva `Select`.
fn target(n: usize, now: usize, count: usize) -> usize {
    match n {
        usize::MAX => (now + 1) % count,
        PREVIOUS => (now + count - 1) % count,
        n => n.min(count - 1),
    }
}
#[test]
fn tab_shortcuts() {
    assert_eq!(target(usize::MAX, 2, 3), 0);
    assert_eq!(target(PREVIOUS, 0, 3), 2);
    assert_eq!(target(LAST, 0, 3), 2);
    assert_eq!(target(7, 0, 3), 2);
}
unsafe fn shortcut(key: u32) -> Option<Action> {
    match key {
        116 => return Some(Reload),
        122 => return Some(Wide),
        _ => {}
    }
    if GetKeyState(VK_CONTROL as _) < 0 && GetKeyState(VK_MENU as _) >= 0 {
        let shift = GetKeyState(VK_SHIFT as _) < 0;
        return Some(match key {
            84 if shift => Reopen,
            78 if shift => NewPrivate,
            83 if shift => CaptureMenu,
            84 => New,
            87 => Close(usize::MAX),
            76 => Focus,
            68 => Favorite,
            72 => Library(false),
            74 => Downloads,
            66 => Library(true),
            82 => Reload,
            9 if shift => Select(PREVIOUS),
            9 => Select(usize::MAX),
            49..=56 => Select(key as usize - 49),
            57 => Select(LAST),
            188 => Settings,
            107 | 187 => Zoom(1),
            109 | 189 => Zoom(-1),
            48 | 96 => Zoom(0),
            _ => return None,
        });
    }
    None
}
#[derive(Default)]
struct Tab {
    audio: bool,
    icon: Option<Rc<design::Picture>>,
    url: String,
    title: String,
    id: usize,
    view: Option<Rc<WebView>>,
    protected: bool,
    sleep: u8,
    hidden: Option<Instant>,
    downloads: usize,
    fixed: bool,
    loading: u8,
    /// Pestaña desde la que se abrió: al cerrar esta se vuelve a ella.
    opener: usize,
    /// Sin historial, sesión guardada ni cookies en disco.
    private: bool,
    group: Option<Rc<tabs::Group>>,
    /// Imagen pequeña de la página y cuándo se tomó.
    shot: Option<(Rc<design::Picture>, Instant)>,
}
struct App {
    /// De dónde viene cada pestaña tras cambiar el orden: así se deslizan hasta su sitio.
    slide: Cell<Option<Vec<usize>>>,
    /// Primera pestaña a la vista cuando no caben todas.
    first: Cell<usize>,
    panel: u8,
    query: String,
    searching: bool,
    mini: Option<mini::Mini>,
    win: Window,
    edit: HWND,
    search: HWND,
    tabs: Vec<Tab>,
    active: usize,
    next: usize,
    ctx: WebContext,
    root: PathBuf,
    config: Value,
    filter: Rc<engine::Filter>,
    meter: perf::Meter,
    /// Las pestañas están en silencio por la partida.
    hushed: bool,
    manual: bool,
    pinned: bool,
    extra: Vec<String>,
    last_url: String,
    smoke: bool,
    lock: Option<fs::File>,
    session: String,
    slow: bool,
    scroll: Cell<usize>,
    section: Cell<usize>,
    /// Historial o títulos todavía sin guardar. Van a disco cada pocos segundos, no a cada paso.
    dirty: Cell<bool>,
    /// Desde cuándo espera la interfaz por un aviso de una página.
    stale: Option<Instant>,
    /// Cuántos colores de fondo se han pedido: solo vale el último.
    toned: usize,
    /// Última distribución dibujada: ancho, alto, tema, borde del panel, fondo y si hay página.
    shown: Cell<(i32, i32, usize, i32, usize, bool)>,
    warm: Option<(Instant, Rc<RefCell<engine::Warm>>)>,
    /// Fijo hasta cerrar: WebView2 exige que todas las pestañas compartan opciones.
    args: String,
    /// Pestañas cerradas en esta sesión, solo en memoria.
    /// Pestañas cerradas cuya descarga no ha terminado.
    leaving: Vec<Tab>,
    closed: Vec<(String, String)>,
    /// Versión nueva ya comprobada, con su huella.
    ready: Option<(String, String)>,
    asked: Option<Instant>,
    /// Aviso sobre versiones pendiente de enseñar.
    news: Option<String>,
    full: Option<Full>,
    popup: Option<Rc<engine::Popup>>,
}
/// Página a pantalla completa y dónde estaba la ventana.
struct Full {
    id: usize,
    place: WINDOWPLACEMENT,
    /// La pidió la página, y no F11: termina cuando ella lo diga.
    page: bool,
}
fn should_sleep(protected: bool, seconds: u64, minutes: u64, gaming: bool, pressure: bool) -> bool {
    !protected
        && (gaming || (minutes > 0 && (seconds >= minutes * 60 || pressure && seconds >= 30)))
}
fn entries(c: &Value, key: &str) -> Vec<String> {
    c[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(String::from))
        .collect()
}
fn remember(c: &mut Value, key: &str, url: &str, toggle: bool) {
    let mut list = entries(c, key);
    let exists = list.iter().any(|u| u == url);
    list.retain(|u| u != url);
    if !toggle || !exists {
        list.insert(0, url.into())
    }
    if !toggle {
        list.truncate(200)
    }
    c[key] = json!(list);
}
impl App {
    fn alpha(&self) -> usize {
        match self.num("alpha") {
            0 => 100,
            n => n.clamp(20, 100),
        }
    }
    fn on(&self, k: &str) -> bool {
        self.config[k].as_bool().unwrap_or(false)
    }
    fn num(&self, k: &str) -> usize {
        self.config[k].as_u64().unwrap_or_default() as usize
    }
    fn gaming(&self) -> bool {
        self.manual || self.on("auto") && self.meter.playing
    }
    /// Windows coloca encima de todo lo que se acaba de mostrar: solo se hace si RIFT está en uso.
    unsafe fn in_front(&self) -> bool {
        self.smoke || cfg!(feature = "probe") || GetForegroundWindow() == self.win.0
    }
    /// Aviso breve dentro de la ventana. Desaparece solo. Con otra aplicación delante, espera a volver.
    unsafe fn notify(&self, s: &str) {
        let hwnd = self.win.0;
        if self.in_front() && IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
            pop::toast(hwnd, s);
        } else {
            pop::later(s);
        }
    }
    /// Mensaje que espera respuesta: errores graves y la ayuda.
    unsafe fn alert(&self, s: &str) {
        ask::tell(self.win.0, s);
    }
    /// Un corte de luz deja el archivo anterior o el nuevo, nunca uno a medias.
    fn store(&self) -> bool {
        use std::io::Write;
        let tmp = self.root.join("state.tmp");
        let good = fs::File::create(&tmp)
            .and_then(|mut f| {
                f.write_all(self.config.to_string().as_bytes())?;
                f.sync_all()
            })
            .and_then(|_| fs::rename(tmp, self.root.join("state.json")))
            .is_ok();
        self.dirty.set(!good);
        good
    }
    /// Guarda lo pendiente. Si el disco falla no interrumpe: se reintenta después.
    fn settle(&mut self) {
        self.keep_downloads();
        if self.dirty.get() {
            self.store();
        }
        self.remember_session();
    }
    unsafe fn save(&self) -> bool {
        if !self.store() {
            self.alert("No se pudieron guardar los cambios.");
            return false;
        }
        true
    }
    /// La lista de descargas sigue la misma regla que el historial.
    fn keep_downloads(&mut self) {
        let list = if self.on("record") { down::dump() } else { json!([]) };
        let same = self.config["downs"] == list || self.config["downs"].is_null() && list == json!([]);
        if !same && !self.smoke {
            self.config["downs"] = list;
            self.dirty.set(true);
        }
    }
    /// Cada web conserva su tamaño. A tamaño normal no se guarda nada.
    fn keep_zoom(&mut self, url: &str, n: usize, private: bool) {
        let Some(host) = host(url).filter(|_| !private && self.zoom_of(url) != n) else {
            return;
        };
        if !self.config["zoom"].is_object() {
            self.config["zoom"] = json!({});
        }
        if let Some(map) = self.config["zoom"].as_object_mut() {
            if n == 100 {
                map.remove(&host);
            } else {
                map.insert(host, json!(n));
            }
        }
        self.dirty.set(true);
    }
    fn zoom_of(&self, url: &str) -> usize {
        host(url).and_then(|h| self.config["zoom"][h].as_u64()).map_or(100, |n| n.clamp(25, 500) as usize)
    }
    unsafe fn apply_zoom(&self, t: &Tab) {
        let Some(v) = &t.view else { return };
        let want = self.zoom_of(&v.url().unwrap_or_default());
        if !t.private && engine::zoom(v) != want {
            let _ = v.zoom(want as f64 / 100.);
        }
    }
    /// Los títulos hacen legibles las sugerencias. Solo se guardan con el historial activado.
    unsafe fn keep_title(&mut self, id: usize) {
        if !self.on("record") || self.smoke {
            return;
        }
        let Some(t) = self.tabs.iter().find(|t| t.id == id && !t.private) else {
            return;
        };
        let url = t.view.as_ref().and_then(|v| v.url().ok());
        let Some(url) = url.filter(|u| allowed(u) && !t.title.is_empty()) else {
            return;
        };
        if self.config["titles"][&url] == t.title.as_str() {
            return;
        }
        let title = json!(t.title);
        let known: std::collections::HashSet<_> = entries(&self.config, "history")
            .into_iter()
            .chain(entries(&self.config, "favorites"))
            .chain([url.clone()])
            .collect();
        if !self.config["titles"].is_object() {
            self.config["titles"] = json!({});
        }
        if let Some(map) = self.config["titles"].as_object_mut() {
            map.retain(|u, _| known.contains(u));
            // Muchas páginas cambian su título sin parar: a disco solo va el primero.
            if map.insert(url, title).is_none() {
                self.dirty.set(true);
            }
        }
    }
    unsafe fn background(&self) {
        let (path, view) = self.scenery();
        let color = self.accent();
        wallpaper(self.win.0, path.as_deref(), view.map(|v| (v, color)));
    }
    fn clock(&self) -> &'static str {
        design::CLOCKS[self.num("clock").min(design::CLOCKS.len() - 1)]
    }
    /// Con «Color según el fondo», pide el de la foto actual. Un fondo dibujado ya usa el del tema.
    unsafe fn match_color(&mut self) {
        if !self.on("match") {
            return;
        }
        let Some(path) = self.scenery().0 else {
            self.config["accent"] = Value::Null;
            return;
        };
        self.toned += 1;
        let (turn, hwnd) = (self.toned, self.win.0 as isize);
        let job = std::thread::spawn(move || {
            let small = fs::read(path).ok().and_then(|b| design::Picture::shrink(&b, 96, 400));
            let c = small.and_then(|(_, p)| design::dominant(&p)).map_or(0, |c| c as isize | 1 << 24);
            PostMessageW(hwnd as HWND, ui::TONE, turn, c);
        });
        ui::JOBS.with_borrow_mut(|j| {
            j.retain(|j| !j.is_finished());
            j.push(job);
        });
    }
    /// Activa el color del fondo y recuerda el que había, o lo devuelve.
    unsafe fn set_match(&mut self, on: bool) {
        if on && !self.on("match") {
            self.config["accent_own"] = self.config["accent"].clone();
        } else if !on && self.on("match") {
            self.config["accent"] = self.config["accent_own"].take();
        }
        self.config["match"] = json!(on);
        self.match_color();
    }
    /// Foto o fondo dibujado que toca ahora.
    fn scenery(&self) -> (Option<PathBuf>, Option<usize>) {
        let theme = self.num("theme").min(design::LAST);
        let photo = |theme| match theme {
            1 => Some(self.root.join("design05/phantom.png")),
            2 => Some(self.root.join("design05/ice.png")),
            3 => None,
            _ => Some(self.root.join("montana.png")),
        };
        let own = |path: Option<PathBuf>| path.filter(|p| p.exists());
        let (path, view) = match self.num("wall") {
            n if n >= scene::FIRST => (None, Some((n - scene::FIRST).min(scene::NAMES.len() - 1))),
            // Antes dejaba el fondo en negro liso.
            1 => (None, Some(0)),
            3 => (own(self.config["picture"].as_str().map(PathBuf::from)), None),
            2 => (own(Some(self.root.join("fondo.png"))), None),
            _ => (None, None),
        };
        // Sin elección propia, o si su imagen ya no existe, manda el tema.
        match (path, view, design::VIEW[theme]) {
            (None, None, Some(v)) => (None, Some(v)),
            (None, None, None) => (photo(theme), None),
            other => (other.0, other.1),
        }
    }
    fn accent(&self) -> u32 {
        let theme = self.num("theme").min(design::LAST);
        self.config["accent"].as_u64().map_or(design::ACCENTS[theme], |c| c as u32 & 0xffffff)
    }
    unsafe fn enter_full(&mut self, page: bool) {
        let t = &self.tabs[self.active];
        if self.full.is_some() || t.view.is_none() {
            return;
        }
        let hwnd = self.win.0;
        let mut place = WINDOWPLACEMENT::default();
        place.length = size_of::<WINDOWPLACEMENT>() as _;
        GetWindowPlacement(hwnd, &mut place);
        self.full = Some(Full { id: t.id, place, page });
        let mut m = MONITORINFO::default();
        m.cbSize = size_of::<MONITORINFO>() as _;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
        let style = GetWindowLongW(hwnd, GWL_STYLE);
        SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_MAXIMIZE as i32));
        design::square(hwnd, true);
        let r = m.rcMonitor;
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
    }
    unsafe fn leave_full(&mut self) {
        let Some(f) = self.full.take() else { return };
        let hwnd = self.win.0;
        if let Some(v) = self.tabs.iter().find(|t| t.id == f.id).and_then(|t| t.view.as_ref()) {
            let _ = v.evaluate_script(
                "if(document.fullscreenElement)document.exitFullscreen().catch(()=>{})",
            );
        }
        design::square(hwnd, false);
        if IsIconic(hwnd) == 0 {
            SetWindowPlacement(hwnd, &f.place);
        }
    }
    unsafe fn layout(&self) {
        let mut r = RECT::default();
        GetClientRect(self.win.0, &mut r);
        let (w, h) = (r.right, r.bottom);
        if w < 1 || h < 1 {
            return;
        }
        let t = &self.tabs[self.active];
        if let (Some(_), Some(v)) = (&self.full, &t.view) {
            for f in [self.edit, self.search] {
                ShowWindow(f, SW_HIDE);
            }
            for kind in [pop::LIST, pop::TIP] {
                pop::hide(kind);
            }
            self.shown.take();
            let _ = v.set_bounds(wry::Rect {
                position: wry::dpi::PhysicalPosition::new(0, 0).into(),
                size: wry::dpi::PhysicalSize::new(w as u32, h as u32).into(),
            });
            return;
        }
        if self.panel == 4 {
            down::logos();
        }
        ShowWindow(self.edit, SW_SHOWNA);
        let home = t.view.is_none();
        if SCENE.with_borrow(|s| s.home) != home {
            if home && self.mini.is_none() {
                self.background()
            } else {
                wallpaper(self.win.0, None, None)
            }
        }
        let theme = self.num("theme").min(design::LAST);
        let color = self.accent();
        let white = 0xf5f6fa;
        let muted = 0xbebec9;
        let dark = 0x101012;
        let video = engine::watch(&t.url);
        let floating = self.mini.is_some();
        let right = if home {
            126
        } else {
            205
        } + if video && w >= 930 { 78 } else { 0 }
            + if video || floating { 76 } else { 0 };
        let addr = w - 168 - right;
        let body = w - match self.panel {
            0 => 0,
            3 => (w * 35 / 100).clamp(340, 440),
            4 => 330,
            _ => 292,
        };
        // Antes de mover nada se guarda lo que se ve, para fundirlo con lo nuevo.
        let was = SCENE.with_borrow(|s| (s.width, s.height, s.body, s.home));
        let same = (was.0, was.1) == (w, h);
        if !same {
            anim::resized();
        }
        let smooth = same && !self.gaming() && anim::allowed();
        let bar = if smooth { ui::seen(self.win.0, rect(0, 0, w, BAR)) } else { None };
        let view = rect(0, BAR, w, h - BAR);
        let old = if smooth && home && was.3 && was.2 != body { ui::seen(self.win.0, view) } else { None };
        let zoom = t.view.as_ref().map_or(100, |v| engine::zoom(v));
        let pill = if zoom == 100 { 0 } else { 60 };
        MoveWindow(self.edit, 202, 59, (addr - 47 - pill).max(60), 24, 1);
        let sw = (body - 48).min(660);
        let cy = (h + BAR) / 2 + 8;
        let sy = cy + 4;
        if home {
            MoveWindow(self.search, (body - sw) / 2 + 49, sy + 14, sw - 72, 24, 1);
        }
        ShowWindow(self.search, if home { SW_SHOWNA } else { SW_HIDE });
        let (back, forward) = t
            .view
            .as_ref()
            .map(|v| engine::directions(v))
            .unwrap_or_default();
        let (changed, turn, tabs) = SCENE.with_borrow_mut(|s| {
            let before = (std::mem::take(&mut s.labels), std::mem::take(&mut s.tabs), (s.gaming, s.down, s.color), std::mem::take(&mut s.looks), s.progress);
            s.width = w;
            s.height = h;
            s.home = home;
            s.color = color;
            s.bg = 0x010101;
            s.theme = theme;
            s.body = body;
            s.rows.clear();
            (s.list, s.rail, s.room) = (None, None, 0);
            s.looks.clear();
            s.progress = t.loading;
            s.down = down::progress();
            s.samples.clone_from(&self.meter.samples);
            s.gauges = Some(self.meter.gauges());
            s.add(rect(13, 10, 31, 24), "", -20, white, 0, Home);
            let meter = self.on("meter") && w > 760;
            let end = w - if meter { 354 } else { 192 };
            let pins = self.tabs.iter().take_while(|t| t.fixed).count();
            let mut x = 56;
            for (n, tab) in self.tabs.iter().enumerate().take(pins) {
                let active = n == self.active;
                let icon = design::icon(s, &tab.url, &tab.icon);
                s.tabs.insert(n, (icon, tab.audio, active, !active && tab.asleep()));
                s.add(
                    rect(x, 4, 36, 36),
                    session::initial(&tab.url),
                    -15,
                    if active { white } else { muted },
                    if active {
                        design::ACTIVE[theme]
                    } else {
                        design::PIN[theme]
                    },
                    Select(n),
                );
                x += 40;
            }
            self.strip(s, x, end, (white, muted), theme);
            if meter {
                s.add(
                    rect(w - 338, 5, 194, 34),
                    &self.meter.text,
                    13,
                    white,
                    0,
                    Panel(1),
                )
            } else {
                s.add(rect(w - 176, 5, 36, 35), "", 16, white, 0, Panel(1))
            }
            for (i, (label, a)) in [
                ("", Minimize),
                (
                    if IsZoomed(self.win.0) != 0 {
                        ""
                    } else {
                        ""
                    },
                    Maximize,
                ),
                ("", Quit),
            ]
            .into_iter()
            .enumerate()
            {
                s.add(
                    rect(w - 132 + i as i32 * 44, 1, 44, 41),
                    label,
                    14,
                    white,
                    0,
                    a,
                )
            }
            for (n, (label, a)) in [("←", Back), ("→", Forward), ("↻", Reload), ("⌂", Home)]
                .into_iter()
                .enumerate()
            {
                let enabled = [back, forward, !home, !home][n];
                s.add(
                    rect(6 + n as i32 * 39, 52, 36, 36),
                    label,
                    22,
                    if enabled { white } else { 0x838388 },
                    0,
                    if enabled { a } else { NoneOp },
                );
            }
            s.add(rect(164, 51, addr, 38), "", 16, muted, 0x101012, Focus);
            if pill > 0 {
                s.add(rect(164 + addr - 62, 58, 54, 24), format!("{zoom} %"), 13, white, 0x2a2a31, ZoomMenu);
            }
            let fav = entries(&self.config, "favorites").contains(&t.url);
            x = w - right;
            if !home {
                s.add(
                    rect(x, 51, 34, 37),
                    if fav { "" } else { "" },
                    20,
                    if fav { color } else { white },
                    0,
                    Favorite,
                );
                x += 35;
            }
            s.add(rect(x, 51, 39, 37), "", 19, white, 0, Downloads);
            x += 40;
            s.gaming = self.gaming();
            // Encendido, el botón entero toma el color del tema.
            let ink = if design::luma(color) > 150 { 0x101012 } else { 0xffffff };
            let (fg, back) = if s.gaming { (ink, color) } else { (white, 0) };
            s.add(rect(x, 52, 38, 35), "\u{e7fc}", 19, fg, back, Game);
            x += 40;
            if video || floating {
                s.add(
                    rect(x, 52, 74, 35),
                    if floating { "Volver" } else { "Flotar" },
                    -14,
                    color,
                    dark,
                    if floating { Dock } else { Float },
                );
                x += 76;
            }
            if video && w >= 930 {
                let eco = !self.on("full_video");
                s.add(
                    rect(x, 52, 75, 35),
                    if eco { "Eco · ON" } else { "Eco · OFF" },
                    14,
                    if eco { color } else { white },
                    dark,
                    Toggle("full_video"),
                );
                x += 78;
            }
            if !home {
                s.add(
                    rect(x, 51, 37, 37),
                    if t.protected { "\u{ea18}" } else { "\u{e83d}" },
                    19,
                    if t.protected { color } else { white },
                    0,
                    Protect,
                );
            }
            s.add(rect(w - 50, 51, 40, 37), "", 20, white, 0, Settings);
            if home {
                let logo_width = (body * 36 / 100).clamp(222, 490).min((h - 270) * 2);
                s.add(
                    rect(
                        (body - logo_width) / 2,
                        cy - 24 - logo_width / 4,
                        logo_width,
                        logo_width / 4,
                    ),
                    "RIFT",
                    -86,
                    white,
                    0,
                    NoneOp,
                );
                s.add(
                    rect((body - sw) / 2, sy, sw, 51),
                    "",
                    18,
                    white,
                    dark,
                    Search,
                );
                s.add(
                    rect((body - sw) / 2 + 6, sy + 6, 39, 39),
                    "",
                    17,
                    white,
                    0,
                    Submit,
                );
                if !self.on("no_clock") && h >= 555 && body >= 550 {
                    let (time, date) = design::now();
                    let look = self.num("clock");
                    if look == 2 {
                        // Una pastilla de cristal del ancho justo.
                        let long = ui::measure(&date, 14);
                        s.add(rect(26, BAR + 22, long + 98, 42), "", 14, white, dark, Clock);
                        s.look(|l| l.glass = true);
                        s.add(rect(39, BAR + 22, 62, 42), time, -18, white, 0, Clock);
                        s.add(rect(101, BAR + 22, long + 14, 42), date, 14, white, 0, Clock);
                    } else {
                        let big = look == 1 && h >= 660;
                        let (time_at, size, date_at) = if big {
                            (rect(18, BAR + 12, 300, 98), ui::THIN, rect(22, BAR + 108, 320, 32))
                        } else {
                            (rect(22, BAR + 19, 190, 53), -41, rect(22, BAR + 68, 300, 32))
                        };
                        for (r, text, size) in [(time_at, time, size), (date_at, date, 17)] {
                            s.add(r, text, size, white, 0, Clock);
                            s.look(|l| l.shadow = true);
                        }
                    }
                }
                if self.query.is_empty() || !self.searching || self.on("no_suggest") {
                    let mut tiles: Vec<(String, Option<String>)> = sites::list(&self.config)
                        .into_iter()
                        .map(|(n, u)| (n, Some(u)))
                        .collect();
                    if tiles.len() < sites::MAX {
                        tiles.push(("Añadir".into(), None));
                    }
                    let tall = if h < 545 { 67 } else { 88 };
                    let top = sy + if h < 545 { 62 } else { 84 };
                    let cols = (((body - 24) / 104).max(4) as usize).min(tiles.len());
                    let step = ((body - 24) / cols as i32).min(120);
                    // Una segunda fila solo si no tapa el botón de abajo.
                    let rows = if top + 2 * tall + 10 < h - 62 { 2 } else { 1 };
                    let total = tiles.len().min(cols * rows);
                    for (n, (name, url)) in tiles.into_iter().take(total).enumerate() {
                        let row = n / cols;
                        let wide = (total - row * cols).min(cols) as i32;
                        s.add(
                            rect(
                                body / 2 - wide * step / 2 + (n % cols) as i32 * step + 8,
                                top + row as i32 * (tall + 10),
                                step - 16,
                                tall,
                            ),
                            name,
                            14,
                            white,
                            0x141418,
                            url.clone().map_or(SiteNew, Go),
                        );
                        let pic = url.as_ref().and_then(|u| design::known(s, u));
                        let letter = url.as_ref().map(|u| session::initial(u));
                        s.look(|l| {
                            l.glass = true;
                            l.tile = true;
                            l.site = url.is_some().then_some(n);
                            l.pic = pic;
                            l.letter = letter;
                        });
                    }
                }
                if t.private {
                    let text = "No guarda historial, cookies ni sesiones. Las descargas sí se conservan.";
                    s.add(rect(24, h - 56, (body - 204).min(540), 38), text, 13, 0xe6d6f5, 0x2a1c38, NoneOp);
                }
                s.add(
                    rect(body - 164, h - 56, 140, 38),
                    "Personalizar",
                    14,
                    white,
                    0x141418,
                    Panel(2),
                );
                s.look(|l| {
                    l.glass = true;
                    l.icon = "\u{e790}";
                });
            }
            if self.panel != 0 {
                self.drawer(s, body, h, color);
            }
            if let Some(order) = self.slide.take() {
                let left = |all: &[ui::Label], n: usize| all.iter().find(|l| l.0.top == 4 && matches!(l.5, Select(m) if m == n)).map(|l| l.0.left);
                let from = order.iter().enumerate().filter_map(|(n, old)| {
                    let d = left(&before.0, *old)? + anim::shift(*old) - left(&s.labels, n)?;
                    (d != 0).then_some((n, d as f32))
                });
                anim::settle(self.win.0, from.collect());
            }
            let mark = s.labels.iter().find(|l| l.0.top == 4 && matches!(l.5, Select(n) if n == self.active));
            let mark = mark.map(|l| (l.0.left + l.0.right) as f32 / 2.);
            anim::placed(self.win.0, s.labels.len(), self.panel != 0, mark);
            let zones = s.changes(&before.0, &before.1, &before.3);
            let mut zones = zones.filter(|_| before.2 == (s.gaming, s.down, s.color));
            if let Some(z) = zones.as_mut().filter(|_| before.4 != s.progress) {
                z.push(rect(0, BAR - 3, w, 3));
            }
            let open = |t: &ui::Tabs| t.iter().find(|t| t.1 .2).map(|t| *t.0);
            (zones, s.turn, before.1.len() != s.tabs.len() || open(&before.1) != open(&s.tabs))
        });
        // Las pestañas que se abren, se cierran o se eligen cambian con suavidad.
        let bar = match bar {
            // Mientras se deslizan, un fundido las mostraría dobles.
            Some(c) if !tabs || anim::sliding() => {
                c.free();
                None
            }
            c => c,
        };
        let mut fades = vec![(rect(0, 0, w, BAR), bar, 150.)];
        if let Some(old) = old {
            if was.2 == w || body == w {
                let field = stage::Field(self.search, (body - sw) / 2 + 49, sy + 14, sw - 72);
                anim::stage(self.win.0, stage::Stage::new(old, (w, h), (was.2, body), field));
            } else {
                // De un panel a otro.
                fades.push((view, Some(old), 200.));
            }
        }
        anim::fade(self.win.0, fades);
        if self.query.is_empty() {
            pop::hide(pop::LIST);
        }
        if let Some(v) = &t.view {
            let inset = if IsZoomed(self.win.0) != 0 { 0 } else { 4 };
            let mut b = bounds(body - inset * 2, h - inset);
            b.position = wry::dpi::PhysicalPosition::new(inset, BAR).into();
            let _ = v.set_bounds(b);
        }
        // Con la misma distribución solo se dibuja lo que cambia. El panel va aparte y ya,
        // para no juntar su zona con la barra ni dejar un hueco negro donde estaba la página.
        let page = t.view.is_some();
        let now = (w, h, theme, if page { 0 } else { body }, turn, page);
        if self.shown.replace(now) != now || changed.is_none() && !page {
            InvalidateRect(self.win.0, null_mut(), 0);
            return;
        }
        if body < w {
            InvalidateRect(self.win.0, &rect(body, BAR, w - body, h - BAR), 0);
            UpdateWindow(self.win.0);
        }
        for r in changed.unwrap_or_else(|| vec![rect(0, 0, w, BAR)]) {
            InvalidateRect(self.win.0, &r, 0);
        }
    }
    /// Lista de sugerencias bajo el campo en el que se escribe. No mueve la página.
    unsafe fn suggest(&self) {
        if !self.in_front() {
            return;
        }
        let field = if self.searching { self.search } else { self.edit };
        let mut r = RECT::default();
        GetWindowRect(field, &mut r);
        let mut c = RECT::default();
        GetWindowRect(self.win.0, &mut c);
        // El recuadro que dibuja RIFT es algo mayor que el campo de texto.
        let (x, y, w) = if self.searching {
            (r.left - 49, r.bottom + 21, r.right - r.left + 72)
        } else {
            (r.left - 38, r.bottom + 12, r.right - r.left + 47)
        };
        let room = ((c.bottom - y) / 42).clamp(3, 6) as usize;
        let hits = design::suggestions(&self.query, &self.config, &self.tabs, self.active, room);
        let color = SCENE.with_borrow(|s| s.color);
        pop::list(self.win.0, (x, y, w), hits, &self.query, color);
    }
    unsafe fn sync(&mut self, focus: bool) {
        self.tidy();
        // Al cambiar de pestaña o cerrarla, la pantalla completa termina.
        let t = &self.tabs[self.active];
        if self.full.as_ref().is_some_and(|f| f.id != t.id || t.view.is_none()) {
            self.leave_full();
        }
        self.manage_views();
        self.open_or_focus(focus);
        self.remember_session();
    }
    /// Pone al día la interfaz tras uno o varios avisos seguidos de las páginas.
    unsafe fn refresh(&mut self) {
        self.stale = None;
        self.manage_views();
        self.open_or_focus(false);
    }
    /// Ajustes reversibles de YouTube. En la ventana flotante basta con 480p.
    unsafe fn tune(&self, t: &Tab, floating: bool) {
        let ultra = self.on("ultra");
        let cap = if !ultra {
            0
        } else if floating {
            480
        } else {
            720
        };
        if let Some(v) = t.view.as_ref().filter(|_| engine::youtube(&t.url)) {
            engine::video_mode(v, !self.on("full_video"), ultra, cap);
        }
    }
    fn shield(&self) {
        let f = &self.filter;
        f.on.set(self.on("ads"));
        f.https.set(!self.on("no_https"));
        f.clean.set(!self.on("no_clean"));
        f.signal.set(!self.on("no_gpc"));
    }
    /// Aplica a las páginas abiertas las preferencias que dependen del motor.
    unsafe fn taste(&self) {
        for (t, v) in self.tabs.iter().filter_map(|t| Some((t, t.view.as_ref()?))) {
            let _ = engine::taste(v, self.num("scheme"), self.num("track") == 1 || t.private, self.config["folder"].as_str());
        }
    }
    /// Olvida las páginas visitadas. Los favoritos conservan su nombre.
    unsafe fn forget(&mut self) {
        self.config["history"] = json!([]);
        self.closed.clear();
        let keep = entries(&self.config, "favorites");
        if let Some(t) = self.config["titles"].as_object_mut() {
            t.retain(|u, _| keep.contains(u))
        }
        let _ = fs::remove_dir_all(self.root.join("vistas"));
        self.save();
    }
    unsafe fn manage_views(&mut self) {
        let gaming = self.gaming();
        // El vídeo flotante sigue sonando: está ahí para verlo mientras se juega.
        let hush = gaming && self.on("hush");
        if hush || self.hushed {
            self.hushed = hush;
            for v in self.tabs.iter().filter_map(|t| t.view.as_ref()) {
                engine::mute(v, hush);
            }
            // Pudo salir de una pestaña que ya estaba en silencio.
            if let Some(v) = self.mini.as_ref().and_then(|m| m.tab.view.as_ref()) {
                engine::mute(v, false);
            }
        }
        let idle = self.num("idle").min(1440) as u64;
        let hib = self.num("hib").min(1440) as u64;
        let active = self.active;
        for (n, t) in self.tabs.iter_mut().enumerate() {
            if hib > 0
                && n != active
                && t.sleep == 2
                && t.hidden.is_some_and(|h| h.elapsed().as_secs() >= hib * 60)
                && session::can_unload(t)
            {
                t.unload();
            }
        }
        for (n, t) in self.tabs.iter_mut().enumerate() {
            if let Some(v) = &t.view {
                if n != self.active || IsIconic(self.win.0) != 0 {
                    if t.hidden.is_none() {
                        t.hidden = Some(Instant::now());
                        let _ = v.set_visible(false);
                        let _ = v.set_memory_usage_level(MemoryUsageLevel::Low);
                    }
                    if t.sleep == 0
                        && should_sleep(
                            // Suspender la página detendría su descarga.
                            t.protected || t.downloads > 0,
                            t.hidden.unwrap().elapsed().as_secs(),
                            idle,
                            gaming,
                            self.meter.pressure,
                        )
                        && engine::pause(v, t.id)
                    {
                        t.sleep = 1
                    }
                } else if t.hidden.take().is_some() {
                    let _ = v.set_memory_usage_level(MemoryUsageLevel::Normal);
                    engine::resume(v);
                    t.sleep = 0;
                    let _ = v.set_visible(true);
                }
            }
        }
    }
    unsafe fn open_or_focus(&mut self, focus: bool) {
        let theme = self.num("theme").min(design::LAST);
        let keep = !self.on("no_pass");
        let taste = (self.num("scheme"), self.num("track") == 1, self.config["folder"].as_str().map(str::to_owned));
        let t = &mut self.tabs[self.active];
        let mut failed = false;
        if !t.url.is_empty() && t.view.is_none() {
            self.next += 1;
            let id = self.next;
            t.id = id;
            let mut r = RECT::default();
            GetClientRect(self.win.0, &mut r);
            let backdrop = design::BARS[theme];
            let builder = WebViewBuilder::new_with_web_context(&mut self.ctx);
            let builder = if base() {
                builder
            } else {
                builder.with_additional_browser_args(&self.args)
            };
            let popup = self.popup.take();
            // Se suelta al final: cierra su vista vacía cuando la de verdad ya existe.
            let warm = self.warm.take();
            let ready = warm.as_ref().and_then(|w| w.1.borrow().env.clone());
            let builder = match popup.as_ref().map(|p| p.env.clone()).or(ready) {
                Some(env) => builder.with_environment(env),
                None => builder,
            };
            let v = builder
                .with_incognito(t.private)
                .with_hotkeys_zoom(true)
                .with_bounds(bounds(r.right, r.bottom))
                .with_background_color((
                    (backdrop >> 16) as u8,
                    (backdrop >> 8) as u8,
                    backdrop as u8,
                    255,
                ))
                .with_ipc_handler(move |m| {
                    if m.body() == "rift-drag" {
                        mini::drag(id)
                    }
                })
                // `blob:` y `data:` son archivos que genera la propia página: sin ellos no se descargan.
                .with_navigation_handler(|s| {
                    allowed(&s)
                        || s == "about:blank"
                        || s.starts_with("blob:")
                        || s.starts_with("data:")
                })
                .with_document_title_changed_handler(move |s| {
                    queue(Title(id, s.chars().take(100).collect()))
                })
                .with_on_page_load_handler(move |e, _| {
                    queue(Loading(
                        id,
                        if matches!(e, wry::PageLoadEvent::Started) {
                            30
                        } else {
                            0
                        },
                    ));
                    queue(Changed(id))
                })
                .build_as_child(&self.win);
            drop(warm);
            if let Ok(v) = v {
                engine::passwords(&v, keep && !t.private);
                let _ = engine::taste(&v, taste.0, taste.1 || t.private, taste.2.as_deref());
                if engine::attach(&v, id, self.filter.clone()).is_ok()
                    && match &popup {
                        // La carga la dirige la página que la abrió.
                        Some(p) => p.accept(&v).is_ok(),
                        None => v.load_url(&safe::plan(id, &t.url, &self.filter, false)).is_ok(),
                    }
                {
                    t.view = Some(Rc::new(v))
                } else {
                    failed = true
                }
            } else {
                failed = true
            }
        }
        if failed {
            *t = Tab::default();
            if !install::engine_missing(self.win.0) {
                self.alert("No se pudo iniciar WebView2. Comprueba el runtime de Microsoft Edge.");
            }
        }
        let t = &self.tabs[self.active];
        if self.last_url != t.url || focus {
            SetWindowTextW(self.edit, wide(&t.url).as_ptr());
            self.last_url = t.url.clone();
        }
        if focus {
            if let Some(v) = &t.view {
                let _ = v.focus();
            } else {
                SetFocus(self.edit);
            }
        }
        self.layout();
    }
    unsafe fn handle(&mut self, a: Action) -> bool {
        let i = self.active;
        if let Some(m) = &mut self.mini {
            match &a {
                Close(n) if *n == usize::MAX && GetForegroundWindow() == m.hwnd => {
                    queue(Dock);
                    return true;
                }
                VideoFull(id, on) if *id == m.tab.id => {
                    mini::fullscreen(m.hwnd, *on);
                    return true;
                }
                Title(id, s) if *id == m.tab.id => {
                    m.tab.title = s.clone();
                    return true;
                }
                Changed(id) if *id == m.tab.id => {
                    if let Some(v) = &m.tab.view {
                        if let Ok(u) = v.url() {
                            if engine::watch(&u) {
                                m.tab.url = u;
                                let _ = v.evaluate_script(include_str!("mini.js"));
                                self.tune(&self.mini.as_ref().unwrap().tab, true);
                            } else if !self.smoke {
                                queue(Dock);
                                queue(Changed(*id));
                            }
                        }
                    }
                    return true;
                }
                _ => {}
            }
        }
        let hwnd = self.win.0;
        let mut focus = false;
        let passive = matches!(&a, Changed(_) | Title(..) | Favicon(..) | Audio(..));
        if matches!(
            &a,
            Go(_) | Open(_) | Link(..) | Popup(..) | Wide | External(_) | NewPrivate | Reopen | Select(_) | Close(_) | New | Home | Float | Dock | Settings | Submit
        ) {
            self.query.clear();
        }
        match a{
 NoneOp|Chart(_)|Clock=>return true,
 Warm=>{let idle=self.warm.is_none()&&self.mini.is_none()&&self.tabs.iter().all(|t|t.view.is_none());
 if idle&&!self.smoke&&!bench()&&!self.gaming(){self.warm=engine::warm(hwnd,&self.root.join("Profile"),&self.args).ok().map(|w|(Instant::now(),w));}return true},
 Raise=>{if IsIconic(hwnd)!=0{ShowWindow(hwnd,SW_RESTORE);}if cfg!(not(feature="probe")){SetForegroundWindow(hwnd);}return true},
 VideoFull(id,on)=>{if on{if self.tabs[i].id!=id{return true}self.enter_full(true)}else if self.full.as_ref().is_some_and(|f|f.id==id&&f.page){self.leave_full()}else{return true}},
 Wide=>{if self.full.is_some(){self.leave_full()}else{self.enter_full(false);if self.full.is_none(){return true}self.notify("Pulsa F11 para salir de la pantalla completa.")}},
 Popup(id,s,p)=>{let private=self.tabs.iter().chain(self.mini.iter().map(|m|&m.tab)).any(|t|t.id==id&&t.private);self.popup=Some(p);self.active=self.tabs.len();self.tabs.push(Tab{url:s,opener:id,private,..Default::default()});focus=true},
 Shut(id)=>{if let Some(n)=self.tabs.iter().position(|t|t.id==id){if self.tabs[n].fixed{self.tabs[n].unload();if n==i{self.active=self.tabs.len();self.tabs.push(Tab::default())}}else{queue(Close(n));return true}}else{return true}},
 Crashed=>{if self.tabs.iter().all(|t|t.view.is_none())&&self.mini.is_none(){return true}
 if let Some(m)=&mut self.mini{m.tab.unload();}self.dock();self.leaving.clear();for t in &mut self.tabs{t.unload();t.downloads=0;}
 self.notify("El motor web se cerró por un error. RIFT ha recargado la página.")},
 Minimize=>{ShowWindow(hwnd,SW_MINIMIZE);return true},
 Maximize=>{ShowWindow(hwnd,if IsZoomed(hwnd)==0{SW_MAXIMIZE}else{SW_RESTORE});return true},
 Panel(n)=>{self.scroll.set(0);self.panel=if n==self.panel{0}else{n};self.query.clear()},
 Favicon(id,pic)=>{if let Some(p)=&pic{if let Some(t)=self.tabs.iter().find(|t|t.id==id){self.site_icon(&t.url,p)}}if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){t.icon=pic}else{return true}},
 Audio(id,yes)=>{if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){t.audio=yes}else if let Some(m)=&mut self.mini{if m.tab.id==id{m.tab.audio=yes}}else{return true}},
 Suspend=>{let old=self.manual;self.manual=true;self.manage_views();self.manual=old;},
 Choose=>{if let Some(path)=design::pick(hwnd){self.config["picture"]=json!(path);self.config["wall"]=json!(3);if !self.on("match_off"){self.set_match(true)}if self.tabs[i].view.is_none(){self.background()}self.save();}},
 Dismiss=>{self.query.clear();self.panel=0},
 Typed(raw)=>{let field=raw as HWND;if (cfg!(not(feature="probe"))&&GetFocus()!=field)||self.on("no_suggest")||(field==self.edit&&self.last_url==self.tabs[i].url&&{let mut b=vec![0;GetWindowTextLengthW(field)as usize+1];let n=GetWindowTextW(field,b.as_mut_ptr(),b.len()as _);String::from_utf16_lossy(&b[..n as usize])==self.last_url}){return true}
 let mut buf=[0u16;512];let n=GetWindowTextW(field,buf.as_mut_ptr(),512);
 let was=(self.query.is_empty(),self.searching);self.query=String::from_utf16_lossy(&buf[..n as usize]).trim_start().to_owned();self.searching=field==self.search;
 if was!=(self.query.is_empty(),self.searching){self.layout()}
 if !self.query.is_empty(){queue(Warm);self.suggest()}
 return true},
 Unlist=>{if !self.query.is_empty(){self.query.clear();self.layout()}return true},
 Quit=>{if self.mini.is_some(){ShowWindow(hwnd,SW_MINIMIZE);return true}if down::progress().is_some(){return !ask::confirm(hwnd,"Hay descargas en curso y se interrumpirán. ¿Cerrar RIFT?","Aceptar")}let open=self.tabs.iter().filter(|t|!t.fixed).count();return self.on("ask_close")&&open>1&&!ask::confirm(hwnd,&lang::fill("¿Cerrar RIFT con {} pestañas abiertas?",&[&open.to_string()]),"Aceptar")},
 Float=>{self.pop_out();if let Some(m)=&self.mini{self.tune(&m.tab,true)}},
 Dock=>{let back=self.mini.is_some();self.dock();if back&&self.mini.is_none(){self.order_tabs();self.tune(&self.tabs[self.active],false);self.save();}focus=true},
 Ghost=>{if self.mini.is_none(){return true}if !mini::set_ghost(!mini::ghost(),self.alpha()){self.notify("Otra aplicación usa Ctrl + Alt + G. RIFT Ghost necesita ese atajo para poder desactivarse.")}self.layout();return true},
 Alpha(d)=>{let n=(self.alpha()as i32+d).clamp(20,100);if n as usize!=self.alpha(){self.config["alpha"]=json!(n);mini::opacity(n as usize)}return true},
 Watch=>{let(any,held)=down::watch();if !any{KillTimer(hwnd,78);}
 for k in held{queue(Progress);if self.in_front()&&!self.gaming()&&IsIconic(hwnd)==0{queue(Held(k))}else{self.notify("Una descarga espera tu confirmación. Ábrela en Descargas.")}}
 return true},
 Held(k)=>{self.down_review(k);queue(Progress);return true},
 Permit(p)=>{let text=lang::fill("{} quiere descargar varios archivos. ¿Permitirlo?",&[&p.site]);p.answer(ask::confirm(hwnd,&text,"Permitir"));return true},
 Download(id,start)=>{if let Some(t)=self.tabs.iter_mut().chain(self.mini.iter_mut().map(|m|&mut m.tab)).chain(self.leaving.iter_mut()).find(|t|t.id==id){if start&&t.private{down::hide(id)}t.downloads=if start{t.downloads+1}else{t.downloads.saturating_sub(1)}}
 self.leaving.retain(|t|t.downloads>0);if start{SetTimer(hwnd,78,500,None);}
 // Un enlace que solo descarga deja una pestaña sin página: se cierra al terminar.
 if !start{if let Some(n)=self.tabs.iter().position(|t|t.id==id&&t.downloads==0&&!t.fixed&&t.view.as_ref().and_then(|v|v.url().ok()).is_some_and(|u|u.is_empty()||u=="about:blank")){self.query.clear();queue(Close(n))}}return true},
 Hibernate=>{self.hibernate();},
 Loading(id,stage)=>{if let Some(n)=self.tabs.iter().position(|t|t.id==id){self.tabs[n].loading=stage;self.apply_zoom(&self.tabs[n]);if let Some(v)=&self.tabs[n].view{engine::backdrop(v,if stage==30||stage==70{design::BARS[self.num("theme").min(design::LAST)]}else{0xffffff});}if n==self.active{SCENE.with_borrow_mut(|s|{s.progress=stage;InvalidateRect(hwnd,&rect(0,BAR-3,s.width,3),0);});anim::progress(hwnd,stage);}}return true},
 TabMenu(n)=>{if let Some(t)=self.tabs.get(n){let mut items=vec![(if t.fixed{"Soltar pestaña"}else{"Fijar pestaña"}.to_owned(),if t.fixed||allowed(&t.url)&&!t.private{FixTab(n)}else{NoneOp})];if allowed(&t.url){items.push(("Añadir al inicio".into(),SiteTab(n)))}items.extend(self.group_items(n));if !t.fixed{items.push(("Cerrar pestaña".into(),Close(n)))}if !self.closed.is_empty(){items.push(("Reabrir pestaña cerrada".into(),Reopen))}menu(hwnd,items)}return true},
 FixTab(n)=>{if !self.fix_tab(n){self.notify("Puedes fijar hasta 8 pestañas.");return true}},
 Accent=>{if let Some(c)=design::pick_color(hwnd,SCENE.with_borrow(|s|s.color)){self.config["match"]=json!(false);self.config["accent"]=json!(design::legible(c));if self.tabs[i].view.is_none(){self.background()}self.save();}},
 Boost=>{self.manual=true;self.panel=0;self.query.clear();self.hibernate();ShowWindow(hwnd,SW_MINIMIZE);self.manage_views()},
 Vault=>{self.vault_menu();return true},
 VaultStore=>{self.vault_store();focus=true},
 VaultOpen(n)=>{self.vault_open(n);focus=true},
 VaultDrop(n)=>{if ask::confirm(hwnd,"¿Eliminar este grupo de RIFT Vault?","Eliminar"){if let Some(v)=self.config["vault"].as_array_mut().filter(|v|n<v.len()){v.remove(n);}self.save();}return true},


 Layout=>{let slow=IsIconic(hwnd)!=0;if slow!=self.slow&&!bench(){self.slow=slow;SetTimer(hwnd,77,if slow{15000}else{5000},None);}self.sync(false);return true},
 Tick=>{self.snap_new();
 let old=self.gaming();
 self.meter.sample(&self.extra);
 self.manage_views();
 self.settle();
 // Nadie abrió ninguna web: el motor se apaga y devuelve su memoria.
 if self.warm.as_ref().is_some_and(|w|w.0.elapsed().as_secs()>=60){self.warm=None}
 self.update();
 if IsIconic(hwnd)!=0{return true}
 self.tell_news();
 if old!=self.gaming(){self.layout();return true}
 let day=design::now().1;if self.num("clock")==2&&SCENE.with_borrow(|s|s.labels.iter().any(|l|matches!(l.5,Clock)&&l.2==14&&!l.1.is_empty()&&l.1!=day)){self.layout()}
 if self.panel==1{
 SCENE.with_borrow_mut(|s|{s.samples.clone_from(&self.meter.samples);let body=s.body;for (i,l) in s.labels.iter().enumerate(){if let Some(Some(settings::Side::Value(v)))=s.rows.get_mut(&i){if l.1==tr("Memoria"){*v=format!("{} MiB",self.meter.private>>20)}else if l.1==tr("Procesador"){*v=format!("{:.1} %",self.meter.cpu)}}}
 InvalidateRect(hwnd,&rect(body,BAR,s.width-body,s.height-BAR),0);});}
 SCENE.with_borrow_mut(|s|{s.gauges=Some(self.meter.gauges());s.samples.clone_from(&self.meter.samples);for (r,v,_,_,_,act) in &mut s.labels{
 if matches!(act,Clock){let(time,date)=design::now();if v.is_empty(){continue}let next=if v.len()==5&&v.as_bytes()[2]==b':'{time}else{date};if next!=*v{*v=next;InvalidateRect(hwnd,r,0);}} if r.top==5&&matches!(act,Panel(1))&&r.right-r.left>100{v.clone_from(&self.meter.text);InvalidateRect(hwnd,r,0);}
 }});
 return true},
 New=>{self.active=self.tabs.len();self.tabs.push(Tab::default());focus=true},
 Close(index)=>{let n=if index==usize::MAX{i}else{index};if n>=self.tabs.len()||self.tabs[n].fixed{return true}
 let back=if n==i{self.tabs[n].opener}else{0};let t=self.tabs.remove(n);if !t.private&&allowed(&t.url){self.closed.push((t.url.clone(),t.title.clone()));if self.closed.len()>25{self.closed.remove(0);}}if self.tabs.is_empty(){self.tabs.push(Tab::default())}
 // Su descarga vive en la página: sin ella se quedaría a medias.
 if t.downloads>0{if let Some(v)=&t.view{engine::retire(v);self.leaving.push(t);}}
 if n<i||self.active==self.tabs.len(){self.active-=1}if back!=0{if let Some(p)=self.tabs.iter().position(|t|t.id==back){self.active=p}}focus=true},
 Select(n)=>{self.active=target(n,i,self.tabs.len());focus=true},
 Search=>{SetFocus(self.search);return true}, Submit=>{let mut b=vec![0;GetWindowTextLengthW(self.search)as usize+1];let n=GetWindowTextW(self.search,b.as_mut_ptr(),b.len()as _);if n>0{queue(Go(String::from_utf16_lossy(&b[..n as usize])))}else{SetFocus(self.search);}return true}, Focus=>{SetFocus(self.edit);SendMessageW(self.edit,0xb1,0,-1);return true},
 Home=>{if self.tabs[i].view.is_some(){let private=self.tabs[i].private;self.active=self.tabs.len();self.tabs.push(Tab{private,..Default::default()});}focus=true},
 Open(s)=>{if allowed(&s){let(opener,private,group)=(self.tabs[i].id,self.tabs[i].private,self.tabs[i].group.clone());self.active=self.tabs.len();self.tabs.push(Tab{url:s,opener,private,group,..Default::default()});focus=true}},
 // Lo que abre una pestaña privada sigue siendo privado, aunque ya no sea la activa.
 Link(id,s)=>{if allowed(&s){let private=self.tabs.iter().chain(self.mini.iter().map(|m|&m.tab)).any(|t|t.id==id&&t.private);let group=self.tabs.iter().find(|t|t.id==id).and_then(|t|t.group.clone());self.active=self.tabs.len();self.tabs.push(Tab{url:s,opener:id,private,group,..Default::default()});focus=true}},
 External(s)=>{if allowed(&s){if self.tabs[i].url.is_empty()&&!self.tabs[i].private{self.tabs[i].url=s}else{self.active=self.tabs.len();self.tabs.push(Tab{url:s,..Default::default()});}
 if cfg!(not(feature="probe")){if IsIconic(hwnd)!=0{ShowWindow(hwnd,SW_RESTORE);}SetForegroundWindow(hwnd);}focus=true}},
 Zoom(d)=>{let Some(v)=&self.tabs[i].view else{return true};let n=if d==0{100}else{zoom_step(engine::zoom(v),d>0)};queue(ZoomTo(n));return true},
 ZoomTo(n)=>{let t=&self.tabs[i];let Some(v)=&t.view else{return true};let _=v.zoom(n as f64/100.);queue(Zoomed(t.id,n));return true},
 ZoomMenu=>{let now=self.tabs[i].view.as_ref().map_or(100,|v|engine::zoom(v));menu(hwnd,[50,67,80,90,100,110,125,150,200,300].into_iter().map(|n|(format!("{}   {n} %",if n==now{"●"}else{"○"}),ZoomTo(n))).collect());return true},
 // También llega aquí Ctrl + rueda. Las demás pestañas de la misma web cambian con ella.
 Zoomed(id,n)=>{let Some(t)=self.tabs.iter().find(|t|t.id==id)else{return true};let url=t.view.as_ref().and_then(|v|v.url().ok()).unwrap_or_default();let private=t.private;self.keep_zoom(&url,n,private);
 for t in &self.tabs{self.apply_zoom(t)}if id!=self.tabs[i].id{return true}},
 TabMove(from,to)=>{self.move_tab(from,to);ui::dropped(to.min(self.tabs.len()-1))},
 Snap=>{self.snap();return true},
 Peek(n)=>{self.peek(n);return true},
 Shot(id,pic)=>{if let Some(n)=self.tabs.iter().position(|t|t.id==id){self.tabs[n].shot=Some((pic,Instant::now()));if pop::shown(pop::CARD)&&ui::over_tab()==Some(n){self.peek(n)}}return true},
 GroupMenu(n)=>{self.group_menu(n);return true},
 a@(GroupNew(_)|GroupAdd(..)|GroupOut(_)|GroupFold(_)|GroupName(_)|GroupTint(..)|GroupFree(_)|GroupClose(_))=>self.group_edit(a),
 ForgetSites=>{let Some(v)=self.tabs.iter().filter(|t|!t.private).find_map(|t|t.view.clone())else{self.notify("Abre primero una página.");return true};
 if ask::confirm(hwnd,"¿Borrar las cookies y la caché? Se cerrará tu sesión en todas las webs.","Borrar")&&engine::forget(&v,false).is_err(){self.notify("No se pudieron borrar las cookies.")}return true},
 DownPlace=>{if let Some(f)=design::folder(hwnd){self.config["folder"]=json!(f);self.taste();self.save();}},
 ForgetPasswords=>{let Some(v)=self.tabs.iter().filter(|t|!t.private).find_map(|t|t.view.clone())else{self.notify("Abre primero una página.");return true};
 if ask::confirm(hwnd,"¿Borrar todas las contraseñas guardadas en RIFT?","Borrar contraseñas…")&&engine::forget(&v,true).is_err(){self.notify("No se pudieron borrar las contraseñas.")}return true},
 NewPrivate=>{self.active=self.tabs.len();self.tabs.push(Tab{private:true,..Default::default()});focus=true},
 NewMenu=>{menu(hwnd,vec![("Nueva pestaña".into(),New),("Nueva pestaña privada".into(),NewPrivate),("Reabrir pestaña cerrada".into(),if self.closed.is_empty(){NoneOp}else{Reopen})]);return true},
 Reopen=>{let Some((url,title))=self.closed.pop()else{self.notify("No hay pestañas cerradas en esta sesión.");return true};self.active=self.tabs.len();self.tabs.push(Tab{url,title,..Default::default()});focus=true},
 Engines=>{let now=self.num("engine");menu(hwnd,seek::ALL.iter().enumerate().map(|(n,e)|(format!("{}   {}",if n==now{"●"}else{"○"},e.0),Set("engine",n))).collect());return true},
 ImportMenu=>{self.import_menu();return true},
 Import(path)=>{self.import(&path)},
 Install=>{self.install()},
 MakeDefault=>{self.notify(if system::make_default(){"Elige RIFT en la ventana de Windows que se acaba de abrir."}else{"Windows no ha dejado registrar RIFT como navegador."})},
 Go(s)=>{if !s.trim().is_empty(){SetWindowTextW(self.search,wide("").as_ptr());let u=address(&s);let t=&mut self.tabs[i];if let Some(v)=&t.view{if v.load_url(&safe::plan(t.id,&u,&self.filter,false)).is_err(){self.notify("Dirección no válida.");return true}}else{t.url=u}focus=true}},
 Back|Forward|Reload=>{if let Some(v)=&self.tabs[i].view{let _=match a{Back=>v.go_back(),Forward=>v.go_forward(),_=>v.reload()};}},
 Pin=>{self.pinned=!self.pinned;SetWindowPos(hwnd,if self.pinned{HWND_TOPMOST}else{HWND_NOTOPMOST},0,0,0,0,SWP_NOMOVE|SWP_NOSIZE);},
 Game=>{if self.on("auto")&&self.meter.playing{self.config["auto"]=json!(false);self.manual=false;self.save();self.notify("Detección automática desactivada. Puedes volver a activarla en Ajustes.")}else{self.manual=!self.manual}},
 Protect=>self.tabs[i].protected=!self.tabs[i].protected,
 Section(n)=>{self.section.set(n);self.scroll.set(0);anim::turn(hwnd);self.layout();return true},
 Settings=>{self.panel=if self.panel==3{0}else{3};self.scroll.set(0)},
 Scroll(d)=>{if matches!(self.panel,2..=4){let from=self.scroll.get() as i32;self.scroll.set(self.scroll.get().saturating_add_signed(d as isize));if self.panel>2{let (max,step)=SCENE.with_borrow(|s|(s.room,s.step));self.scroll.set(self.scroll.get().min(max));let by=self.scroll.get() as i32-from;if by==0{return true}anim::roll(hwnd,by*step);}self.layout();}return true},
 Toggle("match")=>{let on=!self.on("match");self.set_match(on);self.config["match_off"]=json!(!on);if self.tabs[i].view.is_none(){self.background()}self.save();},
 Tone(turn,c)=>{if turn!=self.toned||!self.on("match"){return true}
 if c.is_none(){self.notify("Esta foto casi no tiene color: se usa el del tema.")}
 self.config["accent"]=c.map_or(Value::Null,|c|json!(c));self.save();},
 CaptureMenu=>{if self.tabs[i].view.is_none(){self.notify("Abre una web para capturarla.");return true}
 menu(hwnd,shots::WAYS.iter().map(|w|(w.0.into(),Capture(w.1,w.2))).collect());return true},
 Capture(whole,copy)=>{let t=&self.tabs[i];let Some(v)=&t.view else{return true};
 let site=if t.private{String::new()}else{Url::parse(&t.url).ok().and_then(|u|u.host_str().map(|h|h.trim_start_matches("www.").to_owned())).unwrap_or_default()};
 shots::take(v,hwnd,shots::Order{whole,copy,site,private:t.private});return true},
 Taken(t)=>{if t.copied{self.notify("Captura copiada.");return true}
 let Some(path)=&t.path else{self.notify("No se pudo hacer la captura.");return true};
 let place=path.parent().map_or(String::new(),|p|p.display().to_string());
 self.notify(&lang::fill(if t.cut{"La página es muy larga: se ha guardado la primera parte en {}"}else{"Captura guardada en {}"},&[&place]));
 down::add(path.clone(),t.size,t.private);self.keep_downloads();},
 Toggle(k)=>{self.query.clear();self.config[k]=json!(!self.on(k));self.shield();anim::STILL.store(self.on("no_anim"),std::sync::atomic::Ordering::Relaxed);if k=="hush"{self.manage_views()}if k=="no_pass"{for t in &self.tabs{if let Some(v)=&t.view{engine::passwords(v,!self.on(k)&&!t.private)}}}if k=="full_video"||k=="ultra"{for t in &self.tabs{self.tune(t,false)}if let Some(m)=&self.mini{self.tune(&m.tab,true)}}self.save();},
 Set(k,n)=>{if k=="wall"&&n==2&&!self.root.join("fondo.png").exists(){self.notify(&lang::fill("Guarda una imagen PNG en {} y vuelve a elegir esta opción.",&[&self.root.join("fondo.png").to_string_lossy()]));return true}
 self.config[k]=json!(n);if k=="engine"{seek::set(n)}if k=="scheme"||k=="track"{self.taste()}if k=="lang"&&lang::set(n){for f in[self.edit,self.search]{InvalidateRect(f,null_mut(),1);}}if k=="theme"{self.config["wall"]=json!(0);self.config["accent"]=Value::Null;self.config["match"]=json!(false)}if k=="accent"{self.config["match"]=json!(false)}if k=="wall"{self.match_color()}if matches!(k,"wall"|"theme"|"accent")&&self.tabs[i].view.is_none(){self.background()}self.save();},
 Favorite=>{let u=&self.tabs[i].url;if allowed(u){remember(&mut self.config,"favorites",u,true);self.save();}else{queue(Library(true))}},
 Library(fav)=>{
 let key=if fav{"favorites"}else{"history"};let mut items=vec![(tr(if fav{"Favoritos"}else{"Historial"}).to_uppercase(),NoneOp)];
 for u in entries(&self.config,key){let name=self.config["titles"][&u].as_str().filter(|t|!t.is_empty()).unwrap_or(&u).chars().take(100).collect();items.push((name,Open(u)))}
 if items.len()==1{items.push(("Sin páginas guardadas".into(),NoneOp))}
 if !fav{items.push(("Borrar historial…".into(),Clear))}
 menu(hwnd,items);return true},
 AllTabs=>{menu(hwnd,self.tabs.iter().enumerate().map(|(n,t)|(format!("{}  {}",n+1,if t.title.is_empty(){if t.url.is_empty(){tr(if t.private{"Pestaña privada"}else{"Nueva pestaña"})}else{t.url.clone()}}else{t.title.clone()}),Select(n))).collect());return true},
 Clear=>{if ask::confirm(hwnd,"¿Borrar las direcciones del historial de RIFT?","Borrar historial…"){self.forget();}},
 Downloads=>{self.scroll.set(0);self.panel=if self.panel==4{0}else{4};self.query.clear()},
 Reroute(id,s)=>{if let Some(v)=self.tabs.iter().chain(self.mini.iter().map(|m|&m.tab)).find(|t|t.id==id).and_then(|t|t.view.as_ref()){let _=v.load_url(&s);}return true},
 Notice(s)=>{if self.in_front()&&IsWindowVisible(hwnd)!=0&&IsIconic(hwnd)==0{pop::toast(hwnd,&s)}return true},
 Progress=>{if self.panel==4{self.layout()}else{SCENE.with_borrow_mut(|s|{s.down=down::progress();for l in &s.labels{if matches!(l.5,Downloads){InvalidateRect(hwnd,&l.0,0);}}});}return true},
 DownOpen(n)=>{self.down_open(n);return true},
 DownFolder(n)=>{self.down_folder(n);return true},
 DownCancel(n)=>{self.down_cancel(n)},
 DownDrop(n)=>{self.down_drop(n);self.keep_downloads()},
 DownClear=>{self.down_clear();self.keep_downloads();self.settle()},
 // La dirección solo sale del equipo al elegir la opción del menú.
 Translate(id)=>{if let Some(u)=self.tabs.iter().find(|t|t.id==id).and_then(|t|translated(&t.url)){queue(Link(id,u))}return true},
 WebMenu(page)=>{if let Some(command)=ui::web_menu(hwnd,&page.items){if command==engine::TRANSLATE{queue(Translate(page.tab))}else if let Some(n)=engine::CAPTURE.iter().position(|c|*c==command){queue(Capture(shots::WAYS[n].1,shots::WAYS[n].2))}else{page.choose(command)}}return true},
 SiteMenu(n)=>{self.site_menu(n);return true},
 SiteNew=>self.site_new(),
 SiteTab(n)=>self.site_tab(n),
 SiteMove(..)|SiteName(_)|SiteDrop(_)|SiteReset=>self.site_edit(a),
 Languages=>{let now=self.num("lang");let mut items=vec![(tr("Automático"),0)];items.extend(lang::ALL.iter().enumerate().map(|(n,l)|(l.0.to_owned(),n+1)));
 menu(hwnd,items.into_iter().map(|(s,n)|(format!("{}   {s}",if n==now{"●"}else{"○"}),Set("lang",n))).collect());return true},
 OwnList=>{if !down::open_file(&self.root.join("bloqueo.txt")){self.notify("No se pudo abrir bloqueo.txt.")}else{self.notify("Escribe un dominio por línea y guarda. Se aplicará al volver a abrir RIFT.")}return true},
 Changed(id)=>{let record=self.on("record");if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){
 if let Some(u)=t.view.as_ref().and_then(|v|v.url().ok()).filter(|u|allowed(u)){
 if t.url!=u{t.shot=None}t.url=u.clone();if record&&!t.private&&entries(&self.config,"history").first()!=Some(&u){remember(&mut self.config,"history",&u,false);self.dirty.set(true);}
 }}if let Some(t)=self.tabs.iter().find(|t|t.id==id){self.tune(t,false)}},
 Title(id,s)=>{if self.smoke&&s=="Resumed"{assert!(self.filter.count.get()>0);self.handle(Downloads);assert_eq!(self.panel,4);self.handle(Downloads);assert_eq!(self.panel,0);self.pop_out();let m=self.mini.as_ref().unwrap();assert_eq!(GetParent(m.tab.view.as_ref().unwrap().hwnd().0),m.hwnd);assert_ne!(GetWindowLongW(m.hwnd,GWL_EXSTYLE)as u32&WS_EX_TOPMOST,0);for (w,h) in [(240,200),(860,535),(480,334)]{SetWindowPos(m.hwnd,null_mut(),0,0,w,h,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);let mut r=RECT::default();GetClientRect(m.hwnd,&mut r);let mut child=RECT::default();GetClientRect(m.tab.view.as_ref().unwrap().hwnd().0,&mut child);assert_eq!((child.right,child.bottom),(r.right-10,r.bottom-10));}mini::verify(m.hwnd);mini::verify_ghost(m.hwnd);mini::toggle_pin(m.hwnd);assert_eq!(GetWindowLongW(m.hwnd,GWL_EXSTYLE)as u32&WS_EX_TOPMOST,0);self.dock();assert!(self.mini.is_none());assert_eq!(GetParent(self.tabs[0].view.as_ref().unwrap().hwnd().0),hwnd);self.verify_session();return false} if self.smoke&&s=="RiftReady"&&self.tabs.len()==1{click(hwnd,Favorite);click(hwnd,New);queue(Protect);click(hwnd,Game)} if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){if t.title==s{return true}t.title=s}self.keep_title(id)},
 Paused(id,ok)=>{if self.smoke{assert!(ok);queue(Select(0));queue(Verify)} if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){if t.hidden.is_none()||t.protected{if let Some(v)=&t.view{engine::resume(v)}t.sleep=0}else{t.sleep=if ok{2}else{0};if !ok{return true}}}},
 Help=>self.alert("Ctrl + L   Dirección\nCtrl + T   Nueva pestaña\nCtrl + Shift + T   Reabrir pestaña cerrada\nCtrl + Shift + N   Nueva pestaña privada\nCtrl + W   Cerrar\nCtrl + Tab   Siguiente\nCtrl + D   Favorito\nCtrl + B   Favoritos\nCtrl + J   Descargas\nCtrl + H   Historial\nF5   Recargar\nF11   Pantalla completa\nCtrl + ,   Ajustes\nCtrl + Shift + S   Capturar la página\n\nVentana flotante:\nCtrl + Alt + G   Ghost\nCtrl + Alt + P   Pausa\nRueda sobre su barra: opacidad\n\nGaming intenta suspender las pestañas ocultas sin audio. Protege las llamadas y los formularios importantes. Para añadir juegos, escribe un ejecutable por línea en juegos.txt en la carpeta de datos."),
 Verify=>{if self.smoke{assert!(self.tabs.len()==2&&self.gaming()&&self.tabs[1].protected&&i==0&&self.tabs[0].sleep==0&&entries(&self.config,"history").len()==1&&entries(&self.config,"favorites").len()==1);self.tabs[0].view.as_ref().unwrap().evaluate_script("document.title='Resumed'").unwrap();}}
 }
        if passive {
            self.stale.get_or_insert_with(Instant::now);
        } else {
            self.stale = None;
            self.sync(focus);
        }
        true
    }
}
fn bounds(w: i32, h: i32) -> wry::Rect {
    wry::Rect {
        position: wry::dpi::PhysicalPosition::new(0, BAR).into(),
        size: wry::dpi::PhysicalSize::new(w.max(1) as u32, (h - BAR).max(1) as u32).into(),
    }
}

unsafe fn click(hwnd: HWND, target: Action) {
    let p = SCENE.with_borrow(|s| {
        let r = s
            .labels
            .iter()
            .find(|r| std::mem::discriminant(&r.5) == std::mem::discriminant(&target))
            .unwrap()
            .0;
        ((r.left + r.right) / 2 + (((r.top + r.bottom) / 2) << 16)) as isize
    });
    SendMessageW(hwnd, WM_LBUTTONDOWN, 1, p);
    SendMessageW(hwnd, WM_LBUTTONUP, 0, p);
}
fn main() {
    unsafe {
        use windows_sys::Win32::{
            Graphics::GdiPlus::*,
            System::{Com::*, LibraryLoader::GetModuleHandleW},
        };
        CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _);
        let mut token = 0;
        let mut init = GdiplusStartupInput::default();
        init.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &init, null_mut());
        let smoke = std::env::args().any(|a| a == "--smoke");
        let root = if smoke || bench() {
            std::env::temp_dir().join(format!("rift-test-{}", std::process::id()))
        } else {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Rift/0.2")
        };
        fs::create_dir_all(&root).unwrap();
        let mut lock = session::lock(&root);
        // Un cierre inesperado deja aquí su motivo. No sale del equipo.
        let report = root.join("errores.txt");
        std::panic::set_hook(Box::new(move |e| {
            let _ = fs::write(&report, format!("RIFT {}\r\n{e}\r\n", env!("CARGO_PKG_VERSION")));
        }));
        if std::env::args().any(|a| a == "--uninstall") {
            install::uninstall(&root, lock);
            return;
        }
        let link = system::argument();
        // Con RIFT ya abierto se usa esa ventana: dos a la vez gastarían el doble y se pisarían los ajustes.
        if lock.is_none() && system::hand_over(&root, link.as_deref().unwrap_or("")) {
            return;
        }
        if !root.join("montana.png").exists() {
            let _ = fs::write(root.join("montana.png"), include_bytes!("mountain.png"));
        }
        let _ = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("juegos.txt"));
        let own = root.join("bloqueo.txt");
        if !own.exists() {
            let _ = fs::write(
                &own,
                "# Dominios que quieres bloquear además de los incluidos en RIFT. Uno por línea.\r\n",
            );
        }
        let extra = fs::read_to_string(root.join("juegos.txt"))
            .unwrap_or_default()
            .lines()
            .map(|s| s.trim().to_lowercase())
            .collect();
        let saved = fs::read(root.join("state.json")).ok();
        let config = saved
            .as_ref()
            .and_then(|b| serde_json::from_slice::<Value>(b).ok())
            .filter(|v| v.is_object());
        if saved.is_some() && config.is_none() && lock.is_some() {
            // Ajustes ilegibles: se apartan en lugar de escribir encima.
            let _ = fs::rename(root.join("state.json"), root.join("state-roto.json"));
        }
        let broken = saved.is_some() && config.is_none();
        let mut config = config
            .unwrap_or_else(|| json!({"ads":true,"auto":true,"record":true,"meter":true,"idle":5}));
        if broken {
            // No es la primera vez: no hay que volver a ofrecer la instalación.
            config["setup"] = json!(true);
        }
        lang::set(config["lang"].as_u64().unwrap_or(0) as usize);
        if !smoke && !bench() && !install::offer(&root, &mut config, &mut lock) {
            return;
        }
        let module = GetModuleHandleW(null_mut());
        let class = wide("RiftNative05");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            hIcon: LoadIconW(module, 101usize as *const u16),
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("RIFT").as_ptr(),
            WS_POPUP
                | WS_THICKFRAME
                | WS_SYSMENU
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_CLIPCHILDREN,
            ((GetSystemMetrics(SM_CXSCREEN) - 1240) / 2).max(0),
            ((GetSystemMetrics(SM_CYSCREEN) - 800) / 2).max(0),
            1240.min(GetSystemMetrics(SM_CXSCREEN)),
            800.min(GetSystemMetrics(SM_CYSCREEN) - 48),
            null_mut(),
            null_mut(),
            module,
            null_mut(),
        );
        assert!(!hwnd.is_null());
        design::corners(hwnd);
        system::sign(hwnd, &root);
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null_mut(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            0,
            0,
            100,
            24,
            hwnd,
            null_mut(),
            module,
            null_mut(),
        );
        let font = font(16);
        SendMessageW(edit, WM_SETFONT, font as usize, 1);
        let search = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null_mut(),
            WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            100,
            24,
            hwnd,
            null_mut(),
            module,
            null_mut(),
        );
        SendMessageW(search, WM_SETFONT, font as usize, 1);
        design::field(search);
        design::field(edit);
        design::assets(&root);
        let choice = config["lang"].as_u64().unwrap_or(0) as usize;
        lang::set(choice);
        seek::set(config["engine"].as_u64().unwrap_or(0) as usize);
        let args = if choice == 0 {
            BROWSER_ARGS.to_owned()
        } else {
            format!("{BROWSER_ARGS} --lang={}", lang::code())
        };
        let hide = !config["no_rtc"].as_bool().unwrap_or(false);
        let args = args + if hide { safe::HIDE } else { "" };
        let mut app = App {
            args,
            leaving: vec![],
            closed: vec![],
            slide: Cell::new(None),
            first: Cell::new(0),
            ready: None,
            asked: None,
            news: None,
            full: None,
            popup: None,
            panel: 0,
            query: String::new(),
            searching: false,
            mini: None,
            search,
            win: Window(hwnd),
            edit,
            tabs: vec![Tab::default()],
            active: 0,
            next: 0,
            ctx: WebContext::new(Some(root.join("Profile"))),
            filter: Rc::default(),
            root,
            config,
            meter: Default::default(),
            hushed: false,
            manual: false,
            pinned: false,
            extra,
            last_url: String::new(),
            smoke,
            lock,
            session: String::new(),
            slow: false,
            scroll: Cell::new(0),
            section: Cell::new(0),
            dirty: Cell::new(false),
            stale: None,
            toned: 0,
            shown: Cell::default(),
            warm: None,
        };
        app.shield();
        let _ = app.filter.list.set(block::domains(
            &fs::read_to_string(app.root.join("bloqueo.txt")).unwrap_or_default(),
        ));
        app.rescue();
        down::load(&app.config["downs"]);
        app.site_icons();
        app.load_logos();
        if app.lock.is_some() && !smoke && !bench() {
            if update::clean() {
                app.news = Some(lang::fill("RIFT se ha actualizado a la versión {}.", &[env!("CARGO_PKG_VERSION")]));
            }
            system::refresh();
            install::refresh();
        }
        if let Some(u) = link {
            queue(External(u));
        }
        app.background();
        anim::STILL.store(app.on("no_anim"), std::sync::atomic::Ordering::Relaxed);
        // Si Windows se apagó con RIFT abierto, quedó pendiente.
        if app.on("wipe") && app.lock.is_some() {
            app.forget();
        }
        app.meter.sample(&app.extra);
        app.sync(true);
        let show = if smoke {
            SW_HIDE
        } else if cfg!(feature = "probe") {
            SW_SHOWNA
        } else {
            SW_SHOW
        };
        ShowWindow(hwnd, show);
        SetTimer(hwnd, 77, if bench() { 3000 } else { 5000 }, None);
        if smoke {
            use std::io::{Read, Write};
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/", listener.local_addr().unwrap());
            std::thread::spawn(move || {
                for conn in listener.incoming() {
                    if let Result::Ok(mut c) = conn {
                        let mut buf = [0; 4096];
                        let _ = c.read(&mut buf);
                        let _=c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<script>fetch('/rift-test-ad').then(r=>{if(r.status===403)document.title='RiftReady'})</script>");
                    }
                }
            });
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(20));
                std::process::exit(42)
            });
            app.filter
                .test_url
                .replace(Some(format!("{url}rift-test-ad")));
            for n in [0, 1, 2, 3, 4, 5, 6, 7, 0] {
                app.handle(Set("theme", n));
                SCENE.with_borrow(|s| {
                    assert_eq!(s.theme, n);
                    assert_eq!(s.photo.is_none(), n >= 3);
                    assert_eq!(s.scene.is_some(), n > 3);
                    assert!(s.icons.iter().all(|i| !i.0.is_null()));
                });
            }
            app.handle(Panel(1));
            SCENE.with_borrow(|s| {
                assert_eq!(
                    s.labels.iter().filter(|r| matches!(r.5, Chart(_))).count(),
                    2
                )
            });
            app.handle(Panel(2));
            app.handle(Dismiss);
            app.handle(Settings);
            let eco = app.on("ultra");
            let shown = || SCENE.with_borrow(|s| s.rows.len());
            for n in 0..settings::SECTIONS.len() {
                app.handle(Section(n));
                assert!(shown() > 1);
                app.handle(Scroll(999));
                assert!(shown() > 1);
            }
            app.handle(Toggle("ultra"));
            assert_ne!(app.on("ultra"), eco);
            app.handle(Toggle("ultra"));
            app.handle(Dismiss);
            assert_eq!(shown(), 0);
            app.query = "you".into();
            app.searching = true;
            app.layout();
            app.suggest();
            assert!(pop::shown(pop::LIST) && pop::chosen().is_none());
            pop::step(true);
            assert!(matches!(pop::chosen(), Some(Go(u)) if u.contains("youtube.com")));
            pop::step(false);
            assert!(pop::chosen().is_none());
            app.handle(Unlist);
            assert!(!pop::shown(pop::LIST));
            SetWindowTextW(search, wide(&url).as_ptr());
            click(hwnd, Submit);
        }
        if bench() {
            queue(Go("https://www.youtube.com/".into()))
        }
        // `hello` lo deja la instalación: quien ya usaba RIFT no la ve.
        let alive = smoke || bench() || app.lock.is_none() || !app.on("hello") || app.hello();
        let mut samples = 0;
        let mut msg = MSG::default();
        'outer: while alive {
            while let Some(action) = QUEUE.with_borrow_mut(|q| q.pop_front()) {
                if bench() && matches!(action, Tick) {
                    samples += 1;
                    let m = &app.meter;
                    let line = format!(
                        "{} {} ws={} private={} commit={} title={}\n",
                        samples,
                        m.text,
                        m.ws >> 20,
                        m.private >> 20,
                        m.commit >> 20,
                        app.tabs[0].title
                    );
                    use std::io::Write;
                    let _ = fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(if base() { "base.log" } else { "eco.log" })
                        .unwrap()
                        .write_all(line.as_bytes());
                    if samples >= 10 {
                        break 'outer;
                    }
                }
                if !app.handle(action) {
                    break 'outer;
                }
            }
            // Varios avisos seguidos se dibujan una sola vez, sin esperar más de 50 ms.
            if app.stale.is_some_and(|t| {
                t.elapsed().as_millis() >= 50
                    || PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE) == 0
            }) {
                app.refresh();
                continue;
            }
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            if msg.message == WM_KEYDOWN
                && (msg.hwnd == hwnd || msg.hwnd == edit || msg.hwnd == search)
            {
                let k = msg.wParam as u32;
                if k == 27 {
                    queue(Dismiss);
                    continue;
                }
                if (k == 38 || k == 40) && msg.hwnd != hwnd && pop::shown(pop::LIST) {
                    pop::step(k == 40);
                    continue;
                }
                if k == 13 && msg.hwnd != hwnd {
                    if let Some(a) = pop::chosen() {
                        queue(a);
                        continue;
                    }
                }
                if let Some(a) = shortcut(k) {
                    queue(a);
                    continue;
                }
                if msg.hwnd == search && k == 13 {
                    queue(Submit);
                    continue;
                }
                if msg.hwnd == search && k == 65 && GetKeyState(VK_CONTROL as _) < 0 {
                    SendMessageW(search, 0xb1, 0, -1);
                    continue;
                }
                if msg.hwnd == edit && k == 13 {
                    let mut b = vec![0; GetWindowTextLengthW(edit) as usize + 1];
                    let n = GetWindowTextW(edit, b.as_mut_ptr(), b.len() as _);
                    queue(Go(String::from_utf16_lossy(&b[..n as usize])));
                    continue;
                }
                if msg.hwnd == edit && k == 65 && GetKeyState(VK_CONTROL as _) < 0 {
                    queue(Focus);
                    continue;
                }
            }
            TranslateMessage(&msg);
            APP.with(|a| a.set(&app));
            DispatchMessageW(&msg);
            APP.with(|a| a.set(null_mut()));
        }
        pop::hide(pop::LIST);
        app.settle();
        app.keep_shots();
        app.keep_logos();
        if app.on("wipe") && app.lock.is_some() {
            app.forget();
        }
        app.end_session();
        down::clear();
            safe::clear();
        let ready = app.ready.take().filter(|_| !app.on("no_update"));
        drop(app);
        DestroyWindow(hwnd);
        DeleteObject(font);
        wallpaper(null_mut(), None, None);
        // Ningún hilo puede usar GDI+ después de cerrarlo.
        for job in ui::JOBS.take() {
            let _ = job.join();
        }
        SCENE.with_borrow_mut(|s| *s = Scene::default());
        GdiplusShutdown(token);
        CoUninitialize();
        update::finish(&ready);
    }
}
#[test]
fn policy() {
    assert!(should_sleep(false, 5, 0, true, false));
    assert!(!should_sleep(true, 600, 1, true, true));
    assert!(should_sleep(false, 31, 5, false, true));
    assert!(!should_sleep(false, 10, 5, false, false));
}
#[test]
fn library() {
    let mut c = json!({});
    remember(&mut c, "history", "a", false);
    remember(&mut c, "history", "a", false);
    assert_eq!(entries(&c, "history"), ["a"]);
    for _ in 0..2 {
        remember(&mut c, "favorites", "a", true)
    }
    assert!(entries(&c, "favorites").is_empty())
}
fn allowed(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        matches!(u.scheme(), "http" | "https")
            && u.has_host()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
/// Versión traducida de una página pública, a través de Google Traductor.
fn translated(url: &str) -> Option<String> {
    // El destino es el idioma de RIFT.
    let u = Url::parse(url).ok().filter(|_| allowed(url))?;
    let Some(url::Host::Domain(host)) = u.host() else {
        return None;
    };
    // Las direcciones internas no existen para el servicio y no deben salir de la red.
    let private = [".local", ".localhost", ".lan", ".home", ".internal", ".test"];
    if !host.contains('.')
        || private.iter().any(|p| host.ends_with(p))
        || host.ends_with(".translate.goog")
        || host == "translate.google.com"
    {
        return None;
    }
    let mut t = Url::parse("https://translate.google.com/translate").ok()?;
    t.query_pairs_mut()
        .append_pair("sl", "auto")
        .append_pair("tl", lang::target())
        .append_pair("u", url);
    Some(t.to_string())
}
#[test]
fn translation() {
    assert_eq!(
        translated("https://example.org/a?b=1&c=2").unwrap(),
        "https://translate.google.com/translate?sl=auto&tl=es&u=https%3A%2F%2Fexample.org%2Fa%3Fb%3D1%26c%3D2"
    );
    for u in ["http://localhost/", "http://192.168.1.1/", "http://nas.local/", "https://a-org.translate.goog/", ""] {
        assert!(translated(u).is_none(), "{u}");
    }
}
fn address(input: &str) -> String {
    let s = input.trim();
    if allowed(s) {
        return Url::parse(s).unwrap().to_string();
    }
    if !s.contains(char::is_whitespace)
        && !s.contains("://")
        && (s.split('/').next().unwrap_or("").contains('.') || s.starts_with("localhost"))
    {
        let candidate = format!("https://{s}");
        if allowed(&candidate) {
            return candidate;
        }
    }
    seek::url(s)
}
#[test]
fn navigation() {
    assert!(allowed("https://example.org"));
    assert!(!allowed("file:///C:/"));
    assert!(!allowed("javascript:alert(1)"));
    assert_eq!(address("example.org"), "https://example.org");
    assert_eq!(address("a & b"), "https://duckduckgo.com/?q=a+%26+b");
}
