//! Transiciones cortas: resaltes, marca de pestaña, paneles, fondos y carga.
//! Un hilo marca el paso con cada refresco del monitor, solo mientras algo se mueve.
//! En reposo no gasta nada.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use ui::HOT;

pub const FRAME: u32 = WM_APP + 78;
/// Turno del hilo que marca el paso. Los de turnos anteriores terminan.
static LIVE: AtomicUsize = AtomicUsize::new(0);
/// Hay un fotograma pendiente: no se acumulan si la ventana va con retraso.
static WAIT: AtomicBool = AtomicBool::new(false);
const SLIDE: f32 = 30.;
#[derive(Default)]
struct State {
    hwnd: HWND,
    last: Option<Instant>,
    /// Intensidad del resalte por etiqueta.
    heat: Vec<(usize, f32)>,
    count: usize,
    panel: Option<Instant>,
    open: bool,
    /// Ancho a la izquierda del panel que no se mueve.
    still: i32,
    mark: Option<(f32, f32)>,
    /// Imagen anterior de la ventana. El reloj empieza con el primer fotograma.
    fade: Option<(HBITMAP, i32, i32, Option<Instant>)>,
    /// Zona ya dibujada que se mueve o se funde, sin volver a dibujar nada.
    shot: Option<(HBITMAP, RECT)>,
    held: bool,
    bar: f32,
}
thread_local! {static S: RefCell<State> = RefCell::default();}

