use super::*;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{w, Interface, PWSTR};
use wry::WebViewExtWindows;
#[derive(Default)]
pub struct Filter {
    pub list: std::cell::OnceCell<std::collections::HashSet<String>>,
    pub test_url: std::cell::RefCell<Option<String>>,
    pub on: Cell<bool>,
    /// Preferir HTTPS, limpiar enlaces y pedir que no se siga a la persona.
    pub https: Cell<bool>,
    pub clean: Cell<bool>,
    pub signal: Cell<bool>,
    pub count: Cell<usize>,
}
impl Filter {
    pub fn blocked(&self, url: &str) -> bool {
        self.on.get() && self.list.get().is_some_and(|l| block::matches(l, url))
    }
}
/// Orden propia de RIFT dentro del menú de una página. Las de Edge son positivas.
pub const TRANSLATE: i32 = -7;
/// Capturas: lo que se ve, la página entera y copiar lo que se ve.
pub const CAPTURE: [i32; 3] = [-8, -9, -10];
#[derive(Default)]
pub struct Entry {
    pub label: String,
    pub key: String,
    pub on: bool,
    pub checked: bool,
    pub line: bool,
    pub command: i32,
    pub children: Vec<Entry>,
}
pub struct PageMenu {
    pub items: Vec<Entry>,
    pub tab: usize,
    args: ICoreWebView2ContextMenuRequestedEventArgs,
    wait: ICoreWebView2Deferral,
}
impl PageMenu {
    pub unsafe fn choose(&self, command: i32) {
        let _ = self.args.SetSelectedCommandId(command);
    }
}
impl Drop for PageMenu {
    /// La página espera hasta aquí, también si el menú se cierra sin elegir nada.
    fn drop(&mut self) {
        unsafe {
            let _ = self.wait.Complete();
        }
    }
}
unsafe fn read_menu(
    list: &ICoreWebView2ContextMenuItemCollection,
) -> windows::core::Result<Vec<Entry>> {
    let mut count = 0;
    list.Count(&mut count)?;
    let mut all = vec![];
    for n in 0..count {
        let item = list.GetValueAtIndex(n)?;
        let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND;
        item.Kind(&mut kind)?;
        if kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR {
            all.push(Entry { line: true, ..Default::default() });
            continue;
        }
        let (mut label, mut key) = (PWSTR::null(), PWSTR::null());
        item.Label(&mut label)?;
        item.ShortcutKeyDescription(&mut key)?;
        let (mut on, mut checked) = (windows::core::BOOL(0), windows::core::BOOL(0));
        item.IsEnabled(&mut on)?;
        item.IsChecked(&mut checked)?;
        let mut command = 0;
        item.CommandId(&mut command)?;
        let sub = kind == COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU;
        all.push(Entry {
            // «&» marca la letra de acceso; «&&» es un signo de verdad.
            label: take_pwstr(label)
                .replace("&&", "\u{1}")
                .replace('&', "")
                .replace('\u{1}', "&"),
            key: take_pwstr(key),
            on: on.as_bool(),
            checked: checked.as_bool(),
            command,
            children: if sub { read_menu(&item.Children()?)? } else { vec![] },
            ..Default::default()
        });
    }
    Ok(all)
}
/// Motor web que arranca en segundo plano, con una vista vacía que lo mantiene en marcha.
#[derive(Default)]
pub struct Warm {
    pub env: Option<ICoreWebView2Environment>,
    spare: Option<ICoreWebView2Controller>,
}
impl Drop for Warm {
    fn drop(&mut self) {
        if let Some(c) = self.spare.take() {
            unsafe {
                let _ = c.Close();
            }
        }
    }
}
/// No espera a nada: la ventana sigue libre mientras el motor se prepara.
/// Las opciones son las mismas que usa `wry`, porque WebView2 no admite dos juegos distintos.
pub unsafe fn warm(hwnd: HWND, data: &std::path::Path, args: &str) -> windows::core::Result<Rc<RefCell<Warm>>> {
    use windows_sys::Win32::Globalization::*;
    let mut lang = [0u16; 85];
    let id = GetUserDefaultUILanguage() as u32;
    let n = LCIDToLocaleName(id, lang.as_mut_ptr(), 85, LOCALE_ALLOW_NEUTRAL_NAMES);
    let options = CoreWebView2EnvironmentOptions::default();
    options.set_additional_browser_arguments(args.into());
    options.set_are_browser_extensions_enabled(false);
    options.set_language(String::from_utf16_lossy(&lang[..(n - 1).max(0) as usize]));
    options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT);
    let state = Rc::new(RefCell::new(Warm::default()));
    let weak = Rc::downgrade(&state);
    let parent = windows::Win32::Foundation::HWND(hwnd);
    CreateCoreWebView2EnvironmentWithOptions(
        None,
        &windows::core::HSTRING::from(data.as_os_str()),
        &ICoreWebView2EnvironmentOptions::from(options),
        &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |_, env| {
            let (Some(env), Some(state)) = (env, weak.upgrade()) else { return Ok(()) };
            state.borrow_mut().env = Some(env.clone());
            env.CreateCoreWebView2Controller(
                parent,
                &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |_, view| {
                    let Some(view) = view else { return Ok(()) };
                    let _ = view.SetIsVisible(false);
                    match weak.upgrade() {
                        Some(state) => state.borrow_mut().spare = Some(view),
                        // Ya hay una página de verdad, o nadie la abrió.
                        None => view.Close()?,
                    }
                    Ok(())
                })),
            )
        })),
    )?;
    Ok(state)
}
/// Ventana pedida por una página, a la espera de que RIFT le dé una pestaña.
pub struct Popup {
    pub env: ICoreWebView2Environment,
    args: ICoreWebView2NewWindowRequestedEventArgs,
    wait: ICoreWebView2Deferral,
}
impl Popup {
    pub unsafe fn accept(&self, v: &WebView) -> windows::core::Result<()> {
        self.args.SetNewWindow(&v.webview())
    }
}
impl Drop for Popup {
    fn drop(&mut self) {
        // Con o sin pestaña, la página que la pidió no puede quedarse esperando.
        unsafe {
            let _ = self.wait.Complete();
        }
    }
}
/// La pestaña se ha cerrado, pero su descarga sigue: sin página ni sonido.
pub fn retire(v: &WebView) {
    let _ = v.set_visible(false);
    unsafe {
        if let Ok(w8) = v.webview().cast::<ICoreWebView2_8>() {
            let _ = w8.SetIsMuted(true);
        }
    }
    let _ = v.load_url("about:blank");
}
/// Una página quiere bajar varios archivos seguidos. Sin respuesta, el motor para todas sus descargas.
pub struct Permit {
    pub site: String,
    args: ICoreWebView2PermissionRequestedEventArgs,
    wait: ICoreWebView2Deferral,
}
impl Permit {
    pub unsafe fn answer(&self, yes: bool) {
        let _ = decide(&self.args, yes);
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        unsafe {
            let _ = self.wait.Complete();
        }
    }
}
unsafe fn decide(a: &ICoreWebView2PermissionRequestedEventArgs, yes: bool) -> windows::core::Result<()> {
    if !yes {
        // Un «no» vale para esta vez: guardado, el sitio no volvería a descargar nunca.
        if let Ok(a3) = a.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
            a3.SetSavesInProfile(false)?;
        }
    }
    a.SetState(if yes { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY })
}
/// El motor pregunta antes de guardar cada contraseña y las cifra con la cuenta de Windows.
pub unsafe fn passwords(v: &WebView, on: bool) {
    if let Ok(s) = v.webview().Settings().and_then(|s| s.cast::<ICoreWebView2Settings4>()) {
        let _ = s.SetIsPasswordAutosaveEnabled(on);
    }
}
/// Borra del perfil las contraseñas o, si no, las cookies, la caché y los datos de las webs. Avisa al terminar.
pub unsafe fn forget(v: &WebView, passwords: bool) -> windows::core::Result<()> {
    let profile = v.webview().cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?;
    let (what, good, bad) = if passwords {
        (COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE, "Contraseñas borradas.", "No se pudieron borrar las contraseñas.")
    } else {
        let all = COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0;
        (COREWEBVIEW2_BROWSING_DATA_KINDS(all), "Cookies y caché borradas.", "No se pudieron borrar las cookies.")
    };
    profile.ClearBrowsingData(
        what,
        &ClearBrowsingDataCompletedHandler::create(Box::new(move |r| {
            queue(Action::Notice(if r.is_ok() { good } else { bad }.into()));
            Ok(())
        })),
    )
}
/// Preferencias que el motor aplica a todas las páginas de un perfil.
pub unsafe fn taste(v: &WebView, scheme: usize, strict: bool, folder: Option<&str>) -> windows::core::Result<()> {
    let p = v.webview().cast::<ICoreWebView2_13>()?.Profile()?;
    p.SetPreferredColorScheme(match scheme {
        1 => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
        2 => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
        _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
    })?;
    if let Some(f) = folder {
        let f = wide(f);
        // Puede estar en un disco que hoy no está conectado.
        let _ = p.SetDefaultDownloadFolderPath(windows::core::PCWSTR(f.as_ptr()));
    }
    let p = p.cast::<ICoreWebView2Profile3>()?;
    p.SetPreferredTrackingPreventionLevel(if strict {
        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT
    } else {
        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED
    })?;
    #[cfg(feature = "probe")]
    {
        let mut now = Default::default();
        p.PreferredTrackingPreventionLevel(&mut now)?;
        eprintln!("rastreo {}", now.0);
    }
    Ok(())
}
pub unsafe fn mute(v: &WebView, on: bool) {
    if let Ok(w8) = v.webview().cast::<ICoreWebView2_8>() {
        let _ = w8.SetIsMuted(on);
        #[cfg(feature = "probe")]
        {
            let mut now = Default::default();
            let _ = w8.IsMuted(&mut now);
            eprintln!("silencio {}", now.as_bool());
        }
    }
}
/// Pide una imagen de la página. Se reduce en otro hilo y llega a la ventana como `SHOT`.
pub unsafe fn snapshot(v: &WebView, hwnd: HWND, id: usize) {
    let Some(data) = windows::Win32::UI::Shell::SHCreateMemStream(None) else {
        return;
    };
    let (copy, hwnd) = (data.clone(), hwnd as isize);
    let done = CapturePreviewCompletedHandler::create(Box::new(move |r| {
        r?;
        let bytes = shots::drain(&copy)?;
        let job = std::thread::spawn(move || {
            let w = pop::CARD_W - 16;
            let Some((h, p)) = design::Picture::shrink(&bytes, w, w * 9 / 16) else {
                return;
            };
            let shot: *mut ui::Shot = Box::into_raw(Box::new((id, w, h, p)));
            if PostMessageW(hwnd as HWND, ui::SHOT, 0, shot as isize) == 0 {
                drop(Box::from_raw(shot));
            }
        });
        ui::JOBS.with_borrow_mut(|j| {
            j.retain(|j| !j.is_finished());
            j.push(job);
        });
        Ok(())
    }));
    let _ = v.webview().CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &data, &done);
}
/// Tamaño de la página, en tanto por ciento.
pub unsafe fn zoom(v: &WebView) -> usize {
    let mut z = 1.;
    let _ = v.controller().ZoomFactor(&mut z);
    (z * 100.).round() as usize
}
pub unsafe fn attach(v: &WebView, id: usize, filter: Rc<Filter>) -> windows::core::Result<()> {
    let web = v.webview();
    let env = v.environment();
    let mut token = 0;
    v.controller().add_AcceleratorKeyPressed(
        &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                let mut key = 0;
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                a.VirtualKey(&mut key)?;
                a.KeyEventKind(&mut kind)?;
                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                    if let Some(action) = shortcut(key) {
                        a.SetHandled(true)?;
                        queue(action)
                    }
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    v.controller().add_ZoomFactorChanged(
        &ZoomFactorChangedEventHandler::create(Box::new(move |c, _| {
            if let Some(c) = c {
                let mut z = 1.;
                c.ZoomFactor(&mut z)?;
                queue(Zoomed(id, (z * 100.).round() as usize));
            }
            Ok(())
        })),
        &mut token,
    )?;
    if let Ok(w8) = web.cast::<ICoreWebView2_8>() {
        let _ = w8.add_IsDocumentPlayingAudioChanged(
            &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(source) = sender {
                    let mut value = windows::core::BOOL(0);
                    source
                        .cast::<ICoreWebView2_8>()?
                        .IsDocumentPlayingAudio(&mut value)?;
                    queue(Audio(id, value.as_bool()));
                }
                Ok(())
            })),
            &mut token,
        );
    }
    if let Ok(w15) = web.cast::<ICoreWebView2_15>() {
        let _ = w15.add_FaviconChanged(
            &FaviconChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(source) = sender {
                    source.cast::<ICoreWebView2_15>()?.GetFavicon(
                        COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                        &GetFaviconCompletedHandler::create(Box::new(move |res, data| {
                            if res.is_ok() {
                                if let Some(stream) = data {
                                    queue(Favicon(id, design::Picture::stream(stream)));
                                }
                            }
                            Ok(())
                        })),
                    )?;
                }
                Ok(())
            })),
            &mut token,
        );
    }
    if let Ok(w4) = web.cast::<ICoreWebView2_4>() {
        w4.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                args.map_or(Ok(()), |a| down::begin(id, &a))
            })),
            &mut token,
        )?;
    }
    // Botón derecho sobre la página: las mismas opciones, dibujadas por RIFT.
    if let Ok(w11) = web.cast::<ICoreWebView2_11>() {
        w11.add_ContextMenuRequested(
            &ContextMenuRequestedEventHandler::create(Box::new(move |sender, args| {
                let (Some(page), Some(a)) = (sender, args) else {
                    return Ok(());
                };
                // La ventana flotante conserva el menú de Edge.
                if mini::holds(id) {
                    return Ok(());
                }
                let mut items = read_menu(&a.MenuItems()?)?;
                let mut uri = PWSTR::null();
                page.Source(&mut uri)?;
                if translated(&take_pwstr(uri)).is_some() {
                    let line = Entry { line: true, ..Default::default() };
                    let label = tr("Traducir esta página (Google)");
                    let on = true;
                    items.insert(0, line);
                    items.insert(0, Entry { label, on, command: TRANSLATE, ..Default::default() });
                }
                items.push(Entry { line: true, ..Default::default() });
                let shot = |n: usize| Entry { label: tr(shots::WAYS[n].0), on: true, command: CAPTURE[n], ..Default::default() };
                let children = (0..CAPTURE.len()).map(shot).collect();
                items.push(Entry { label: tr("Capturar la página"), on: true, children, ..Default::default() });
                a.SetHandled(true)?;
                let wait = a.GetDeferral()?;
                queue(WebMenu(Rc::new(PageMenu { items, tab: id, args: a, wait })));
                Ok(())
            })),
            &mut token,
        )?;
    }
    // Enlaces a otra ventana: pestaña nueva. Sin un clic del usuario o hacia anuncios, nada.
    let rules = filter.clone();
    let home = env.clone();
    web.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(a) = args else {
                return Ok(());
            };
            let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
            a.PermissionKind(&mut kind)?;
            if kind != COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS {
                return Ok(());
            }
            let mut asked = windows::core::BOOL(0);
            a.IsUserInitiated(&mut asked)?;
            if asked.as_bool() {
                return decide(&a, true);
            }
            let mut uri = PWSTR::null();
            a.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            let site = Url::parse(&uri).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or(uri);
            let wait = a.GetDeferral()?;
            queue(Action::Permit(Rc::new(Permit { site, args: a, wait })));
            Ok(())
        })),
        &mut token,
    )?;
    web.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |sender, args| {
            let Some(a) = args else {
                return Ok(());
            };
            a.SetHandled(true)?;
            let mut uri = PWSTR::null();
            a.Uri(&mut uri)?;
            let uri = take_pwstr(uri);
            let mut asked = windows::core::BOOL(0);
            a.IsUserInitiated(&mut asked)?;
            if rules.blocked(&uri) || rules.on.get() && !asked.as_bool() {
                rules.count.set(rules.count.get() + 1);
            } else if allowed(&uri) || uri.is_empty() || uri == "about:blank" {
                // Sigue unida a su página: de eso dependen muchos inicios de sesión y pagos.
                let uri = if uri.is_empty() { "about:blank".into() } else { uri };
                let wait = a.GetDeferral()?;
                queue(Action::Popup(id, uri, Rc::new(Popup { env: home.clone(), args: a, wait })));
            } else if uri.starts_with("blob:") && asked.as_bool() {
                // Solo existe dentro de la página que lo creó.
                if let Some(page) = sender {
                    page.Navigate(&windows::core::HSTRING::from(uri))?;
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    if filter.on.get() {
        web.AddScriptToExecuteOnDocumentCreated(&windows::core::HSTRING::from(block::TIDY), None)?;
    }
    web.add_WindowCloseRequested(
        &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
            down::lose(id);
            queue(Action::Shut(id));
            Ok(())
        })),
        &mut token,
    )?;
    web.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED;
            if let Some(a) = args {
                a.ProcessFailedKind(&mut kind)?;
            }
            // Los fallos de una sola página ya los explica Edge dentro de ella.
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                queue(Action::Crashed);
            }
            Ok(())
        })),
        &mut token,
    )?;
    web.add_ContainsFullScreenElementChanged(
        &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |source, _| {
            if let Some(source) = source {
                let mut b = windows::core::BOOL(0);
                source.ContainsFullScreenElement(&mut b)?;
                queue(VideoFull(id, b.as_bool()));
            }
            Ok(())
        })),
        &mut token,
    )?;
    web.add_ContentLoading(
        &ContentLoadingEventHandler::create(Box::new(move |_, _| {
            queue(Loading(id, 70));
            Ok(())
        })),
        &mut token,
    )?;
    if let Ok(w2) = web.cast::<ICoreWebView2_2>() {
        w2.add_DOMContentLoaded(
            &DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
                queue(Loading(id, 85));
                Ok(())
            })),
            &mut token,
        )?;
    }
    web.add_SourceChanged(
        &SourceChangedEventHandler::create(Box::new(move |_, _| {
            queue(Action::Changed(id));
            Ok(())
        })),
        &mut token,
    )?;
    for d in filter.list.get().into_iter().flatten() {
        let rule = windows::core::HSTRING::from(format!("*{d}/*"));
        web.AddWebResourceRequestedFilter(&rule, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
    }
    if let Some(test) = filter.test_url.borrow().as_ref() {
        web.AddWebResourceRequestedFilter(
            &windows::core::HSTRING::from(test.as_str()),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
    }
    safe::attach(&web, id, filter.clone())?;
    web.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            if let (Some(a), true) = (&args, filter.signal.get()) {
                a.Request()?.Headers()?.SetHeader(w!("Sec-GPC"), w!("1"))?;
            }
            if filter.on.get() {
                if let Some(a) = args {
                    let mut uri = PWSTR::null();
                    a.Request()?.Uri(&mut uri)?;
                    let uri = take_pwstr(uri);
                    if filter.blocked(&uri) || filter.test_url.borrow().as_ref() == Some(&uri) {
                        let response = env.CreateWebResourceResponse(
                            None,
                            403,
                            w!("Blocked by RIFT"),
                            w!("Content-Length: 0\r\nCache-Control: no-store"),
                        )?;
                        a.SetResponse(&response)?;
                        filter.count.set(filter.count.get() + 1);
                    }
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    Ok(())
}
/// Oscuro hasta que llega el documento. Después, blanco: muchas webs sin fondo propio lo dan por hecho.
pub unsafe fn backdrop(v: &WebView, color: u32) {
    if let Ok(c) = v.controller().cast::<ICoreWebView2Controller2>() {
        let _ = c.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
            A: 255,
            R: (color >> 16) as u8,
            G: (color >> 8) as u8,
            B: color as u8,
        });
    }
}
pub unsafe fn pause(v: &WebView, id: usize) -> bool {
    let Ok(audio) = v.webview().cast::<ICoreWebView2_8>() else {
        return false;
    };
    let mut playing = windows::core::BOOL(0);
    if audio.IsDocumentPlayingAudio(&mut playing).is_err() || playing.as_bool() {
        return false;
    }
    let Ok(web) = v.webview().cast::<ICoreWebView2_3>() else {
        return false;
    };
    web.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(
        move |result, ok| {
            queue(Action::Paused(id, result.is_ok() && ok));
            Ok(())
        },
    )))
    .is_ok()
}
pub unsafe fn resume(v: &WebView) {
    if let Ok(web) = v.webview().cast::<ICoreWebView2_3>() {
        let _ = web.Resume();
    }
}
pub unsafe fn directions(v: &WebView) -> (bool, bool) {
    let web = v.webview();
    let mut a = windows::core::BOOL(0);
    let mut b = a;
    let _ = web.CanGoBack(&mut a);
    let _ = web.CanGoForward(&mut b);
    (a.as_bool(), b.as_bool())
}
/// Desktop watch page.
pub fn watch(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https"
            && matches!(u.host_str(), Some("www.youtube.com" | "youtube.com"))
            && u.path() == "/watch"
    })
}

pub fn youtube(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| {
        u.scheme() == "https" && matches!(u.host_str(), Some("www.youtube.com" | "youtube.com"))
    })
}
pub fn video_mode(v: &WebView, eco: bool, ultra: bool, cap: u32) {
    let options = json!({"eco":eco,"ultra":ultra,"cap":cap});
    let _ = v.evaluate_script(&format!(
        "{}({options})",
        include_str!("video.js").trim_end()
    ));
}

#[test]
fn desktop_video_only() {
    assert!(watch("https://www.youtube.com/watch?v=demo"));
    assert!(!watch("https://www.youtube.com/results?search_query=demo"));
    assert!(!watch("https://www.youtube.com.example.org/watch?v=demo"));
    assert!(!watch("https://example.org/watch?v=demo"));
}
