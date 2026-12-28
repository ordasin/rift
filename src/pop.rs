//! Ventanas flotantes propias: sugerencias, avisos y etiquetas de ayuda.
//! Se dibujan una sola vez por cambio, con esquinas y sombra suaves, y nunca quitan el foco.
use super::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

pub const LIST: usize = 0;
pub const TOAST: usize = 1;
pub const TIP: usize = 2;
/// Vista previa de una pestaña.
pub const CARD: usize = 3;
pub const CARD_W: i32 = 264;
/// Hueco alrededor del panel para la sombra.
const M: i32 = 16;
const ROW: i32 = 42;
const PAD: i32 = 7;
const PANEL: u32 = 0x1b1b20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Search,
    Web,
    Tab,
    Star,
    Clock,
}
#[derive(Clone)]
pub struct Hit {
    pub kind: Kind,
    pub text: String,
    pub note: String,
    pub pic: Option<Rc<design::Picture>>,
    pub action: Action,
}
#[derive(Default)]
struct List {
    owner: HWND,
    hits: Vec<Hit>,
    term: String,
    at: (i32, i32, i32),
    color: u32,
    sel: usize,
    /// Dónde estaba el ratón al dibujar: si no se mueve, no cambia la selección.
    mouse: (i32, i32),
}
thread_local! {
    static WINDOWS: Cell<[HWND; 4]> = const { Cell::new([null_mut(); 4]) };
    static LATE: RefCell<Option<String>> = const { RefCell::new(None) };
    static STATE: RefCell<List> = RefCell::default();
}
unsafe fn window(kind: usize, owner: HWND) -> HWND {
    let mut all = WINDOWS.with(Cell::get);
    if all[kind].is_null() {
        let module = GetModuleHandleW(null_mut());
        let class = wide("RiftPop");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let through = if kind == LIST { 0 } else { WS_EX_TRANSPARENT };
        all[kind] = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | through,
            class.as_ptr(),
            null_mut(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            module,
            null_mut(),
        );
        WINDOWS.with(|w| w.set(all));
    }
    all[kind]
}
pub unsafe fn hide(kind: usize) {
    let hwnd = WINDOWS.with(Cell::get)[kind];
    if !hwnd.is_null() && IsWindowVisible(hwnd) != 0 {
        ShowWindow(hwnd, SW_HIDE);
    }
    if kind == LIST {
        // Los iconos deben soltarse antes de cerrar GDI+.
        STATE.with_borrow_mut(|l| l.hits.clear());
    }
}
pub unsafe fn shown(kind: usize) -> bool {
    let hwnd = WINDOWS.with(Cell::get)[kind];
    !hwnd.is_null() && IsWindowVisible(hwnd) != 0
}
/// Distancia con signo al borde de un rectángulo redondeado: negativa por dentro.
fn distance(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let qx = (x - w / 2.).abs() - w / 2. + r;
    let qy = (y - h / 2.).abs() - h / 2. + r;
    qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - r
}
/// Color y opacidad finales de un píxel, ya multiplicados como pide Windows.
fn blend(px: u32, x: i32, y: i32, w: i32, h: i32, r: f32) -> u32 {
    let (fx, fy, fw, fh) = (x as f32 + 0.5, y as f32 + 0.5, w as f32, h as f32);
    let d = distance(fx, fy, fw, fh, r);
    if d < -1. {
        return px | 0xff000000;
    }
    let solid = (0.5 - d).clamp(0., 1.);
    let far = (distance(fx, fy - 5., fw, fh, r) / (M - 5) as f32).clamp(0., 1.);
    let shade = 0.45 * (1. - far) * (1. - far);
    let alpha = ((solid + (1. - solid) * shade) * 255.) as u32;
    let c = |s: u32| ((px >> s & 255) as f32 * solid) as u32;
    alpha << 24 | c(16) << 16 | c(8) << 8 | c(0)
}
#[test]
fn soft_edges() {
    let at = |x, y| blend(0xffffff, x, y, 200, 100, 18.);
    assert_eq!(at(100, 50), 0xffffffff);
    // La esquina recortada solo conserva sombra negra, y el margen acaba transparente.
    assert_eq!(at(0, 0) & 0xffffff, 0);
    assert_eq!(at(-M, 50) >> 24, 0);
    assert_eq!(at(100, 100 + M - 1) >> 24, 0);
}
/// Opacidad mientras aparece: arranca al mostrarse y llega a 255 en una décima de segundo.
unsafe fn level(hwnd: HWND) -> u8 {
    thread_local! {static BORN: RefCell<Vec<(HWND, Instant)>> = RefCell::default();}
    BORN.with_borrow_mut(|b| {
        if IsWindowVisible(hwnd) == 0 {
            b.retain(|v| v.0 != hwnd);
            b.push((hwnd, Instant::now()));
        }
        let age = b.iter().find(|v| v.0 == hwnd).map_or(1., |v| v.1.elapsed().as_secs_f32() * 9.);
        (40. + 215. * age.min(1.)) as u8
    })
}
unsafe fn present(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, r: f32, draw: &dyn Fn(HDC)) {
    let (fw, fh) = (w + 2 * M, h + 2 * M);
    let mut info: BITMAPINFO = std::mem::zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = fw;
    info.bmiHeader.biHeight = -fh;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut bits = null_mut();
    let dc = CreateCompatibleDC(null_mut());
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if !bmp.is_null() {
        let old = SelectObject(dc, bmp);
        SetViewportOrgEx(dc, M, M, null_mut());
        SetBkMode(dc, TRANSPARENT as _);
        ui::fill(dc, rect(0, 0, w, h), PANEL);
        draw(dc);
        SetViewportOrgEx(dc, 0, 0, null_mut());
        GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (fw * fh) as usize);
        for (n, px) in pixels.iter_mut().enumerate() {
            let n = n as i32;
            *px = blend(*px & 0xffffff, n % fw - M, n / fw - M, w, h, r);
        }
        let mode = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: level(hwnd),
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &POINT { x: x - M, y: y - M },
            &SIZE { cx: fw, cy: fh },
            dc,
            &POINT { x: 0, y: 0 },
            0,
            &mode,
            ULW_ALPHA,
        );
        SelectObject(dc, old);
        DeleteObject(bmp);
        if IsWindowVisible(hwnd) == 0 {
            raise(hwnd);
            SetTimer(hwnd, 2, USER_TIMER_MINIMUM, None);
        }
    }
    DeleteDC(dc);
}
/// Enseña la ventana justo encima de RIFT. Con `ShowWindow` quedaría sobre todas las demás,
/// también las aplicaciones que tapan a RIFT.
unsafe fn raise(hwnd: HWND) {
    let owner = GetWindow(hwnd, GW_OWNER);
    let over = |w: HWND| GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
    let mut after = GetWindow(owner, GW_HWNDPREV);
    // Detrás de una ventana fija heredaría su sitio, por encima de todo.
    if after.is_null() || after != hwnd && over(after) && !over(owner) {
        after = HWND_TOP;
    }
    // Si ya está en su sitio, no puede ponerse detrás de sí misma.
    let still = if after == hwnd { SWP_NOZORDER } else { 0 };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW | still;
    SetWindowPos(hwnd, after, 0, 0, 0, 0, flags);
}
/// RIFT es la aplicación con la que se está trabajando.
pub unsafe fn front(owner: HWND) -> bool {
    cfg!(feature = "probe") || GetForegroundWindow() == owner
}
/// Aviso que llega con RIFT detrás de otra aplicación: se guarda para cuando vuelva.
pub fn later(s: &str) {
    LATE.set(Some(s.into()));
}
pub fn late() -> Option<String> {
    LATE.take()
}
unsafe fn text(dc: HDC, s: &str, r: RECT, color: u32, align: u32) {
    let mut r = r;
    SetTextColor(dc, rgb(color));
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
}
unsafe fn extent(dc: HDC, s: &str) -> i32 {
    let w: Vec<u16> = s.encode_utf16().collect();
    let mut size = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut size);
    size.cx
}
/// Divide un texto alrededor de la primera coincidencia, sin distinguir mayúsculas.
fn split<'a>(s: &'a str, term: &str) -> (&'a str, &'a str, &'a str) {
    let term: Vec<char> = term.trim().to_lowercase().chars().collect();
    let low = |c: char| c.to_lowercase().next().unwrap_or(c);
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    if !term.is_empty() {
        for (n, part) in chars.windows(term.len()).enumerate() {
            if part.iter().zip(&term).all(|((_, a), b)| low(*a) == *b) {
                let end = chars.get(n + term.len()).map_or(s.len(), |c| c.0);
                return (&s[..chars[n].0], &s[chars[n].0..end], &s[end..]);
            }
        }
    }
    (s, "", "")
}
#[test]
fn match_is_found() {
    assert_eq!(split("Canción Ñu", "ñU"), ("Canción ", "Ñu", ""));
    assert_eq!(split("YouTube", "tub"), ("You", "Tub", "e"));
    assert_eq!(split("abc", "zz"), ("abc", "", ""));
    assert_eq!(split("a", "largo"), ("a", "", ""));
}
unsafe fn draw_list(l: &List, dc: HDC) {
    let w = l.at.2;
    let fonts = [ui::font(15), ui::glyphs(16), ui::font(13)];
    let old = SelectObject(dc, fonts[0]);
    for (n, hit) in l.hits.iter().enumerate() {
        let y = PAD + n as i32 * ROW;
        let on = n == l.sel;
        if on {
            design::round(dc, rect(PAD, y + 1, w - 2 * PAD, ROW - 2), 12., 0x303039, None);
            design::round(dc, rect(PAD + 4, y + 13, 3, ROW - 26), 1.5, l.color, None);
        }
        if let Some(pic) = &hit.pic {
            pic.draw(dc, 22., (y + ROW / 2 - 9) as f32, 18.);
        } else {
            SelectObject(dc, fonts[1]);
            let glyph = match hit.kind {
                Kind::Search => "\u{e721}",
                Kind::Web => "\u{e774}",
                Kind::Tab => "\u{e737}",
                Kind::Star => "\u{e735}",
                Kind::Clock => "\u{e81c}",
            };
            let tint = if hit.kind == Kind::Star || on { l.color } else { 0xa6a6b2 };
            text(dc, glyph, rect(17, y, 28, ROW), tint, DT_CENTER);
        }
        // La acción se nombra a la derecha solo donde aporta algo.
        SelectObject(dc, fonts[2]);
        let hint = match hit.kind {
            Kind::Tab => "Cambiar a la pestaña",
            _ if on => "Intro",
            _ => "",
        };
        let hint = &tr(hint)[..];
        let mut right = w - 22;
        if !hint.is_empty() {
            let size = extent(dc, hint);
            let tint = if hit.kind == Kind::Tab { l.color } else { 0x9a9aa6 };
            text(dc, hint, rect(right - size - 2, y, size + 4, ROW), tint, DT_RIGHT);
            right -= size + 18;
        }
        let mut x = 56;
        SelectObject(dc, fonts[0]);
        let (a, b, c) = if n == 0 { (&hit.text[..], "", "") } else { split(&hit.text, &l.term) };
        for (part, tint) in [(a, 0xf5f5fa), (b, l.color), (c, 0xf5f5fa)] {
            if !part.is_empty() && x < right {
                text(dc, part, rect(x, y, right - x, ROW), tint, DT_LEFT);
                x += extent(dc, part);
            }
        }
        if !hit.note.is_empty() && x + 50 < right {
            SelectObject(dc, fonts[2]);
            text(dc, &tr(&hit.note), rect(x + 12, y + 1, right - x - 12, ROW), 0x9a9aa6, DT_LEFT);
        }
    }
    SelectObject(dc, old);
    for f in fonts {
        DeleteObject(f);
    }
}
unsafe fn redraw() {
    STATE.with_borrow_mut(|l| {
        if l.hits.is_empty() {
            return;
        }
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        l.mouse = (p.x, p.y);
        let (x, y, w) = l.at;
        let h = l.hits.len() as i32 * ROW + 2 * PAD;
        let hwnd = window(LIST, l.owner);
        present(hwnd, x, y, w, h, 18., &|dc| unsafe { draw_list(l, dc) });
    });
}
/// `at` es la esquina superior izquierda en la pantalla y el ancho.
pub unsafe fn list(owner: HWND, at: (i32, i32, i32), hits: Vec<Hit>, term: &str, color: u32) {
    STATE.with_borrow_mut(|l| {
        *l = List {
            owner,
            hits,
            term: term.into(),
            at,
            color,
            ..Default::default()
        }
    });
    redraw();
}
pub unsafe fn step(down: bool) {
    STATE.with_borrow_mut(|l| {
        let n = l.hits.len().max(1);
        l.sel = (l.sel + if down { 1 } else { n - 1 }) % n;
    });
    redraw();
}
/// Acción de la fila elegida con las flechas o el ratón. La primera equivale a lo escrito.
pub unsafe fn chosen() -> Option<Action> {
    if !shown(LIST) {
        return None;
    }
    STATE.with_borrow(|l| {
        l.hits
            .get(l.sel)
            .filter(|_| l.sel > 0)
            .map(|h| h.action.clone())
    })
}
pub unsafe fn toast(owner: HWND, s: &str) {
    let s = &tr(s);
    hide(TIP);
    let hwnd = window(TOAST, owner);
    let mut c = RECT::default();
    GetClientRect(owner, &mut c);
    let mut p = POINT { x: 0, y: 0 };
    ClientToScreen(owner, &mut p);
    let f = ui::font(15);
    let dc = GetDC(null_mut());
    let old = SelectObject(dc, f);
    let mut r = rect(0, 0, (c.right - 120).clamp(200, 460), 0);
    let flags = DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL;
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | DT_CALCRECT);
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    let (w, h) = (r.right + 74, r.bottom + 30);
    let color = SCENE.with_borrow(|s| s.color);
    let (x, y) = (p.x + (c.right - w) / 2, p.y + c.bottom - h - 34);
    present(hwnd, x, y, w, h, 18., &|dc| unsafe {
        let icon = ui::glyphs(18);
        let old = SelectObject(dc, icon);
        text(dc, "\u{e946}", rect(16, 0, 28, h), color, DT_CENTER);
        SelectObject(dc, f);
        SetTextColor(dc, rgb(0xf5f5fa));
        let mut area = rect(52, 14, r.right + 4, h - 14);
        DrawTextW(dc, wide(s).as_ptr(), -1, &mut area, flags);
        SelectObject(dc, old);
        DeleteObject(icon);
    });
    DeleteObject(f);
    SetTimer(hwnd, 1, 2500 + 55 * s.chars().count() as u32, None);
}
/// `x` es el centro y `y` el borde superior, en la pantalla.
pub unsafe fn tip(owner: HWND, x: i32, y: i32, s: &str) {
    if shown(TIP) || shown(LIST) || !front(owner) {
        return;
    }
    let hwnd = window(TIP, owner);
    let f = ui::font(13);
    let dc = GetDC(null_mut());
    let old = SelectObject(dc, f);
    let w = (extent(dc, s) + 24).min(420);
    SelectObject(dc, old);
    ReleaseDC(null_mut(), dc);
    let mut r = RECT::default();
    GetWindowRect(owner, &mut r);
    let x = (x - w / 2).min(r.right - w - 8).max(r.left + 8);
    present(hwnd, x, y, w, 30, 10., &|dc| unsafe {
        let old = SelectObject(dc, f);
        text(dc, s, rect(10, 0, w - 20, 30), 0xf5f5fa, DT_CENTER);
        SelectObject(dc, old);
    });
    DeleteObject(f);
}
/// Título, dominio y, si la hay, imagen de la página. `x` e `y` son su esquina en la pantalla.
pub unsafe fn card(owner: HWND, x: i32, y: i32, title: &str, host: &str, pic: Option<Rc<design::Picture>>) {
    if shown(LIST) || !front(owner) {
        return;
    }
    let hwnd = window(CARD, owner);
    let mut r = RECT::default();
    GetWindowRect(owner, &mut r);
    let x = x.min(r.right - CARD_W - 8).max(r.left + 8);
    let head = if host.is_empty() { 38 } else { 56 };
    let image = pic.as_ref().map(|p| p.height(CARD_W - 16));
    let h = head + image.map_or(0, |i| i + 8);
    let fonts = [ui::font(14), ui::font(12)];
    present(hwnd, x, y, CARD_W, h, 14., &|dc| unsafe {
        let old = SelectObject(dc, fonts[0]);
        text(dc, title, rect(14, 9, CARD_W - 28, 20), 0xf5f5fa, DT_LEFT);
        SelectObject(dc, fonts[1]);
        text(dc, host, rect(14, 29, CARD_W - 28, 18), 0x9a9aa6, DT_LEFT);
        SelectObject(dc, old);
        if let (Some(p), Some(i)) = (&pic, image) {
            let area = rect(8, head, CARD_W - 16, i);
            design::paper(dc, area, 8., p, area, 0, 0x30ffffff);
        }
    });
    for f in fonts {
        DeleteObject(f);
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            let (x, y) = (lp as i16 as i32 - M, (lp >> 16) as i16 as i32 - M - PAD);
            let mut moved = false;
            let mut picked = None;
            STATE.with_borrow_mut(|l| {
                let n = (y / ROW) as usize;
                if y < 0 || x < 0 || x >= l.at.2 || n >= l.hits.len() {
                    return;
                }
                if msg == WM_LBUTTONUP {
                    picked = Some(l.hits[n].action.clone());
                } else if l.mouse != (p.x, p.y) && l.sel != n {
                    l.sel = n;
                    moved = true;
                }
            });
            if moved {
                redraw();
            }
            if let Some(a) = picked {
                queue(a);
            }
            0
        }
        WM_TIMER if wp == 2 => {
            let alpha = level(hwnd);
            let mode = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let none = null_mut();
            UpdateLayeredWindow(hwnd, none, null_mut(), null_mut(), none, null_mut(), 0, &mode, ULW_ALPHA);
            if alpha == 255 || IsWindowVisible(hwnd) == 0 {
                KillTimer(hwnd, 2);
            }
            0
        }
        WM_TIMER => {
            KillTimer(hwnd, 1);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
