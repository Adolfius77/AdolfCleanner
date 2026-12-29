//! Últimas mediciones de cada juego, para comparar antes y después. Se guardan
//! solo cifras, los ajustes con que se midió y el nombre del juego en
//! `HKCU\Software\Pulso\MedidasV2`. Las de versiones anteriores se siguen leyendo.
use super::{
    frames::Stats,
    limit::Limit,
    setup::{Change, Setup},
};
use windows::{
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
    core::{HSTRING, PCWSTR, PWSTR, w},
};

const KEY: PCWSTR = w!("Software\\Pulso\\MedidasV2");
/// Formato de las versiones anteriores a la 0.9: sin ajustes ni tirones.
const OLD_KEY: PCWSTR = w!("Software\\Pulso\\Medidas");
const SEP: char = '|';
/// Mediciones que se conservan por juego.
const KEPT: usize = 8;
/// Juegos distintos que se leen, por si el registro tuviera datos anómalos.
const MAX_GAMES: u32 = 200;
/// Entre dos partidas iguales los FPS ya varían esto.
const NOISE: i32 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub stats: Stats,
    /// Segundos desde 1970.
    pub when: u64,
    pub limit: Option<Limit>,
    pub setup: Setup,
}

/// Mediciones de un juego, de la más reciente a la más antigua.
#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    /// Ejecutable en minúsculas: identifica al juego entre sesiones.
    pub exe: String,
    pub name: String,
    pub records: Vec<Record>,
}

/// Las últimas mediciones frente a las hechas antes con otros ajustes.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub now: Stats,
    pub before: Stats,
    pub changes: Vec<Change>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Better,
    Same,
    Worse,
}
impl Comparison {
    /// Diferencia de FPS en porcentaje.
    pub fn gain(&self) -> i32 {
        ((self.now.average / self.before.average.max(1.) - 1.) * 100.).round() as i32
    }
    pub fn verdict(&self) -> Verdict {
        match self.gain() {
            NOISE.. => Verdict::Better,
            n if n <= -NOISE => Verdict::Worse,
            _ => Verdict::Same,
        }
    }
}

/// Media de varias mediciones iguales: cuantas más, menos influye el azar.
fn mean(records: &[&Record]) -> Stats {
    let count = records.len().max(1) as f32;
    let sum = |of: fn(&Stats) -> f32| records.iter().map(|r| of(&r.stats)).sum::<f32>() / count;
    Stats {
        average: sum(|s| s.average),
        low: sum(|s| s.low),
        stutters: sum(|s| s.stutters as f32).round() as u32,
    }
}

impl Game {
    /// Compara lo último con lo anterior hecho con otros ajustes. Repetir una
    /// medición sin cambiar nada la hace más fiable en lugar de sustituirla.
    pub fn compare(&self) -> Option<Comparison> {
        let last = self.records.first()?;
        let same = |a: &Record, b: &Record| a.setup.changes(&b.setup).is_empty();
        let split = self.records.iter().position(|r| !same(last, r))?;
        let (now, rest) = self.records.split_at(split);
        let other = &rest[0];
        let before = rest.iter().take_while(|r| same(other, r));
        Some(Comparison {
            now: mean(&now.iter().collect::<Vec<_>>()),
            before: mean(&before.collect::<Vec<_>>()),
            changes: last.setup.changes(&other.setup),
        })
    }
    fn encode(&self) -> String {
        let mut out: String = self.name.chars().filter(|c| *c != SEP).take(80).collect();
        for r in self.records.iter().take(KEPT) {
            let limit = r.limit.map_or_else(|| "-".into(), Limit::encode);
            out.push_str(&format!(
                "{SEP}{:.1};{:.1};{};{};{limit};{}",
                r.stats.average,
                r.stats.low,
                r.stats.stutters,
                r.when,
                r.setup.encode()
            ));
        }
        out
    }
    fn decode(exe: &str, text: &str, record: fn(&str) -> Option<Record>) -> Option<Self> {
        let mut parts = text.split(SEP);
        let name = parts.next()?.to_owned();
        let records: Vec<_> = parts.take(KEPT).filter_map(record).collect();
        (valid(exe) && !name.is_empty() && !records.is_empty()).then(|| Self {
            exe: exe.to_lowercase(),
            name,
            records,
        })
    }
}

