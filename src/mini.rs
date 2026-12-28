use super::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
thread_local! {
 static PLAYER:RefCell<std::rc::Weak<WebView>>=RefCell::default();
 static TOOL:Cell<HWND>=const{Cell::new(null_mut())};
 static PREV:Cell<Option<RECT>>=const{Cell::new(None)};
 static GHOST:Cell<bool>=const{Cell::new(false)};
 static HOTKEY:Cell<bool>=const{Cell::new(false)};
 /// Pestaña que ocupa la ventana flotante.
 static OWNER:Cell<Option<usize>>=const{Cell::new(None)};
 static LAST:Cell<(i32,i32,u8)>=const{Cell::new((-1,-1,0))};
}
pub struct Mini {
    pub hwnd: HWND,
    pub tab: Tab,
    pub index: usize,
    /// Se añadió una pestaña vacía para no despertar a la vecina hibernada.
    blank: bool,
}
const M: i32 = 5;
pub fn holds(id: usize) -> bool {
    OWNER.with(Cell::get) == Some(id)
}
fn button(w: i32, x: i32) -> i32 {
    let d = (w / 10).clamp(21, 36);
    if x < 4 * d {
        x / d
    } else if x >= w - 4 * d {
        4 + (x - (w - 4 * d)) / d
    } else {
        -1
    }
}
#[test]
fn compact_controls() {
    for w in [210, 280, 464, 900] {
        let d = (w / 10).clamp(21, 36);
        assert_eq!(button(w, 5), 0);
        assert_eq!(button(w, 4 * d + 1), -1);
        assert_eq!(button(w, w - 5), 7)
    }
}
unsafe fn eval(js: &str) {
    if let Some(v) = PLAYER.with_borrow(|p| p.upgrade()) {
        let _=v.evaluate_script(&format!("(()=>{{if(!['www.youtube.com','youtube.com'].includes(location.hostname))return;const v=document.querySelector('#movie_player video.html5-main-video');if(v){{{js}}}}})()"));
    }
}
pub unsafe fn full(hwnd: HWND) {
    let saved = PREV.with(|p| p.take());
    let mut r = RECT::default();
    if let Some(old) = saved {
        r = old;
        eval("if(document.fullscreenElement)document.exitFullscreen().catch(()=>{});")
    } else {
        let mut m = MONITORINFO::default();
        m.cbSize = size_of::<MONITORINFO>() as _;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m);
        GetWindowRect(hwnd, &mut r);
        PREV.with(|p| p.set(Some(r)));
        r = m.rcMonitor;
    }
    SetWindowPos(
        hwnd,
        HWND_TOP,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_NOZORDER | SWP_FRAMECHANGED,
    );
}
/// La página avisa de que se arrastra el vídeo y Windows mueve la ventana.
pub unsafe fn drag(id: usize) {
    let hwnd = window();
    let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
        VK_RBUTTON
    } else {
        VK_LBUTTON
    };
    // Si el botón ya se soltó, la ventana se quedaría pegada al ratón.
    if hwnd.is_null()
        || OWNER.with(Cell::get) != Some(id)
        || PREV.with(Cell::get).is_some()
        || GetAsyncKeyState(button as i32) >= 0
    {
        return;
    }
    let mut p = POINT::default();
    GetCursorPos(&mut p);
    ReleaseCapture();
    PostMessageW(
        hwnd,
        WM_NCLBUTTONDOWN,
        HTCAPTION as usize,
        ((p.y as i16 as isize) << 16) | (p.x as u16 as isize),
    );
}
unsafe fn tool(hwnd: HWND, visible: bool) {
    let t = TOOL.with(Cell::get);
    if t.is_null() {
        return;
    }
    if !visible {
        ShowWindow(t, SW_HIDE);
        return;
    }
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    SetWindowPos(
        t,
        HWND_TOP,
        M,
        M,
        r.right - 2 * M,
        34,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}
unsafe extern "system" fn toolbar(t: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let hwnd = GetParent(t);
    let mut r = RECT::default();
    GetClientRect(t, &mut r);
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(t, &mut ps);
            let brush = CreateSolidBrush(rgb(0x15151b));
            FillRect(dc, &r, brush);
            DeleteObject(brush);
            let f = CreateFontW(
                -15,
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
            let old = SelectObject(dc, f);
            SetBkMode(dc, TRANSPARENT as _);
            let d = (r.right / 10).clamp(21, 36);
            let pinned = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            for (n, label) in [
                "\u{e768}\u{e769}",
                "\u{e738}",
                "\u{e710}",
                "\u{e740}",
                if pinned { "\u{e718}" } else { "\u{e77a}" },
                "\u{e7b3}",
                "\u{e8a7}",
                "\u{e711}",
            ]
            .iter()
            .enumerate()
            {
                let mut a = rect(
                    if n < 4 {
                        n as i32 * d
                    } else {
                        r.right - (8 - n as i32) * d
                    },
                    0,
                    d,
                    34,
                );
                SetTextColor(
                    dc,
                    if n == 4 && pinned {
                        rgb(0xff563b)
                    } else {
                        0xffffff
                    },
                );
                DrawTextW(
                    dc,
                    wide(label).as_ptr(),
                    -1,
                    &mut a,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            if r.right > 365 {
                let namefont = font(13);
                SelectObject(dc, namefont);
                let mut a = rect(4 * d, 0, r.right - 8 * d, 34);
                SetTextColor(dc, rgb(0xbebec9));
                DrawTextW(
                    dc,
                    wide("R I F T").as_ptr(),
                    -1,
                    &mut a,
                    DT_CENTER | DT_SINGLELINE | DT_VCENTER,
                );
                SelectObject(dc, f);
                DeleteObject(namefont);
            }
            SelectObject(dc, old);
            DeleteObject(f);
            EndPaint(t, &ps);
            0
        }
        WM_LBUTTONDOWN => {
            if button(r.right, lp as i16 as i32) == -1 {
                ReleaseCapture();
                SendMessageW(
                    hwnd,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    GetMessagePos() as isize,
                );
            }
            0
        }
        WM_MOUSEWHEEL => {
            queue(Alpha(if (wp >> 16) as i16 > 0 { 10 } else { -10 }));
            0
        }
        WM_LBUTTONDBLCLK => {
            full(hwnd);
            0
        }
        WM_LBUTTONUP => {
            match button(r.right, lp as i16 as i32) {
                0 => eval("if(v.paused)v.play().catch(()=>{});else v.pause();"),
                1 => eval("v.volume=Math.max(0,v.volume-.1)"),
                2 => eval("v.muted=false;v.volume=Math.min(1,v.volume+.1)"),
                3 => full(hwnd),
                4 => {
                    toggle_pin(hwnd);
                    InvalidateRect(t, null_mut(), 0);
                }
                5 => queue(Ghost),
                6 | 7 => queue(Dock),
                _ => {}
            }
            0
        }
        _ => DefWindowProcW(t, msg, wp, lp),
    }
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_NCCALCSIZE => 0,
        // Sin esto, Windows pinta su marco gris clásico al activar la ventana o cambiar su orden.
        WM_NCPAINT => 0,
        WM_NCACTIVATE => 1,

        WM_NCHITTEST => design::edge(hwnd, lp, M).unwrap_or(HTCAPTION as _),
        WM_NCLBUTTONDBLCLK => {
            full(hwnd);
            0
        }
        WM_CLOSE => {
            queue(Dock);
            0
        }
        WM_GETMINMAXINFO => {
            (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 220, y: 146 };
            0
        }
        WM_HOTKEY => {
            match wp {
                1 => queue(Ghost),
                2 => eval("if(v.paused)v.play().catch(()=>{});else v.pause();"),
                _ => {}
            }
            0
        }
        WM_TIMER if wp == 35 => {
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            let mut r = RECT::default();
            GetWindowRect(hwnd, &mut r);
            let inside = p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom;
            LAST.with(|v| {
                let (x, y, n) = v.get();
                let age = if inside && (x != p.x || y != p.y) {
                    0
                } else {
                    n.saturating_add(1)
                };
                if age == 0 && n >= 10 {
                    tool(hwnd, true)
                } else if age == 10 {
                    tool(hwnd, false)
                }
                v.set((p.x, p.y, age));
            });
            0
        }
        WM_SIZE => {
            if wp != 1 {
                if let Some(v) = PLAYER.with_borrow(|p| p.upgrade()) {
                    resize(hwnd, &v, false);
                }
                tool(hwnd, !ghost());
                LAST.with(|s| s.set((-1, -1, 0)));
            }
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, 35);
            UnregisterHotKey(hwnd, 1);
            UnregisterHotKey(hwnd, 2);
            GHOST.with(|g| g.set(false));
            HOTKEY.with(|g| g.set(false));
            TOOL.with(|t| t.set(null_mut()));
            PREV.with(|p| p.set(None));
            OWNER.with(|o| o.set(None));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn resize(hwnd: HWND, v: &WebView, force: bool) {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    let mut child = RECT::default();
    let m = if PREV.with(Cell::get).is_some() { 0 } else { M };
    let w = (r.right - 2 * m).max(1);
    let h = (r.bottom - 2 * m).max(1);
    if !force && GetClientRect(v.hwnd().0, &mut child) != 0 && child.right == w && child.bottom == h
    {
        return;
    }
    let _ = v.set_bounds(wry::Rect {
        position: wry::dpi::PhysicalPosition::new(m, m).into(),
        size: wry::dpi::PhysicalSize::new(w as u32, h as u32).into(),
    });
}
pub fn ghost() -> bool {
    GHOST.with(Cell::get)
}
/// Sin transparencia se retira WS_EX_LAYERED para que Windows componga el vídeo directamente.
unsafe fn look(hwnd: HWND, percent: usize) {
    let ghost = ghost();
    let percent = if ghost { percent.min(60) } else { percent };
    let mut style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & !(WS_EX_LAYERED | WS_EX_TRANSPARENT);
    if percent < 100 || ghost {
        style |= WS_EX_LAYERED;
    }
    if ghost {
        style |= WS_EX_TRANSPARENT | WS_EX_TOPMOST;
    }
    SetWindowLongW(hwnd, GWL_EXSTYLE, style as i32);
    if style & WS_EX_LAYERED != 0 {
        SetLayeredWindowAttributes(hwnd, 0, (percent * 255 / 100) as u8, LWA_ALPHA);
    }
}
unsafe fn window() -> HWND {
    let t = TOOL.with(Cell::get);
    if t.is_null() {
        t
    } else {
        GetParent(t)
    }
}
pub unsafe fn opacity(percent: usize) {
    let hwnd = window();
    if !hwnd.is_null() {
        look(hwnd, percent);
    }
}
/// Los clics atraviesan la ventana. Solo se activa si el atajo para salir está disponible.
pub unsafe fn set_ghost(on: bool, percent: usize) -> bool {
    let hwnd = window();
    if hwnd.is_null() || on && !HOTKEY.with(Cell::get) {
        return false;
    }
    GHOST.with(|g| g.set(on));
    look(hwnd, percent);
    tool(hwnd, !on);
    LAST.with(|s| s.set((-1, -1, 0)));
    if on {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        KillTimer(hwnd, 35);
    } else {
        SetTimer(hwnd, 35, 180, None);
    }
    true
}
pub unsafe fn verify_ghost(hwnd: HWND) {
    let style = || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    HOTKEY.with(|h| h.set(true));
    assert!(set_ghost(true, 100));
    let both = WS_EX_LAYERED | WS_EX_TRANSPARENT;
    assert_eq!(style() & both, both);
    assert!(set_ghost(false, 100));
    assert_eq!(style() & both, 0);
    opacity(50);
    assert_eq!(style() & both, WS_EX_LAYERED);
    opacity(100);
    assert_eq!(style() & both, 0);
}
pub unsafe fn toggle_pin(hwnd: HWND) {
    let pinned = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
    SetWindowPos(
        hwnd,
        if pinned { HWND_NOTOPMOST } else { HWND_TOPMOST },
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
    InvalidateRect(hwnd, null_mut(), 0);
}
impl App {
    pub unsafe fn pop_out(&mut self) {
        if let Some(m) = &self.mini {
            ShowWindow(m.hwnd, SW_RESTORE);
            SetForegroundWindow(m.hwnd);
            return;
        }
        let t = &self.tabs[self.active];
        let Some(v) = &t.view else { return };
        if !engine::watch(&t.url) && !self.smoke {
            return;
        }
        let module = GetModuleHandleW(null_mut());
        let class = wide("RiftFloatingVideo");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
            style: CS_DBLCLKS,
            hInstance: module,
            hIcon: LoadIconW(module, 101usize as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        });
        let mut area = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let mut place = rect(area.right - 500, area.bottom - 356, 480, 274);
        if let Some([x, y, w, h]) = self.config["mini"]
            .as_array()
            .map(|a| a.iter().filter_map(|n| n.as_i64()).map(|n| n as i32).collect::<Vec<_>>())
            .and_then(|a| <[i32; 4]>::try_from(a).ok())
        {
            // Un monitor desconectado no debe dejar el vídeo fuera de la pantalla.
            let old = rect(x, y, w.clamp(220, 7680), h.clamp(146, 4320));
            if !MonitorFromRect(&old, MONITOR_DEFAULTTONULL).is_null() {
                place = old;
            }
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            class.as_ptr(),
            wide("RIFT   /   YouTube").as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN | WS_SYSMENU | WS_MINIMIZEBOX,
            place.left,
            place.top,
            place.right - place.left,
            place.bottom - place.top,
            null_mut(),
            null_mut(),
            module,
            null_mut(),
        );
        if hwnd.is_null() {
            self.notify("No se pudo crear el minirreproductor.");
            return;
        }
        if v.reparent(hwnd as isize).is_err() {
            DestroyWindow(hwnd);
            self.notify("No se pudo separar la vista.");
            return;
        }
        design::corners(hwnd);
        let cname = wide("RiftVideoControls05");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(toolbar),
            style: CS_DBLCLKS,
            hInstance: module,
            lpszClassName: cname.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            ..Default::default()
        });
        let strip = CreateWindowExW(
            0,
            cname.as_ptr(),
            null_mut(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            M,
            M,
            470,
            34,
            hwnd,
            null_mut(),
            module,
            null_mut(),
        );
        TOOL.with(|t| t.set(strip));
        OWNER.with(|o| o.set(Some(t.id)));
        tool(hwnd, true);
        LAST.with(|s| s.set((-1, -1, 0)));
        SetTimer(hwnd, 35, 180, None);
        if !self.smoke {
            let keys = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            HOTKEY.with(|h| h.set(RegisterHotKey(hwnd, 1, keys, 71) != 0));
            RegisterHotKey(hwnd, 2, keys, 80);
        }
        look(hwnd, self.alpha());
        PLAYER.with_borrow_mut(|p| *p = Rc::downgrade(v));
        resize(hwnd, v, true);
        let _ = v.evaluate_script(include_str!("mini.js"));
        let index = self.active;
        let tab = self.tabs.remove(index);
        let next = index.min(self.tabs.len().saturating_sub(1));
        let blank = self.tabs.get(next).is_none_or(Tab::unloaded);
        self.active = next;
        if blank {
            self.active = self.tabs.len();
            self.tabs.push(Tab::default());
        }
        self.mini = Some(Mini {
            hwnd,
            tab,
            index,
            blank,
        });

        if !self.smoke {
            ShowWindow(hwnd, SW_SHOW);
        }
    }
    pub unsafe fn dock(&mut self) {
        let Some(m) = &self.mini else { return };
        // Tras un cierre del motor web no hay página que devolver.
        let v = m.tab.view.clone();
        if v.as_ref().is_some_and(|v| v.reparent(self.win.0 as isize).is_err()) {
            self.notify("No se pudo devolver el vídeo a RIFT.");
            return;
        }
        if PREV.with(Cell::get).is_some() {
            full(m.hwnd);
        }
        let mut r = RECT::default();
        if IsIconic(m.hwnd) == 0 && GetWindowRect(m.hwnd, &mut r) != 0 {
            self.config["mini"] = json!([r.left, r.top, r.right - r.left, r.bottom - r.top]);
        }
        if let Some(v)=v{let _=v.evaluate_script("document.querySelector('style[data-rift-mini]')?.remove();window.dispatchEvent(new Event('resize'));");}
        PLAYER.with_borrow_mut(|p| *p = std::rc::Weak::new());
        let m = self.mini.take().unwrap();
        DestroyWindow(m.hwnd);
        if m.blank
            && self
                .tabs
                .last()
                .is_some_and(|t| t.url.is_empty() && !t.protected)
        {
            self.tabs.pop();
        }
        self.active = m.index.min(self.tabs.len());
        self.tabs.insert(self.active, m.tab);
        if !self.smoke {
            if IsIconic(self.win.0) != 0 {
                ShowWindow(self.win.0, SW_RESTORE);
            }
            SetForegroundWindow(self.win.0);
        }
    }
}

pub unsafe fn fullscreen(hwnd: HWND, on: bool) {
    if on != PREV.with(Cell::get).is_some() {
        full(hwnd);
    }
}
pub unsafe fn verify(hwnd: HWND) {
    let bar = TOOL.with(Cell::get);
    assert!(!bar.is_null());
    assert_eq!(GetParent(bar), hwnd);
    SendMessageW(bar, WM_LBUTTONDBLCLK, 0, 0);
    assert!(PREV.with(Cell::get).is_some());
    SendMessageW(bar, WM_LBUTTONDBLCLK, 0, 0);
    assert!(PREV.with(Cell::get).is_none());
    for _ in 0..14 {
        SendMessageW(hwnd, WM_TIMER, 35, 0);
    }
    assert_eq!(GetWindowLongW(bar, GWL_STYLE) as u32 & WS_VISIBLE, 0);
    tool(hwnd, true);
    assert_ne!(GetWindowLongW(bar, GWL_STYLE) as u32 & WS_VISIBLE, 0);
}
