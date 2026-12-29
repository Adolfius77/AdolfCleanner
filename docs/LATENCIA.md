# Bajar la latencia de todo el PC

La latencia, o *input lag*, es lo que tarda en verse en la pantalla algo que haces con el mouse o el teclado. La página **Latencia** reúne lo que la aumenta en Windows, en la gráfica y en los juegos. V-Sync nunca se activa: solo se propone quitarla.

## Windows y gráfica

**Bajar la latencia** aplica de una vez los ajustes marcados. Antes se muestra la lista completa y lo que notarás a cambio. Cada ajuste guarda su valor anterior: **Deshacer todo** los recupera, y **Deshacer** en una fila recupera solo ese. **Ajustes → Restaurar todo** también los incluye.

| Ajuste | Qué escribe | Qué se nota |
| --- | --- | --- |
| Plan de energía | Alto rendimiento | El procesador no baja su velocidad entre fotogramas. Gasta más. |
| Modo de juego de Windows | `AutoGameModeEnabled` = 1 | Windows da preferencia al juego. |
| Juegos en ventana optimizados | `SwapEffectUpgradeEnable=1` | Menos retraso en juegos DirectX 10 y 11 en ventana o sin bordes. |
| Teclado y mouse para jugar | Sin aceleración del puntero ni atajos de Teclas especiales | El puntero se mueve siempre igual. |
| Repetición del teclado | `KeyboardDelay` = 0 y `KeyboardSpeed` = 31 | Al mantener una tecla, se repite antes. |
| Retraso de submenús | `MenuShowDelay` = 0 | Los submenús se abren al instante. |
| Animaciones de menús, fundidos y listas | Preferencias de `SystemParametersInfo` | Aparecen sin transición. |
| Animaciones de ventanas | `MinAnimate` = 0 | Minimizar y restaurar es inmediato. |
| Animaciones de la barra de tareas | `TaskbarAnimations` = 0 | Se nota al volver a iniciar sesión. |
| Latencia mínima de NVIDIA | NVIDIA `0x007BA09E` = 1, `0x0005F543` = 2 y `0x10835000` = 1 | Es la opción **Ultra** de la app de NVIDIA. Cada fotograma se prepara justo a tiempo. |
| Sin sincronización vertical | NVIDIA `0x00A879CF` = `0x08416747` | La imagen puede verse cortada al girar la cámara. |
| Gráfica a máximo rendimiento | NVIDIA `0x1057EB71` = 1 | La gráfica no baja su velocidad entre fotogramas. |

Los de Windows son preferencias de tu cuenta y no piden permisos. Los de NVIDIA necesitan administrador y se hacen con el mismo mecanismo que [Turbo](TURBO.md). Las animaciones no cambian los FPS: hacen que el escritorio responda antes.

En DirectX 12 y Vulkan el controlador no decide la cola de fotogramas, sino el juego. Ahí cuenta más activar Reflex dentro del juego.

Sin una gráfica NVIDIA solo aparecen los ajustes de Windows. Con AMD o Intel se indica dónde está la opción parecida de su programa, porque otra app no puede cambiarla.

## Mouse y pantalla

La prueba cuenta cuántas veces por segundo avisa el mouse de que se movió. A 125 Hz un movimiento puede tardar hasta 8 ms en llegar y a 1000 Hz, 1 ms como máximo.

- Mueve el mouse en círculos rápidos hasta que se llene la barra. Un movimiento lento da una cifra menor.
- La ventana tiene que estar delante. Windows 11 reduce los avisos a las apps de fondo y la medida saldría baja, así que la prueba se detiene al cambiar de ventana.
- La app solo mira de qué mouse viene cada aviso. No lee posiciones, botones ni teclas, y no guarda el resultado.
- Los hercios del mouse se cambian en el programa de su fabricante. AdolfCleanner no los toca.

## Juegos

Se revisan dos valores en el archivo de configuración de cada juego.

| Juego | NVIDIA Reflex | V-Sync |
| --- | --- | --- |
| Fortnite | `LatencyTweak2` | `bUseVSync` |
| Counter-Strike 2 y Deadlock | `setting.r_low_latency` | `setting.mat_vsync` |
| Rainbow Six Siege | `NVReflex` | `VSync` |
| League of Legends | — | `WaitForVerticalSync` |
| Minecraft | — | `enableVsync` |
| Rocket League | — | `UseVsync` |
| Apex Legends | — | `setting.mat_vsync_mode` |

