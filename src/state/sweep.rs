//! Órdenes de «Optimizar todo» y reparto de las respuestas de cada parte.
use super::*;
use crate::{
    batch::Part,
    optimize::{QUICK, inspect},
    sweep::{Sources, Sweep},
};

impl State {
    /// Abre la revisión. Si aún no se ha leído el equipo, la abre al terminar.
    pub(super) fn review_everything(&mut self) {
        if self.tuning() || self.turbo.applying() || self.dialog.is_some() {
            return;
        }
        if self.fps.active.is_some() {
            self.logged("Finaliza el perfil FPS antes de optimizar.".into());
            return;
        }
        if !self.surveyed() {
            self.sweep_due = true;
            self.refresh_plan();
            self.notice = Some(("Leyendo el equipo…".into(), Instant::now()));
            return;
        }
        self.sweep_due = false;
        let sweep = Sweep::new(Sources {
            quick: inspect(&QUICK),
            lag: &self.lag,
            turbo: &self.turbo,
            games: self.library.ready(),
            auto: self.auto_fps,
        });
        match sweep {
            Some(sweep) => self.dialog = Some(Dialog::Sweep(Box::new(sweep))),
            None => self.logged("Tu PC ya tiene todos los ajustes recomendados.".into()),
        }
    }
    /// Windows, la gráfica y los juegos ya se han leído.
    fn surveyed(&self) -> bool {
        self.turbo.loaded() && self.lag.loaded() && !self.turbo.busy() && !self.library.busy()
    }
    pub(super) fn poll_sweep(&mut self) -> bool {
        if !self.sweep_due || !self.surveyed() {
            return false;
        }
        self.sweep_due = false;
        self.notice = None;
        self.review_everything();
        true
    }
    pub(super) fn sweep_command(&mut self, cmd: Command) {
        let Some(Dialog::Sweep(sweep)) = &mut self.dialog else {
            return;
        };
        match cmd {
            Command::Include(group) => sweep.toggle(group),
            Command::Confirm if !sweep.started() => self.run_sweep(),
            // Mientras trabaja se puede cerrar: el resultado queda en Actividad.
            Command::Confirm | Command::Cancel => self.dialog = None,
            Command::Go(_) if sweep.finished() => {
                self.dialog = None;
                self.handle(cmd);
            }
            _ => {}
        }
    }
    fn run_sweep(&mut self) {
        let Some(Dialog::Sweep(sweep)) = &mut self.dialog else {
            return;
        };
        if sweep.count() == 0 {
            return;
        }
        let (windows, driver, games) = (sweep.windows(), sweep.driver(), sweep.games());
        let auto = sweep.auto();
        sweep.start();
        let done = sweep.finished();
        if auto {
            self.toggle_auto();
        }
        if let Some(plan) = windows {
            self.commit(plan);
        }
        if let Some(plan) = driver {
            let wake = self.wake();
            self.turbo.commit(plan, wake);
        }
        if !games.is_empty() {
            let wake = self.wake();
            self.library.apply_all(games, wake);
        }
        if done {
            self.sweep_finished();
        }
    }
    /// Una parte de la app terminó un cambio: se anota donde se esperaba.
    pub(super) fn answered(&mut self, part: Part) {
        let result = match part {
            Part::Windows => &self.optimizer.feedback,
            Part::Driver => &self.turbo.feedback,
            Part::Games => &self.library.feedback,
        };
        let Some(result) = result.clone() else {
            return;
        };
        self.lag.answer(part, &result);
        if let Some(Dialog::Sweep(sweep)) = &mut self.dialog
            && sweep.answer(part, &result)
        {
            self.sweep_finished();
        }
    }
    fn sweep_finished(&mut self) {
        let Some(Dialog::Sweep(sweep)) = &self.dialog else {
            return;
        };
        let line = match (sweep.failed(), sweep.count()) {
            (true, _) => "Optimizar todo · Terminado con avisos".into(),
            (false, 1) => "Optimizar todo · 1 cambio".into(),
            (false, n) => format!("Optimizar todo · {n} cambios"),
        };
        self.health_due = true;
        self.logged(line);
        // La ventana ya enseña el resultado.
        self.notice = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lag::Lag, sweep::Group, turbo::Turbo};

    fn state() -> State {
        let mut state = State::new();
        state.lag = Lag::sample();
        state.turbo = Turbo::sample();
        state
    }

    /// Ninguna de estas órdenes confirma, así que el equipo no cambia.
    #[test]
    fn the_review_waits_until_the_pc_is_read() {
        let mut s = State::new();
        s.handle(Command::QuickOptimize);
        assert!(s.dialog.is_none() && s.sweep_due && !s.poll_sweep());
        s.lag = Lag::sample();
        s.turbo = Turbo::sample();
        assert!(s.poll_sweep() && !s.sweep_due);
        assert!(matches!(&s.dialog, Some(Dialog::Sweep(sweep)) if !sweep.started()));
    }

    #[test]
    fn blocks_can_be_left_out_before_confirming() {
        let mut s = state();
        s.handle(Command::QuickOptimize);
        let count = |s: &State| match &s.dialog {
            Some(Dialog::Sweep(sweep)) => sweep.count(),
            _ => panic!("Falta la revisión"),
        };
        let before = count(&s);
        s.handle(Command::Include(Group::Lag));
        assert!(count(&s) < before);
        // La ventana solo acepta sus propias órdenes.
        s.handle(Command::Go(Page::Cleanup));
        assert!(s.page == Page::Home && s.dialog.is_some());
        s.handle(Command::Cancel);
        assert!(s.dialog.is_none() && !s.tuning() && !s.turbo.applying());
    }

    #[test]
    fn the_last_answer_ends_the_change() {
        let mut s = state();
        s.handle(Command::QuickOptimize);
        if let Some(Dialog::Sweep(sweep)) = &mut s.dialog {
            sweep.start();
        }
        s.optimizer.feedback = Some((true, "Cambios guardados".into()));
        s.answered(Part::Windows);
        assert!(
            !s.journal
                .iter()
                .any(|entry| entry.text.contains("Optimizar todo"))
        );
        s.turbo.feedback = Some((false, "Cancelado".into()));
        s.answered(Part::Driver);
        let last = s.journal.iter().next().unwrap();
        assert_eq!(last.text, "Optimizar todo · Terminado con avisos");
        assert!(matches!(&s.dialog, Some(Dialog::Sweep(sweep)) if sweep.finished()));
        s.handle(Command::Go(Page::Meter));
        assert!(s.dialog.is_none() && s.page == Page::Meter);
    }
}
