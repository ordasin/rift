use super::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
thread_local! {static PLAYER:RefCell<std::rc::Weak<WebView>>=RefCell::default();}
fn buttons(width: i32) -> (i32, i32) {
    (124.min(width / 2), 156.min(width - width / 2))
}
#[test]
fn compact_controls() {
    for w in [184, 220, 280, 464, 900] {
        let (a, b) = buttons(w);
        assert!(a + b <= w && a >= 80 && b >= 80)
    }
}
const STRIP: i32 = 32;
pub struct Mini {
    pub hwnd: HWND,
    pub tab: Tab,
    pub index: usize,
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_CLOSE => {
            queue(Dock);
            0
        }
        WM_GETMINMAXINFO => {
            (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 200, y: 166 };
            0
        }
        WM_SIZE => {
            if wp != 1 {
                let view = PLAYER.with_borrow(|p| p.upgrade());
                if let Some(v) = view {
                    resize(hwnd, &v, false);
                }
                InvalidateRect(hwnd, &rect(0, 0, lp as u16 as i32, STRIP), 0);
            }
            0
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            FillRect(
                dc,
                &rect(0, 0, r.right, STRIP),
                GetStockObject(BLACK_BRUSH) as HBRUSH,
            );
            let f = font(14);
            let old = SelectObject(dc, f);
            SetBkMode(dc, TRANSPARENT as _);
            let pinned = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
            let (left, right) = buttons(r.right);
            for (mut area, label, c) in [
                (
                    rect(0, 0, left, STRIP),
                    if pinned { "◆  Fijada" } else { "◇  Fijar" },
                    if pinned { 0xff624b } else { 0xffffff },
                ),
                (
                    rect(r.right - right, 0, right, STRIP),
                    if right < 125 {
                        "Volver ↗"
                    } else {
                        "Volver a RIFT  ↗"
                    },
                    0xffffff,
                ),
            ] {
                SetTextColor(dc, rgb(c));
                DrawTextW(
                    dc,
                    wide(label).as_ptr(),
                    -1,
                    &mut area,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            SelectObject(dc, old);
            DeleteObject(f);
            EndPaint(hwnd, &ps);
            0
        }
        WM_LBUTTONUP => {
            let x = lp as i16 as i32;
            let y = (lp >> 16) as i16 as i32;
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            if y >= 0 && y < STRIP {
                let (left, right) = buttons(r.right);
                if x < left {
                    toggle_pin(hwnd)
                } else if x >= r.right - right {
                    queue(Dock)
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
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
unsafe fn resize(hwnd: HWND, v: &WebView, force: bool) {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    let mut child = RECT::default();
    if !force
        && GetClientRect(v.hwnd().0, &mut child) != 0
        && GetParent(v.hwnd().0) == hwnd
        && child.right == r.right
        && child.bottom == r.bottom - STRIP
    {
        return;
    }
    let _ = v.set_bounds(wry::Rect {
        position: wry::dpi::PhysicalPosition::new(0, STRIP).into(),
        size: wry::dpi::PhysicalSize::new(r.right.max(1) as u32, (r.bottom - STRIP).max(1) as u32)
            .into(),
    });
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
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            area.right - 500,
            area.bottom - 356,
            480,
            334,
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