fn fps(text: &str) -> Option<f32> {
    let value = text.parse::<f32>().ok();
    value.filter(|v| (0. ..10_000.).contains(v))
}
fn record(text: &str) -> Option<Record> {
    let fields: Vec<_> = text.split(';').collect();
    let &[average, low, stutters, when, limit, setup] = fields.as_slice() else {
        return None;
    };
    Some(Record {
        stats: Stats {
            average: fps(average)?,
            low: fps(low)?,
            stutters: stutters.parse().ok()?,
        },
        when: when.parse().ok()?,
        limit: Limit::decode(limit),
        setup: Setup::decode(setup),
    })
}
/// De una medición antigua solo se sabe si se jugaba con el Perfil FPS.
fn old_record(text: &str) -> Option<Record> {
    let fields: Vec<_> = text.split(';').collect();
    let &[average, low, when, boosted] = fields.as_slice() else {
        return None;
    };
    Some(Record {
        stats: Stats {
            average: fps(average)?,
            low: fps(low)?,
            stutters: 0,
        },
        when: when.parse().ok()?,
        limit: None,
        setup: Setup {
            boosted: boosted == "1",
            ..Default::default()
        },
    })
}

fn valid(exe: &str) -> bool {
    exe.len() <= 80 && exe.ends_with(".exe") && !exe.contains(['\\', '/', ':', SEP])
}

/// Añade una medición al principio y conserva solo las últimas.
pub fn add(games: &mut Vec<Game>, exe: &str, name: &str, record: Record) {
    let exe = exe.to_lowercase();
    let at = games.iter().position(|g| g.exe == exe);
    let mut game = match at {
        Some(i) => games.remove(i),
        None => Game {
            exe,
            name: String::new(),
            records: vec![],
        },
    };
    game.name = name.into();
    game.records.insert(0, record);
    game.records.truncate(KEPT);
    save(&game);
    games.insert(0, game);
}

fn save(game: &Game) {
    // Las pruebas no escriben en el registro del usuario.
    if cfg!(test) || !valid(&game.exe) {
        return;
    }
    let value: Vec<u16> = game.encode().encode_utf16().chain([0]).collect();
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            KEY,
            &HSTRING::from(&game.exe),
            REG_SZ.0,
            Some(value.as_ptr().cast()),
            (value.len() * 2) as u32,
        );
    }
}

