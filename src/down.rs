//! Descargas: seguimiento de cada archivo y su panel.
use super::*;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::core::PWSTR;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Running,
    Done,
    Failed,
    Cancelled,
}
struct Item {
    key: usize,
    op: Option<ICoreWebView2DownloadOperation>,
    path: PathBuf,
    got: i64,
    total: i64,
    state: State,
}
thread_local! {
    static ITEMS: RefCell<Vec<Item>> = RefCell::default();
    static NEXT: Cell<usize> = const { Cell::new(0) };
    static DRAWN: Cell<Option<Instant>> = const { Cell::new(None) };
}
fn name(p: &std::path::Path) -> String {
    p.file_name()
        .map_or("Archivo".into(), |n| n.to_string_lossy().into_owned())
}
pub fn size(n: i64) -> String {
    let mb = n as f64 / 1048576.;
    let s = if mb >= 1024. {
        format!("{:.2} GB", mb / 1024.)
    } else if mb >= 1. {
        format!("{mb:.1} MB")
    } else {
        format!("{} KB", (n + 1023) / 1024)
    };
    s.replace('.', ",")
}
#[test]
fn sizes() {
    assert_eq!(size(10), "1 KB");
    assert_eq!(size(1572864), "1,5 MB");
    assert_eq!(size(2147483648), "2,00 GB");
}
/// WebView2 avisa de que empieza una descarga en la pestaña `tab`.
pub unsafe fn begin(tab: usize, a: &ICoreWebView2DownloadStartingEventArgs) -> windows::core::Result<()> {
    // El aviso de Edge queda oculto: RIFT muestra el suyo.
    a.SetHandled(true)?;
    let op = a.DownloadOperation()?;
    let mut path = PWSTR::null();
    a.ResultFilePath(&mut path)?;
    let path = PathBuf::from(take_pwstr(path));
    let mut total = 0;
    let _ = op.TotalBytesToReceive(&mut total);
    let key = NEXT.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    let mut token = 0;
    op.add_BytesReceivedChanged(
        &BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
            if let Some(op) = op {
                let (mut got, mut total) = (0, 0);
                op.BytesReceived(&mut got)?;
                op.TotalBytesToReceive(&mut total)?;
                ITEMS.with_borrow_mut(|v| {
                    if let Some(i) = v.iter_mut().find(|i| i.key == key) {
                        (i.got, i.total) = (got, total);
                    }
                });
                // Cuatro dibujos por segundo bastan para ver el avance.
                if DRAWN.with(Cell::get).is_none_or(|t| t.elapsed().as_millis() >= 250) {
                    DRAWN.with(|d| d.set(Some(Instant::now())));
                    queue(Progress);
                }
            }
            Ok(())
        })),
        &mut token,
    )?;
    let active = Cell::new(true);
    op.add_StateChanged(
        &StateChangedEventHandler::create(Box::new(move |op, _| {
            let Some(op) = op else {
                return Ok(());
            };
            let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
            op.State(&mut state)?;
            let running = state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
            let mut path = PWSTR::null();
            op.ResultFilePath(&mut path)?;
            let path = PathBuf::from(take_pwstr(path));
            let mut note = None;
            ITEMS.with_borrow_mut(|v| {
                let Some(i) = v.iter_mut().find(|i| i.key == key) else {
                    return;
                };
                i.path = path;
                if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                    i.state = State::Done;
                    // Los archivos que genera la página no informan de su tamaño.
                    i.got = fs::metadata(&i.path).map_or(i.got, |m| m.len() as i64);
                    i.total = i.got;
                    note = Some(lang::fill("Descarga completada: {}", &[&name(&i.path)]));
                } else if running {
                    i.state = State::Running;
                } else if i.state != State::Cancelled {
                    i.state = State::Failed;
                    note = Some(lang::fill("La descarga se ha interrumpido: {}", &[&name(&i.path)]));
                }
            });
            if active.replace(running) != running {
                queue(Download(tab, running));
            }
            if let Some(s) = note {
                queue(Notice(s));
            }
            queue(Progress);
            Ok(())
        })),
        &mut token,
    )?;
    let text = lang::fill("Descargando {}", &[&name(&path)]);
    ITEMS.with_borrow_mut(|v| {
        v.insert(
            0,
            Item { key, op: Some(op), path, got: 0, total, state: State::Running },
        );
        // Las terminadas más antiguas salen de la lista. El archivo no se toca.
        while v.len() > 50 {
            let Some(n) = v.iter().rposition(|i| i.state != State::Running) else {
                break;
            };
            v.remove(n);
        }
    });
    queue(Download(tab, true));
    queue(Notice(text));
    Ok(())
}
/// Porcentaje conjunto de las descargas en curso. `None` si no hay ninguna.
pub fn progress() -> Option<i32> {
    ITEMS.with_borrow(|v| {
        let now = || v.iter().filter(|i| i.state == State::Running);
        now().next()?;
        let total: i64 = now().map(|i| i.total.max(i.got)).sum();
        let got: i64 = now().map(|i| i.got).sum();
        Some((got * 100 / total.max(1)) as i32)
    })
}
/// Suelta los objetos de WebView2 antes de cerrar.
pub fn clear() {
    let old = ITEMS.take();
    drop(old);
}
unsafe fn launch(file: &str, args: Option<&str>) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let args = args.map(wide);
    ShellExecuteW(
        null_mut(),
        wide("open").as_ptr(),
        wide(file).as_ptr(),
        args.as_ref().map_or(null_mut(), |a| a.as_ptr()),
        null_mut(),
        SW_SHOWNORMAL,
    ) as isize
        > 32
}
pub unsafe fn open_file(p: &std::path::Path) -> bool {
    launch(&p.to_string_lossy(), None)
}
impl App {
    fn found(&self, key: usize) -> Option<(PathBuf, State)> {
        ITEMS.with_borrow(|v| {
            v.iter()
                .find(|i| i.key == key)
                .map(|i| (i.path.clone(), i.state))
        })
    }
    pub unsafe fn down_open(&self, key: usize) {
        match self.found(key) {
            Some((path, State::Done)) => {
                if !path.exists() {
                    self.notify("El archivo ya no está en esa carpeta.");
                } else if !open_file(&path) {
                    self.notify("Windows no tiene un programa para abrir este archivo.");
                }
            }
            Some((_, State::Failed)) => self.down_retry(key),
            _ => {}
        }
    }
    unsafe fn down_retry(&self, key: usize) {
        let op = ITEMS.with_borrow(|v| v.iter().find(|i| i.key == key).and_then(|i| i.op.clone()));
        let mut can = windows::core::BOOL(0);
        let resumed = op.is_some_and(|op| {
            op.CanResume(&mut can).is_ok() && can.as_bool() && op.Resume().is_ok()
        });
        if !resumed {
            self.notify("Esta descarga no se puede reanudar. Vuelve a iniciarla desde la página.");
        }
    }
    pub unsafe fn down_folder(&self, key: usize) {
        let ok = if let Some((path, _)) = self.found(key).filter(|f| f.0.exists()) {
            launch("explorer.exe", Some(&format!("/select,\"{}\"", path.display())))
        } else {
            launch("shell:Downloads", None)
        };
        if !ok {
            self.notify("No se pudo abrir la carpeta.");
        }
    }
    pub unsafe fn down_cancel(&self, key: usize) {
        let op = ITEMS.with_borrow_mut(|v| {
            let i = v.iter_mut().find(|i| i.key == key)?;
            i.state = State::Cancelled;
            i.op.clone()
        });
        if let Some(op) = op {
            let _ = op.Cancel();
        }
    }
    pub fn down_clear(&self) {
        let old: Vec<Item> = ITEMS.with_borrow_mut(|v| {
            let (keep, old) = v.drain(..).partition(|i| i.state == State::Running);
            *v = keep;
            old
        });
        drop(old);
    }
    pub fn down_rows(&self, s: &mut Scene, x: i32, width: i32, h: i32, accent: u32, tile: u32) {
        const STEP: i32 = 72;
        let (white, soft) = (0xf5f5fa, 0xbcbcc8);
        let top = BAR + 58;
        ITEMS.with_borrow(|v| {
            if v.is_empty() {
                s.add(rect(x, top + 60, width, 40), "\u{e896}", 20, soft, 0, NoneOp);
                s.add(rect(x, top + 104, width, 28), "Sin descargas en esta sesión", 14, soft, 0, NoneOp);
            }
            let fit = ((h - top - 60) / STEP).max(1) as usize;
            for (n, i) in v.iter().take(fit).enumerate() {
                let y = top + n as i32 * STEP;
                s.add(rect(x, y, width, STEP - 8), "", 14, white, tile, DownOpen(i.key));
                s.add(rect(x + 8, y + 8, width - 58, 26), name(&i.path), 14, white, 0, NoneOp);
                s.look(|l| l.left = true);
                let status = match i.state {
                    State::Running if i.total > 0 => {
                        format!("{} / {}", size(i.got), size(i.total))
                    }
                    State::Running => size(i.got),
                    State::Done => format!("{} · {}", size(i.got.max(i.total)), tr("Abrir")),
                    State::Failed => "Interrumpida · Reintentar".into(),
                    State::Cancelled => "Cancelada".into(),
                };
                s.add(rect(x + 8, y + 32, width - 58, 20), status, 13, soft, 0, NoneOp);
                s.look(|l| l.left = true);
                if i.state == State::Running {
                    let all = width - 28;
                    let done = (all as i64 * i.got / i.total.max(i.got).max(1)) as i32;
                    let track = design::mix(tile, 0xffffff, 14);
                    s.add(rect(x + 14, y + 55, all, 4), "", 13, 0, track, NoneOp);
                    s.add(rect(x + 14, y + 55, done.max(4), 4), "", 13, 0, accent, NoneOp);
                }
                let (glyph, action) = if i.state == State::Running {
                    ("\u{e711}", DownCancel(i.key))
                } else {
                    ("\u{e8b7}", DownFolder(i.key))
                };
                s.add(rect(x + width - 44, y + 12, 36, 36), glyph, 16, white, 0, action);
            }
        });
        let half = (width - 6) / 2;
        for (n, (label, action)) in [("Abrir carpeta", DownFolder(0)), ("Vaciar lista", DownClear)]
            .into_iter()
            .enumerate()
        {
            let r = rect(x + n as i32 * (half + 6), h - 52, half, 38);
            s.add(r, label, 14, white, tile, action);
        }
    }
}
