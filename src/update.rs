//! Actualización automática desde las versiones publicadas en GitHub.
//! Descarga aparte, comprueba la huella y cambia el archivo al cerrar RIFT.
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use windows_sys::Win32::{Networking::WinHttp::*, Security::Cryptography::*};

const LATEST: &str = "https://api.github.com/repos/ordasin/rift/releases/latest";
const FILES: &str = "https://github.com/ordasin/rift/releases/download/";
/// Segundos entre dos consultas.
const EVERY: u64 = 3 * 3600;

pub enum News {
    /// No hay nada más nuevo.
    None,
    /// Lista para usarse: versión y huella.
    Ready(String, String),
    /// Existe, pero no se puede escribir junto al ejecutable.
    Blocked(String),
}
static NEWS: Mutex<Option<News>> = Mutex::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);

/// Solo la compilación de pruebas acepta otro origen.
fn source() -> (String, String) {
    #[cfg(feature = "probe")]
    if let Ok(s) = std::env::var("RIFT_UPDATE") {
        return (format!("{s}/latest"), format!("{s}/"));
    }
    (LATEST.into(), FILES.into())
}
fn parts(v: &str) -> Option<[u32; 3]> {
    let mut n = v.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let all = [n.next()??, n.next()??, n.next().unwrap_or(Some(0))?];
    n.next().is_none().then_some(all)
}
fn newer(tag: &str) -> bool {
    parts(tag).is_some_and(|t| Some(t) > parts(env!("CARGO_PKG_VERSION")))
}
/// ¿Es `v` anterior a esta versión?
pub fn before(v: &str) -> bool {
    parts(v) < parts(env!("CARGO_PKG_VERSION"))
}
pub fn sha256(data: &[u8]) -> Option<String> {
    let mut out = [0u8; 32];
    let ok = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null_mut(),
            0,
            data.as_ptr() as _,
            data.len() as u32,
            out.as_mut_ptr(),
            32,
        )
    };
    (ok == 0).then(|| out.iter().map(|b| format!("{b:02x}")).collect())
}
/// Petición simple con WinHTTP. No envía ningún dato del usuario ni del equipo.
unsafe fn get(url: &str, max: usize) -> Option<Vec<u8>> {
    let u = Url::parse(url).ok()?;
    let secure = u.scheme() == "https";
    let session = WinHttpOpen(
        wide("RIFT").as_ptr(),
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        null_mut(),
        null_mut(),
        0,
    );
    let host = wide(u.host_str()?);
    let server = WinHttpConnect(session, host.as_ptr(), u.port_or_known_default()?, 0);
    let path = match u.query() {
        Some(q) => format!("{}?{q}", u.path()),
        None => u.path().to_owned(),
    };
    let request = WinHttpOpenRequest(
        server,
        wide("GET").as_ptr(),
        wide(&path).as_ptr(),
        null_mut(),
        null_mut(),
        null_mut(),
        if secure { WINHTTP_FLAG_SECURE } else { 0 },
    );
    let mut body = None;
    if WinHttpSendRequest(request, null_mut(), 0, null_mut(), 0, 0, 0) != 0
        && WinHttpReceiveResponse(request, null_mut()) != 0
    {
        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null_mut(),
            &mut status as *mut u32 as _,
            &mut size,
            null_mut(),
        );
        if status == 200 {
            let mut all = vec![];
            let mut buf = vec![0u8; 65536];
            loop {
                let mut n = 0;
                if WinHttpReadData(request, buf.as_mut_ptr() as _, buf.len() as u32, &mut n) == 0
                    || all.len() + n as usize > max
                {
                    break;
                }
                if n == 0 {
                    body = Some(all);
                    break;
                }
                all.extend_from_slice(&buf[..n as usize]);
            }
        }
    }
    for h in [request, server, session] {
        if !h.is_null() {
            WinHttpCloseHandle(h);
        }
    }
    body
}
/// Versión, dirección y huella del ejecutable publicado, si es posterior a este.
fn offer(v: &Value, files: &str) -> Option<(String, String, String)> {
    let tag = v["tag_name"].as_str().filter(|t| newer(t))?;
    let a = v["assets"].as_array()?.iter().find(|a| {
        a["name"]
            .as_str()
            .is_some_and(|n| n.starts_with("RIFT-") && n.ends_with(".exe"))
    })?;
    let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(files))?;
    let sha = a["digest"].as_str()?.strip_prefix("sha256:")?;
    (sha.len() == 64).then(|| (tag.trim_start_matches('v').into(), url.into(), sha.to_lowercase()))
}
fn verified(data: &[u8], sha: &str) -> bool {
    data.starts_with(b"MZ") && sha256(data).as_deref() == Some(sha)
}
/// `None` si no hay red o algo no cuadra: se intentará más tarde.
fn check(exe: &std::path::Path) -> Option<News> {
    let (latest, files) = source();
    let v: Value = serde_json::from_slice(&unsafe { get(&latest, 1 << 20) }?).ok()?;
    if !newer(v["tag_name"].as_str()?) {
        return Some(News::None);
    }
    let (version, url, sha) = offer(&v, &files)?;
    let data = unsafe { get(&url, 64 << 20) }?;
    if !verified(&data, &sha) {
        return None;
    }
    let file = exe.with_extension("new");
    if fs::write(&file, &data).is_err() {
        let _ = fs::remove_file(file);
        return Some(News::Blocked(version));
    }
    Some(News::Ready(version, sha))
}
fn now() -> u64 {
    std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .map_or(0, |d| d.as_secs())
}
/// Restos de la actualización anterior: si RIFT ha arrancado, la versión vieja ya no hace falta.
/// Dice si esta es la primera vez que se abre después de actualizarse.
pub fn clean() -> bool {
    std::env::current_exe().is_ok_and(|exe| sweep(&exe))
}
fn sweep(exe: &std::path::Path) -> bool {
    let _ = fs::remove_file(exe.with_extension("new"));
    fs::remove_file(exe.with_extension("old")).is_ok()
}
/// Pone la versión nueva en el sitio de esta. Windows deja renombrar un programa en marcha.
fn swap(exe: &std::path::Path, sha: &str) -> bool {
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    // El archivo ha pasado un rato en el disco: se comprueba otra vez.
    if !fs::read(&new).is_ok_and(|d| verified(&d, sha)) {
        let _ = fs::remove_file(new);
        return false;
    }
    let _ = fs::remove_file(&old);
    if fs::rename(exe, &old).is_err() {
        return false;
    }
    if fs::rename(&new, exe).is_err() {
        let _ = fs::rename(&old, exe);
        return false;
    }
    true
}
pub fn finish(ready: &Option<(String, String)>) {
    if let (Some((_, sha)), Ok(exe)) = (ready, std::env::current_exe()) {
        swap(&exe, sha);
    }
}
impl App {
    /// El aviso espera a que haya alguien delante: ni minimizado, ni jugando, ni a pantalla completa.
    pub unsafe fn tell_news(&mut self) {
        let hwnd = self.win.0;
        if self.news.is_some()
            && self.in_front()
            && self.full.is_none()
            && !self.gaming()
            && IsWindowVisible(hwnd) != 0
            && IsIconic(hwnd) == 0
        {
            if let Some(s) = self.news.take() {
                pop::toast(hwnd, &s);
            }
        }
    }
    /// Cada tres horas y nunca durante una partida.
    pub unsafe fn update(&mut self) {
        if let Some(news) = NEWS.lock().ok().and_then(|mut n| n.take()) {
            match news {
                News::None => {
                    self.config["checked"] = json!(now());
                    self.save();
                }
                News::Ready(version, sha) => {
                    self.news = Some(lang::fill(
                        "RIFT {} está listo. Se usará la próxima vez que lo abras.",
                        &[&version],
                    ));
                    self.ready = Some((version, sha));
                }
                News::Blocked(version) => {
                    self.config["checked"] = json!(now());
                    self.save();
                    self.news = Some(lang::fill(
                        "Hay una versión nueva ({}), pero RIFT no puede escribir en su carpeta.",
                        &[&version],
                    ));
                }
            }
            return;
        }
        let last = self.config["checked"].as_u64().unwrap_or(0);
        if self.smoke
            || bench()
            || self.lock.is_none()
            || self.ready.is_some()
            || self.on("no_update")
            || self.gaming()
            || !due(last, now())
            || self.asked.is_some_and(|t| t.elapsed().as_secs() < 3600)
            || BUSY.swap(true, Ordering::SeqCst)
        {
            return;
        }
        self.asked = Some(Instant::now());
        std::thread::spawn(|| {
            let news = std::env::current_exe().ok().and_then(|e| check(&e));
            if let Ok(mut n) = NEWS.lock() {
                *n = news;
            }
            BUSY.store(false, Ordering::SeqCst);
        });
    }
}
/// Si el reloj del equipo se ha atrasado, no hay que esperar a que alcance la última consulta.
fn due(last: u64, now: u64) -> bool {
    now < last || now - last >= EVERY
}
#[test]
fn checks_every_three_hours() {
    let t = 1_800_000_000;
    assert!(due(0, t) && due(t, t + 3 * 3600) && due(t + 60, t));
    assert!(!due(t, t) && !due(t, t + 3 * 3600 - 1));
}
#[test]
fn versions() {
    assert!(newer("v99.0.0") && newer("99.1"));
    for old in ["v0.6.0", env!("CARGO_PKG_VERSION"), "", "v99", "nueva", "v99.0.0.1", "v99.0.0-beta"] {
        assert!(!newer(old), "{old}");
    }
    assert!(before("0.6.0") && before("rota"));
    assert!(!before(env!("CARGO_PKG_VERSION")) && !before("99.0.0"));
}
#[test]
fn only_own_files() {
    let sha = "a".repeat(64);
    let v = |url: &str, digest: &str| json!({"tag_name":"v99.0.0","assets":[
        {"name":"notas.txt"},
        {"name":"RIFT-99.exe","browser_download_url":url,"digest":digest}]});
    let good = format!("sha256:{sha}");
    assert!(offer(&v(&format!("{FILES}v99/RIFT-99.exe"), &good), FILES).is_some());
    assert!(offer(&v("https://example.org/RIFT-99.exe", &good), FILES).is_none());
    assert!(offer(&v(&format!("{FILES}v99/RIFT-99.exe"), ""), FILES).is_none());
}
#[test]
fn swaps_only_if_verified() {
    let dir = std::env::temp_dir().join(format!("rift-swap-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("RIFT-0.7.exe");
    fs::write(&exe, "vieja").unwrap();
    let new = b"MZ nueva";
    let sha = sha256(new).unwrap();
    fs::write(exe.with_extension("new"), b"MZ otra").unwrap();
    assert!(!swap(&exe, &sha));
    assert_eq!(fs::read(&exe).unwrap(), b"vieja");
    fs::write(exe.with_extension("new"), new).unwrap();
    assert!(swap(&exe, &sha));
    assert_eq!(fs::read(&exe).unwrap(), new);
    assert_eq!(fs::read(exe.with_extension("old")).unwrap(), b"vieja");
    // El aviso de «actualizado» sale una sola vez.
    assert!(sweep(&exe) && !sweep(&exe));
    fs::remove_dir_all(dir).unwrap();
}
/// Usa la red: `cargo test -- --ignored`.
#[test]
#[ignore]
fn real_download() {
    let v: Value = serde_json::from_slice(&unsafe { get(LATEST, 1 << 20) }.unwrap()).unwrap();
    let a = &v["assets"][0];
    let url = a["browser_download_url"].as_str().unwrap();
    assert!(url.starts_with(FILES));
    let data = unsafe { get(url, 64 << 20) }.unwrap();
    assert!(verified(&data, a["digest"].as_str().unwrap().strip_prefix("sha256:").unwrap()));
}
#[test]
fn file_version() {
    let [a, b, c] = parts(env!("CARGO_PKG_VERSION")).unwrap();
    let rc = include_str!("../rift.rc");
    assert_eq!(rc.matches(&format!("{a},{b},{c},0")).count(), 2);
    assert_eq!(rc.matches(&format!("\"{a}.{b}.{c}\"")).count(), 2);
}
