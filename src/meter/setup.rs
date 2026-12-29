//! Con qué ajustes se hizo una medición. Al comparar dos se puede decir qué
//! cambió entre ellas, y no solo si el juego va mejor o peor.
use crate::{
    lag::Item,
    optimize::{self, Setting},
    turbo::{Row, State as Stage, catalog},
};

/// Ajustes de Windows que influyen en los FPS y su nombre en el registro.
const WINDOWS: [(&str, Setting); 4] = [
    ("win-game", Setting::Gaming),
    ("win-power", Setting::Power),
    ("win-windowed", Setting::Windowed),
    ("win-capture", Setting::Capture),
];
const PROFILE: &str = "Perfil FPS";
const GRAPHICS: (&str, &str) = ("game-graphics", "Perfil gráfico del juego");

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    /// Se jugaba con el Perfil FPS.
    pub boosted: bool,
    /// Ancho, alto y frecuencia de la pantalla durante la partida.
    pub screen: Option<(u32, u32, u32)>,
    /// Versión del controlador de NVIDIA, sin el punto.
    pub driver: Option<u32>,
    /// Compilación y revisión de Windows.
    pub windows: Option<(u32, u32)>,
    /// Códigos de los ajustes activos, o `None` si no dio tiempo a leerlos.
    pub tweaks: Option<Vec<&'static str>>,
}

/// Una diferencia entre dos mediciones.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// Se activó o se quitó un ajuste, con su nombre visible.
    On(&'static str),
    Off(&'static str),
    Screen(String),
    Driver(String),
    Windows,
}

/// Código y nombre de un ajuste que la app conoce.
fn known(code: &str) -> Option<(&'static str, &'static str)> {
    let windows = WINDOWS.iter().find(|(c, _)| *c == code);
    let windows = windows.map(|(code, setting)| (*code, setting.title()));
    let own = (code == GRAPHICS.0).then_some(GRAPHICS);
    let tweak = || catalog::find(code).map(|tweak| (tweak.code, tweak.title));
    windows.or(own).or_else(tweak)
}

/// Ajustes activos de Windows, de la gráfica y del juego.
pub fn active(rows: &[Row], graphics: bool) -> Vec<&'static str> {
    let on = |stage| matches!(stage, Stage::Applied | Stage::Already);
    let settings = WINDOWS.map(|(_, setting)| setting);
    let options = optimize::inspect(&settings);
    let windows = WINDOWS.iter().zip(&options);
    let windows = windows.filter(|(_, option)| on(Item::Windows(option).stage()));
    let tweaks = rows
        .iter()
        .filter(|row| on(row.state) && row.tweak.risk != catalog::Risk::Repair);
    windows
        .map(|((code, _), _)| *code)
        .chain(tweaks.map(|row| row.tweak.code))
        .chain(graphics.then_some(GRAPHICS.0))
        .collect()
}

