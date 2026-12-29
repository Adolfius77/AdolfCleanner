use super::*;
use std::collections::HashMap;

pub(crate) struct Simulated {
    current: HashMap<Key, Value>,
    backups: HashMap<Key, Value>,
    deny_backup: bool,
    deny_write: Option<Key>,
    high_installed: bool,
    writes: usize,
    build: u32,
}
impl Default for Simulated {
    fn default() -> Self {
        Self {
            current: HashMap::from([
                (Key::Game, Value::Flag(false)),
                (Key::GamePermission, Value::Flag(false)),
                (Key::HistoryCapture, Value::Flag(true)),
                (Key::RestartApps, Value::Default),
                (Key::Scheme, Value::Scheme(42)),
                (Key::Minimize, Value::Flag(true)),
                (Key::Menu, Value::Flag(true)),
                (Key::AppCapture, Value::Default),
                (Key::GameDvr, Value::Flag(true)),
                (Key::MenuDelay, Value::Number(400)),
                (Key::PointerAccel, Value::Flag(true)),
                (Key::StickyHotkey, Value::Flag(true)),
                (Key::FilterHotkey, Value::Flag(true)),
                (Key::ToggleHotkey, Value::Flag(true)),
                (Key::SwapEffect, Value::Flag(false)),
                (Key::BackgroundApps, Value::Default),
                (Key::Transparency, Value::Flag(true)),
                (Key::SilentApps, Value::Flag(true)),
                (Key::PaneSuggestions, Value::Default),
                (Key::SoftLanding, Value::Flag(false)),
                (Key::StartSuggestions, Value::Default),
                (Key::Tips, Value::Flag(true)),
                (Key::SettingsContent, Value::Default),
                (Key::SettingsSuggested, Value::Default),
                (Key::SettingsOffers, Value::Default),
                (Key::BingSearch, Value::Default),
                (Key::SearchHighlights, Value::Flag(true)),
                (Key::EndTask, Value::Default),
                (Key::SenseOn, Value::Flag(false)),
                (Key::SenseTemp, Value::Default),
                (Key::SenseBin, Value::Default),
                (Key::SenseDownloads, Value::Default),
                (Key::RepeatDelay, Value::Number(1)),
                (Key::RepeatSpeed, Value::Number(20)),
                (Key::ListAnimation, Value::Flag(true)),
                (Key::SelectionFade, Value::Flag(true)),
                (Key::TipAnimation, Value::Flag(false)),
                (Key::TaskbarMotion, Value::Default),
                (Key::AdvertisingId, Value::Default),
                (Key::Tailored, Value::Flag(true)),
                (Key::Surveys, Value::Default),
            ]),
            backups: HashMap::new(),
            deny_backup: false,
            deny_write: None,
            high_installed: true,
            writes: 0,
            build: 26_100,
        }
    }
}
impl System for Simulated {
    fn current(&self, key: Key) -> Result<Value> {
        self.current.get(&key).copied().ok_or(Failure::Read)
    }
    fn backup(&self, key: Key) -> Result<Option<Value>> {
        Ok(self.backups.get(&key).copied())
    }
    fn save(&mut self, key: Key, value: Option<Value>) -> Result<()> {
        if self.deny_backup {
            return Err(Failure::Backup);
        }
        if let Some(v) = value {
            self.backups.insert(key, v);
        } else {
            self.backups.remove(&key);
        }
        Ok(())
    }
    fn set(&mut self, key: Key, value: Value) -> Result<()> {
        if self.deny_write == Some(key) {
            return Err(Failure::Write);
        }
        self.writes += 1;
        self.current.insert(key, value);
        Ok(())
    }
    fn available(&self, id: u128) -> bool {
        id != HIGH || self.high_installed
    }
    fn scheme_name(&self, id: u128) -> String {
        match id {
            HIGH => "Alto rendimiento",
            BEST_PERFORMANCE => "Máximo rendimiento",
            _ => "Equilibrado",
        }
        .into()
    }
    fn build(&self) -> u32 {
        self.build
    }
}

