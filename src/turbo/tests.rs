use super::*;
use std::collections::BTreeMap;

/// Equipo simulado: guarda los valores en memoria y puede fallar a propósito.
#[derive(Default)]
struct Simulated {
    values: BTreeMap<&'static str, u32>,
    originals: BTreeMap<&'static str, Option<u32>>,
    pending: Vec<&'static str>,
    /// Escrituras permitidas antes de empezar a fallar.
    budget: Option<usize>,
    /// Acepta la escritura pero no la guarda, como con una directiva.
    ignores: bool,
    support: BTreeMap<&'static str, Support>,
}
impl Machine for Simulated {
    fn read(&mut self, slot: Slot) -> Result<Option<u32>> {
        Ok(self.values.get(slot.code()).copied())
    }
    fn write(&mut self, slot: Slot, value: Option<u32>) -> Result<()> {
        if let Some(left) = &mut self.budget {
            *left = left.checked_sub(1).ok_or(Failure::Write)?;
        }
        if self.ignores {
            return Ok(());
        }
        match value {
            Some(v) => self.values.insert(slot.code(), v),
            None => self.values.remove(slot.code()),
        };
        Ok(())
    }
    fn original(&mut self, slot: Slot) -> Result<Option<Option<u32>>> {
        Ok(self.originals.get(slot.code()).copied())
    }
    fn keep(&mut self, slot: Slot, value: Option<u32>) -> Result<()> {
        self.originals.insert(slot.code(), value);
        Ok(())
    }
    fn forget(&mut self, slot: Slot) -> Result<()> {
        self.originals.remove(slot.code());
        Ok(())
    }
    fn pending(&mut self, tweak: &Tweak) -> bool {
        self.pending.contains(&tweak.code)
    }
    fn set_pending(&mut self, tweak: &Tweak, on: bool) {
        self.pending.retain(|c| *c != tweak.code);
        if on {
            self.pending.push(tweak.code);
        }
    }
    fn supports(&mut self, need: Need) -> Support {
        *self
            .support
            .get(format!("{need:?}").as_str())
            .unwrap_or(&Support::Yes)
    }
}

fn tweak(code: &str) -> &'static Tweak {
    catalog::find(code).unwrap()
}
fn row(m: &mut Simulated, code: &str) -> Row {
    inspect(m)
        .into_iter()
        .find(|r| r.tweak.code == code)
        .unwrap()
}

/// Filas de ejemplo para la interfaz: cada estado aparece al menos una vez.
impl Turbo {
    /// Página con filas de ejemplo, sin leer el equipo.
    pub(crate) fn sample() -> Self {
        Self {
            rows: sample(),
            ..Default::default()
        }
    }
}
pub(crate) fn sample() -> Vec<Row> {
    let mut m = Simulated::default();
    m.values.insert("fix-spectre", 3);
    m.values.insert("fix-tick", 1);
    m.values.insert("fix-uac", 0);
    m.support.insert("MemoryIntegrity", Support::Done);
    m.support.insert("Room", Support::No);
    apply(&mut m, tweak("nv-power")).unwrap();
    apply(&mut m, tweak("gpu-hags")).unwrap();
    inspect(&mut m)
}

#[test]
fn every_tweak_round_trips() {
    for t in &TWEAKS {
        for before in [None, Some(7)] {
            let mut m = Simulated::default();
            if let Some(v) = before {
                for (slot, _) in t.writes {
                    m.values.insert(slot.code(), v);
                }
            }
            let start = m.values.clone();
            apply(&mut m, t).unwrap();
            for &(slot, goal) in t.writes {
                assert_eq!(m.read(slot), Ok(goal), "{}", t.code);
            }
            undo(&mut m, t).unwrap();
            assert!(m.originals.is_empty());
            // Reparar deja el valor de Windows y no guarda copia que deshacer.
            if t.risk != Risk::Repair {
                assert_eq!(m.values, start, "{}", t.code);
                assert!(m.pending.is_empty(), "{}", t.code);
            }
        }
    }
}

#[test]
fn a_failure_in_the_middle_changes_nothing() {
    let t = tweak("nv-textures");
    for budget in 0..t.writes.len() {
        let mut m = Simulated::default();
        m.values.insert("nv-quality", 0);
        let start = m.values.clone();
        // La vuelta atrás también escribe, así que se le deja margen.
        m.budget = Some(budget);
        let failed = apply(&mut m, t);
        assert_eq!(failed, Err(Failure::Write));
        if budget == 0 {
            assert_eq!(m.values, start);
        }
    }
    let mut m = Simulated {
        ignores: true,
        ..Default::default()
    };
    assert_eq!(apply(&mut m, t), Err(Failure::Verify));
    assert!(m.values.is_empty() && m.originals.is_empty() && m.pending.is_empty());
}

#[test]
fn applying_twice_keeps_the_first_original() {
    let t = tweak("cpu-reserve");
    let mut m = Simulated::default();
    m.values.insert("cpu-reserve", 20);
    apply(&mut m, t).unwrap();
    // Otro programa lo cambia y el usuario lo vuelve a activar.
    m.values.insert("cpu-reserve", 0);
    assert_eq!(row(&mut m, t.code).state, State::Ready);
    apply(&mut m, t).unwrap();
    undo(&mut m, t).unwrap();
    assert_eq!(m.values["cpu-reserve"], 20);
}

