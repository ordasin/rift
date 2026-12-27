use super::*;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::{w, Interface, PWSTR};
use wry::WebViewExtWindows;
const ADS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "adsystem.com",
    "amazon-adsystem.com",
    "adnxs.com",
    "adsrvr.org",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "moatads.com",
    "adform.net",
    "advertising.com",
    "smartadserver.com",
    "casalemedia.com",
    "ads.yahoo.com",
    "ads.twitter.com",
    "ads.linkedin.com",
    "ads.twitch.tv",
    "securepubads.g.doubleclick.net",
    "yieldmo.com",
    "media.net",
    "adroll.com",
    "teads.tv",
    "adzerk.net",
    "ad-delivery.net",
    "quantserve.com",
    "scorecardresearch.com",
    "ads-api.twitter.com",
    "ads.reddit.com",
    "ads.youtube.com",
];
fn blocked(url: &str) -> bool {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.trim_end_matches('.').to_owned()))
        .is_some_and(|host| {
            ADS.iter()
                .any(|d| host == *d || host.strip_suffix(d).is_some_and(|p| p.ends_with('.')))
        })
}
#[derive(Default)]
pub struct Filter {
    pub test_url: std::cell::RefCell<Option<String>>,
    pub on: Cell<bool>,
    pub count: Cell<usize>,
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
    // Una pestaña con descargas en curso no se puede hibernar.
    if let Ok(w4) = web.cast::<ICoreWebView2_4>() {
        let _ = w4.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let active = Cell::new(true);
                    let mut t = 0;
                    a.DownloadOperation()?.add_StateChanged(
                        &StateChangedEventHandler::create(Box::new(move |op, _| {
                            if let Some(op) = op {
                                let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                                op.State(&mut state)?;
                                let running = state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                                if active.replace(running) != running {
                                    queue(Download(id, running));
                                }
                            }
                            Ok(())
                        })),
                        &mut t,
                    )?;
                    queue(Download(id, true));
                }
                Ok(())
            })),
            &mut token,
        );
    }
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
    for d in ADS {
        let rule = windows::core::HSTRING::from(format!("*{d}*"));
        web.AddWebResourceRequestedFilter(&rule, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
    }
    if let Some(test) = filter.test_url.borrow().as_ref() {
        web.AddWebResourceRequestedFilter(
            &windows::core::HSTRING::from(test.as_str()),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
    }
    web.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            if filter.on.get() {
                if let Some(a) = args {
                    let mut uri = PWSTR::null();
                    a.Request()?.Uri(&mut uri)?;
                    let uri = take_pwstr(uri);
                    if blocked(&uri) || filter.test_url.borrow().as_ref() == Some(&uri) {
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
pub unsafe fn downloads(v: &WebView) -> bool {
    v.webview()
        .cast::<ICoreWebView2_9>()
        .and_then(|w| w.OpenDefaultDownloadDialog())
        .is_ok()
}
#[test]
fn domains() {
    assert!(blocked("https://a.doubleclick.net/ad"));
    assert!(!blocked("https://notdoubleclick.net/"));
    assert!(!blocked("https://example.org/doubleclick.net"))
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
