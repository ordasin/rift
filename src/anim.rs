//! Transiciones cortas: resaltes, marca de pestaña, paneles, fondos y carga.
//! Un hilo marca el paso con cada refresco del monitor, solo mientras algo se mueve.
//! En reposo no gasta nada.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use ui::HOT;
use windows_sys::Wdk::Graphics::Direct3D::*;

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
    /// El panel aún no se ha visto: su reloj empieza con el primer fotograma.
    fresh: bool,
    /// Algo cambió debajo de la animación: al acabar se dibuja de nuevo.
    dirty: bool,
    ticking: bool,
    open: bool,
    /// Ancho a la izquierda del panel que no se mueve.
    still: i32,
    mark: Option<(f32, f32)>,
    /// Imagen anterior de la ventana. El reloj empieza con el primer fotograma.
    fade: Option<(Canvas, Option<Instant>)>,
    /// Zona ya dibujada que se mueve o se funde, sin volver a dibujar nada.
    shot: Option<(Canvas, RECT)>,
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
/// Sigue el refresco del monitor en el que está la ventana, sea cual sea.
struct Pace {
    screen: D3DKMT_WAITFORVERTICALBLANKEVENT,
    ok: bool,
    quick: u32,
}
impl Pace {
    unsafe fn new(hwnd: HWND) -> Self {
        let mut info: MONITORINFOEXW = std::mem::zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut card = D3DKMT_OPENADAPTERFROMGDIDISPLAYNAME::default();
        let ok = GetMonitorInfoW(monitor, (&raw mut info).cast()) != 0 && {
            card.DeviceName = info.szDevice;
            D3DKMTOpenAdapterFromGdiDisplayName(&mut card) == 0
        };
        let screen = D3DKMT_WAITFORVERTICALBLANKEVENT {
            hAdapter: card.hAdapter,
            hDevice: 0,
            VidPnSourceId: card.VidPnSourceId,
        };
        Self { screen, ok, quick: 0 }
    }
    unsafe fn wait(&mut self) {
        let begun = Instant::now();
        if !self.ok || D3DKMTWaitForVerticalBlankEvent(&self.screen) != 0 {
            windows_sys::Win32::Graphics::Dwm::DwmFlush();
        }
        // Una espera corta es normal; varias seguidas indican que nadie marca el paso.
        self.quick = if begun.elapsed().as_micros() < 500 { self.quick + 1 } else { 0 };
        if self.quick > 3 {
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
    }
}
impl Drop for Pace {
    fn drop(&mut self) {
        if self.screen.hAdapter != 0 {
            unsafe {
                D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.screen.hAdapter });
            }
        }
    }
}
impl State {
    unsafe fn drop_shot(&mut self) {
        if let Some((image, _)) = self.shot.take() {
            image.free();
        }
    }
    unsafe fn run(&mut self) {
        if self.last.is_none() && !self.hwnd.is_null() {
            self.last = Some(Instant::now());
            WAIT.store(false, SeqCst);
            let turn = LIVE.fetch_add(1, SeqCst) + 1;
            let hwnd = self.hwnd as isize;
            std::thread::spawn(move || {
                let mut pace = Pace::new(hwnd as HWND);
                while LIVE.load(SeqCst) == turn {
                    pace.wait();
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
            s.fresh = true;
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
            s.fresh = true;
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
pub unsafe fn fade(hwnd: HWND, image: Option<Canvas>) {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        if let Some(old) = s.fade.take() {
            old.0.free();
        }
        s.drop_shot();
        let Some(image) = image else { return };
        if !smooth || image.bits.is_null() {
            image.free();
            return;
        }
        s.hwnd = hwnd;
        s.fade = Some((image, None));
        s.dirty = false;
        s.run();
    })
}
unsafe fn copy(dc: HDC, image: &Canvas, to: (i32, i32, i32, i32), from: (i32, i32)) {
    let mem = CreateCompatibleDC(dc);
    let old = SelectObject(mem, image.bmp);
    BitBlt(dc, to.0, to.1, to.2, to.3, mem, from.0, from.1, SRCCOPY);
    SelectObject(mem, old);
    DeleteDC(mem);
}
/// Mezcla dos filas. `n` va de 0 (todo `a`) a 256 (todo `b`).
fn blend(out: &mut [u8], a: &[u8], b: &[u8], n: u16) {
    for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
        *o = ((*a as u16 * (256 - n) + *b as u16 * n) >> 8) as u8;
    }
}
/// Funde `clip` de dos imágenes de la ventana en la esquina de `out`, repartido entre núcleos.
unsafe fn melt(out: &Canvas, a: &Canvas, b: &Canvas, clip: &RECT, n: u16) {
    GdiFlush();
    let (w, h) = ((clip.right - clip.left) as usize, (clip.bottom - clip.top) as usize);
    let line = |c: &Canvas, x: usize, y: usize| {
        std::slice::from_raw_parts(c.bits.add(y * c.w as usize + x).cast::<u8>(), w * 4)
    };
    let (x, y) = (clip.left as usize, clip.top as usize);
    let rows: Vec<_> = (0..h).map(|i| (line(a, x, y + i), line(b, x, y + i))).collect();
    let stride = out.w as usize * 4;
    let all = std::slice::from_raw_parts_mut(out.bits.cast::<u8>(), stride * h);
    let team = if w * h < 200_000 { 1 } else { std::thread::available_parallelism().map_or(1, usize::from).min(4) };
    let part = h.div_ceil(team).max(1);
    std::thread::scope(|s| {
        let mut jobs = all.chunks_mut(stride * part).zip(rows.chunks(part)).map(|(out, rows)| {
            move || {
                for (out, (a, b)) in out.chunks_mut(stride).zip(rows) {
                    blend(&mut out[..w * 4], a, b, n);
                }
            }
        });
        let own = jobs.next();
        jobs.for_each(|j| {
            s.spawn(j);
        });
        if let Some(mut j) = own {
            j();
        }
    });
}
/// Dibuja un fotograma de un fundido o de un panel a partir de imágenes ya hechas.
pub unsafe fn replay(dc: HDC, clip: &RECT, s: &Scene, out: &Canvas) -> bool {
    let whole = rect(0, 0, s.width, s.height);
    let side = rect(s.body, BAR, s.width - s.body, s.height - BAR);
    let (fading, sliding) = S.with_borrow(|v| {
        (v.fade.is_some_and(|(c, _)| (c.w, c.h) == (s.width, s.height)), v.panel.is_some())
    });
    let area = if fading { whole } else { side };
    let part = clip.left > area.left || clip.top > area.top || clip.right < area.right || clip.bottom < area.bottom;
    S.with_borrow_mut(|v| v.dirty |= part && !v.ticking);
    let inside = |a: &RECT, b: &RECT| {
        a.left >= b.left && a.top >= b.top && a.right <= b.right && a.bottom <= b.bottom
    };
    if side.right <= side.left || side.bottom <= side.top {
        if !fading {
            return false;
        }
    }
    if fading && inside(clip, &whole) && !out.bits.is_null() {
        let shot = shot(s, whole);
        if shot.bits.is_null() {
            return false;
        }
        let (old, t) = S.with_borrow_mut(|v| {
            let f = v.fade.as_mut().unwrap();
            (f.0, *f.1.get_or_insert_with(Instant::now))
        });
        melt(out, &old, &shot, clip, (256. * ease(past(t, 260.))) as u16);
    } else if sliding && inside(clip, &side) {
        let shot = shot(s, side);
        compose(dc, s, &shot, &side);
        return true;
    } else if sliding && inside(&side, clip) {
        // Se dibuja todo una vez y de ahí sale la imagen del panel que se va a mover.
        hold(true);
        s.paint(dc, clip);
        hold(false);
        let image = Canvas::new(side.right - side.left, side.bottom - side.top);
        let mem = CreateCompatibleDC(dc);
        let old = SelectObject(mem, image.bmp);
        BitBlt(mem, 0, 0, image.w, image.h, dc, side.left, side.top, SRCCOPY);
        SelectObject(mem, old);
        DeleteDC(mem);
        S.with_borrow_mut(|v| {
            v.drop_shot();
            v.shot = Some((image, side));
        });
        compose(dc, s, &image, &side);
    } else {
        return false;
    }
    if clip.top < 44 {
        s.draw_mark(dc);
    }
    true
}
/// Imagen de `area`, hecha una sola vez por animación.
unsafe fn shot(s: &Scene, area: RECT) -> Canvas {
    let spot = |r: &RECT| (r.left, r.top, r.right, r.bottom);
    if let Some((image, _)) = S.with_borrow(|v| v.shot.filter(|(_, r)| spot(r) == spot(&area))) {
        return image;
    }
    let image = s.capture(area);
    S.with_borrow_mut(|v| {
        v.drop_shot();
        v.shot = Some((image, area));
    });
    image
}
/// Lo que queda a la izquierda no se mueve, y el hueco enseña el fondo del panel.
unsafe fn compose(dc: HDC, s: &Scene, shot: &Canvas, area: &RECT) {
    S.with_borrow_mut(|v| {
        if std::mem::take(&mut v.fresh) {
            v.panel = Some(Instant::now());
            v.dirty = false;
        }
    });
    let still = still();
    let edge = area.left + still;
    let shift = slide();
    let tall = area.bottom - BAR;
    copy(dc, shot, (area.left, BAR, still, tall), (0, 0));
    s.draw_pane(dc, rect(edge, BAR, shift, tall));
    copy(dc, shot, (edge + shift, BAR, area.right - edge - shift, tall), (still, 0));
}
#[test]
fn melts_exactly() {
    let (a, b) = ([200u8; 40], [10u8; 40]);
    let mut out = [0u8; 40];
    blend(&mut out, &a, &b, 0);
    assert_eq!(out, a);
    blend(&mut out, &a, &b, 256);
    assert_eq!(out, b);
    blend(&mut out, &a, &b, 128);
    assert_eq!(out, [105u8; 40]);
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
            old.0.free();
        }
        s.drop_shot();
    })
}
pub fn busy() -> bool {
    S.with_borrow(|s| s.last.is_some())
}
pub unsafe fn tick(hwnd: HWND) {
    let hot = HOT.with(Cell::get);
    let (width, body, progress) = SCENE.with_borrow(|v| (v.width, v.body, if v.home { 0 } else { v.progress }));
    let mut areas: Vec<RECT> = vec![];
    let mut labels = vec![];
    let pending = GetUpdateRect(hwnd, null_mut(), 0) != 0;
    let (mut slid, mut faded) = (false, false);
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
                let from = *now;
                *now += (*to - *now) * (1. - (-dt / 55.).exp());
                if (*to - *now).abs() < 0.6 {
                    *now = *to
                }
                busy |= now != to;
                let (a, b) = (from.min(*now) as i32, from.max(*now) as i32);
                areas.push(rect(a - 15, 36, b - a + 31, 3));
            }
        }
        s.dirty |= pending || !labels.is_empty();
        s.ticking = true;
        if let Some(t) = s.panel {
            areas.push(rect(body, BAR, width - body, 9999));
            if past(t, 190.) >= 1. {
                slid = true;
                if s.dirty {
                    s.panel = None;
                    s.drop_shot();
                }
            } else {
                busy = true
            }
        }
        if let Some((image, t)) = s.fade {
            areas.push(rect(0, 0, width, 9999));
            if t.is_some_and(|t| past(t, 260.) >= 1.) {
                faded = true;
                if s.dirty {
                    image.free();
                    s.fade = None;
                    s.drop_shot();
                }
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
    // La última imagen ya está en pantalla y es la definitiva.
    S.with_borrow_mut(|s| {
        s.ticking = false;
        if slid {
            s.panel = None;
        }
        if faded {
            if let Some((image, _)) = s.fade.take() {
                image.free();
            }
        }
        if slid || faded {
            s.drop_shot();
        }
    });
    if !busy() {
        ui::rest();
    }
    WAIT.store(false, SeqCst);
}
#[test]
fn eases_to_the_end() {
    assert_eq!((ease(0.), ease(1.), ease(3.)), (0., 1., 1.));
    assert!(ease(0.5) > 0.8);
}