impl Setup {
    /// Qué ha cambiado desde `before`. Lo que no se sabe no se compara.
    pub fn changes(&self, before: &Self) -> Vec<Change> {
        let mut out = vec![];
        match (self.boosted, before.boosted) {
            (true, false) => out.push(Change::On(PROFILE)),
            (false, true) => out.push(Change::Off(PROFILE)),
            _ => {}
        }
        if let (Some(now), Some(old)) = (self.screen, before.screen)
            && now != old
        {
            let (w, h, hz) = now;
            out.push(Change::Screen(format!("{w} × {h} · {hz} Hz")));
        }
        if let (Some(now), Some(old)) = (&self.tweaks, &before.tweaks) {
            let missing = |from: &[&'static str], list: &[&'static str]| -> Vec<&'static str> {
                let gone = list.iter().filter(|code| !from.contains(code));
                gone.filter_map(|code| known(code))
                    .map(|(_, title)| title)
                    .collect()
            };
            out.extend(missing(old, now).into_iter().map(Change::On));
            out.extend(missing(now, old).into_iter().map(Change::Off));
        }
        if let (Some(now), Some(old)) = (self.driver, before.driver)
            && now != old
        {
            out.push(Change::Driver(format!("{}.{:02}", now / 100, now % 100)));
        }
        if let (Some(now), Some(old)) = (self.windows, before.windows)
            && now != old
        {
            out.push(Change::Windows);
        }
        out
    }

    pub(super) fn encode(&self) -> String {
        let mut out: Vec<String> = vec![];
        if self.boosted {
            out.push("p".into());
        }
        if let Some((w, h, hz)) = self.screen {
            out.push(format!("s{w}x{h}x{hz}"));
        }
        if let Some(driver) = self.driver {
            out.push(format!("d{driver}"));
        }
        if let Some((build, revision)) = self.windows {
            out.push(format!("w{build}x{revision}"));
        }
        if let Some(tweaks) = &self.tweaks {
            out.push("t".into());
            out.extend(tweaks.iter().map(|code| format!("+{code}")));
        }
        out.join(",")
    }
    /// Lo que no se entiende se da por desconocido.
    pub(super) fn decode(text: &str) -> Self {
        let mut out = Self::default();
        let numbers =
            |text: &str| -> Vec<u32> { text.split('x').filter_map(|n| n.parse().ok()).collect() };
        for field in text.split(',') {
            let mut letters = field.chars();
            let kind = letters.next();
            let rest = letters.as_str();
            match (kind, numbers(rest).as_slice()) {
                (Some('p'), _) => out.boosted = true,
                (Some('s'), &[w, h, hz]) => out.screen = Some((w, h, hz)),
                (Some('d'), &[driver]) => out.driver = Some(driver),
                (Some('w'), &[build, revision]) => out.windows = Some((build, revision)),
                (Some('t'), _) => out.tweaks = Some(vec![]),
                (Some('+'), _) => {
                    if let (Some(tweaks), Some((code, _))) = (&mut out.tweaks, known(rest)) {
                        tweaks.push(code);
                    }
                }
                _ => {}
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Setup {
        Setup {
            boosted: true,
            screen: Some((1920, 1080, 164)),
            driver: Some(59_186),
            windows: Some((26_100, 7462)),
            tweaks: Some(vec!["win-game", "nv-queue"]),
        }
    }

    #[test]
    fn differences_are_named() {
        let now = full();
        let before = Setup {
            boosted: false,
            screen: Some((2560, 1440, 164)),
            driver: Some(55_176),
            windows: Some((26_100, 6899)),
            tweaks: Some(vec!["nv-power", "win-game"]),
        };
        let nvidia = |code| catalog::find(code).unwrap().title;
        assert_eq!(
            now.changes(&before),
            [
                Change::On(PROFILE),
                Change::Screen("1920 × 1080 · 164 Hz".into()),
                Change::On(nvidia("nv-queue")),
                Change::Off(nvidia("nv-power")),
                Change::Driver("591.86".into()),
                Change::Windows,
            ]
        );
        assert!(now.changes(&now).is_empty());
    }

    /// Las mediciones antiguas solo guardaban si estaba el Perfil FPS.
    #[test]
    fn what_is_not_known_is_not_compared() {
        let old = Setup::default();
        assert_eq!(full().changes(&old), [Change::On(PROFILE)]);
        let same = Setup {
            boosted: true,
            ..Default::default()
        };
        assert!(full().changes(&same).is_empty());
    }

    #[test]
    fn setups_survive_the_registry() {
        for setup in [full(), Setup::default()] {
            assert_eq!(Setup::decode(&setup.encode()), setup);
        }
        // Un ajuste que la app ya no tiene se olvida; lo demás se conserva.
        let odd = Setup::decode("p,s1x2,dx,t,+ya-no-existe,+nv-power,zz");
        assert_eq!(odd.tweaks, Some(vec!["nv-power"]));
        assert!(odd.boosted && odd.screen.is_none() && odd.driver.is_none());
    }
}
