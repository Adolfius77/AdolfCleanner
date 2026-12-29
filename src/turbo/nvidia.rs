//! Ajustes globales del controlador de NVIDIA mediante NVAPI (sesiones DRS). Son
//! los mismos valores que guardan la app y el Panel de control de NVIDIA. Sin
//! una gráfica de NVIDIA, `Driver::open` devuelve `None`.
use super::Failure;
use std::{ffi::c_void, sync::OnceLock};
use windows::{
    Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    core::{s, w},
};

type Handle = *mut c_void;
type Query = unsafe extern "C" fn(u32) -> *const c_void;

const OK: i32 = 0;
const SETTING_NOT_FOUND: i32 = -160;
const NEEDS_ADMIN: i32 = -137;
const DWORD_TYPE: u32 = 0;
/// El valor está en el propio perfil global y no heredado de otro.
const HERE: u32 = 0;

/// `NVDRS_SETTING_V1` de nvapi.h. Las uniones se guardan como bytes: aquí solo
/// se usan sus primeros cuatro, el valor de 32 bits.
#[repr(C, packed(4))]
struct Setting {
    version: u32,
    name: [u16; 2048],
    id: u32,
    kind: u32,
    location: u32,
    current_is_predefined: u32,
    predefined_is_valid: u32,
    predefined: [u8; 4100],
    current: [u8; 4100],
}
const VERSION: u32 = size_of::<Setting>() as u32 | 1 << 16;

impl Setting {
    fn boxed(id: u32, value: u32) -> Box<Self> {
        // SAFETY: todos los campos son enteros y admiten el valor cero.
        let mut s: Box<Self> = unsafe { Box::new(std::mem::zeroed()) };
        s.version = VERSION;
        s.id = id;
        s.kind = DWORD_TYPE;
        s.current[..4].copy_from_slice(&value.to_le_bytes());
        s
    }
    fn value(&self) -> u32 {
        let c = self.current;
        u32::from_le_bytes([c[0], c[1], c[2], c[3]])
    }
}

type Create = unsafe extern "C" fn(*mut Handle) -> i32;
type OnSession = unsafe extern "C" fn(Handle) -> i32;
type Global = unsafe extern "C" fn(Handle, *mut Handle) -> i32;
type Get = unsafe extern "C" fn(Handle, Handle, u32, *mut Setting) -> i32;
type Set = unsafe extern "C" fn(Handle, Handle, *mut Setting) -> i32;
type Delete = unsafe extern "C" fn(Handle, Handle, u32) -> i32;
type GetAny = unsafe extern "C" fn(Handle, Handle, u32, *mut Setting, *mut u32) -> i32;
type SetAny = unsafe extern "C" fn(Handle, Handle, *mut Setting, u32, u32) -> i32;

/// Cómo se lee y se escribe un ajuste. Los controladores actuales esconden la
/// baja latencia a las funciones publicadas en nvapi.h y la muestran a las que
/// usa NVIDIA Profile Inspector. Las publicadas quedan para los anteriores.
enum Access {
    Any(GetAny, SetAny, Delete),
    Published(Get, Set, Delete),
}
impl Access {
    unsafe fn get(&self, session: Handle, profile: Handle, id: u32, out: &mut Setting) -> i32 {
        unsafe {
            match self {
                Self::Any(get, ..) => get(session, profile, id, out, &mut 0),
                Self::Published(get, ..) => get(session, profile, id, out),
            }
        }
    }
    unsafe fn set(&self, session: Handle, profile: Handle, setting: &mut Setting) -> i32 {
        unsafe {
            match self {
                Self::Any(_, set, _) => set(session, profile, setting, 0, 0),
                Self::Published(_, set, _) => set(session, profile, setting),
            }
        }
    }
    unsafe fn delete(&self, session: Handle, profile: Handle, id: u32) -> i32 {
        let (Self::Any(.., delete) | Self::Published(.., delete)) = self;
        unsafe { delete(session, profile, id) }
    }
}

