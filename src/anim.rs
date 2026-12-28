//! Transiciones cortas: resaltes, marca de pestaña, paneles, fondos y carga.
//! Un hilo marca el paso con cada refresco del monitor, solo mientras algo se mueve.
//! En reposo no gasta nada.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use stage::{Field, Stage};
use ui::HOT;
use windows_sys::Wdk::Graphics::Direct3D::*;

pub const FRAME: u32 = WM_APP + 78;
/// Turno del hilo que marca el paso. Los de turnos anteriores terminan.
static LIVE: AtomicUsize = AtomicUsize::new(0);
/// Hay un fotograma pendiente: no se acumulan si la ventana va con retraso.
static WAIT: AtomicBool = AtomicBool::new(false);
pub const SLIDE: f32 = 36.;
const PANEL: f32 = 220.;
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
    fades: Vec<Fade>,
    stage: Option<Stage>,
    ground: Ground,
    /// Panel ya dibujado que se mueve, y lo que había antes en su sitio.
    shot: Option<Canvas>,
    base: Option<Canvas>,
    held: bool,
    bar: f32,
    /// Pestañas fuera de su sitio y a qué distancia.
    shift: Vec<(usize, f32)>,
    /// La que se lleva el ratón: no vuelve sola.
    grip: Option<usize>,
    /// Distancia de la lista de ajustes a su sitio.
    roll: f32,
    /// Interruptores y barras: etiqueta, posición, destino y cuánto tardan.
    knobs: Vec<(usize, f32, f32, f32)>,
    /// Marcador de sección: posición y destino.
    rail: Option<(f32, f32)>,
}
thread_local! {static S: RefCell<State> = RefCell::default();}

