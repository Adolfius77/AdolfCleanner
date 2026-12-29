//! Integra el icono, la versión y el manifiesto sin dependencias en ejecución.
use std::{env, path::PathBuf, process::Command};

fn main() {
    for name in ["pulso.rc", "pulso.ico", "pulso.manifest"] {
        println!("cargo:rerun-if-changed=assets/{name}");
    }
    println!("cargo:rerun-if-env-changed=PULSO_PREPROCESSOR");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let file = out.join(if msvc { "pulso.res" } else { "pulso.o" });
    let status = if msvc {
        Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&file)
            .arg("assets/pulso.rc")
            .status()
    } else {
        let mut resource = Command::new("windres");
        if let Ok(cpp) = env::var("PULSO_PREPROCESSOR") {
            resource.arg(format!("--preprocessor={cpp}"));
        }
        resource
            .args(["-i", "assets/pulso.rc", "-O", "coff", "-o"])
            .arg(&file)
            .status()
    };
    assert!(
        status
            .expect("Instala el SDK de Windows (rc.exe) o MinGW (windres) y revisa PATH")
            .success(),
        "No se pudieron compilar los recursos de Windows"
    );
    println!("cargo:rustc-link-arg-bin=adolfcleanner={}", file.display());
}
