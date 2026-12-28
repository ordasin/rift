//! Panel lateral de ajustes, dibujado con la misma escena que el resto de la interfaz.
use super::*;

/// Contenido del lado derecho de una fila.
#[derive(Clone)]
pub enum Side {
    Switch(bool),
    Value(String),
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
        "Fondo del inicio" => "\u{eb9f}",
        "Consumo en la barra" | "Rendimiento" => "\u{e9d9}",
        "Bloquear anuncios" | "Solicitudes bloqueadas" => "\u{ece4}",
        "Mis dominios bloqueados" => "\u{e70f}",
        "Guardar historial" | "Historial" => "\u{e81c}",
        "Favoritos" => "\u{e734}",
        "Descargas" => "\u{e896}",
        "Borrar historial…" => "\u{e74d}",
        "Suma de procesos" => "\u{e950}",
        "Atajos y ayuda" => "\u{e765}",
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
        add("RIFT Boost", open(), Boost);

        add("Aspecto", None, NoneOp);
        add("Tema y personalización", open(), Panel(2));
        let wall = self.num("wall");
        let own = self.root.join("fondo.png").exists();
        add(
            "Fondo del inicio",
            value(["Tema", "Negro", "fondo.png", "Imagen"][wall.min(3)].into()),
            Set("wall", next(if own { &[0, 1, 2] } else { &[0, 1] }, wall)),
        );
        let choice = self.num("lang");
        let name = match choice.checked_sub(1).and_then(|n| lang::ALL.get(n)) {
            Some(l) => l.0,
            None => "Automático",
        };
        add("Idioma", value(name.into()), Languages);
        add("Consumo en la barra", on("meter"), Toggle("meter"));

        add("Privacidad y datos", None, NoneOp);
        add("Bloquear anuncios", on("ads"), Toggle("ads"));
        add("Mis dominios bloqueados", open(), OwnList);
        add(
            "Solicitudes bloqueadas",
            value(self.filter.count.get().to_string()),
            NoneOp,
        );
        add("Guardar historial", on("record"), Toggle("record"));
        add("Historial", open(), Library(false));
        add("Favoritos", open(), Library(true));
        add("Descargas", open(), Downloads);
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
        add("Atajos y ayuda", open(), Help);
        rows
    }
    pub fn settings_rows(
        &self,
        s: &mut Scene,
        x: i32,
        width: i32,
        h: i32,
        accent: u32,
        tile: u32,
    ) {
        const STEP: i32 = 37;
        let rows = self.rows();
        let top = BAR + 54;
        let count = rows.len();
        let fit = (((h - top - 10) / STEP).max(1) as usize).min(count);
        // Al cambiar de tamaño, la posición no puede quedar más allá del final.
        let first = self.scroll.get().min(count - fit);
        self.scroll.set(first);
        let header: Vec<bool> = rows.iter().map(|r| r.1.is_none()).collect();
        for (n, (name, side, action, icon)) in rows.into_iter().enumerate().skip(first).take(fit) {
            let y = top + (n - first) as i32 * STEP;
            s.rows.insert(s.labels.len(), side);
            s.add(
                rect(x, y, width, STEP),
                name,
                if header[n] { -14 } else { 14 },
                if header[n] { accent } else { 0xf5f5fa },
                if header[n] { 0 } else { tile },
                action,
            );
            if !header[n] {
                // Las filas de una sección forman una sola tarjeta.
                let begins = n == first || header[n - 1];
                let ends = n + 1 == first + fit || header[n + 1];
                s.look(|l| {
                    l.icon = icon;
                    l.joined = Some((begins, ends));
                });
            }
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
        }
    }
}
#[test]
fn values_cycle() {
    assert_eq!(next(&[0, 30, 60], 0), 30);
    assert_eq!(next(&[0, 30, 60], 60), 0);
    assert_eq!(next(&[0, 1], 3), 0);
}
