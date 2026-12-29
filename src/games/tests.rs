use super::{
    catalog::{FORTNITE_DIR, LATENCY, PROFILES, Place, Profile, TITLES, title},
    locate::{accounts, newest, unreal},
    *,
};
use std::fs;

const UNREAL: &Profile = &PROFILES[0];
const BACKUP: &str = UNREAL.backup;

const INI: &str = "\u{feff}[ScalabilityGroups]\r\nsg.ResolutionQuality=100.000000\r\nsg.ShadowQuality = 3  ; nota\r\nsg.PostProcessQuality=2\r\nsg.EffectsQuality=3\r\nsg.FoliageQuality=1\r\nsg.GlobalIlluminationQuality=2\r\nsg.ReflectionQuality=3\r\nsg.ShadingQuality=2\r\nsg.TextureQuality=4\r\n[Controls]\r\nsg.ShadowQuality=4\r\nMouse=5";

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = crate::cleanup::temp_dir().unwrap().join(format!(
            "adolf-graphics-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let this = Self(dir);
        fs::create_dir_all(this.dir()).unwrap();
        fs::write(this.file(), INI).unwrap();
        this
    }
    fn dir(&self) -> PathBuf {
        self.0.join(r"Demo\Saved\Config\Windows")
    }
    fn file(&self) -> PathBuf {
        self.dir().join(UNREAL.file)
    }
    fn read(&self) -> String {
        fs::read_to_string(self.file()).unwrap()
    }
    fn game(&self) -> Game {
        unreal(UNREAL, &self.0).pop().unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn sample() -> Vec<Game> {
    let f = Fixture::new();
    let mut game = f.game();
    game.name = "Sifu".into();
    let mut protected = game.clone();
    protected.name = "Pal".into();
    protected.readonly = true;
    let mut saved = game.clone();
    saved.name = "Pacify".into();
    let changes = game.changes(Preset::Fast);
    saved.values = plan::parse(UNREAL, &plan::edit(INI.into(), &changes).unwrap()).unwrap();
    saved.restore = Some(
        plan::undo(UNREAL, &saved.values, &plan::encode(&changes))
            .unwrap()
            .0,
    );
    saved.backup = Some(saved.stamp);
    vec![game, fortnite(), saved, protected]
}
/// Fortnite con su archivo protegido, como lo dejan muchos jugadores.
fn fortnite() -> Game {
    let (name, before, ..) = FILES[0];
    let profile = PROFILES.iter().find(|p| p.name == name).unwrap();
    let f = Fixture::new();
    let file = f.0.join(profile.file);
    fs::write(&file, before).unwrap();
    lock(&file, true);
    let game = newest(profile, vec![f.0.clone()]).unwrap();
    lock(&file, false);
    game
}

#[test]
fn profiles_only_lower_existing_values() {
    let text = "[ScalabilityGroups]\nsg.ResolutionQuality=0\nsg.ShadowQuality=1\nsg.EffectsQuality=2\nsg.Something=4";
    let parse = |text: &str| plan::parse(UNREAL, text);
    let values = parse(text).unwrap();
    let balanced = plan::plan(&values, Preset::Balanced);
    assert_eq!(balanced.len(), 1);
    let fast = plan::plan(&values, Preset::Fast);
    assert_eq!(fast.len(), 2);
    let result = plan::edit(text.into(), &fast).unwrap();
    assert!(result.contains("sg.ResolutionQuality=0"));
    assert!(result.contains("sg.Something=4"));
    assert!(parse(&format!("{text}\nSG.SHADOWQUALITY=4")).is_none());
    assert!(parse(&format!("{text}\n[ScalabilityGroups]")).is_none());
    // Un valor desconocido se respeta y no impide ajustar los demás.
    let odd = parse(&format!("{text}\nsg.ReflectionQuality=NaN")).unwrap();
    assert_eq!(plan::plan(&odd, Preset::Fast), fast);
    assert!(parse("[Other]\nsg.ResolutionQuality=100").is_none());
}

#[test]
fn persisted_restore_preserves_every_unrelated_byte() {
    for (preset, scale) in [(Preset::Balanced, "85"), (Preset::Fast, "70")] {
        let f = Fixture::new();
        let before = f.game();
        before.write(preset, true).unwrap();
        assert!(before.write(preset, true).is_err());
        let after = f.read();
        assert!(after.contains(&format!("sg.ResolutionQuality={scale}\r\n")));
        assert!(after.ends_with("[Controls]\r\nsg.ShadowQuality=4\r\nMouse=5"));
        let data = fs::read_to_string(f.dir().join(BACKUP)).unwrap();
        assert!(!data.contains("Mouse"));
        assert!(!data.contains("Controls"));
        let restored = f.game();
        assert!(restored.saved());
        restored.write(Preset::Balanced, false).unwrap();
        assert_eq!(f.read(), INI);
        assert!(!f.dir().join(BACKUP).exists());
    }
}

#[test]
fn other_edits_survive_and_conflicts_require_review() {
    let f = Fixture::new();
    f.game().write(Preset::Fast, true).unwrap();
    let stale = f.game();
    let changed = f
        .read()
        .replace("Mouse=5", "Mouse=7")
        .replace("Quality=70", "Quality=90.0");
    fs::write(f.file(), &changed).unwrap();
    assert!(stale.write(Preset::Fast, true).is_err());
    let current = f.game();
    assert!(current.conflict);
    assert!(current.write(Preset::Fast, false).is_err());
    assert_eq!(changed, f.read());
    current.write(Preset::Balanced, true).unwrap();
    assert_eq!(f.read(), INI.replace("Mouse=5", "Mouse=7"));
}

#[test]
fn reject_unknown_backups_and_links() {
    let f = Fixture::new();
    let game = f.game();
    fs::write(
        f.dir().join(BACKUP),
        "AdolfCleanner/Graphics/1\nsg.ShadowQuality 4 0\nexec 4 0\n",
    )
    .unwrap();
    assert!(game.write(Preset::Fast, true).is_err());
    assert!(f.game().damaged);
    assert!(f.game().write(Preset::Fast, true).is_err());
    fs::hard_link(f.file(), f.0.join("link")).unwrap();
    assert!(unreal(UNREAL, &f.0).is_empty());
    assert_eq!(f.read(), INI);
}

#[test]
fn respects_readonly_and_stale_preview() {
    let f = Fixture::new();
    let game = f.game();
    let original = f.file().metadata().unwrap().permissions();
    let mut locked = original.clone();
    locked.set_readonly(true);
    fs::set_permissions(f.file(), locked).unwrap();
    assert!(f.game().readonly);
    assert!(game.write(Preset::Balanced, true).is_err());
    assert!(!f.dir().join(BACKUP).exists());
    fs::set_permissions(f.file(), original).unwrap();
}

#[test]
fn interruption_between_backup_and_replace_is_recoverable() {
    let f = Fixture::new();
    let changes = f.game().changes(Preset::Fast);
    let path = f.dir().join(BACKUP);
    storage::save(&path, &plan::encode(&changes)).unwrap();
    assert!(storage::save(&path, "otra copia").is_err());
    let game = f.game();
    assert!(game.saved() && !game.conflict);
    game.write(Preset::Balanced, false).unwrap();
    assert_eq!(f.read(), INI);
    assert!(!path.exists());
}

#[test]
fn restore_handles_normalized_resolution_and_game_options() {
    let f = Fixture::new();
    f.game().write(Preset::Balanced, true).unwrap();
    let edited = f
        .read()
        .replace("Quality=85\r", "Quality=85.000000\r")
        .replace("Mouse=5", "Mouse=8");
    fs::write(f.file(), edited).unwrap();
    let updated = f.game();
    assert!(!updated.conflict);
    updated.write(Preset::Fast, false).unwrap();
    assert_eq!(f.read(), INI.replace("Mouse=5", "Mouse=8"));
}

#[test]
fn preserves_changes_whenever_a_preview_is_stale() {
    let f = Fixture::new();
    let game = f.game();
    let user_edit = INI.replace("Mouse=5", "Mouse=10");
    fs::write(f.file(), &user_edit).unwrap();
    assert!(game.write(Preset::Fast, true).is_err());
    assert_eq!(f.read(), user_edit);
    assert!(!f.dir().join(BACKUP).exists());
}

#[test]
#[ignore = "Diagnóstico de solo lectura sobre las carpetas locales"]
fn local_inventory() {
    let start = std::time::Instant::now();
    let games = scan();
    for g in &games {
        println!(
            "{} · {} · equilibrado {} · rápido {}",
            g.name,
            g.variant,
            g.change_count(Preset::Balanced),
            g.change_count(Preset::Fast)
        );
    }
    println!(
        "Detectados {} · equilibrado {} · rápidos {} · protegidos {} · {:?}",
        games.len(),
        games
            .iter()
            .filter(|g| g.available(Preset::Balanced))
            .count(),
        games.iter().filter(|g| g.available(Preset::Fast)).count(),
        games.iter().filter(|g| g.readonly).count(),
        start.elapsed()
    );
}

/// Fragmentos con la forma exacta en que cada juego guarda sus gráficos.
const FILES: [(&str, &str, &str, &str); 9] = [
    (
        "Fortnite",
        "[/Script/FortniteGame.FortGameUserSettings]\r\nbMotionBlur=True\r\nbShowGrass=True\r\nLatencyTweak2=1\r\nbUseNanite=True\r\n\r\n[ScalabilityGroups]\r\nsg.ResolutionQuality=100\r\nsg.ViewDistanceQuality=3\r\nsg.ShadowQuality=3\r\nsg.TextureQuality=3\r\n\r\n[D3DRHIPreference]\r\nPreferredRHI=dx12\r\nPreferredFeatureLevel=sm6\r\n",
        "[/Script/FortniteGame.FortGameUserSettings]\r\nbMotionBlur=False\r\nbShowGrass=True\r\nLatencyTweak2=1\r\nbUseNanite=False\r\n\r\n[ScalabilityGroups]\r\nsg.ResolutionQuality=100\r\nsg.ViewDistanceQuality=1\r\nsg.ShadowQuality=0\r\nsg.TextureQuality=3\r\n\r\n[D3DRHIPreference]\r\nPreferredRHI=dx11\r\nPreferredFeatureLevel=es31\r\n",
        "[/Script/FortniteGame.FortGameUserSettings]\r\nbMotionBlur=False\r\nbShowGrass=False\r\nLatencyTweak2=1\r\nbUseNanite=False\r\n\r\n[ScalabilityGroups]\r\nsg.ResolutionQuality=85\r\nsg.ViewDistanceQuality=0\r\nsg.ShadowQuality=0\r\nsg.TextureQuality=3\r\n\r\n[D3DRHIPreference]\r\nPreferredRHI=dx11\r\nPreferredFeatureLevel=es31\r\n",
    ),
    (
        "GTA V",
        "<Settings>\r\n  <version value=\"27\" />\r\n  <graphics>\r\n    <Tessellation value=\"3\" />\r\n    <ShadowQuality value=\"3\" />\r\n    <GrassQuality value=\"3\" />\r\n    <MSAA value=\"4\" />\r\n    <TextureQuality value=\"2\" />\r\n    <UltraShadows_Enabled value=\"true\" />\r\n    <CityDensity value=\"1.000000\" />\r\n  </graphics>\r\n  <video>\r\n    <VSync value=\"1\" />\r\n  </video>\r\n</Settings>\r\n",
        "<Settings>\r\n  <version value=\"27\" />\r\n  <graphics>\r\n    <Tessellation value=\"1\" />\r\n    <ShadowQuality value=\"1\" />\r\n    <GrassQuality value=\"1\" />\r\n    <MSAA value=\"0\" />\r\n    <TextureQuality value=\"2\" />\r\n    <UltraShadows_Enabled value=\"false\" />\r\n    <CityDensity value=\"0.500000\" />\r\n  </graphics>\r\n  <video>\r\n    <VSync value=\"1\" />\r\n  </video>\r\n</Settings>\r\n",
        "<Settings>\r\n  <version value=\"27\" />\r\n  <graphics>\r\n    <Tessellation value=\"0\" />\r\n    <ShadowQuality value=\"1\" />\r\n    <GrassQuality value=\"0\" />\r\n    <MSAA value=\"0\" />\r\n    <TextureQuality value=\"2\" />\r\n    <UltraShadows_Enabled value=\"false\" />\r\n    <CityDensity value=\"0.000000\" />\r\n  </graphics>\r\n  <video>\r\n    <VSync value=\"0\" />\r\n  </video>\r\n</Settings>\r\n",
    ),
    (
        "FiveM",
        "<Settings>\n  <graphics>\n    <PostFX value=\"3\"></PostFX>\n    <MaxLodScale value=\"1.000000\"></MaxLodScale>\n  </graphics>\n</Settings>\n",
        "<Settings>\n  <graphics>\n    <PostFX value=\"1\"></PostFX>\n    <MaxLodScale value=\"0.000000\"></MaxLodScale>\n  </graphics>\n</Settings>\n",
        "<Settings>\n  <graphics>\n    <PostFX value=\"0\"></PostFX>\n    <MaxLodScale value=\"0.000000\"></MaxLodScale>\n  </graphics>\n</Settings>\n",
    ),
    (
        "League of Legends",
        "\r\n[General]\r\nWidth=2560\r\nWaitForVerticalSync=0\r\n\r\n[Performance]\r\nShadowQuality=4\r\nFrameCapType=2\r\nEnvironmentQuality=4\r\nEnableFXAA=1\r\nAutoPerformanceSettings=0\r\n[Voice]\r\nShadowQuality=4\r\n",
        "\r\n[General]\r\nWidth=2560\r\nWaitForVerticalSync=0\r\n\r\n[Performance]\r\nShadowQuality=1\r\nFrameCapType=2\r\nEnvironmentQuality=2\r\nEnableFXAA=1\r\nAutoPerformanceSettings=0\r\n[Voice]\r\nShadowQuality=4\r\n",
        "\r\n[General]\r\nWidth=2560\r\nWaitForVerticalSync=0\r\n\r\n[Performance]\r\nShadowQuality=0\r\nFrameCapType=2\r\nEnvironmentQuality=0\r\nEnableFXAA=0\r\nAutoPerformanceSettings=0\r\n[Voice]\r\nShadowQuality=4\r\n",
    ),
    (
        "Minecraft",
        "version:5023\r\nrenderDistance:16\r\ngraphicsPreset:\"fancy\"\r\nrenderClouds:\"true\"\r\nparticles:0\r\ncutoutLeaves:true\r\nmaxFps:240\r\nkey_key.jump:key.keyboard.space\r\n",
        "version:5023\r\nrenderDistance:12\r\ngraphicsPreset:\"custom\"\r\nrenderClouds:\"fast\"\r\nparticles:1\r\ncutoutLeaves:true\r\nmaxFps:240\r\nkey_key.jump:key.keyboard.space\r\n",
        "version:5023\r\nrenderDistance:8\r\ngraphicsPreset:\"custom\"\r\nrenderClouds:\"false\"\r\nparticles:2\r\ncutoutLeaves:false\r\nmaxFps:240\r\nkey_key.jump:key.keyboard.space\r\n",
    ),
    (
        "Rocket League",
        "[SystemSettings]\r\nDynamicShadows=True\r\nMotionBlur=True\r\nDetailMode=2\r\n[SystemSettingsMobile]\r\nMotionBlur=True\r\n",
        "[SystemSettings]\r\nDynamicShadows=True\r\nMotionBlur=False\r\nDetailMode=1\r\n[SystemSettingsMobile]\r\nMotionBlur=True\r\n",
        "[SystemSettings]\r\nDynamicShadows=False\r\nMotionBlur=False\r\nDetailMode=0\r\n[SystemSettingsMobile]\r\nMotionBlur=True\r\n",
    ),
    (
        "Roblox",
        "<roblox version=\"4\">\r\n\t<int name=\"FramerateCap\">-1</int>\r\n\t<token name=\"SavedQualityLevel\">10</token>\r\n</roblox>",
        "<roblox version=\"4\">\r\n\t<int name=\"FramerateCap\">144</int>\r\n\t<token name=\"SavedQualityLevel\">6</token>\r\n</roblox>",
        "<roblox version=\"4\">\r\n\t<int name=\"FramerateCap\">240</int>\r\n\t<token name=\"SavedQualityLevel\">3</token>\r\n</roblox>",
    ),
    (
        "Deadlock",
        "\"video.cfg\"\r\n{\r\n\t\"setting.useadvanced\"\t\t\"0\"\r\n\t\"setting.mat_viewportscale\"\t\t\"1.000000\"\r\n\t\"setting.r_post_bloom\"\t\t\"true\"\r\n\t\"setting.r_low_latency\"\t\t\"1\"\r\n}\r\n",
        "\"video.cfg\"\r\n{\r\n\t\"setting.useadvanced\"\t\t\"1\"\r\n\t\"setting.mat_viewportscale\"\t\t\"0.850000\"\r\n\t\"setting.r_post_bloom\"\t\t\"true\"\r\n\t\"setting.r_low_latency\"\t\t\"1\"\r\n}\r\n",
        "\"video.cfg\"\r\n{\r\n\t\"setting.useadvanced\"\t\t\"1\"\r\n\t\"setting.mat_viewportscale\"\t\t\"0.700000\"\r\n\t\"setting.r_post_bloom\"\t\t\"false\"\r\n\t\"setting.r_low_latency\"\t\t\"1\"\r\n}\r\n",
    ),
    (
        "Apex Legends",
        "\"VideoConfig\"\r\n{\r\n\t\"setting.volumetric_lighting\"\t\"1\"\r\n\t\"setting.mat_antialias_mode\"\t\"12\"\r\n}\r\n",
        "\"VideoConfig\"\r\n{\r\n\t\"setting.volumetric_lighting\"\t\"0\"\r\n\t\"setting.mat_antialias_mode\"\t\"12\"\r\n}\r\n",
        "\"VideoConfig\"\r\n{\r\n\t\"setting.volumetric_lighting\"\t\"0\"\r\n\t\"setting.mat_antialias_mode\"\t\"0\"\r\n}\r\n",
    ),
];

#[test]
fn every_catalogue_game_round_trips() {
    for (name, before, balanced, fast) in FILES {
        let profile = PROFILES.iter().find(|p| p.name == name).unwrap();
        let f = Fixture::new();
        let dir = f.0.join("Juego");
        fs::create_dir(&dir).unwrap();
        let file = dir.join(profile.file);
        let game = || newest(profile, vec![f.0.join("Otra"), dir.clone()]).unwrap();
        for (preset, expected) in [(Preset::Balanced, balanced), (Preset::Fast, fast)] {
            fs::write(&file, before).unwrap();
            assert_eq!(game().name, name);
            game().write(preset, true).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), expected, "{name}");
            // Con el perfil puesto solo se ofrece restaurar, sin conflictos.
            let applied = game();
            assert!(applied.saved() && !applied.conflict && !applied.damaged);
            applied.write(preset, false).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), before, "{name}");
            assert!(!dir.join(profile.backup).exists());
        }
        // Con todo al mínimo no hay nada que proponer.
        fs::write(&file, fast).unwrap();
        assert!(!game().available(Preset::Fast), "{name}");
    }
}