/// Ajustes de un Windows recién instalado, para las pruebas de otras partes.
pub(crate) fn sample(settings: &[Setting]) -> Vec<OptionState> {
    let system = Simulated::default();
    settings
        .iter()
        .map(|&setting| OptionState::inspect(&system, setting))
        .collect()
}
/// Los mismos ajustes después de que la app los haya aplicado.
pub(crate) fn applied(settings: &[Setting]) -> Vec<OptionState> {
    let mut system = Simulated::default();
    let plan = Optimizer::global_plan(&system, settings, false).unwrap();
    assert!(plan.run(&mut system).iter().all(|r| r.0));
    settings
        .iter()
        .map(|&setting| OptionState::inspect(&system, setting))
        .collect()
}

fn select_all(s: &Simulated) -> Plan {
    let mut model = Optimizer::default();
    model.read(s);
    for key in RESOURCES {
        model.select(key);
    }
    model.plan(false, None).unwrap()
}

#[test]
fn no_selection_no_write() {
    let s = Simulated::default();
    let mut model = Optimizer::default();
    model.read(&s);
    assert!(model.plan(false, None).is_none());
    model.select(Setting::Gaming);
    model.select(Setting::Gaming);
    assert!(model.plan(false, None).is_none());
    assert_eq!(s.writes, 0);
}
#[test]
fn restore_after_reopening() {
    let mut s = Simulated::default();
    let before = s.current.clone();
    let results = select_all(&s).run(&mut s);
    assert!(results.iter().all(|r| r.0));
    assert_eq!(s.writes, 7);
    assert!(
        s.current
            .iter()
            .filter(|(k, _)| RESOURCES.iter().any(|r| r.keys().contains(k)))
            .all(|(k, v)| *v == k.goal())
    );
    let mut reopened = Optimizer::default();
    reopened.read(&s);
    let restore = reopened.plan(true, None).unwrap();
    assert_eq!(restore.entries.len(), 4);
    assert!(restore.run(&mut s).iter().all(|r| r.0));
    assert_eq!(s.current, before);
    assert!(s.backups.is_empty());
}
/// Cada clave guarda su respaldo con un nombre y un código propios.
#[test]
fn every_key_has_its_own_backup() {
    let keys: Vec<Key> = ALL
        .concat()
        .iter()
        .flat_map(|s| s.keys())
        .copied()
        .collect();
    for (i, key) in keys.iter().enumerate() {
        assert!(keys[..i].iter().all(|other| other != key), "{key:?}");
    }
    let s = Simulated::default();
    assert!(keys.iter().all(|key| s.current.contains_key(key)));
}
#[test]
fn preserves_absent_game_values() {
    let mut s = Simulated::default();
    s.current.insert(Key::Game, Value::Default);
    s.current.insert(Key::GamePermission, Value::Default);
    let before = s.current.clone();
    OptionState::inspect(&s, Setting::Gaming)
        .execute(&mut s)
        .unwrap();
    assert_eq!(s.writes, 1);
    assert_eq!(s.current[&Key::GamePermission], Value::Default);
    OptionState::inspect(&s, Setting::Gaming)
        .execute(&mut s)
        .unwrap();
    assert_eq!(s.current, before);
}
#[test]
fn preexisting_or_absent_plan_cannot_be_selected() {
    let mut s = Simulated {
        high_installed: false,
        ..Default::default()
    };
    assert!(!OptionState::inspect(&s, Setting::Power).enabled);
    s.high_installed = true;
    s.current.insert(Key::Scheme, Value::Scheme(HIGH));
    let card = OptionState::inspect(&s, Setting::Power);
    assert!(card.ready && !card.enabled && !card.undo);
}
#[test]
fn no_write_without_backup() {
    let mut s = Simulated {
        deny_backup: true,
        ..Default::default()
    };
    assert!(select_all(&s).run(&mut s).iter().all(|r| !r.0));
    assert_eq!(s.writes, 0);
}
#[test]
fn partial_game_update_is_rolled_back() {
    let mut s = Simulated {
        deny_write: Some(Key::GamePermission),
        ..Default::default()
    };
    let before = s.current.clone();
    assert_eq!(
        OptionState::inspect(&s, Setting::Gaming).execute(&mut s),
        Err(Failure::Write)
    );
    assert_eq!(s.current, before);
    assert!(s.backups.is_empty());
}
#[test]
fn protect_external_plan_on_apply_and_restore() {
    let mut s = Simulated::default();
    let card = OptionState::inspect(&s, Setting::Power);
    s.current.insert(Key::Scheme, Value::Scheme(88));
    assert_eq!(card.execute(&mut s), Err(Failure::Changed));
    OptionState::inspect(&s, Setting::Power)
        .execute(&mut s)
        .unwrap();
    let undo = OptionState::inspect(&s, Setting::Power);
    s.current.insert(Key::Scheme, Value::Scheme(123));
    assert_eq!(undo.execute(&mut s), Err(Failure::Changed));
    assert_eq!(s.current[&Key::Scheme], Value::Scheme(123));
}
#[test]
fn restore_individual_setting() {
    let mut s = Simulated::default();
    select_all(&s).run(&mut s);
    let mut model = Optimizer::default();
    model.read(&s);
    model.plan(true, Some(Setting::Reopen)).unwrap().run(&mut s);
    assert_eq!(s.current[&Key::RestartApps], Value::Default);
    assert_eq!(s.current[&Key::HistoryCapture], Value::Flag(false));
    assert_eq!(s.current[&Key::AppCapture], Value::Flag(false));
    assert_eq!(s.backups.len(), 6);
}
#[test]
fn inspect_only() {
    for (section, count) in [
        (Section::Resources, 4),
        (Section::Effects, 4),
        (Section::Light, LIGHT.len()),
    ] {
        let mut model = Optimizer {
            section,
            ..Default::default()
        };
        model.refresh();
        assert_eq!(model.cards.len(), count);
        for card in model.cards {
            println!(
                "{} · {} → {}",
                card.setting.title(),
                card.status,
                card.destination
            );
            assert!(!card.selected);
            // Leer los valores reales de Windows no debe fallar.
            assert!(
                !card.status.contains("Windows no informó"),
                "{}",
                card.status
            );
        }
    }
}

