//! Turbo: ajustes avanzados de Windows y del controlador que necesitan permisos
//! de administrador. La app principal nunca los tiene: los pide a una copia
//! propia que solo acepta códigos del catálogo y termina enseguida.
//! Cada cambio guarda antes el valor original y se comprueba leyéndolo.
pub mod catalog;
pub mod elevate;
mod native;
mod nvidia;
#[cfg(test)]
pub(crate) mod tests;

use catalog::{Need, Risk, Slot, TWEAKS, Tweak};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Falta el permiso de administrador.
    Denied,
    /// El usuario rechazó el aviso de Windows.
    Cancelled,
    Read,
    Write,
    /// Se escribió, pero el valor leído no coincide.
    Verify,
    Driver,
    /// Otra copia de la app está aplicando cambios.
    Busy,
}
impl Failure {
    pub fn text(self) -> &'static str {
        match self {
            Self::Denied => "Windows no dio permiso de administrador. No se cambió nada.",
            Self::Cancelled => "Cancelaste el permiso de administrador. No se cambió nada.",
            Self::Read => "No se pudo leer la configuración de Windows.",
            Self::Write => "Windows no permitió guardar el cambio.",
            Self::Verify => "El cambio no quedó guardado. Puede bloquearlo una directiva.",
            Self::Driver => "El controlador de NVIDIA no aceptó el cambio.",
            Self::Busy => "Otra ventana está aplicando cambios. Espera un momento.",
        }
    }
}
type Result<T> = std::result::Result<T, Failure>;

/// Equipo sobre el que se trabaja. Las pruebas usan uno simulado.
pub trait Machine {
    fn read(&mut self, slot: Slot) -> Result<Option<u32>>;
    fn write(&mut self, slot: Slot, value: Option<u32>) -> Result<()>;
    /// Copia del valor original: `None` si no hay copia y `Some(None)` si el
    /// valor no existía antes del cambio.
    fn original(&mut self, slot: Slot) -> Result<Option<Option<u32>>>;
    fn keep(&mut self, slot: Slot, value: Option<u32>) -> Result<()>;
    fn forget(&mut self, slot: Slot) -> Result<()>;
    /// Hay un cambio que Windows aplicará al reiniciar.
    fn pending(&mut self, tweak: &Tweak) -> bool;
    fn set_pending(&mut self, tweak: &Tweak, on: bool);
    /// Condiciones que decide el equipo y no un valor guardado.
    fn supports(&mut self, need: Need) -> Support;
}

/// Respuesta del equipo a la condición de un ajuste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Yes,
    /// Ya está como lo dejaría el ajuste.
    Done,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Se puede activar o, en Reparar, conviene hacerlo.
    Ready,
    /// Lo activó AdolfCleanner y se puede deshacer.
    Applied,
    /// El equipo ya estaba así.
    Already,
    /// Este equipo no lo admite.
    Missing,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub tweak: &'static Tweak,
    pub state: State,
    /// Hace falta reiniciar para que Windows use el valor guardado.
    pub restart: bool,
}
impl Row {
    /// Botón que ofrece la fila: `Some(true)` deshace y `Some(false)` activa.
    pub fn action(self) -> Option<bool> {
        match self.state {
            State::Ready if self.tweak.risk == Risk::Repair && self.restart => None,
            State::Ready => Some(false),
            State::Applied => Some(true),
            State::Already | State::Missing => None,
        }
    }
}

pub fn inspect(m: &mut impl Machine) -> Vec<Row> {
    TWEAKS
        .iter()
        .map(|tweak| {
            let mut restart = tweak.restart && m.pending(tweak);
            let state = state(m, tweak, restart).unwrap_or(State::Missing);
            // Una protección quitada que sigue en marcha también espera al reinicio.
            let guard = matches!(tweak.need, Need::MemoryIntegrity | Need::Virtualization);
            restart |= guard && state == State::Applied && m.supports(tweak.need) == Support::Yes;
            Row {
                tweak,
                state,
                restart,
            }
        })
        .collect()
}