/// Tras una actualización, el archivo que cuenta es el que el juego usa ahora.
#[test]
fn the_file_in_use_wins_over_an_old_copy() {
    let deadlock = PROFILES.iter().find(|p| p.name == "Deadlock").unwrap();
    let f = Fixture::new();
    let text = |scale| {
        format!("\"video.cfg\"\r\n{{\r\n\t\"setting.mat_viewportscale\"\t\t\"{scale}\"\r\n}}\r\n")
    };
    let folders = ["Copia", "Cuenta"].map(|name| f.0.join(name));
    for (dir, (scale, age)) in folders.iter().zip([("1", 90), ("0.9", 1)]) {
        fs::create_dir(dir).unwrap();
        let path = dir.join(deadlock.file);
        fs::write(&path, text(scale)).unwrap();
        let time = std::time::SystemTime::now() - std::time::Duration::from_secs(age * 86_400);
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(time).unwrap();
    }
    let game = newest(deadlock, folders.to_vec()).unwrap();
    assert_eq!(game.changes(Preset::Fast)[0].value.text, "0.9");
}

#[test]
fn preset_name_alone_is_not_a_change() {
    let minecraft = PROFILES.iter().find(|p| p.name == "Minecraft").unwrap();
    let values = plan::parse(
        minecraft,
        "renderDistance:6\ngraphicsPreset:\"fast\"\nparticles:2\n",
    )
    .unwrap();
    assert!(plan::targets(&values, Preset::Fast).is_empty());
}

