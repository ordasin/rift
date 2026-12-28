//! RIFT como navegador de Windows: registro y enlaces que llegan de otros programas.
use super::*;
use windows_sys::Win32::System::{DataExchange::COPYDATASTRUCT, Registry::*};

/// La compilación de pruebas usa otro nombre para no tocar el registro de verdad.
pub const NAME: &str = if cfg!(feature = "probe") { "RIFT-prueba" } else { "RIFT" };
const LINK: usize = 0x52494654;

pub unsafe fn write(key: &str, name: &str, text: &str) -> bool {
    let data = wide(text);
    RegSetKeyValueW(
        HKEY_CURRENT_USER,
        wide(key).as_ptr(),
        wide(name).as_ptr(),
        REG_SZ,
        data.as_ptr() as _,
        data.len() as u32 * 2,
    ) == 0
}
pub unsafe fn write_number(key: &str, name: &str, n: u32) -> bool {
    RegSetKeyValueW(
        HKEY_CURRENT_USER,
        wide(key).as_ptr(),
        wide(name).as_ptr(),
        REG_DWORD,
        &n as *const u32 as _,
        4,
    ) == 0
}
/// Quita la clave y lo que cuelga de ella.
pub unsafe fn delete(key: &str) {
    RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr());
}
pub unsafe fn read(key: &str, name: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut size = 2048;
    (RegGetValueW(
        HKEY_CURRENT_USER,
        wide(key).as_ptr(),
        wide(name).as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        b.as_mut_ptr() as _,
        &mut size,
    ) == 0)
        .then(|| String::from_utf16_lossy(&b[..(size as usize / 2).saturating_sub(1)]))
}
fn command() -> Option<(String, String)> {
    // Con RIFT instalado, los enlaces son siempre para esa copia.
    let exe = install::home().or_else(|| std::env::current_exe().ok())?;
    let exe = exe.to_string_lossy().into_owned();
    Some((format!("\"{exe}\" \"%1\""), format!("{exe},0")))
}
/// Presenta RIFT a Windows. Elegirlo como predeterminado solo puede hacerlo el usuario.
unsafe fn register() -> bool {
    let Some((open, icon)) = command() else {
        return false;
    };
    let class = format!("Software\\Classes\\{NAME}URL");
    let client = format!("Software\\Clients\\StartMenuInternet\\{NAME}");
    let info = format!("{client}\\Capabilities");
    let id = format!("{NAME}URL");
    [
        (class.clone(), "", NAME),
        (class.clone(), "URL Protocol", ""),
        (format!("{class}\\DefaultIcon"), "", &icon),
        (format!("{class}\\shell\\open\\command"), "", &open),
        (client.clone(), "", NAME),
        (format!("{client}\\DefaultIcon"), "", &icon),
        (format!("{client}\\shell\\open\\command"), "", &open.replace(" \"%1\"", "")),
        (info.clone(), "ApplicationName", NAME),
        (info.clone(), "ApplicationDescription", "RIFT"),
        (info.clone(), "ApplicationIcon", &icon),
        (format!("{info}\\URLAssociations"), "http", &id),
        (format!("{info}\\URLAssociations"), "https", &id),
        ("Software\\RegisteredApplications".into(), NAME, &info),
    ]
    .iter()
    .all(|(k, n, v)| write(k, n, v))
}
pub unsafe fn is_default() -> bool {
    let key = "Software\\Microsoft\\Windows\\Shell\\Associations\\UrlAssociations\\https\\UserChoice";
    read(key, "ProgId").is_some_and(|p| p == format!("{NAME}URL"))
}
/// Si RIFT ya estaba presentado y su archivo ha cambiado de sitio, los enlaces lo siguen.
pub unsafe fn refresh() {
    let key = format!("Software\\Classes\\{NAME}URL\\shell\\open\\command");
    if let (Some(old), Some((now, _))) = (read(&key, ""), command()) {
        if old != now {
            register();
        }
    }
}
/// Retira la presentación si es la de `exe`; la de otra copia de RIFT no se toca.
pub unsafe fn unregister(exe: &std::path::Path) {
    let open = read(&format!("Software\\Classes\\{NAME}URL\\shell\\open\\command"), "");
    let own = format!("\"{}\"", exe.to_string_lossy()).to_lowercase();
    if !open.is_some_and(|o| o.to_lowercase().starts_with(&own)) {
        return;
    }
    delete(&format!("Software\\Classes\\{NAME}URL"));
    delete(&format!("Software\\Clients\\StartMenuInternet\\{NAME}"));
    RegDeleteKeyValueW(
        HKEY_CURRENT_USER,
        wide("Software\\RegisteredApplications").as_ptr(),
        wide(NAME).as_ptr(),
    );
}
pub unsafe fn make_default() -> bool {
    if !register() {
        return false;
    }
    if !cfg!(feature = "probe") {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(&format!("ms-settings:defaultapps?registeredAppUser={NAME}")).as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOW,
        );
    }
    true
}
/// Enlace recibido al arrancar.
pub fn argument() -> Option<String> {
    std::env::args().nth(1).filter(|a| allowed(a))
}
/// Distingue la ventana de este perfil de la de otro.
fn mark(root: &std::path::Path) -> usize {
    root.to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(5381usize, |h, b| h.wrapping_mul(33) ^ b as usize)
        | 1
}
pub unsafe fn sign(hwnd: HWND, root: &std::path::Path) {
    SetPropW(hwnd, wide("RiftProfile").as_ptr(), mark(root) as _);
}
/// Entrega el enlace a la ventana que ya está abierta. Vacío solo la enseña.
pub unsafe fn hand_over(root: &std::path::Path, url: &str) -> bool {
    let (class, prop) = (wide("RiftNative05"), wide("RiftProfile"));
    let mut hwnd = null_mut();
    loop {
        hwnd = FindWindowExW(null_mut(), hwnd, class.as_ptr(), null_mut());
        if hwnd.is_null() {
            return false;
        }
        if GetPropW(hwnd, prop.as_ptr()) as usize == mark(root) {
            break;
        }
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    AllowSetForegroundWindow(pid);
    let data = COPYDATASTRUCT {
        dwData: LINK,
        cbData: url.len() as u32,
        lpData: url.as_ptr() as _,
    };
    let mut done = 0;
    let sent = SendMessageTimeoutW(
        hwnd,
        WM_COPYDATA,
        0,
        &data as *const _ as isize,
        SMTO_ABORTIFHUNG,
        5000,
        &mut done,
    );
    sent != 0 && done == 1
}
/// Cualquier programa puede enviar esto: solo se aceptan direcciones web.
pub unsafe fn receive(lp: isize) -> bool {
    let d = &*(lp as *const COPYDATASTRUCT);
    if d.dwData == LINK && d.cbData == 0 {
        queue(Raise);
        return true;
    }
    if d.dwData != LINK || d.cbData > 16384 || d.lpData.is_null() {
        return false;
    }
    let bytes = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
    match std::str::from_utf8(bytes) {
        Ok(url) if allowed(url) => {
            queue(External(url.into()));
            true
        }
        _ => false,
    }
}
