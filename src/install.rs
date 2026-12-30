//! RIFT se instala y se desinstala solo, para el usuario actual y sin permisos de administrador.
use super::*;
use std::path::Path;
use system::NAME;
use windows::core::{Interface, PCWSTR};
use windows::Win32::{
    System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ},
    UI::Shell::{IShellLinkW, ShellLink},
};
use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};

const ENGINE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

fn key() -> String {
    format!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{NAME}")
}
fn target() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    Some(base.join("Programs").join(NAME).join("RIFT.exe"))
}
/// El ejecutable instalado, si existe.
pub fn home() -> Option<PathBuf> {
    target().filter(|t| t.is_file())
}
fn same(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}
/// ¿Es este el RIFT instalado?
pub fn here() -> bool {
    matches!((home(), std::env::current_exe()), (Some(h), Ok(e)) if same(&h, &e))
}

pub unsafe fn folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    let mut p = null_mut();
    let ok = SHGetKnownFolderPath(id, 0, null_mut(), &mut p) == 0;
    let text = ok.then(|| windows::core::PCWSTR(p).to_string().ok()).flatten();
    CoTaskMemFree(p as _);
    text.map(PathBuf::from)
}
unsafe fn links() -> Vec<PathBuf> {
    [FOLDERID_Programs, FOLDERID_Desktop]
        .iter()
        .filter_map(|id| folder(id))
        .map(|d| d.join(format!("{NAME}.lnk")))
        .collect()
}
unsafe fn link_target(link: &Path) -> Option<PathBuf> {
    let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    let name = wide(&link.to_string_lossy());
    s.cast::<IPersistFile>().ok()?.Load(PCWSTR(name.as_ptr()), STGM_READ).ok()?;
    let mut b = [0u16; 1024];
    s.GetPath(&mut b, null_mut(), 0).ok()?;
    let n = b.iter().position(|c| *c == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&b[..n])))
}
unsafe fn make_link(link: &Path, exe: &Path) -> windows::core::Result<()> {
    let (exe_w, dir) = (wide(&exe.to_string_lossy()), wide(&exe.parent().unwrap_or(exe).to_string_lossy()));
    let name = wide(&link.to_string_lossy());
    let s: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    s.SetPath(PCWSTR(exe_w.as_ptr()))?;
    s.SetWorkingDirectory(PCWSTR(dir.as_ptr()))?;
    s.SetIconLocation(PCWSTR(exe_w.as_ptr()), 0)?;
    s.cast::<IPersistFile>()?.Save(PCWSTR(name.as_ptr()), true)
}
/// Un acceso con el mismo nombre que abre otro programa no es nuestro.
fn is_rift(exe: &Path) -> bool {
    exe.file_name()
        .is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("rift"))
}

