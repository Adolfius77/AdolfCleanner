# Subir FPS: tu plan, Turbo y Medidor

Este documento explica qué cambia cada ajuste de la versión 0.9, cuánto se ha medido, qué se pierde y de dónde sale cada dato. También recoge los trucos que se descartaron.

## Tu plan

**Turbo → Tu plan** ordena de más a menos ganancia lo que falta por hacer en el equipo. Solo aparecen los pasos que le afectan.

| Paso | Por qué está en la lista |
| --- | --- |
| Juega a 1080p | Con una gráfica modesta y una pantalla de más resolución, es el cambio que más FPS da. La cifra «hasta» es la diferencia de píxeles: de 1440p a 1080p hay un 77 % más de margen como máximo. En una GTX 1650 GDDR6 Tom's Hardware midió un 46 % de media. |
| Controlador de gráficos | Una actualización de Windows 11 de octubre de 2025 bajó los FPS en algunos juegos. NVIDIA lo corrigió en el controlador 581.94. El aviso aparece solo si el equipo tiene esa versión de Windows y un controlador anterior. |
| Montaje del equipo | Pantalla conectada a la placa base, gráfica en una ranura lenta, RAM por debajo de su velocidad o en un solo canal, y Resizable BAR apagado en una Intel Arc. Se explica qué cambiar; la app no puede hacerlo. |
| Gráficos de tus juegos | Perfiles por juego con copia de la configuración. Consulta [GRAFICOS.md](GRAFICOS.md). |
| Turbo seguro | Los ajustes de la primera pestaña. |
| Latencia | Lo que retrasa la respuesta en Windows y en la gráfica, en un solo paso. Consulta [LATENCIA.md](LATENCIA.md). |
| Perfil FPS automático | Prioridad para el juego y un «carril» de núcleos libre de otras apps. |
| Windows sin actualizar | Aparece si pasan tres meses sin actualizaciones. |
| Repara lo que cambió un pack de FPS | Protecciones apagadas o valores que no ayudan. |

**Jugar a 1080p** se prueba una vez durante 15 segundos. Si la aceptas, **Jugar** baja la pantalla antes de abrir el juego y la devuelve al cerrarlo. También se restaura al salir de la app.

## Turbo

Cada ajuste se revisa antes de aplicarlo: qué hace, qué ganas y qué pierdes. El valor anterior se guarda y **Deshacer** lo recupera. Si después lo cambiaste por tu cuenta, se respeta. **Ajustes → Restaurar todo** también los incluye.

### Seguros

| Ajuste | Qué escribe | Qué se sabe |
| --- | --- | --- |
| Gráfica a máximo rendimiento | NVIDIA `0x1057EB71` = 1 | De 8 a 12 FPS cuando limita el procesador y 2 o menos cuando limita la gráfica. |
| Texturas en alto rendimiento | NVIDIA `0x00CE2691` = 20, `0x00E73211` = 1, `0x0084CD70` = 1 | Documentado por NVIDIA, sin cifras. Las texturas lejanas pierden algo de nitidez. |
| Latencia mínima de NVIDIA | NVIDIA `0x007BA09E` = 1, `0x0005F543` = 2, `0x10835000` = 1 | Es la opción **Ultra** de la app de NVIDIA. Reduce el retraso y no sube los FPS. En DirectX 12 y Vulkan decide el juego. |
| Más procesador para el juego | `SystemResponsiveness` = 10 en `HKLM\…\Multimedia\SystemProfile` | Windows reserva un 20 % por defecto. Los valores menores que 10, como el 0 que ponen muchos packs, se tratan como 20. |
| Más sitio para sombreadores | NVIDIA `0x00AC8497` = 102400 (MB) | NVIDIA guarda 16 GB si no se cambia nada. En redes se recomienda ponerlo en 10 GB, que es menos de lo que ya hay. Solo aparece con 200 GB libres o más. Evita repetir trabajo si juegas a muchos juegos; no sube la media. |

### Avanzados

Dependen del equipo y del juego. Actívalos de uno en uno y compara con el Medidor.

| Ajuste | Qué escribe | Qué se sabe |
| --- | --- | --- |
| Programación de GPU acelerada | `HwSchMode` = 2 | Las pruebas publicadas van de perder a ganar un poco. |
| Prioridad en juegos protegidos | `CpuPriorityClass` = 6 en `Image File Execution Options\<juego>\PerfOptions` | Es la forma de dar prioridad a un juego cuyo antitrampas impide cambiarla. Se usa «por encima de lo normal», no «alta». |
| Sin sincronización vertical | NVIDIA `0x00A879CF` = `0x08416747` | Quita el tope de la pantalla. Puede verse la imagen cortada. |
| Temporizador global de Windows 11 | `GlobalTimerResolutionRequests` = 1 en `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\kernel` | Un programa que pide más precisión se la da a todos, como antes de 2020. Es de lo más recomendado en redes y no se encontraron mediciones controladas. Compáralo con el Medidor y deshazlo si no notas nada. |

### Inseguros