#[test]
fn catalogue_names_and_folders_are_safe() {
    for catalogue in [&PROFILES[..], &LATENCY[..]] {
        for (i, p) in catalogue.iter().enumerate() {
            assert!(p.backup.ends_with(".adolf-backup") && p.backup != p.file);
            assert!(!p.file.contains(['\\', '/', ':']));
            assert!(catalogue[..i].iter().all(|o| o.name != p.name));
            if let Place::Local(d)
            | Place::Roaming(d)
            | Place::Documents(d)
            | Place::SavedGames(d)
            | Place::UbisoftUser(d) = p.place
            {
                assert!(!d.contains("..") && !d.contains(':') && !d.starts_with('\\'));
            }
        }
    }
    // Los dos perfiles de un mismo archivo guardan copias separadas.
    for p in &LATENCY {
        assert!(PROFILES.iter().all(|o| o.backup != p.backup));
        assert!(p.relock);
    }
    // Un archivo protegido solo se cambia donde protegerlo es costumbre.
    for p in PROFILES.iter().filter(|p| p.relock) {
        assert_eq!(p.name, "Fortnite");
    }
}

/// El perfil general deja Fortnite al suyo, salvo si hay algo que restaurar.
#[test]
fn fortnite_leaves_the_general_profile_unless_it_was_changed() {
    let f = Fixture::new();
    let dir = f.0.join(FORTNITE_DIR).join(r"Saved\Config\WindowsClient");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(UNREAL.file), INI).unwrap();
    let old = || {
        unreal(UNREAL, &f.0)
            .into_iter()
            .find(|g| g.name == FORTNITE_DIR)
    };
    assert!(old().is_none());
    let game = Game::inspect(UNREAL, &dir, FORTNITE_DIR, "WindowsClient")
        .unwrap()
        .0;
    game.write(Preset::Fast, true).unwrap();
    old().unwrap().write(Preset::Fast, false).unwrap();
    assert!(old().is_none());
    assert_eq!(fs::read_to_string(dir.join(UNREAL.file)).unwrap(), INI);
}

