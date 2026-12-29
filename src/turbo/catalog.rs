//! Catálogo cerrado de ajustes avanzados. Cada uno dice qué gana, con qué
//! pruebas, qué se pierde y qué valores exactos escribe. Nada fuera de esta
//! lista se puede pedir a la parte de la app con permisos de administrador.

/// Pestañas de la página Turbo, de menor a mayor riesgo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Risk {
    #[default]
    Safe,
    Advanced,
    Unsafe,
    /// Devuelve a Windows valores que otros programas cambiaron.
    Repair,
}
impl Risk {
    /// Pestañas en su orden: el plan (`None`) y después cada nivel de riesgo.
    pub const TABS: [Option<Self>; 5] = [
        None,
        Some(Self::Safe),
        Some(Self::Advanced),
        Some(Self::Unsafe),
        Some(Self::Repair),
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Safe => "Seguros",
            Self::Advanced => "Avanzados",
            Self::Unsafe => "Inseguros",
            Self::Repair => "Reparar",
        }
    }
}

/// De dónde sale la ganancia que se anuncia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    /// Hay mediciones publicadas.
    Published,
    /// Lo explica la documentación del fabricante, sin cifras.
    Documented,
    /// Se recomienda mucho, pero nadie ha publicado una comparación seria.
    Untested,
}
impl Proof {
    pub fn label(self) -> &'static str {
        match self {
            Self::Published => "Con mediciones",
            Self::Documented => "Documentado",
            Self::Untested => "Sin mediciones",
        }
    }
}

/// Condición del equipo para ofrecer un ajuste.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    Nvidia,
    /// La gráfica y su controlador admiten la programación acelerada.
    Scheduler,
    MemoryIntegrity,
    Virtualization,
    /// Gráfica NVIDIA y sitio de sobra en el disco de Windows.
    Room,
    /// Windows 11: las versiones anteriores no conocen el ajuste.
    Eleven,
}

/// Un valor de 32 bits que se puede leer, guardar y restaurar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// DWORD de HKEY_LOCAL_MACHINE.
    Registry(&'static str, &'static str, &'static str),
    /// Ajuste global del controlador de NVIDIA.
    Nvidia(&'static str, u32),
    /// Opción del arranque de Windows. Solo se puede quitar.
    Boot(&'static str, &'static str),
}
impl Slot {
    /// Nombre estable con el que se guarda la copia del valor original.
    pub fn code(self) -> &'static str {
        match self {
            Self::Registry(code, ..) | Self::Nvidia(code, _) | Self::Boot(code, _) => code,
        }
    }
}

#[derive(Debug)]
pub struct Tweak {
    /// Identificador con el que se pide a la parte con permisos.
    pub code: &'static str,
    pub risk: Risk,
    pub title: &'static str,
    pub gain: &'static str,
    pub proof: Proof,
    pub detail: &'static str,
    /// Qué se pierde o qué queda expuesto.
    pub cost: &'static str,
    pub restart: bool,
    pub need: Need,
    /// Valor que queda en cada sitio. `None` borra el valor.
    pub writes: &'static [(Slot, Option<u32>)],
}
impl PartialEq for Tweak {
    fn eq(&self, other: &Self) -> bool {
        self.code == other.code
    }
}

const GUARD: &str = r"SYSTEM\CurrentControlSet\Control\DeviceGuard";
const INTEGRITY: &str =
    r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity";
const MEMORY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management";
/// Tamaño máximo de la caché de sombreadores de NVIDIA, en megabytes.
pub const SHADERS: Slot = Slot::Nvidia("nv-shaders", 0x00ac_8497);
/// Los 100 GB que ofrece el Panel de control de NVIDIA.
pub const LARGE_CACHE: u32 = 100 << 10;
/// «Por encima de lo normal». Con «Alta» el juego podría frenar al escritorio.
const ABOVE_NORMAL: Option<u32> = Some(6);

/// Preferencia de prioridad de un juego que no deja cambiarla mientras corre.
macro_rules! game {
    ($code:literal, $exe:literal) => {
        (
            Slot::Registry(
                $code,
                concat!(
                    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\",
                    $exe,
                    r"\PerfOptions"
                ),
                "CpuPriorityClass",
            ),
            ABOVE_NORMAL,
        )
    };
}