Quitan una protección real. Para confirmarlos hay que marcar que se entiende cuál, y nunca se aplican en grupo.

| Ajuste | Qué escribe | Qué se gana | Qué queda expuesto |
| --- | --- | --- | --- |
| Quitar la integridad de memoria | `Enabled` = 0 en `HypervisorEnforcedCodeIntegrity` | Cerca de un 5 % de media y hasta un 15 % en los mínimos | Un controlador vulnerable puede usarse para tomar el control del equipo. |
| Quitar el aislamiento por virtualización | `EnableVirtualizationBasedSecurity` = 0 | Hasta un 5 % según el equipo | Las credenciales y el núcleo pierden el aislamiento. |

Algunos antitrampas, como el de Valorant, pueden exigir estas protecciones.

### Reparar

Devuelve a Windows valores que cambian muchos packs: Control de cuentas, protecciones contra Spectre y Meltdown, temporizadores del arranque (`useplatformtick`, `useplatformclock`, `disabledynamictick`) y el modo eficiencia.

### Permisos y copia de seguridad

- La app se abre sin permisos de administrador. Al confirmar un ajuste, abre una copia de sí misma con el aviso de Windows. Esa copia solo acepta los códigos del catálogo de `src/turbo/catalog.rs`: ni rutas, ni valores, ni comandos.
- Los valores originales se guardan en `HKLM\SOFTWARE\AdolfCleanner\Turbo`, donde solo un administrador puede escribir. Así otro programa no puede colar un valor que después se restaure con permisos.
- Las opciones del arranque se quitan con `bcdedit /deletevalue {current}`. No se añade ninguna.
- Si un paso falla a la mitad, se deshace lo que ya se había escrito de ese ajuste.

## Ajustes propios

### Carril para el juego

Durante el Perfil FPS, las apps en segundo plano usan solo un cuarto de los núcleos y piden turno después en la gráfica. Son preferencias por proceso (`SetProcessDefaultCpuSets` y `D3DKMTSetProcessSchedulingPriorityClass`), no necesitan permisos y no tocan el juego. En procesadores híbridos se eligen primero los núcleos de bajo consumo.

Se probó en un i5-11400F con una GTX 1650 y un juego sintético con carga de fondo. Cada configuración se midió una vez durante 3 segundos, así que las cifras son orientativas.

| 12 hilos de fondo | FPS de media | 1 % más lento |
| --- | ---: | ---: |
| Sin carga de fondo | 273.8 | 251.1 |
| Windows sin perfil | 242.1 | 101.3 |
| Perfil de la versión 0.6.7 | 244.6 | 233.4 |
| Perfil con carril | 256.9 | 243.4 |

Con otra app usando la gráfica, bajar su prioridad subió la media de 44.0 a 47.2 FPS con carga ligera y de 20.2 a 21.4 con carga alta.

### Medidor

**Juegos → Medidor** cuenta los fotogramas que el juego presenta durante 30 segundos y muestra la media, el 1 % más lento y los tirones.

- **Qué frena el juego.** Mira a la vez lo ocupados que están la gráfica, el procesador y la memoria de vídeo, y si los FPS chocan con un tope. Con eso dice qué conviene bajar.
- **Qué cambió.** Cada medición guarda los ajustes que había: Perfil FPS, resolución, controlador, versión de Windows y ajustes activos. Al medir después de un cambio se ve la diferencia y la lista de lo que cambió.
- **Menos azar.** Repetir una medición sin cambiar nada hace la media más fiable. Una diferencia menor del 3 % se da por igual, porque entre dos partidas iguales los FPS ya varían eso.

Un tirón es un fotograma que dura al menos 10 ms y dos veces y media lo que los de alrededor. Se conservan las 8 últimas mediciones de cada juego. Durante un Perfil FPS mide toda la partida y añade el resultado al resumen, si la app ya tiene permisos de administrador.

Usa el seguimiento de eventos de Windows (ETW), con los mismos eventos que publica PresentMon. No abre el juego, no lee su memoria y no le inyecta nada. Windows exige permiso de administrador: la copia con permisos solo envía duraciones por un canal con nombre aleatorio y termina con la medición. Las cifras se quedan en `HKCU\Software\Pulso\MedidasV2`.

En una prueba con una ventana propia se presentaron 560 fotogramas y se contaron 559.

## Qué se descartó