/// Un archivo de Fortnite protegido se cambia, se deshace y sigue protegido.
#[test]
fn a_protected_fortnite_file_stays_protected() {
    let (name, before, balanced, _) = FILES[0];
    let profile = PROFILES.iter().find(|p| p.name == name).unwrap();
    let f = Fixture::new();
    let file = f.0.join(profile.file);
    fs::write(&file, before).unwrap();
    lock(&file, true);
    let game = || newest(profile, vec![f.0.clone()]).unwrap();
    assert!(game().available(Preset::Balanced) && !game().locked());
    game().write(Preset::Balanced, true).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), balanced);
    assert!(game().readonly && game().saved());
    game().write(Preset::Balanced, false).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    assert!(game().readonly);
    lock(&file, false);
}

#[test]
fn folders_are_shown_with_the_name_of_the_game() {
    assert_eq!(title("tslgame"), "PUBG: BATTLEGROUNDS");
    assert_eq!(title("Sifu"), "Sifu");
}

/// Reflex y V-Sync con la forma en que los guarda cada juego: antes, con una
/// gráfica NVIDIA y con cualquier otra.
const LAGGED: [(&str, &str, &str, &str); 11] = [
    (
        "GTA V",
        "<Settings>\r\n  <VSync value=\"1\" />\r\n</Settings>\r\n",
        "<Settings>\r\n  <VSync value=\"0\" />\r\n</Settings>\r\n",
        "<Settings>\r\n  <VSync value=\"0\" />\r\n</Settings>\r\n",
    ),
    (
        "GTA V Enhanced",
        "<Settings>\r\n  <VSync value=\"2\" />\r\n</Settings>\r\n",
        "<Settings>\r\n  <VSync value=\"0\" />\r\n</Settings>\r\n",
        "<Settings>\r\n  <VSync value=\"0\" />\r\n</Settings>\r\n",
    ),
    (
        "FiveM",
        "<Settings>\n  <VSync value=\"2\"></VSync>\n</Settings>\n",
        "<Settings>\n  <VSync value=\"0\"></VSync>\n</Settings>\n",
        "<Settings>\n  <VSync value=\"0\"></VSync>\n</Settings>\n",
    ),
    (
        "Fortnite",
        "[/Script/FortniteGame.FortGameUserSettings]\r\nbLatencyTweak1=False\r\nLatencyTweak2=0\r\nbUseVSync=True\r\n\r\n[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\n",
        "[/Script/FortniteGame.FortGameUserSettings]\r\nbLatencyTweak1=False\r\nLatencyTweak2=1\r\nbUseVSync=False\r\n\r\n[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\n",
        "[/Script/FortniteGame.FortGameUserSettings]\r\nbLatencyTweak1=False\r\nLatencyTweak2=0\r\nbUseVSync=False\r\n\r\n[ScalabilityGroups]\r\nsg.ShadowQuality=3\r\n",
    ),
    (
        "Counter-Strike 2",
        "\"video.cfg\"\r\n{\r\n\t\"setting.mat_vsync\"\t\t\"1\"\r\n\t\"setting.r_low_latency\"\t\t\"0\"\r\n}\r\n",
        "\"video.cfg\"\r\n{\r\n\t\"setting.mat_vsync\"\t\t\"0\"\r\n\t\"setting.r_low_latency\"\t\t\"1\"\r\n}\r\n",
        "\"video.cfg\"\r\n{\r\n\t\"setting.mat_vsync\"\t\t\"0\"\r\n\t\"setting.r_low_latency\"\t\t\"0\"\r\n}\r\n",
    ),
    (
        "Deadlock",
        "\"video.cfg\"\r\n{\r\n\t\"setting.mat_vsync\"\t\t\"1\"\r\n\t\"setting.r_low_latency\"\t\t\"2\"\r\n}\r\n",
        "\"video.cfg\"\r\n{\r\n\t\"setting.mat_vsync\"\t\t\"0\"\r\n\t\"setting.r_low_latency\"\t\t\"2\"\r\n}\r\n",
        "\"video.cfg\"\r\n{\r\n\t\"setting.mat_vsync\"\t\t\"0\"\r\n\t\"setting.r_low_latency\"\t\t\"2\"\r\n}\r\n",
    ),
    (
        "Rainbow Six Siege",
        "[DISPLAY]\r\n; 0 => Disable\r\nNVReflex=0\r\n\r\n[DISPLAY_SETTINGS]\r\nVSync=2\r\n",
        "[DISPLAY]\r\n; 0 => Disable\r\nNVReflex=1\r\n\r\n[DISPLAY_SETTINGS]\r\nVSync=0\r\n",
        "[DISPLAY]\r\n; 0 => Disable\r\nNVReflex=0\r\n\r\n[DISPLAY_SETTINGS]\r\nVSync=0\r\n",
    ),
    (
        "League of Legends",
        "[General]\r\nWidth=2560\r\nWaitForVerticalSync=1\r\n\r\n[Performance]\r\nShadowQuality=4\r\n",
        "[General]\r\nWidth=2560\r\nWaitForVerticalSync=0\r\n\r\n[Performance]\r\nShadowQuality=4\r\n",
        "[General]\r\nWidth=2560\r\nWaitForVerticalSync=0\r\n\r\n[Performance]\r\nShadowQuality=4\r\n",
    ),
    (
        "Minecraft",
        "version:5023\r\nenableVsync:true\r\nmaxFps:240\r\n",
        "version:5023\r\nenableVsync:false\r\nmaxFps:240\r\n",
        "version:5023\r\nenableVsync:false\r\nmaxFps:240\r\n",
    ),
    (
        "Rocket League",
        "[SystemSettings]\r\nUseVsync=True\r\n[SystemSettingsMobile]\r\nUseVsync=True\r\n",
        "[SystemSettings]\r\nUseVsync=False\r\n[SystemSettingsMobile]\r\nUseVsync=True\r\n",
        "[SystemSettings]\r\nUseVsync=False\r\n[SystemSettingsMobile]\r\nUseVsync=True\r\n",
    ),
    (
        "Apex Legends",
        "\"VideoConfig\"\r\n{\r\n\t\"setting.mat_vsync_mode\"\t\t\"3\"\r\n}\r\n\0\r\n\r\n",
        "\"VideoConfig\"\r\n{\r\n\t\"setting.mat_vsync_mode\"\t\t\"0\"\r\n}\r\n\0\r\n\r\n",
        "\"VideoConfig\"\r\n{\r\n\t\"setting.mat_vsync_mode\"\t\t\"0\"\r\n}\r\n\0\r\n\r\n",
    ),
];

