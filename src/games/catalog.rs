//! Juegos admitidos: dónde guarda cada uno sus gráficos, con qué sintaxis y qué
//! valores se pueden proponer. Solo se usan claves que el juego ya escribió y
//! valores que su propio menú puede guardar, así que no hay riesgo de sanción.
//! Lo que no se pudo comprobar queda fuera.
use super::Preset;
use crate::i18n::percent;

/// Cómo escribe el juego cada ajuste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// `[Sección]` y `clave=valor`.
    Ini,
    /// `clave:valor` en cada línea.
    Colon,
    /// `"clave" "valor"`, el formato de Valve.
    Quoted,
    /// `<tipo name="clave">valor</tipo>`.
    Xml,
    /// `<clave value="valor" />`, el formato de GTA.
    Attribute,
}

/// Dónde buscar el archivo del juego.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// `%LOCALAPPDATA%\<juego>\Saved\Config\<variante>`.
    Unreal,
    Local(&'static str),
    Roaming(&'static str),
    Documents(&'static str),
    SavedGames(&'static str),
    /// Dentro de la carpeta de instalación de un juego de Riot.
    Riot(&'static str, &'static str),
    /// En Documentos, dentro de una carpeta por cada cuenta de Ubisoft.
    UbisoftUser(&'static str),
    /// Dentro de `userdata\<cuenta>`.
    SteamUser(&'static str),
    /// Juegos que guardaban el archivo en su carpeta de `steamapps\common` y las
    /// versiones nuevas lo llevan a `userdata\<cuenta>`. Cuenta el más reciente.
    SteamMoved {
        install: &'static str,
        account: &'static str,
    },
}

/// Qué valores admite un ajuste y cuáles exigen más al equipo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// De 0 a 100, con decimales opcionales.
    Percent,
    /// Proporción en la que 1 equivale al 100 %.
    Scale,
    /// Entero entre 0 y el máximo indicado.
    Level(u32),
    /// Textos admitidos, del más ligero al más exigente, con su nombre visible.
    Choice(&'static [(&'static str, &'static str)]),
    /// Límite de FPS del juego: aquí conviene un número más alto.
    Cap,
}

fn number(raw: &str, decimals: bool, max: f64) -> Option<f64> {
    let digits = raw
        .bytes()
        .all(|b| b.is_ascii_digit() || (decimals && b == b'.'));
    if raw.is_empty() || raw.len() > 16 || !digits {
        return None;
    }
    raw.parse().ok().filter(|n| *n <= max)
}

impl Kind {
    /// Trabajo que pide un valor. `None` si no es uno de los esperados: en ese
    /// caso el ajuste no se toca.
    pub fn weight(self, raw: &str) -> Option<f64> {
        match self {
            Self::Percent => number(raw, true, 100.),
            Self::Scale => number(raw, true, 5.),
            Self::Level(max) => number(raw, false, f64::from(max)),
            Self::Choice(list) => list
                .iter()
                .position(|&(value, _)| value == raw)
                .map(|i| i as f64),
            // Sin límite elegido, Roblox usa 60 FPS.
            Self::Cap if raw == "-1" || raw == "0" => Some(-60.),
            Self::Cap => number(raw, false, 1000.).map(|n| -n),
        }
    }
    pub fn display(self, raw: &str) -> String {
        let n = raw.parse::<f64>().unwrap_or_default();
        match self {
            Self::Percent => percent(n),
            Self::Scale => percent((n * 100.).round()),
            Self::Level(_) => raw.into(),
            Self::Choice(list) => list
                .iter()
                .find(|&&(value, _)| value == raw)
                .map_or(raw, |&(_, label)| label)
                .into(),
            Self::Cap if n <= 0. => "60 FPS".into(),
            Self::Cap => format!("{n} FPS"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// Sección del archivo INI, o vacío en los demás formatos.
    pub section: &'static str,
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    /// Valor para «Equilibrado» y para «Más FPS». `None` si no se propone nada.
    goals: [Option<&'static str>; 2],
    /// Solo acompaña a otros cambios, como el nombre del preajuste del juego.
    pub follows: bool,
}
impl Field {
    pub fn goal(&self, preset: Preset) -> Option<&'static str> {
        self.goals[preset as usize]
    }
}

#[derive(Debug, PartialEq)]
pub struct Profile {
    /// Vacío en los juegos de Unreal, que se nombran por su carpeta.
    pub name: &'static str,
    pub place: Place,
    pub file: &'static str,
    pub backup: &'static str,
    pub syntax: Syntax,
    pub fields: &'static [Field],
    /// Programas que reescriben el archivo al cerrarse.
    pub processes: &'static [&'static str],
    /// Admite un archivo protegido contra escritura: cambia solo los valores
    /// revisados y lo deja protegido otra vez.
    pub relock: bool,
}

/// Ajuste con un valor para cada perfil. `""` indica que ese perfil no lo toca.
const fn set(
    section: &'static str,
    key: &'static str,
    label: &'static str,
    kind: Kind,
    balanced: &'static str,
    fast: &'static str,
) -> Field {
    const fn goal(text: &'static str) -> Option<&'static str> {
        if text.is_empty() { None } else { Some(text) }
    }
    Field {
        section,
        key,
        label,
        kind,
        goals: [goal(balanced), goal(fast)],
        follows: false,
    }
}
const fn follow(mut field: Field) -> Field {
    field.follows = true;
    field
}

const NO_YES: Kind = Kind::Choice(&[("false", "No"), ("true", "Sí")]);
const NO_YES_CAPITAL: Kind = Kind::Choice(&[("False", "No"), ("True", "Sí")]);
const NO_YES_DIGIT: Kind = Kind::Choice(&[("0", "No"), ("1", "Sí")]);

const UNREAL: [Field; 8] = {
    const S: &str = "ScalabilityGroups";
    const Q: Kind = Kind::Level(4);
    [
        set(
            S,
            "sg.ResolutionQuality",
            "Resolución interna",
            Kind::Percent,
            "85",
            "70",
        ),
        set(S, "sg.ShadowQuality", "Sombras", Q, "1", "0"),
        set(S, "sg.PostProcessQuality", "Posprocesado", Q, "1", "0"),
        set(S, "sg.EffectsQuality", "Efectos", Q, "1", "0"),
        set(S, "sg.FoliageQuality", "Vegetación", Q, "1", "0"),
        set(
            S,
            "sg.GlobalIlluminationQuality",
            "Iluminación global",
            Q,
            "1",
            "0",
        ),
        set(S, "sg.ReflectionQuality", "Reflejos", Q, "1", "0"),
        set(S, "sg.ShadingQuality", "Sombreado", Q, "1", "0"),
    ]
};

/// El modo Rendimiento es lo que más FPS da en equipos modestos. La resolución
/// interna solo baja con «Más FPS», porque en este juego cuesta ver a lo lejos.
const FORTNITE_LOOK: [Field; 13] = {
    const MODE: &str = "D3DRHIPreference";
    const S: &str = "ScalabilityGroups";
    const Q: Kind = Kind::Level(4);
    const B: Kind = NO_YES_CAPITAL;
    [
        set(
            MODE,
            "PreferredFeatureLevel",
            "Modo de renderización",
            Kind::Choice(&[("es31", "Rendimiento"), ("sm5", "Alto"), ("sm6", "Máximo")]),
            "es31",
            "es31",
        ),
        // El juego guarda el modo Rendimiento con DirectX 11.
        follow(set(
            MODE,
            "PreferredRHI",
            "Versión de DirectX",
            Kind::Choice(&[("dx11", "DirectX 11"), ("dx12", "DirectX 12")]),
            "dx11",
            "dx11",
        )),
        set(
            FORTNITE,
            "bUseNanite",
            "Geometría Nanite",
            B,
            "False",
            "False",
        ),
        set(
            FORTNITE,
            "bMotionBlur",
            "Desenfoque de movimiento",
            B,
            "False",
            "False",
        ),
        set(FORTNITE, "bShowGrass", "Hierba", B, "", "False"),
        set(
            S,
            "sg.ResolutionQuality",
            "Resolución interna",
            Kind::Percent,
            "",
            "85",
        ),
        set(
            S,
            "sg.ViewDistanceQuality",
            "Distancia de visión",
            Q,
            "1",
            "0",
        ),
        set(S, "sg.ShadowQuality", "Sombras", Q, "0", "0"),
        set(S, "sg.PostProcessQuality", "Posprocesado", Q, "1", "0"),
        set(S, "sg.EffectsQuality", "Efectos", Q, "1", "0"),
        set(S, "sg.FoliageQuality", "Vegetación", Q, "1", "0"),
        set(
            S,
            "sg.GlobalIlluminationQuality",
            "Iluminación global",
            Q,
            "1",
            "0",
        ),
        set(S, "sg.ReflectionQuality", "Reflejos", Q, "1", "0"),
    ]
};

/// GTA V y FiveM comparten formato. Son los valores que escribe su menú.
const GTA: [Field; 18] = {
    const Q: Kind = Kind::Level(3);
    const HIGH: Kind = Kind::Level(2);
    const SAMPLES: Kind = Kind::Choice(&[("0", "No"), ("2", "x2"), ("4", "x4"), ("8", "x8")]);
    const NONE: &str = "0.000000";
    [
        set("", "ShadowQuality", "Sombras", Q, "1", "1"),
        set(
            "",
            "Shadow_SoftShadows",
            "Sombras suaves",
            Kind::Level(5),
            "1",
            "0",
        ),
        set(
            "",
            "UltraShadows_Enabled",
            "Sombras de alta resolución",
            NO_YES,
            "false",
            "false",
        ),
        set(
            "",
            "Shadow_LongShadows",
            "Sombras largas",
            NO_YES,
            "false",
            "false",
        ),
        set("", "GrassQuality", "Vegetación", Q, "1", "0"),
        set("", "PostFX", "Posprocesado", Q, "1", "0"),
        set("", "ReflectionQuality", "Reflejos", Q, "1", "0"),
        set(
            "",
            "ReflectionMSAA",
            "Suavizado de reflejos",
            SAMPLES,
            "0",
            "0",
        ),
        set("", "MSAA", "Suavizado", SAMPLES, "0", "0"),
        set("", "SSAO", "Oclusión ambiental", HIGH, "1", "0"),
        set("", "Tessellation", "Teselado", Q, "1", "0"),
        set("", "ParticleQuality", "Partículas", HIGH, "1", "0"),
        set("", "WaterQuality", "Agua", HIGH, "1", "0"),
        set("", "ShaderQuality", "Sombreado", HIGH, "1", "0"),
        set(
            "",
            "MaxLodScale",
            "Distancia ampliada",
            Kind::Scale,
            NONE,
            NONE,
        ),
        set(
            "",
            "CityDensity",
            "Gente y tráfico",
            Kind::Scale,
            "0.500000",
            NONE,
        ),
        set(
            "",
            "MotionBlurStrength",
            "Desenfoque de movimiento",
            Kind::Scale,
            NONE,
            NONE,
        ),
        set(
            "",
            "VSync",
            "Sincronización vertical",
            Kind::Choice(&[("0", "No"), ("2", "Mitad"), ("1", "Sí")]),
            "",
            "0",
        ),
    ]
};

const LEAGUE: [Field; 7] = {
    const P: &str = "Performance";
    const Q: Kind = Kind::Level(4);
    [
        set(P, "ShadowQuality", "Sombras", Q, "1", "0"),
        set(P, "EnvironmentQuality", "Entorno", Q, "2", "0"),
        set(P, "EffectsQuality", "Efectos", Q, "2", "0"),
        set(P, "CharacterQuality", "Personajes", Q, "2", "0"),
        set(P, "EnableFXAA", "Suavizado", NO_YES_DIGIT, "", "0"),
        set(
            "General",
            "WaitForVerticalSync",
            "Sincronización vertical",
            NO_YES_DIGIT,
            "",
            "0",
        ),
        follow(set(
            P,
            "AutoPerformanceSettings",
            "Ajuste automático",
            NO_YES_DIGIT,
            "0",
            "0",
        )),
    ]
};

const MINECRAFT: [Field; 13] = {
    const CLOUDS: Kind = Kind::Choice(&[
        ("\"false\"", "No"),
        ("\"fast\"", "Rápidas"),
        ("\"true\"", "Detalladas"),
    ]);
    const PARTICLES: Kind = Kind::Choice(&[("2", "Mínimas"), ("1", "Menos"), ("0", "Todas")]);
    const PRESET: Kind = Kind::Choice(&[
        ("\"custom\"", "Personalizado"),
        ("\"fast\"", "Rápido"),
        ("\"fancy\"", "Detallado"),
        ("\"fabulous\"", "Fabuloso"),
    ]);
    [
        set(
            "",
            "renderDistance",
            "Distancia de visión",
            Kind::Level(64),
            "12",
            "8",
        ),
        set(
            "",
            "simulationDistance",
            "Distancia de simulación",
            Kind::Level(64),
            "8",
            "5",
        ),
        set(
            "",
            "entityDistanceScaling",
            "Distancia de criaturas",
            Kind::Scale,
            "0.75",
            "0.5",
        ),
        set("", "renderClouds", "Nubes", CLOUDS, "\"fast\"", "\"false\""),
        set("", "particles", "Partículas", PARTICLES, "1", "2"),
        set(
            "",
            "entityShadows",
            "Sombras de criaturas",
            NO_YES,
            "false",
            "false",
        ),
        set(
            "",
            "biomeBlendRadius",
            "Mezcla de biomas",
            Kind::Level(7),
            "1",
            "0",
        ),
        set(
            "",
            "weatherRadius",
            "Radio de la lluvia",
            Kind::Level(10),
            "5",
            "5",
        ),
        set(
            "",
            "cutoutLeaves",
            "Hojas transparentes",
            NO_YES,
            "",
            "false",
        ),
        set("", "ao", "Iluminación suave", NO_YES, "", "false"),
        set(
            "",
            "improvedTransparency",
            "Transparencia mejorada",
            NO_YES,
            "false",
            "false",
        ),
        set(
            "",
            "enableVsync",
            "Sincronización vertical",
            NO_YES,
            "",
            "false",
        ),
        // El juego anota «personalizado» cuando un ajuste se aparta del preajuste.
        follow(set(
            "",
            "graphicsPreset",
            "Preajuste del juego",
            PRESET,
            "\"custom\"",
            "\"custom\"",
        )),
    ]
};

const ROCKET: [Field; 10] = {
    const S: &str = "SystemSettings";
    const B: Kind = NO_YES_CAPITAL;
    [
        set(
            S,
            "DetailMode",
            "Detalle del mundo",
            Kind::Level(3),
            "1",
            "0",
        ),
        set(
            S,
            "AmbientOcclusion",
            "Oclusión ambiental",
            B,
            "False",
            "False",
        ),
        set(
            S,
            "DepthOfField",
            "Profundidad de campo",
            B,
            "False",
            "False",
        ),
        set(
            S,
            "MotionBlur",
            "Desenfoque de movimiento",
            B,
            "False",
            "False",
        ),
        set(S, "bAllowLightShafts", "Rayos de luz", B, "False", "False"),
        set(S, "LensFlares", "Destellos de lente", B, "False", "False"),
        set(S, "DynamicShadows", "Sombras", B, "", "False"),
        set(S, "Bloom", "Resplandor", B, "", "False"),
        set(
            S,
            "bAllowHighQualityMaterials",
            "Sombreado de alta calidad",
            B,
            "",
            "False",
        ),
        set(S, "UseVsync", "Sincronización vertical", B, "", "False"),
    ]
};

const ROBLOX: [Field; 2] = [
    set("", "FramerateCap", "Límite de FPS", Kind::Cap, "144", "240"),
    // 0 es la calidad automática del juego y se respeta.
    set(
        "",
        "SavedQualityLevel",
        "Calidad gráfica",
        Kind::Level(10),
        "6",
        "3",
    ),
];

const APEX: [Field; 5] = [
    set(
        "",
        "setting.volumetric_lighting",
        "Luz volumétrica",
        NO_YES_DIGIT,
        "0",
        "0",
    ),
    set(
        "",
        "setting.ssao_quality",
        "Oclusión ambiental",
        Kind::Level(4),
        "1",
        "0",
    ),
    set(
        "",
        "setting.cl_ragdoll_maxcount",
        "Cuerpos en el suelo",
        Kind::Level(16),
        "0",
        "0",
    ),
    set(
        "",
        "setting.mat_antialias_mode",
        "Suavizado",
        Kind::Choice(&[("0", "No"), ("12", "TSAA")]),
        "",
        "0",
    ),
    set(
        "",
        "setting.mat_vsync_mode",
        "Sincronización vertical",
        Kind::Level(4),
        "",
        "0",
    ),
];

const COUNTER: [Field; 6] = [
    set(
        "",
        "setting.videocfg_shadow_quality",
        "Sombras",
        Kind::Level(3),
        "1",
        "0",
    ),
    set(
        "",
        "setting.videocfg_ao_detail",
        "Oclusión ambiental",
        Kind::Level(3),
        "0",
        "0",
    ),
    set(
        "",
        "setting.videocfg_particle_detail",
        "Partículas",
        Kind::Level(3),
        "1",
        "0",
    ),
    set(
        "",
        "setting.shaderquality",
        "Sombreado",
        Kind::Level(1),
        "0",
        "0",
    ),
    set(
        "",
        "setting.msaa_samples",
        "Suavizado",
        Kind::Level(8),
        "2",
        "0",
    ),
    set(
        "",
        "setting.mat_vsync",
        "Sincronización vertical",
        NO_YES_DIGIT,
        "",
        "0",
    ),
];

const SCALE: Field = set(
    "",
    "setting.mat_viewportscale",
    "Resolución interna",
    Kind::Scale,
    "0.850000",
    "0.700000",
);

/// Sin esta opción el juego aplica su propio preajuste e ignora lo demás.
const ADVANCED: Field = follow(set(
    "",
    "setting.useadvanced",
    "Ajustes avanzados",
    Kind::Choice(&[("1", "Sí"), ("0", "No")]),
    "1",
    "1",
));

const DEADLOCK: [Field; 13] = {
    const Q: Kind = Kind::Level(4);
    [
        ADVANCED,
        SCALE,
        set(
            "",
            "setting.r_citadel_shadow_quality",
            "Sombras",
            Q,
            "1",
            "0",
        ),
        set(
            "",
            "setting.r_citadel_ssao_quality",
            "Oclusión ambiental",
            Q,
            "0",
            "0",
        ),
        set(
            "",
            "setting.r_citadel_distancefield_ao_quality",
            "Oclusión a distancia",
            Q,
            "0",
            "0",
        ),
        set("", "setting.r_citadel_fog_quality", "Niebla", Q, "1", "0"),
        set(
            "",
            "setting.r_citadel_motion_blur",
            "Desenfoque de movimiento",
            Q,
            "0",
            "0",
        ),
        set(
            "",
            "setting.r_depth_of_field",
            "Profundidad de campo",
            NO_YES,
            "false",
            "false",
        ),
        set(
            "",
            "setting.r_arealights",
            "Luces de área",
            NO_YES,
            "",
            "false",
        ),
        set(
            "",
            "setting.r_effects_bloom",
            "Resplandor de efectos",
            NO_YES,
            "",
            "false",
        ),
        set(
            "",
            "setting.r_post_bloom",
            "Resplandor",
            NO_YES,
            "",
            "false",
        ),
        set(
            "",
            "setting.shaderquality",
            "Sombreado",
            Kind::Level(1),
            "0",
            "0",
        ),
        set(
            "",
            "setting.mat_vsync",
            "Sincronización vertical",
            NO_YES_DIGIT,
            "",
            "0",
        ),
    ]
};

const DOTA: [Field; 2] = [ADVANCED, SCALE];

/// Perfil gráfico de uno de los GTA.
const fn gta(
    name: &'static str,
    place: Place,
    file: &'static str,
    backup: &'static str,
    processes: &'static [&'static str],
) -> Profile {
    Profile {
        name,
        place,
        file,
        backup,
        syntax: Syntax::Attribute,
        fields: &GTA,
        processes,
        relock: false,
    }
}
const GTA_LEGACY: Place = Place::Documents(r"Rockstar Games\GTA V");
const GTA_ENHANCED: Place = Place::Documents(r"Rockstar Games\GTAV Enhanced");
const GTA_PROCESSES: &[&str] = &["GTA5", "GTA5_Enhanced", "PlayGTAV"];
const FIVEM: Place = Place::Roaming("CitizenFX");

/// Carpeta de Unreal en la que Fortnite guarda sus datos.
pub const FORTNITE_DIR: &str = "FortniteGame";
/// Juegos de Unreal cuya carpeta no se llama como ellos.
pub const TITLES: [(&str, &str); 7] = [
    ("DeadByDaylight", "Dead by Daylight"),
    ("Discovery", "THE FINALS"),
    ("Marvel", "Marvel Rivals"),
    ("Pal", "Palworld"),
    ("Sandfall", "Clair Obscur: Expedition 33"),
    ("Stalker2", "S.T.A.L.K.E.R. 2"),
    ("TslGame", "PUBG: BATTLEGROUNDS"),
];
/// Nombre con el que se conoce un juego, a partir del de su carpeta.
pub fn title(name: &str) -> &str {
    TITLES
        .iter()
        .find(|(dir, _)| dir.eq_ignore_ascii_case(name))
        .map_or(name, |&(_, title)| title)
}

pub const PROFILES: [Profile; 13] = [
    Profile {
        name: "",
        place: Place::Unreal,
        file: "GameUserSettings.ini",
        backup: "GameUserSettings.adolf-backup",
        syntax: Syntax::Ini,
        fields: &UNREAL,
        processes: &[],
        relock: false,
    },
    Profile {
        name: "Fortnite",
        place: FORTNITE_PLACE,
        file: "GameUserSettings.ini",
        backup: "Fortnite.adolf-backup",
        syntax: Syntax::Ini,
        fields: &FORTNITE_LOOK,
        processes: FORTNITE_PROCESSES,
        // Muchos jugadores protegen este archivo para que el juego no lo cambie.
        relock: true,
    },
    gta(
        "GTA V",
        GTA_LEGACY,
        "settings.xml",
        "settings.adolf-backup",
        GTA_PROCESSES,
    ),
    gta(
        "GTA V Enhanced",
        GTA_ENHANCED,
        "settings.xml",
        "settings.adolf-backup",
        GTA_PROCESSES,
    ),
    gta(
        "FiveM",
        FIVEM,
        "gta5_settings.xml",
        "gta5_settings.adolf-backup",
        &["FiveM"],
    ),
    Profile {
        name: "League of Legends",
        place: Place::Riot("League of Legends", "Config"),
        file: "game.cfg",
        backup: "game.adolf-backup",
        syntax: Syntax::Ini,
        fields: &LEAGUE,
        processes: &["League of Legends", "LeagueClient"],
        relock: false,
    },
    Profile {
        name: "Minecraft",
        place: Place::Roaming(".minecraft"),
        file: "options.txt",
        backup: "options.adolf-backup",
        syntax: Syntax::Colon,
        fields: &MINECRAFT,
        processes: &["javaw", "java"],
        relock: false,
    },
    Profile {
        name: "Rocket League",
        place: Place::Documents(r"My Games\Rocket League\TAGame\Config"),
        file: "TASystemSettings.ini",
        backup: "TASystemSettings.adolf-backup",
        syntax: Syntax::Ini,
        fields: &ROCKET,
        processes: &["RocketLeague"],
        relock: false,
    },
    Profile {
        name: "Roblox",
        place: Place::Local("Roblox"),
        file: "GlobalBasicSettings_13.xml",
        backup: "GlobalBasicSettings_13.adolf-backup",
        syntax: Syntax::Xml,
        fields: &ROBLOX,
        processes: &["RobloxPlayerBeta", "RobloxStudioBeta"],
        relock: false,
    },
    Profile {
        name: "Apex Legends",
        place: Place::SavedGames(r"Respawn\Apex\local"),
        file: "videoconfig.txt",
        backup: "videoconfig.adolf-backup",
        syntax: Syntax::Quoted,
        fields: &APEX,
        processes: &["r5apex", "r5apex_dx12"],
        relock: false,
    },
    Profile {
        name: "Counter-Strike 2",
        place: Place::SteamUser(r"730\local\cfg"),
        file: "cs2_video.txt",
        backup: "cs2_video.adolf-backup",
        syntax: Syntax::Quoted,
        fields: &COUNTER,
        processes: &["cs2"],
        relock: false,
    },
    Profile {
        name: "Deadlock",
        place: Place::SteamMoved {
            install: r"Deadlock\game\citadel\cfg",
            account: r"1422450\local\cfg",
        },
        file: "video.txt",
        backup: "video.adolf-backup",
        syntax: Syntax::Quoted,
        fields: &DEADLOCK,
        processes: &["deadlock", "project8"],
        relock: false,
    },
    Profile {
        name: "Dota 2",
        place: Place::SteamMoved {
            install: r"dota 2 beta\game\dota\cfg",
            account: r"570\local\cfg",
        },
        file: "video.txt",
        backup: "video.adolf-backup",
        syntax: Syntax::Quoted,
        fields: &DOTA,
        processes: &["dota2"],
        relock: false,
    },
];

/// NVIDIA Reflex, de menos a más retraso. Los juegos comparten estos números.
const REFLEX: Kind = Kind::Choice(&[
    ("2", "Activado + Boost"),
    ("1", "Activado"),
    ("0", "Desactivado"),
]);
const OFF: &str = "Desactivada";
const ON: &str = "Activada";

/// Reflex solo se propone con «Más FPS», el preajuste de `Preset::latency` para
/// gráficas NVIDIA. Quien ya usa Boost lo conserva.
const fn reflex(section: &'static str, key: &'static str) -> Field {
    set(section, key, "NVIDIA Reflex", REFLEX, "", "1")
}
/// La sincronización vertical se propone siempre apagada.
const fn sync(section: &'static str, key: &'static str, kind: Kind, off: &'static str) -> Field {
    set(section, key, "V-Sync", kind, off, off)
}

const DIGIT: Kind = Kind::Choice(&[("0", OFF), ("1", ON)]);
const FORTNITE: &str = "/Script/FortniteGame.FortGameUserSettings";
const FORTNITE_PLACE: Place = Place::Local(r"FortniteGame\Saved\Config\WindowsClient");
const FORTNITE_PROCESSES: &[&str] = &["FortniteClient-Win64-Shipping"];
const GTA_LAG: [Field; 1] = [sync(
    "",
    "VSync",
    Kind::Choice(&[("0", OFF), ("1", ON), ("2", ON)]),
    "0",
)];
const VALVE_LAG: [Field; 2] = [
    reflex("", "setting.r_low_latency"),
    sync("", "setting.mat_vsync", DIGIT, "0"),
];

/// Ajustes que añaden retraso, con un respaldo propio: así se deshacen sin
/// tocar el perfil gráfico, que puede estar en el mismo archivo.
const fn latency(
    name: &'static str,
    place: Place,
    file: &'static str,
    syntax: Syntax,
    fields: &'static [Field],
    processes: &'static [&'static str],
) -> Profile {
    Profile {
        name,
        place,
        file,
        backup: "Latencia.adolf-backup",
        syntax,
        fields,
        processes,
        relock: true,
    }
}
pub const LATENCY: [Profile; 11] = [
    latency(
        "Fortnite",
        FORTNITE_PLACE,
        "GameUserSettings.ini",
        Syntax::Ini,
        &[
            reflex(FORTNITE, "LatencyTweak2"),
            sync(
                FORTNITE,
                "bUseVSync",
                Kind::Choice(&[("False", OFF), ("True", ON)]),
                "False",
            ),
        ],
        FORTNITE_PROCESSES,
    ),
    latency(
        "GTA V",
        GTA_LEGACY,
        "settings.xml",
        Syntax::Attribute,
        &GTA_LAG,
        GTA_PROCESSES,
    ),
    latency(
        "GTA V Enhanced",
        GTA_ENHANCED,
        "settings.xml",
        Syntax::Attribute,
        &GTA_LAG,
        GTA_PROCESSES,
    ),
    latency(
        "FiveM",
        FIVEM,
        "gta5_settings.xml",
        Syntax::Attribute,
        &GTA_LAG,
        &["FiveM"],
    ),
    latency(
        "Counter-Strike 2",
        Place::SteamUser(r"730\local\cfg"),
        "cs2_video.txt",
        Syntax::Quoted,
        &VALVE_LAG,
        &["cs2"],
    ),
    latency(
        "Deadlock",
        Place::SteamMoved {
            install: r"Deadlock\game\citadel\cfg",
            account: r"1422450\local\cfg",
        },
        "video.txt",
        Syntax::Quoted,
        &VALVE_LAG,
        &["deadlock", "project8"],
    ),
    latency(
        "Rainbow Six Siege",
        Place::UbisoftUser(r"My Games\Rainbow Six - Siege"),
        "GameSettings.ini",
        Syntax::Ini,
        &[
            reflex("DISPLAY", "NVReflex"),
            sync(
                "DISPLAY_SETTINGS",
                "VSync",
                Kind::Choice(&[("0", OFF), ("1", ON), ("2", ON)]),
                "0",
            ),
        ],
        &["RainbowSix", "RainbowSix_DX11", "RainbowSix_Vulkan"],
    ),
    latency(
        "League of Legends",
        Place::Riot("League of Legends", "Config"),
        "game.cfg",
        Syntax::Ini,
        &[sync("General", "WaitForVerticalSync", DIGIT, "0")],
        &["League of Legends", "LeagueClient"],
    ),
    latency(
        "Minecraft",
        Place::Roaming(".minecraft"),
        "options.txt",
        Syntax::Colon,
        &[sync(
            "",
            "enableVsync",
            Kind::Choice(&[("false", OFF), ("true", ON)]),
            "false",
        )],
        &["javaw", "java"],
    ),
    latency(
        "Rocket League",
        Place::Documents(r"My Games\Rocket League\TAGame\Config"),
        "TASystemSettings.ini",
        Syntax::Ini,
        &[sync(
            "SystemSettings",
            "UseVsync",
            Kind::Choice(&[("False", OFF), ("True", ON)]),
            "False",
        )],
        &["RocketLeague"],
    ),
    latency(
        "Apex Legends",
        Place::SavedGames(r"Respawn\Apex\local"),
        "videoconfig.txt",
        Syntax::Quoted,
        &[sync(
            "",
            "setting.mat_vsync_mode",
            Kind::Choice(&[("0", OFF), ("1", ON), ("2", ON), ("3", ON), ("4", ON)]),
            "0",
        )],
        &["r5apex", "r5apex_dx12"],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goals_are_values_the_game_accepts() {
        for profile in PROFILES.iter().chain(&LATENCY) {
            for (i, f) in profile.fields.iter().enumerate() {
                let weights: Vec<_> = [Preset::Balanced, Preset::Fast]
                    .into_iter()
                    .filter_map(|p| f.goal(p))
                    .map(|goal| {
                        f.kind
                            .weight(goal)
                            .unwrap_or_else(|| panic!("{} · {}", profile.name, f.key))
                    })
                    .collect();
                // «Más FPS» nunca pide más trabajo que «Equilibrado».
                assert!(weights.windows(2).all(|w| w[1] <= w[0]), "{}", f.key);
                assert!(f.goal(Preset::Fast).is_some(), "{}", f.key);
                assert!(!f.label.is_empty() && f.key.len() < 64);
                assert!(profile.fields[..i].iter().all(|o| o.key != f.key));
                assert_eq!(f.section.is_empty(), profile.syntax != Syntax::Ini);
            }
        }
    }

    #[test]
    fn frame_caps_go_up_and_everything_else_goes_down() {
        let cap = Kind::Cap;
        assert!(cap.weight("240") < cap.weight("-1"));
        assert_eq!(cap.weight("-1"), cap.weight("60"));
        assert_eq!(cap.weight("-5"), None);
        assert_eq!(cap.display("-1"), "60 FPS");
        let clouds = MINECRAFT[3].kind;
        assert!(clouds.weight("\"fast\"") < clouds.weight("\"true\""));
        assert_eq!(clouds.weight("fast"), None);
        assert_eq!(Kind::Scale.display("0.850000"), "85 %");
        assert_eq!(Kind::Level(4).weight("5"), None);
    }
}
