use super::*;
use windows::{core::Interface, Win32::System::Com::IStream};
use windows_sys::Win32::Graphics::GdiPlus::*;
pub const SITES: [(&str, &str); 4] = [
    ("Discord", "discord.com/app"),
    ("YouTube", "youtube.com"),
    ("Twitch", "twitch.tv"),
    ("Steam", "store.steampowered.com"),
];
pub const THEMES: [&str; 8] = [
    "Carbon", "Phantom", "Ice", "OLED", "Synth", "Aurora", "Dune", "Rose",
];
pub const ACCENTS: [u32; 8] = [
    0xff4035, 0xb18aff, 0x68dafa, 0xf5f5f5, 0xff5bd0, 0x3fe0a0, 0xffa550, 0xff7596,
];
pub const BARS: [u32; 8] = [
    0x131315, 0x171323, 0x0d1b25, 0x000000, 0x190f24, 0x0b1815, 0x1a1410, 0x1e1117,
];
pub const LAST: usize = THEMES.len() - 1;
/// Fila de la dirección, pestaña activa, pestaña fijada y tarjetas de los paneles.
pub const NAV: [u32; 8] = [
    0x19191c, 0x211933, 0x122839, 0x070707, 0x231532, 0x10221d, 0x251c15, 0x291820,
];
pub const ACTIVE: [u32; 8] = [
    0x262528, 0x2a2042, 0x193243, 0x232323, 0x35204b, 0x1a372d, 0x3a2b1f, 0x402532,
];
pub const PIN: [u32; 8] = [
    0x1e1e21, 0x211933, 0x132938, 0x121212, 0x261737, 0x12261f, 0x291f17, 0x2d1a23,
];
pub const TILE: [u32; 8] = [
    0x27272c, 0x29233f, 0x1a3244, 0x19191b, 0x301e43, 0x183128, 0x34271d, 0x38212c,
];
/// Fondo generado que acompaña a cada tema nuevo.
pub const VIEW: [Option<usize>; 8] = [None, None, None, None, Some(2), Some(1), Some(3), Some(4)];
pub struct Picture(
    pub *mut GpImage,
    #[allow(dead_code)] Option<IStream>,
    /// Necesita un fondo claro para distinguirse sobre la barra.
    bool,
    /// Su color más vivo. 0 si no tiene ninguno.
    pub u32,
);
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                GdipDisposeImage(self.0);
            }
        }
    }
}
impl Picture {
    pub unsafe fn stream(data: IStream) -> Option<Rc<Self>> {
        let mut pic = null_mut();
        if GdipLoadImageFromStream(data.as_raw(), &mut pic) != 0 {
            return None;
        }
        let (dark, tone) = nature(pic);
        Some(Rc::new(Self(pic, Some(data), dark, tone)))
    }
    /// Copia en memoria: GDI+ dejaría bloqueado el archivo mientras lo usa.
    pub unsafe fn file(path: &std::path::Path) -> Option<Rc<Self>> {
        let bytes = fs::read(path).ok()?;
        Self::stream(windows::Win32::UI::Shell::SHCreateMemStream(Some(&bytes))?)
    }
    /// Copia de unos píxeles 0xRRGGBB.
    pub unsafe fn pixels(p: &[u32], w: i32, h: i32) -> Option<Rc<Self>> {
        let mut bmp = null_mut();
        if GdipCreateBitmapFromScan0(w, h, 0, RGB32, null_mut(), &mut bmp) != 0 {
            return None;
        }
        let mut data = BitmapData {
            Width: w as u32,
            Height: h as u32,
            Stride: w * 4,
            PixelFormat: RGB32,
            Scan0: p.as_ptr() as _,
            Reserved: 0,
        };
        let area = Rect { X: 0, Y: 0, Width: w, Height: h };
        let mode = (ImageLockModeWrite | ImageLockModeUserInputBuf) as u32;
        if GdipBitmapLockBits(bmp, &area, mode, RGB32, &mut data) == 0 {
            GdipBitmapUnlockBits(bmp, &mut data);
        }
        Some(Rc::new(Self(bmp.cast(), None, false, 0)))
    }
    /// Icono que Windows da a un archivo: el suyo o, si aún no se puede leer, el de su tipo.
    pub unsafe fn shell(path: &std::path::Path, own: bool) -> Option<Rc<Self>> {
        use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES};
        const SIDE: i32 = 32;
        let mut info: SHFILEINFOW = std::mem::zeroed();
        let own = own && path.exists();
        let flags = SHGFI_ICON | SHGFI_LARGEICON | if own { 0 } else { SHGFI_USEFILEATTRIBUTES };
        // 0x80: un archivo corriente.
        let name = wide(&path.to_string_lossy());
        if SHGetFileInfoW(name.as_ptr(), 0x80, &mut info, size_of::<SHFILEINFOW>() as u32, flags) == 0 || info.hIcon.is_null() {
            return None;
        }
        let c = Canvas::new(SIDE, SIDE);
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, c.bmp);
        let count = (SIDE * SIDE) as usize;
        std::ptr::write_bytes(c.bits, 0, count);
        DrawIconEx(dc, 0, 0, info.hIcon, SIDE, SIDE, 0, null_mut(), DI_NORMAL);
        GdiFlush();
        let mut p = std::slice::from_raw_parts(c.bits, count).to_vec();
        SelectObject(dc, old);
        DeleteDC(dc);
        c.free();
        DestroyIcon(info.hIcon);
        // Los iconos antiguos no traen transparencia: lo dibujado es opaco.
        if p.iter().all(|v| v >> 24 == 0) {
            p.iter_mut().filter(|v| **v != 0).for_each(|v| *v |= 0xff000000);
        }
        let mut bmp = null_mut();
        // 32 bits con transparencia ya multiplicada.
        if GdipCreateBitmapFromScan0(SIDE, SIDE, 0, 0x000E_200B, null_mut(), &mut bmp) != 0 {
            return None;
        }
        let mut data = BitmapData {
            Width: SIDE as u32,
            Height: SIDE as u32,
            Stride: SIDE * 4,
            PixelFormat: 0x000E_200B,
            Scan0: p.as_ptr() as _,
            Reserved: 0,
        };
        let area = Rect { X: 0, Y: 0, Width: SIDE, Height: SIDE };
        let mode = (ImageLockModeWrite | ImageLockModeUserInputBuf) as u32;
        if GdipBitmapLockBits(bmp, &area, mode, 0x000E_200B, &mut data) == 0 {
            GdipBitmapUnlockBits(bmp, &mut data);
        }
        Some(Rc::new(Self(bmp.cast(), None, false, 0)))
    }
    pub unsafe fn save(&self, path: &std::path::Path) {
        // Codificador PNG de GDI+.
        let png = windows_sys::core::GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        GdipSaveImageToFile(self.0, wide(&path.to_string_lossy()).as_ptr(), &png, null_mut());
    }
    /// Alto que le corresponde con ese ancho.
    pub unsafe fn height(&self, w: i32) -> i32 {
        let (mut iw, mut ih) = (0, 0);
        GdipGetImageWidth(self.0, &mut iw);
        GdipGetImageHeight(self.0, &mut ih);
        w * ih as i32 / (iw as i32).max(1)
    }
    /// Reduce una imagen al ancho `w` y, como mucho, al alto `h`, desde su parte de arriba.
    pub unsafe fn shrink(data: &[u8], w: i32, h: i32) -> Option<(i32, Vec<u32>)> {
        let pic = Self::stream(windows::Win32::UI::Shell::SHCreateMemStream(Some(data))?)?;
        let all = pic.height(w);
        let h = h.min(all).max(1);
        let c = Canvas::new(w, h);
        let dc = CreateCompatibleDC(null_mut());
        let old = SelectObject(dc, c.bmp);
        let mut g = null_mut();
        if GdipCreateFromHDC(dc, &mut g) == 0 {
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBilinear);
            GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
            GdipDrawImageRectI(g, pic.0, 0, 0, w, all);
            GdipDeleteGraphics(g);
        }
        GdiFlush();
        let p = std::slice::from_raw_parts(c.bits, (w * h) as usize).to_vec();
        SelectObject(dc, old);
        DeleteDC(dc);
        c.free();
        Some((h, p))
    }
    pub unsafe fn draw(&self, dc: HDC, x: f32, y: f32, size: f32) {
        let mut g = null_mut();
        if self.2 {
            form(dc, (x - 2., y - 2., size + 4., size + 4.), 4., 0xffe9e9ee, None, None);
        }
        if !self.0.is_null() && GdipCreateFromHDC(dc, &mut g) == 0 {
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipDrawImageRect(g, self.0, x, y, size, size);
            GdipDeleteGraphics(g);
        }
    }
    /// Medio transparente y sin color: la pestaña está dormida.
    pub unsafe fn faded(&self, dc: HDC, x: f32, y: f32, size: f32) {
        const RED: f32 = 0.45;
        const REST: f32 = 0.35;
        let m = ColorMatrix {
            m: [
                RED, 0.15, 0.15, 0., 0., //
                REST, 0.65, REST, 0., 0., //
                0.12, 0.12, 0.42, 0., 0., //
                0., 0., 0., 0.55, 0., //
                0., 0., 0., 0., 1.,
            ],
        };
        let (mut g, mut a, mut w, mut h) = (null_mut(), null_mut(), 0, 0);
        if self.2 {
            form(dc, (x - 2., y - 2., size + 4., size + 4.), 4., 0x70e9e9ee, None, None);
        }
        if self.0.is_null() || GdipCreateFromHDC(dc, &mut g) != 0 {
            return;
        }
        GdipGetImageWidth(self.0, &mut w);
        GdipGetImageHeight(self.0, &mut h);
        if GdipCreateImageAttributes(&mut a) == 0 {
            GdipSetImageAttributesColorMatrix(a, ColorAdjustTypeDefault, 1, &m, null_mut(), ColorMatrixFlagsDefault);
            GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
            GdipDrawImageRectRect(g, self.0, x, y, size, size, 0., 0., w as f32, h as f32, UnitPixel, a, 0, null_mut());
            GdipDisposeImageAttributes(a);
        }
        GdipDeleteGraphics(g);
    }
}
/// 32 bits sin transparencia.
pub const RGB32: i32 = 0x0002_2009;
/// Rellena un rectángulo redondeado con una imagen ampliada a `area`, un tinte y un filo (ARGB).
pub unsafe fn paper(dc: HDC, r: RECT, radius: f32, pic: &Picture, area: RECT, tint: u32, edge: u32) {
    let (mut g, mut t, mut path) = (null_mut(), null_mut(), null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    let (mut iw, mut ih) = (0, 0);
    GdipGetImageWidth(pic.0, &mut iw);
    GdipGetImageHeight(pic.0, &mut ih);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetInterpolationMode(g, InterpolationModeBilinear);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (x, y) = (r.left as f32, r.top as f32);
    let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    if w > 0. && h > 0. && iw > 0 && ih > 0 && GdipCreateTexture(pic.0, WrapModeTileFlipXY, &mut t) == 0 {
        GdipTranslateTextureTransform(t, area.left as f32, area.top as f32, MatrixOrderPrepend);
        let (sx, sy) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
        GdipScaleTextureTransform(t, sx / iw as f32, sy / ih as f32, MatrixOrderPrepend);
        GdipCreatePath(FillModeWinding, &mut path);
        outline(path, x, y, w, h, radius);
        GdipFillPath(g, t.cast(), path);
        let mut brush = null_mut();
        if tint != 0 && GdipCreateSolidFill(tint, &mut brush) == 0 {
            GdipFillPath(g, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
        }
        GdipDeletePath(path);
        let mut pen = null_mut();
        if edge != 0 && GdipCreatePen1(edge, 1., UnitPixel, &mut pen) == 0 {
            GdipCreatePath(FillModeWinding, &mut path);
            outline(path, x + 0.5, y + 0.5, w - 1., h - 1., radius - 0.5);
            GdipDrawPath(g, pen, path);
            GdipDeletePath(path);
            GdipDeletePen(pen);
        }
        GdipDeleteBrush(t.cast());
    }
    GdipDeleteGraphics(g);
}
unsafe fn outline(path: *mut GpPath, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    if radius <= 0. {
        GdipAddPathRectangle(path, x, y, w, h);
        return;
    }
    let d = (radius * 2.).min(w).min(h);
    GdipAddPathArc(path, x, y, d, d, 180., 90.);
    GdipAddPathArc(path, x + w - d, y, d, d, 270., 90.);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0., 90.);
    GdipAddPathArc(path, x, y + h - d, d, d, 90., 90.);
    GdipClosePathFigure(path);
}
pub fn soften(p: &[u32], w: i32, h: i32) -> Vec<u32> {
    let mut out = Vec::with_capacity(p.len());
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 3];
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (i, j) = ((x + dx).clamp(0, w - 1), (y + dy).clamp(0, h - 1));
                    let c = p[(j * w + i) as usize];
                    for (k, s) in sum.iter_mut().zip([16, 8, 0]) {
                        *k += c >> s & 255;
                    }
                }
            }
            out.push(sum[0] / 9 << 16 | sum[1] / 9 << 8 | sum[2] / 9);
        }
    }
    out
}
#[test]
fn blur_keeps_flat_areas() {
    assert_eq!(soften(&[0x204060; 12], 4, 3), vec![0x204060; 12]);
}
/// Luminosidad media de los píxeles visibles, con una muestra de 16 × 16 al recibir el icono.
/// Si necesita un fondo claro, y su color más vivo.
unsafe fn nature(pic: *mut GpImage) -> (bool, u32) {
    let (mut w, mut h) = (0, 0);
    GdipGetImageWidth(pic, &mut w);
    GdipGetImageHeight(pic, &mut h);
    let mut colors = vec![];
    for n in 0..256u32 {
        let mut c = 0;
        let (x, y) = ((n % 16) * w / 16, (n / 16) * h / 16);
        if GdipBitmapGetPixel(pic.cast(), x as i32, y as i32, &mut c) == 0 {
            colors.push(c);
        }
    }
    (mostly_dark(&colors), vivid(&colors))
}
/// Media de los píxeles, en la que cada uno pesa según lo intenso que es su color.
fn vivid(argb: &[u32]) -> u32 {
    let (mut sum, mut all) = ([0u64; 3], 0);
    for c in argb.iter().filter(|c| **c >> 24 > 100) {
        let part = [c >> 16 & 255, c >> 8 & 255, c & 255];
        let spread = (part.iter().max().unwrap() - part.iter().min().unwrap()) as u64;
        if spread > 40 {
            all += spread;
            (0..3).for_each(|n| sum[n] += part[n] as u64 * spread);
        }
    }
    if all == 0 {
        return 0;
    }
    let c = sum.iter().fold(0, |c, s| c << 8 | (s / all) as u32);
    // Un color muy oscuro no se vería como brillo.
    if luma(c) < 80 { mix(c, 0xffffff, 28) } else { c }
}
/// Color que domina en una foto, listo para usarse como acento. Nada si es casi gris.
pub fn dominant(p: &[u32]) -> Option<u32> {
    const SIDES: usize = 24;
    let mut bins = [[0u64; 4]; SIDES];
    for c in p {
        let part = [c >> 16 & 255, c >> 8 & 255, c & 255].map(|v| v as i32);
        let (top, low) = (*part.iter().max().unwrap(), *part.iter().min().unwrap());
        let d = top - low;
        if d < 38 {
            continue;
        }
        let [r, g, b] = part.map(|v| v as f32);
        let hue = if part[0] == top {
            (g - b) / d as f32 + 6.
        } else if part[1] == top {
            (b - r) / d as f32 + 2.
        } else {
            (r - g) / d as f32 + 4.
        };
        let bin = &mut bins[(hue * SIDES as f32 / 6.) as usize % SIDES];
        let weight = (d * d) as u64;
        (0..3).for_each(|n| bin[n] += part[n] as u64 * weight);
        bin[3] += weight;
    }
    // Un tono y sus dos vecinos: mezclar tonos lejanos daría un marrón que no está en la foto.
    let near = |n: usize, k: usize| [SIDES - 1, 0, 1].iter().map(|d| bins[(n + d) % SIDES][k]).sum::<u64>();
    let best = (0..SIDES).max_by_key(|n| near(*n, 3))?;
    let all = near(best, 3);
    if all == 0 || all < p.len() as u64 * 60 {
        return None;
    }
    let c = [0, 1, 2].map(|k| near(best, k) as f32 / all as f32);
    let (top, low) = (c.iter().fold(0f32, |a, b| a.max(*b)), c.iter().fold(255f32, |a, b| a.min(*b)));
    let depth = ((top - low) / top).clamp(0.55, 0.86);
    let light = top.max(230.);
    let lift = c.map(|v| light * (1. - depth * (1. - (v - low) / (top - low).max(1.))));
    Some(legible(lift.iter().fold(0, |a, v| a << 8 | v.round().clamp(0., 255.) as u32)))
}
#[test]
fn photo_color() {
    let mut p = vec![0x808080; 900];
    assert_eq!(dominant(&p), None);
    p.extend([0xc02818; 80]);
    p.extend([0x2050a0; 20]);
    let c = dominant(&p).unwrap();
    assert!(c >> 16 > 220 && c >> 8 & 255 < 90 && c & 255 < 90, "{c:x}");
    assert_eq!(dominant(&[]), None);
}
/// Sombra suave de un texto, con la letra que `dc` tiene puesta: se lee sobre cualquier fondo.
pub unsafe fn shadow(dc: HDC, text: &str, r: RECT) {
    let (mut g, mut f, mut form, mut brush) = (null_mut(), null_mut(), null_mut(), null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetTextRenderingHint(g, TextRenderingHintAntiAlias);
    if GdipCreateFontFromDC(dc, &mut f) == 0 {
        GdipStringFormatGetGenericTypographic(&mut form);
        GdipSetStringFormatLineAlign(form, StringAlignmentCenter);
        let text = wide(text);
        // Muchas copias casi transparentes, más juntas en el centro, hacen el desenfoque.
        for (far, alpha) in [(4.5f32, 7u32), (3., 10), (1.5, 16)] {
            GdipCreateSolidFill(alpha << 24, &mut brush);
            for n in 0..12 {
                let (y, x) = (n as f32 * std::f32::consts::TAU / 12.).sin_cos();
                let area = RectF {
                    X: r.left as f32 + x * far,
                    Y: r.top as f32 + 1. + y * far,
                    Width: (r.right - r.left) as f32,
                    Height: (r.bottom - r.top) as f32,
                };
                GdipDrawString(g, text.as_ptr(), -1, f, &area, form, brush.cast());
            }
            GdipDeleteBrush(brush.cast());
        }
        GdipDeleteStringFormat(form);
        GdipDeleteFont(f);
    }
    GdipDeleteGraphics(g);
}
#[test]
fn vivid_ignores_grey() {
    assert_eq!(vivid(&[0xff808080, 0xffffffff, 0x00ff0000]), 0);
    assert_eq!(vivid(&[0xffff0000, 0xffffffff, 0xff111111]), mix(0xff0000, 0xffffff, 28));
}
/// Pestaña abierta: esquinas redondas arriba y, abajo, dos curvas que la unen a la barra.
/// `back` es el fondo desenfocado y su zona; `top` se desvanece hacia abajo (ARGB).
pub unsafe fn tab(dc: HDC, r: RECT, back: Option<(&Picture, RECT)>, bar: u32, top: u32) {
    const ROUND: f32 = 22.;
    const FOOT: f32 = 7.;
    let (mut g, mut path, mut t, mut brush) = (null_mut(), null_mut(), null_mut(), null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetInterpolationMode(g, InterpolationModeBilinear);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    let (x, y, end, low) = (r.left as f32, r.top as f32, r.right as f32, r.bottom as f32);
    if GdipCreatePath(FillModeWinding, &mut path) == 0 {
        let foot = FOOT * 2.;
        GdipAddPathArc(path, x - foot, low - foot, foot, foot, 90., -90.);
        GdipAddPathArc(path, x, y, ROUND, ROUND, 180., 90.);
        GdipAddPathArc(path, end - ROUND, y, ROUND, ROUND, 270., 90.);
        GdipAddPathArc(path, end, low - foot, foot, foot, 180., -90.);
        GdipClosePathFigure(path);
        let mut cover = 0xff000000 | bar;
        if let Some((pic, area)) = back {
            let (mut iw, mut ih) = (0, 0);
            GdipGetImageWidth(pic.0, &mut iw);
            GdipGetImageHeight(pic.0, &mut ih);
            if iw > 0 && ih > 0 && GdipCreateTexture(pic.0, WrapModeTileFlipXY, &mut t) == 0 {
                let (w, h) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
                GdipScaleTextureTransform(t, w / iw as f32, h / ih as f32, MatrixOrderPrepend);
                GdipFillPath(g, t.cast(), path);
                GdipDeleteBrush(t.cast());
                // La misma mezcla que lleva la fila de la dirección.
                cover = 196 << 24 | bar;
            }
        }
        if GdipCreateSolidFill(cover, &mut brush) == 0 {
            GdipFillPath(g, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
        }
        let b = gradient(r, top, top & 0xffffff);
        GdipFillPath(g, b.cast(), path);
        GdipDeleteBrush(b.cast());
        GdipDeletePath(path);
    }
    GdipDeleteGraphics(g);
}
fn mostly_dark(argb: &[u32]) -> bool {
    let seen: Vec<_> = argb.iter().filter(|c| *c >> 24 > 100).collect();
    let sum: u32 = seen.iter().map(|c| luma(**c)).sum();
    !seen.is_empty() && sum / (seen.len() as u32) < 60
}
pub fn luma(c: u32) -> u32 {
    ((c >> 16 & 255) * 299 + (c >> 8 & 255) * 587 + (c & 255) * 114) / 1000
}
#[test]
fn dark_icons() {
    assert!(mostly_dark(&[0xff181717, 0, 0]));
    assert!(!mostly_dark(&[0xffff0000, 0xffffffff]));
    assert!(!mostly_dark(&[0, 0x10000000]));
}
/// Tema oscuro, esquinas redondeadas y sin el filo que dibuja Windows 11 alrededor.
/// Windows 10 ignora los dos últimos ajustes.
pub unsafe fn corners(hwnd: HWND) {
    use windows_sys::Win32::Graphics::Dwm::*;
    for (key, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, 1),
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
    ] {
        DwmSetWindowAttribute(hwnd, key as u32, &value as *const u32 as _, 4);
    }
}
/// A pantalla completa la ventana llega a las esquinas del monitor.
pub unsafe fn square(hwnd: HWND, on: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let v = if on { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
    DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &v as *const _ as _, 4);
}
/// Rectángulo redondeado con bordes suavizados.
pub unsafe fn round(dc: HDC, r: RECT, radius: f32, color: u32, edge: Option<u32>) {
    shape(dc, r, radius, 0xff000000 | color, None, edge)
}
/// Solo el filo, con transparencia (ARGB).
pub unsafe fn rim(dc: HDC, r: RECT, radius: f32, color: u32) {
    let (mut g, mut pen, mut path) = (null_mut(), null_mut(), null_mut());
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
    if GdipCreatePen1(color, 1.3, UnitPixel, &mut pen) == 0 {
        if GdipCreatePath(FillModeWinding, &mut path) == 0 {
            let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
            outline(path, r.left as f32 + 0.6, r.top as f32 + 0.6, w - 1.2, h - 1.2, radius - 0.6);
            GdipDrawPath(g, pen, path);
            GdipDeletePath(path);
        }
        GdipDeletePen(pen);
    }
    GdipDeleteGraphics(g);
}
/// Como `round`, con transparencia (ARGB) y un segundo color opcional para un degradado vertical.
pub unsafe fn shape(
    dc: HDC,
    r: RECT,
    radius: f32,
    top: u32,
    bottom: Option<u32>,
    edge: Option<u32>,
) {
    let (x, y) = (r.left as f32, r.top as f32);
    form(dc, (x, y, r.right as f32 - x, r.bottom as f32 - y), radius, top, bottom, edge)
}
/// Como `shape`, con posición y tamaño entre píxeles: así lo que se mueve no va a saltos.
pub unsafe fn form(
    dc: HDC,
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    top: u32,
    bottom: Option<u32>,
    edge: Option<u32>,
) {
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    // Sin borde se alinea al píxel. Con borde, el trazo de 1 px queda dentro del rectángulo.
    let inset = if edge.is_some() {
        1.
    } else {
        GdipSetPixelOffsetMode(g, PixelOffsetModeHalf);
        0.
    };
    let area = rect(x as i32, y as i32, w.ceil() as i32, h.ceil() as i32);
    let (w, h) = (w - inset, h - inset);
    let d = (radius * 2.).min(w).min(h);
    let mut path = null_mut();
    if w > 0. && h > 0. && GdipCreatePath(FillModeWinding, &mut path) == 0 {
        GdipAddPathArc(path, x, y, d, d, 180., 90.);
        GdipAddPathArc(path, x + w - d, y, d, d, 270., 90.);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0., 90.);
        GdipAddPathArc(path, x, y + h - d, d, d, 90., 90.);
        GdipClosePathFigure(path);
        let mut brush = null_mut();
        if let Some(end) = bottom {
            let b = gradient(area, top, end);
            GdipFillPath(g, b.cast(), path);
            GdipDeleteBrush(b.cast());
        } else if GdipCreateSolidFill(top, &mut brush) == 0 {
            GdipFillPath(g, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
        }
        let mut pen = null_mut();
        if let Some(c) = edge {
            if GdipCreatePen1(0xff000000 | c, 1., UnitPixel, &mut pen) == 0 {
                GdipDrawPath(g, pen, path);
                GdipDeletePen(pen);
            }
        }
        GdipDeletePath(path);
    }
    GdipDeleteGraphics(g);
}
unsafe fn gradient(r: RECT, top: u32, bottom: u32) -> *mut GpLineGradient {
    let area = RectF {
        X: r.left as f32,
        // Un píxel de margen evita la línea que GDI+ repite en el borde.
        Y: r.top as f32 - 1.,
        Width: (r.right - r.left).max(1) as f32,
        Height: (r.bottom - r.top).max(1) as f32 + 2.,
    };
    let mut b = null_mut();
    GdipCreateLineBrushFromRect(
        &area,
        top,
        bottom,
        LinearGradientModeVertical,
        WrapModeTileFlipXY,
        &mut b,
    );
    b
}
/// Mezcla dos colores. `n` va de 0 (solo `a`) a 100 (solo `b`).
pub fn mix(a: u32, b: u32, n: u32) -> u32 {
    let c = |s: u32| ((a >> s & 255) * (100 - n) + (b >> s & 255) * n) / 100;
    c(16) << 16 | c(8) << 8 | c(0)
}
#[test]
fn mixes_colors() {
    assert_eq!(mix(0x102030, 0xffffff, 0), 0x102030);
    assert_eq!(mix(0x102030, 0xffffff, 100), 0xffffff);
    assert_eq!(mix(0, 0x640064, 50), 0x320032);
}
/// Interruptor. `on` va de 0 a 1 mientras cambia.
pub unsafe fn switch(dc: HDC, x: i32, y: i32, on: f32, color: u32) {
    let n = (on * 100.) as u32;
    round(dc, rect(x, y, 36, 19), 9.5, mix(0x53535a, color, n), None);
    let knob = mix(0xffffff, if luma(color) > 180 { 0x101010 } else { 0xffffff }, n);
    // Se estira un poco a mitad de camino.
    let wide = 13. + 4. * (on * (1. - on) * 4.);
    let left = x as f32 + 3. + on * 17. - (wide - 13.) * on;
    form(dc, (left, y as f32 + 3., wide, 13.), 6.5, 0xff000000 | knob, None, None);
}
pub unsafe fn assets(root: &std::path::Path) {
    let dir = root.join("design05");
    let _ = fs::create_dir_all(&dir);
    let items: [(&str, &[u8]); 7] = [
        ("discord.png", include_bytes!("../assets/discord.png")),
        ("youtube.ico", include_bytes!("../assets/youtube.ico")),
        ("twitch.png", include_bytes!("../assets/twitch.png")),
        ("steam.ico", include_bytes!("../assets/steam.ico")),
        ("github.png", include_bytes!("../assets/github.png")),
        ("phantom.png", include_bytes!("../assets/phantom.png")),
        ("ice.png", include_bytes!("../assets/ice.png")),
    ];
    for (i, (name, bytes)) in items.iter().enumerate() {
        let path = dir.join(name);
        if !path.exists() {
            let _ = fs::write(&path, bytes);
        }
        if i < 5 {
            let mut p = null_mut();
            GdipLoadImageFromFile(wide(&path.to_string_lossy()).as_ptr(), &mut p);
            SCENE.with_borrow_mut(|s| s.icons.push(Rc::new(Picture(p, None, false, nature(p).1))));
        }
    }
}
pub unsafe fn logo(dc: HDC, r: RECT, small: bool) {
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let mut brush = null_mut();
    GdipCreateSolidFill(0xfffafafa, &mut brush);
    let scale = ((r.right - r.left) as f32 / if small { 118. } else { 402. })
        .min((r.bottom - r.top) as f32 / 100.);
    let x = (r.left + r.right) as f32 / 2. - scale * if small { 59. } else { 201. };
    let y = (r.top + r.bottom) as f32 / 2. - scale * 50.;
    for path in [
        &[
            (24, 0),
            (126, 0),
            (137, 14),
            (112, 52),
            (85, 52),
            (115, 84),
            (76, 84),
            (44, 48),
            (67, 32),
            (94, 32),
            (102, 19),
            (44, 19),
        ][..],
        &[(0, 100), (39, 27), (67, 27), (36, 82)],
        &[(114, 84), (159, 0), (192, 0), (147, 84)],
        &[
            (151, 100),
            (203, 0),
            (295, 0),
            (278, 20),
            (225, 20),
            (219, 33),
            (266, 33),
            (248, 53),
            (208, 53),
            (194, 79),
        ],
        &[
            (276, 23),
            (302, 0),
            (402, 0),
            (377, 23),
            (346, 23),
            (317, 79),
            (273, 100),
            (314, 23),
        ],
    ] {
        if small && path[0].0 >= 114 {
            break;
        }
        let points: Vec<Point> = path
            .iter()
            .map(|(a, b)| Point {
                X: (x + *a as f32 * scale).round() as _,
                Y: (y + *b as f32 * scale).round() as _,
            })
            .collect();
        GdipFillPolygonI(
            g,
            brush.cast(),
            points.as_ptr(),
            points.len() as _,
            FillModeWinding,
        );
    }
    GdipDeleteBrush(brush.cast());
    GdipDeleteGraphics(g);
}
pub unsafe fn curves(dc: HDC, w: i32, h: i32) {
    let pen = CreatePen(PS_SOLID, 1, rgb(0x28282c));
    let old = SelectObject(dc, pen);
    for j in 0..15 {
        let pts: Vec<POINT> = (0..=w / 4)
            .map(|i| {
                let a = (i * 4) as f64 / w as f64;
                let wave = (a * 8. + j as f64 * 0.04).cos() * 26. + (a * 21.).sin() * 14.;
                POINT {
                    x: i * 4,
                    y: h - 32 - j * 5 + wave as i32 - ((a - 0.5).abs() * 140.) as i32,
                }
            })
            .collect();
        Polyline(dc, pts.as_ptr(), pts.len() as _);
    }
    SelectObject(dc, old);
    DeleteObject(pen);
}
/// Gráfica pequeña que llena una pastilla, para leer un número encima.
pub unsafe fn spark(dc: HDC, r: RECT, values: &[(f64, usize)], ram: bool, color: u32) {
    let v: Vec<f64> = values.iter().rev().take(24).rev().map(|p| if ram { p.1 as f64 / 1048576. } else { p.0 }).collect();
    if v.len() < 2 {
        return;
    }
    let line = curve(&v, ram, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let (x, y, w, h) = (r.left as f32, r.top as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let line: Vec<PointF> = line.iter().map(|p| PointF { X: x + p.0, Y: y + p.1 }).collect();
    // Nada se sale de las esquinas redondas.
    let mut clip = null_mut();
    if GdipCreatePath(FillModeWinding, &mut clip) == 0 {
        outline(clip, x, y, w, h, 10.);
        GdipSetClipPath(g, clip, CombineModeReplace);
        GdipDeletePath(clip);
    }
    let mut path = null_mut();
    if GdipCreatePath(FillModeWinding, &mut path) == 0 {
        GdipAddPathLine2(path, line.as_ptr(), line.len() as i32);
        GdipAddPathLine(path, x + w, y + h, x, y + h);
        GdipClosePathFigure(path);
        let b = gradient(r, 0x78000000 | color, 0x14000000 | color);
        GdipFillPath(g, b.cast(), path);
        GdipDeleteBrush(b.cast());
        GdipDeletePath(path);
    }
    let mut pen = null_mut();
    if GdipCreatePen1(0xb4000000 | color, 1.4, UnitPixel, &mut pen) == 0 {
        GdipSetPenLineJoin(pen, LineJoinRound);
        GdipDrawLines(g, pen, line.as_ptr(), line.len() as i32);
        GdipDeletePen(pen);
    }
    GdipDeleteGraphics(g);
}
/// Puntos de la gráfica dentro de `w` por `h`. Lo que apenas cambia se ve casi plano, no como un susto.
fn curve(v: &[f64], ram: bool, w: f32, h: f32) -> Vec<(f32, f32)> {
    let top = v.iter().copied().fold(f64::MIN, f64::max);
    let low = v.iter().copied().fold(f64::MAX, f64::min);
    let (low, span) = if ram { (low, (top - low).max(120.)) } else { (0., top.max(20.)) };
    let step = w / (v.len() - 1) as f32;
    v.iter().enumerate().map(|(i, n)| (i as f32 * step, h - 6. - (h - 12.) * ((n - low) / span) as f32)).collect()
}
#[test]
fn curves_stay_inside() {
    for (v, ram) in [(vec![100., 900., 300.], true), (vec![0., 100.], false), (vec![5., 5.], true)] {
        let p = curve(&v, ram, 87., 34.);
        assert!(p.iter().all(|p| (0. ..=87.01).contains(&p.0) && (5.9..=28.1).contains(&p.1)), "{p:?}");
    }
}
pub unsafe fn graph(dc: HDC, r: RECT, values: &[(f64, usize)], ram: bool, color: u32) {
    let points: Vec<f64> = values
        .iter()
        .map(|p| if ram { p.1 as f64 } else { p.0 })
        .collect();
    let peak = points
        .iter()
        .copied()
        .fold(if ram { 64. } else { 1. }, f64::max);
    let (x, w) = (r.left as f32 + 12., (r.right - r.left - 24) as f32);
    let (floor, tall) = (r.bottom as f32 - 9., (r.bottom - r.top - 14) as f32);
    let spot = |i: usize, v: f64| PointF {
        X: x + w * i as f32 / (points.len().max(2) - 1) as f32,
        Y: floor - tall * (v / peak) as f32,
    };
    let mut line: Vec<PointF> = points.iter().enumerate().map(|(i, v)| spot(i, *v)).collect();
    let Some(last) = points.last() else {
        return;
    };
    if line.len() == 1 {
        line.push(spot(1, *last));
    }
    let mut g = null_mut();
    if GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let mut path = null_mut();
    if GdipCreatePath(FillModeWinding, &mut path) == 0 {
        GdipAddPathLine2(path, line.as_ptr(), line.len() as i32);
        GdipAddPathLine(path, x + w, floor, x, floor);
        GdipClosePathFigure(path);
        let b = gradient(r, 0x70000000 | color, color & 0xffffff);
        GdipFillPath(g, b.cast(), path);
        GdipDeleteBrush(b.cast());
        GdipDeletePath(path);
    }
    let mut pen = null_mut();
    if GdipCreatePen1(0xff000000 | color, 2., UnitPixel, &mut pen) == 0 {
        GdipSetPenLineJoin(pen, LineJoinRound);
        GdipDrawLines(g, pen, line.as_ptr(), line.len() as i32);
        GdipDeletePen(pen);
    }
    GdipDeleteGraphics(g);
}
/// Dirección sin adornos, para leer y comparar.
pub fn plain(url: &str) -> String {
    let s = url.split_once("://").map_or(url, |p| p.1);
    let s = s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/');
    // `form_urlencoded` descifra los %C3%B3. El signo + de una ruta debe seguir igual.
    let safe = s.replace('+', "%2B").replace('&', "%26");
    let text = url::form_urlencoded::parse(safe.as_bytes())
        .next()
        .map_or(String::new(), |(k, v)| {
            if v.is_empty() { k.into_owned() } else { format!("{k}={v}") }
        });
    if text.is_empty() { s.into() } else { text }
}
/// Icono incluido en RIFT para las webs de los accesos, sin tener que cargar la página.
const GITHUB: &str = "github.com";
/// Icono de una pestaña. El que envía GitHub es negro y no se vería en la barra.
pub fn icon(s: &Scene, url: &str, own: &Option<Rc<Picture>>) -> Option<Rc<Picture>> {
    let own = own.clone().filter(|_| sites::host(url) != GITHUB);
    own.or_else(|| known(s, url))
}
pub fn known(s: &Scene, url: &str) -> Option<Rc<Picture>> {
    let host = sites::host(url);
    let n = SITES
        .iter()
        .position(|(_, u)| u.split('/').next() == Some(&host[..]));
    // GitHub no es un acceso inicial: su icono va detrás de los que sí lo son.
    let n = n.or((host == GITHUB).then_some(SITES.len()));
    n.and_then(|n| s.icons.get(n))
        .or_else(|| s.extra.get(&host))
        .cloned()
}
/// La primera fila es siempre lo escrito. Después, pestañas abiertas, favoritos, historial y accesos.
pub fn suggestions(
    input: &str,
    config: &Value,
    tabs: &[Tab],
    active: usize,
    max: usize,
) -> Vec<pop::Hit> {
    use pop::{Hit, Kind};
    let typed = input.trim();
    let term = typed.to_lowercase();
    if term.is_empty() {
        return vec![];
    }
    let direct = seek::text(&address(typed)).is_none();
    let mut hits = vec![Hit {
        kind: if direct { Kind::Web } else { Kind::Search },
        text: typed.into(),
        note: if direct { "Abrir la dirección".into() } else { lang::fill("Buscar en {}", &[seek::name()]) },
        pic: None,
        action: Go(typed.into()),
    }];
    let title = |u: &str| config["titles"][u].as_str().unwrap_or("").to_owned();
    let words: Vec<&str> = term.split_whitespace().collect();
    let mut found: Vec<(u8, Hit)> = vec![];
    let mut seen = std::collections::HashSet::new();
    let sources = tabs
        .iter()
        .enumerate()
        .filter(|(n, t)| *n != active && !t.private && allowed(&t.url))
        .map(|(n, t)| (Kind::Tab, t.url.clone(), t.title.clone(), Some((n, t.icon.clone()))))
        .chain(entries(config, "favorites").into_iter().map(|u| {
            let t = title(&u);
            (Kind::Star, u, t, None)
        }))
        .chain(entries(config, "history").into_iter().map(|u| {
            let t = title(&u);
            (Kind::Clock, u, t, None)
        }))
        .chain(
            sites::list(config)
                .into_iter()
                .map(|(n, u)| (Kind::Web, u, n, None)),
        );
    for (kind, url, title, tab) in sources {
        let old = seek::text(&url).filter(|_| kind != Kind::Tab);
        let address = plain(&url);
        let (text, note) = match (&old, title.is_empty()) {
            (Some(q), _) => (q.clone(), "Búsqueda anterior".to_owned()),
            (_, false) => (title, address.clone()),
            _ => (address.clone(), String::new()),
        };
        let name = text.to_lowercase();
        let place = if old.is_some() { String::new() } else { address.to_lowercase() };
        if !words.iter().all(|w| name.contains(w) || place.contains(w))
            || (old.is_some() && name == term)
            || !seen.insert(if old.is_some() { format!("?{name}") } else { place.clone() })
        {
            continue;
        }
        let rank = if place.starts_with(&term) || name.starts_with(&term) {
            0
        } else if name.split_whitespace().any(|w| w.starts_with(words[0])) {
            1
        } else {
            2
        };
        let (action, icon) = match tab {
            Some((n, icon)) => (Select(n), icon),
            None => (Go(url), None),
        };
        let pic = SCENE.with_borrow(|s| self::icon(s, &place, &icon));
        found.push((
            rank,
            Hit { kind: if old.is_some() { Kind::Search } else { kind }, text, note, pic, action },
        ));
    }
    found.sort_by_key(|f| f.0);
    hits.extend(found.into_iter().map(|f| f.1).take(max.saturating_sub(1)));
    hits
}
#[test]
fn local_search() {
    let c = json!({
        "favorites":["https://twitch.tv"],
        "history":["https://twitch.tv/","https://duckduckgo.com/?q=twitter+rust","https://es.wikipedia.org/wiki/Programaci%C3%B3n"],
        "titles":{"https://es.wikipedia.org/wiki/Programaci%C3%B3n":"Programación - Wikipedia"}
    });
    let ask = |s: &str| suggestions(s, &c, &[], 0, 6);
    let hits = ask("Twi");
    assert_eq!(hits.len(), 3);
    assert!(hits[0].kind == pop::Kind::Search && hits[1].kind == pop::Kind::Star);
    assert_eq!(hits[2].text, "twitter rust");
    assert_eq!(ask("wiki programación")[1].text, "Programación - Wikipedia");
    assert_eq!(ask("ejemplo.org")[0].kind, pop::Kind::Web);
    assert!(ask(" ").is_empty());
    let tabs = [Tab { url: "https://twitch.tv/".into(), ..Default::default() }, Tab::default()];
    let hits = suggestions("twitch", &c, &tabs, 1, 6);
    assert!(matches!(hits[1].action, Select(0)));
    assert_eq!(hits.len(), 2);
}
#[test]
fn readable_addresses() {
    assert_eq!(plain("https://www.a.org/b%C3%B3/"), "a.org/bó");
    assert_eq!(plain("https://a.org/?v=1&t=2+3"), "a.org/?v=1&t=2+3");
}
pub fn now() -> (String, String) {
    let mut t = SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    (
        format!("{:02}:{:02}", t.wHour, t.wMinute),
        lang::date(&t),
    )
}
pub unsafe fn edge(hwnd: HWND, lp: isize, margin: i32) -> Option<isize> {
    if IsZoomed(hwnd) != 0 {
        return None;
    }
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r);
    let x = lp as i16 as i32;
    let y = (lp >> 16) as i16 as i32;
    let side = if x < r.left + margin {
        -1
    } else if x >= r.right - margin {
        1
    } else {
        0
    };
    let end = if y < r.top + margin {
        -1
    } else if y >= r.bottom - margin {
        1
    } else {
        0
    };
    Some(match (side, end) {
        (-1, -1) => HTTOPLEFT,
        (1, -1) => HTTOPRIGHT,
        (-1, 1) => HTBOTTOMLEFT,
        (1, 1) => HTBOTTOMRIGHT,
        (0, -1) => HTTOP,
        (0, 1) => HTBOTTOM,
        (-1, 0) => HTLEFT,
        (1, 0) => HTRIGHT,
        _ => return None,
    } as isize)
}
pub unsafe fn max_area(hwnd: HWND, lp: isize) {
    let mut m = MONITORINFO::default();
    m.cbSize = size_of::<MONITORINFO>() as _;
    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m) != 0 {
        let p = &mut *(lp as *mut MINMAXINFO);
        let r = m.rcWork;
        p.ptMaxPosition = POINT {
            x: r.left - m.rcMonitor.left,
            y: r.top - m.rcMonitor.top,
        };
        p.ptMaxSize = POINT {
            x: r.right - r.left,
            y: r.bottom - r.top,
        };
    }
}
impl App {
    pub fn drawer(&self, s: &mut Scene, w: i32, h: i32, accent: u32) {
        let x = w + 16;
        let width = s.width - w - 32;
        let white = 0xf5f5fa;
        let soft = 0xbcbcc8;
        let tile = TILE[s.theme];
        s.add(
            rect(w, BAR, s.width - w, h - BAR),
            "",
            14,
            white,
            BARS[s.theme].max(1),
            NoneOp,
        );
        s.look(|l| l.glass = true);
        let custom = self.panel == 2;
        let settings = self.panel == 3;
        s.add(
            rect(x - 8, BAR + 12, width - 40, 36),
            if settings {
                "Ajustes"
            } else if self.panel == 4 {
                "Descargas"
            } else if custom {
                "Personalizar"
            } else {
                "Rendimiento"
            },
            -21,
            white,
            0,
            NoneOp,
        );
        s.look(|l| l.left = true);
        s.add(rect(w + width - 18, BAR + 12, 34, 34), "\u{e711}", 20, soft, 0, Panel(0));
        if settings {
            self.settings_rows(s, x, width, h, tile);
        } else if custom {
            self.custom_rows(s, x, width, h, tile);
        } else if self.panel == 4 {
            self.down_rows(s, x, width, h, tile);
        } else {
            self.performance_rows(s, x, width, h, accent, tile);
        }
    }
    fn custom_rows(&self, s: &mut Scene, x: i32, width: i32, h: i32, tile: u32) {
        let white = 0xf5f5fa;
        let now = s.color;
        let step = width / 4;
        // Todo lo que sobresale por arriba o por abajo espera a la rueda del ratón.
        const ALL: i32 = 26 + 2 * 72 + 6 + 40 + 26 + 2 * 66 + 8 + 7 * 37;
        let (top, room) = (BAR + 54, h - BAR - 62);
        let most = ((ALL - room).max(0) as usize).div_ceil(37);
        let first = self.scroll.get().min(most);
        self.scroll.set(first);
        let mut y = top - first as i32 * 37;
        let seen = |r: &RECT| r.top >= top - 2 && r.bottom <= top + room + 4;
        let title = |s: &mut Scene, y: i32, text: &str| {
            let r = rect(x, y, width, 24);
            if seen(&r) {
                s.add(r, text, -14, now, 0, NoneOp);
                s.look(|l| l.left = true);
            }
        };
        title(s, y, "Tema");
        y += 26;
        for (i, name) in THEMES.iter().enumerate() {
            let r = rect(x + i as i32 % 4 * step + 2, y + i as i32 / 4 * 72, step - 4, 68);
            if seen(&r) {
                let pic = unsafe { s.thumb(VIEW[i].map_or(i, |v| v + scene::FIRST), ACCENTS[i]) };
                s.add(r, *name, 12, white, 0, Set("theme", i));
                s.look(|l| l.thumb = Some((pic, i == s_theme(self), ACCENTS[i])));
            }
        }
        y += 2 * 72 + 6;
        // Color de acento: siete tonos y un selector libre.
        let dot = width / 8;
        if seen(&rect(x, y, width, 32)) {
            for (n, c) in PALETTE.iter().enumerate() {
                s.add(rect(x + n as i32 * dot, y, dot, 32), "", 14, *c, 0, Set("accent", *c as usize));
                s.look(|l| l.dot = Some((*c, *c == now)));
            }
            s.add(rect(x + 7 * dot, y, dot, 32), "\u{e710}", 14, white, 0, Accent);
        }
        y += 40;
        title(s, y, "Fondo");
        y += 26;
        let wall = self.num("wall");
        for i in 0..=scene::NAMES.len() {
            let r = rect(x + i as i32 % 4 * step + 2, y + i as i32 / 4 * 66, step - 4, 62);
            if !seen(&r) {
                continue;
            }
            let theme = s.theme;
            let (kind, name, value) = match i {
                0 => (VIEW[theme].map_or(theme, |v| v + scene::FIRST), "Del tema", 0),
                n => (scene::FIRST + n - 1, scene::NAMES[n - 1], scene::FIRST + n - 1),
            };
            let pic = unsafe { s.thumb(kind, now) };
            s.add(r, name, 12, white, 0, Set("wall", value));
            s.look(|l| l.thumb = Some((pic, wall == value, now)));
        }
        y += 2 * 66 + 8;
        let flip = |k: &'static str| Some(settings::Side::Switch(self.on(k) == (k == "meter")));
        let open = || Some(settings::Side::Value("\u{203a}".into()));
        let rows = vec![
            ("Elegir imagen…", "\u{eb9f}", open(), Choose),
            ("Color según el fondo", "\u{ef3c}", Some(settings::Side::Switch(self.on("match"))), Toggle("match")),
            ("Reloj y fecha", "\u{e823}", flip("no_clock"), Toggle("no_clock")),
            ("Estilo del reloj", "\u{e8d2}", Some(settings::Side::Value(self.clock().into())), Set("clock", (self.num("clock") + 1) % CLOCKS.len())),
            ("Sugerencias locales", "\u{e721}", flip("no_suggest"), Toggle("no_suggest")),
            ("Mostrar consumo", "\u{e9d9}", flip("meter"), Toggle("meter")),
            ("Más ajustes", "\u{e713}", open(), Settings),
        ];
        let count = rows.len();
        let row = |n: usize| rect(x, y + n as i32 * 37, width, 37);
        for (n, (name, icon, side, action)) in rows.into_iter().enumerate() {
            if !seen(&row(n)) {
                continue;
            }
            s.rows.insert(s.labels.len(), side);
            s.add(row(n), name, 14, white, tile, action);
            s.look(|l| {
                l.icon = icon;
                let begins = n == 0 || !seen(&row(n - 1));
                l.joined = Some((begins, n + 1 == count || !seen(&row(n + 1))));
            });
        }
        if most > 0 {
            let size = (room * room / ALL).max(40);
            let at = top + (room - size) * first as i32 / most as i32;
            s.add(rect(x + width + 6, at, 4, size), "", 13, 0, 0x62626c, NoneOp);
        }
    }
    fn performance_rows(&self, s: &mut Scene, x: i32, width: i32, h: i32, accent: u32, tile: u32) {
        let white = 0xf5f5fa;
        let mut y = BAR + 58;
        s.rows
            .insert(s.labels.len(), Some(settings::Side::Switch(self.gaming())));
        s.add(rect(x, y, width, 40), "Modo Gaming", 14, white, tile, Game);
        s.look(|l| {
            l.icon = "\u{e7fc}";
            l.joined = Some((true, true));
        });
        y += 48;
        let gh = if h < 620 { 34 } else { 58 };
        for ram in [false, true] {
            s.add(rect(x, y, width, gh + 32), "", 14, accent, tile, Chart(ram));
            s.rows.insert(
                s.labels.len(),
                Some(settings::Side::Value(if ram {
                    format!("{} MiB", self.meter.private >> 20)
                } else {
                    format!("{:.1} %", self.meter.cpu)
                })),
            );
            let name = if ram { "Memoria" } else { "Procesador" };
            s.add(rect(x, y + 2, width, 30), name, -14, white, 0, NoneOp);
            y += gh + 40;
        }
        let sleeping = self.tabs.iter().filter(|t| t.sleep == 2).count();
        let stored = self.tabs.iter().filter(|t| t.unloaded()).count();
        s.rows.insert(
            s.labels.len(),
            Some(settings::Side::Value(lang::fill("{} en reposo · {} hib.", &[&sleeping.to_string(), &stored.to_string()]))),
        );
        s.add(rect(x, y, width, 30), "Pestañas", -14, white, 0, AllTabs);
        y += 34;
        let count = (((h - y - 104) / 37).max(0) as usize).min(self.tabs.len());
        let skip = (self.active + 1).saturating_sub(count);
        for (k, (n, t)) in self.tabs.iter().enumerate().skip(skip).take(count).enumerate() {
            let title = if !t.title.is_empty() {
                t.title.clone()
            } else if t.url.is_empty() {
                "Nueva pestaña".into()
            } else {
                plain(&t.url)
            };
            let status = if t.protected {
                "Protegida"
            } else if t.sleep == 2 {
                "Reposo"
            } else if t.unloaded() {
                "Hibernada"
            } else if t.audio {
                "Sonando"
            } else {
                ""
            };
            s.rows
                .insert(s.labels.len(), Some(settings::Side::Value(status.into())));
            s.add(
                rect(x, y, width, 37),
                title,
                14,
                if n == self.active { accent } else { white },
                tile,
                Select(n),
            );
            let pic = icon(s, &t.url, &t.icon);
            s.look(|l| {
                l.icon = "\u{e774}";
                l.pic = pic;
                l.joined = Some((k == 0, k + 1 == count));
            });
            y += 37;
        }
        let third = (width - 12) / 3;
        for (n, (label, action)) in [
            ("Suspender", Suspend),
            ("Hibernar", Hibernate),
            ("Vault", Vault),
        ]
        .into_iter()
        .enumerate()
        {
            s.add(
                rect(x + n as i32 * (third + 6), h - 96, third, 36),
                label,
                14,
                white,
                tile,
                action,
            );
        }
        s.add(rect(x, h - 52, width, 38), "RIFT Boost", -15, 0x101010, accent, Boost);
    }
}
pub const CLOCKS: [&str; 3] = ["Clásico", "Fino", "Compacto"];
fn s_theme(app: &App) -> usize {
    app.num("theme").min(THEMES.len() - 1)
}
/// Tonos de acento de un clic.
pub const PALETTE: [u32; 7] = [
    0xff4035, 0xff9f43, 0xffd166, 0x3ddc84, 0x68dafa, 0xb18aff, 0xff6fae,
];
/// Aclara los colores muy oscuros: el acento se usa como texto y como fondo de botones.
pub fn legible(color: u32) -> u32 {
    let mut c = [color >> 16 & 255, color >> 8 & 255, color & 255];
    while c[0] * 299 + c[1] * 587 + c[2] * 114 < 110_000 {
        for v in &mut c {
            *v += (255 - *v).div_ceil(8);
        }
    }
    c[0] << 16 | c[1] << 8 | c[2]
}
#[test]
fn accents_stay_readable() {
    assert_eq!(legible(0x68dafa), 0x68dafa);
    for c in [0, 0x0000ff, 0x400000] {
        assert_ne!(legible(c), c);
    }
}
pub unsafe fn pick_color(hwnd: HWND, current: u32) -> Option<u32> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut custom = ACCENTS.map(rgb).to_vec();
    custom.resize(16, 0xffffff);
    let mut dialog = CHOOSECOLORW::default();
    dialog.lStructSize = size_of::<CHOOSECOLORW>() as u32;
    dialog.hwndOwner = hwnd;
    dialog.rgbResult = rgb(current);
    dialog.lpCustColors = custom.as_mut_ptr();
    dialog.Flags = CC_FULLOPEN | CC_RGBINIT;
    (ChooseColorW(&mut dialog) != 0).then(|| rgb(dialog.rgbResult))
}
/// Elige una carpeta con la ventana de Windows.
pub unsafe fn folder(hwnd: HWND) -> Option<String> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    d.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR).ok()?;
    d.Show(Some(windows::Win32::Foundation::HWND(hwnd as _))).ok()?;
    let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = name.to_string().ok();
    CoTaskMemFree(Some(name.0 as _));
    path
}
pub unsafe fn pick(hwnd: HWND) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut name = vec![0u16; 32768];
    let mut dialog = OPENFILENAMEW::default();
    let filter = wide("Imágenes PNG, JPG y BMP\0*.png;*.jpg;*.jpeg;*.bmp\0");
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = hwnd;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = name.as_mut_ptr();
    dialog.nMaxFile = name.len() as u32;
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    if GetOpenFileNameW(&mut dialog) == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &name[..name.iter().position(|v| *v == 0)?],
    )))
}
thread_local! {static EDIT_PROC: Cell<isize>=const{Cell::new(0)};}
pub unsafe fn field(hwnd: HWND) {
    let old = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, edit_proc as *const () as isize);
    EDIT_PROC.with(|p| p.set(old));
}
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    let old: WNDPROC = std::mem::transmute(EDIT_PROC.with(Cell::get));
    let n = CallWindowProcW(old, hwnd, msg, wp, lp);
    if msg == WM_PAINT && GetWindowTextLengthW(hwnd) == 0 {
        let dc = GetDC(hwnd);
        let f = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
        let prev = SelectObject(dc, f);
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        SetTextColor(dc, rgb(0xb8b8c2));
        SetBkMode(dc, TRANSPARENT as _);
        r.left += 3;
        DrawTextW(
            dc,
            wide(&tr("Buscar o escribir una URL")).as_ptr(),
            -1,
            &mut r,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(dc, prev);
        ReleaseDC(hwnd, dc);
    }
    n
}