fn lock(file: &Path, on: bool) {
    let mut rights = fs::metadata(file).unwrap().permissions();
    rights.set_readonly(on);
    fs::set_permissions(file, rights).unwrap();
}

/// Cambia solo Reflex y V-Sync, y un archivo protegido sigue protegido.
#[test]
fn latency_changes_only_its_values_and_keeps_the_lock() {
    assert_eq!(LAGGED.len(), LATENCY.len());
    for (name, before, nvidia, other) in LAGGED {
        let profile = LATENCY.iter().find(|p| p.name == name).unwrap();
        let f = Fixture::new();
        let file = f.0.join(profile.file);
        let game = || newest(profile, vec![f.0.clone()]).unwrap();
        for (locked, card, expected) in [
            (false, true, nvidia),
            (true, true, nvidia),
            (false, false, other),
            (true, false, other),
        ] {
            fs::write(&file, before).unwrap();
            lock(&file, locked);
            let preset = Preset::latency(card);
            let found = game();
            assert!(found.pending(preset) && found.readonly == locked, "{name}");
            assert!(found.facts(preset).iter().any(|fact| fact.pending));
            found.write(preset, true).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), expected, "{name}");
            let done = game();
            assert!(done.saved() && !done.conflict && done.readonly == locked);
            assert!(done.facts(preset).iter().all(|fact| !fact.pending));
            // Deshacer no depende de la gráfica que haya ahora.
            done.write(Preset::latency(!card), false).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), before, "{name}");
            assert_eq!(game().readonly, locked, "{name}");
            lock(&file, false);
        }
    }
}

