//! Aviso de versión nueva: cuándo se mira y cómo se cuenta.
use super::*;
use crate::{mascot::Mascot, release::Version};

impl State {
    /// La versión que se puede descargar, si es más nueva que esta y el aviso está
    /// activado.
    pub fn news(&self) -> Option<Version> {
        self.release.newer().filter(|_| self.prefs.updates)
    }
    /// Si ya se sabía al abrir la app, Adi empieza por ahí.
    pub(super) fn greet(&mut self) {
        if self.news().is_some() {
            self.mascot = Mascot::with_news();
        }
    }
    pub(super) fn poll_release(&mut self) -> bool {
        let known = self.news();
        if self.release.poll() {
            let found = self.news().filter(|version| known != Some(*version));
            if let Some(version) = found {
                self.logged(format!("Hay una versión nueva: {version}"));
            }
            return true;
        }
        // Con un juego en marcha, la conexión es para él.
        if self.prefs.updates && self.release.due() && !self.playing() {
            self.release.ask(self.wake());
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release::Watch;

    fn informed(version: &str) -> State {
        let mut state = State::new();
        state.prefs.updates = true;
        state.release = Watch::blank();
        state.release.answer(Some(version));
        state
    }

    #[test]
    fn a_new_version_is_told_once() {
        let mut s = informed("99.1.0");
        assert!(s.poll_release() && s.news().is_some());
        let told = |s: &State| s.notice.as_ref().map(|(text, _)| text.clone());
        assert_eq!(told(&s).as_deref(), Some("Hay una versión nueva: 99.1.0"));
        s.notice = None;
        assert!(!s.poll_release() && told(&s).is_none());
        // Al día siguiente GitHub contesta lo mismo: no se repite.
        s.release.answer(Some("99.1.0"));
        assert!(s.poll_release() && told(&s).is_none() && s.news().is_some());
        s.release.answer(Some("99.2.0"));
        assert!(s.poll_release() && told(&s).is_some());
    }

    #[test]
    fn it_says_nothing_when_turned_off_or_up_to_date() {
        let mut off = informed("99.1.0");
        off.handle(Command::ToggleUpdates);
        assert!(off.poll_release() && off.news().is_none() && off.notice.is_none());
        off.handle(Command::ToggleUpdates);
        assert!(off.news().is_some());

        let mut same = informed(env!("CARGO_PKG_VERSION"));
        assert!(same.poll_release() && same.news().is_none() && same.notice.is_none());
    }
}