/// Juegos medidos, primero el último.
pub fn load() -> Vec<Game> {
    if cfg!(test) {
        return vec![];
    }
    merge(read(KEY, record), read(OLD_KEY, old_record))
}
/// Los juegos que aún no se han vuelto a medir conservan su historial antiguo.
fn merge(mut games: Vec<Game>, old: Vec<Game>) -> Vec<Game> {
    for game in old {
        if !games.iter().any(|g| g.exe == game.exe) {
            games.push(game);
        }
    }
    games.sort_by_key(|g| std::cmp::Reverse(g.records[0].when));
    games
}
fn read(path: PCWSTR, record: fn(&str) -> Option<Record>) -> Vec<Game> {
    let mut games = vec![];
    let mut key = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, path, None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return games;
        }
        let mut data = vec![0u16; 8192];
        for i in 0..MAX_GAMES {
            let mut name = [0u16; 128];
            let mut length = name.len() as u32;
            let mut size = size_of_val(data.as_slice()) as u32;
            let mut kind = 0;
            let code = RegEnumValueW(
                key,
                i,
                Some(PWSTR(name.as_mut_ptr())),
                &mut length,
                None,
                Some(&mut kind),
                Some(data.as_mut_ptr().cast()),
                Some(&mut size),
            );
            if code != ERROR_SUCCESS {
                break;
            }
            let text = String::from_utf16_lossy(&data[..size as usize / 2]);
            let exe = String::from_utf16_lossy(&name[..length as usize]);
            if kind == REG_SZ.0
                && let Some(game) = Game::decode(&exe, text.trim_end_matches('\0'), record)
            {
                games.push(game);
            }
        }
        let _ = RegCloseKey(key);
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(average: f32, when: u64, setup: Setup) -> Record {
        Record {
            stats: Stats {
                average,
                low: average / 2.,
                stutters: 3,
            },
            when,
            limit: Some(Limit::Cap(144)),
            setup,
        }
    }
    fn with(tweaks: &[&'static str]) -> Setup {
        Setup {
            tweaks: Some(tweaks.to_vec()),
            ..Default::default()
        }
    }

    #[test]
    fn text_round_trip() {
        let game = Game {
            exe: "juego.exe".into(),
            name: "Juego ñ".into(),
            records: vec![
                at(84., 1_766_400_000, with(&["nv-power", "win-game"])),
                at(62., 1_766_300_000, Setup::default()),
            ],
        };
        // El nombre del ejecutable no distingue mayúsculas.
        let back = Game::decode("Juego.exe", &game.encode(), record);
        assert_eq!(back, Some(game));
        for bad in [
            "",
            "Juego",
            "Juego|x;1;0;2;-;",
            "Juego|1;2;3",
            "Juego|-1;2;0;3;-;p",
        ] {
            assert_eq!(Game::decode("juego.exe", bad, record), None, "{bad}");
        }
        assert_eq!(Game::decode(r"c:\juego.exe", "J|1;2;0;3;-;p", record), None);
        // Todos los datos de un juego caben en lo que se lee del registro.
        let codes: Vec<_> = crate::turbo::catalog::TWEAKS
            .iter()
            .map(|t| t.code)
            .collect();
        let long = Setup {
            boosted: true,
            screen: Some((3840, 2160, 240)),
            driver: Some(59_186),
            windows: Some((26_200, 7462)),
            tweaks: Some(codes),
        };
        let game = Game {
            exe: "a.exe".into(),
            name: "x".repeat(80),
            records: vec![at(9999., u64::MAX, long); KEPT],
        };
        assert!(game.encode().len() < 8000);
    }

    #[test]
    fn older_measures_are_still_read() {
        let old = Game::decode(
            "a.exe",
            "A|84.0;40.1;1766400000;1|60;30;1766300000;0",
            old_record,
        );
        let old = old.unwrap();
        assert!(old.records[0].setup.boosted && !old.records[1].setup.boosted);
        assert_eq!(old.compare().unwrap().gain(), 40);
        let mut other = old.clone();
        other.exe = "b.exe".into();
        let newer = Game {
            records: vec![at(99., 1_766_500_000, with(&[]))],
            ..old.clone()
        };
        let all = merge(vec![newer.clone()], vec![old, other.clone()]);
        assert_eq!(all, [newer, other]);
    }

    #[test]
    fn only_the_latest_are_kept() {
        let mut games = vec![];
        for i in 0..KEPT as u64 + 4 {
            add(&mut games, "A.exe", "A", at(60., i, Setup::default()));
        }
        add(&mut games, "b.exe", "B", at(30., 99, Setup::default()));
        assert_eq!((games[0].name.as_str(), games.len()), ("B", 2));
        assert_eq!(games[1].records.len(), KEPT);
        assert_eq!(games[1].records[0].when, KEPT as u64 + 3);
    }

    #[test]
    fn a_change_is_compared_with_what_was_before() {
        let mut games = vec![];
        let mut measure = |average, setup| {
            add(&mut games, "a.exe", "A", at(average, 1, setup));
            games[0].compare()
        };
        assert!(measure(50., with(&[])).is_none());
        // Repetir sin cambiar nada afina la media.
        assert!(measure(54., with(&[])).is_none());
        let first = measure(65., with(&["nv-power"])).unwrap();
        assert_eq!((first.before.average, first.gain()), (52., 25));
        assert_eq!(first.verdict(), Verdict::Better);
        assert_eq!(first.changes.len(), 1);
        let again = measure(63., with(&["nv-power"])).unwrap();
        assert_eq!(again.now.average, 64.);
        // Otro ajuste se compara con el grupo anterior, no con el primero.
        let next = measure(65., with(&["nv-power", "nv-queue"])).unwrap();
        assert_eq!((next.before.average, next.verdict()), (64., Verdict::Same));
        let worse = measure(40., with(&["nv-queue"])).unwrap();
        assert_eq!(worse.verdict(), Verdict::Worse);
        assert!(matches!(worse.changes[0], Change::Off(_)));
    }
}