/// Sin NVIDIA no se habla de Reflex, y quien usa Boost lo conserva.
#[test]
fn reflex_is_only_for_nvidia_and_respects_boost() {
    let profile = LATENCY.iter().find(|p| p.name == "Fortnite").unwrap();
    let f = Fixture::new();
    let text = |mode| {
        format!(
            "[/Script/FortniteGame.FortGameUserSettings]\r\nLatencyTweak2={mode}\r\nbUseVSync=False\r\n"
        )
    };
    let game = |mode| {
        fs::write(f.0.join(profile.file), text(mode)).unwrap();
        newest(profile, vec![f.0.clone()]).unwrap()
    };
    let (nvidia, other) = (Preset::latency(true), Preset::latency(false));
    assert!(game("0").pending(nvidia) && !game("0").pending(other));
    assert!(!game("1").pending(nvidia) && !game("2").pending(nvidia));
    let labels = |g: Game, preset| -> Vec<_> { g.facts(preset).iter().map(|f| f.label).collect() };
    assert_eq!(labels(game("0"), nvidia), ["NVIDIA Reflex", "V-Sync"]);
    assert_eq!(labels(game("0"), other), ["V-Sync"]);
    // Un valor que la app no conoce se respeta.
    assert_eq!(labels(game("7"), nvidia), ["V-Sync"]);
}

