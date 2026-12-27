#![windows_subsystem = "windows"]
mod design;
mod engine;
mod mini;
mod perf;
mod session;
mod settings;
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
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};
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
    Toggle(&'static str),
    Set(&'static str, usize),
    Favorite,
    Library(bool),
    Clear,
    Downloads,
    Changed(usize),
    Title(usize, String),
    Open(String),
    Paused(usize, bool),
    AllTabs,
    Help,
    Verify,
    VideoFull(usize, bool),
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
unsafe fn shortcut(key: u32) -> Option<Action> {
    if key == 116 {
        return Some(Reload);
    }
    if GetKeyState(VK_CONTROL as _) < 0 && GetKeyState(VK_MENU as _) >= 0 {
        return Some(match key {
            84 => New,
            87 => Close(usize::MAX),
            76 => Focus,
            68 => Favorite,
            72 => Library(false),
            74 => Downloads,
            66 => Library(true),
            82 => Reload,
            9 => Select(usize::MAX),
            188 => Settings,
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
}
struct App {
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
    manual: bool,
    pinned: bool,
    extra: Vec<String>,
    last_url: String,
    smoke: bool,
    lock: Option<fs::File>,
    session: String,
    slow: bool,
    scroll: Cell<usize>,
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
    unsafe fn notify(&self, s: &str) {
        MessageBoxW(
            self.win.0,
            wide(s).as_ptr(),
            wide("RIFT 0.6").as_ptr(),
            MB_OK,
        );
    }
    unsafe fn save(&self) -> bool {
        let tmp = self.root.join("state.tmp");
        if fs::write(&tmp, self.config.to_string())
            .and_then(|_| fs::rename(tmp, self.root.join("state.json")))
            .is_err()
        {
            self.notify("No se pudieron guardar los cambios.");
            return false;
        }
        true
    }
    unsafe fn background(&self) {
        let path = match self.num("wall") {
            0 => match self.num("theme") {
                1 => Some(self.root.join("design05/phantom.png")),
                2 => Some(self.root.join("design05/ice.png")),
                3 => None,
                _ => Some(self.root.join("montana.png")),
            },
            3 => self.config["picture"].as_str().map(PathBuf::from),
            2 => Some(self.root.join("fondo.png")),
            _ => None,
        };
        wallpaper(path.as_deref());
    }
    unsafe fn layout(&self) {
        let mut r = RECT::default();
        GetClientRect(self.win.0, &mut r);
        let (w, h) = (r.right, r.bottom);
        if w < 1 || h < 1 {
            return;
        }
        let t = &self.tabs[self.active];
        let home = t.view.is_none();
        if SCENE.with_borrow(|s| s.home) != home {
            if home && self.mini.is_none() {
                self.background()
            } else {
                wallpaper(None)
            }
        }
        let theme = self.num("theme").min(3);
        let color = self.config["accent"]
            .as_u64()
            .map_or(design::ACCENTS[theme], |c| c as u32 & 0xffffff);
        let white = 0xf5f6fa;
        let muted = 0xbebec9;
        let dark = 0x101012;
        let video = engine::watch(&t.url);
        let floating = self.mini.is_some();
        let right = if home {
            104
        } else {
            if w > 900 {
                224
            } else {
                165
            }
        } + if video && w >= 930 { 78 } else { 0 }
            + if video || floating { 76 } else { 0 };
        let addr = w - 168 - right;
        MoveWindow(self.edit, 202, 59, (addr - 47).max(60), 24, 1);
        let body = if self.panel != 0 { w - 292 } else { w };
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
        let mut view_y = BAR;
        SCENE.with_borrow_mut(|s| {
            s.width = w;
            s.height = h;
            s.home = home;
            s.color = color;
            s.bg = 0x010101;
            s.theme = theme;
            s.body = body;
            s.labels.clear();
            s.rows.clear();
            s.progress = t.loading;
            s.tabs.clear();
            s.samples.clone_from(&self.meter.samples);
            s.add(rect(13, 10, 31, 24), "", -20, white, 0, Home);
            let meter = self.on("meter") && w > 858;
            let end = w - if meter { 466 } else { 332 };
            let pins = self.tabs.iter().take_while(|t| t.fixed).count();
            let mut x = 56;
            for (n, tab) in self.tabs.iter().enumerate().take(pins) {
                let active = n == self.active;
                s.tabs.insert(n, (tab.icon.clone(), tab.audio, active));
                s.add(
                    rect(x, 4, 36, 36),
                    session::initial(&tab.url),
                    -15,
                    if active { white } else { muted },
                    if active {
                        [0x262528, 0x2a2042, 0x193243, 0x232323][theme]
                    } else {
                        [0x1e1e21, 0x211933, 0x132938, 0x121212][theme]
                    },
                    Select(n),
                );
                x += 40;
            }
            let room = end - 64 - x;
            let slots = (room / 135).max(1) as usize;
            let first = pins + (self.active + 1).saturating_sub(pins + slots);
            let rest = self.tabs.len() - pins;
            let width = (room / rest.clamp(1, slots) as i32).clamp(110, 206);
            for (n, tab) in self.tabs.iter().enumerate().skip(first).take(slots) {
                let name = if !tab.title.is_empty() {
                    &tab.title
                } else if tab.url.is_empty() {
                    "Nueva pestaña"
                } else {
                    &tab.url
                };
                let prefix = if tab.protected {
                    "◆  "
                } else if tab.sleep == 2 {
                    "Zz  "
                } else if tab.unloaded() {
                    "☾  "
                } else {
                    ""
                };
                let active = n == self.active;
                s.tabs.insert(n, (tab.icon.clone(), tab.audio, active));
                s.add(
                    rect(x, 4, width - 4, 36),
                    format!("{prefix}{name}"),
                    14,
                    if active { white } else { muted },
                    if active {
                        [0x262528, 0x2a2042, 0x193243, 0x232323][theme]
                    } else {
                        0
                    },
                    Select(n),
                );
                s.add(rect(x + width - 32, 9, 24, 26), "", 13, muted, 0, Close(n));
                x += width;
            }
            s.add(rect(x, 5, 32, 34), "", 20, white, 0, New);
            if slots < rest {
                s.add(rect(x + 33, 5, 30, 34), "", 18, muted, 0, AllTabs)
            }
            if meter {
                s.add(
                    rect(w - 450, 4, 185, 36),
                    &self.meter.text,
                    13,
                    white,
                    0,
                    Panel(1),
                )
            } else {
                s.add(rect(w - 315, 5, 36, 35), "", 16, white, 0, Panel(1))
            }
            s.add(
                rect(w - 265, 6, 118, 32),
                if self.gaming() {
                    if self.manual {
                        "Gaming"
                    } else {
                        "Auto"
                    }
                } else {
                    "Gaming"
                },
                14,
                white,
                0,
                Game,
            );
            s.gaming = self.gaming();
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
                let large = w > 900;
                s.add(
                    rect(x, 52, if large { 94 } else { 37 }, 35),
                    if !large {
                        ""
                    } else if t.protected {
                        "Protegida"
                    } else {
                        "Proteger"
                    },
                    14,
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
                    s.add(rect(26, BAR + 21, 177, 49), time, -41, white, 0, Clock);
                    s.add(rect(26, BAR + 70, 238, 28), date, 17, white, 0, Clock);
                }
                let step = ((body - 24) / 4).min(120);
                let height = if h < 545 { 67 } else { 88 };
                if self.query.is_empty() || !self.searching || self.on("no_suggest") {
                    for (n, (name, url)) in design::SITES.into_iter().enumerate() {
                        s.add(
                            rect(
                                body / 2 - 2 * step + n as i32 * step + 8,
                                sy + if h < 545 { 62 } else { 84 },
                                step - 16,
                                height,
                            ),
                            name,
                            14,
                            white,
                            0x141418,
                            Go(url.into()),
                        )
                    }
                }
                s.add(
                    rect(body - 168, h - 52, 144, 36),
                    "✎   Personalizar",
                    14,
                    white,
                    0x111114,
                    Panel(2),
                );
            }
            if self.panel != 0 {
                self.drawer(s, body, h, color);
            }
            if !self.query.is_empty() && !self.on("no_suggest") {
                let central = self.searching && home;
                let (xx, mut yy, ww) = if central {
                    ((body - sw) / 2, sy + 54, sw)
                } else {
                    (164, BAR, addr.min(body - 168))
                };
                let mut choices = design::suggestions(&self.query, &self.config);
                choices.insert(0, self.query.clone());
                for (k, q) in choices.into_iter().enumerate() {
                    if yy + 34 > h - 6 || (home && !central && yy + 34 > sy) {
                        break;
                    }
                    s.add(
                        rect(xx, yy, ww, 34),
                        if k == 0 {
                            format!("Buscar o abrir   ·   {q}")
                        } else {
                            q.clone()
                        },
                        14,
                        white,
                        0x19191e,
                        Go(q),
                    );
                    yy += 35;
                }
                if !central {
                    view_y = yy;
                }
            }
        });
        InvalidateRect(self.win.0, null_mut(), 0);
        if let Some(v) = &t.view {
            let inset = if IsZoomed(self.win.0) != 0 { 0 } else { 4 };
            let mut b = bounds(body - inset * 2, h - (view_y - BAR) - inset);
            b.position = wry::dpi::PhysicalPosition::new(inset, view_y).into();
            let _ = v.set_bounds(b);
            if body < w {
                // La zona que libera la página se dibuja ya, sin dejar un hueco negro.
                InvalidateRect(self.win.0, &rect(body, BAR, w - body, h - BAR), 0);
                UpdateWindow(self.win.0);
            }
        }
    }
    unsafe fn sync(&mut self, focus: bool) {
        self.manage_views();
        self.open_or_focus(focus);
        self.remember_session();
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
    unsafe fn manage_views(&mut self) {
        let gaming = self.gaming();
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
                            t.protected,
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
        let theme = self.num("theme").min(3);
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
                builder.with_additional_browser_args(
                    BROWSER_ARGS,
                )
            };
            let v = builder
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
                .with_navigation_handler(|s| allowed(&s) || s == "about:blank")
                .with_new_window_req_handler(|s, _| {
                    if allowed(&s) {
                        queue(Open(s))
                    }
                    NewWindowResponse::Deny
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
            if let Ok(v) = v {
                if engine::attach(&v, id, self.filter.clone()).is_ok() && v.load_url(&t.url).is_ok()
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
            self.notify("No se pudo iniciar WebView2. Comprueba el runtime de Microsoft Edge.");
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
        if matches!(
            &a,
            Go(_) | Open(_) | Select(_) | Close(_) | New | Home | Float | Dock | Settings | Submit
        ) {
            self.query.clear();
        }
        match a{
 VideoFull(_,_)|NoneOp|Chart(_)|Clock=>return true,
 Minimize=>{ShowWindow(hwnd,SW_MINIMIZE);return true},
 Maximize=>{ShowWindow(hwnd,if IsZoomed(hwnd)==0{SW_MAXIMIZE}else{SW_RESTORE});return true},
 Panel(n)=>{self.panel=if n==self.panel{0}else{n};self.query.clear()},
 Favicon(id,pic)=>{if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){t.icon=pic}else{return true}},
 Audio(id,yes)=>{if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){t.audio=yes}else if let Some(m)=&mut self.mini{if m.tab.id==id{m.tab.audio=yes}}else{return true}},
 Suspend=>{let old=self.manual;self.manual=true;self.manage_views();self.manual=old;},
 Choose=>{if let Some(path)=design::pick(hwnd){self.config["picture"]=json!(path);self.config["wall"]=json!(3);if self.tabs[i].view.is_none(){self.background()}self.save();}},
 Dismiss=>{self.query.clear();self.panel=0},
 Typed(raw)=>{let field=raw as HWND;if GetFocus()!=field||self.on("no_suggest")||(field==self.edit&&self.last_url==self.tabs[i].url&&{let mut b=vec![0;GetWindowTextLengthW(field)as usize+1];let n=GetWindowTextW(field,b.as_mut_ptr(),b.len()as _);String::from_utf16_lossy(&b[..n as usize])==self.last_url}){return true}
 let mut buf=[0u16;512];let n=GetWindowTextW(field,buf.as_mut_ptr(),512);
 self.query=String::from_utf16_lossy(&buf[..n as usize]);self.searching=field==self.search;
 self.layout();return true},
 Quit=>{if self.mini.is_some(){ShowWindow(hwnd,SW_MINIMIZE);return true}return false},
 Float=>{self.pop_out();if let Some(m)=&self.mini{self.tune(&m.tab,true)}},
 Dock=>{let back=self.mini.is_some();self.dock();if back&&self.mini.is_none(){self.order_tabs();self.tune(&self.tabs[self.active],false);self.save();}focus=true},
 Ghost=>{if self.mini.is_none(){return true}if !mini::set_ghost(!mini::ghost(),self.alpha()){self.notify("Otra aplicación usa Ctrl + Alt + G. RIFT Ghost necesita ese atajo para poder desactivarse.")}self.layout();return true},
 Alpha(d)=>{let n=(self.alpha()as i32+d).clamp(20,100);if n as usize!=self.alpha(){self.config["alpha"]=json!(n);mini::opacity(n as usize)}return true},
 Download(id,start)=>{if let Some(t)=self.tabs.iter_mut().chain(self.mini.iter_mut().map(|m|&mut m.tab)).find(|t|t.id==id){t.downloads=if start{t.downloads+1}else{t.downloads.saturating_sub(1)}}return true},
 Hibernate=>{self.hibernate();},
 Loading(id,stage)=>{if let Some(n)=self.tabs.iter().position(|t|t.id==id){self.tabs[n].loading=stage;if let Some(v)=&self.tabs[n].view{engine::backdrop(v,if stage==30||stage==70{design::BARS[self.num("theme").min(3)]}else{0xffffff});}if n==self.active{SCENE.with_borrow_mut(|s|{s.progress=stage;InvalidateRect(hwnd,&rect(0,BAR-3,s.width,3),0);});}}return true},
 TabMenu(n)=>{if let Some(t)=self.tabs.get(n){let mut items=vec![(if t.fixed{"Soltar pestaña"}else{"Fijar pestaña"}.to_owned(),if t.fixed||allowed(&t.url){FixTab(n)}else{NoneOp})];if !t.fixed{items.push(("Cerrar pestaña".into(),Close(n)))}menu(hwnd,items)}return true},
 FixTab(n)=>{if !self.fix_tab(n){self.notify("Puedes fijar hasta 8 pestañas.");return true}},
 Accent=>{if let Some(c)=design::pick_color(hwnd,SCENE.with_borrow(|s|s.color)){self.config["accent"]=json!(design::legible(c));self.save();}},
 Boost=>{self.manual=true;self.panel=0;self.query.clear();self.hibernate();ShowWindow(hwnd,SW_MINIMIZE);self.manage_views()},
 Vault=>{self.vault_menu();return true},
 VaultStore=>{self.vault_store();focus=true},
 VaultOpen(n)=>{self.vault_open(n);focus=true},
 VaultDrop(n)=>{if MessageBoxW(hwnd,wide("¿Eliminar este grupo de RIFT Vault?").as_ptr(),wide("RIFT Vault").as_ptr(),MB_YESNO)==IDYES{if let Some(v)=self.config["vault"].as_array_mut().filter(|v|n<v.len()){v.remove(n);}self.save();}return true},


 Layout=>{let slow=IsIconic(hwnd)!=0;if slow!=self.slow&&!bench(){self.slow=slow;SetTimer(hwnd,77,if slow{15000}else{5000},None);}self.sync(false);return true},
 Tick=>{
 let old=self.gaming();
 self.meter.sample(&self.extra);
 self.manage_views();
 if IsIconic(hwnd)!=0{return true}
 if old!=self.gaming(){self.layout();return true}
 if self.panel==1{
 SCENE.with_borrow_mut(|s|{s.samples.clone_from(&self.meter.samples);let body=s.body;for (r,v,_,_,_,act)in &mut s.labels{if r.left>body&&matches!(act,NoneOp){if v.starts_with("RAM "){*v=format!("RAM     {} MiB",self.meter.private>>20);}else if v.starts_with("CPU "){*v=format!("CPU     {:.1} %",self.meter.cpu);}}}
 InvalidateRect(hwnd,&rect(body,BAR,s.width-body,s.height-BAR),0);});}
 SCENE.with_borrow_mut(|s|{for (r,v,_,_,_,act) in &mut s.labels{
 if matches!(act,Clock){let(time,date)=design::now();let next=if r.top==BAR+21{time}else{date};if next!=*v{*v=next;InvalidateRect(hwnd,r,0);}} if r.top==4&&matches!(act,Panel(1))&&r.right-r.left>100&&v!=&self.meter.text{v.clone_from(&self.meter.text);InvalidateRect(hwnd,r,0);}
 }});
 return true},
 New=>{self.active=self.tabs.len();self.tabs.push(Tab::default());focus=true},
 Close(index)=>{let n=if index==usize::MAX{i}else{index};if n>=self.tabs.len()||self.tabs[n].fixed{return true}
 self.tabs.remove(n);if self.tabs.is_empty(){self.tabs.push(Tab::default())}
 if n<i||self.active==self.tabs.len(){self.active-=1}focus=true},
 Select(n)=>{self.active=if n==usize::MAX{(i+1)%self.tabs.len()}else{n.min(self.tabs.len()-1)};focus=true},
 Search=>{SetFocus(self.search);return true}, Submit=>{let mut b=vec![0;GetWindowTextLengthW(self.search)as usize+1];let n=GetWindowTextW(self.search,b.as_mut_ptr(),b.len()as _);if n>0{queue(Go(String::from_utf16_lossy(&b[..n as usize])))}else{SetFocus(self.search);}return true}, Focus=>{SetFocus(self.edit);SendMessageW(self.edit,0xb1,0,-1);return true},
 Home=>{if self.tabs[i].view.is_some(){self.active=self.tabs.len();self.tabs.push(Tab::default());}focus=true},
 Open(s)=>{if allowed(&s){self.active=self.tabs.len();self.tabs.push(Tab{url:s,..Default::default()});focus=true}},
 Go(s)=>{if !s.trim().is_empty(){SetWindowTextW(self.search,wide("").as_ptr());let u=address(&s);let t=&mut self.tabs[i];if let Some(v)=&t.view{if v.load_url(&u).is_err(){self.notify("Dirección no válida.");return true}}else{t.url=u}focus=true}},
 Back|Forward|Reload=>{if let Some(v)=&self.tabs[i].view{let _=match a{Back=>v.go_back(),Forward=>v.go_forward(),_=>v.reload()};}},
 Pin=>{self.pinned=!self.pinned;SetWindowPos(hwnd,if self.pinned{HWND_TOPMOST}else{HWND_NOTOPMOST},0,0,0,0,SWP_NOMOVE|SWP_NOSIZE);},
 Game=>{if self.on("auto")&&self.meter.playing{self.config["auto"]=json!(false);self.manual=false;self.save();self.notify("Detección automática desactivada. Puedes volver a activarla en Ajustes.")}else{self.manual=!self.manual}},
 Protect=>self.tabs[i].protected=!self.tabs[i].protected,
 Settings=>{self.panel=if self.panel==3{0}else{3};self.scroll.set(0)},
 Scroll(d)=>{if self.panel==3{self.scroll.set(self.scroll.get().saturating_add_signed(d as isize));self.layout();}return true},
 Toggle(k)=>{self.query.clear();self.config[k]=json!(!self.on(k));self.filter.on.set(self.on("ads"));if k=="full_video"||k=="ultra"{for t in &self.tabs{self.tune(t,false)}if let Some(m)=&self.mini{self.tune(&m.tab,true)}}self.save();},
 Set(k,n)=>{if k=="wall"&&n==2&&!self.root.join("fondo.png").exists(){self.notify(&format!("Guarda una imagen PNG en {} y vuelve a elegir esta opción.",self.root.join("fondo.png").display()));return true}
 self.config[k]=json!(n);if k=="theme"{self.config["wall"]=json!(0);self.config["accent"]=Value::Null}if (k=="wall"||k=="theme")&&self.tabs[i].view.is_none(){self.background()}self.save();},
 Favorite=>{let u=&self.tabs[i].url;if allowed(u){remember(&mut self.config,"favorites",u,true);self.save();}else{queue(Library(true))}},
 Library(fav)=>{
 let key=if fav{"favorites"}else{"history"};let mut items=vec![(if fav{"FAVORITOS"}else{"HISTORIAL"}.to_owned(),NoneOp)];
 for u in entries(&self.config,key){items.push((u.chars().take(100).collect(),Open(u)))}
 if items.len()==1{items.push(("Sin páginas guardadas".into(),NoneOp))}
 if !fav{items.push(("Borrar historial…".into(),Clear))}
 menu(hwnd,items);return true},
 AllTabs=>{menu(hwnd,self.tabs.iter().enumerate().map(|(n,t)|(format!("{}  {}",n+1,if t.title.is_empty(){if t.url.is_empty(){"Nueva pestaña"}else{&t.url}}else{&t.title}),Select(n))).collect());return true},
 Clear=>{if MessageBoxW(hwnd,wide("¿Borrar las direcciones del historial de RIFT?").as_ptr(),wide("Historial").as_ptr(),MB_YESNO)==IDYES{self.config["history"]=json!([]);self.save();}},
 Downloads=>{if let Some(v)=&self.tabs[i].view{if !engine::downloads(v){self.notify("No se pudo abrir el panel de descargas.")}}else if let Some(n)=self.tabs.iter().position(|t|t.view.is_some()){queue(Select(n));queue(Downloads)}else{self.tabs[i].url="about:blank".into();self.tabs[i].title="Descargas".into();self.sync(true);if self.tabs[i].view.is_some(){queue(Downloads)}}return true},
 Changed(id)=>{let record=self.on("record");if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){
 if let Some(u)=t.view.as_ref().and_then(|v|v.url().ok()).filter(|u|allowed(u)){
 t.url=u.clone();if record&&entries(&self.config,"history").first()!=Some(&u){remember(&mut self.config,"history",&u,false);self.save();}
 }}if let Some(t)=self.tabs.iter().find(|t|t.id==id){self.tune(t,false)}},
 Title(id,s)=>{if self.smoke&&s=="Resumed"{assert!(self.filter.count.get()>0);assert!(engine::downloads(self.tabs[0].view.as_ref().unwrap()));self.pop_out();let m=self.mini.as_ref().unwrap();assert_eq!(GetParent(m.tab.view.as_ref().unwrap().hwnd().0),m.hwnd);assert_ne!(GetWindowLongW(m.hwnd,GWL_EXSTYLE)as u32&WS_EX_TOPMOST,0);for (w,h) in [(240,200),(860,535),(480,334)]{SetWindowPos(m.hwnd,null_mut(),0,0,w,h,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE);let mut r=RECT::default();GetClientRect(m.hwnd,&mut r);let mut child=RECT::default();GetClientRect(m.tab.view.as_ref().unwrap().hwnd().0,&mut child);assert_eq!((child.right,child.bottom),(r.right-10,r.bottom-10));}mini::verify(m.hwnd);mini::verify_ghost(m.hwnd);mini::toggle_pin(m.hwnd);assert_eq!(GetWindowLongW(m.hwnd,GWL_EXSTYLE)as u32&WS_EX_TOPMOST,0);self.dock();assert!(self.mini.is_none());assert_eq!(GetParent(self.tabs[0].view.as_ref().unwrap().hwnd().0),hwnd);self.verify_session();return false} if self.smoke&&s=="RiftReady"&&self.tabs.len()==1{click(hwnd,Favorite);click(hwnd,New);queue(Protect);click(hwnd,Game)} if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){if t.title==s{return true}t.title=s}},
 Paused(id,ok)=>{if self.smoke{assert!(ok);queue(Select(0));queue(Verify)} if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){if t.hidden.is_none()||t.protected{if let Some(v)=&t.view{engine::resume(v)}t.sleep=0}else{t.sleep=if ok{2}else{0};if !ok{return true}}}},
 Help=>self.notify("Ctrl + L   Dirección     Ctrl + T   Nueva pestaña\nCtrl + W   Cerrar         Ctrl + Tab   Siguiente\nCtrl + D   Favorito      Ctrl + B   Favoritos\nCtrl + J   Descargas   Ctrl + H   Historial\nF5   Recargar               Ctrl + ,   Ajustes\n\nVentana flotante: Ctrl + Alt + G   Ghost     Ctrl + Alt + P   Pausa\nRueda sobre su barra: opacidad\n\nGaming intenta suspender las pestañas ocultas sin audio. Protege las llamadas y los formularios importantes. Para añadir juegos, escribe un ejecutable por línea en juegos.txt en la carpeta de datos."),
 Verify=>{if self.smoke{assert!(self.tabs.len()==2&&self.gaming()&&self.tabs[1].protected&&i==0&&self.tabs[0].sleep==0&&entries(&self.config,"history").len()==1&&entries(&self.config,"favorites").len()==1);self.tabs[0].view.as_ref().unwrap().evaluate_script("document.title='Resumed'").unwrap();}}
 }
        self.sync(focus);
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
        if !root.join("montana.png").exists() {
            let _ = fs::write(root.join("montana.png"), include_bytes!("mountain.png"));
        }
        let _ = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root.join("juegos.txt"));
        let extra = fs::read_to_string(root.join("juegos.txt"))
            .unwrap_or_default()
            .lines()
            .map(|s| s.trim().to_lowercase())
            .collect();
        let config: Value = fs::read(root.join("state.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(|v| v.is_object())
            .unwrap_or_else(|| json!({"ads":true,"auto":true,"record":true,"meter":true,"idle":5}));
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
            wide("RIFT   /   0.6").as_ptr(),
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
        SendMessageW(
            edit,
            0x1501,
            1,
            wide("Buscar o escribir una URL").as_ptr() as isize,
        );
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
        SendMessageW(
            search,
            0x1501,
            1,
            wide("Buscar o escribir una URL").as_ptr() as isize,
        );
        design::field(search);
        design::field(edit);
        design::assets(&root);
        let lock = session::lock(&root);
        let mut app = App {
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
            manual: false,
            pinned: false,
            extra,
            last_url: String::new(),
            smoke,
            lock,
            session: String::new(),
            slow: false,
            scroll: Cell::new(0),
        };
        app.filter.on.set(app.on("ads"));
        app.rescue();
        app.background();
        app.meter.sample(&app.extra);
        app.sync(true);
        ShowWindow(hwnd, if smoke { SW_HIDE } else { SW_SHOW });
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
            for n in [0, 1, 2, 3, 0] {
                app.handle(Set("theme", n));
                SCENE.with_borrow(|s| {
                    assert_eq!(s.theme, n);
                    assert_eq!(s.image.is_null(), n == 3);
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
            assert!(shown() > 5);
            app.handle(Scroll(8));
            assert!(app.scroll.get() > 0);
            app.handle(Toggle("ultra"));
            assert_ne!(app.on("ultra"), eco);
            app.handle(Toggle("ultra"));
            app.handle(Scroll(999));
            assert!(shown() > 5);
            app.handle(Dismiss);
            assert_eq!(shown(), 0);
            SetWindowTextW(search, wide(&url).as_ptr());
            click(hwnd, Submit);
        }
        if bench() {
            queue(Go("https://www.youtube.com/".into()))
        }
        let mut samples = 0;
        let mut msg = MSG::default();
        'outer: loop {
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
        app.end_session();
        drop(app);
        DestroyWindow(hwnd);
        DeleteObject(font);
        wallpaper(None);
        SCENE.with_borrow_mut(|s| *s = Scene::default());
        GdiplusShutdown(token);
        CoUninitialize();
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
    let mut u = Url::parse("https://duckduckgo.com/").unwrap();
    u.query_pairs_mut().append_pair("q", s);
    u.to_string()
}
#[test]
fn navigation() {
    assert!(allowed("https://example.org"));
    assert!(!allowed("file:///C:/"));
    assert!(!allowed("javascript:alert(1)"));
    assert_eq!(address("example.org"), "https://example.org");
    assert_eq!(address("a & b"), "https://duckduckgo.com/?q=a+%26+b");
}