#[test]
fn later_changes_are_respected_when_undoing() {
    let t = tweak("cpu-reserve");
    let mut m = Simulated::default();
    m.values.insert("cpu-reserve", 20);
    apply(&mut m, t).unwrap();
    m.values.insert("cpu-reserve", 30);
    undo(&mut m, t).unwrap();
    assert_eq!(m.values["cpu-reserve"], 30);
    assert!(m.originals.is_empty());
}

#[test]
fn restart_is_requested_only_while_it_is_needed() {
    let t = tweak("gpu-hags");
    let mut m = Simulated::default();
    apply(&mut m, t).unwrap();
    let r = row(&mut m, t.code);
    assert!(r.restart && r.state == State::Applied);
    // Deshacerlo sin haber reiniciado deja todo como estaba.
    undo(&mut m, t).unwrap();
    assert!(!row(&mut m, t.code).restart);
    // Tras un reinicio, deshacer sí necesita otro.
    apply(&mut m, t).unwrap();
    m.pending.clear();
    assert!(!row(&mut m, t.code).restart);
    undo(&mut m, t).unwrap();
    assert!(row(&mut m, t.code).restart);
}

#[test]
fn protections_already_off_are_not_offered() {
    let mut m = Simulated::default();
    m.support.insert("MemoryIntegrity", Support::Done);
    m.support.insert("Nvidia", Support::No);
    assert_eq!(row(&mut m, "sec-integrity").state, State::Already);
    assert_eq!(row(&mut m, "sec-integrity").action(), None);
    assert_eq!(row(&mut m, "nv-power").state, State::Missing);
    // Quitada, pero Windows la sigue ejecutando hasta reiniciar.
    let vbs = tweak("sec-vbs");
    apply(&mut m, vbs).unwrap();
    m.pending.clear();
    assert!(row(&mut m, "sec-vbs").restart);
}

#[test]
fn repairs_only_appear_when_something_is_wrong() {
    let mut m = Simulated::default();
    m.values.insert("fix-uac", 1);
    assert_eq!(row(&mut m, "fix-uac").state, State::Already);
    assert_eq!(row(&mut m, "fix-spectre").state, State::Already);
    m.values.insert("fix-uac", 0);
    m.values.insert("fix-spectre-mask", 3);
    assert_eq!(row(&mut m, "fix-uac").action(), Some(false));
    assert_eq!(row(&mut m, "fix-spectre").action(), Some(false));
    apply(&mut m, tweak("fix-uac")).unwrap();
    let r = row(&mut m, "fix-uac");
    assert!(r.state == State::Already && r.restart && r.action().is_none());
}

#[test]
fn risky_tweaks_are_never_applied_together() {
    let mut turbo = Turbo {
        rows: sample(),
        ..Default::default()
    };
    // El plan del equipo no aplica nada por sí mismo.
    assert_eq!(turbo.plan(None), None);
    assert!(turbo.visible().is_empty());
    turbo.tab = Some(Risk::Safe);
    let all = turbo.plan(None).unwrap();
    assert!(!all.undo && all.tweaks.len() == 3 && all.risk() == Risk::Safe);
    for tab in [Risk::Advanced, Risk::Unsafe] {
        turbo.tab = Some(tab);
        assert_eq!(turbo.plan(None), None);
    }
    turbo.tab = Some(Risk::Repair);
    assert_eq!(turbo.plan(None).unwrap().tweaks.len(), 3);
    assert!(turbo.plan(Some(tweak("nv-power"))).unwrap().undo);
    assert_eq!(turbo.plan(Some(tweak("sec-integrity"))), None);
}

#[test]
fn catalogue_is_complete_and_unique() {
    let mut codes = vec![];
    for t in &TWEAKS {
        assert!(t.code.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'));
        assert!(!codes.contains(&t.code) && !t.writes.is_empty());
        codes.push(t.code);
        for text in [t.title, t.gain, t.detail, t.cost] {
            assert!(!text.is_empty());
        }
        for (slot, goal) in t.writes {
            // El arranque solo se puede devolver a su estado normal.
            if let Slot::Boot(..) = slot {
                assert!(goal.is_none() && t.risk == Risk::Repair);
            }
            if let Slot::Registry(_, path, name) = slot {
                assert!(path.starts_with("SOFTWARE\\") || path.starts_with("SYSTEM\\"));
                assert!(!name.contains('\\'));
            }
        }
    }
    let mut slots: Vec<_> = TWEAKS
        .iter()
        .flat_map(|t| t.writes.iter().map(|(s, _)| s.code()))
        .collect();
    let total = slots.len();
    slots.sort_unstable();
    slots.dedup();
    assert_eq!(slots.len(), total);
    for risk in Risk::TABS.into_iter().flatten() {
        assert!(TWEAKS.iter().any(|t| t.risk == risk));
    }
}
