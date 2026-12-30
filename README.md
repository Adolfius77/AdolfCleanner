<p align="center">
  <img src="assets/adolfcleanner.svg" width="96" height="96" alt="Logotipo de AdolfCleanner">
</p>

<h1 align="center">AdolfCleanner</h1>

<p align="center">
  Más FPS, menos latencia y más espacio libre en tu PC con Windows.<br>
  Gratis, sin cuenta y sin anuncios.
</p>

<p align="center">
  <a href="../../releases/latest/download/AdolfCleanner.exe"><strong>Descargar para Windows</strong></a>
  ·
  <a href="https://adolfius77.github.io/AdolfCleanner/">Página web</a>
  ·
  <a href="docs/GUIA.md">Guía de uso</a>
  ·
  <a href="README.en.md">English</a>
</p>

<p align="center">
  <img src="docs/img/resumen.webp" width="830" alt="Pantalla Resumen, con la salud del PC, el botón Subir FPS y el uso del procesador, la memoria, la gráfica y el disco">
</p>

## Qué hace

- **Sube los FPS.** Revisa tu PC y ordena lo que falta por hacer, de más a menos ganancia. **Optimizar todo** lo aplica después de una sola revisión.
- **Baja la latencia.** Hasta 13 ajustes para que Windows, la gráfica, el mouse y el teclado respondan antes. Nunca activa V-Sync.
- **Ajusta tus juegos.** Tiene perfiles gráficos para Fortnite, GTA V, FiveM, Counter-Strike 2, League of Legends, Minecraft, Roblox, Rocket League, Apex Legends, Deadlock, Dota 2 y otros juegos de Unreal Engine.
- **Mide el resultado.** El Medidor cuenta los FPS reales de tu juego durante 30 segundos, dice qué lo frena y compara el antes y el después.
- **Libera espacio.** Analiza cada disco y separa lo que puedes borrar sin miedo, lo que conviene revisar y lo que no se toca.
- **Desinstala.** Quita programas, apps de la Microsoft Store y varias apps de Windows a la vez.

Está en 14 idiomas y puedes añadir el tuyo.

<p align="center">
  <img src="docs/img/turbo.webp" width="400" alt="Turbo, con los pasos que más FPS dan ordenados de más a menos ganancia">
  <img src="docs/img/medidor.webp" width="400" alt="Medidor, con los FPS de un juego antes y después de un cambio">
</p>
<p align="center">
  <img src="docs/img/latencia.webp" width="400" alt="Latencia, con los ajustes que hacen que el PC responda antes">
  <img src="docs/img/limpieza.webp" width="400" alt="Limpieza, con lo que ocupa un disco y lo que se puede borrar">
</p>
<p align="center"><sub>Las imágenes usan datos de ejemplo. No son resultados medidos.</sub></p>

## Descargar

1. Baja [AdolfCleanner.exe](../../releases/latest/download/AdolfCleanner.exe). Pesa 3 MB.
2. Ábrelo. No hay que instalar nada.

Necesitas Windows 10 u 11 de 64 bits. Los ajustes de la gráfica son para NVIDIA; lo demás funciona en cualquier equipo.

¿Ya la usas? Baja el archivo nuevo, cierra la app y sustituye el anterior. Tus ajustes se conservan. Desde la 0.9.4, la app te avisa cuando sale otra versión.

> [!NOTE]
> **¿Aparece «Windows protegió su PC»?** Windows avisa cuando una app es nueva y no está firmada, como esta. Comprueba que la has bajado de esta página y pulsa **Más información → Ejecutar de todas formas**.

GitHub construye cada versión a partir de este código, el antivirus de Microsoft la analiza y se publica con su huella SHA-256. Para compararla con tu archivo, usa este comando en PowerShell:

```powershell
Get-FileHash .\AdolfCleanner.exe
```

## Qué cambia en tu PC

- Ves la lista de cambios antes de aplicarlos. Nada se toca hasta que confirmas.
- La app guarda el valor anterior de cada ajuste. Puedes recuperarlos de uno en uno o todos juntos en **Ajustes → Restaurar todo**.
- Se abre sin permisos de administrador. Los pide solo para los ajustes de **Turbo** y de la gráfica, y para usar el **Medidor**.
- No desactiva Defender, el Control de cuentas ni Windows Update.

> [!WARNING]
> **Turbo → Inseguros** tiene dos ajustes que apagan protecciones de Windows: la integridad de memoria y el aislamiento por virtualización. Explican qué queda expuesto y piden una confirmación aparte. **Optimizar todo** nunca los incluye.
>
> **Restaurar** devuelve ajustes, no archivos. Lo que borras de forma permanente o desinstalas no se recupera desde la app.

Los FPS que ganes dependen de tu equipo y de cada juego. Mide antes y después con el **Medidor**.

## Privacidad

No hay cuenta, anuncios ni telemetría. La app solo se conecta a Internet para dos cosas:

- **Avisarte de versiones nuevas.** Una vez al día mira en GitHub cuál es la última. No envía nada de tu equipo ni descarga nada; GitHub ve tu IP, como cualquier página que visitas. Se apaga en **Ajustes → Avisar de versiones nuevas**.
- **La prueba de conexión**, solo cuando la inicias. Pregunta a tu router y a un servidor público de Cloudflare (`1.1.1.1`).

## Más información

- [Guía de uso](docs/GUIA.md): cada página de la app, paso a paso.
- [Turbo y Medidor](docs/TURBO.md): qué escribe cada ajuste, cuánto se ha medido, las fuentes y los trucos descartados.
- [Latencia](docs/LATENCIA.md) y [gráficos por juego](docs/GRAFICOS.md).
- [Novedades](CHANGELOG.md) de cada versión.

## ¿Algo no va bien?

Pulsa **Actividad → Copiar diagnóstico** y pégalo en un [aviso nuevo](../../issues/new). No incluye tu nombre de usuario ni las rutas de tus carpetas, pero los avisos son públicos: échale un vistazo antes de enviarlo.

## Compilar

Con Rust 1.88 o posterior en su versión GNU y MinGW-w64 en el PATH:

```powershell
cargo build --release --locked
```

En [Desarrollo](docs/DESARROLLO.md) están los requisitos, las pruebas, la organización del código y cómo se publica una versión.

[![Pruebas y publicación](https://github.com/Adolfius77/AdolfCleanner/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Adolfius77/AdolfCleanner/actions/workflows/ci.yml)

## Licencia

© 2026 Los autores de AdolfCleanner, con licencia [GPL-3.0 o posterior](LICENSE). Puedes usar, estudiar, modificar y compartir AdolfCleanner. Si publicas una versión modificada, su código también tiene que ser libre. Las licencias de las piezas de terceros están en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

Windows, NVIDIA, Fortnite y los demás nombres son marcas de sus dueños. Este proyecto no está afiliado a ellos.
