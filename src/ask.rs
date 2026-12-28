//! Preguntas y mensajes con el aspecto de RIFT. Esperan respuesta, como los de Windows.
use super::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

const PANEL: u32 = 0x1b1b20;
const W: i32 = 460;
struct Box {
    text: String,
    /// Rótulo, zona y si es el principal.
    buttons: Vec<(String, RECT, bool)>,
    height: i32,
    field: Option<RECT>,
    hot: Option<usize>,
    color: u32,
    answer: Option<bool>,
    /// Se ha cerrado sin pulsar ningún botón.
    shut: bool,
}
thread_local! {
    static NOW: RefCell<Option<Box>> = const { RefCell::new(None) };
    static SHUT: Cell<bool> = const { Cell::new(false) };
}

unsafe fn paint(hwnd: HWND, dc: HDC) {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    ui::fill(dc, r, PANEL);
    SetBkMode(dc, TRANSPARENT as _);
    NOW.with_borrow(|b| {
        let Some(b) = b else { return };
        let (body, bold) = (ui::font(15), ui::font(-15));
        let old = SelectObject(dc, body);
        design::round(dc, rect(24, 22, 26, 4), 2., b.color, None);
        SetTextColor(dc, rgb(0xf5f5fa));
        let mut area = rect(24, 40, W - 48, b.height);
        let flags = DT_WORDBREAK | DT_NOPREFIX;
        DrawTextW(dc, wide(&b.text).as_ptr(), -1, &mut area, flags);
        if let Some(f) = b.field {
            design::round(dc, f, 14., 0x101012, Some(0x5a5a64));
        }
        for (n, (label, r, main)) in b.buttons.iter().enumerate() {
            let over = b.hot == Some(n);
            let base = if *main { b.color } else { 0x2c2c34 };
            let color = if over { design::mix(base, 0xffffff, 14) } else { base };
            design::round(dc, *r, 13., color, None);
            SelectObject(dc, if *main { bold } else { body });
            let dark = *main && design::luma(b.color) > 100;
            SetTextColor(dc, rgb(if dark { 0x101010 } else { 0xf5f5fa }));
            let mut a = *r;
            let flags = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
            DrawTextW(dc, wide(label).as_ptr(), -1, &mut a, flags);
        }
        SelectObject(dc, old);
        DeleteObject(body);
        DeleteObject(bold);
    });
}
fn close() {
    NOW.with_borrow_mut(|b| {
        if let Some(b) = b {
            (b.answer, b.shut) = (Some(false), true);
        }
    });
}
fn answer(yes: bool) {
    NOW.with_borrow_mut(|b| {
        if let Some(b) = b {
            b.answer = Some(yes);
        }
    });
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
            let old = SelectObject(mem, bmp);
            paint(hwnd, mem);
            BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
            let mut done = None;
            NOW.with_borrow_mut(|b| {
                let Some(b) = b else { return };
                let hot = b.buttons.iter().position(|(_, r, _)| {
                    x >= r.left && x < r.right && y >= r.top && y < r.bottom
                });
                if hot != b.hot {
                    b.hot = hot;
                    InvalidateRect(hwnd, null_mut(), 0);
                }
                if msg == WM_LBUTTONUP {
                    done = hot.map(|n| b.buttons[n].2);
                }
            });
            if let Some(yes) = done {
                answer(yes);
            }
            0
        }
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, rgb(0xfafafa));
            SetBkColor(wp as HDC, rgb(0x101012));
            SetDCBrushColor(wp as HDC, rgb(0x101012));
            GetStockObject(DC_BRUSH) as isize
        }
        WM_CLOSE => {
            close();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
/// Devuelve lo escrito (o un texto vacío si no hay campo) al aceptar, y `None` al cancelar.
unsafe fn run(owner: HWND, text: &str, yes: &str, no: Option<&str>, input: Option<&str>) -> Option<String> {
    let text = tr(text);
    let f = ui::font(15);
    let dc = GetDC(null_mut());
    let old = SelectObject(dc, f);
    let mut r = rect(0, 0, W - 48, 0);
    let flags = DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT;
    DrawTextW(dc, wide(&text).as_ptr(), -1, &mut r, flags);
    let mut y = 40 + r.bottom + 20;
    let field = input.map(|_| rect(24, y - 6, W - 48, 42));
    if field.is_some() {
        y += 54;
    }
    let mut buttons = vec![];
    let mut right = W - 24;
    for (label, main) in [Some((yes, true)), no.map(|n| (n, false))].into_iter().flatten() {
        let label = tr(label).trim_end_matches('…').to_owned();
        let mut m = rect(0, 0, 0, 0);
        DrawTextW(dc, wide(&label).as_ptr(), -1, &mut m, DT_CALCRECT | DT_SINGLELINE);
        let w = (m.right + 40).max(104);
        buttons.push((label, rect(right - w, y, w, 38), main));
        right -= w + 10;
    }
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    let height = y + 60;
    NOW.set(Some(Box {
        text,
        buttons,
        height: r.bottom,
        field,
        hot: None,
        color: SCENE.with_borrow(|s| s.color),
        answer: None,
        shut: false,
    }));
    let module = GetModuleHandleW(null_mut());
    let class = wide("RiftAsk");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: module,
        lpszClassName: class.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let mut o = RECT::default();
    if owner.is_null() {
        // Sin ventana detrás, al centro de la pantalla.
        (o.right, o.bottom) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    } else {
        GetWindowRect(owner, &mut o);
    }
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        wide("RIFT").as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        (o.left + o.right - W) / 2,
        (o.top + o.bottom - height) / 2,
        W,
        height,
        owner,
        null_mut(),
        module,
        null_mut(),
    );
    if hwnd.is_null() {
        DeleteObject(f);
        NOW.set(None);
        return None;
    }
    design::corners(hwnd);
    let mut edit = null_mut();
    if let (Some(r), Some(start)) = (field, input) {
        edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide(start).as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            r.left + 14,
            r.top + 10,
            r.right - r.left - 28,
            22,
            hwnd,
            null_mut(),
            module,
            null_mut(),
        );
        SendMessageW(edit, WM_SETFONT, f as usize, 1);
        SendMessageW(edit, 0xb1, 0, -1);
    }
    EnableWindow(owner, 0);
    ShowWindow(hwnd, SW_SHOW);
    if owner.is_null() {
        SetForegroundWindow(hwnd);
    }
    SetFocus(if edit.is_null() { hwnd } else { edit });
    let mut msg = MSG::default();
    let yes = loop {
        if let Some(a) = NOW.with_borrow(|b| b.as_ref().and_then(|b| b.answer)) {
            break a;
        }
        if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
            PostQuitMessage(0);
            break false;
        }
        if msg.message == WM_KEYDOWN && (msg.hwnd == hwnd || msg.hwnd == edit) {
            match msg.wParam {
                13 => answer(true),
                27 => close(),
                _ => {}
            }
            if matches!(msg.wParam, 13 | 27) {
                continue;
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    };
    let mut typed = String::new();
    if !edit.is_null() {
        let mut b = [0u16; 2048];
        let n = GetWindowTextW(edit, b.as_mut_ptr(), 2048);
        typed = String::from_utf16_lossy(&b[..n as usize]).trim().to_owned();
    }
    // Antes de destruirla: si no, Windows activaría otra aplicación.
    EnableWindow(owner, 1);
    DestroyWindow(hwnd);
    DeleteObject(f);
    SHUT.set(NOW.take().is_none_or(|b| b.shut));
    yes.then_some(typed)
}
pub unsafe fn confirm(owner: HWND, text: &str, yes: &str) -> bool {
    run(owner, text, yes, Some("Cancelar"), None).is_some()
}
/// Dos salidas y ninguna si se cierra. Intro elige la primera.
pub unsafe fn pick(owner: HWND, text: &str, first: &str, second: &str) -> Option<bool> {
    let yes = run(owner, text, first, Some(second), None).is_some();
    (yes || !SHUT.get()).then_some(yes)
}
pub unsafe fn tell(owner: HWND, text: &str) {
    run(owner, text, "Aceptar", None, None);
}
pub unsafe fn input(owner: HWND, text: &str, start: &str) -> Option<String> {
    run(owner, text, "Aceptar", Some("Cancelar"), Some(start)).filter(|s| !s.is_empty())
}
