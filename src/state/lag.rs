//! Órdenes de la página Latencia.
use super::*;
use crate::{
    games::{Game, Preset},
    lag::{self, Item, Key, Tab, Tip},
};

impl State {
    /// Ajustes de la página, primero los que se pueden mejorar.
    pub fn lag_items(&self) -> Vec<Item<'_>> {
        self.lag.items(&self.turbo.rows)
    }
    /// Lo que el usuario puede activar a mano si su gráfica no es NVIDIA.
    pub fn lag_tip(&self) -> Option<&'static Tip> {
        let other = self.turbo.loaded() && !lag::nvidia(&self.turbo.rows);
        let gpu = self.boost.facts.as_ref()?.gpus.first()?;
        lag::tip(gpu.vendor).filter(|_| other)
    }
    /// Lo que se mira en los juegos: sin una gráfica NVIDIA no hay Reflex.
    pub fn lag_preset(&self) -> Preset {
        Preset::latency(lag::nvidia(&self.turbo.rows))
    }
    /// Todavía falta leer Windows o la gráfica.
    pub fn lag_loading(&self) -> bool {
        !self.lag.loaded() || !self.turbo.loaded()
    }
    /// Se está haciendo un cambio confirmado, aquí o en otra página.
    pub fn lag_busy(&self) -> bool {
        self.lag.applying() || self.turbo.applying() || self.tuning()
    }
    pub(super) fn lag_command(&mut self, cmd: Command) {
        match cmd {
            Command::LagTab(tab) => {
                self.page = Page::Lag;
                self.lag.tab = tab;
                self.lag.feedback = None;
                self.offset = 0;
                self.notice = None;
                if self.lag_loading() {
                    self.refresh_plan();
                }
            }
            _ if self.page != Page::Lag => {}
            Command::MouseTest if self.lag.mouse.running() => self.lag.mouse.cancel(),
            Command::MouseTest => {
                let wake = self.wake();
                self.lag.mouse.start(wake);
            }
            Command::NetTest if self.lag.net.running() => self.lag.net.cancel(),
            Command::NetTest => {
                let wake = self.wake();
                self.lag.net.start(wake);
            }
            // Mientras se aplica un cambio la lista no se toca.
            _ if self.lag_busy() => {}
            Command::LagToggle(key) => self.lag.toggle(key),
            Command::LagReview { undo, only } => self.review_lag(undo, only),
            Command::LagGame(i) => {
                let preset = self.lag_preset();
                let game = self.lag.games.get(i).filter(|g| g.available(preset));
                self.dialog = game.cloned().map(|g| Dialog::LagGame(Box::new(g)));
            }
            _ => {}
        }
    }
    fn review_lag(&mut self, undo: bool, only: Option<Key>) {
        if self.fps.active.is_some() {
            self.lag.feedback = Some((
                false,
                "Finaliza el perfil FPS antes de guardar otros cambios en Windows.".into(),
            ));
            return;
        }
        let plan = self.lag.plan(&self.turbo.rows, undo, only);
        self.dialog = plan.map(Dialog::Lag);
    }
    pub(super) fn confirm_lag(&mut self, plan: lag::Plan) {
        self.lag.begin(&plan);
        if let Some(windows) = plan.windows {
            self.commit(windows);
        }
        if let Some(driver) = plan.driver {
            let wake = self.wake();
            self.turbo.commit(driver, wake);
        }
    }
    pub(super) fn confirm_lag_game(&mut self, game: Game) {
        let (ok, message) = match game.commit(self.lag_preset(), true) {
            Ok(()) if game.saved() => (true, format!("Valores restaurados · {}", game.name)),
            Ok(()) => (true, format!("Latencia reducida · {}", game.name)),
            Err(why) => (false, why.into()),
        };
        // El mismo archivo puede tener también un perfil gráfico.
        self.library.refresh(self.wake());
        self.lag.refresh(self.wake());
        self.lag.feedback = Some((ok, message.clone()));
        self.logged(message);
        self.notice = None;
    }
    pub(super) fn poll_lag(&mut self) -> bool {
        // Cada prueba solo vive con su pestaña a la vista.
        let testing = |tab| self.page == Page::Lag && self.lag.tab == tab;
        let (mouse, net) = (testing(Tab::Mouse), testing(Tab::Net));
        if !mouse || self.dialog.is_some() {
            self.lag.mouse.cancel();
        }
        if !net {
            self.lag.net.cancel();
        }
        if !self.lag.poll() {
            return false;
        }
        if self.page == Page::Lag {
            self.clamp();
        }
        matches!(self.page, Page::Home | Page::Turbo | Page::Lag)
    }
    /// La ventana dejó de estar delante.
    pub fn blur(&mut self) {
        self.lag.mouse.leave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lag::Lag, optimize::Setting, turbo::Turbo};

    fn state() -> State {
        let mut state = State::new();
        state.lag = Lag::sample();
        state.turbo = Turbo::sample();
        state.handle(Command::Go(Page::Lag));
        state
    }

    /// Ninguna de estas órdenes llega a confirmar, así que el equipo no cambia.
    #[test]
    fn nothing_changes_without_confirming() {
        let mut s = state();
        assert_eq!(s.total(), s.lag_items().len());
        let all = Command::LagReview {
            undo: false,
            only: None,
        };
        s.handle(all);
        let Some(Dialog::Lag(plan)) = &s.dialog else {
            panic!("Falta la revisión");
        };
        let (before, undo) = (plan.count(), plan.undo);
        assert!(!undo && !s.lag.applying() && !s.tuning());
        s.handle(Command::Cancel);
        s.handle(Command::LagToggle(Key::Windows(Setting::Keyboard)));
        s.handle(all);
        assert!(matches!(&s.dialog, Some(Dialog::Lag(plan)) if plan.count() == before - 1));
        s.handle(Command::Cancel);
        // Un ajuste que ya hizo la app se deshace desde su fila.
        s.handle(Command::LagReview {
            undo: true,
            only: Some(Key::Driver("nv-power")),
        });
        assert!(matches!(&s.dialog, Some(Dialog::Lag(plan)) if plan.undo && plan.count() == 1));
        s.handle(Command::Cancel);
        assert!(s.dialog.is_none() && !s.lag.applying());
    }

    #[test]
    fn orders_only_work_on_their_page() {
        let mut s = state();
        s.page = Page::Home;
        s.handle(Command::LagReview {
            undo: false,
            only: None,
        });
        s.handle(Command::LagGame(0));
        assert!(s.dialog.is_none());
        s.handle(Command::LagTab(Tab::Games));
        assert_eq!((s.page, s.total()), (Page::Lag, s.lag.games.len()));
        // El primer juego tiene margen aunque su archivo esté protegido.
        s.handle(Command::LagGame(0));
        assert!(matches!(&s.dialog, Some(Dialog::LagGame(g)) if g.readonly && !g.saved()));
        s.handle(Command::Cancel);
        s.handle(Command::LagGame(99));
        assert!(s.dialog.is_none());
    }

    /// Con otra gráfica se dice dónde está su ajuste, sin contarlo como hecho.
    #[test]
    fn other_cards_get_a_tip() {
        let mut s = state();
        s.boost = crate::boost::tests::sample();
        assert!(s.lag_tip().is_none());
        s.turbo.rows = crate::lag::tests::rows(crate::turbo::State::Missing);
        for (vendor, there) in [(0x1002, true), (0x8086, true), (0x10de, false)] {
            s.boost.facts.as_mut().unwrap().gpus[0].vendor = vendor;
            assert_eq!(s.lag_tip().is_some(), there);
            assert_eq!(s.total(), s.lag_items().len() + usize::from(there));
        }
    }

    /// Todos los retrasos cuentan como un solo paso del plan.
    #[test]
    fn the_plan_counts_what_is_left() {
        let mut s = state();
        s.boost = crate::boost::tests::sample();
        let step = |s: &State| {
            let plan = s.plan();
            let found = plan
                .iter()
                .find(|step| step.command == Command::Go(Page::Lag));
            found.map(|step| step.done)
        };
        assert_eq!(step(&s), Some(false));
        s.lag = Default::default();
        assert_eq!(step(&s), None);
    }
}
