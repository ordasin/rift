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
    /// Desde cuándo está entera sin que el motor la dé por buena.
    full: Option<Instant>,
    /// El motor espera a que alguien decida si se conserva.
    held: bool,
    /// Copia que ocupará el sitio de la original cuando el motor la suelte.
    kept: Option<PathBuf>,
    /// Pestaña de la que sale.
    tab: usize,
    /// El motor ha cerrado su pestaña y ya no informa: se sigue por el archivo.
    lost: bool,
    /// Cancelada sin que el motor obedezca: se borra cuando deje de escribirla.
    trash: bool,
    /// Cuándo terminó, si su pestaña sigue guardada.
    bye: Option<Instant>,
    /// Intentos anteriores del motor con este mismo archivo.
    past: Vec<ICoreWebView2DownloadOperation>,
    /// Última medida y velocidad, en bytes por segundo.
    seen: Option<(Instant, i64)>,
    rate: f64,
    /// Sale de una pestaña privada: no se apunta en disco.
    private: bool,
    /// Quitada de la lista mientras su pestaña aún se está cerrando.
    out: bool,
    /// Logo de un programa ya descargado.
    pic: Option<Rc<design::Picture>>,
}
impl Default for Item {
    fn default() -> Self {
        Item {
            key: 0,
            op: None,
            path: PathBuf::new(),
            got: 0,
            total: 0,
            state: State::Running,
            full: None,
            held: false,
            kept: None,
            tab: 0,
            lost: false,
            trash: false,
            bye: None,
            past: vec![],
            seen: None,
            rate: 0.,
            private: false,
            out: false,
            pic: None,
        }
    }
}
/// Velocidad suavizada: una pausa corta de la red no la hace saltar.
fn pace(old: f64, bytes: i64, seconds: f64) -> f64 {
    let now = bytes.max(0) as f64 / seconds.max(0.001);
    if old <= 0. { now } else { old * 0.65 + now * 0.35 }
}
/// «1,2 MB/s · 4 min». El tiempo solo se enseña si se conoce el tamaño.
fn speed(rate: f64, left: i64) -> String {
    if rate < 1. {
        return String::new();
    }
    let mut s = format!("{}/s", size(rate as i64));
    if left > 0 {
        let t = (left as f64 / rate).ceil() as i64;
        s += &match t {
            0..60 => format!(" · {t} s"),
            60..3600 => format!(" · {} min", (t + 30) / 60),
            _ => format!(" · {} h {} min", t / 3600, t % 3600 / 60),
        };
    }
    s
}
#[test]
fn speeds() {
    assert_eq!(pace(0., 1000, 0.5), 2000.);
    assert!(pace(2000., 0, 1.) < 2000.);
    assert_eq!(speed(1048576., 4 << 20), "1,0 MB/s · 4 s");
    assert_eq!(speed(1048576., 0), "1,0 MB/s");
    assert_eq!(speed(1024., 1 << 20), "1 KB/s · 17 min");
    assert_eq!(speed(0., 5), "");
}
/// Lista que se guarda en disco. Las que están en curso no pueden continuar otro día.
pub fn dump() -> Value {
    ITEMS.with_borrow(|v| {
        v.iter()
            .filter(|i| !i.private && !i.out && matches!(i.state, State::Done | State::Failed))
            .take(50)
            .map(|i| json!({"file":i.path,"size":i.got.max(i.total),"ok":i.state == State::Done}))
            .collect()
    })
}
pub fn load(list: &Value) {
    let old = list.as_array().into_iter().flatten().filter_map(|v| {
        let path = v["file"].as_str().filter(|p| !p.is_empty())?.into();
        let state = if v["ok"].as_bool()? { State::Done } else { State::Failed };
        let got = v["size"].as_i64().unwrap_or(0).max(0);
        Some(Item { key: next(), path, got, total: got, state, ..Default::default() })
    });
    let old: Vec<_> = old.take(50).collect();
    ITEMS.with_borrow_mut(|v| v.extend(old));
}
#[test]
fn list_survives() {
    load(&json!([{"file":"C:/a.zip","size":7,"ok":true},{"file":"C:/b.zip","ok":false},{"file":3},{}]));
    let saved = dump();
    assert_eq!(saved.as_array().unwrap().len(), 2);
    assert_eq!((&saved[0]["file"], &saved[0]["size"], &saved[1]["ok"]), (&json!("C:/a.zip"), &json!(7), &json!(false)));
    ITEMS.with_borrow_mut(|v| v[0].private = true);
    assert_eq!(dump().as_array().unwrap().len(), 1);
    ITEMS.take();
}
/// Un archivo que RIFT ya ha guardado por su cuenta, como una captura.
pub fn add(path: PathBuf, size: i64, private: bool) {
    let item = Item { key: next(), path, got: size, total: size, state: State::Done, private, ..Default::default() };
    ITEMS.with_borrow_mut(|v| v.insert(0, item));
}
pub fn hide(tab: usize) {
    ITEMS.with_borrow_mut(|v| v.iter_mut().filter(|i| i.tab == tab).for_each(|i| i.private = true));
}
fn next() -> usize {
    NEXT.with(|n| {
        n.set(n.get() + 1);
        n.get()
    })
}
/// Lee el logo de los programas terminados. Los demás archivos llevan el icono de su tipo.
pub unsafe fn logos() {
    let need: Vec<_> = ITEMS.with_borrow(|v| {
        let need = v.iter().filter(|i| i.pic.is_none() && i.state == State::Done && program(&i.path));
        need.filter(|i| i.path.exists()).map(|i| (i.key, i.path.clone())).take(24).collect()
    });
    for (key, path) in need {
        let pic = design::Picture::shell(&path, true);
        ITEMS.with_borrow_mut(|v| {
            if let Some(i) = v.iter_mut().find(|i| i.key == key) {
                i.pic = pic;
            }
        });
    }
}
/// Lo que dice el archivo de una descarga de la que el motor ya no informa.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Disk {
    Writing(i64),
    Whole(i64),
    Cut,
}
/// Sin nadie escribiendo, un archivo incompleto puede estar a punto de abrirse: se espera un poco.
fn disk(p: &std::path::Path, total: i64, quiet: &mut Option<Instant>) -> Disk {
    use std::os::windows::fs::OpenOptionsExt;
    let size = fs::metadata(p).map_or(-1, |m| m.len() as i64);
    // Leer y borrar (1|4), no escribir: falla mientras el motor lo tenga abierto.
    if size >= 0 && fs::OpenOptions::new().read(true).share_mode(5).open(p).is_err() {
        *quiet = None;
        return Disk::Writing(size);
    }
    if total > 0 && size >= total {
        return Disk::Whole(size);
    }
    if quiet.get_or_insert_with(Instant::now).elapsed().as_millis() < HELD {
        return Disk::Writing(size.max(0));
    }
    if total <= 0 && size > 0 { Disk::Whole(size) } else { Disk::Cut }
}
/// Tipos que el motor puede retener y borrar al cerrarse. Sin su aviso, pregunta RIFT.
fn program(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| {
        let e = e.to_string_lossy().to_ascii_lowercase();
        "exe msi msix msixbundle appx appxbundle appinstaller bat cmd com scr pif ps1 vbs vbe js jse wsf hta jar reg lnk dll cpl msc"
            .split(' ')
            .any(|x| x == e)
    })
}
/// La pestaña se cierra por orden del motor: sus descargas siguen, pero sin avisos.
pub fn lose(tab: usize) {
    ITEMS.with_borrow_mut(|v| {
        for i in v.iter_mut().filter(|i| i.tab == tab && i.state == State::Running) {
            (i.lost, i.full) = (true, None);
        }
    });
}
/// Con el archivo entero, terminar es inmediato: pasado este tiempo está retenido.
const HELD: u128 = 3000;
/// Margen para que el motor dé por cerrado un archivo del que ya no informa.
const SETTLE: u128 = 1500;
/// Primer nombre libre junto a `p`: «archivo (1).exe».
fn free(p: &std::path::Path) -> PathBuf {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = p.extension().map_or(String::new(), |e| format!(".{}", e.to_string_lossy()));
    std::iter::once(p.to_owned())
        .chain((1..).map(|n| p.with_file_name(format!("{stem} ({n}){ext}"))))
        .find(|p| !p.exists())
        .unwrap()
}
/// Otro nombre para los mismos datos, con la marca de «descargado de Internet»
/// para que Windows lo siga revisando al abrirlo.
fn keep(p: &std::path::Path) -> std::io::Result<PathBuf> {
    let mut name = p.file_name().unwrap_or_default().to_owned();
    name.push(".rift");
    let copy = free(&p.with_file_name(name));
    if fs::hard_link(p, &copy).is_err() {
        fs::copy(p, &copy)?;
    }
    let mut mark = copy.clone().into_os_string();
    mark.push(":Zone.Identifier");
    let _ = fs::write(mark, "[ZoneTransfer]\r\nZoneId=3\r\n");
    Ok(copy)
}
#[test]
fn follows_a_lost_file() {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    let p = std::env::temp_dir().join(format!("rift-lost-{}.bin", std::process::id()));
    let mut quiet = None;
    assert_eq!(disk(&p, 4, &mut quiet), Disk::Writing(0));
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).share_mode(7).open(&p).unwrap();
    f.write_all(b"dato").unwrap();
    assert_eq!(disk(&p, 4, &mut quiet), Disk::Writing(4));
    assert!(quiet.is_none());
    drop(f);
    assert_eq!(disk(&p, 4, &mut quiet), Disk::Whole(4));
    assert_eq!(disk(&p, 9, &mut quiet), Disk::Writing(4));
    quiet = Instant::now().checked_sub(std::time::Duration::from_secs(9));
    assert_eq!(disk(&p, 9, &mut quiet), Disk::Cut);
    assert_eq!(disk(&p, 0, &mut quiet), Disk::Whole(4));
    fs::remove_file(&p).unwrap();
    assert!(program("a/Juego.EXE".as_ref()) && !program("a/foto.png".as_ref()));
}
#[test]
fn keeps_a_held_file() {
    let dir = std::env::temp_dir().join(format!("rift-keep-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("juego.exe");
    fs::write(&file, "datos").unwrap();
    assert_eq!(free(&file), dir.join("juego (1).exe"));
    let copy = keep(&file).unwrap();
    // El motor borra el suyo al cancelar.
    fs::remove_file(&file).unwrap();
    assert_eq!(fs::read(&copy).unwrap(), b"datos");
    assert_eq!(free(&file), file);
    fs::remove_dir_all(dir).unwrap();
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
/// Icono y color según el tipo de archivo.
fn kind(p: &std::path::Path) -> (&'static str, u32) {
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "exe" | "msi" | "msix" | "appx" | "bat" | "apk" => ("\u{e7fc}", 0x4a8cff),
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "iso" | "cab" => ("\u{e7b8}", 0xe0922a),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif" => ("\u{e8b9}", 0xd45fc0),
        "mp4" | "mkv" | "webm" | "avi" | "mov" => ("\u{e714}", 0xf0555f),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "opus" => ("\u{e8d6}", 0x2fb57a),
        "pdf" | "doc" | "docx" | "odt" | "txt" | "md" | "rtf" | "xls" | "xlsx" | "csv" | "ppt" | "pptx" => ("\u{e8a5}", 0x8a6cff),
        _ => ("\u{e7c3}", 0x2f9fb0),
    }
}
#[test]
fn kinds() {
    let of = |s: &str| kind(std::path::Path::new(s)).0;
    assert_eq!(of("a.ZIP"), of("b.7z"));
    assert_ne!(of("a.exe"), of("exe"));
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
    let key = next();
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
                if i.kept.is_some() || i.lost || i.op.is_none() {
                    // La cancela RIFT para quedarse con su copia: lo termina `watch`,
                    // igual que las que ha perdido el motor.
                    return;
                }
                i.path = path;
                i.held = false;
                if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                    i.state = State::Done;
                    // Los archivos que genera la página no informan de su tamaño.
                    i.got = fs::metadata(&i.path).map_or(i.got, |m| m.len() as i64);
                    i.total = i.got;
                } else if running {
                    i.state = State::Running;
                } else if i.state != State::Cancelled {
                    i.state = State::Failed;
                    note = Some(lang::fill("La descarga se ha interrumpido: {}", &[&name(&i.path)]));
                }
            });
            let lost = ITEMS.with_borrow(|v| v.iter().any(|i| i.key == key && i.lost));
            if active.replace(running) != running && !lost {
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
    // Si el servidor corta, el motor empieza otra vez con el mismo archivo: es la misma descarga.
    let again = ITEMS.with_borrow_mut(|v| {
        let i = v.iter_mut().find(|i| {
            i.tab == tab && i.path == path && !i.lost && !i.held && matches!(i.state, State::Running | State::Failed)
        })?;
        // Soltar el objeto anterior dejaría mudo al nuevo.
        i.past.extend(i.op.replace(op.clone()));
        let was = i.state;
        (i.key, i.got, i.total, i.state, i.full) = (key, 0, total, State::Running, None);
        (i.seen, i.rate) = (None, 0.);
        Some(was)
    });
    if let Some(was) = again {
        if was == State::Failed {
            queue(Download(tab, true));
        }
        queue(Progress);
        return Ok(());
    }
    ITEMS.with_borrow_mut(|v| {
        v.insert(
            0,
            Item { key, op: Some(op), path, total, tab, ..Default::default() },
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
    Ok(())
}
impl Item {
    /// Una medida por segundo. Devuelve si hay algo nuevo que enseñar.
    fn measure(&mut self) -> bool {
        let Some((t, was)) = self.seen else {
            self.seen = Some((Instant::now(), self.got));
            return false;
        };
        let s = t.elapsed().as_secs_f64();
        if s < 1. {
            return false;
        }
        self.rate = pace(self.rate, self.got - was, s);
        self.seen = Some((Instant::now(), self.got));
        true
    }
}
/// Revisa las descargas en curso. Devuelve si queda alguna y las que se acaban de retener.
pub unsafe fn watch() -> (bool, Vec<usize>) {
    let mut held = vec![];
    let mut notes = vec![];
    let mut gone = vec![];
    let mut moved = false;
    let mut changed = false;
    let any = ITEMS.with_borrow_mut(|v| {
        for i in v.iter_mut().filter(|i| i.trash) {
            // Solo se deja borrar cuando el motor ya no la escribe.
            i.trash = match disk(&i.path, i.total, &mut i.full) {
                Disk::Writing(_) => true,
                Disk::Whole(_) => fs::remove_file(&i.path).is_err(),
                Disk::Cut => {
                    let _ = fs::remove_file(&i.path);
                    false
                }
            };
        }
        // Soltar la pestaña nada más terminar podría llevarse el archivo por delante.
        for i in v.iter_mut().filter(|i| i.bye.is_some_and(|t| t.elapsed().as_secs() >= 15)) {
            i.bye = None;
            gone.push(i.tab);
        }
        for i in v.iter_mut().filter(|i| i.state == State::Running) {
            if i.lost {
                if i.held {
                    continue;
                }
                let now = disk(&i.path, i.total, &mut i.full);
                match now {
                    Disk::Writing(got) => {
                        i.got = got;
                        moved |= i.measure();
                        continue;
                    }
                    Disk::Whole(got) => {
                        // Al motor aún le queda revisarla y marcarla: se espera a que no la toque.
                        if i.full.get_or_insert_with(Instant::now).elapsed().as_millis() < SETTLE {
                            moved |= got != i.got;
                            i.got = got;
                            continue;
                        }
                        (i.got, i.total) = (got, got);
                    }
                    Disk::Cut => {}
                }
                if now != Disk::Cut && program(&i.path) {
                    i.held = true;
                    held.push(i.key);
                    continue;
                }
                let ok = now != Disk::Cut;
                i.state = if ok { State::Done } else { State::Failed };
                i.op = None;
                i.bye = Some(Instant::now());
                changed = true;
                if !ok {
                    notes.push(lang::fill("La descarga se ha interrumpido: {}", &[&name(&i.path)]));
                }
                continue;
            }
            if let Some(copy) = &i.kept {
                // El motor tarda un momento en borrar la suya. Si no lo hace, se usa otro nombre.
                let late = i.full.is_some_and(|t| t.elapsed().as_secs() >= 5);
                if !i.path.exists() || late {
                    let to = free(&i.path);
                    let ok = fs::rename(copy, &to).is_ok();
                    if ok {
                        i.path = to;
                    }
                    i.state = if ok { State::Done } else { State::Failed };
                    (i.kept, i.op) = (None, None);
                    changed = true;
                    if !ok {
                        notes.push(lang::fill("La descarga se ha interrumpido: {}", &[&name(&i.path)]));
                    }
                }
                continue;
            }
            let Some(op) = i.op.clone() else { continue };
            moved |= i.measure();
            let (mut got, mut total) = (0, 0);
            if op.BytesReceived(&mut got).is_err() || op.TotalBytesToReceive(&mut total).is_err() {
                continue;
            }
            (i.got, i.total) = (got, total);
            if got == 0 || got < total || total <= 0 {
                i.full = None;
            } else if i.full.get_or_insert_with(Instant::now).elapsed().as_millis() >= HELD && !i.held {
                i.held = true;
                held.push(i.key);
            }
        }
        v.iter().any(|i| i.state == State::Running || i.trash || i.bye.is_some())
    });
    if moved || changed {
        queue(Progress);
    }
    for t in gone {
        queue(Download(t, false));
    }
    for n in notes {
        queue(Notice(n));
    }
    (any, held)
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
            Some((_, State::Running)) => self.down_review(key),
            _ => {}
        }
    }
    fn is_held(&self, key: usize) -> bool {
        ITEMS.with_borrow(|v| v.iter().any(|i| i.key == key && i.held && i.kept.is_none() && i.state == State::Running))
    }
    /// SmartScreen no se fía del archivo: decide el usuario, y cerrar la pregunta no decide nada.
    pub unsafe fn down_review(&self, key: usize) {
        let Some((path, _)) = self.found(key).filter(|_| self.is_held(key)) else {
            return;
        };
        let lost = ITEMS.with_borrow(|v| v.iter().any(|i| i.key == key && i.lost));
        let text = lang::fill(
            if lost { "{} es un programa y podría ser peligroso.\n\nConsérvalo solo si confías en la web de la que viene." } else { "Microsoft Defender SmartScreen ha retenido {} porque es poco conocido o puede ser peligroso.\n\nConsérvalo solo si confías en la web de la que viene." },
            &[&name(&path)],
        );
        let answer = ask::pick(self.win.0, &text, "Descartar", "Conservar");
        // Mientras se preguntaba ha podido terminar sola.
        if !self.is_held(key) {
            return;
        }
        match answer {
            Some(true) => self.down_cancel(key),
            // Con otro nombre, el motor no puede llevárselo al cerrarse.
            Some(false) if lost => {
                let to = free(&path);
                let ok = fs::rename(&path, &to).is_ok();
                ITEMS.with_borrow_mut(|v| {
                    let i = v.iter_mut().find(|i| i.key == key)?;
                    if ok {
                        i.path = to;
                    }
                    i.state = if ok { State::Done } else { State::Failed };
                    (i.held, i.op, i.bye) = (false, None, Some(Instant::now()));
                    Some(())
                });
                if !ok {
                    self.notify("No se pudo guardar el archivo.");
                }
            }
            Some(false) => match keep(&path) {
                Ok(copy) => {
                    let op = ITEMS.with_borrow_mut(|v| {
                        let i = v.iter_mut().find(|i| i.key == key)?;
                        (i.kept, i.full) = (Some(copy), Some(Instant::now()));
                        i.op.clone()
                    });
                    if let Some(op) = op {
                        let _ = op.Cancel();
                    }
                }
                Err(_) => self.notify("No se pudo guardar el archivo."),
            },
            None => {}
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
            if i.lost {
                (i.trash, i.held, i.full, i.op, i.bye) = (true, false, None, None, Some(Instant::now()));
            }
            i.op.clone()
        });
        if let Some(op) = op {
            let _ = op.Cancel();
        }
    }
    /// Quita una descarga de la lista. El archivo se queda donde está.
    pub fn down_drop(&self, key: usize) {
        let old = ITEMS.with_borrow_mut(|v| {
            let n = v.iter().position(|i| i.key == key && i.state != State::Running)?;
            if v[n].trash || v[n].bye.is_some() {
                v[n].out = true;
                return None;
            }
            Some(v.remove(n))
        });
        drop(old);
    }
    pub fn down_clear(&self) {
        let old: Vec<Item> = ITEMS.with_borrow_mut(|v| {
            let (keep, old) = v.drain(..).partition(|i| i.state == State::Running || i.trash || i.bye.is_some());
            *v = keep;
            old
        });
        drop(old);
    }
    pub fn down_rows(&self, s: &mut Scene, x: i32, width: i32, h: i32, tile: u32) {
        const STEP: i32 = 64;
        let (white, soft) = (0xf5f5fa, 0xbcbcc8);
        let top = BAR + 58;
        let empty = ITEMS.with_borrow(|v| {
            if v.iter().all(|i| i.out) {
                let mid = x + width / 2;
                s.add(rect(mid - 36, top + 70, 72, 72), "\u{e896}", 30, soft, tile, NoneOp);
                s.add(rect(x, top + 160, width, 26), "Aún no has descargado nada", -16, white, 0, NoneOp);
                s.add(rect(x, top + 188, width, 22), "Lo que descargues aparecerá aquí", 13, soft, 0, NoneOp);
                return true;
            }
            // Cabecera: lo que está bajando en conjunto o, si no hay nada, dónde se guarda.
            let live: Vec<&Item> = v.iter().filter(|i| i.state == State::Running && !i.held).collect();
            let (title, text) = if live.is_empty() {
                let place = v[0].path.parent().map_or(String::new(), |p| p.display().to_string());
                (lang::fill("Archivos: {}", &[&v.iter().filter(|i| !i.out).count().to_string()]), place)
            } else {
                let left = live.iter().map(|i| (i.total - i.got).max(0)).sum();
                let pace = speed(live.iter().map(|i| i.rate).sum(), left);
                let part = progress().map_or(String::new(), |p| format!("{p} %"));
                let text = if pace.is_empty() { part } else { format!("{part} · {pace}") };
                (lang::fill("En curso: {}", &[&live.len().to_string()]), text)
            };
            s.add(rect(x, top, width, 46), title, -19, 0xffffff, 0, NoneOp);
            s.look(|l| {
                l.detail = Some(text);
                l.banner = true;
                l.slim = true;
            });
            let top = top + 56;
            let count = v.iter().filter(|i| !i.out).count();
            let fit = (((h - 62 - top) / STEP).max(1) as usize).min(count);
            let first = self.scroll.get().min(count - fit);
            self.scroll.set(first);
            (s.room, s.step) = (count - fit, STEP);
            let list = rect(x, top, width, fit as i32 * STEP);
            s.add(list, "", 14, white, tile, NoneOp);
            s.look(|l| l.joined = Some((true, true)));
            s.list = Some(list);
            for (n, i) in v.iter().filter(|i| !i.out).enumerate() {
                let y = top + (n as i32 - first as i32) * STEP;
                let running = i.state == State::Running && !i.held;
                let gone = i.state == State::Done && !i.path.exists();
                let status = match i.state {
                    State::Running if i.held => tr("Retenida · Revisar"),
                    State::Running => {
                        let mut text = size(i.got);
                        if i.total > 0 {
                            text += &format!(" / {}", size(i.total));
                        }
                        if i.rate >= 1. {
                            text += &format!(" · {}/s", size(i.rate as i64));
                        }
                        text
                    }
                    State::Done if gone => tr("Ya no está en la carpeta"),
                    State::Done => format!("{} · {}", size(i.got.max(i.total)), tr("Abrir")),
                    State::Failed if i.op.is_none() => tr("Interrumpida"),
                    State::Failed => tr("Interrumpida · Reintentar"),
                    State::Cancelled => tr("Cancelada"),
                };
                let (icon, tint) = match i.state {
                    State::Running if i.held => ("\u{e7ba}", 0xf0a030),
                    State::Failed => ("\u{e7ba}", 0xff5a5a),
                    State::Cancelled => (kind(&i.path).0, 0x6a6a76),
                    _ if gone => (kind(&i.path).0, 0x6a6a76),
                    _ => kind(&i.path),
                };
                let dim = gone || i.state == State::Cancelled;
                let tools = if i.state == State::Running {
                    vec![("\u{e711}", DownCancel(i.key))]
                } else {
                    vec![("\u{ed25}", DownFolder(i.key)), ("\u{e74d}", DownDrop(i.key))]
                };
                let room = 18 + 38 * tools.len() as i32;
                s.rows.insert(s.labels.len(), Some(settings::Side::Button(room)));
                s.add(rect(x, y, width, STEP), name(&i.path), 14, if dim { soft } else { white }, 0, DownOpen(i.key));
                s.look(|l| {
                    (l.icon, l.tint, l.detail) = (icon, Some(tint), Some(status));
                    (l.flow, l.more, l.slim) = (true, n + 1 < count, true);
                    l.pic = i.pic.clone().filter(|_| i.state == State::Done && !gone);
                    l.done = (running && i.total > 0).then(|| (i.got as f32 / i.total as f32).clamp(0., 1.));
                });
                let face = design::mix(tile, 0xffffff, 8);
                for (k, (glyph, action)) in tools.into_iter().rev().enumerate() {
                    let r = rect(x + width - 44 - k as i32 * 38, y + 16, 32, 32);
                    s.add(r, glyph, 15, white, face, action);
                    s.look(|l| l.flow = true);
                }
            }
            if fit < count {
                let all = fit as i32 * STEP;
                let size = (all * fit as i32 / count as i32).max(40);
                let at = top + (all - size) * first as i32 / (count - fit) as i32;
                s.add(rect(x + width + 6, at, 4, size), "", 13, 0, 0x62626c, NoneOp);
                s.look(|l| l.thumbed = (all - size) as f32 / ((count - fit) as i32 * STEP) as f32);
            }
            false
        });
        if empty {
            s.add(rect(x, h - 52, width, 38), "Abrir carpeta", 14, white, tile, DownFolder(0));
            return;
        }
        s.add(rect(x, h - 52, width, 38), "Vaciar lista", 14, white, tile, DownClear);
    }
}