pub static TWEAKS: [Tweak; 15] = [
    Tweak {
        code: "nv-power",
        risk: Risk::Safe,
        title: "Gráfica a máximo rendimiento",
        gain: "+8 a 12 FPS si limita la CPU",
        proof: Proof::Published,
        detail: "La tarjeta NVIDIA mantiene su velocidad alta en los juegos en lugar de bajarla para ahorrar.",
        cost: "Gasta algo más de electricidad y calienta más con el juego abierto.",
        restart: false,
        need: Need::Nvidia,
        writes: &[(Slot::Nvidia("nv-power", 0x1057_eb71), Some(1))],
    },
    Tweak {
        code: "nv-textures",
        risk: Risk::Safe,
        title: "Texturas en alto rendimiento",
        gain: "Más FPS en gráficas modestas",
        proof: Proof::Documented,
        detail: "Usa el filtrado de texturas más rápido de NVIDIA y sus dos optimizaciones.",
        cost: "Algunas texturas lejanas pueden verse un poco menos nítidas.",
        restart: false,
        need: Need::Nvidia,
        writes: &[
            (Slot::Nvidia("nv-quality", 0x00ce_2691), Some(0x14)),
            (Slot::Nvidia("nv-sample", 0x00e7_3211), Some(1)),
            (Slot::Nvidia("nv-bilinear", 0x0084_cd70), Some(1)),
        ],
    },
    Tweak {
        code: "nv-queue",
        risk: Risk::Safe,
        title: "Latencia mínima de NVIDIA",
        gain: "Menos retraso al apuntar",
        proof: Proof::Documented,
        detail: "Pone la baja latencia en Ultra: cada fotograma se prepara justo cuando la gráfica lo va a dibujar, sin esperar en cola.",
        cost: "Puede restar algún FPS si el procesador va al límite. En DirectX 12 y Vulkan decide el juego.",
        restart: false,
        need: Need::Nvidia,
        // Los tres valores que guarda la app de NVIDIA al elegir «Ultra».
        writes: &[
            (Slot::Nvidia("nv-queue", 0x007b_a09e), Some(1)),
            (Slot::Nvidia("nv-latency", 0x0005_f543), Some(2)),
            (Slot::Nvidia("nv-latency-on", 0x1083_5000), Some(1)),
        ],
    },
    Tweak {
        code: "cpu-reserve",
        risk: Risk::Safe,
        title: "Más procesador para el juego",
        gain: "Menos tirones con la CPU llena",
        proof: Proof::Documented,
        detail: "Windows guarda un 20 % del procesador para otras tareas cuando un juego pide prioridad. Pasa al 10 %, el mínimo que admite.",
        cost: "Las tareas en segundo plano pueden tardar un poco más mientras juegas.",
        restart: false,
        need: Need::Nothing,
        writes: &[(
            Slot::Registry(
                "cpu-reserve",
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
                "SystemResponsiveness",
            ),
            Some(10),
        )],
    },
    Tweak {
        code: "nv-shaders",
        risk: Risk::Safe,
        title: "Más sitio para sombreadores",
        gain: "Menos tirones si juegas a muchos juegos",
        proof: Proof::Documented,
        detail: "NVIDIA guarda los sombreadores ya preparados y al llenarse borra los más antiguos. Sube el límite a 100 GB para no repetir ese trabajo.",
        cost: "La caché puede ocupar más disco. La limpieza de la app la vacía cuando quieras.",
        restart: false,
        need: Need::Room,
        writes: &[(SHADERS, Some(LARGE_CACHE))],
    },
    Tweak {
        code: "gpu-hags",
        risk: Risk::Advanced,
        title: "Programación de GPU acelerada",
        gain: "Según el juego: de perder a ganar un poco",
        proof: Proof::Published,
        detail: "La gráfica reparte su propio trabajo en lugar del procesador. Compáralo con el medidor antes de quedarte con él.",
        cost: "Usa algo de memoria de vídeo. En algunos juegos causa tirones.",
        restart: true,
        need: Need::Scheduler,
        writes: &[(
            Slot::Registry(
                "gpu-hags",
                r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
                "HwSchMode",
            ),
            Some(2),
        )],
    },
    Tweak {
        code: "game-priority",
        risk: Risk::Advanced,
        title: "Prioridad en juegos protegidos",
        gain: "Menos tirones con apps abiertas",
        proof: Proof::Documented,
        detail: "Valorant, LoL, Fortnite, Apex o Siege no dejan que otra app les dé prioridad. Así Windows se la da al abrirlos.",
        cost: "Las demás apps van detrás del juego siempre, no solo con el Perfil FPS.",
        restart: false,
        need: Need::Nothing,
        writes: &[
            game!("game-valorant", "VALORANT-Win64-Shipping.exe"),
            game!("game-lol", "League of Legends.exe"),
            game!("game-fortnite", "FortniteClient-Win64-Shipping.exe"),
            game!("game-apex", "r5apex.exe"),
            game!("game-apex12", "r5apex_dx12.exe"),
            game!("game-siege", "RainbowSix.exe"),
            game!("game-pubg", "TslGame.exe"),
            game!("game-rust", "RustClient.exe"),
            game!("game-tarkov", "EscapeFromTarkov.exe"),
            game!("game-dbd", "DeadByDaylight-Win64-Shipping.exe"),
            game!("game-cod", "cod.exe"),
        ],
    },
    Tweak {
        code: "nv-vsync",
        risk: Risk::Advanced,
        title: "Sin sincronización vertical",
        gain: "Quita el tope de FPS de la pantalla",
        proof: Proof::Documented,
        detail: "Desactiva la sincronización en todos los juegos desde el controlador de NVIDIA.",
        cost: "La imagen puede verse cortada al girar la cámara.",
        restart: false,
        need: Need::Nvidia,
        writes: &[(Slot::Nvidia("nv-vsync", 0x00a8_79cf), Some(0x0841_6747))],
    },
    Tweak {
        code: "win-timer",
        risk: Risk::Advanced,
        title: "Temporizador global de Windows 11",
        gain: "Quizá FPS más regulares en juegos antiguos",
        proof: Proof::Untested,
        detail: "Un programa que pida más precisión se la da a todos, como antes de 2020. En redes se recomienda mucho, pero nadie ha publicado mediciones.",
        cost: "Gasta algo más de batería. Si el medidor no nota nada, deshazlo.",
        restart: true,
        need: Need::Eleven,
        writes: &[(
            Slot::Registry(
                "win-timer",
                r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel",
                "GlobalTimerResolutionRequests",
            ),
            Some(1),
        )],
    },
    Tweak {
        code: "sec-integrity",
        risk: Risk::Unsafe,
        title: "Quitar la integridad de memoria",
        gain: "Hasta +5 % de FPS y +15 % en los mínimos",
        proof: Proof::Published,
        detail: "Windows deja de comprobar cada controlador en una zona aislada. Microsoft reconoce que esa comprobación puede bajar los FPS.",
        cost: "Un programa malicioso con un controlador vulnerable podría tomar el control del equipo. Valorant y otros juegos pueden exigirla.",
        restart: true,
        need: Need::MemoryIntegrity,
        writes: &[(
            Slot::Registry("sec-integrity", INTEGRITY, "Enabled"),
            Some(0),
        )],
    },
    Tweak {
        code: "sec-vbs",
        risk: Risk::Unsafe,
        title: "Quitar el aislamiento por virtualización",
        gain: "Hasta +5 % de FPS según el equipo",
        proof: Proof::Published,
        detail: "Apaga la seguridad basada en virtualización, la capa que Windows usa para aislar contraseñas y controladores.",
        cost: "Tus credenciales de Windows y el núcleo quedan sin esa protección. Valorant y otros juegos pueden exigirla.",
        restart: true,
        need: Need::Virtualization,
        writes: &[(
            Slot::Registry("sec-vbs", GUARD, "EnableVirtualizationBasedSecurity"),
            Some(0),
        )],
    },
    Tweak {
        code: "fix-uac",
        risk: Risk::Repair,
        title: "Control de cuentas desactivado",
        gain: "Seguridad: no cambia los FPS",
        proof: Proof::Documented,
        detail: "Ahora cualquier programa que abras tiene permisos de administrador sin preguntarte. Se vuelve a activar.",
        cost: "Windows volverá a pedir confirmación al instalar programas.",
        restart: true,
        need: Need::Nothing,
        writes: &[(
            Slot::Registry(
                "fix-uac",
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                "EnableLUA",
            ),
            Some(1),
        )],
    },
    Tweak {
        code: "fix-spectre",
        risk: Risk::Repair,
        title: "Protección del procesador desactivada",
        gain: "Seguridad: puede restar algún FPS",
        proof: Proof::Published,
        detail: "Un programa quitó las protecciones contra Spectre y Meltdown. Una web maliciosa podría leer datos de otras apps. Se devuelven.",
        cost: "En procesadores antiguos el rendimiento puede bajar un poco.",
        restart: true,
        need: Need::Nothing,
        writes: &[
            (
                Slot::Registry("fix-spectre", MEMORY, "FeatureSettingsOverride"),
                None,
            ),
            (
                Slot::Registry("fix-spectre-mask", MEMORY, "FeatureSettingsOverrideMask"),
                None,
            ),
        ],
    },
    Tweak {
        code: "fix-boot",
        risk: Risk::Repair,
        title: "Temporizadores del arranque cambiados",
        gain: "Vuelve a la medición de tiempo de Windows",
        proof: Proof::Documented,
        detail: "Un pack de FPS cambió cómo cuenta el tiempo Windows. No hay mediciones que lo justifiquen y Microsoft lo reserva para depurar.",
        cost: "Ninguno: es la configuración con la que viene Windows.",
        restart: true,
        need: Need::Nothing,
        writes: &[
            (Slot::Boot("fix-tick", "useplatformtick"), None),
            (Slot::Boot("fix-clock", "useplatformclock"), None),
            (Slot::Boot("fix-dynamic", "disabledynamictick"), None),
        ],
    },
    Tweak {
        code: "fix-eco",
        risk: Risk::Repair,
        title: "Modo eficiencia bloqueado",
        gain: "El Perfil FPS frena mejor las apps",
        proof: Proof::Documented,
        detail: "Un programa impidió que Windows ahorre CPU en segundo plano. El Perfil FPS usa esa función para dejar sitio al juego.",
        cost: "Ninguno: es la configuración con la que viene Windows.",
        restart: true,
        need: Need::Nothing,
        writes: &[(
            Slot::Registry(
                "fix-eco",
                r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling",
                "PowerThrottlingOff",
            ),
            None,
        )],
    },
];

pub fn find(code: &str) -> Option<&'static Tweak> {
    TWEAKS.iter().find(|t| t.code == code)
}