/// Windows permite pedir menos movimiento, y durante una partida no se anima nada.
/// Lo que elige la persona en los ajustes de RIFT, además de lo que diga Windows.
pub static STILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub unsafe fn allowed() -> bool {
    if STILL.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    let mut on = 1i32;
    SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut on as *mut i32 as _, 0);
    on != 0 && !SCENE.with(|s| s.try_borrow().is_ok_and(|s| s.gaming))
}
pub fn ease(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
pub fn past(t: Instant, ms: f32) -> f32 {
    (t.elapsed().as_secs_f32() * 1000. / ms).min(1.)
}
/// Sigue el refresco del monitor en el que está la ventana, sea cual sea.
pub struct Pace {
    screen: D3DKMT_WAITFORVERTICALBLANKEVENT,
    ok: bool,
    quick: u32,
}
impl Pace {
    pub unsafe fn new(hwnd: HWND) -> Self {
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
    pub unsafe fn wait(&mut self) {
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
/// Qué se dibuja: todo, solo el fondo, o solo el contenido sobre un color liso.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Ground {
    #[default]
    Full,
    Bare,
    Flat(u32),
}
pub fn ground<T>(g: Ground, make: impl FnOnce() -> T) -> T {
    S.with_borrow_mut(|s| s.ground = g);
    let made = make();
    S.with_borrow_mut(|s| s.ground = Ground::Full);
    made
}
/// Zona de la ventana que pasa de una imagen a otra. El reloj empieza con el primer fotograma.
struct Fade {
    area: RECT,
    old: Canvas,
    new: Option<Canvas>,
    since: Option<Instant>,
    ms: f32,
}
impl Fade {
    unsafe fn free(self) {
        self.old.free();
        if let Some(c) = self.new {
            c.free();
        }
    }
    fn done(&self) -> bool {
        self.since.is_some_and(|t| past(t, self.ms) >= 1.)
    }
}
impl State {
    /// Las imágenes nuevas dejan de valer: se repiten a partir de lo que haya ahora.
    unsafe fn drop_shot(&mut self) {
        for c in self.fades.iter_mut().filter_map(|f| f.new.take()).chain(self.shot.take()) {
            c.free();
        }
        if let Some(s) = &mut self.stage {
            s.forget();
        }
    }
    fn known(&self) -> bool {
        self.shot.is_some()
            || self.fades.iter().any(|f| f.new.is_some())
            || self.stage.as_ref().is_some_and(Stage::ready)
    }
    unsafe fn drop_base(&mut self) {
        if let Some(c) = self.base.take() {
            c.free();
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
/// Distancia a la que se dibuja una pestaña de su sitio.
pub fn shift(n: usize) -> i32 {
    S.with_borrow(|s| s.shift.iter().find(|v| v.0 == n).map_or(0, |v| v.1.round() as i32))
}
pub fn sliding() -> bool {
    S.with_borrow(|s| !s.shift.is_empty())
}
pub fn grip() -> Option<usize> {
    S.with_borrow(|s| s.grip)
}
/// Todas parten de donde se ven y vuelven a su sitio.
pub unsafe fn settle(hwnd: HWND, from: Vec<(usize, f32)>) {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        s.hwnd = hwnd;
        let grip = s.grip;
        s.shift = from.into_iter().filter(|v| smooth || grip == Some(v.0)).collect();
        s.run();
    })
}
/// La pestaña sigue al ratón.
pub fn carry(n: usize, by: i32) {
    S.with_borrow_mut(|s| {
        s.grip = Some(n);
        s.shift.retain(|v| v.0 != n);
        s.shift.push((n, by as f32));
    })
}
pub fn regrip(n: usize) {
    S.with_borrow_mut(|s| s.grip = s.grip.map(|_| n))
}
pub unsafe fn release(hwnd: HWND) {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        s.hwnd = hwnd;
        if s.grip.take().is_some() && !smooth {
            s.shift.clear();
        }
        s.run();
    })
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
/// La lista ya está en su sitio nuevo y llega a él desde donde se veía.
pub unsafe fn roll(hwnd: HWND, by: i32) {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        s.hwnd = hwnd;
        if smooth {
            s.roll += by as f32;
            // La imagen del panel que entra no puede moverse por dentro.
            s.panel = None;
            s.run();
        }
    })
}
pub fn rolled() -> i32 {
    S.with_borrow(|s| s.roll.round() as i32)
}
/// Posición de un interruptor, de 0 a 1. La primera vez aparece ya colocado.
pub unsafe fn knob(n: usize, on: bool) -> f32 {
    reach(n, on as u8 as f32, 60.)
}
/// Lo mismo con cualquier valor, como el progreso de una descarga.
pub unsafe fn reach(n: usize, to: f32, ms: f32) -> f32 {
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        let Some(k) = s.knobs.iter_mut().find(|k| k.0 == n) else {
            s.knobs.push((n, to, to, ms));
            return to;
        };
        k.2 = to;
        if !smooth {
            k.1 = to;
        }
        let now = k.1;
        if now != to {
            s.run();
        }
        now
    })
}
/// Posición del marcador, contada en secciones.
pub unsafe fn rail(n: usize) -> f32 {
    let to = n as f32;
    let smooth = allowed();
    S.with_borrow_mut(|s| {
        let now = s.rail.map_or(to, |r| if smooth { r.0 } else { to });
        s.rail = Some((now, to));
        if now != to {
            s.run();
        }
        now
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
            s.knobs.clear();
            s.count = count;
        }
        if open && !s.open && smooth {
            s.panel = Some(Instant::now());
            s.fresh = true;
            s.still = 0;
            s.drop_base();
            s.run();
        }
        if !open || !s.open {
            s.knobs.clear();
            (s.rail, s.roll) = (None, 0.);
        }
        s.open = open;
        s.mark = match (s.mark, mark) {
            (Some((now, _)), Some(to)) if smooth && s.shift.is_empty() => {
                if now != to {
                    s.run();
                }
                Some((now, to))
            }
            (_, to) => to.map(|x| (x, x)),
        };
    })
}
pub fn mark() -> Option<f32> {
    S.with_borrow(|s| s.mark.map(|m| m.0))
}
/// Cambia el contenido del panel sin mover su columna de iconos.
pub unsafe fn turn(hwnd: HWND) {
    let smooth = allowed();
    let side = SCENE.with_borrow(side);
    let base = if smooth { ui::seen(hwnd, side) } else { None };
    S.with_borrow_mut(|s| {
        s.knobs.clear();
        s.roll = 0.;
        if smooth {
            s.hwnd = hwnd;
            s.still = 62;
            s.drop_shot();
            s.drop_base();
            s.base = base;
            s.panel = Some(Instant::now());
            s.fresh = true;
            s.run();
        }
    })
}
pub fn hold(on: bool) {
    S.with_borrow_mut(|s| s.held = on)
}
pub fn held() -> bool {
    S.with_borrow(|s| s.held)
}
/// Funde cada imagen anterior con lo que se dibuje ahora en su zona.
pub unsafe fn fade(hwnd: HWND, list: Vec<(RECT, Option<Canvas>, f32)>) {
    let smooth = allowed();
    let mut field = None;
    S.with_borrow_mut(|s| {
        for (area, old, ms) in list {
            let Some(old) = old else { continue };
            if !smooth || old.bits.is_null() {
                old.free();
                continue;
            }
            // Lo que se ve ahora ya incluye los fundidos a medias de esa zona.
            let (gone, keep) = std::mem::take(&mut s.fades).into_iter().partition(|f| meet(&f.area, &area).is_some());
            s.fades = keep;
            gone.into_iter().for_each(|f: Fade| f.free());
            if area.bottom > BAR {
                field = s.stage.take().map(|old| {
                    let f = old.target();
                    old.free();
                    f
                });
            }
            s.fades.push(Fade { area, old, new: None, since: None, ms });
            s.hwnd = hwnd;
            s.dirty = false;
            s.run();
        }
    });
    if let Some(f) = field {
        place(f);
    }
}
/// El inicio se recoloca y el panel entra o sale a la vez.
pub unsafe fn stage(hwnd: HWND, new: Stage) {
    let field = new.field();
    S.with_borrow_mut(|s| {
        std::mem::take(&mut s.fades).into_iter().filter(|f| f.area.top >= BAR).for_each(|f| f.free());
        if let Some(old) = s.stage.replace(new) {
            old.free();
        }
        s.panel = None;
        s.drop_shot();
        s.drop_base();
        s.dirty = false;
        s.hwnd = hwnd;
        s.run();
    });
    place(field);
}
unsafe fn place(Field(field, x, y, w): Field) {
    SetWindowPos(field, null_mut(), x, y, w, 24, SWP_NOZORDER | SWP_NOACTIVATE);
}
pub fn drawing() -> Ground {
    S.with_borrow(|s| s.ground)
}
/// Con otro tamaño de ventana, las imágenes guardadas no sirven.
pub unsafe fn resized() {
    S.with_borrow_mut(|s| {
        std::mem::take(&mut s.fades).into_iter().for_each(|f| f.free());
        if let Some(old) = s.stage.take() {
            old.free();
        }
        s.panel = None;
        s.drop_shot();
        s.drop_base();
    })
}
pub fn meet(a: &RECT, b: &RECT) -> Option<RECT> {
    let r = RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) };
    (r.left < r.right && r.top < r.bottom).then_some(r)
}
fn within(a: &RECT, b: &RECT) -> bool {
    a.left >= b.left && a.top >= b.top && a.right <= b.right && a.bottom <= b.bottom
}
fn side(s: &Scene) -> RECT {
    rect(s.body, BAR, s.width - s.body, s.height - BAR)
}
/// Mezcla dos filas. `n` va de 0 (todo `a`) a 256 (todo `b`).
fn blend(out: &mut [u8], a: &[u8], b: &[u8], n: u16) {
    for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
        *o = ((*a as u16 * (256 - n) + *b as u16 * n) >> 8) as u8;
    }
}
/// Como `blend`, sobre lo que ya hay en la fila.
fn cover(out: &mut [u8], b: &[u8], n: u16) {
    for (o, b) in out.iter_mut().zip(b) {
        *o = ((*o as u16 * (256 - n) + *b as u16 * n) >> 8) as u8;
    }
}
pub unsafe fn row<'a>(c: &Canvas, x: i32, y: i32, w: i32) -> &'a [u8] {
    std::slice::from_raw_parts(c.bits.add((y * c.w + x) as usize).cast::<u8>(), w as usize * 4)
}
/// Rellena `part` fila a fila, repartido entre núcleos. `out` empieza en la esquina de `clip`.
pub unsafe fn rows(out: &Canvas, clip: &RECT, part: &RECT, make: &(dyn Fn(i32, &mut [u8]) + Sync)) {
    let (w, h) = ((part.right - part.left) as usize, (part.bottom - part.top) as usize);
    let stride = out.w as usize * 4;
    let skip = (part.left - clip.left) as usize * 4;
    let first = out.bits.cast::<u8>().add((part.top - clip.top) as usize * stride);
    let all = std::slice::from_raw_parts_mut(first, stride * h);
    let team = if w * h < 200_000 { 1 } else { std::thread::available_parallelism().map_or(1, usize::from).min(4) };
    let each = h.div_ceil(team).max(1);
    std::thread::scope(|s| {
        let mut jobs = all.chunks_mut(stride * each).enumerate().map(|(k, lines)| {
            move || {
                for (i, line) in lines.chunks_mut(stride).enumerate() {
                    make(part.top + (k * each + i) as i32, &mut line[skip..skip + w * 4]);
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
/// Una fila del panel: lo de antes, y encima el contenido nuevo desplazado con precisión de subpíxel.
/// `shift` va en 1/256 de píxel y `n` es la opacidad, de 0 a 256.
fn glide(out: &mut [u8], base: &[u8], shot: &[u8], still: usize, shift: usize, n: u16) {
    out.copy_from_slice(base);
    drift(out, shot, still, shift, n);
}
/// Igual, sobre lo que ya hay en la fila.
pub fn drift(out: &mut [u8], shot: &[u8], still: usize, shift: usize, n: u16) {
    let end = out.len();
    let still = (still * 4).min(end);
    out[..still].copy_from_slice(&shot[..still]);
    let (px, part) = (shift / 256 * 4, (shift % 256) as u16);
    let from = still + px;
    if from + 4 >= end {
        return;
    }
    if part == 0 {
        cover(&mut out[from..], &shot[still..end - px], n);
        return;
    }
    // Cada píxel cae entre dos: se reparte según la distancia.
    let mut line = [0u8; 4 * 1024];
    let (mut at, mut src) = (from + 4, still + 4);
    while at < end {
        let k = (end - at).min(line.len());
        blend(&mut line[..k], &shot[src..src + k], &shot[src - 4..src - 4 + k], part);
        cover(&mut out[at..at + k], &line[..k], n);
        at += k;
        src += k;
    }
}
/// Copia de una zona del dibujo en curso.
unsafe fn lift(out: &Canvas, clip: &RECT, area: &RECT) -> Canvas {
    let c = Canvas::new(area.right - area.left, area.bottom - area.top);
    if !c.bits.is_null() {
        for y in 0..c.h {
            let from = out.bits.add(((area.top - clip.top + y) * out.w + area.left - clip.left) as usize);
            std::ptr::copy_nonoverlapping(from, c.bits.add((y * c.w) as usize), c.w as usize);
        }
    }
    c
}
/// Dibuja un fotograma a partir de imágenes ya hechas. `out` es el mapa de bits de `dc`.
pub unsafe fn replay(dc: HDC, clip: &RECT, s: &Scene, out: &Canvas) -> bool {
    let side = side(s);
    let (mut fades, sliding) = S.with_borrow(|v| (v.fades.iter().map(|f| f.area).collect::<Vec<_>>(), v.panel.is_some()));
    fades.retain(|a| meet(a, clip).is_some());
    let sliding = sliding && meet(&side, clip).is_some();
    let stage = S.with_borrow(|v| v.stage.as_ref().map(|p| p.area)).filter(|a| meet(a, clip).is_some());
    if fades.is_empty() && !sliding && stage.is_none() || out.bits.is_null() {
        return false;
    }
    S.with_borrow_mut(|v| {
        v.dirty |= v.known() && !v.ticking;
    });
    let direct = fades.iter().chain(&stage).any(|a| within(clip, a)) || fades.is_empty() && stage.is_none() && within(clip, &side);
    if !direct {
        hold(true);
        s.paint(dc, clip);
        hold(false);
        GdiFlush();
    }
    // Imagen nueva de una zona, hecha una sola vez por animación.
    let fresh = |area: &RECT| if !direct && within(area, clip) { lift(out, clip, area) } else { s.capture(*area) };
    for area in &fades {
        let missing = S.with_borrow(|v| v.fades.iter().any(|f| EqualRect(&f.area, area) != 0 && f.new.is_none()));
        let made = missing.then(|| fresh(area));
        let Some((old, new, n)) = S.with_borrow_mut(|v| {
            let f = v.fades.iter_mut().find(|f| EqualRect(&f.area, area) != 0)?;
            if made.is_some() {
                f.new = made;
            }
            let t = *f.since.get_or_insert_with(Instant::now);
            Some((f.old, f.new?, (256. * ease(past(t, f.ms))) as u16))
        }) else {
            continue;
        };
        let Some(part) = meet(area, clip).filter(|_| !new.bits.is_null()) else { continue };
        let (old, new) = (Shared(old), Shared(new));
        GdiFlush();
        rows(out, clip, &part, &|y, line| {
            let (old, new) = (&old, &new);
            let (x, y, w) = (part.left - area.left, y - area.top, part.right - part.left);
            unsafe { blend(line, row(&old.0, x, y, w), row(&new.0, x, y, w), n) }
        });
    }
    if let Some((area, part)) = stage.and_then(|a| Some((a, meet(&a, clip)?))) {
        // Mientras se prepara queda fuera del estado, que el dibujo también consulta.
        if let Some(mut p) = S.with_borrow_mut(|v| v.stage.take()) {
            if !p.ready() {
                p.fill(fresh(&area), s);
            }
            S.with_borrow_mut(|v| v.stage = Some(p));
        }
        GdiFlush();
        S.with_borrow(|v| {
            if let Some(p) = &v.stage {
                p.draw(out, clip, &part);
            }
        });
    }
    if sliding && !fades.iter().any(|a| within(&side, a)) {
        slide(clip, s, out, &side, &fresh);
        // El marcador de sección viaja mientras entra el contenido: se dibuja al momento.
        let live = S.with_borrow(|v| v.still > 0 && v.rail.is_some());
        if let Some(r) = s.rail.filter(|_| live).and_then(|r| meet(&r, clip)) {
            GdiFlush();
            let saved = SaveDC(dc);
            IntersectClipRect(dc, r.left, r.top, r.right, r.bottom);
            hold(true);
            s.paint(dc, &r);
            hold(false);
            RestoreDC(dc, saved);
            GdiFlush();
        }
    }
    if clip.top < 44 {
        s.draw_mark(dc);
    }
    true
}
/// Los hilos solo leen estas imágenes, y terminan antes de que nadie las libere.
pub struct Shared(pub Canvas);
unsafe impl Sync for Shared {}
unsafe fn slide(clip: &RECT, s: &Scene, out: &Canvas, area: &RECT, fresh: &dyn Fn(&RECT) -> Canvas) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    if S.with_borrow(|v| v.shot.is_none()) {
        let made = fresh(area);
        S.with_borrow_mut(|v| v.shot = Some(made));
    }
    if S.with_borrow(|v| v.base.is_none_or(|b| (b.w, b.h) != (w, h))) {
        // Sobre una página no hay imagen anterior: aparece sobre el fondo del panel.
        let c = Canvas::new(w, h);
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, c.bmp);
        SetViewportOrgEx(dc, -area.left, -area.top, null_mut());
        s.draw_pane(dc, *area);
        SelectObject(dc, old);
        DeleteDC(dc);
        S.with_borrow_mut(|v| {
            v.drop_base();
            v.base = Some(c);
        });
    }
    let Some((shot, base, still, t)) = S.with_borrow_mut(|v| {
        if std::mem::take(&mut v.fresh) {
            v.panel = Some(Instant::now());
            v.dirty = false;
        }
        Some((v.shot?, v.base?, v.still, ease(past(v.panel?, PANEL))))
    }) else {
        return;
    };
    let whole = rect(area.left, area.top, w, h);
    if shot.bits.is_null() || base.bits.is_null() {
        return;
    }
    let Some(part) = meet(&whole, clip) else { return };
    let shift = (SLIDE * 256. * (1. - t)) as usize;
    let (shot, base) = (Shared(shot), Shared(base));
    GdiFlush();
    rows(out, clip, &part, &|y, line| {
        let (shot, base) = (&shot, &base);
        let y = y - area.top;
        let (base, shot, n) = unsafe { (row(&base.0, 0, y, w), row(&shot.0, 0, y, w), (256. * t) as u16) };
        if line.len() == base.len() {
            glide(line, base, shot, still as usize, shift, n);
        } else {
            // El desplazamiento cruza la fila entera, aunque solo haga falta un trozo.
            let mut all = vec![0u8; base.len()];
            glide(&mut all, base, shot, still as usize, shift, n);
            let x = (part.left - area.left) as usize * 4;
            line.copy_from_slice(&all[x..x + line.len()]);
        }
    });
}
#[test]
fn glides_exactly() {
    let shot: Vec<u8> = (0..160).map(|i| (i / 4 * 5) as u8).collect();
    let base = vec![9u8; 160];
    let mut out = vec![0u8; 160];
    glide(&mut out, &base, &shot, 3, 0, 256);
    assert_eq!(out, shot);
    glide(&mut out, &base, &shot, 3, 5 * 256, 256);
    assert_eq!((&out[..12], &out[12..32], &out[32..]), (&shot[..12], &base[12..32], &shot[12..140]));
    // A medio píxel, cada punto queda entre sus dos vecinos.
    glide(&mut out, &base, &shot, 0, 128, 256);
    assert_eq!(out[40], ((shot[36] as u16 + shot[40] as u16) / 2) as u8);
    // Un desplazamiento mayor que la zona no se sale de ella.
    glide(&mut out, &base, &shot, 0, 99 * 256, 256);
    assert_eq!(out, base);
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
pub fn busy() -> bool {
    S.with_borrow(|s| s.last.is_some())
}
pub unsafe fn tick(hwnd: HWND) {
    let hot = HOT.with(Cell::get);
    let (width, body, progress) = SCENE.with_borrow(|v| (v.width, v.body, if v.home { 0 } else { v.progress }));
    let (list, rail) = SCENE.with_borrow(|v| (v.list, v.rail));
    let mut landed = false;
    let mut areas: Vec<RECT> = vec![];
    let mut labels = vec![];
    let pending = GetUpdateRect(hwnd, null_mut(), 0) != 0;
    let mut slid = false;
    let (mut staged, mut field) = (false, None);
    let mut ended: Vec<RECT> = vec![];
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
        for (n, now, to, ms) in s.knobs.iter_mut().filter(|k| k.1 != k.2) {
            *now += (*to - *now) * (1. - (-dt / *ms).exp());
            if (*to - *now).abs() < 0.002 {
                *now = *to;
            }
            if !labels.contains(n) {
                labels.push(*n);
            }
            busy |= now != to;
        }
        if s.roll != 0. {
            s.roll *= (-dt / 70.).exp();
            if s.roll.abs() < 0.5 {
                (s.roll, landed) = (0., true);
            }
            busy |= s.roll != 0.;
            // Incluye el tirador, a la derecha.
            areas.extend(list.map(|l| rect(l.left, l.top, l.right - l.left + 16, l.bottom - l.top)));
        }
        if let Some((now, to)) = s.rail.as_mut().filter(|r| r.0 != r.1) {
            *now += (*to - *now) * (1. - (-dt / 60.).exp());
            if (*to - *now).abs() < 0.01 {
                *now = *to;
            }
            busy |= now != to;
            // Con el contenido entrando, ya se dibuja con él.
            if s.panel.is_none() {
                areas.extend(rail);
            }
        }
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
        if !s.shift.is_empty() {
            areas.push(rect(0, 0, width, 44));
            let grip = s.grip;
            for v in s.shift.iter_mut().filter(|v| grip != Some(v.0)) {
                v.1 *= (-dt / 55.).exp();
            }
            s.shift.retain(|v| grip == Some(v.0) || v.1.abs() >= 0.5);
            busy |= s.shift.iter().any(|v| grip != Some(v.0));
        }
        // Antes del primer fotograma no hay nada que se haya quedado viejo.
        s.dirty |= (pending || !labels.is_empty()) && s.known();
        s.ticking = true;
        if let Some(t) = s.panel {
            areas.push(rect(body, BAR, width - body, 9999));
            if past(t, PANEL) >= 1. {
                slid = true;
                if s.dirty {
                    s.panel = None;
                }
            } else {
                busy = true
            }
        }
        areas.extend(s.fades.iter().map(|f| f.area));
        busy |= s.fades.iter().any(|f| !f.done());
        if let Some(p) = &s.stage {
            if s.dirty {
                areas.push(p.area);
            } else {
                areas.extend(p.zones());
            }
            field = Some(p.field());
            staged = p.done();
            busy |= !staged;
        }
        if staged && s.dirty {
            if let Some(p) = s.stage.take() {
                p.free();
            }
        }
        if s.dirty {
            // Se quita antes de dibujar: así la zona se rehace con lo que hay ahora.
            let (gone, keep) = std::mem::take(&mut s.fades).into_iter().partition(Fade::done);
            s.fades = keep;
            gone.into_iter().for_each(|f: Fade| f.free());
        } else {
            ended = s.fades.iter().filter(|f| f.done()).map(|f| f.area).collect();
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
    SCENE.with_borrow(|v| areas.extend(labels.iter().filter_map(|n| {
        let r = v.labels.get(*n)?.0;
        if !v.looks.get(n).is_some_and(|l| l.flow) {
            return Some(r);
        }
        let by = rolled();
        meet(&rect(r.left, r.top + by, r.right - r.left, r.bottom - r.top), &v.list?)
    })));
    for r in areas {
        // El campo deja un hueco al moverse: se dibuja junto con la zona en la que está.
        let inside = |f: &Field| (r.left..r.right).contains(&f.1) && (r.top..r.bottom).contains(&f.2);
        if let Some(f) = field.take_if(|f| inside(f)) {
            place(f);
        }
        // Cada zona por separado: juntas obligarían a dibujar todo lo que hay entre ellas.
        InvalidateRect(hwnd, &r, 0);
        UpdateWindow(hwnd);
    }
    // La última imagen ya está en pantalla y es la definitiva.
    S.with_borrow_mut(|s| {
        s.ticking = false;
        if staged {
            if let Some(p) = s.stage.take() {
                p.free();
            }
        }
        let (gone, keep) = std::mem::take(&mut s.fades)
            .into_iter()
            .partition(|f| ended.iter().any(|a| unsafe { EqualRect(a, &f.area) } != 0));
        s.fades = keep;
        gone.into_iter().for_each(|f: Fade| f.free());
        if slid {
            s.panel = None;
            if let Some(c) = s.shot.take() {
                c.free();
            }
            s.drop_base();
        }
    });
    if landed {
        ui::settle_mouse(hwnd);
    }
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