unsafe fn list(exe: &Path) -> bool {
    let (exe, dir) = (exe.to_string_lossy(), exe.parent().unwrap_or(exe).to_string_lossy());
    let remove = format!("\"{exe}\" --uninstall");
    let text = [
        ("DisplayName", NAME),
        ("DisplayIcon", &exe),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", "ordasin"),
        ("InstallLocation", &dir),
        ("UninstallString", &remove),
        ("QuietUninstallString", &format!("{remove} --quiet")),
        ("URLInfoAbout", "https://github.com/ordasin/rift"),
    ]
    .iter()
    .all(|(n, v)| system::write(&key(), n, v));
    let kb = fs::metadata(&*exe).map_or(0, |m| (m.len() >> 10) as u32);
    text && [("NoModify", 1), ("NoRepair", 1), ("EstimatedSize", kb)]
        .iter()
        .all(|(n, v)| system::write_number(&key(), n, *v))
}
/// Tras actualizarse solo, Windows debe enseñar la versión nueva.
pub unsafe fn refresh() {
    let Some(exe) = home().filter(|_| here()) else { return };
    if system::read(&key(), "DisplayVersion").is_some_and(|v| v != env!("CARGO_PKG_VERSION")) {
        list(&exe);
    }
}
/// La copia instalada es igual o posterior a esta.
unsafe fn current() -> bool {
    home().is_some()
        && system::read(&key(), "DisplayVersion").is_some_and(|v| !update::before(&v))
}
unsafe fn put(desktop: bool) -> Option<()> {
    let exe = target()?;
    let me = std::env::current_exe().ok()?;
    fs::create_dir_all(exe.parent()?).ok()?;
    if !same(&me, &exe) {
        // Se escribe aparte y se cambia de una vez: un corte no deja medio programa.
        let new = exe.with_extension("new");
        let done = fs::read(&me)
            .and_then(|d| fs::write(&new, d))
            .and_then(|_| fs::rename(&new, &exe));
        if done.is_err() {
            let _ = fs::remove_file(new);
            return None;
        }
    }
    if !list(&exe) {
        return None;
    }
    // El primero es el del menú Inicio.
    for link in links().into_iter().take(if desktop { 2 } else { 1 }) {
        if !link.exists() || link_target(&link).is_some_and(|t| is_rift(&t)) {
            let _ = make_link(&link, &exe);
        }
    }
    // Si RIFT ya abría los enlaces de Windows, ahora los abre la copia instalada.
    system::refresh();
    Some(())
}