#[test]
fn an_undecided_privacy_value_is_turned_off_and_comes_back() {
    let mut s = Simulated::default();
    s.current.insert(Key::Tailored, Value::Number(UNDECIDED));
    let before = s.current.clone();
    let card = OptionState::inspect(&s, Setting::Privacy);
    assert_eq!(
        (card.status.as_str(), card.destination.as_str()),
        ("Compartes datos", "Protegida")
    );
    let run = |s: &mut Simulated, undo| {
        let plan = Optimizer::global_plan(s, &[Setting::Privacy], undo).unwrap();
        assert!(plan.run(s).iter().all(|r| r.0));
    };
    run(&mut s, false);
    assert_eq!(s.current[&Key::Tailored], Value::Flag(false));
    run(&mut s, true);
    assert_eq!(s.current, before);
}

#[test]
fn desktop_and_controls_restore_exact_values() {
    let mut s = Simulated::default();
    s.current.insert(Key::MenuDelay, Value::Number(250));
    s.current.insert(Key::FilterHotkey, Value::Flag(false));
    let before = s.current.clone();
    let mut model = Optimizer {
        section: Section::Effects,
        ..Default::default()
    };
    model.read(&s);
    let delay = model
        .cards
        .iter()
        .find(|c| c.setting == Setting::MenuDelay)
        .unwrap();
    assert_eq!(
        (delay.status.as_str(), delay.destination.as_str()),
        ("250 ms", "Al instante")
    );
    model.select(Setting::MenuDelay);
    model.select(Setting::Controls);
    assert!(
        model
            .plan(false, None)
            .unwrap()
            .run(&mut s)
            .iter()
            .all(|r| r.0)
    );
    assert_eq!(s.current[&Key::MenuDelay], Value::Number(0));
    assert_eq!(s.current[&Key::PointerAccel], Value::Flag(false));
    // El atajo que ya estaba apagado no se toca ni se respalda.
    assert!(!s.backups.contains_key(&Key::FilterHotkey));
    model.read(&s);
    assert!(
        model
            .plan(true, None)
            .unwrap()
            .run(&mut s)
            .iter()
            .all(|r| r.0)
    );
    assert_eq!(s.current, before);
    assert!(s.backups.is_empty());
}
#[test]
fn absent_capture_values_are_removed_again() {
    let mut s = Simulated::default();
    OptionState::inspect(&s, Setting::Capture)
        .execute(&mut s)
        .unwrap();
    assert_eq!(s.current[&Key::AppCapture], Value::Flag(false));
    OptionState::inspect(&s, Setting::Capture)
        .execute(&mut s)
        .unwrap();
    assert_eq!(s.current[&Key::AppCapture], Value::Default);
    assert_eq!(s.current[&Key::GameDvr], Value::Flag(true));
}