fn state(m: &mut impl Machine, tweak: &Tweak, restart: bool) -> Result<State> {
    let mut there = true;
    let mut ours = false;
    for &(slot, goal) in tweak.writes {
        there &= m.read(slot)? == goal;
        ours |= m.original(slot)?.is_some();
    }
    Ok(match (there, ours) {
        (true, true) => State::Applied,
        // Una reparación hecha se ve como correcta aunque falte reiniciar.
        (true, false) => State::Already,
        // Con un reinicio pendiente la protección aún no ha vuelto a su sitio.
        (false, _) if restart => State::Ready,
        (false, _) => match m.supports(tweak.need) {
            Support::Yes => State::Ready,
            Support::Done => State::Already,
            Support::No => State::Missing,
        },
    })
}

/// Escribe todos los valores o ninguno.
pub fn apply(m: &mut impl Machine, tweak: &Tweak) -> Result<()> {
    let mut done: Vec<(Slot, Option<u32>, bool)> = vec![];
    let mut run = || {
        for &(slot, goal) in tweak.writes {
            let before = m.read(slot)?;
            if before == goal {
                continue;
            }
            // Reparar devuelve el valor de Windows, así que no guarda el anterior.
            let keep = tweak.risk != Risk::Repair && m.original(slot)?.is_none();
            if keep {
                m.keep(slot, before)?;
            }
            done.push((slot, before, keep));
            m.write(slot, goal)?;
            if m.read(slot)? != goal {
                return Err(Failure::Verify);
            }
        }
        Ok(())
    };
    let result = run();
    if result.is_err() {
        for (slot, before, kept) in done.into_iter().rev() {
            let back = m.write(slot, before).is_ok();
            if kept && back {
                let _ = m.forget(slot);
            }
        }
        return result;
    }
    if tweak.restart && !done.is_empty() {
        let on = !m.pending(tweak);
        m.set_pending(tweak, on);
    }
    Ok(())
}

/// Devuelve los valores originales. Si algo los cambió después, se respeta.
pub fn undo(m: &mut impl Machine, tweak: &Tweak) -> Result<()> {
    let mut changed = false;
    for &(slot, goal) in tweak.writes.iter().rev() {
        let Some(original) = m.original(slot)? else {
            continue;
        };
        if m.read(slot)? == goal {
            m.write(slot, original)?;
            if m.read(slot)? != original {
                return Err(Failure::Verify);
            }
            changed = true;
        }
        m.forget(slot)?;
    }
    if tweak.restart && changed {
        let on = !m.pending(tweak);
        m.set_pending(tweak, on);
    }
    Ok(())
}

/// Cambios que se van a pedir de una vez, con un solo aviso de Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub tweaks: Vec<&'static Tweak>,
    pub undo: bool,
}
impl Plan {
    pub fn risk(&self) -> Risk {
        self.tweaks.first().map_or(Risk::Safe, |t| t.risk)
    }
    pub fn restart(&self) -> bool {
        self.tweaks.iter().any(|t| t.restart)
    }
    /// Quita una protección: hay que aceptar el riesgo antes de confirmar.
    pub fn consent(&self) -> bool {
        !self.undo && self.tweaks.iter().any(|t| t.risk == Risk::Unsafe)
    }
}

struct Reply {
    rows: Vec<Row>,
    result: Option<(Plan, Result<()>)>,
}