Solo se cambian valores que ya existen y con el juego cerrado. Si un juego ya usa Reflex con Boost, se conserva. Sin una gráfica NVIDIA no se mira Reflex.

Un archivo protegido contra escritura se desbloquea un momento, se cambian esos valores y se vuelve a proteger. Se avisa antes de confirmar. Fortnite, por ejemplo, vuelve a su archivo protegido en cada inicio: si dentro pone Reflex apagado, activarlo en el juego no dura.

En Fortnite, el registro del juego confirma que `LatencyTweak2` es el modo de Reflex y que 0 es apagado. Que 1 sea activado y 2 activado con Boost sale de una guía publicada.

## Conexión

El lag en línea es otra cosa, pero se nota igual: disparas y el servidor se entera tarde. La prueba dice en qué tramo nace. Pregunta 100 veces, durante unos 12 segundos, a tu router y a un servidor público de Cloudflare (`1.1.1.1`), y compara los dos.

| Resultado | Cuándo aparece | Qué hacer |
| --- | --- | --- |
| Tu conexión responde bien | Internet contesta a tiempo y con regularidad | Si aún notas lag, elegir en el juego un servidor más cercano. |
| El lag nace en tu Wi-Fi o en tu casa | Internet falla y el router también: tarda más de 10 ms, varía más de 4 ms o el 3 % de sus respuestas se pierde o llega tarde | Usar cable, acercarse al router o cambiar el cable. |
| Otra app usa tu conexión | Internet falla mientras otras apps bajan más de 1 MB/s o suben más de 256 KB/s | Pausar descargas, copias en la nube y vídeos. |
| El lag nace en tu proveedor | Tu casa va bien, pero Internet tarda más de 80 ms, varía más de 10 ms o el 3 % de sus respuestas se pierde o llega tarde | Repetir la prueba a otra hora y enseñar los datos al operador. |

- La **variación** es cuánto cambia el tiempo entre una respuesta y la siguiente. Si es alta, los rivales dan saltos.
- **Perdidos** son las preguntas sin respuesta en 0.8 segundos.
- Al router se le pregunta como hace la orden `ping`. En Internet se abre una conexión y se cierra, porque muchos proveedores descartan parte de los `ping` sin perder nada más.
- No envía datos tuyos, no cambia nada y solo se hace cuando la pides. Que un servidor de Cloudflare conteste rápido no garantiza que el de tu juego también lo haga.

## Qué se descartó

| Truco habitual | Motivo |
| --- | --- |
| Activar V-Sync en cualquier modo | Hace esperar a cada imagen. Es lo contrario de lo que se busca. |
| Quitar la suspensión selectiva de USB | En los mouse y teclados USB está desactivada de fábrica. |
| Reflex en Apex Legends | Se controla con una opción de inicio, no con el archivo del juego. |
| `NetworkThrottlingIndex` y quitar el algoritmo de Nagle | No se encontraron pruebas de que bajen el lag. Nagle solo actúa en TCP y casi todos los juegos de acción usan UDP. |
| Subir los hercios del mouse por software | Depende del fabricante. Forzarlo puede dar tirones. |

## Fuentes

- Valores de baja latencia de NVIDIA: [NVIDIA Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector) y [límites en DirectX 12 y Vulkan](https://forums.guru3d.com/goto/post?id=5828714).
- Reflex: [NVIDIA, Counter-Strike 2](https://www.nvidia.com/en-us/geforce/news/counter-strike-2-released-featuring-nvidia-reflex), [guía de Fortnite](https://games.gg/fortnite/guides/fortnite-gameusersettings-ini-hidden-config-settings/) y [foro de EA para Apex Legends](https://forums.ea.com/discussions/apex-legends-feedback-en/re-how-do-we-disable-nvidia-reflex-on-steam-for-apex-legends/8593123).
- Otras gráficas: [AMD Radeon Anti-Lag](https://www.amd.com/en/resources/support-articles/faqs/DH3-033.html) e [Intel Graphics Software](https://intel.com/content/www/us/en/products/docs/arc-discrete-graphics/software/arc-control.html).
- Juegos en ventana: [Microsoft](https://support.microsoft.com/es-es/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11).
- Suspensión de USB: [Microsoft, dispositivos HID](https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/selective-suspend-for-hid-over-usb-devices).
