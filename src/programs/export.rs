//! Informe local sin scripts, enlaces externos, rutas ni órdenes de desinstalación.
use super::{Programs, Tab};
use crate::{
    cleanup::{fs_guard, known},
    i18n::{self, tr},
    monitor::size,
};
use std::{
    fmt::Write as _,
    fs::File,
    io::{self, Write as _},
    path::{Path, PathBuf},
};
use windows::Win32::{System::SystemInformation::GetLocalTime, UI::Shell::FOLDERID_Downloads};

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
impl Programs {
    pub fn can_export(&self) -> bool {
        !self.busy() && self.tab != Tab::Traces && !self.filtered.is_empty()
    }
    pub(super) fn html(&self) -> String {
        let lang = i18n::current().tag();
        let title = tr("Programas instalados");
        let mut text = format!(
            r#"<!doctype html><html lang="{lang}"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline'">
<title>{title} · AdolfCleanner</title>
<style>body{{background:#f6f7fa;color:#181b23;font:15px/1.45 system-ui;margin:4% auto;padding:0 3%;max-width:1080px}}h1{{margin:12px 0}}b,th{{color:#005abb}}table{{width:100%;border-collapse:collapse;background:#fff}}td,th{{border-bottom:1px solid #dce0e8;padding:12px 16px;text-align:left;overflow-wrap:anywhere}}@media print{{body,table,b,th{{background:white;color:black}}}}</style>
<body><b>AdolfCleanner</b><h1>{title}</h1><p>{} · {} · {}</p><table><thead><tr>"#,
            tr(self.tab.label()),
            escape(&self.volume.label()),
            self.filtered.len()
        );
        for key in [
            "APLICACIÓN",
            "Editor",
            "Versión",
            "DISCO",
            "TAMAÑO",
            "FECHA",
        ] {
            let _ = write!(text, "<th>{}</th>", tr(key));
        }
        text.push_str("</tr></thead><tbody>");
        for &i in &self.filtered {
            let Some(e) = self.entry(i) else {
                continue;
            };
            let _ = write!(
                text,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                escape(&e.name),
                escape(&e.publisher),
                escape(&e.version),
                e.volume_name(),
                e.bytes.map(size).unwrap_or_else(|| "—".into()),
                e.when()
            );
        }
        text.push_str("</tbody></table></body></html>");
        text
    }
    pub(super) fn save_in(&self, dir: &Path) -> io::Result<PathBuf> {
        if !self.can_export() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let _guards = fs_guard::directories(dir, false)?;
        let t = unsafe { GetLocalTime() };
        let base = format!(
            "AdolfCleanner-{:04}{:02}{:02}-{:02}{:02}{:02}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
        );
        for i in 0..100 {
            let name = if i == 0 {
                format!("{base}.html")
            } else {
                format!("{base}-{i}.html")
            };
            let path = dir.join(name);
            let mut f = match File::create_new(&path) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                other => other?,
            };
            f.write_all(self.html().as_bytes())?;
            f.flush()?;
            return Ok(path);
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
    pub fn export(&mut self) {
        let success = known(&FOLDERID_Downloads).is_some_and(|dir| self.save_in(&dir).is_ok());
        self.note = Some((
            if success {
                "Lista guardada en Descargas."
            } else {
                "No se pudo guardar la lista en Descargas."
            },
            success,
        ));
    }
}
