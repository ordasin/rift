//! Panel lateral de ajustes, dibujado con la misma escena que el resto de la interfaz.
use super::*;

/// Contenido del lado derecho de una fila.
#[derive(Clone)]
pub enum Side {
    Switch(bool),
    Value(String),
    /// Deja sitio a la derecha para botones propios.
    Button(i32),
}
type Row = (String, Option<Side>, Action, &'static str);

fn next(values: &[usize], now: usize) -> usize {
    let n = values.iter().position(|v| *v == now).map_or(0, |n| n + 1);
    values[n % values.len()]
}
/// Icono de cada fila, de la fuente de Windows.
fn glyph(name: &str) -> &'static str {
    match name {
        "Nueva pestaña privada" => "\u{e727}",
        "Reabrir pestaña cerrada" => "\u{e7a7}",
        "Buscador" => "\u{e721}",
        "Tamaño de la página" => "\u{e8a3}",
        "Guardar contraseñas" => "\u{e8d7}",
        "Borrar contraseñas…" => "\u{e74d}",
        "Importar favoritos" => "\u{e8b5}",
        "Navegador predeterminado" => "\u{e774}",
        "Actualizar solo" => "\u{e895}",
        "Versión" => "\u{e946}",
        "Suspender inactivas" => "\u{e769}",
        "Hibernar solas" | "Hibernar ahora" => "\u{e708}",
        "Restaurar al abrir" => "\u{e777}",
        "Proteger esta pestaña" => "\u{e83d}",
        "Grupos de Vault" => "\u{e8b7}",
        "Ver todas" => "\u{e8fd}",
        "Eco: ocultar extras" => "\u{ed1a}",
        "Ultra Eco: máx. 720p" => "\u{e7f4}",
        "Devolver el vídeo" => "\u{e72b}",
        "Ghost · Ctrl+Alt+G" => "\u{e7b3}",
        "Flotar el vídeo" => "\u{e8a7}",
        "Modo Gaming" => "\u{e7fc}",
        "Detectar juegos" => "\u{e721}",
        "Ventana siempre encima" => "\u{e718}",
        "RIFT Boost" => "\u{e945}",
        "Tema y personalización" => "\u{e790}",
        "Idioma" => "\u{f2b7}",
        "Vista previa de pestañas" => "\u{e8a1}",
        "Consumo en la barra" | "Rendimiento" => "\u{e9d9}",
        "Bloquear anuncios" | "Solicitudes bloqueadas" => "\u{ece4}",
        "Mis dominios bloqueados" => "\u{e70f}",
        "Guardar historial" | "Historial" => "\u{e81c}",
        "Favoritos" => "\u{e734}",
        "Descargas" => "\u{e896}",
        "Borrar historial…" => "\u{e74d}",
        "Suma de procesos" => "\u{e950}",
        "Atajos y ayuda" => "\u{e765}",
        "Instalar RIFT" => "\u{e896}",
        "Sugerencias locales" => "\u{e721}",
        "Carpeta de descargas" => "\u{e8b7}",
        "Preguntar al cerrar" => "\u{e897}",
        "Silenciar al jugar" => "\u{e74f}",
        "Tema de las webs" => "\u{e706}",
        "Animaciones" => "\u{e916}",
        "Reloj y fecha" => "\u{e823}",
        "Protección contra rastreo" => "\u{ea18}",
        "Preferir HTTPS" => "\u{e72e}",
        "Limpiar enlaces" => "\u{e71b}",
        "Pedir que no me sigan" => "\u{e8f8}",
        "Ocultar IP en WebRTC" => "\u{e968}",
        "Borrar cookies y caché…" => "\u{e74d}",
        "Borrar historial al cerrar" => "\u{e7e8}",
        _ => "",
    }
}
/// Nombre, icono y resumen de cada sección, en el orden de `rows`.
pub const SECTIONS: [(&str, &str, &str); 7] = [
    ("Navegador", "\u{e774}", "Buscador, favoritos y pestaña privada"),
    ("Pestañas", "\u{e7c4}", "Qué hacen cuando no las miras"),
    ("YouTube", "\u{e714}", "Menos distracciones y menos consumo"),
    ("Juego", "\u{e7fc}", "Recursos para lo que estás jugando"),
    ("Aspecto", "\u{e790}", "Tema, idioma y barra"),
    ("Privacidad y datos", "\u{e72e}", "Lo que se guarda y lo que se bloquea"),
    ("Información", "\u{e946}", "Versión, consumo y ayuda"),
];
/// Alto de una fila.
pub const STEP: i32 = 54;
/// Sitio y color del marcador, también a medio camino entre dos secciones.
pub fn rail(at: f32) -> (f32, u32) {
    let last = TINTS.len() - 1;
    let at = at.clamp(0., last as f32);
    let n = at as usize;
    let color = design::mix(TINTS[n], TINTS[(n + 1).min(last)], (at.fract() * 100.) as u32);
    (at, design::mix(color, 0x000000, 14))
}
/// Color de cada sección, en el mismo orden.
const TINTS: [u32; 7] = [0x3d8bff, 0x8f6bff, 0xf0364a, 0x23b26d, 0xe0559b, 0xe08a1e, 0x1fa3b8];
/// Explicación corta bajo el nombre de cada ajuste.
fn about(name: &str) -> &'static str {
    match name {
        "Nueva pestaña privada" => "No deja historial ni cookies",
        "Reabrir pestaña cerrada" => "Recupera la última de esta sesión",
        "Tamaño de la página" => "Cada web recuerda el suyo",
        "Preferir HTTPS" => "Conexión cifrada si la web la tiene",
        "Limpiar enlaces" => "Quita los códigos de seguimiento",
        "Pedir que no me sigan" => "Avisa a las webs con la señal GPC",
        "Ocultar IP en WebRTC" => "Útil con VPN. Al reiniciar RIFT",
        "Guardar contraseñas" => "Pregunta antes y las cifra Windows",
        "Borrar contraseñas…" => "Todas las guardadas en RIFT",
        "Buscador" => "Se usa al escribir en la barra",
        "Importar favoritos" => "Desde Chrome, Edge, Brave y otros",
        "Navegador predeterminado" => "Abre en RIFT los enlaces de Windows",
        "Suspender inactivas" => "Pausa las que no usas",
        "Hibernar solas" => "Libera casi toda su memoria",
        "Restaurar al abrir" => "Vuelve a cargar la última sesión",
        "Proteger esta pestaña" => "Nunca se suspende ni se hiberna",
        "Hibernar ahora" => "Libera la memoria de las demás",
        "Grupos de Vault" => "Guarda y recupera grupos de pestañas",
        "Ver todas" => "Lista de pestañas abiertas",
        "Eco: ocultar extras" => "Quita comentarios y recomendaciones",
        "Ultra Eco: máx. 720p" => "Baja la calidad para gastar menos",
        "Devolver el vídeo" => "Cierra la ventana flotante",
        "Ghost · Ctrl+Alt+G" => "Los clics atraviesan el vídeo",
        "Flotar el vídeo" => "Lo separa en una ventana pequeña",
        "Modo Gaming" => "Suspende las pestañas ocultas",
        "Detectar juegos" => "Activa Gaming al abrir un juego",
        "Ventana siempre encima" => "RIFT queda por delante de todo",
        "RIFT Boost" => "Libera memoria y minimiza RIFT",
        "Tema y personalización" => "Colores, fondos y reloj",
        "Idioma" => "Cambia al momento",
        "Vista previa de pestañas" => "Al pasar el ratón por encima",
        "Consumo en la barra" => "Muestra RAM y CPU arriba",
        "Bloquear anuncios" => "Corta anuncios y rastreadores",
        "Mis dominios bloqueados" => "Tu propia lista, uno por línea",
        "Solicitudes bloqueadas" => "Desde que abriste RIFT",
        "Guardar historial" => "Solo en este equipo",
        "Historial" => "Páginas visitadas",
        "Favoritos" => "Páginas guardadas",
        "Descargas" => "Los últimos 50 archivos",
        "Borrar historial…" => "No se puede deshacer",
        "Rendimiento" => "Gráficas de memoria y procesador",
        "Suma de procesos" => "Incluye memoria compartida",
        "Actualizar solo" => "Busca versiones nuevas cada 3 horas",
        "Versión" => "La que estás usando",
        "Atajos y ayuda" => "Todas las teclas de RIFT",
        "Instalar RIFT" => "Accesos directos y desinstalador",
        "Sugerencias locales" => "Según tu historial y favoritos",
        "Carpeta de descargas" => "Dónde se guardan los archivos",
        "Preguntar al cerrar" => "Si hay varias pestañas abiertas",
        "Silenciar al jugar" => "El vídeo flotante sigue sonando",
        "Tema de las webs" => "Para las que tienen modo oscuro",
        "Animaciones" => "Quítalas para gastar algo menos",
        "Reloj y fecha" => "En la página de inicio",
        "Protección contra rastreo" => "Con Estricta puede fallar alguna web",
        "Borrar cookies y caché…" => "Cierra tu sesión en todas las webs",
        "Borrar historial al cerrar" => "Cada vez que cierres RIFT",
        _ => "",
    }
}
fn minutes(n: usize) -> String {
    if n == 0 {
        "No".into()
    } else {
        format!("{n} min")
    }
}
impl App {
    fn rows(&self) -> Vec<Row> {
        let t = &self.tabs[self.active];
        let mut rows: Vec<Row> = vec![];
        let mut add = |name: &str, side, action| rows.push((name.to_owned(), side, action, glyph(name)));
        let on = |k| Some(Side::Switch(self.on(k)));
        let value = |s: String| Some(Side::Value(s));
        let open = || Some(Side::Value("›".into()));

        add("Navegador", None, NoneOp);
        add("Nueva pestaña privada", open(), NewPrivate);
        add("Reabrir pestaña cerrada", open(), Reopen);
        add("Buscador", value(seek::name().into()), Engines);
        let zoom = t.view.as_ref().map_or(100, |v| unsafe { engine::zoom(v) });
        add("Tamaño de la página", value(format!("{zoom} %")), if t.view.is_some() { ZoomMenu } else { NoneOp });
        add("Sugerencias locales", Some(Side::Switch(!self.on("no_suggest"))), Toggle("no_suggest"));
        let folder = self.config["folder"].as_str().and_then(|f| f.trim_end_matches('\\').rsplit('\\').next());
        add("Carpeta de descargas", value(folder.unwrap_or("›").into()), DownPlace);
        add("Importar favoritos", open(), ImportMenu);
        let first = unsafe { system::is_default() };
        add(
            "Navegador predeterminado",
            value(if first { "Sí" } else { "›" }.into()),
            MakeDefault,
        );

        add("Pestañas", None, NoneOp);
        let idle = self.num("idle");
        add(
            "Suspender inactivas",
            value(minutes(idle)),
            Set("idle", next(&[0, 1, 5, 15], idle)),
        );
        let hib = self.num("hib");
        add(
            "Hibernar solas",
            value(minutes(hib)),
            Set("hib", next(&[0, 30, 60], hib)),
        );
        add("Restaurar al abrir", on("restore"), Toggle("restore"));
        add(
            "Proteger esta pestaña",
            Some(Side::Switch(t.protected)),
            Protect,
        );
        add("Preguntar al cerrar", on("ask_close"), Toggle("ask_close"));
        add("Hibernar ahora", open(), Hibernate);
        add("Grupos de Vault", open(), Vault);
        add("Ver todas", open(), AllTabs);

        add("YouTube", None, NoneOp);
        add(
            "Eco: ocultar extras",
            Some(Side::Switch(!self.on("full_video"))),
            Toggle("full_video"),
        );
        add("Ultra Eco: máx. 720p", on("ultra"), Toggle("ultra"));
        if self.mini.is_some() {
            add("Devolver el vídeo", open(), Dock);
            add(
                "Ghost · Ctrl+Alt+G",
                Some(Side::Switch(mini::ghost())),
                Ghost,
            );
        } else if engine::watch(&t.url) {
            add("Flotar el vídeo", open(), Float);
        }

        add("Juego", None, NoneOp);
        add("Modo Gaming", Some(Side::Switch(self.gaming())), Game);
        add("Detectar juegos", on("auto"), Toggle("auto"));
        add(
            "Ventana siempre encima",
            Some(Side::Switch(self.pinned)),
            Pin,
        );
        add("Silenciar al jugar", on("hush"), Toggle("hush"));
        add("RIFT Boost", open(), Boost);

        add("Aspecto", None, NoneOp);
        add("Tema y personalización", open(), Panel(2));
        let choice = self.num("lang");
        let name = match choice.checked_sub(1).and_then(|n| lang::ALL.get(n)) {
            Some(l) => l.0,
            None => "Automático",
        };
        add("Idioma", value(name.into()), Languages);
        add("Vista previa de pestañas", Some(Side::Switch(!self.on("no_peek"))), Toggle("no_peek"));
        add("Consumo en la barra", on("meter"), Toggle("meter"));
        add("Reloj y fecha", Some(Side::Switch(!self.on("no_clock"))), Toggle("no_clock"));
        add("Animaciones", Some(Side::Switch(!self.on("no_anim"))), Toggle("no_anim"));
        let scheme = self.num("scheme").min(2);
        add(
            "Tema de las webs",
            value(["Automático", "Claro", "Oscuro"][scheme].into()),
            Set("scheme", next(&[0, 1, 2], scheme)),
        );

        add("Privacidad y datos", None, NoneOp);
        add("Bloquear anuncios", on("ads"), Toggle("ads"));
        add("Mis dominios bloqueados", open(), OwnList);
        add(
            "Solicitudes bloqueadas",
            value(self.filter.count.get().to_string()),
            NoneOp,
        );
        let track = self.num("track").min(1);
        add(
            "Protección contra rastreo",
            value(["Normal", "Estricta"][track].into()),
            Set("track", next(&[0, 1], track)),
        );
        for (name, key) in [
            ("Preferir HTTPS", "no_https"),
            ("Limpiar enlaces", "no_clean"),
            ("Pedir que no me sigan", "no_gpc"),
            ("Ocultar IP en WebRTC", "no_rtc"),
        ] {
            add(name, Some(Side::Switch(!self.on(key))), Toggle(key));
        }
        add("Borrar cookies y caché…", open(), ForgetSites);
        add("Guardar contraseñas", Some(Side::Switch(!self.on("no_pass"))), Toggle("no_pass"));
        add("Borrar contraseñas…", open(), ForgetPasswords);
        add("Guardar historial", on("record"), Toggle("record"));
        add("Historial", open(), Library(false));
        add("Favoritos", open(), Library(true));
        add("Descargas", open(), Downloads);
        add("Borrar historial al cerrar", on("wipe"), Toggle("wipe"));
        add("Borrar historial…", open(), Clear);

        add("Información", None, NoneOp);
        add("Rendimiento", open(), Panel(1));
        add(
            "Suma de procesos",
            value(format!("{} MiB", self.meter.ws >> 20)),
            NoneOp,
        );
        add(
            "Actualizar solo",
            Some(Side::Switch(!self.on("no_update"))),
            Toggle("no_update"),
        );
        add(
            "Versión",
            value(match &self.ready {
                Some((v, _)) => lang::fill("{} al reiniciar", &[v]),
                None => env!("CARGO_PKG_VERSION").into(),
            }),
            NoneOp,
        );
        let done = install::here();
        add(
            "Instalar RIFT",
            value(if done { "Sí" } else { "›" }.into()),
            Install,
        );
        add("Atajos y ayuda", open(), Help);
        rows
    }
    pub fn settings_rows(
        &self,
        s: &mut Scene,
        x: i32,
        width: i32,
        h: i32,
        tile: u32,
    ) {
        const RAIL: i32 = 54;
        let now = self.section.get().min(SECTIONS.len() - 1);
        let top = BAR + 58;
        // Un solo marcador que viaja de una sección a otra, debajo de los iconos.
        let rail = rect(x - 11, top, 50, SECTIONS.len() as i32 * 50 - 6);
        s.add(rail, "", 13, 0, 0, NoneOp);
        s.look(|l| l.rail = true);
        s.rail = Some(rail);
        s.section = now;
        for (n, (_, icon, _)) in SECTIONS.iter().enumerate() {
            let on = n == now;
            let r = rect(x - 6, top + n as i32 * 50, 44, 44);
            let fg = if on { 0xffffff } else { design::mix(TINTS[n], 0xffffff, 48) };
            s.add(r, *icon, 17, fg, 0, Section(n));
        }
        let (x, width) = (x + RAIL, width - RAIL);
        let (name, icon, text) = SECTIONS[now];
        let tint = TINTS[now];
        s.add(rect(x, top, width, 66), name, -17, 0xffffff, design::mix(tile, tint, 46), NoneOp);
        s.look(|l| {
            l.tint = Some(tint);
            l.icon = icon;
            l.detail = Some(tr(text));
            l.banner = true;
        });
        let rows: Vec<Row> = self
            .rows()
            .split(|r| r.1.is_none())
            .filter(|part| !part.is_empty())
            .nth(now)
            .unwrap_or_default()
            .to_vec();
        let top = top + 76;
        let count = rows.len();
        // Abajo queda siempre a la vista qué RIFT es este.
        let foot = h >= 560;
        let floor = if foot { h - 74 } else { h - 10 };
        let fit = (((floor - top) / STEP).max(1) as usize).min(count);
        // Al cambiar de tamaño, la posición no puede quedar más allá del final.
        let first = self.scroll.get().min(count - fit);
        self.scroll.set(first);
        (s.room, s.step) = (count - fit, STEP);
        // Una tarjeta fija y, dentro, todas las filas: así se ven pasar al desplazarlas.
        let list = rect(x, top, width, fit as i32 * STEP);
        s.add(list, "", 14, 0xf5f5fa, tile, NoneOp);
        s.look(|l| l.joined = Some((true, true)));
        s.list = Some(list);
        for (n, (name, side, action, icon)) in rows.into_iter().enumerate() {
            let text = tr(about(&name));
            s.rows.insert(s.labels.len(), side);
            s.add(rect(x, top + (n as i32 - first as i32) * STEP, width, STEP), name, 14, 0xf5f5fa, 0, action);
            s.look(|l| {
                l.icon = icon;
                l.tint = Some(tint);
                l.detail = Some(text);
                l.flow = true;
                l.more = n + 1 < count;
            });
        }
        if foot {
            let version = env!("CARGO_PKG_VERSION");
            let (text, value) = match &self.ready {
                Some((v, _)) => (lang::fill("{} al reiniciar", &[v]), "\u{203a}"),
                None => (tr("La que estás usando"), ""),
            };
            if !value.is_empty() {
                s.rows.insert(s.labels.len(), Some(Side::Value(value.into())));
            }
            s.add(rect(x, h - 64, width, STEP), format!("RIFT {version}"), -14, 0xf5f5fa, tile, Section(SECTIONS.len() - 1));
            s.look(|l| {
                l.icon = "\u{e895}";
                l.tint = Some(TINTS[6]);
                l.detail = Some(text);
                l.joined = Some((true, true));
            });
        }
        if fit < count {
            // Barra fina: un clic por encima o por debajo avanza una página.
            let all = fit as i32 * STEP;
            let size = (all * fit as i32 / count as i32).max(40);
            let at = top + (all - size) * first as i32 / (count - fit) as i32;
            let left = x + width + 1;
            let page = fit as i32 - 1;
            s.add(rect(left, top, 14, at - top), "", 13, 0, 0, Scroll(-page));
            s.add(rect(left, at + size, 14, top + all - at - size), "", 13, 0, 0, Scroll(page));
            s.add(rect(left + 5, at, 4, size), "", 13, 0, 0x62626c, NoneOp);
            s.look(|l| l.thumbed = (all - size) as f32 / ((count - fit) as i32 * STEP) as f32);
        }
    }
}
#[test]
fn every_setting_is_explained() {
    let source = include_str!("settings.rs").split("#[test]").next().unwrap();
    for (n, part) in source.split("add(").enumerate().skip(1) {
        let Some(name) = part.trim_start().strip_prefix('"').and_then(|p| p.split('"').next()) else {
            continue;
        };
        let title = SECTIONS.iter().any(|s| s.0 == name);
        assert!(title || !about(name).is_empty() && !glyph(name).is_empty(), "{n} {name}");
    }
}
#[test]
fn values_cycle() {
    assert_eq!(next(&[0, 30, 60], 0), 30);
    assert_eq!(next(&[0, 30, 60], 60), 0);
    assert_eq!(next(&[0, 1], 3), 0);
}
