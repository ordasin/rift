use super::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
thread_local! {
 static PLAYER:RefCell<std::rc::Weak<WebView>>=RefCell::default();
 static TOOL:Cell<HWND>=const{Cell::new(null_mut())};
 static PREV:Cell<Option<RECT>>=const{Cell::new(None)};
 static LAST:Cell<(i32,i32,u8)>=const{Cell::new((-1,-1,0))};
}
pub struct Mini {
    pub hwnd: HWND,
    pub tab: Tab,
    pub index: usize,
}
const M: i32 = 5;
fn button(w: i32, x: i32) -> i32 {
    let d = (w / 8).clamp(24, 36);
    if x < 4 * d {
        x / d
    } else if x >= w - 3 * d {
        4 + (x - (w - 3 * d)) / d
    } else {
        -1
    }
}
#[test]
fn compact_controls() {
    for w in [210, 280, 464, 900] {
        let d = (w / 8).clamp(24, 36);
        assert_eq!(button(w, 5), 0);
        assert_eq!(button(w, 4 * d + 1), -1);
        assert_eq!(button(w, w - 5), 6)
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
            let d = (r.right / 8).clamp(24, 36);
            let pinned = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            for (n, label) in [
                "\u{e768}\u{e769}",
                "\u{e738}",
                "\u{e710}",
                "\u{e740}",
                if pinned { "\u{e718}" } else { "\u{e77a}" },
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
                        r.right - (7 - n as i32) * d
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
                let mut a = rect(4 * d, 0, r.right - 7 * d, 34);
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
                5 | 6 => queue(Dock),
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
        WM_MOVING if PREV.with(Cell::get).is_none() => {
            let r = &mut *(lp as *mut RECT);
            let mut m = MONITORINFO::default();
            m.cbSize = size_of::<MONITORINFO>() as _;
            if GetMonitorInfoW(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST), &mut m) != 0 {
                let a = m.rcWork;
                let snap = |near: i32, far: i32| {
                    if near.abs() <= 20 {
                        near
                    } else if far.abs() <= 20 {
                        far
                    } else {
                        0
                    }
                };
                let dx = snap(a.left - r.left, a.right - r.right);
                let dy = snap(a.top - r.top, a.bottom - r.bottom);
                r.left += dx;
                r.right += dx;
                r.top += dy;
                r.bottom += dy;
            }
            1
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
                tool(hwnd, true);
                LAST.with(|s| s.set((-1, -1, 0)));
            }
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, 35);
            TOOL.with(|t| t.set(null_mut()));
            PREV.with(|p| p.set(None));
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
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            class.as_ptr(),
            wide("RIFT   /   YouTube").as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN | WS_SYSMENU | WS_MINIMIZEBOX,
            area.right - 500,
            area.bottom - 356,
            480,
            274,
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
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            20,
            &1i32 as *const _ as _,
            4,
        );
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            hwnd,
            33,
            &2i32 as *const _ as _,
            4,
        );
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
        tool(hwnd, true);
        LAST.with(|s| s.set((-1, -1, 0)));
        SetTimer(hwnd, 35, 180, None);
        PLAYER.with_borrow_mut(|p| *p = Rc::downgrade(v));
        resize(hwnd, v, true);
        let _ = v.evaluate_script(include_str!("mini.js"));
        let index = self.active;
        let tab = self.tabs.remove(index);
        self.mini = Some(Mini { hwnd, tab, index });
        if self.tabs.is_empty() {
            self.tabs.push(Tab::default())
        }
        self.active = index.min(self.tabs.len() - 1);

        if !self.smoke {
            ShowWindow(hwnd, SW_SHOW);
        }
    }
    pub unsafe fn dock(&mut self) {
        let Some(m) = &self.mini else { return };
        let v = m.tab.view.as_ref().unwrap();
        if v.reparent(self.win.0 as isize).is_err() {
            self.notify("No se pudo devolver el vídeo a RIFT.");
            return;
        }
        if PREV.with(Cell::get).is_some() {
            full(m.hwnd);
        }
        let _=v.evaluate_script("document.querySelector('style[data-rift-mini]')?.remove();window.dispatchEvent(new Event('resize'));");
        PLAYER.with_borrow_mut(|p| *p = std::rc::Weak::new());
        let m = self.mini.take().unwrap();
        DestroyWindow(m.hwnd);
        if self.tabs.len() == 1 && self.tabs[0].url.is_empty() && !self.tabs[0].protected {
            self.tabs.clear()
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
    let mut area = MONITORINFO::default();
    area.cbSize = size_of::<MONITORINFO>() as _;
    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut area);
    let mut r = rect(area.rcWork.right - 331, area.rcWork.bottom - 211, 320, 200);
    SendMessageW(hwnd, WM_MOVING, 0, (&mut r as *mut RECT) as isize);
    assert_eq!((r.right, r.bottom), (area.rcWork.right, area.rcWork.bottom));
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
