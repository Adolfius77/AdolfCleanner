//! Órdenes del selector de idioma.
use super::*;
use crate::i18n::{Lang, file};

/// Lo último que pasó con un archivo de traducción: si salió bien y qué decir.
pub type Note = Option<(bool, String)>;

impl State {
    pub(super) fn language_command(&mut self, cmd: Command) {
        match cmd {
            Command::Languages => self.dialog = Some(Dialog::Languages(None)),
            Command::Language(lang) => self.speak(lang),
            Command::LanguageTemplate => {
                self.tell(if file::save_template() {
                    (true, "Plantilla guardada en Descargas.".into())
                } else {
                    (
                        false,
                        "No se pudo guardar la plantilla en Descargas.".into(),
                    )
                });
            }
            Command::LanguageFile if self.picking.is_none() => {
                self.picking = Some(file::pick(self.wake()));
            }
            Command::Cancel | Command::Confirm => self.dialog = None,
            _ => {}
        }
    }
    fn speak(&mut self, lang: Lang) {
        i18n::set(lang);
        if !i18n::save(lang) {
            self.logged("No se pudo guardar el idioma. Se usará solo en esta sesión.".into());
        }
    }
    fn tell(&mut self, news: (bool, String)) {
        if let Some(Dialog::Languages(note)) = &mut self.dialog {
            *note = Some(news);
        }
    }
    /// El usuario eligió el archivo traducido, o cerró la ventana sin elegir.
    pub(super) fn poll_language(&mut self) -> bool {
        let Some(job) = &self.picking else {
            return false;
        };
        let choice = match job.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => None,
            Ok(choice) => choice,
        };
        self.picking = None;
        match choice.map(|path| file::install(&path)) {
            None => return false,
            Some(Err(problem)) => self.tell((false, problem.into())),
            Some(Ok(own)) => {
                self.speak(Lang::Own);
                let (name, percent) = (&own.name, own.percent());
                self.tell((true, format!("{name} · {percent} % traducido")));
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_only_accepts_its_own_orders() {
        let mut s = State::new();
        s.handle(Command::Languages);
        assert!(matches!(s.dialog, Some(Dialog::Languages(None))));
        s.handle(Command::Go(Page::Cleanup));
        assert!(s.page == Page::Home && s.dialog.is_some());
        s.tell((false, "No se pudo leer el archivo.".into()));
        assert!(matches!(
            &s.dialog,
            Some(Dialog::Languages(Some((false, _))))
        ));
        s.handle(Command::Cancel);
        assert!(s.dialog.is_none() && !s.poll_language());
    }
}
