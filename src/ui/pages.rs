use super::*;
use crate::{cleanup::Category, journal::Stamp};

impl View<'_> {
    pub(super) fn processes(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let c = self.c;
        let w = self.w;
        let end = X + w;
        let (icon, title, desc) = (
            PULSE,
            "Deja más recursos para lo que estás haciendo",
            "Prioriza un juego abierto o pon en segundo plano las apps que no estás usando.",
        );
        let current = s.game();
        c.panel(rect(X, TOP, w, 92.));
        c.fill(rect(X + 21., TOP + 22., 48., 48.), 13., colors.active);
        c.icon(X + 45., TOP + 46., icon, 23, colors.accent);
        if let Some(g) = current {
            c.text(
                rect(X + 86., TOP + 12., w - 260., 32.),
                &format!("Modo juego activo · {}", g.app.display_name()),
                18,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(X + 86., TOP + 44., w - 260., 42.),
                "Tu juego tendrá preferencia hasta que desactives el modo o cierres AdolfCleanner.",
                14,
                colors.sub,
                Wrap,
                Left,
            );
            self.button(
                rect(end - 148., TOP + 25., 126., 42.),
                "Desactivar",
                Secondary,
                Command::Undo(g.app.id),
            );
        } else {
            c.text(
                rect(X + 86., TOP + 12., w - 106., 34.),
                title,
                18,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(X + 86., TOP + 45., w - 106., 30.),
                desc,
                14,
                colors.sub,
                Normal,
                Left,
            );
        }
        c.panel(rect(X, 194., w, c.h - 220.));
        for (x, width, label) in [
            (X + 20., w - 500., "APLICACIÓN"),
            (end - 474., 65., "CPU"),
            (end - 402., 90., "MEMORIA"),
            (end - 302., 150., "PRIORIDAD"),
        ] {
            c.text(
                rect(x, 199., width, 31.),
                label,
                11,
                colors.muted,
                Bold,
                Left,
            );
        }
        if s.apps.is_empty() {
            c.icon(X + w / 2., 340., icon, 28, colors.sub);
            c.text(
                rect(X + 16., 365., w - 32., 45.),
                "Abre una aplicación y actualiza la lista.",
                17,
                colors.text,
                Bold,
                Center,
            );
        }
        for (i, app) in s.apps.iter().skip(s.offset).take(s.rows).enumerate() {
            let y = 232. + i as f32 * 60.;
            c.line(X + 20., y, end - 20., y, colors.line, 1.);
            self.app_icon(X + 20., y + 30., &app.name, &app.path);
            c.plain(
                rect(X + 60., y, w - 548., 60.),
                &app.display_name(),
                14,
                colors.text,
                Bold,
                Left,
            );
            c.text(
                rect(end - 474., y, 69., 60.),
                &app.usage(),
                14,
                colors.sub,
                Normal,
                Left,
            );
            let ram = if app.ram > 0 {
                size(app.ram)
            } else {
                "—".to_string()
            };
            c.text(
                rect(end - 402., y, 93., 60.),
                &ram,
                14,
                colors.sub,
                Normal,
                Left,
            );
            let changed = s.changes.iter().find(|v| v.app.id == app.id);
            c.text(
                rect(end - 302., y, 143., 60.),
                app.level(),
                13,
                if changed.is_some() {
                    colors.accent
                } else {
                    colors.sub
                },
                Normal,
                Left,
            );
            let r = rect(end - 154., y + 13., 134., 34.);
            if changed.is_some() {
                self.button(r, "Restaurar", Secondary, Command::Undo(app.id));
            } else if !app.normal() || (app.game && current.is_some()) {
                c.text(r, "Sin ajustes", 13, colors.muted, Normal, Center);
            } else if app.game {
                // Los juegos se priorizan; el resto puede ir a segundo plano.
                self.button(r, "Priorizar", Soft, Command::Adjust(app.id, Mode::Game));
            } else {
                self.button(
                    r,
                    "Segundo plano",
                    Secondary,
                    Command::Adjust(app.id, Mode::Background),
                );
            }
        }
        self.pagination(c.h - 69.);
        c.text(
            rect(X + 150., c.h - 69., w - 270., 34.),
            "El consumo corresponde a la ventana principal de cada app.",
            12,
            colors.muted,
            Normal,
            Center,
        );
    }

    pub(super) fn clean(&mut self) {
        let colors = self.c.colors;
        let s = self.state;
        let c = self.c;
        let w = self.w;
        let end = X + w;
        let y = TOP;
        self.clean_tabs();
        if !s.busy() && s.total() > 0 {
            self.button(
                rect(end - 342., y, 154., 40.),
                "Volver a analizar",
                Secondary,
                Command::Scan(s.saved),
            );
        } else if !s.busy() {
            self.action(
                rect(end - 179., y, 179., 40.),
                if s.report.is_some() {
                    "Volver a analizar"
                } else {
                    "Analizar ahora"
                },
                SEARCH,
                Command::Scan(s.saved),
            );
        }
        if s.report.is_none() {
            c.panel(rect(X, y + 58., w, c.h - y - 86.));
            let cy = (c.h + y + 50.) / 2. - 100.;
            c.fill(
                rect(X + w / 2. - 35., cy - 35., 70., 70.),
                19.,
                colors.active,
            );
            c.icon(
                X + w / 2.,
                cy,
                if s.busy() { CLOCK } else { CLEAN },
                30,
                colors.accent,
            );
            let (heading, detail) = if s.mutating {
                (
                    "Aplicando tu selección…",
                    "Te avisaremos cuando termine. Puedes seguir usando AdolfCleanner.",
                )
            } else if s.busy() {
                (
                    "Analizando archivos…",
                    "Puedes cambiar de sección. El análisis solo lee información de los archivos.",
                )
            } else {
                (
                    "Encuentra espacio para tus juegos",
                    "Busca archivos temporales e informes de error de más de una semana y descargas grandes que llevan un mes sin cambios.",
                )
            };
            c.text(
                rect(X + 40., cy + 53., w - 80., 42.),
                heading,
                23,
                colors.text,
                Bold,
                Center,
            );
            c.text(
                rect(X + (w - 540.) / 2., cy + 101., 540., 72.),
                detail,
                15,
                colors.sub,
                Wrap,
                Center,
            );
            if !s.busy() {
                c.text(
                    rect(X + 24., cy + 190., w - 48., 32.),
                    "Nada se mueve ni se elimina sin que lo confirmes.",
                    14,
                    colors.accent,
                    Bold,
                    Center,
                );
            }
            return;
        }
        let Some(report) = &s.report else {
            return;
        };
        let bytes = report.items.iter().map(|i| i.bytes()).sum();
        let status = if report.limited {
            " · Análisis parcial"
        } else if report.skipped > 0 {
            " · Algunos archivos se omitieron"
        } else {
            ""
        };
        let noun = if s.total() == 1 {
            "archivo"
        } else {
            "archivos"
        };
        let text = format!("{} en {} {noun}{status}", size(bytes), s.total());
        c.text(
            rect(X + 2., 135., w - 4., 32.),
            &text,
            14,
            colors.sub,
            Normal,
            Left,
        );
        if s.total() > 0 {
            self.button(
                rect(end - 176., y, 176., 40.),
                if s.all_selected() {
                    "Desmarcar todo"
                } else {
                    "Seleccionar todo"
                },
                if s.all_selected() { Secondary } else { Primary },
                Command::SelectAll,
            );
        }
        c.panel(rect(X, 175., w, c.h - 270.));
        for (x, width, label) in [
            (X + 54., w - 467., "ARCHIVO"),
            (end - 401., 139., "TIPO"),
            (end - 244., 108., "ANTIGÜEDAD"),
            (end - 130., 85., "TAMAÑO"),
        ] {
            c.text(
                rect(x, 178., width, 30.),
                label,
                11,
                colors.muted,
                Bold,
                Left,
            );
        }
        if s.total() == 0 {
            let msg = if s.saved {
                "No hay archivos en resguardo."
            } else {
                "No se encontraron archivos que cumplan los criterios."
            };
            c.text(
                rect(X + 20., 247., w - 40., 105.),
                msg,
                17,
                colors.text,
                Bold,
                Center,
            );
        }
        for (i, item) in s.items().iter().enumerate().skip(s.offset).take(s.rows) {
            let y = 211. + (i - s.offset) as f32 * 54.;
            let selected = s.selected.contains(&i);
            let r = rect(X + 6., y + 1., w - 60., 52.);
            let hot = self.target(r, Command::Toggle(i));
            let on = c
                .motion
                .ease(("pick", r.y.to_bits()), selected as u8 as f32, QUICK);
            c.tint(r, 8., colors.dim, self.glow(r, hot) * (1. - on));
            c.tint(r, 8., colors.active, on);
            c.line(X + 18., y, end - 18., y, colors.line, 1.);
            let cb = rect(X + 20., y + 18., 18., 18.);
            if selected {
                c.fill(cb, 5., colors.accent);
                c.icon(cb.x + 9., cb.y + 9., CHECK, 12, colors.on_accent);
            } else {
                c.stroke(cb, 5., colors.control, 1.4);
            }
            c.plain(
                rect(X + 54., y, w - 473., 54.),
                &item.name(),
                14,
                colors.text,
                Bold,
                Left,
            );
            let tag = if item.category() == Category::Download {
                colors.orange
            } else {
                colors.sub
            };
            c.text(
                rect(end - 401., y, 146., 54.),
                item.category().title(),
                13,
                tag,
                Normal,
                Left,
            );
            c.text(
                rect(end - 244., y, 107., 54.),
                &format!("{} días", item.days),
                13,
                colors.sub,
                Normal,
                Left,
            );
            c.text(
                rect(end - 130., y, 79., 54.),
                &size(item.bytes()),
                14,
                colors.text,
                Normal,
                Left,
            );
            let info = rect(end - 50., y + 7., 38., 40.);
            let hover = self.target(info, Command::Inspect(i));
            c.icon(
                end - 31.,
                y + 27.,
                INFO,
                17,
                if hover { colors.accent } else { colors.muted },
            );
        }
        self.pagination(c.h - 140.);
        if s.items()
            .iter()
            .any(|f| f.category() == Category::Temporary)
        {
            self.button(
                rect(X + (w - 272.) / 2., c.h - 140., 272., 34.),
                "Seleccionar solo temporales",
                Ghost,
                Command::Temporaries,
            );
        }
        let y = c.h - 76.;
        if s.selected.is_empty() {
            let hint = if s.saved {
                "Restaurar devuelve cada archivo a su ubicación original. No se sobrescriben archivos."
            } else {
                "Seleccionar todo incluye todas las páginas. Pulsa el icono de información para ver cada archivo."
            };
            c.icon(X + 12., y + 20., INFO, 17, colors.accent);
            c.text(
                rect(X + 32., y, w - 35., 42.),
                hint,
                14,
                colors.sub,
                Wrap,
                Left,
            );
        } else {
            let downloads = s.downloads_selected();
            let summary = if s.selected.len() == 1 {
                format!("1 archivo · {}", size(s.sum()))
            } else {
                format!("{} archivos · {}", s.selected.len(), size(s.sum()))
            };
            c.text(
                rect(X, y, w - 305., if downloads > 0 { 22. } else { 43. }),
                &summary,
                15,
                colors.text,
                Bold,
                Left,
            );
            if downloads > 0 {
                c.text(
                    rect(X, y + 22., w - 305., 23.),
                    &format!("Incluye {downloads} de tu carpeta Descargas"),
                    14,
                    colors.orange,
                    Bold,
                    Left,
                );
            }
            let action = if s.saved {
                Action::Restore
            } else {
                Action::Save
            };
            self.button(
                rect(end - 280., y, 142., 43.),
                action.label(),
                Secondary,
                Command::Ask(action),
            );
            self.button(
                rect(end - 125., y, 125., 43.),
                if s.all_selected() {
                    "Eliminar todo"
                } else {
                    "Eliminar"
                },
                Danger,
                Command::Ask(Action::Remove),
            );
        }
    }
    pub(super) fn history(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        c.text(
            rect(X, TOP - 9., self.w - 262., 35.),
            "Lo que ha hecho la app, también otros días. Se guarda solo en tu PC.",
            15,
            colors.sub,
            Wrap,
            Left,
        );
        if !s.journal.is_empty() {
            let clear = rect(X + self.w - 250., TOP - 9., 36., 36.);
            self.icon_button(clear, UNINSTALL, Command::ClearHistory);
        }
        self.action(
            rect(X + self.w - 206., TOP - 9., 206., 36.),
            "Copiar diagnóstico",
            FILE,
            Command::CopyDiagnostic,
        );
        c.panel(rect(X, 133., self.w, c.h - 161.));
        if s.journal.is_empty() {
            if s.prefs.mascot {
                c.adi_still(X + self.w / 2., 322., 1.2, crate::mascot::Mood::Calm);
            }
            c.text(
                rect(X, if s.prefs.mascot { 318. } else { 211. }, self.w, 80.),
                "Aún no hay actividad.",
                17,
                colors.sub,
                Normal,
                Center,
            );
        }
        let today = Stamp::now();
        for (i, entry) in s.journal.iter().skip(s.offset).take(s.rows).enumerate() {
            let y = 147. + i as f32 * 55.;
            if i > 0 {
                c.line(X + 22., y, X + self.w - 22., y, colors.line, 1.);
            }
            c.dot(X + 26., y + 28., 3.5, colors.accent);
            // Lo de hoy lleva solo la hora. Lo demás, también el día.
            let day = entry.when.day(today);
            let time = if day.is_some() {
                rect(X + 46., y + 8., 118., 21.)
            } else {
                rect(X + 46., y, 118., 55.)
            };
            c.plain(time, &entry.when.time(), 14, colors.sub, Normal, Left);
            if let Some(day) = day {
                let below = rect(X + 46., y + 27., 118., 19.);
                c.plain(below, &day, 12, colors.muted, Normal, Left);
            }
            c.text(
                rect(X + 170., y, self.w - 193., 55.),
                &entry.text,
                14,
                colors.text,
                Wrap,
                Left,
            );
        }
        self.pagination(c.h - 71.);
    }
    pub(super) fn settings(&mut self) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        let w = self.w;
        let end = X + w;
        let rows = [
            (
                "Lecturas en tiempo real",
                "Cada cuánto se leen la CPU, la memoria, la GPU y el disco.",
            ),
            (
                "Pausar al minimizar",
                "Suspende las lecturas para reducir el consumo de AdolfCleanner.",
            ),
            ("Idioma", "Elige un idioma o añade el tuyo."),
            (
                "Iniciar con Windows",
                "Se abre en la bandeja al iniciar sesión, sin mostrar la ventana.",
            ),
            (
                "Perfil FPS automático",
                "Prioriza el juego al abrirlo y lo restaura al cerrarlo. Sigue en la bandeja.",
            ),
            (
                "Mascota",
                "Adi te acompaña en Resumen y avisa si algo necesita atención.",
            ),
            (
                concat!("Versión ", env!("CARGO_PKG_VERSION")),
                "Compara este número con el de la página de descarga.",
            ),
        ];
        let promises = [
            "Los análisis son locales. AdolfCleanner no envía tus archivos ni tus métricas a internet.",
            "La prioridad de las aplicaciones se restaura al cerrar AdolfCleanner normalmente.",
            "El resguardo mueve archivos dentro del mismo disco. Solo el borrado libera espacio.",
        ];
        let privacy = 64. + promises.len() as f32 * 32.;
        // En una ventana baja las filas se juntan un poco para que quepa todo.
        let row = ((c.h - TOP - privacy - 40.) / rows.len() as f32).min(61.);
        let middle = |i: usize| TOP + (i as f32 + 0.5) * row;
        c.panel(rect(X, TOP, w, row * rows.len() as f32));
        for (i, (title, desc)) in rows.iter().enumerate() {
            let y = middle(i);
            if i > 0 {
                let edge = y - row / 2.;
                c.line(X + 24., edge, end - 24., edge, colors.line, 1.);
            }
            c.text(
                rect(X + 24., y - 24.5, w - 283., 28.),
                title,
                16,
                colors.text,
                Bold,
                Left,
            );
            // Los botones ocupan más que los interruptores.
            let taken = if matches!(i, 0 | 2 | 6) { 283. } else { 198. };
            c.text(
                rect(X + 24., y + 0.5, w - taken, 24.),
                desc,
                13,
                colors.sub,
                Normal,
                Left,
            );
        }
        for (i, t) in crate::preferences::INTERVALS.into_iter().enumerate() {
            self.button(
                rect(end - 234. + i as f32 * 73., middle(0) - 20., 64., 40.),
                &format!("{} s", t as f32 / 1000.),
                if s.prefs.interval == t {
                    Primary
                } else {
                    Secondary
                },
                Command::Interval(t),
            );
        }
        for (i, on, cmd) in [
            (1, s.prefs.pause, Command::Pause),
            (3, s.autostart, Command::ToggleAutostart),
            (4, s.auto_fps, Command::ToggleAutoFps),
            (5, s.prefs.mascot, Command::ToggleMascot),
        ] {
            let y = middle(i);
            let hit = rect(X + 7., y - row / 2. + 3.5, w - 14., row - 7.);
            let hot = self.target(hit, cmd);
            c.tint(hit, 10., colors.text, 0.035 * self.glow(hit, hot));
            c.text(
                rect(end - 172., y - 20., 94., 40.),
                if on { "Activado" } else { "Desactivado" },
                13,
                if on { colors.accent } else { colors.muted },
                Bold,
                Right,
            );
            self.switch(end - 24., y, on, hot);
        }
        self.language_button(rect(end - 234., middle(2) - 20., 210., 40.));
        self.outside(
            rect(end - 234., middle(6) - 20., 210., 40.),
            "Buscar versión nueva",
            Some(Command::Open(crate::optimize::Shortcut::Release)),
        );
        let y = TOP + row * rows.len() as f32 + 16.;
        c.panel(rect(X, y, w, privacy));
        c.icon(X + 34., y + 32., SHIELD, 20, colors.accent);
        c.text(
            rect(X + 56., y + 10., w - 260., 42.),
            "Privacidad y seguridad",
            18,
            colors.text,
            Bold,
            Left,
        );
        // Deshace en un paso todo lo que AdolfCleanner cambió en el equipo.
        self.button(
            rect(end - 174., y + 12., 150., 38.),
            "Restaurar todo",
            Secondary,
            Command::RestoreAll,
        );
        for (i, line) in promises.iter().enumerate() {
            let ly = y + 58. + i as f32 * 32.;
            c.dot(X + 32., ly + 15., 2.6, colors.accent);
            c.text(
                rect(X + 51., ly, w - 74., 30.),
                line,
                14,
                colors.sub,
                Normal,
                Left,
            );
        }
    }
    pub(super) fn dialog(&mut self, d: &Dialog) {
        let colors = self.c.colors;
        let c = self.c;
        let s = self.state;
        c.tint(
            rect(-c.offset, 0., c.w + 2. * c.offset, c.h),
            0.,
            0x040711,
            if colors.dark { 0.63 } else { 0.30 },
        );
        let x = (c.w - 562.) / 2.;
        let y = (c.h - 365.) / 2.;
        let (icon, title, what, details, button, danger) = match d {
            Dialog::ExportApps=>(FILE,"Exportar lista",format!("Programas instalados\n{}\n{}",s.programs.tab.label(),s.programs.volume.description()),"Se guardará un archivo HTML en Descargas con los resultados de todas las páginas del filtro actual. Incluye nombre, editor, versión, disco, tamaño y fecha.".to_owned(),"Guardar HTML",false),
            Dialog::Played(recap)=>return self.recap(recap),
            Dialog::Health=>return self.health_details(),
            Dialog::Languages(note)=>return self.languages(note),
            Dialog::Sweep(sweep)=>return self.sweep(sweep),
            Dialog::Graphics(game)=>return self.graphics_review(game),
            Dialog::Turbo(plan,accepted)=>return self.turbo_review(plan,*accepted),
            Dialog::Lag(plan)=>return self.lag_review(plan),
            Dialog::LagGame(game)=>return self.lag_game_review(game),
            Dialog::GraphicsAll(games)=>(
                GAME,"Optimizar los gráficos de tus juegos",
                games.iter().map(|g| format!("· {}", g.name)).collect::<Vec<_>>().join("\n"),
                "Cierra los juegos antes de seguir. Se guarda la configuración de cada uno y podrás restaurarla desde Gráficos o desde Restaurar todo.".into(),
                "Optimizar",false
            ),
            Dialog::Program(app)=>return self.program_review(app),
            Dialog::Spare(picks)=>return self.spare(picks),
            Dialog::Search(finder)=>return self.search(finder),
            Dialog::Details(metric,n)=>return self.metric_details(*metric,*n),
            Dialog::Fps(req)=>return self.profile_review(req),
            Dialog::DiskClean(..) | Dialog::DiskRecycle(..) => match self.disk_dialog(d) {
                Some(content) => content,
                None => return,
            },
            Dialog::Display=>(
                PC,"¿Se ve bien la pantalla?",format!("1920 × 1080\nSe restaurará en {} segundos.",s.display_countdown().unwrap_or(0)),
                if s.hd_testing() {
                    "La pantalla vuelve ahora a la resolución de antes. Al pulsar Jugar pasará a 1080p y se restaurará al cerrar el juego."
                } else {
                    "La resolución original volverá al terminar el perfil. Si prefieres conservar la nitidez de antes, pulsa Volver."
                }.into(),
                if s.hd_testing() { "Sí, activar" } else { "Conservar" },false
            ),
            Dialog::Startup(app) => {
                let restore = app.status == crate::optimize::startup::Status::Managed;
                let (title, msg, btn) = if restore {
                    (
                        "¿Volver a abrirla al iniciar sesión?",
                        "Se recuperará la configuración anterior de esta aplicación. El cambio se notará la próxima vez que inicies sesión.",
                        "Restaurar",
                    )
                } else {
                    (
                        "¿Evitar que se abra al iniciar sesión?",
                        "La aplicación seguirá instalada y podrás abrirla cuando quieras. Si está abierta, seguirá funcionando. Puedes deshacer el cambio en Inicio automático.",
                        "Desactivar",
                    )
                };
                (PC, title, app.title().to_owned(), msg.into(), btn, false)
            }
            Dialog::Restore(restore) => (
                REFRESH,
                "Restaurar todo",
                restore.lines(),
                "Cierra los juegos. Se restaurarán los ajustes con respaldo y se omitirán cambios posteriores. No recupera archivos borrados ni programas desinstalados.".into(),
                "Restaurar todo",
                false,
            ),
            Dialog::Optimize(plan) => {
                let (heading, detail, confirm) = if plan.undo {
                    (
                        "Restaurar ajustes",
                        "AdolfCleanner recuperará los valores anteriores que guardó en este equipo. Se omitirán los ajustes que hayan cambiado desde que los revisaste.",
                        "Restaurar",
                    )
                } else {
                    (
                        "Confirmar cambios",
                        "Los cambios se guardarán en Windows. Algunos se notan al volver a iniciar sesión o al abrir el juego de nuevo. Puedes deshacerlos en Optimizar PC.",
                        "Aplicar cambios",
                    )
                };
                (BOOST, heading, plan.lines(), detail.into(), confirm, false)
            }
            Dialog::Gpu(game) => match game {
                Some(app) => (
                    GAME,
                    "¿Usar la GPU dedicada en este juego?",
                    app.display_name(),
                    "Windows lo abrirá con la GPU de alto rendimiento a partir de la próxima vez. Puedes restaurarlo en Optimizar PC > Tu equipo.".into(),
                    "Usar GPU dedicada",
                    false,
                ),
                None => (
                    GAME,
                    "¿Restaurar la GPU de tus juegos?",
                    "Juegos con GPU elegida por AdolfCleanner".into(),
                    "Windows volverá a elegir la GPU por su cuenta en esos juegos. Si cambiaste alguno después, se respeta tu elección.".into(),
                    "Restaurar",
                    false,
                ),
            },
            Dialog::Adjust(app, mode) => {
                let game = *mode == Mode::Game;
                let desc = if game {
                    "El procesador dará preferencia a este juego mientras AdolfCleanner esté abierto. Puedes desactivarlo cuando quieras."
                } else {
                    "Esta aplicación se quedará abierta con menos prioridad. Puede responder más lento mientras usas otras apps."
                };
                (
                    if game { GAME } else { PULSE },
                    mode.label(),
                    format!("{}\n{}", app.display_name(), app.path),
                    desc.to_string(),
                    "Aplicar ajuste",
                    false,
                )
            }
            Dialog::File(i) => {
                let item = &s.items()[*i];
                let detail = format!(
                    "{}   ·   {}   ·   {} días desde la última modificación.\n{}",
                    item.category().title(),
                    size(item.bytes()),
                    item.days,
                    match item.category() {
                        Category::Temporary =>
                            "Puede contener datos de una sesión anterior. Cierra la app que lo generó antes de eliminarlo.",
                        Category::Dump =>
                            "Puede servir para diagnosticar errores. Consérvalo si estás investigando un problema.",
                        Category::Download =>
                            "Es una descarga personal de gran tamaño. Comprueba que ya no la necesites.",
                    }
                );
                (
                    FILE,
                    "Detalles del archivo",
                    item.path().display().to_string(),
                    detail,
                    if s.selected.contains(i) {
                        "Desmarcar"
                    } else {
                        "Seleccionar"
                    },
                    false,
                )
            }
            Dialog::Batch(a) => {
                let (title, msg, btn) = match a {
                    Action::Save => (
                        "Mover al resguardo",
                        "Se moverán a una carpeta local de resguardo. Podrás devolverlos a su origen desde Resguardo. Moverlos no libera espacio.",
                        "Resguardar",
                    ),
                    Action::Restore => (
                        "Restaurar archivos",
                        "Los archivos volverán a sus carpetas originales. Si ya existe otro archivo con el mismo nombre, se omitirá.",
                        "Restaurar",
                    ),
                    Action::Remove => (
                        "Eliminar definitivamente",
                        "Se borrarán los archivos seleccionados sin pasar por la Papelera. Esta acción no se puede deshacer. Si tienes dudas, cancela y revisa la selección.",
                        "Sí, eliminar",
                    ),
                };
                let sample = s
                    .chosen()
                    .take(3)
                    .map(|i| i.name())
                    .collect::<Vec<_>>()
                    .join(", ");
                let more = if s.selected.len() > 3 {
                    format!(" y {} más", s.selected.len() - 3)
                } else {
                    String::new()
                };
                let downloads = s.downloads_selected();
                let count = if downloads > 0 {
                    format!(" · {downloads} de Descargas")
                } else {
                    String::new()
                };
                let mut summary = if s.selected.len() == 1 {
                    "1 archivo".into()
                } else {
                    format!("{} archivos", s.selected.len())
                };
                if s.all_selected() && s.total() > s.rows {
                    summary.push_str(" de todas las páginas");
                }
                let what = format!("{summary} · {}{count}\n{sample}{more}", size(s.sum()));
                let msg = if *a == Action::Remove && downloads > 0 {
                    format!(
                        "Vas a eliminar también {downloads} de tus descargas personales. Los archivos no pasarán por la Papelera. Esta acción es permanente."
                    )
                } else {
                    msg.into()
                };
                (CLEAN, title, what, msg, btn, *a == Action::Remove)
            }
        };
        // La lista crece con el número de líneas sin salirse de la ventana.
        let lines = what.lines().count().max(1) as f32;
        let extra = (lines * 20. + 18. - 97.).clamp(0., (c.h - 405.).max(0.));
        let y = y - extra / 2.;
        c.panel(rect(x, y, 562., 365. + extra));
        c.icon(
            x + 39.,
            y + 42.,
            icon,
            22,
            if danger { colors.red } else { colors.accent },
        );
        c.text(
            rect(x + 67., y + 18., 468., 48.),
            title,
            21,
            colors.text,
            Bold,
            Left,
        );
        c.fill(rect(x + 26., y + 82., 510., 97. + extra), 10., colors.inset);
        c.text(
            rect(x + 41., y + 86., 480., 89. + extra),
            &what,
            14,
            colors.text,
            Wrap,
            Left,
        );
        c.text(
            rect(x + 28., y + 186. + extra, 504., 91.),
            &details,
            15,
            colors.sub,
            Wrap,
            Left,
        );
        self.button(
            rect(x + 249., y + 293. + extra, 120., 43.),
            if matches!(d, Dialog::Display) {
                "Volver"
            } else {
                "Cancelar"
            },
            Secondary,
            Command::Cancel,
        );
        self.button(
            rect(x + 382., y + 293. + extra, 152., 43.),
            button,
            if danger { Danger } else { Primary },
            Command::Confirm,
        );
    }
}
