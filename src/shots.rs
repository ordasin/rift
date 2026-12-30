//! Capturas de una página: a un archivo o al portapapeles.
use super::*;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{w, Interface, HSTRING};
use windows::Win32::System::Com::{IStream, STREAM_SEEK_SET};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

/// Una captura ha terminado.
pub const TAKEN: u32 = WM_APP + 82;
/// El motor no dibuja más alto que esto de una vez, en píxeles de pantalla.
const TALLEST: f64 = 16384.;
/// Obliga a colocar otra vez la página y deja su estilo como estaba.
const REPLACE: &str = "(()=>{const e=document.documentElement,s=e.style,v=s.getPropertyValue('overflow'),p=s.getPropertyPriority('overflow'),had=e.hasAttribute('style');s.setProperty('overflow','hidden','important');e.offsetWidth;s.removeProperty('overflow');if(v)s.setProperty('overflow',v,p);if(!had)e.removeAttribute('style')})()";

/// Nombre de cada forma de capturar, si es entera y si va al portapapeles.
pub const WAYS: [(&str, bool, bool); 3] = [
    ("Guardar lo que se ve", false, false),
    ("Guardar la página entera", true, false),
    ("Copiar lo que se ve", false, true),
];
pub struct Order {
    pub whole: bool,
    pub copy: bool,
    /// Web de la que sale. Vacía si la pestaña es privada.
    pub site: String,
    pub private: bool,
}
#[derive(Default)]
pub struct Taken {
    pub path: Option<PathBuf>,
    pub size: i64,
    pub copied: bool,
    pub private: bool,
    /// La página era más larga de lo que cabe.
    pub cut: bool,
}
/// Todo lo que contiene un flujo en memoria.
pub unsafe fn drain(data: &IStream) -> windows::core::Result<Vec<u8>> {
    let mut bytes = vec![];
    let mut part = vec![0u8; 1 << 16];
    data.Seek(0, STREAM_SEEK_SET, None)?;
    loop {
        let mut n = 0;
        data.Read(part.as_mut_ptr().cast(), part.len() as u32, Some(&mut n)).ok()?;
        if n == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&part[..n as usize]);
    }
}
pub unsafe fn take(v: &WebView, hwnd: HWND, order: Order) {
    let hwnd = hwnd as isize;
    let web = v.webview();
    if !order.whole {
        let Some(data) = windows::Win32::UI::Shell::SHCreateMemStream(None) else {
            return finish(hwnd, Taken::default());
        };
        let copy = data.clone();
        let done = CapturePreviewCompletedHandler::create(Box::new(move |r| {
            let bytes = r.and_then(|_| drain(&copy)).unwrap_or_default();
            work(hwnd, order, false, move || bytes);
            Ok(())
        }));
        if web.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &data, &done).is_err() {
            finish(hwnd, Taken::default());
        }
        return;
    }
    // Página entera: primero su tamaño y después la imagen, sin mover lo que se está viendo.
    let (mut zoom, mut dpi) = (1., 1.);
    let _ = v.controller().ZoomFactor(&mut zoom);
    if let Ok(c) = v.controller().cast::<ICoreWebView2Controller3>() {
        let _ = c.RasterizationScale(&mut dpi);
    }
    let page = web.clone();
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |r, text| {
        let Some((clip, cut)) = r.ok().and_then(|_| area(&text, zoom, dpi)) else {
            finish(hwnd, Taken::default());
            return Ok(());
        };
        let back = page.clone();
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |r, text| {
            // El motor deja la página sin barra de desplazamiento hasta que se vuelve a colocar.
            let _ = back.ExecuteScript(&HSTRING::from(REPLACE), None);
            let text = if r.is_ok() { text } else { String::new() };
            work(hwnd, order, cut, move || {
                let v: Value = serde_json::from_str(&text).unwrap_or_default();
                v["data"].as_str().and_then(plain).unwrap_or_default()
            });
            Ok(())
        }));
        let ask = json!({"format":"png","captureBeyondViewport":true,"clip":clip}).to_string();
        if page.CallDevToolsProtocolMethod(w!("Page.captureScreenshot"), &HSTRING::from(ask), &done).is_err() {
            finish(hwnd, Taken::default());
        }
        Ok(())
    }));
    if web.CallDevToolsProtocolMethod(w!("Page.getLayoutMetrics"), w!("{}"), &done).is_err() {
        finish(hwnd, Taken::default());
    }
}
/// Zona que ocupa la página entera y si ha habido que recortarla.
/// La página da su tamaño sin ampliar, pero la foto se pide con la ampliación incluida.
fn area(metrics: &str, zoom: f64, dpi: f64) -> Option<(Value, bool)> {
    let v: Value = serde_json::from_str(metrics).ok()?;
    let size = &v["cssContentSize"];
    let (w, h) = (size["width"].as_f64()? * zoom, size["height"].as_f64()? * zoom);
    if w < 1. || h < 1. {
        return None;
    }
    let most = (TALLEST / dpi.max(0.1)).floor();
    Some((json!({"x":0,"y":0,"width":w.min(most),"height":h.min(most),"scale":1}), h > most))
}
#[test]
fn areas() {
    let page = r#"{"cssContentSize":{"x":0,"y":0,"width":1200,"height":20000}}"#;
    let (clip, cut) = area(page, 1., 1.).unwrap();
    assert_eq!((clip["width"].as_f64(), clip["height"].as_f64(), cut), (Some(1200.), Some(16384.), true));
    let (clip, cut) = area(page, 0.5, 1.).unwrap();
    assert_eq!((clip["width"].as_f64(), clip["height"].as_f64(), cut), (Some(600.), Some(10000.), false));
    assert!(area(page, 0.5, 2.).unwrap().1);
    assert!(area("{}", 1., 1.).is_none());
}
/// Base64 a bytes.
fn plain(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut all, mut bits) = (0u32, 0);
    for c in text.bytes().take_while(|c| *c != b'=') {
        let n = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        all = all << 6 | n as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((all >> bits) as u8);
        }
    }
    Some(out)
}
#[test]
fn reads_base64() {
    assert_eq!(plain("UklGVA==").unwrap(), b"RIFT");
    assert_eq!(plain("+/8=").unwrap(), [0xfb, 0xff]);
    assert!(plain("a b").is_none());
}
unsafe fn finish(hwnd: isize, taken: Taken) {
    let done = Box::into_raw(Box::new(taken));
    if PostMessageW(hwnd as HWND, TAKEN, 0, done as isize) == 0 {
        drop(Box::from_raw(done));
    }
}
/// Guardar o copiar una imagen grande tarda: se hace fuera del hilo de la ventana.
fn work(hwnd: isize, order: Order, cut: bool, bytes: impl FnOnce() -> Vec<u8> + Send + 'static) {
    let job = std::thread::spawn(move || {
        let png = bytes();
        let mut taken = Taken { private: order.private, cut, ..Default::default() };
        if size(&png).is_some() {
            if order.copy {
                taken.copied = unsafe { put(hwnd as HWND, &png) };
            } else {
                taken.path = unsafe { save(&order.site, &png) };
                taken.size = png.len() as i64;
            }
        }
        unsafe { finish(hwnd, taken) }
    });
    ui::JOBS.with_borrow_mut(|j| {
        j.retain(|j| !j.is_finished());
        j.push(job);
    });
}
/// Ancho y alto que declara un PNG.
fn size(png: &[u8]) -> Option<(i32, i32)> {
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let n = |at: usize| Some(i32::from_be_bytes(png.get(at..at + 4)?.try_into().ok()?));
    Some((n(16)?, n(20)?)).filter(|s| s.0 > 0 && s.1 > 0)
}
unsafe fn folder() -> Option<PathBuf> {
    // Las pruebas no escriben en las imágenes de nadie.
    #[cfg(feature = "probe")]
    return Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("capturas"));
    #[cfg(not(feature = "probe"))]
    Some(install::folder(&windows_sys::Win32::UI::Shell::FOLDERID_Pictures)?.join("RIFT"))
}
/// Nunca pisa otra captura.
unsafe fn save(site: &str, png: &[u8]) -> Option<PathBuf> {
    use std::io::Write;
    let dir = folder()?;
    fs::create_dir_all(&dir).ok()?;
    let mut t = std::mem::zeroed();
    windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
    let site: String = site.chars().filter(|c| c.is_alphanumeric() || ".-".contains(*c)).take(60).collect();
    let site = if site.is_empty() { "RIFT".into() } else { site };
    let name = format!("{site} {}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    for n in 1..100 {
        let path = dir.join(if n == 1 { format!("{name}.png") } else { format!("{name} ({n}).png") });
        match fs::File::create_new(&path) {
            Ok(mut f) => {
                if f.write_all(png).is_ok() {
                    return Some(path);
                }
                drop(f);
                let _ = fs::remove_file(path);
                return None;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return None,
        }
    }
    None
}
/// Imagen sin comprimir, la que entienden todos los programas: de abajo arriba y sin transparencia.
fn dib(p: &[u32], w: i32, h: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(40 + p.len() * 4);
    out.extend(40u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.resize(40, 0);
    for line in p.chunks_exact(w as usize).rev() {
        out.extend(line.iter().flat_map(|c| (c | 0xff000000).to_le_bytes()));
    }
    out
}
#[test]
fn dib_is_upside_down() {
    let d = dib(&[1, 2, 3, 4], 2, 2);
    assert_eq!((d.len(), d[40], d[44], d[48]), (56, 3, 4, 1));
}
unsafe fn put(hwnd: HWND, png: &[u8]) -> bool {
    let Some((w, h)) = size(png) else { return false };
    let Some((h, p)) = design::Picture::shrink(png, w, h) else { return false };
    let forms = [(8, dib(&p, w, h)), (RegisterClipboardFormatW(wide("PNG").as_ptr()), png.to_vec())];
    // Otro programa puede tenerlo abierto un instante.
    if !(0..20).any(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        OpenClipboard(hwnd) != 0
    }) {
        return false;
    }
    EmptyClipboard();
    let mut good = false;
    for (form, data) in forms {
        let m = GlobalAlloc(GMEM_MOVEABLE, data.len());
        let to = if m.is_null() { null_mut() } else { GlobalLock(m) };
        if to.is_null() {
            continue;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), to.cast(), data.len());
        GlobalUnlock(m);
        if SetClipboardData(form, m as _).is_null() {
            GlobalFree(m);
        } else {
            good = true;
        }
    }
    CloseClipboard();
    good
}
/// En una estación de Windows aparte, que tiene su propio portapapeles: el de verdad no se toca.
#[test]
#[ignore]
fn copies_an_image() {
    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowStationW(name: *const u16, flags: u32, access: u32, a: *const u8) -> *mut u8;
        fn SetProcessWindowStation(s: *mut u8) -> i32;
        fn CreateDesktopW(n: *const u16, d: *const u16, m: *const u8, f: u32, access: u32, a: *const u8) -> *mut u8;
        fn SetThreadDesktop(d: *mut u8) -> i32;
    }
    unsafe {
        let station = CreateWindowStationW(null_mut(), 0, 0x37f, null_mut());
        assert!(!station.is_null() && SetProcessWindowStation(station) != 0);
        let desk = CreateDesktopW(wide("prueba").as_ptr(), null_mut(), null_mut(), 0, 0x1ff, null_mut());
        assert!(!desk.is_null() && SetThreadDesktop(desk) != 0);
        let hwnd = CreateWindowExW(0, wide("STATIC").as_ptr(), null_mut(), 0, 0, 0, 9, 9, null_mut(), null_mut(), null_mut(), null_mut());
        assert!(!hwnd.is_null());
        use windows_sys::Win32::Graphics::GdiPlus::*;
        let (mut token, mut init) = (0, GdiplusStartupInput::default());
        init.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &init, null_mut());
        let png = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/src/mountain.png")).unwrap();
        let (w, h) = size(&png).unwrap();
        assert!(put(hwnd, &png));
        assert!(OpenClipboard(hwnd) != 0);
        let m = GetClipboardData(8);
        assert_eq!(GlobalSize(m as _), 40 + (w * h * 4) as usize);
        assert_ne!(IsClipboardFormatAvailable(RegisterClipboardFormatW(wide("PNG").as_ptr())), 0);
        CloseClipboard();
    }
}