| Truco habitual | Motivo |
| --- | --- |
| Apagar Defender o Windows Update | No hay una mejora de FPS medible y el equipo queda expuesto. |
| Quitar las protecciones contra Spectre | En procesadores recientes la diferencia es mínima. |
| Desactivar servicios en masa | Riesgo de romper Windows sin una ganancia demostrada. |
| «Limpiadores» del registro y de RAM | No suben los FPS. Vaciar la memoria puede provocar tirones. |
| Forzar temporizadores con `bcdedit` | Son opciones para depurar y no se encontraron mediciones que las respalden. |
| `NetworkThrottlingIndex`, `Win32PrioritySeparation` y similares | Se repiten en vídeos sin pruebas reproducibles. |
| Overclock de la gráfica | Puede causar cuelgues y necesita ajustar cada unidad. |
| Bajar la caché de sombreadores a 10 GB | El valor de fábrica es mayor: 16 GB. |
| Desactivar MPO (`OverlayTestMode`) | Era un arreglo para parpadeos con controladores antiguos. Puede quitar la presentación directa en ventana y añadir retraso. |
| Vaciar la tolerancia a errores (FTH) | Solo afecta a programas que ya se cerraron varias veces con errores. |
| Apagar la Optimización de distribución | Windows solo comparte actualizaciones en tu red de casa. No gasta FPS. |
| Forzar Resizable BAR en todos los juegos | Hay juegos que pierden rendimiento. NVIDIA lo activa en los que ganan. |
| Limitar los FPS de las ventanas de fondo | Puede afectar a las grabaciones de OBS. |
| Modo MSI de la gráfica | En un PC actual suele estar ya activo. Forzando el modo antiguo no se midió ninguna diferencia en Counter-Strike 2. |

## Fuentes

- Resolución: [Tom's Hardware, GTX 1650 GDDR6](https://www.tomshardware.com/reviews/evga-geforce-gtx-1650-gddr6/3).
- Fallo de Windows y controlador 581.94: [Tom's Hardware](https://www.tomshardware.com/pc-components/gpu-drivers/nvidia-releases-emergency-driver-update-for-windows-11-25h2-and-24h2-fixes-reduced-gaming-performance-driven-by-botched-windows-updates) e [igor'sLAB](https://www.igorslab.de/en/nvidia-saves-what-destroys-windows-hotfix-581-94-brings-back-up-to-50-more-fps/).
- Ajustes de NVIDIA: [NVAPI](https://github.com/NVIDIA/nvapi), [NVIDIA Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector) y [mediciones del modo de máximo rendimiento](https://tech-insider.org/nvidia-control-panel-settings-gaming-2026/).
- Reserva de procesador: [Microsoft, Multimedia Class Scheduler Service](https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service).
- Programación de GPU: [Tom's Hardware](https://www.tomshardware.com/news/gpu-hardware-scheduling-tested) y [Wccftech](https://wccftech.com/hardware-accelerated-gpu-scheduling-performance-with-turing).
- Prioridad con antitrampas: [Bitsum](https://bitsum.com/apps/process-lasso/docs/help/anti-cheat/).
- VBS e integridad de memoria: [Tom's Hardware](https://www.tomshardware.com/news/windows-vbs-harms-performance-rtx-4090), [Neowin](https://www.neowin.net/news/microsofts-vbshvci-still-hurts-windows-11-performance-even-on-latest-versions/) y [Microsoft](https://support.microsoft.com/article/a255f612-2949-4373-a566-ff6f3f474613).
- Spectre: [Phoronix, Rocket Lake](https://www.phoronix.com/review/spectre-rocket-lake).
- Caché de sombreadores: [NVAPI, valores del controlador](https://raw.githubusercontent.com/NVIDIA/nvapi/main/NvApiDriverSettings.h) y [el consejo de 10 GB en X](https://x.com/Kagendayo/status/2038565711984103479).
- Temporizador de Windows 11: [TimerResolution](https://github.com/valleyofdoom/TimerResolution) y [ToolsLib](https://blog.toolslib.net/2026/05/30/windows-11-may-be-silently-causing-micro-stutters-in-your-games/).
- Reserva de procesador: [el mínimo real es 10, según RadiantOpti en X](https://x.com/RadiantOpti/status/2054639465067602363).
- RAM en uno o dos canales: [TechSpot](https://www.techspot.com/article/3066-single-stick-vs-dual-channel-ram/) y [PC Gamer](https://www.pcgamer.com/hardware/memory/single-channel-dram-is-bad-news-for-pc-gaming-but-depending-on-what-cpu-you-have-its-not-actually-as-awful-as-you-might-think/).
- Resizable BAR: [Club386](https://www.club386.com/resizable-bar-on-or-off/). Líneas PCI Express: [Tom's Hardware](https://www.tomshardware.com/uk/news/rx-6500-xt-pcie-gen3-gen4-tested).
- MPO: [Winhance](https://github.com/memstechtips/Winhance/issues/494) y [TechPowerUp](https://www.techpowerup.com/forums/threads/disabling-mpo-multiplane-overlay-in-2025.331858/page-2). FTH: [Microsoft](https://learn.microsoft.com/en-us/windows/win32/win7appqual/fault-tolerant-heap). Optimización de distribución: [Microsoft](https://learn.microsoft.com/en-us/windows/deployment/do/waas-delivery-optimization-reference). Modo MSI: [MSI Mode Utility](https://github.com/vadyaravadim/msi-mode-utility).
- Medición de fotogramas: [PresentMon](https://github.com/GameTechDev/PresentMon).
- Listas de trucos sin efecto: [Tier1 Settings](https://tier1settings.com/windows-gaming-tweaks-that-actually-work/) y [Maxxtopia](https://maxxtopia.com/guides/do-windows-gaming-tweaks-boost-fps/).