/// Un mismo archivo puede tener perfil gráfico y de retraso.
#[test]
fn restoring_everything_reaches_both_copies_of_a_file() {
    let latency = LATENCY.iter().find(|p| p.name == "Fortnite").unwrap();
    let f = Fixture::new();
    let text = format!(
        "{INI}\r\n[/Script/FortniteGame.FortGameUserSettings]\r\nLatencyTweak2=0\r\nbUseVSync=True\r\n"
    );
    fs::write(f.file(), &text).unwrap();
    let lag = || Game::inspect(latency, &f.dir(), "Fortnite", "").unwrap().0;
    f.game().write(Preset::Fast, true).unwrap();
    lag().write(Preset::latency(true), true).unwrap();
    assert_ne!(f.read(), text);
    let saved = [f.game(), lag()];
    let problems = restore_with(&saved, |game| game.write(Preset::default(), false));
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(f.read(), text);
    assert!(!f.game().saved() && !lag().saved());
}

#[test]
fn only_account_folders_are_opened() {
    let f = Fixture::new();
    let root = f.0.join("Cuentas");
    for name in ["11aa22bb-0000-4444-8888-99cc00dd11ee", "12345", "Benchmark"] {
        fs::create_dir_all(root.join(name)).unwrap();
    }
    assert_eq!(accounts(&root, |b| b.is_ascii_digit()).len(), 1);
    let ubisoft = accounts(&root, |b| b.is_ascii_hexdigit() || b == b'-');
    assert_eq!(ubisoft.len(), 2);
}

