# Desarrollo

Cómo se compila AdolfCleanner, cómo está organizado el código y qué comprueban las pruebas.

El proyecto se llamó antes Pulso. El paquete, las claves del registro y las carpetas de datos conservan ese nombre para no perder los respaldos ni las preferencias de quien ya usa la app.

## Compilar y probar

Usa Rust estable 1.88 o posterior para Windows x64. Las descargas se compilan con la versión GNU (`stable-x86_64-pc-windows-gnu`) y MinGW-w64, con `windres`, `gcc`, `as` y `dlltool` en el PATH. El proyecto también está preparado para MSVC, desde Developer PowerShell con las herramientas de C++ y el SDK de Windows (`rc.exe`), aunque esa compilación no se ha comprobado. Ejecuta estos comandos en la carpeta que contiene Cargo.toml.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
```

El tema, la pausa al minimizar y el intervalo de lecturas se guardan en el perfil local del usuario, en `HKCU\Software\Pulso`. Las pruebas de tema cambian únicamente el estado en memoria.

El binario se genera de forma predeterminada en `target\release\adolfcleanner.exe`. Las pruebas de escritura del optimizador usan un sistema simulado. La prueba de prioridad utiliza un proceso creado por la propia prueba. Las de Turbo trabajan en una clave privada de `HKCU\Software\Pulso` que se borra al terminar. La prueba de renderizado dibuja en memoria. Con `PULSO_TEST_FRAMES=<carpeta>` guarda las capturas; `PULSO_TEST_STAGES` y `PULSO_TEST_LOOK` eligen cuáles, en cualquier idioma y tema (por ejemplo, `Dark-En-1485`). Las imágenes de `docs/img` salen de ahí. Con `PULSO_CHECK_FIT=1` y `-- --nocapture`, además lista las traducciones que tuvieron que reducir la letra. La medición opcional del inventario real de archivos se omite por defecto.

La prueba de renderizado no lee tu equipo. Mientras corre, los discos, las apps abiertas, el inicio automático y los ajustes salen de `src/example.rs`, así que las pantallas son iguales en cualquier PC y no muestran nada tuyo.

## Cómo está organizado

- `src/optimize/mod.rs` calcula los cambios, comprueba que la selección siga vigente, guarda el estado original y verifica el resultado de cada opción.
- `src/optimize/native.rs` contiene las llamadas a Windows. El plan usa `PowerGetActiveScheme`, `PowerEnumerate` y `PowerSetActiveScheme`. Las animaciones usan `SystemParametersInfoW`.
- La reapertura usa `RestartApps` en `HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon`. Las capturas usan `HistoricalCaptureEnabled` en `HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR`.
- `src/optimize/startup.rs` comprueba nombres y ejecutables conocidos en el inicio del usuario. Solo administra el estado de aprobación en `Explorer\StartupApproved\Run` y guarda un respaldo en `HKCU\Software\Pulso\InicioV1`. Mantiene intacta la instrucción original de inicio. Si cambia la entrada o el formato es desconocido, se omite la operación. Estas preferencias pueden variar con la versión de Windows. Verifica el estado en [Aplicaciones de inicio de Windows](https://support.microsoft.com/en-us/windows/experience/startup-boot/configure-startup-applications-in-windows) si el fabricante vuelve a activarlas.
- `src/disk` analiza unidades completas. Hasta cuatro lectores comparten una cola de carpetas y usan `FindFirstFileExW` con búsqueda básica y lotes grandes, sin abrir los archivos. No sigue puntos de unión y no cuenta los archivos en la nube que no ocupan espacio local. `advice.rs` calcula las recomendaciones y reutiliza las comprobaciones de `src/cleanup/fs_guard.rs` para borrar. Los archivos con enlaces duros, comunes dentro de Windows, pueden contarse más de una vez, así que los totales son aproximados.
- La pestaña Revisar archivos distribuye las subcarpetas entre un máximo de cuatro lectores y limita cada análisis a 60 000 entradas, 5 000 candidatos y cinco niveles de subcarpetas. Si se alcanza un límite, la interfaz marca el análisis como parcial. Antes de eliminar o mover, se comprueban otra vez la identidad y los metadatos del archivo.
- El modo de juego controla `AutoGameModeEnabled` en `HKCU\Software\Microsoft\GameBar` y la preferencia de compatibilidad `AllowAutoGameMode` cuando esta última ya existe. Las preferencias de Windows pueden variar según la versión. La verificación comprueba el valor guardado, sin medir los FPS ni el comportamiento del juego.
- Los valores originales se guardan en `HKCU\Software\Pulso\OriginalesV1`. Este respaldo local se usa para restaurar las opciones incluso tras volver a abrir AdolfCleanner. Si el valor anterior estaba ausente, la restauración retira la preferencia que creó AdolfCleanner. Conserva el respaldo hasta restaurar tus opciones.
- Cada tarjeta se procesa por separado. Una opción puede completarse aunque falle otra. AdolfCleanner compara el estado al confirmar y evita aplicar una propuesta obsoleta. La restauración necesita que siga disponible el plan de energía original.
- `src/turbo` contiene el catálogo cerrado de ajustes avanzados, la copia de los valores originales y el paso a administrador. `src/boost.rs` ordena el plan y `src/meter` cuenta los fotogramas.
- `src/sweep.rs` decide qué entra en **Optimizar todo** y `src/batch.rs` reparte un cambio confirmado entre sus partes. Ninguno escribe nada: usan los respaldos de `src/optimize`, `src/turbo` y `src/games`.
- `src/lag` decide qué retrasos se pueden quitar, mide el mouse y prueba la conexión (`net.rs`). Los cambios los hacen `src/optimize`, `src/turbo` y `src/games`, con sus respaldos.
- `src/optimize/hardware.rs` lee las tablas de la BIOS y los datos de Windows para revisar el montaje. No necesita permisos.
- `src/programs/spare.rs` contiene la lista cerrada de apps de Windows que se pueden quitar a la vez.
- `src/journal.rs` guarda la actividad sin rutas.
- `src/games` describe en `catalog.rs` qué valores de cada juego se pueden bajar. `format.rs` cambia solo esos valores y conserva el resto del archivo byte a byte.
- `src/play` lee los juegos instalados de cada lanzador y los abre con él. `epic.rs` entiende los dos lanzadores de Epic Games.
- `src/state.rs` coordina las tareas en segundo plano y las confirmaciones. `src/ui` dibuja las vistas. `src/monitor.rs`, `src/process.rs` y `src/cleanup` separan el monitoreo, los ajustes temporales y las operaciones sobre archivos.

## Tiempo real y animaciones

- **Ajustes → Lecturas en tiempo real** elige cada cuánto se leen la CPU, la memoria y el disco: 0.5 s, 1 s (predeterminado) o 2 s. Los gráficos guardan 60 lecturas y avanzan de derecha a izquierda; cada punto nuevo entra deslizándose. La lista de apps se actualiza cada 2 s.
- `src/ui/motion.rs` suaviza colores, posiciones y cifras con un amortiguado exponencial que no depende de los fotogramas por segundo. Cada valor se identifica por la posición del control, así que no hay estado de animación en la lógica de la app.
- La ventana solo pide fotogramas mientras algo se mueve: unos 60 por segundo para transiciones de la interfaz y 30 para gráficos y cifras. En reposo no hay temporizador de fotogramas. Con el Resumen en vivo, la app usa alrededor del 0.2 % de la CPU en un equipo de 12 hilos.
- Si en Windows está desactivado **Mostrar animaciones**, la app dibuja directamente el estado final.

## Interfaz

Los fondos, textos, interruptores, avisos y gráficos usan la paleta del tema activo. Las portadas llevan luces azules y violetas y un velocímetro que marca la salud del PC o los FPS. Se dibujan en [código vectorial](../src/ui/art.rs) con la resolución de cada pantalla. Los textos usan Segoe UI Variable y los iconos, Segoe Fluent Icons, con las fuentes de Windows 10 como alternativa. Los gráficos usan azul para la CPU, violeta para la RAM, rosa para la GPU y cian para el disco. El ámbar señala avisos y el rojo identifica las operaciones destructivas. La paleta se define en [src/ui/palette.rs](../src/ui/palette.rs).

## Añadir un idioma al ejecutable

- Los textos del código están en español y sirven de clave. Cada lista de [src/i18n/textos](../src/i18n/textos) tiene las mismas líneas que `es.txt` y en el mismo orden. Los huecos `{}` aceptan cualquier texto y `{n}`, solo cifras. Los mensajes compuestos, como «Espacio liberado · 3 GB · 12 elementos», se traducen por partes.
- Crea la lista y añade una línea a `INCLUDED` en [src/i18n/mod.rs](../src/i18n/mod.rs). Las pruebas comprueban que no falte ningún texto y que cada traducción conserve sus huecos.
- `Canvas::text` traduce al dibujar. Si una traducción no cabe, la letra se reduce un poco antes de cortarse. Los nombres de archivos, carpetas, discos y apps se dibujan con `Canvas::plain` y se muestran tal cual.
- La prueba de pantallas recorre 144 estados en los 14 idiomas y falla si un texto queda cortado o sin traducir, también cuando se dibuja con `Canvas::plain`. Los nombres propios de los datos de prueba se declaran en `NAMES`: cualquier otro cuenta como falta. El español y el alemán se dibujan además en cuatro combinaciones de tamaño y escala, con los dos temas.
- El nombre visible es AdolfCleanner. Las claves de registro, los mutex y la carpeta de resguardo siguen usando `Pulso` para conservar los respaldos y las preferencias ya guardados.

## Logos de las apps

Juegos, programas y apps muestran su logo real, leído del propio equipo y sin conexión:

- **Biblioteca**: el icono que Steam guarda de cada juego en `appcache\librarycache`, el ejecutable de League of Legends o VALORANT, o el ejecutable que indica Epic Games.
- **Juegos → Gráficos** y **Latencia → Juegos**: el mismo logo de la Biblioteca. Si el juego no sale ahí, el que Steam tiene guardado o el del lanzador de Minecraft.
- **Desinstalar**: el icono declarado por el programa (`.exe`, `.ico` o el primero de una `.dll`), el que Windows Installer guardó en `Windows\Installer\{producto}` o, si no hay ninguno, el ejecutable principal de su carpeta. Las apps de la Microsoft Store usan el logo de su paquete.
- **Resumen**, **Aplicaciones**, **Perfil FPS** e **Inicio automático**: el icono del ejecutable en marcha o registrado.

Las imágenes PNG y JPG se decodifican con los códecs de Windows, solo desde unidades locales y hasta 2 MB. Si no hay logo (por ejemplo, en bibliotecas de Visual C++ o actualizaciones de Windows), se muestra la inicial del nombre con un color.

## Mascota

Solo pide fotogramas durante un gesto y respeta la opción de Windows de no mostrar animaciones. El estado está en `src/mascot.rs` y el dibujo, en `src/ui/mascot.rs`.

## Logotipo

El [monograma AC](../assets/adolfcleanner.svg) combina la A con un arco de velocímetro. La ventana, la barra lateral y la bandeja de Windows comparten el [icono multirresolución](../assets/pulso.ico). El archivo incluye 13 tamaños, desde 16 hasta 256 píxeles.

El icono ya está listo para compilar. Solo si editas el SVG, usa Node.js con `@resvg/resvg-js@2.6.2` y ejecuta `node tools/icon.cjs` en la raíz del proyecto. Puedes añadir un nombre de archivo PNG al comando para exportar el diseño a 1024 × 1024 píxeles.

## Referencias técnicas

Microsoft documenta la [lectura de preferencias de Windows 11](https://learn.microsoft.com/en-us/windows/apps/develop/settings/settings-windows-11), los [ajustes visuales mediante SystemParametersInfoW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfow), la [selección del plan de energía](https://learn.microsoft.com/en-us/windows/win32/api/powersetting/nf-powersetting-powersetactivescheme) y los [accesos a Configuración](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings-app).
