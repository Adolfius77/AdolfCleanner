//! Órdenes del plan para ganar FPS, de Turbo y de «Jugar a 1080p».
use super::*;
use crate::{
    boost::{self, Step},
    fps::{Screen, Trial},
    games::Preset,
    lag,
    turbo::{self, catalog},
};

/// Comprobación de «Jugar a 1080p»: la pantalla cambia unos segundos y, si se
/// ve bien, el botón Jugar podrá usar esa resolución sin volver a preguntar.
pub(super) type HdTest = Trial;

impl State {
    /// Lee en segundo plano todo lo que necesita el plan.
    pub(super) fn refresh_plan(&mut self) {
        if cfg!(test) {
            return;
        }
        let wake = self.wake();
        self.boost.refresh(&self.apps, wake.clone());
        self.turbo.refresh(wake.clone());
        self.lag.refresh(wake.clone());
        self.library.refresh(wake);
    }
    /// Pasos para este equipo. Vacío hasta que termina la primera lectura.
    pub fn plan(&self) -> Vec<Step> {
        let Some(facts) = &self.boost.facts else {
            return vec![];
        };
        let games = &self.library.games;
        let (set, all) = lag::score(&self.lag_items());
        boost::steps(&boost::Sources {
            facts,
            screen: self.boost.screen.as_ref(),
            games: (
                games.iter().filter(|g| g.pending(Preset::Fast)).count(),
                games.iter().filter(|g| g.saved()).count(),
            ),
            turbo: &self.turbo,
            lag: self.lag.loaded().then_some((all - set, set)),
            hd: self.prefs.hd,
            auto: self.auto_fps,
        })
    }
    pub(super) fn poll_plan(&mut self) -> bool {
        let shown = matches!(self.page, Page::Turbo | Page::Lag);
        let mut paint = self.boost.poll();
        if let Some(event) = self.turbo.poll() {
            paint = true;
            self.answered(Part::Driver);
            match (event, self.turbo.feedback.clone()) {
                (Some(done), _) => {
                    self.health_due = true;
                    self.logged(done);
                    // La página ya enseña el resultado.
                    if shown {
                        self.notice = None;
                    }
                }
                (None, Some((false, problem))) if !shown => self.logged(problem),
                _ => {}
            }
        }
        let reviewing = matches!(self.dialog, Some(Dialog::Sweep(_)));
        paint && (shown || reviewing || self.page == Page::Home)
    }
    pub(super) fn boost_command(&mut self, cmd: Command) {
        match cmd {
            Command::TurboTab(tab) => {
                self.page = Page::Turbo;
                self.turbo.tab = tab;
                self.turbo.feedback = None;
                self.offset = 0;
                self.notice = None;
                if !self.turbo.loaded() {
                    self.refresh_plan();
                }
            }
            Command::TurboReview(code) => {
                if self.page != Page::Turbo || self.turbo.busy() {
                    return;
                }
                let only = code.and_then(catalog::find);
                if code.is_none() || only.is_some() {
                    self.dialog = self.turbo.plan(only).map(|p| Dialog::Turbo(p, false));
                }
            }
            Command::PlayHd if self.prefs.hd => self.prefs.hd = false,
            Command::PlayHd => self.test_hd(),
            _ => {}
        }
    }
    fn test_hd(&mut self) {
        if self.fps.active.is_some() || self.waiting.is_some() || self.hd_test.is_some() {
            self.logged("Termina la partida antes de cambiar la resolución.".into());
            return;
        }
        self.hd_test = Screen::read()
            .filter(|s| s.offer.is_some())
            .and_then(Trial::start);
        if self.hd_test.is_some() {
            self.dialog = Some(Dialog::Display);
        } else {
            self.logged("No se pudo cambiar la resolución. Se conservó la original.".into());
        }
    }
    /// Respuesta a «¿Se ve bien la pantalla?», tanto en la comprobación como en
    /// un perfil que ya está en marcha.
    pub(super) fn display_answer(&mut self, keep: bool) {
        let Some(mut test) = self.hd_test.take() else {
            self.fps.display_choice(keep);
            return;
        };
        let seen = keep && test.remaining().is_some_and(|left| left > 0);
        if !test.restore() {
            self.logged("Comprueba la resolución en Windows y vuelve a restaurar.".into());
        } else if seen {
            self.prefs.hd = true;
            self.logged("Listo · Jugar pasará la pantalla a 1080p".into());
        }
    }
    /// La pantalla cambió para probar «Jugar a 1080p», no por un perfil.
    pub fn hd_testing(&self) -> bool {
        self.hd_test.is_some()
    }
    /// Segundos que quedan para confirmar un cambio de pantalla.
    pub fn display_countdown(&self) -> Option<u64> {
        self.hd_test
            .as_ref()
            .and_then(Trial::remaining)
            .or_else(|| self.fps.trial())
    }
    /// Baja la pantalla antes de abrir un juego, si está activado y es posible.
    pub(super) fn lower_screen(&mut self) -> Option<Trial> {
        if !self.prefs.hd || cfg!(test) {
            return None;
        }
        // En una pantalla que ya es 1080p no hay nada que cambiar.
        let screen = Screen::read().filter(|s| s.offer.is_some())?;
        let mut trial = Trial::start(screen);
        match &mut trial {
            // Esta resolución ya se comprobó al activar la opción.
            Some(t) => t.accept(),
            None => {
                self.logged("No se pudo cambiar la resolución. Se conservó la original.".into())
            }
        }
        trial
    }
    /// El usuario entiende qué protección pierde. Sin esto no se puede confirmar.
    pub(super) fn accept_risk(&mut self) {
        if let Some(Dialog::Turbo(_, accepted)) = &mut self.dialog {
            *accepted = !*accepted;
        }
    }
    pub(super) fn confirm_turbo(&mut self, plan: turbo::Plan, accepted: bool) {
        if plan.consent() && !accepted {
            self.dialog = Some(Dialog::Turbo(plan, false));
            return;
        }
        let wake = self.wake();
        self.turbo.commit(plan, wake);
    }
}