/// Windows permite pedir menos movimiento, y durante una partida no se anima nada.
unsafe fn allowed() -> bool {
    let mut on = 1i32;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as _, 0);
    on != 0 && !SCENE.with(|s| s.try_borrow().is_ok_and(|s| s.gaming))
}
fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
fn past(t: Instant, ms: f32) -> f32 {
    (t.elapsed().as_secs_f32() * 1000. / ms).min(1.)
}
impl State {
    unsafe fn drop_shot(&mut self) {
        if let Some((bmp, _)) = self.shot.take() {
            DeleteObject(bmp);
        }
    }
    unsafe fn run(&mut self) {
        if self.last.is_none() && !self.hwnd.is_null() {
            self.last = Some(Instant::now());
            WAIT.store(false, SeqCst);
            let turn = LIVE.fetch_add(1, SeqCst) + 1;
            let hwnd = self.hwnd as isize;
            std::thread::spawn(move || {
                while LIVE.load(SeqCst) == turn {
                    let begun = Instant::now();
                    windows_sys::Win32::Graphics::Dwm::DwmFlush();
                    // Sin composición no espera al monitor.
                    if begun.elapsed().as_millis() < 2 {
                        std::thread::sleep(std::time::Duration::from_millis(6));
                    }
                    if LIVE.load(SeqCst) == turn && !WAIT.swap(true, SeqCst) {
                        PostMessageW(hwnd as HWND, FRAME, 0, 0);
                    }
                }
            });
        }
    }
}
pub unsafe fn hover(hwnd: HWND, next: Option<usize>) {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        s.hwnd = hwnd;
        if !smooth {
            s.heat = next.map(|n| (n, 1.)).into_iter().collect();
            return;
        }
        if let Some(n) = next.filter(|n| s.heat.iter().all(|h| h.0 != *n)) {
            s.heat.push((n, 0.));
        }
        s.run();
    })
}
pub fn heat(n: usize) -> f32 {
    S.with_borrow(|s| s.heat.iter().find(|h| h.0 == n).map_or(0., |h| h.1))
}
/// Tras rehacer la ventana: `count` etiquetas, panel abierto o no y centro de la pestaña activa.
pub unsafe fn placed(hwnd: HWND, count: usize, open: bool, mark: Option<f32>) {
    let smooth = allowed() && IsWindowVisible(hwnd) != 0;
    S.with_borrow_mut(|s| {
        s.hwnd = hwnd;
        s.drop_shot();
        if s.count != count {
            // Los números ya no señalan las mismas etiquetas.
            s.heat.clear();
            s.count = count;
        }
        if open && !s.open && smooth {
            s.panel = Some(Instant::now());
            s.still = 0;
            s.drop_shot();
            s.run();
        }
        s.open = open;
        s.mark = match (s.mark, mark) {
            (Some((now, _)), Some(to)) if smooth => {
                if now != to {
                    s.run();
                }
                Some((now, to))
            }
            (_, to) => to.map(|x| (x, x)),
        };
    })
}
pub fn mark() -> Option<i32> {
    S.with_borrow(|s| s.mark.map(|m| m.0.round() as i32))
}
/// Cambia el contenido del panel sin mover su columna de iconos.
pub unsafe fn turn(hwnd: HWND) {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        if smooth {
            s.hwnd = hwnd;
            s.still = 62;
            s.drop_shot();
            s.panel = Some(Instant::now());
            s.run();
        }
    })
}
pub fn still() -> i32 {
    S.with_borrow(|s| s.still)
}
pub fn slide() -> i32 {
    S.with_borrow(|s| s.panel.filter(|_| !s.held).map_or(0, |t| (SLIDE * (1. - ease(past(t, 190.)))) as i32))
}
pub fn hold(on: bool) {
    S.with_borrow_mut(|s| s.held = on)
}
pub fn held() -> bool {
    S.with_borrow(|s| s.held)
}
/// Funde la imagen anterior de la ventana con la nueva.
pub unsafe fn fade(hwnd: HWND, bmp: HBITMAP, w: i32, h: i32) {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        if let Some(old) = s.fade.take() {
            DeleteObject(old.0);
        }
        s.drop_shot();
        if !smooth || bmp.is_null() {
            DeleteObject(bmp);
            return;
        }
        s.hwnd = hwnd;
        s.fade = Some((bmp, w, h, None));
        s.run();
    })
}
unsafe fn copy(dc: HDC, bmp: HBITMAP, to: (i32, i32, i32, i32), from: (i32, i32), alpha: u8) {
    let mem = CreateCompatibleDC(dc);
    let old = SelectObject(mem, bmp);
    let (x, y, w, h) = to;
    if alpha == 255 {
        BitBlt(dc, x, y, w, h, mem, from.0, from.1, SRCCOPY);
    } else {
        let mode = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: 0,
        };
        AlphaBlend(dc, x, y, w, h, mem, from.0, from.1, w, h, mode);
    }
    SelectObject(mem, old);
    DeleteDC(mem);
}
/// Dibuja un fotograma de un fundido o de un panel a partir de imágenes ya hechas.
pub unsafe fn replay(dc: HDC, clip: &RECT, s: &Scene) -> bool {
    let whole = rect(0, 0, s.width, s.height);
    let side = rect(s.body, BAR, s.width - s.body, s.height - BAR);
    let area = S.with_borrow(|v| match v.fade {
        Some((_, w, h, _)) if (w, h) == (s.width, s.height) => Some(whole),
        _ if v.panel.is_some() && clip.left >= side.left && clip.top >= BAR => Some(side),
        _ => None,
    });
    let Some(area) = area.filter(|a| a.right > a.left && a.bottom > a.top) else { return false };
    let same = |a: &RECT, b: &RECT| (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom);
    if !S.with_borrow(|v| v.shot.is_some_and(|(_, r)| same(&r, &area))) {
        let bmp = s.capture(area);
        S.with_borrow_mut(|v| {
            v.drop_shot();
            v.shot = Some((bmp, area));
        });
    }
    let (shot, fade, still) = S.with_borrow_mut(|v| {
        if let Some(f) = &mut v.fade {
            f.3.get_or_insert_with(Instant::now);
        }
        (v.shot.unwrap().0, v.fade, v.still)
    });
    let (w, h) = (clip.right - clip.left, clip.bottom - clip.top);
    let spot = (clip.left, clip.top, w, h);
    if let Some((old, _, _, t)) = fade.filter(|_| area.left == 0) {
        copy(dc, shot, spot, (clip.left, clip.top), 255);
        let left = (254. * (1. - ease(t.map_or(0., |t| past(t, 260.))))) as u8;
        copy(dc, old, spot, (clip.left, clip.top), left);
        if clip.top < 44 {
            s.draw_mark(dc);
        }
    } else {
        // Lo que queda a la izquierda no se mueve, y el hueco enseña el fondo del panel.
        let edge = area.left + still;
        let shift = slide();
        copy(dc, shot, (area.left, BAR, still, area.bottom - BAR), (0, 0), 255);
        s.draw_pane(dc, rect(edge, BAR, shift, area.bottom - BAR));
        copy(dc, shot, (edge + shift, BAR, area.right - edge - shift, area.bottom - BAR), (still, 0), 255);
    }
    true
}
/// Avance de la carga. Crece con suavidad y desaparece al terminar.
pub unsafe fn progress(hwnd: HWND, to: u8) {
    S.with_borrow_mut(|s| {
        s.hwnd = hwnd;
        let to = to as f32;
        if to < s.bar || to == 0. {
            s.bar = to.min(8.);
        }
        if to > s.bar {
            s.run();
        }
    })
}
pub fn bar() -> f32 {
    S.with_borrow(|s| s.bar)
}
/// Al irse del inicio no queda ningún fondo en memoria.
pub unsafe fn drop_fade() {
    S.with_borrow_mut(|s| {
        if let Some(old) = s.fade.take() {
            DeleteObject(old.0);
        }
        s.drop_shot();
    })
}
pub unsafe fn tick(hwnd: HWND) {
    let hot = HOT.with(Cell::get);
    let (width, body, progress) = SCENE.with_borrow(|v| (v.width, v.body, if v.home { 0 } else { v.progress }));
    let mut areas: Vec<RECT> = vec![];
    let mut labels = vec![];
    S.with_borrow_mut(|s| {
        let dt = s.last.replace(Instant::now()).map_or(16., |t| t.elapsed().as_secs_f32() * 1000.).min(60.);
        let mut busy = false;
        s.heat.retain_mut(|(n, v)| {
            let to = if hot == Some(*n) { 1. } else { 0. };
            if *v != to {
                *v = if to > *v { (*v + dt / 110.).min(1.) } else { (*v - dt / 170.).max(0.) };
                labels.push(*n);
                busy |= *v != to;
            }
            *v > 0. || to > 0.
        });
        if let Some((now, to)) = &mut s.mark {
            if now != to {
                *now += (*to - *now) * (1. - (-dt / 55.).exp());
                if (*to - *now).abs() < 0.6 {
                    *now = *to
                }
                busy |= now != to;
                areas.push(rect(0, 34, width, 8));
            }
        }
        if let Some(t) = s.panel {
            areas.push(rect(body, BAR, width - body, 9999));
            if past(t, 190.) >= 1. {
                s.panel = None;
                s.drop_shot();
            } else {
                busy = true
            }
        }
        if let Some((bmp, _, _, t)) = s.fade {
            areas.push(rect(0, 0, width, 9999));
            if t.is_some_and(|t| past(t, 260.) >= 1.) {
                DeleteObject(bmp);
                s.fade = None;
                s.drop_shot();
            } else {
                busy = true
            }
        }
        let to = progress as f32;
        if to > s.bar {
            s.bar = (s.bar + (to - s.bar) * (1. - (-dt / 160.).exp()) + 0.05).min(to);
            busy |= to - s.bar > 0.2;
            areas.push(rect(0, BAR - 3, width, 3));
        }
        if !busy {
            s.last = None;
            LIVE.fetch_add(1, SeqCst);
        }
    });
    SCENE.with_borrow(|v| areas.extend(labels.iter().filter_map(|n| v.labels.get(*n)).map(|l| l.0)));
    for r in areas {
        // Cada zona por separado: juntas obligarían a dibujar todo lo que hay entre ellas.
        InvalidateRect(hwnd, &r, 0);
        UpdateWindow(hwnd);
    }
    WAIT.store(false, SeqCst);
}
#[test]
fn eases_to_the_end() {
    assert_eq!((ease(0.), ease(1.), ease(3.)), (0., 1., 1.));
    assert!(ease(0.5) > 0.8);
}
