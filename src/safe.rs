//! Navegación más segura: HTTPS siempre que la web lo tenga y enlaces sin códigos de seguimiento.
use super::*;
use engine::Filter;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{w, HSTRING, PWSTR};

/// Con VPN, las webs no pueden ver por WebRTC las otras direcciones del equipo.
pub const HIDE: &str = " --force-webrtc-ip-handling-policy=default_public_interface_only";
/// Lo que consultan las webs que respetan el Control Global de Privacidad.
const SIGNAL: &str = "Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{get:()=>true,enumerable:true,configurable:true})";
/// Tiempo que se da a la versión segura antes de volver a la otra.
const PATIENCE: u32 = 4000;
struct Try {
    id: usize,
    host: String,
    old: String,
    to: String,
    since: Instant,
}
thread_local! {
    static TRIES: RefCell<Vec<Try>> = const { RefCell::new(vec![]) };
    /// Webs sin HTTPS, hasta cerrar RIFT.
    static PLAIN: RefCell<std::collections::HashSet<String>> = RefCell::default();
}
/// Dirección segura equivalente. Los equipos de casa y los puertos propios no suelen tenerla.
fn secure(url: &str) -> Option<(String, String)> {
    let mut u = Url::parse(url).ok().filter(|u| u.scheme() == "http" && u.port().is_none())?;
    let Some(url::Host::Domain(host)) = u.host() else {
        return None;
    };
    let host = host.to_owned();
    let home = [".local", ".lan", ".home", ".internal", ".test", ".localhost", ".home.arpa"];
    if !host.contains('.') || home.iter().any(|h| host.ends_with(h)) {
        return None;
    }
    u.set_scheme("https").ok()?;
    Some((host, u.into()))
}
/// Quita los códigos que identifican a la persona o a la campaña. Lo demás queda tal cual estaba.
fn clean(url: &str) -> Option<String> {
    const NAMES: &str = "gclid gclsrc dclid gbraid wbraid fbclid msclkid yclid twclid ttclid igshid mc_eid mc_cid _hsenc _hsmi vero_id oly_anon_id oly_enc_id";
    let (page, mark) = url.find('#').map_or((url, ""), |n| url.split_at(n));
    let (path, query) = page.split_once('?')?;
    let kept: Vec<&str> = query
        .split('&')
        .filter(|p| {
            let name = p.split('=').next().unwrap_or("").to_ascii_lowercase();
            !name.starts_with("utm_") && !NAMES.split(' ').any(|n| n == name)
        })
        .collect();
    if kept.len() == query.split('&').count() {
        return None;
    }
    let join = if kept.is_empty() { "" } else { "?" };
    Some(format!("{path}{join}{}{mark}", kept.join("&")))
}
#[test]
fn upgrades_only_public_sites() {
    let to = |s| secure(s).map(|v| v.1);
    assert_eq!(to("http://example.org/a?b=1#c").as_deref(), Some("https://example.org/a?b=1#c"));
    for s in ["https://example.org/", "http://localhost/", "http://192.168.1.1/", "http://[::1]/", "http://nas.local/", "http://router/", "http://example.org:8080/"] {
        assert_eq!(to(s), None, "{s}");
    }
}
#[test]
fn drops_only_trackers() {
    assert_eq!(clean("https://a.es/x?id=3&utm_source=n&fbclid=Q#p").as_deref(), Some("https://a.es/x?id=3#p"));
    assert_eq!(clean("https://a.es/?gclid=1").as_deref(), Some("https://a.es/"));
    assert_eq!(clean("https://a.es/?q=utm_source&b=%20"), None);
    assert_eq!(clean("https://a.es/#?utm_source=1"), None);
}
/// El motor se bloquea si se le manda navegar mientras avisa de otra navegación: se hace después.
fn go(id: usize, url: &str) {
    queue(Action::Reroute(id, url.into()));
}
/// Vuelve a la dirección original y ya no insiste con esa web.
fn give_up(t: Try) {
    PLAIN.with_borrow_mut(|p| p.insert(t.host));
    go(t.id, &t.old);
}
fn take(test: impl Fn(&Try) -> bool) -> Option<Try> {
    TRIES.with_borrow_mut(|v| v.iter().position(test).map(|n| v.remove(n)))
}
unsafe extern "system" fn late(_: HWND, _: u32, timer: usize, _: u32) {
    KillTimer(null_mut(), timer);
    while let Some(t) = take(|t| t.since.elapsed().as_millis() as u32 + 200 >= PATIENCE) {
        give_up(t);
    }
}
/// La dirección que conviene abrir en lugar de `url`. Si es la segura, vigila que llegue a cargar.
pub fn plan(id: usize, url: &str, filter: &Filter, moved: bool) -> String {
    let tidy = |s: &str| clean(s).filter(|_| filter.clean.get() && !moved).unwrap_or_else(|| s.into());
    let better = secure(url).filter(|(host, _)| filter.https.get() && !PLAIN.with_borrow(|p| p.contains(host)));
    let Some((host, to)) = better else {
        return tidy(url);
    };
    let to = tidy(&to);
    TRIES.with_borrow_mut(|v| {
        v.retain(|t| t.id != id);
        v.push(Try { id, host, old: tidy(url), to: to.clone(), since: Instant::now() });
    });
    unsafe { SetTimer(null_mut(), 0, PATIENCE, Some(late)) };
    to
}
/// RIFT se cierra: no queda nada que esperar.
pub fn clear() {
    TRIES.take();
}
pub unsafe fn attach(web: &ICoreWebView2, id: usize, filter: Rc<Filter>) -> windows::core::Result<()> {
    let mut token = 0;
    if filter.signal.get() {
        web.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(SIGNAL), None)?;
        web.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT)?;
    }
    web.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(move |_, a| {
            let Some(a) = a else { return Ok(()) };
            let mut uri = PWSTR::null();
            a.Uri(&mut uri)?;
            let url = take_pwstr(uri);
            let mut moved = windows::core::BOOL(0);
            a.IsRedirected(&mut moved)?;
            // Repetir el envío de un formulario perdería lo escrito.
            let mut form = windows::core::BOOL(0);
            a.RequestHeaders()?.Contains(w!("Content-Type"), &mut form)?;
            // La versión segura que ha pedido RIFT sigue pendiente. Cualquier otra página la sustituye.
            let old = take(|t| t.id == id && t.to != url && (!moved.as_bool() || url.starts_with("http:")));
            if form.as_bool() {
                return Ok(());
            }
            // La propia web devuelve a la versión sin cifrar: se respeta para no dar vueltas.
            if let (Some(t), true) = (old, moved.as_bool()) {
                PLAIN.with_borrow_mut(|p| p.insert(t.host));
            }
            let to = plan(id, &url, &filter, moved.as_bool());
            if to != url {
                a.SetCancel(true)?;
                go(id, &to);
            }
            Ok(())
        })),
        &mut token,
    )?;
    web.add_ContentLoading(
        &ContentLoadingEventHandler::create(Box::new(move |_, a| {
            let mut bad = windows::core::BOOL(0);
            if let Some(a) = a {
                a.IsErrorPage(&mut bad)?;
            }
            if let Some(t) = take(|t| t.id == id).filter(|_| bad.as_bool()) {
                give_up(t);
            }
            Ok(())
        })),
        &mut token,
    )
}