/// Nombres del catálogo, para comprobar tablas de otros módulos.
pub(crate) fn names() -> Vec<&'static str> {
    let titles = TITLES.iter().map(|&(_, title)| title);
    let profiles = PROFILES.iter().chain(&LATENCY).map(|p| p.name);
    profiles.chain(titles).collect()
}

/// `cargo test -- --ignored latency_of_this_pc --nocapture`
#[test]
#[ignore = "Diagnóstico de solo lectura sobre las carpetas locales"]
fn latency_of_this_pc() {
    let preset = Preset::latency(true);
    for g in latency() {
        let lock = if g.readonly { " · protegido" } else { "" };
        println!("{}{lock} · pendiente {}", g.name, g.pending(preset));
        for fact in g.facts(preset) {
            println!("   {}: {} ({})", fact.label, fact.value, fact.pending);
        }
    }
}

/// Un cierre con bytes nulos es normal en Apex; en otro sitio, no.
#[test]
fn trailing_nulls_are_not_binary_data() {
    let apex = PROFILES.iter().find(|p| p.name == "Apex Legends").unwrap();
    let good = "\"VideoConfig\"\r\n{\r\n\t\"setting.ssao_quality\"\t\t\"3\"\r\n}\r\n\0\r\n\r\n";
    assert!(plan::parse(apex, good).is_some());
    assert!(plan::parse(apex, &good.replace("quality", "qua\0lity")).is_none());
    assert!(plan::parse(apex, &format!("{good}\"setting.csm_enabled\" \"1\"")).is_none());
}

/// Dos juegos para las pruebas de la página Latencia: uno con margen y
/// protegido, y otro ya cambiado por la app.
pub(crate) fn latency_sample() -> Vec<Game> {
    let make = |name: &str, saved: bool, locked: bool| {
        let (_, before, ..) = LAGGED.iter().find(|(n, ..)| *n == name).unwrap();
        let profile = LATENCY.iter().find(|p| p.name == name).unwrap();
        let f = Fixture::new();
        let file = f.0.join(profile.file);
        fs::write(&file, before).unwrap();
        lock(&file, locked);
        let game = || newest(profile, vec![f.0.clone()]).unwrap();
        if saved {
            game().write(Preset::latency(true), true).unwrap();
        }
        let game = game();
        lock(&file, false);
        game
    };
    vec![
        make("Fortnite", false, true),
        make("Deadlock", true, false),
        make("Minecraft", false, false),
    ]
}
