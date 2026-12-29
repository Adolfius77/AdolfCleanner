//! Ajustes con duración de una partida. Se reutilizan las validaciones y los
//! respaldos del optimizador. Los valores ya configurados quedan fuera.
use super::{
    Field, OptionState, Setting, System,
    native::{Lock, Windows},
};

const CHOICES: [Setting; 5] = [
    Setting::Gaming,
    Setting::Capture,
    Setting::Power,
    Setting::Controls,
    Setting::Windowed,
];

pub fn inspect() -> Vec<OptionState> {
    #[cfg(test)]
    if let Some(windows) = crate::example::windows() {
        return read(&windows);
    }
    read(&Windows)
}
fn read(system: &impl System) -> Vec<OptionState> {
    CHOICES
        .into_iter()
        .map(|key| {
            let mut item = OptionState::inspect(system, key);
            item.selected = item.enabled && !item.undo;
            item
        })
        .collect()
}

#[derive(Default)]
pub struct Settings {
    originals: Vec<Field>,
    lease: Option<Lock>,
}
impl Settings {
    pub fn start(cards: &[OptionState]) -> Result<(Self, Vec<String>), &'static str> {
        let _lock = Lock::acquire()
            .map_err(|_| "Otra ventana está aplicando cambios. Inténtalo otra vez.")?;
        let lease =
            Lock::fps().map_err(|_| "Ya hay un perfil FPS en ejecución en otra ventana.")?;
        let (mut settings, notes) = Self::apply(cards, &mut Windows);
        settings.lease = Some(lease);
        Ok((settings, notes))
    }
    fn apply(cards: &[OptionState], system: &mut impl System) -> (Self, Vec<String>) {
        let mut session = Self::default();
        let mut notes = vec![];
        for card in cards
            .iter()
            .filter(|c| c.selected && c.enabled && !c.undo && CHOICES.contains(&c.setting))
        {
            let title = card.setting.title();
            match card.execute(system) {
                Ok(()) => {
                    session.originals.extend(
                        card.fields
                            .iter()
                            .copied()
                            .filter(|f| f.target(false).is_some()),
                    );
                    notes.push(format!("{title} · {}", card.destination));
                }
                Err(e) => notes.push(format!("{title} · {}", e.message())),
            }
        }
        (session, notes)
    }
    pub fn changed(&self) -> bool {
        !self.originals.is_empty()
    }
    pub fn restore(&mut self) -> bool {
        if !self.changed() {
            return true;
        }
        let Ok(_lock) = Lock::acquire() else {
            return false;
        };
        self.revert(&mut Windows)
    }
    fn revert(&mut self, system: &mut impl System) -> bool {
        self.originals.retain(|old| {
            let Ok(now) = Field::read(system, old.key) else {
                return true;
            };
            // Otra aplicación cambió la preferencia. Se respeta el cambio.
            if !now.ours() || now.saved != Some(old.now) {
                return false;
            }
            now.execute(system, true).is_err()
        });
        self.originals.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::optimize::{Key, Value, tests::Simulated};
    #[test]
    fn leave_existing_and_unselected_untouched() {
        let mut sys = Simulated::default();
        for key in [Key::HistoryCapture, Key::AppCapture, Key::GameDvr] {
            sys.set(key, Value::Flag(false)).unwrap();
        }
        let mut cards = read(&sys);
        cards[2].selected = false;
        assert!(cards[0].selected && !cards[1].selected);
        let (mut guard, _) = Settings::apply(&cards, &mut sys);
        assert!(guard.changed());
        assert_eq!(sys.current(Key::SwapEffect).unwrap(), Value::Flag(true));
        assert_eq!(sys.current(Key::Game).unwrap(), Value::Flag(true));
        assert_eq!(sys.current(Key::Scheme).unwrap(), Value::Scheme(42));
        // Teclado y mouse: aceleración y atajos desactivados durante la partida.
        assert_eq!(sys.current(Key::PointerAccel).unwrap(), Value::Flag(false));
        assert_eq!(sys.current(Key::StickyHotkey).unwrap(), Value::Flag(false));
        assert!(guard.revert(&mut sys));
        assert_eq!(sys.current(Key::SwapEffect).unwrap(), Value::Flag(false));
        assert_eq!(sys.current(Key::PointerAccel).unwrap(), Value::Flag(true));
        assert_eq!(sys.current(Key::ToggleHotkey).unwrap(), Value::Flag(true));
        assert!(sys.backup(Key::FilterHotkey).unwrap().is_none());
        assert_eq!(
            sys.current(Key::HistoryCapture).unwrap(),
            Value::Flag(false)
        );
        assert_eq!(sys.current(Key::Game).unwrap(), Value::Flag(false));
        assert!(sys.backup(Key::Game).unwrap().is_none());
    }
    #[test]
    fn respect_external_change_and_previous_pulso_settings() {
        let mut sys = Simulated::default();
        let first = read(&sys);
        first[0].execute(&mut sys).unwrap();
        let (mut guard, _) = Settings::apply(&read(&sys), &mut sys);
        sys.set(Key::Scheme, Value::Scheme(333)).unwrap();
        assert!(guard.revert(&mut sys));
        assert_eq!(sys.current(Key::Scheme).unwrap(), Value::Scheme(333));
        assert_eq!(sys.current(Key::Game).unwrap(), Value::Flag(true));
        assert_eq!(sys.current(Key::HistoryCapture).unwrap(), Value::Flag(true));
    }
}
