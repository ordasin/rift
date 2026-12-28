//! El inicio al abrir y cerrar un panel: el fondo no se mueve, el contenido se desplaza
//! hasta su sitio y el panel entra o sale por la derecha.
use super::*;
use anim::*;
use ui::Canvas;

const MS: f32 = 240.;
/// A partir de este ancho el logo y el buscador ya no crecen.
const SAME: i32 = 1362;
/// Campo de texto que acompaña al contenido, su sitio definitivo y su ancho.
#[derive(Clone, Copy)]
pub struct Field(pub HWND, pub i32, pub i32, pub i32);
pub struct Stage {
    pub area: RECT,
    /// Lo que se veía.
    old: Canvas,
    /// El fondo sin nada encima.
    back: Option<Canvas>,
    pieces: Vec<Piece>,
    /// La ventana terminada.
    pub new: Option<Canvas>,
    pub since: Option<Instant>,
    /// Borde del panel y si se abre o se cierra.
    split: i32,
    opens: bool,
    /// Lo que se ha movido el centro del inicio.
    by: i32,
    field: Field,
}
/// Trozo del inicio y cuántas veces recorre lo que se mueve el centro.
/// Se dibuja sobre negro y sobre blanco: de la diferencia sale su transparencia exacta.
struct Piece {
    area: RECT,
    times: i32,
    dark: Canvas,
    light: Canvas,
}

fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}
impl Stage {
    pub fn new(old: Canvas, (w, h): (i32, i32), (was, body): (i32, i32), field: Field) -> Self {
        Self {
            area: rect(0, BAR, w, h - BAR),
            old,
            back: None,
            pieces: vec![],
            new: None,
            since: None,
            split: was.min(body),
            opens: body < was,
            by: (was - body) / 2,
            field,
        }
    }
    fn time(&self) -> f32 {
        self.since.map_or(0., |t| past(t, MS))
    }
    /// Lo único que cambia de un fotograma a otro: el recorrido de cada trozo y el panel.
    pub fn zones(&self) -> Vec<RECT> {
        if self.split < SAME || !self.ready() {
            return vec![self.area];
        }
        let mut out = vec![rect(self.split, BAR, self.area.right - self.split, self.area.bottom - BAR)];
        for p in self.pieces.iter().filter(|p| p.times != 0) {
            let far = self.by * p.times;
            let (left, right) = (p.area.left + far.min(0) - 1, p.area.right + far.max(0) + 1);
            // Lo que pasa bajo el panel ya va en la primera zona.
            let r = RECT { left: left.max(0), right: right.min(self.split), ..p.area };
            if r.left < r.right {
                out.push(r);
            }
        }
        out
    }
    pub fn done(&self) -> bool {
        self.time() >= 1.
    }
    /// Sitio del campo de texto en este momento.
    pub fn field(&self) -> Field {
        let Field(hwnd, x, y, w) = self.field;
        let x = x + (self.by as f32 * (1. - smooth(self.time()))).round() as i32;
        // Es una ventana aparte: no puede quedar por encima del panel.
        Field(hwnd, x, y, w.min(self.split - x).max(1))
    }
    pub fn target(&self) -> Field {
        self.field
    }
    pub unsafe fn forget(&mut self) {
        for c in [self.back.take(), self.new.take()].into_iter().flatten() {
            c.free();
        }
        for p in self.pieces.drain(..) {
            p.dark.free();
            p.light.free();
        }
    }
    pub unsafe fn free(mut self) {
        self.forget();
        self.old.free();
    }
    pub fn ready(&self) -> bool {
        self.new.is_some()
    }
    pub unsafe fn fill(&mut self, new: Canvas, s: &Scene) {
        self.new = Some(new);
        self.back = Some(ground(Ground::Bare, || s.capture(self.area)));
        for (area, times) in pieces(s) {
            let (dark, light) = (
                ground(Ground::Flat(0), || s.capture(area)),
                ground(Ground::Flat(0xffffff), || s.capture(area)),
            );
            if dark.bits.is_null() || light.bits.is_null() {
                dark.free();
                light.free();
                continue;
            }
            self.pieces.push(Piece { area, times, dark, light });
        }
        self.since.get_or_insert_with(Instant::now);
    }
    pub unsafe fn draw(&self, out: &Canvas, clip: &RECT, part: &RECT) {
        let (Some(new), Some(back)) = (self.new, self.back) else { return };
        if new.bits.is_null() || back.bits.is_null() {
            return;
        }
        let w = self.area.right;
        let shift = (self.by as f32 * 256. * (1. - smooth(self.time()))) as i32;
        let pieces: Vec<_> =
            self.pieces.iter().map(|p| (p.area, shift * p.times, Shared(p.dark), Shared(p.light))).collect();
        let t = ease(self.time());
        // En ventanas estrechas cambia el tamaño del logo: el paso de uno a otro es casi inmediato.
        // A partir de este ancho todo mide lo mismo y basta con moverlo.
        let swap = if self.split >= SAME { 256 } else { (256. * self.since.map_or(1., |t| past(t, 70.))) as u16 };
        let (split, opens) = (self.split as usize * 4, self.opens);
        let (old, new, back) = (Shared(self.old), Shared(new), Shared(back));
        rows(out, clip, part, &|y, line| {
            let (old, new, back) = (&old, &new, &back);
            let at = y - BAR;
            let (old, new, back) = unsafe { (row(&old.0, 0, at, w), row(&new.0, 0, at, w), row(&back.0, 0, at, w)) };
            let make = |line: &mut [u8]| {
                line.copy_from_slice(back);
                for (r, shift, dark, light) in pieces.iter().filter(|p| (p.0.top..p.0.bottom).contains(&y)) {
                    let at = y - r.top;
                    let (dark, light) = unsafe { (row(&dark.0, 0, at, dark.0.w), row(&light.0, 0, at, light.0.w)) };
                    lay(line, dark, light, r.left * 256 + shift);
                }
                let (home, side) = line.split_at_mut(split);
                if swap < 256 {
                    under(home, &old[..split], swap);
                }
                if opens {
                    if swap < 256 {
                        under(side, &old[split..], swap);
                    }
                    drift(side, &new[split..], 0, (SLIDE * 256. * (1. - t)) as usize, (256. * t) as u16);
                } else {
                    drift(side, &old[split..], 0, (SLIDE * 256. * t) as usize, 256 - (256. * t) as u16);
                }
            };
            if line.len() == back.len() {
                make(line);
            } else {
                let mut all = vec![0u8; back.len()];
                make(&mut all);
                let x = part.left as usize * 4;
                line.copy_from_slice(&all[x..x + line.len()]);
            }
        });
    }
}
/// Deja ver `old` por debajo: `n` va de 0 (solo `old`) a 256 (nada de `old`).
fn under(line: &mut [u8], old: &[u8], n: u16) {
    for (o, b) in line.iter_mut().zip(old) {
        *o = ((*b as u16 * (256 - n) + *o as u16 * n) >> 8) as u8;
    }
}
/// Zonas con contenido del inicio y cuánto se mueve cada una.
fn pieces(s: &Scene) -> Vec<(RECT, i32)> {
    let mut out: Vec<(RECT, i32)> = vec![];
    let mut center: Option<RECT> = None;
    for l in s.labels.iter().filter(|l| l.0.top >= BAR && l.0.left < s.body) {
        let r = RECT { left: l.0.left - 6, top: l.0.top - 6, right: l.0.right + 6, bottom: l.0.bottom + 6 };
        if matches!(l.5, Clock) || matches!(l.5, NoneOp) && l.2 > 0 {
            out.push((r, 0));
        } else if matches!(l.5, Panel(_)) {
            // Anclado al borde derecho: recorre el doble que el centro.
            out.push((r, 2));
        } else {
            let c = center.get_or_insert(r);
            c.left = c.left.min(r.left);
            c.top = c.top.min(r.top);
            c.right = c.right.max(r.right);
            c.bottom = c.bottom.max(r.bottom);
        }
    }
    out.extend(center.map(|r| (r, 1)));
    // Lo de la derecha del borde es el panel, no el inicio.
    let home = rect(0, BAR, s.body, s.height - BAR);
    out.into_iter().filter_map(|(r, n)| Some((meet(&r, &home)?, n))).collect()
}
/// Coloca en la fila un trozo cuya esquina está en `x` (1/256 de píxel).
/// `dark` y `light` son ese trozo sobre negro y sobre blanco.
fn lay(line: &mut [u8], dark: &[u8], light: &[u8], x: i32) {
    let (px, part) = (x.div_euclid(256), x.rem_euclid(256));
    let (width, own) = ((line.len() / 4) as i32, (dark.len() / 4) as i32);
    // El primer píxel se pierde: es margen vacío, y así cada uno tiene vecino.
    let from = (px + 1).max(0);
    let to = (px + own).min(width);
    if from >= to {
        return;
    }
    let count = (to - from) as usize * 4;
    let src = (from - px) as usize * 4;
    let line = &mut line[from as usize * 4..][..count];
    let (d, l) = (&dark[src..][..count], &light[src..][..count]);
    let (d1, l1) = (&dark[src - 4..][..count], &light[src - 4..][..count]);
    for i in 0..count {
        let mix = |a: u8, b: u8| a as i32 * (256 - part) + b as i32 * part;
        let ink = mix(d[i], d1[i]);
        let gap = (mix(l[i], l1[i]) - ink).max(0);
        line[i] = ((ink + line[i] as i32 * gap / 255 + 128) >> 8).min(255) as u8;
    }
}
#[test]
fn moves_only_the_content() {
    let back = vec![100u8; 160];
    // Margen vacío, un píxel opaco, otro a medias y margen.
    let px = |v: [u8; 4]| v.iter().flat_map(|v| [*v; 4]).collect::<Vec<u8>>();
    let (dark, light) = (px([0, 200, 60, 0]), px([255, 200, 187, 255]));
    let run = |x: i32| {
        let mut line = back.clone();
        lay(&mut line, &dark, &light, x);
        line.chunks(4).map(|p| p[0]).collect::<Vec<_>>()
    };
    let at = run(10 * 256);
    assert_eq!((at[10], at[11], at[12], at[13], at[14]), (100, 200, 110, 100, 100));
    // A medio píxel, el borde se reparte entre dos.
    let at = run(10 * 256 + 128);
    assert_eq!((at[10], at[11], at[13]), (100, 150, 105));
    for far in [-90, -3, -1, 38, 39, 90] {
        assert_eq!(run(far * 256 + 7).len(), 40);
    }
}