/// Datos de la página Turbo. Leer y aplicar van en otro hilo, porque el
/// controlador y el aviso de administrador pueden tardar.
#[derive(Default)]
pub struct Turbo {
    pub rows: Vec<Row>,
    /// Pestaña abierta. `None` es el plan para este equipo.
    pub tab: Option<Risk>,
    pub feedback: Option<(bool, String)>,
    job: Option<Receiver<Reply>>,
    /// El trabajo en curso cambia algo, no solo lee.
    changing: bool,
}
impl Turbo {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    /// Se está aplicando un cambio confirmado.
    pub fn applying(&self) -> bool {
        self.busy() && self.changing
    }
    pub fn loaded(&self) -> bool {
        !self.rows.is_empty()
    }
    /// Filas de la pestaña abierta, primero las que se pueden usar.
    pub fn visible(&self) -> Vec<Row> {
        let mut rows: Vec<_> = self.tab.map_or(vec![], |t| self.of(t).copied().collect());
        rows.sort_by_key(|r| r.state == State::Missing);
        rows
    }
    pub fn of(&self, risk: Risk) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |r| r.tweak.risk == risk)
    }
    /// Cuántos ajustes de la pestaña se pueden activar ahora.
    pub fn ready(&self, risk: Risk) -> usize {
        self.of(risk).filter(|r| r.action() == Some(false)).count()
    }
    /// Cuántos activó la app y se pueden deshacer.
    pub fn active(&self, risk: Risk) -> usize {
        self.of(risk).filter(|r| r.state == State::Applied).count()
    }
    /// Plan para una fila, o para toda la pestaña si es de las que lo permiten.
    pub fn plan(&self, only: Option<&'static Tweak>) -> Option<Plan> {
        match only {
            Some(tweak) => {
                let undo = self
                    .rows
                    .iter()
                    .find(|r| r.tweak == tweak)
                    .and_then(|r| r.action())?;
                Some(Plan {
                    tweaks: vec![tweak],
                    undo,
                })
            }
            // Los de riesgo se revisan de uno en uno.
            None => {
                let tab = self
                    .tab
                    .filter(|t| matches!(t, Risk::Safe | Risk::Repair))?;
                let tweaks: Vec<_> = self
                    .of(tab)
                    .filter(|r| r.action() == Some(false))
                    .map(|r| r.tweak)
                    .collect();
                (!tweaks.is_empty()).then_some(Plan {
                    tweaks,
                    undo: false,
                })
            }
        }
    }
    pub fn refresh(&mut self, notify: crate::disk::explorer::Notify) {
        self.start(None, notify);
    }
    pub fn commit(&mut self, plan: Plan, notify: crate::disk::explorer::Notify) {
        self.start(Some(plan), notify);
    }
    fn start(&mut self, plan: Option<Plan>, notify: crate::disk::explorer::Notify) {
        // Un cambio confirmado se adelanta a una lectura, nunca a otro cambio.
        let wait = self.applying() || (self.busy() && plan.is_none());
        // Las pruebas trabajan con filas de ejemplo y nunca leen el equipo.
        if wait || cfg!(test) {
            return;
        }
        self.changing = plan.is_some();
        self.feedback = None;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        std::thread::spawn(move || {
            let result = plan.map(|plan| {
                let done = elevate::run(&plan);
                (plan, done)
            });
            let _ = tx.send(Reply {
                rows: scan(),
                result,
            });
            if let Some(wake) = notify {
                wake();
            }
        });
    }
    /// `Some` si llegó una respuesta, con el texto para el registro de actividad.
    pub fn poll(&mut self) -> Option<Option<String>> {
        let reply = match self.job.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => return None,
            reply => reply.ok(),
        };
        self.job = None;
        let Some(reply) = reply else {
            self.feedback = Some((false, Failure::Read.text().into()));
            return Some(None);
        };
        self.rows = reply.rows;
        let (plan, result) = match reply.result {
            Some(r) => r,
            None => return Some(None),
        };
        let done = result.map(|()| summary(&plan));
        let message = match &done {
            Ok(text) => text.clone(),
            Err(failure) => failure.text().into(),
        };
        self.feedback = Some((done.is_ok(), message));
        Some(done.ok())
    }
}

fn summary(plan: &Plan) -> String {
    let verb = match (plan.undo, plan.risk()) {
        (true, _) => "Turbo deshecho",
        (false, Risk::Repair) => "Reparado",
        (false, _) => "Turbo activado",
    };
    let what = match plan.tweaks.as_slice() {
        [one] => one.title.to_string(),
        many => format!("{} ajustes", many.len()),
    };
    if plan.restart() {
        format!("{verb} · {what} · Reinicia para terminar")
    } else {
        format!("{verb} · {what}")
    }
}

/// Estado real del equipo. Solo lee.
pub fn scan() -> Vec<Row> {
    if cfg!(test) {
        return vec![];
    }
    inspect(&mut native::Native::open())
}

/// Ajustes activos que «Restaurar todo» debe deshacer.
pub fn applied() -> Vec<&'static Tweak> {
    scan()
        .into_iter()
        .filter(|r| r.state == State::Applied)
        .map(|r| r.tweak)
        .collect()
}
