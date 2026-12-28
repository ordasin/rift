//! Fondos dibujados por RIFT con el color de acento. No ocupan espacio en el ejecutable
//! y se calculan una sola vez por tamaño de ventana.
use super::*;

pub const NAMES: [&str; 7] = ["Aura", "Aurora", "Neón", "Dunas", "Nebulosa", "Ciudad", "Relieve"];
/// En la configuración, `wall` guarda el número de fondo a partir de este valor.
pub const FIRST: usize = 10;
type C = [f32; 3];

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}
fn noise(x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i32, fy as i32);
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (u, v) = (ease(x - fx), ease(y - fy));
    let row = |j| {
        let a = hash(ix, iy + j);
        a + (hash(ix + 1, iy + j) - a) * u
    };
    let a = row(0);
    a + (row(1) - a) * v
}
fn fbm(mut x: f32, mut y: f32, octaves: usize) -> f32 {
    let (mut sum, mut size, mut all) = (0., 0.5, 0.);
    for _ in 0..octaves {
        sum += noise(x, y) * size;
        all += size;
        (x, y) = (x * 2.03 + 17.1, y * 2.03 + 9.7);
        size *= 0.5;
    }
    sum / all
}
fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: C, b: C, t: f32) -> C {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn plus(a: C, b: C, t: f32) -> C {
    std::array::from_fn(|i| a[i] + b[i] * t)
}
fn glow(x: f32, y: f32, cx: f32, cy: f32, size: f32) -> f32 {
    (-((x - cx).powi(2) + (y - cy).powi(2)) / (size * size)).exp()
}
/// Gira el tono para acompañar al acento con un segundo color.
fn turn(c: C, degrees: f32) -> C {
    let (s, k) = degrees.to_radians().sin_cos();
    let (a, b) = ((1. - k) / 3., s / 3f32.sqrt());
    [
        c[0] * (k + a) + c[1] * (a - b) + c[2] * (a + b),
        c[0] * (a + b) + c[1] * (k + a) + c[2] * (a - b),
        c[0] * (a - b) + c[1] * (a + b) + c[2] * (k + a),
    ]
    .map(|v| v.clamp(0., 1.))
}
fn stars(x: f32, y: f32, scale: f32) -> f32 {
    let (gx, gy) = (x * scale, y * scale);
    let (ix, iy) = (gx.floor() as i32, gy.floor() as i32);
    let seed = hash(ix * 7 + 3, iy * 13 + 5);
    if seed < 0.93 {
        return 0.;
    }
    let (cx, cy) = (hash(ix, iy + 991) * 0.6 + 0.2, hash(ix + 577, iy) * 0.6 + 0.2);
    let d = (gx - gx.floor() - cx).hypot(gy - gy.floor() - cy);
    step(0.12, 0., d) * (seed - 0.93) * 13.
}
/// Color de un punto. `x` e `y` se miden en alturas de ventana y `a` es su ancho.
fn at(kind: usize, x: f32, y: f32, a: f32, px: f32, main: C, side: C) -> C {
    let night = plus([0.028, 0.028, 0.042], main, 0.03);
    match kind {
        1 => {
            let mut c = mix(night, plus(night, side, 0.12), y);
            c = plus(c, [1.; 3], stars(x, y, 46.) * 0.7 * step(0.75, 0.2, y));
            for (n, high) in [(0., 0.44), (5.3, 0.58)] {
                let line = high + 0.26 * (fbm(x * 0.9 + n, 0.4 + n, 3) - 0.5) + 0.03 * (x * 5. + n).sin();
                let up = line - y;
                let rays = 0.45 + 0.75 * noise(x * 26. + n * 9. + up * 2., n);
                let body = if up > 0. { (-up * 5.2).exp() } else { (up * 60.).exp() };
                let color = mix(main, side, (up * 2.6).clamp(0., 1.));
                c = plus(c, color, body * rays * 0.62);
            }
            for (n, base, tone) in [(3., 0.80, 0.075), (9., 0.90, 0.03)] {
                let top = base - 0.22 * (fbm(x * 1.7 + n, n, 5) - 0.42);
                let cover = step(top - px, top + px, y);
                c = mix(c, plus([0.012; 3], main, tone), cover);
            }
            c
        }
        2 => {
            let edge = 0.66;
            if y < edge {
                let t = y / edge;
                let mut c = mix(night, plus(night, main, 0.42), t.powf(2.4));
                c = plus(c, [1.; 3], stars(x, y, 40.) * 0.6 * (1. - t));
                let (cx, cy, r) = (a * 0.8, 0.40, 0.23);
                let d = (x - cx).hypot(y - cy);
                c = plus(c, main, glow(x, y, cx, cy, 0.42) * 0.32);
                let down = (y - cy + r) / (2. * r);
                let gap = down > 0.5 && ((down - 0.5) * 15.).fract() < 0.12 + (down - 0.5) * 0.7;
                if !gap {
                    c = mix(c, mix(side, main, down), step(r + px, r - px, d) * 0.95);
                }
                let top = edge - 0.02 - 0.2 * (fbm(x * 2.6 + 4., 1., 5) - 0.3).max(0.);
                mix(c, plus([0.02; 3], main, 0.05), step(top - px, top + px, y))
            } else {
                let deep = y - edge + 0.006;
                let far = 0.12 / deep;
                let near = |v: f32, w: f32| {
                    let f = (v - v.round()).abs();
                    step(w, 0., f)
                };
                let line = near((x - a / 2.) * far * 13., far * px * 18.).max(near(far * 2.2, far * far * px * 26.));
                let fade = step(0., 0.1, deep) * 0.6 + 0.15;
                let c = plus(night, main, 0.3 * (-deep * 16.).exp());
                plus(c, mix(main, side, 0.4), line * fade * 0.8)
            }
        }
        3 => {
            let mut c = mix(night, plus(night, main, 0.38), step(0., 0.8, y));
            c = plus(c, [1.; 3], stars(x, y, 38.) * 0.5 * step(0.5, 0.1, y));
            let (cx, cy) = (a * 0.8, 0.27);
            c = plus(c, main, glow(x, y, cx, cy, 0.38) * 0.3);
            let d = (x - cx).hypot(y - cy);
            c = mix(c, mix(main, [1.; 3], 0.55), step(0.105 + px, 0.105 - px, d));
            for n in 0..5 {
                let k = n as f32;
                let ridge = |x: f32| {
                    let wave = noise(x * (1.0 + k * 0.28) + k * 7.7, k) - 0.5;
                    0.56 + k * 0.1 + wave * (0.22 + k * 0.04)
                };
                let top = ridge(x);
                let slope = (ridge(x + 0.012) - top) / 0.012;
                let depth = (y - top).max(0.);
                let light = step(-0.25, 0.35, slope) * (-depth * 4.).exp();
                let sand = plus([0.03; 3], main, 0.2 - k * 0.04 + light * (0.5 - k * 0.05));
                c = mix(c, sand, step(top - px, top + px, y));
            }
            c
        }
        4 => {
            let (qx, qy) = (fbm(x * 1.5, y * 1.5, 4), fbm(x * 1.5 + 5.2, y * 1.5 + 1.3, 4));
            let cloud = fbm(x * 1.6 + qx * 2.2, y * 1.6 + qy * 2.2, 5);
            let dense = step(0.38, 0.78, cloud);
            let mut c = plus(night, main, dense * 0.62);
            c = plus(c, side, step(0.42, 0.72, qx) * dense * 0.55);
            c = plus(c, [1.; 3], dense.powi(4) * 0.22);
            plus(c, [1.; 3], (stars(x, y, 34.) + stars(x + 3., y, 70.) * 0.6) * (1. - dense * 0.6))
        }
        5 => {
            let mut c = mix(night, plus(night, main, 0.55), step(0.1, 0.85, y));
            c = plus(c, side, glow(x, y, a * 0.72, 0.72, 0.42) * 0.3);
            c = plus(c, [1.; 3], stars(x, y, 40.) * 0.4 * step(0.45, 0.1, y));
            for (n, (size, base, tall)) in [(0.055, 0.62, 0.20), (0.075, 0.74, 0.26), (0.11, 0.9, 0.3)].into_iter().enumerate() {
                let k = n as i32;
                let col = (x / size + k as f32 * 0.37).floor();
                let top = base - tall * hash(col as i32, 40 + k).powf(1.6);
                if y < top {
                    continue;
                }
                let near = k as f32 / 2.;
                c = plus([0.02; 3], main, 0.19 - near * 0.15);
                let (wx, wy) = (x / 0.0085, y / 0.0135);
                let lit = hash(wx.floor() as i32, wy.floor() as i32 + 77 * (k + 1)) > 0.82;
                let (fx, fy) = (wx.fract(), wy.fract());
                if lit && fx > 0.3 && fx < 0.8 && fy > 0.3 && fy < 0.75 && y > top + 0.014 {
                    let warm = hash(wx.floor() as i32 + 5, wy.floor() as i32) > 0.5;
                    c = plus(c, if warm { main } else { mix(side, [1.; 3], 0.4) }, 0.25 + near * 0.4);
                }
            }
            mix(c, plus(night, main, 0.12), step(0.86, 1.05, y) * 0.6)
        }
        6 => {
            let v = fbm(x * 1.15 + 2.7, y * 1.15 + 8.1, 3) * 15.;
            let slope = {
                let e = px * 1.5;
                let dx = fbm((x + e) * 1.15 + 2.7, y * 1.15 + 8.1, 3) * 15. - v;
                let dy = fbm(x * 1.15 + 2.7, (y + e) * 1.15 + 8.1, 3) * 15. - v;
                dx.hypot(dy) / 1.5
            };
            let f = (v - v.round()).abs() / slope.max(1e-5);
            let strong = v.round() as i32 % 4 == 0;
            let c = plus(night, main, 0.02 + 0.16 * step(5., 11., v));
            plus(c, mix(main, side, y), step(1.5, 0.4, f) * if strong { 0.62 } else { 0.2 })
        }
        _ => {
            // Seda: manchas de luz deformadas por un ruido muy suave.
            let bend = fbm(x * 0.8 + 1.7, y * 0.8 + 4.2, 3) - 0.5;
            let (sx, sy) = (x + bend * 0.9, y + bend * 0.7);
            let mut c = plus(night, main, glow(sx, sy, a * 0.16, 0.16, 0.52) * 0.62);
            c = plus(c, side, glow(sx, sy, a * 0.88, 0.86, 0.6) * 0.6);
            c = plus(c, mix(main, side, 0.5), glow(sx, sy, a * 0.62, 0.3, 0.36) * 0.2);
            let fold = (sx * 2.1 + sy * 3.3 + bend * 7.).sin() * 0.5 + 0.5;
            plus(c, mix(main, side, y), fold.powi(9) * 0.10)
        }
    }
}
/// Píxeles 0xRRGGBB. Reparte las filas entre varios hilos y termina antes de volver.
pub fn render(kind: usize, w: i32, h: i32, accent: u32) -> Vec<u32> {
    let (w, h) = (w.max(1) as usize, h.max(1) as usize);
    let main = [16, 8, 0].map(|s| (accent >> s & 255) as f32 / 255.);
    // Un acento blanco no tiene tono que girar.
    let gray = main.iter().cloned().fold(0., f32::max) - main.iter().cloned().fold(1., f32::min) < 0.08;
    let (main, side) = if gray { (main.map(|v| v * 0.55), [0.35, 0.38, 0.46]) } else { (main, turn(main, -52.)) };
    let mut out = vec![0u32; w * h];
    let crew = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 8));
    let band = h.div_ceil(crew);
    let px = 1. / h as f32;
    std::thread::scope(|s| {
        for (n, rows) in out.chunks_mut(band * w).enumerate() {
            s.spawn(move || {
                for (i, p) in rows.iter_mut().enumerate() {
                    let (ix, iy) = (i % w, i / w + n * band);
                    let c = at(kind, (ix as f32 + 0.5) * px, (iy as f32 + 0.5) * px, w as f32 * px, px, main, side);
                    // Un grano invisible evita las franjas en los degradados oscuros.
                    let grain = hash(ix as i32, iy as i32) - 0.5;
                    let v = c.map(|v| (v.clamp(0., 1.) * 255. + grain).round().clamp(0., 255.) as u32);
                    *p = v[0] << 16 | v[1] << 8 | v[2];
                }
            });
        }
    });
    out
}
/// Fondo listo para copiar a la pantalla.
pub struct Done {
    pub turn: usize,
    pub size: (i32, i32),
    pub pixels: Vec<u32>,
    pub frost: Frost,
}
/// Copia pequeña y desenfocada del fondo.
#[derive(Clone, Default)]
pub struct Frost {
    pub pixels: Vec<u32>,
    pub size: (i32, i32),
}
fn blend(a: u32, b: u32, n: u32) -> u32 {
    let c = |s: u32| ((a >> s & 255) * (256 - n) + (b >> s & 255) * n) >> 8;
    c(16) << 16 | c(8) << 8 | c(0)
}
impl Frost {
    fn new(p: &[u32], w: i32, h: i32) -> Self {
        let (sw, sh) = ((w / 16).max(8), (h / 16).max(8));
        let mut out = Vec::with_capacity((sw * sh) as usize);
        for y in 0..sh {
            for x in 0..sw {
                let mut sum = [0u32; 3];
                for j in 0..4 {
                    for i in 0..4 {
                        let (px, py) = (((x * 4 + i) * w) / (sw * 4), ((y * 4 + j) * h) / (sh * 4));
                        let c = p[(py * w + px) as usize];
                        for (k, s) in sum.iter_mut().zip([16, 8, 0]) {
                            *k += c >> s & 255;
                        }
                    }
                }
                out.push(sum[0] / 16 << 16 | sum[1] / 16 << 8 | sum[2] / 16);
            }
        }
        for _ in 0..2 {
            out = design::soften(&out, sw, sh);
        }
        Self { pixels: out, size: (sw, sh) }
    }
    /// Cristal de una zona de la ventana, ampliado y teñido. `tint` cubre `cover` de 256.
    pub fn glass(&self, window: (i32, i32), r: RECT, tint: u32, cover: u32) -> Vec<u32> {
        let (sw, sh) = self.size;
        let spot = |v: i32, all: i32, small: i32| {
            let t = (((v as i64 * 2 + 1) * small as i64 * 128 / all.max(1) as i64) - 128).max(0) as i32;
            let a = (t >> 8).min(small - 1);
            (a, (a + 1).min(small - 1), (t & 255) as u32)
        };
        let columns: Vec<_> = (r.left..r.right).map(|x| spot(x, window.0, sw)).collect();
        let mut out = Vec::with_capacity(columns.len() * (r.bottom - r.top).max(0) as usize);
        for y in r.top..r.bottom {
            let (a, b, v) = spot(y, window.1, sh);
            let at = |x: i32, y: i32| self.pixels[(y * sw + x) as usize];
            for &(l, m, u) in &columns {
                let top = blend(at(l, a), at(m, a), u);
                let low = blend(at(l, b), at(m, b), u);
                out.push(blend(blend(top, low, v), tint, cover));
            }
        }
        out
    }
}
/// Encargo de un fondo: una foto, o un dibujo con su color.
pub struct Order {
    pub turn: usize,
    pub size: (i32, i32),
    pub photo: Option<PathBuf>,
    pub view: Option<(usize, u32)>,
    /// Tinte de las dos filas de la barra.
    pub bars: [u32; 2],
}
impl Order {
    pub fn work(self) -> Done {
        let (w, h) = self.size;
        let photo = self.photo.and_then(|p| unsafe { photo(&p, w, h) });
        // Una foto dañada no deja la ventana en negro.
        let mut p = photo.unwrap_or_else(|| {
            let (kind, accent) = self.view.unwrap_or((0, 0x8a8aa0));
            render(kind, w, h, accent)
        });
        let deep = (h / 4).min(180);
        for (y, row) in p.chunks_mut(w as usize).enumerate() {
            let y = y as i32;
            // Oscurece los bordes para que la hora y los botones se lean.
            let dark = ((deep - y).max(0) * 102 + (y - h + deep).max(0) * 119) / deep.max(1);
            if dark > 0 {
                row.iter_mut().for_each(|c| *c = blend(*c, 0, dark as u32));
            }
        }
        let frost = Frost::new(&p, w, h);
        for (r, tint) in [(rect(0, 0, w, 44), self.bars[0]), (rect(0, 44, w, 52), self.bars[1])] {
            let at = (r.top * w) as usize;
            let bar = frost.glass(self.size, r, tint, 196);
            let end = (at + bar.len()).min(p.len());
            p[at..end].copy_from_slice(&bar[..end - at]);
        }
        Done { turn: self.turn, size: self.size, pixels: p, frost }
    }
}
/// Foto recortada al tamaño de la ventana. Tras la barra queda su reflejo.
pub unsafe fn photo(path: &std::path::Path, w: i32, h: i32) -> Option<Vec<u32>> {
    use windows_sys::Win32::Graphics::GdiPlus::*;
    let mut image = null_mut();
    if GdipLoadImageFromFile(wide(&path.to_string_lossy()).as_ptr(), &mut image) != 0 {
        return None;
    }
    let (mut a, mut b) = (0, 0);
    GdipGetImageWidth(image, &mut a);
    GdipGetImageHeight(image, &mut b);
    let mut p = vec![0u32; (w * h) as usize];
    let (mut bmp, mut g) = (null_mut(), null_mut());
    let mut good = false;
    if a > 0 && b > 0 && h > BAR && GdipCreateBitmapFromScan0(w, h, w * 4, design::RGB32, p.as_mut_ptr().cast(), &mut bmp) == 0 {
        if GdipGetImageGraphicsContext(bmp.cast(), &mut g) == 0 {
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBilinear);
            let (x, y) = ui::cover(a as i32, b as i32, w, h - BAR);
            let (left, top) = ((a as i32 - x) / 2, (b as i32 - y) / 2);
            good = GdipDrawImageRectRectI(
                g, image, 0, BAR, w, h - BAR, left, top, x, y, UnitPixel, null_mut(), 0, null_mut(),
            ) == 0;
            GdipDeleteGraphics(g);
        }
        GdipDisposeImage(bmp.cast());
    }
    GdipDisposeImage(image);
    let w = w as usize;
    for y in 0..(BAR as usize).min(h as usize) {
        let from = (2 * BAR as usize - 1 - y).min(h as usize - 1) * w;
        p.copy_within(from..from + w, y * w);
    }
    good.then(|| p.into_iter().map(|c| c & 0xffffff).collect())
}
#[test]
fn glass_keeps_the_color() {
    let f = Frost::new(&vec![0x406080; 320 * 200], 320, 200);
    let g = f.glass((320, 200), rect(10, 20, 30, 40), 0, 0);
    assert_eq!(g.len(), 30 * 40);
    assert!(g.iter().all(|c| (0x40..=0x40).contains(&(c >> 16)) && (c & 255).abs_diff(0x80) < 2));
}
#[test]
fn orders_fill_the_window() {
    let order = |photo: Option<PathBuf>| Order { turn: 3, size: (300, 220), photo, view: None, bars: [0, 0] };
    for photo in [None, Some("no-existe.png".into())] {
        let d = order(photo).work();
        assert_eq!((d.turn, d.pixels.len()), (3, 300 * 220));
    }
}
#[test]
fn scenes_leave_text_readable() {
    for kind in 0..NAMES.len() {
        for accent in design::ACCENTS {
            let p = render(kind, 160, 90, accent);
            assert_eq!(p.len(), 160 * 90);
            let mean = p.iter().map(|c| design::luma(*c)).sum::<u32>() / p.len() as u32;
            assert!((5..95).contains(&mean), "{kind} {accent:x}: {mean}");
        }
    }
}