#[test]
fn light_section_applies_and_restores_everything() {
    let mut s = Simulated::default();
    let before = s.current.clone();
    let mut model = Optimizer {
        section: Section::Light,
        ..Default::default()
    };
    model.read(&s);
    let label = |m: &Optimizer, setting| {
        let c = m.cards.iter().find(|c| c.setting == setting).unwrap();
        (c.status.clone(), c.destination.clone())
    };
    assert_eq!(
        label(&model, Setting::StorageSense),
        ("Desactivado".into(), "Solo temporales".into())
    );
    assert_eq!(
        label(&model, Setting::Background),
        ("Permitidas".into(), "Bloqueadas".into())
    );
    for setting in LIGHT {
        model.select(setting);
    }
    let results = model.plan(false, None).unwrap().run(&mut s);
    assert!(results.iter().all(|r| r.0), "{results:?}");
    assert_eq!(s.current[&Key::SwapEffect], Value::Flag(true));
    assert_eq!(s.current[&Key::BackgroundApps], Value::Flag(true));
    assert_eq!(s.current[&Key::Transparency], Value::Flag(false));
    assert_eq!(s.current[&Key::SettingsOffers], Value::Flag(false));
    assert_eq!(s.current[&Key::AdvertisingId], Value::Flag(false));
    assert_eq!(s.current[&Key::EndTask], Value::Flag(true));
    assert_eq!(s.current[&Key::SenseBin], Value::Flag(false));
    // Lo que ya estaba como se pedía no se respalda.
    assert!(!s.backups.contains_key(&Key::SoftLanding));
    model.read(&s);
    assert!(model.cards.iter().all(|c| c.undo && c.enabled));
    let undo = model.plan(true, None).unwrap().run(&mut s);
    assert!(undo.iter().all(|r| r.0), "{undo:?}");
    assert_eq!(s.current, before);
    assert!(s.backups.is_empty());
}
#[test]
fn input_lag_applies_and_restores_everything() {
    let mut s = Simulated::default();
    let before = s.current.clone();
    let cards = |s: &Simulated| LAG.map(|setting| OptionState::inspect(s, setting));
    let first = cards(&s);
    let label = |cards: &[OptionState], setting| {
        let c = cards.iter().find(|c| c.setting == setting).unwrap();
        (c.status.clone(), c.destination.clone())
    };
    assert_eq!(
        label(&first, Setting::Keyboard),
        ("500 ms".into(), "La más rápida".into())
    );
    assert_eq!(
        label(&first, Setting::Taskbar),
        ("Activadas".into(), "Desactivadas".into())
    );
    let plan = Plan::of(first.iter(), false).unwrap();
    assert_eq!(plan.entries.len(), LAG.len());
    assert!(Plan::of(first.iter(), true).is_none());
    assert!(plan.run(&mut s).iter().all(|r| r.0));
    assert_eq!(s.current[&Key::RepeatDelay], Value::Number(0));
    assert_eq!(s.current[&Key::RepeatSpeed], Value::Number(FASTEST_REPEAT));
    assert_eq!(s.current[&Key::SelectionFade], Value::Flag(false));
    // Lo que ya estaba apagado no se respalda.
    assert!(!s.backups.contains_key(&Key::TipAnimation));
    // «Restaurar todo» también conoce los que solo están en Latencia.
    let all = Optimizer::global_plan(&s, &ALL.concat(), true).unwrap();
    assert_eq!(all.entries.len(), LAG.len());
    let undo = Plan::of(cards(&s).iter(), true).unwrap();
    assert!(undo.run(&mut s).iter().all(|r| r.0));
    assert_eq!(s.current, before);
    assert!(s.backups.is_empty());
}
#[test]
fn keyboard_only_accepts_what_windows_can_store() {
    let mut s = Simulated::default();
    s.current.insert(Key::RepeatDelay, Value::Number(4));
    assert!(!OptionState::inspect(&s, Setting::Keyboard).enabled);
    s.current.insert(Key::RepeatDelay, Value::Number(0));
    let card = OptionState::inspect(&s, Setting::Keyboard);
    // Con la espera mínima y otra velocidad aún queda algo por mejorar.
    assert!(card.enabled && card.status == "250 ms");
    s.current
        .insert(Key::RepeatSpeed, Value::Number(FASTEST_REPEAT));
    let card = OptionState::inspect(&s, Setting::Keyboard);
    assert!(!card.enabled && card.ready && card.status == "La más rápida");
}

