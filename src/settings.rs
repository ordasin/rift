//! Panel lateral de ajustes, dibujado con la misma escena que el resto de la interfaz.
use super::*;

/// Contenido del lado derecho de una fila.
#[derive(Clone)]
pub enum Side {
    Switch(bool),
    Value(String),
}
type Row = (String, Option<Side>, Action);

fn next(values: &[usize], now: usize) -> usize {
    let n = values.iter().position(|v| *v == now).map_or(0, |n| n + 1);
    values[n % values.len()]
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
        let mut add = |name: &str, side, action| rows.push((name.to_owned(), side, action));
        let on = |k| Some(Side::Switch(self.on(k)));
        let value = |s: String| Some(Side::Value(s));
        let open = || Some(Side::Value("›".into()));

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
        add("Consumo en la barra", on("meter"), Toggle("meter"));

        add("Privacidad y datos", None, NoneOp);
        add("Bloquear anuncios", on("ads"), Toggle("ads"));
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
        let mut fit = ((h - top - 10) / STEP).max(1) as usize;
        let more = rows.len() > fit;
        if more {
            fit = ((h - top - 52) / STEP).max(1) as usize;
        }
        // Al cambiar de tamaño, la posición no puede quedar más allá del final.
        let first = self.scroll.get().min(rows.len().saturating_sub(fit));
        self.scroll.set(first);
        let count = rows.len();
        for (n, (name, side, action)) in rows.into_iter().skip(first).take(fit).enumerate() {
            let y = top + n as i32 * STEP;
            let header = side.is_none();
            s.rows.insert(s.labels.len(), side);
            s.add(
                rect(x, y, width, 33),
                name,
                if header { -15 } else { 14 },
                if header { accent } else { 0xf5f5fa },
                if header { 0 } else { tile },
                action,
            );
        }
        if more {
            let half = (width - 6) / 2;
            for (n, (label, enabled, step)) in [
                ("▲", first > 0, -(fit as i32)),
                ("▼", first + fit < count, fit as i32),
            ]
            .into_iter()
            .enumerate()
            {
                s.add(
                    rect(x + n as i32 * (half + 6), h - 44, half, 32),
                    label,
                    13,
                    if enabled { 0xf5f5fa } else { 0x707078 },
                    tile,
                    if enabled { Scroll(step) } else { NoneOp },
                );
            }
        }
    }
}
#[test]
fn values_cycle() {
    assert_eq!(next(&[0, 30, 60], 0), 30);
    assert_eq!(next(&[0, 30, 60], 60), 0);
    assert_eq!(next(&[0, 1], 3), 0);
}