/// Funciones de nvapi64.dll. NVIDIA las entrega por identificador.
struct Api {
    create: Create,
    destroy: OnSession,
    load: OnSession,
    save: OnSession,
    global: Global,
    access: Access,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        // Solo desde System32, para no cargar una copia de otra carpeta.
        let lib = LoadLibraryExW(w!("nvapi64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let query: Query =
            std::mem::transmute(GetProcAddress(lib, s!("nvapi_QueryInterface"))? as *const c_void);
        let find = |id| Some(query(id)).filter(|p| !p.is_null());
        // SAFETY: firmas de nvapi.h para cada identificador publicado. Las de
        // `Access::Any` son las del código abierto de NVIDIA Profile Inspector.
        let start: unsafe extern "C" fn() -> i32 = std::mem::transmute(find(0x0150_e828)?);
        if start() != OK {
            return None;
        }
        let any = || {
            Some(Access::Any(
                std::mem::transmute::<*const c_void, GetAny>(find(0xea99_498d)?),
                std::mem::transmute::<*const c_void, SetAny>(find(0x8a2c_f5f5)?),
                std::mem::transmute::<*const c_void, Delete>(find(0xd20d_29df)?),
            ))
        };
        let published = || {
            Some(Access::Published(
                std::mem::transmute::<*const c_void, Get>(find(0x73bf_8338)?),
                std::mem::transmute::<*const c_void, Set>(find(0x577d_d202)?),
                std::mem::transmute::<*const c_void, Delete>(find(0xe4a2_6362)?),
            ))
        };
        Some(Api {
            create: std::mem::transmute::<*const c_void, Create>(find(0x0694_d52e)?),
            destroy: std::mem::transmute::<*const c_void, OnSession>(find(0xdad9_cff8)?),
            load: std::mem::transmute::<*const c_void, OnSession>(find(0x375d_bd6b)?),
            save: std::mem::transmute::<*const c_void, OnSession>(find(0xfcbc_7e14)?),
            global: std::mem::transmute::<*const c_void, Global>(find(0x617b_ff9f)?),
            access: any().or_else(published)?,
        })
    })
    .as_ref()
}

fn check(code: i32) -> Result<(), Failure> {
    match code {
        OK => Ok(()),
        NEEDS_ADMIN => Err(Failure::Denied),
        _ => Err(Failure::Driver),
    }
}

/// Sesión con una copia de los ajustes. Nada cambia en el equipo hasta `save`.
pub struct Driver {
    api: &'static Api,
    session: Handle,
    profile: Handle,
}

impl Driver {
    pub fn open() -> Option<Self> {
        let api = api()?;
        let mut driver = Self {
            api,
            session: std::ptr::null_mut(),
            profile: std::ptr::null_mut(),
        };
        unsafe {
            if (api.create)(&mut driver.session) != OK {
                return None;
            }
            // A partir de aquí Drop cierra la sesión.
            let ready = (api.load)(driver.session) == OK
                && (api.global)(driver.session, &mut driver.profile) == OK
                && !driver.profile.is_null();
            ready.then_some(driver)
        }
    }

    /// Valor elegido por el usuario. `None` si se usa el predeterminado.
    pub fn read(&self, id: u32) -> Result<Option<u32>, Failure> {
        let mut setting = Setting::boxed(id, 0);
        let access = &self.api.access;
        match unsafe { access.get(self.session, self.profile, id, &mut setting) } {
            SETTING_NOT_FOUND => Ok(None),
            code => {
                check(code)?;
                if setting.kind != DWORD_TYPE {
                    return Err(Failure::Driver);
                }
                let chosen = setting.location == HERE && setting.current_is_predefined == 0;
                Ok(chosen.then(|| setting.value()))
            }
        }
    }

    pub fn write(&mut self, id: u32, value: Option<u32>) -> Result<(), Failure> {
        let access = &self.api.access;
        let code = unsafe {
            match value {
                Some(v) => access.set(self.session, self.profile, &mut Setting::boxed(id, v)),
                None => match access.delete(self.session, self.profile, id) {
                    SETTING_NOT_FOUND => OK,
                    code => code,
                },
            }
        };
        check(code)
    }

    /// Guarda los cambios en el controlador. Requiere permisos de administrador.
    pub fn save(&mut self) -> Result<(), Failure> {
        check(unsafe { (self.api.save)(self.session) })
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        unsafe {
            (self.api.destroy)(self.session);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_matches_the_published_header() {
        assert_eq!(size_of::<Setting>(), 12320);
        assert_eq!(VERSION, 0x13020);
        assert_eq!(std::mem::offset_of!(Setting, id), 4100);
        assert_eq!(std::mem::offset_of!(Setting, current), 8220);
    }

    /// Usa una copia en memoria: nunca llama a `save`, así que el controlador
    /// del equipo conserva sus ajustes. `cargo test -- --ignored driver_copy`.
    #[test]
    #[ignore]
    fn driver_copy_round_trip() {
        let Some(mut d) = Driver::open() else {
            println!("Sin controlador de NVIDIA");
            return;
        };
        for (name, id) in [
            ("energía", 0x1057_eb71),
            ("calidad", 0x00ce_2691),
            ("anisótropo", 0x00e7_3211),
            ("bilineal", 0x0084_cd70),
            ("cola", 0x007b_a09e),
            ("latencia", 0x0005_f543),
            ("latencia activa", 0x1083_5000),
            ("vsync", 0x00a8_79cf),
        ] {
            let before = d.read(id).unwrap();
            for value in [1, 0x14] {
                d.write(id, Some(value)).unwrap();
                assert_eq!(d.read(id), Ok(Some(value)), "{name}");
            }
            d.write(id, None).unwrap();
            let clean = d.read(id).unwrap();
            d.write(id, before).unwrap();
            assert_eq!(d.read(id), Ok(before), "{name}");
            println!("{name}: ahora {before:x?} · sin elegir {clean:x?}");
        }
        drop(d);
        assert!(Driver::open().unwrap().read(0x1057_eb71).is_ok());
    }
}