#[test]
fn newer_windows_options_wait_for_their_build() {
    let s = Simulated {
        build: 19_045,
        ..Default::default()
    };
    for setting in [Setting::Windowed, Setting::EndTask] {
        let card = OptionState::inspect(&s, setting);
        assert!(!card.enabled && !card.ready);
        assert_eq!(card.status, Failure::Unsupported.message());
    }
    assert!(OptionState::inspect(&s, Setting::Transparency).enabled);
}

#[test]
fn power_mode_replaces_missing_high_performance() {
    let mut s = Simulated {
        high_installed: false,
        ..Default::default()
    };
    s.current.insert(Key::PowerMode, Value::Scheme(0));
    let card = OptionState::inspect(&s, Setting::Power);
    assert_eq!(card.title(), "Modo de energía");
    assert!(card.enabled, "{}", card.status);
    assert_eq!(card.destination, "Máximo rendimiento");
    card.execute(&mut s).unwrap();
    assert_eq!(s.current[&Key::PowerMode], Value::Scheme(BEST_PERFORMANCE));
    // Con el respaldo guardado, la tarjeta sigue usando el modo aunque aparezca el plan.
    s.high_installed = true;
    let back = OptionState::inspect(&s, Setting::Power);
    assert!(back.undo && back.title() == "Modo de energía");
    back.execute(&mut s).unwrap();
    assert_eq!(s.current[&Key::PowerMode], Value::Scheme(0));
    assert!(s.backups.is_empty());
}

#[test]
fn optimize_everything_then_restore_everything() {
    let mut s = Simulated::default();
    let before = s.current.clone();
    let quick = Optimizer::global_plan(&s, &QUICK, false).unwrap();
    assert!(!quick.undo);
    // Solo entran ajustes recomendados; nunca los que cambian el aspecto.
    assert!(quick.entries.iter().all(|c| QUICK.contains(&c.setting)));
    assert!(
        quick
            .entries
            .iter()
            .all(|c| c.setting != Setting::Transparency)
    );
    let results = quick.run(&mut s);
    assert!(results.iter().all(|r| r.0), "{results:?}");
    assert!(Optimizer::global_plan(&s, &QUICK, false).is_none());
    let all = Optimizer::global_plan(&s, &ALL.concat(), true).unwrap();
    assert_eq!(all.entries.len(), results.len());
    let undo = all.run(&mut s);
    assert!(undo.iter().all(|r| r.0), "{undo:?}");
    assert_eq!(s.current, before);
    assert!(s.backups.is_empty());
}