/// Quita el programa. Los datos solo se borran si `data` trae su carpeta.
unsafe fn take_out(data: Option<&Path>) -> bool {
    let Some(exe) = target() else { return false };
    if exe.exists() && !drop_file(&exe) {
        return false;
    }
    for link in links() {
        // El programa ya no está: se compara la ruta, no el archivo.
        let ours = link_target(&link)
            .is_some_and(|t| t.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()));
        if ours {
            let _ = fs::remove_file(link);
        }
    }
    for rest in ["new", "old"] {
        let _ = fs::remove_file(exe.with_extension(rest));
    }
    // Solo si queda vacía: lo que haya puesto otra persona se respeta.
    if let Some(dir) = exe.parent() {
        let _ = fs::remove_dir(dir);
    }
    system::unregister(&exe);
    system::delete(&key());
    let Some(data) = data else { return true };
    // El motor web tarda un momento en soltar sus archivos.
    for _ in 0..20 {
        if fs::remove_dir_all(data).is_ok() || !data.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    if let Some(dir) = data.parent() {
        let _ = fs::remove_dir(dir);
    }
    !data.exists()
}
/// Un programa en marcha no se puede borrar, pero sí mover: se aparta y se borra al terminar.
fn drop_file(exe: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    if fs::remove_file(exe).is_ok() {
        return true;
    }
    // Solo se puede mover dentro del mismo disco: si el temporal está en otro, al lado de la carpeta.
    let name = format!("rift-{}.old", std::process::id());
    let near = exe.parent().and_then(Path::parent).map(|d| d.join(&name));
    let places = [Some(std::env::temp_dir().join(&name)), near];
    let Some(away) = places.into_iter().flatten().find(|p| fs::rename(exe, p).is_ok()) else {
        return false;
    };
    const NO_WINDOW: u32 = 0x0800_0000;
    // La ruta viaja en una variable: así ningún carácter suyo se interpreta como orden.
    let _ = std::process::Command::new("cmd")
        .raw_arg("/d /c ping -n 4 127.0.0.1 >nul & del /f /q \"%RIFT_OLD%\"")
        .env("RIFT_OLD", &away)
        .current_dir(std::env::temp_dir())
        .creation_flags(NO_WINDOW)
        .spawn();
    true
}
/// `RIFT.exe --uninstall`, lo que llama Windows desde Aplicaciones.
pub unsafe fn uninstall(root: &Path, lock: Option<fs::File>) {
    let quiet = std::env::args().any(|a| a == "--quiet");
    let config = fs::read(root.join("state.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .unwrap_or_default();
    lang::set(config["lang"].as_u64().unwrap_or(0) as usize);
    if lock.is_none() {
        if !quiet {
            SCENE.with_borrow_mut(|s| s.color = 0xff4035);
            ask::tell(null_mut(), "RIFT está abierto. Ciérralo y vuelve a desinstalarlo.");
        }
        return;
    }
    drop(lock);
    if quiet {
        take_out(None);
        return;
    }
    let _ = DATA.set(root.to_owned());
    setup::show(null_mut(), setup::Kind::Remove, |data| {
        take_out(DATA.get().filter(|_| data).map(PathBuf::as_path))
    });
}
static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// Avisa si falta el motor de Microsoft y ofrece su página oficial.
pub unsafe fn engine_missing(hwnd: HWND) -> bool {
    if wry::webview_version().is_ok() {
        return false;
    }
    let text = "Falta Microsoft Edge WebView2, el motor que RIFT usa para mostrar las páginas. Instálalo y vuelve a abrir RIFT.";
    if ask::confirm(hwnd, text, "Ir a la descarga") {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(ENGINE).as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOW,
        );
    }
    true
}
/// Solo se pregunta una vez, la primera que se abre. Dice si hay que seguir abriendo RIFT.
pub unsafe fn offer(root: &Path, config: &mut Value, lock: &mut Option<fs::File>) -> bool {
    if lock.is_none() || config["setup"].as_bool() == Some(true) || home().is_some() {
        return true;
    }
    let (end, lang) = setup::show(null_mut(), setup::Kind::First, |desktop| put(desktop).is_some());
    // Se guarda ya: la copia instalada tiene que abrirse en el idioma elegido.
    // Cerrar sin elegir nada no cuenta como respuesta.
    if end != setup::End::Closed || home().is_some() {
        config["setup"] = json!(true);
        // Al abrirse por primera vez, RIFT pregunta el buscador y lo básico.
        config["hello"] = json!(true);
    }
    if let Some(n) = lang {
        config["lang"] = json!(n);
    }
    let new = root.join("state.tmp");
    let _ = fs::write(&new, config.to_string()).and_then(|_| fs::rename(&new, root.join("state.json")));
    match end {
        setup::End::Skip => true,
        setup::End::Closed => false,
        setup::End::Done => {
            // La copia instalada necesita el perfil libre.
            drop(lock.take());
            let open = home().map(|h| std::process::Command::new(h).args(std::env::args_os().skip(1)).spawn());
            !matches!(open, Some(Ok(_)))
        }
    }
}
impl App {
    pub unsafe fn install(&mut self) {
        if here() || current() {
            self.notify("RIFT ya está instalado en este equipo.");
            return;
        }
        let (_, lang) = setup::show(self.win.0, setup::Kind::Later, |desktop| put(desktop).is_some());
        if let Some(n) = lang {
            // La ventana ya ha cambiado el idioma: aquí se guarda y se redibuja.
            self.config["lang"] = json!(n);
            for f in [self.edit, self.search] {
                InvalidateRect(f, null_mut(), 1);
            }
            self.save();
        }
    }
}
#[test]
fn knows_its_own_links() {
    assert!(is_rift(Path::new("C:\\a\\RIFT-0.8.exe")) && is_rift(Path::new("rift.exe")));
    assert!(!is_rift(Path::new("C:\\rift\\otro.exe")) && !is_rift(Path::new("")));
}
#[test]
fn removes_only_its_files() {
    let dir = std::env::temp_dir().join(format!("rift-out-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("RIFT.exe");
    fs::write(&exe, "x").unwrap();
    fs::write(dir.join("nota.txt"), "x").unwrap();
    assert!(drop_file(&exe) && !exe.exists());
    assert!(fs::remove_dir(&dir).is_err() && dir.join("nota.txt").exists());
    fs::remove_dir_all(dir).unwrap();
}
