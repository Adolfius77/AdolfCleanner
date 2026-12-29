# Cómo probar los perfiles gráficos

En **Gráficos**, elige un perfil y pulsa **Revisar** junto al juego. Comprueba la tabla de valores, cierra los juegos y pulsa **Aplicar perfil**. La aplicación guarda el respaldo antes de sustituir la configuración. Estos cambios se mantienen al salir. Para cambiar de perfil, primero restaura el anterior.

**Optimizar los N juegos** aplica el perfil elegido a todos los que tengan margen. Cada uno guarda su propio respaldo.

| Juego | Qué se baja | Archivo |
| --- | --- | --- |
| Fortnite | Activa el modo Rendimiento y baja sombras, efectos, vegetación, iluminación, reflejos, distancia de visión, Nanite y desenfoque. **Más FPS** quita también la hierba y baja la resolución interna al 85 % | `GameUserSettings.ini` |
| GTA V, GTA V Enhanced y FiveM | Sombras, vegetación, posprocesado, reflejos, suavizado, oclusión, teselado, partículas, agua, sombreado, tráfico y desenfoque | `settings.xml` o `gta5_settings.xml` |
| Unreal Engine | Resolución interna (85 % o 70 %), sombras, posprocesado, efectos, vegetación, iluminación, reflejos y sombreado (nivel 1 o 0) | `GameUserSettings.ini` |
| League of Legends | Sombras, entorno, efectos, personajes, suavizado y sincronización vertical | `game.cfg` |
| Minecraft | Distancias de visión, simulación y criaturas, nubes, partículas, sombras, mezcla de biomas, lluvia, hojas, iluminación suave y transparencia | `options.txt` |
| Rocket League | Detalle del mundo, oclusión, profundidad de campo, desenfoque, rayos de luz, destellos, sombras y resplandor | `TASystemSettings.ini` |
| Roblox | Sube el límite de FPS (144 o 240) y baja la calidad gráfica si no está en automático | `GlobalBasicSettings_13.xml` |
| Apex Legends | Luz volumétrica, oclusión, cuerpos en el suelo, suavizado y sincronización vertical | `videoconfig.txt` |
| Counter-Strike 2 | Sombras, oclusión, partículas, sombreado, suavizado y sincronización vertical | `cs2_video.txt` |
| Deadlock y Dota 2 | Resolución interna y, en Deadlock, sombras, niebla, luces y otros efectos. Activa también los ajustes avanzados del juego: sin ellos, el juego [usa sus preajustes en grupo](https://arxiv.org/html/2507.06790v1) y no cada valor | `video.txt` |

Los dos perfiles solo cambian valores que ya existen y que piden más trabajo que el tope del perfil. **Equilibrado** conserva lo que más se nota y **Más FPS** baja todo. Se conservan la escala automática en cero y las claves ausentes. Los valores 85 y 70 son propuestas de AdolfCleanner. Epic documenta cómo varía el coste de [sombras, efectos y otros grupos gráficos](https://dev.epicgames.com/documentation/en-us/unreal-engine/scalability-reference-for-unreal-engine). Un juego puede modificar o ignorar los niveles del motor.

La [resolución interna](https://dev.epicgames.com/documentation/en-us/unreal-engine/screen-percentage-with-temporal-upscale-in-unreal-engine) afecta al renderizado de la escena. Si un juego escala ambos ejes desde el 100 %, pasar al 85 % reduce aproximadamente un 28 % los píxeles de la escena. Al 70 % la reducción es del 51 %. Puede perderse nitidez. La ganancia de FPS depende de la carga de la GPU, la CPU, la resolución dinámica y el límite de fotogramas.

## Cómo volver atrás

- Para un juego, ciérralo y elige **Gráficos → Restaurar** junto a su nombre. Comprueba los valores de la columna **Original**.
- Para varios juegos y los cambios de Windows, usa **Ajustes → Restaurar todo**. Si el juego modificó un valor después, se omite ese perfil completo. La restauración individual permite decidir si se debe recuperar el valor original. El resto de las opciones del juego se conserva.
- La app guarda un archivo `.adolf-backup` junto a la configuración de cada juego. Contiene solo las claves afectadas y los pares de valores original y aplicado, sin rutas ni comandos. Se retira al completar la restauración. Conserva ese archivo si necesitas volver atrás. Borrar la carpeta de configuración o reinstalar el juego puede eliminar el respaldo.
- Si otro proceso bloquea el archivo, cierra el juego y pulsa **Actualizar**. Si el archivo está protegido, se respeta la protección. Solo en Fortnite se desbloquea mientras se escribe y se vuelve a proteger. Si el respaldo está dañado o faltan claves para restaurar, la aplicación evita escribir y conserva el respaldo. Una configuración inaccesible puede no aparecer.
- La restauración cubre los ajustes aplicados por la app con respaldo disponible. Las desinstalaciones, el borrado permanente y los cambios manuales dentro del juego quedan fuera.

## Windows y Fortnite

**Perfil FPS → Juegos en ventana** utiliza el ajuste de Windows 11 para juegos DirectX 10 y 11 en ventana o sin bordes. Puede reducir la latencia de presentación. Si vas a probarlo, activa el perfil antes de abrir el juego y pulsa **Finalizar y restaurar** al terminar. Si ya elegiste un juego abierto, al cerrarlo termina la sesión. Consulta las [optimizaciones para juegos en ventana de Microsoft](https://support.microsoft.com/es-es/windows/hardware/display-graphics/optimizations-for-windowed-games-in-windows-11).

En Fortnite, los dos perfiles activan el modo **Rendimiento**, que es lo que más FPS da en equipos modestos. Muchos jugadores protegen el archivo de configuración contra escritura: la app lo desbloquea, cambia solo los valores que revisaste y lo vuelve a proteger. **Restaurar** recupera el modo anterior. También puedes cambiarlo a mano en **Ajustes → Vídeo → Pantalla → Modo de renderización**. Consulta la [guía oficial de Epic Games](https://www.epicgames.com/help/c-TechnicalSupport_Performance/a20197720?lang=es-ES).

## Cómo medir el resultado

**Juegos → Medidor** mide 30 segundos de juego y muestra la media, el 1 % más lento, los tirones y qué frena el juego. Si mides antes y después de un cambio, enseña la diferencia. Windows pide permiso de administrador para contar los fotogramas.

Usa la misma repetición o prueba integrada, deja terminar la carga de shaders y alterna tres pasadas sin perfil y tres con perfil. Mantén la resolución de salida y el límite de FPS. Compara la mediana de los FPS medios y, si el juego lo muestra, el 1 % bajo. Prueba la opción 1080p por separado para distinguir su efecto y evitar una reducción excesiva de nitidez.

## Compatibilidad

En los juegos de Unreal, la búsqueda se limita a `%LOCALAPPDATA%\<juego>\Saved\Config\` y las variantes `Windows`, `WindowsClient` y `WindowsNoEditor`. Los nombres pueden coincidir con el nombre interno del proyecto. Se detectan configuraciones, incluso si ya no está instalado el juego. Los demás juegos se buscan solo en la carpeta donde guardan su configuración, dentro de tu perfil, de Steam o de Riot Games. Deadlock y Dota 2 pueden tenerla en la carpeta del juego o en la de tu cuenta de Steam: cuenta el archivo más reciente.

El editor solo procesa archivos UTF-8 de hasta 256 KiB. En los de Unreal exige una sección inequívoca `[ScalabilityGroups]`. Se admiten `sg.ResolutionQuality`, `sg.ShadowQuality`, `sg.PostProcessQuality`, `sg.EffectsQuality`, `sg.FoliageQuality`, `sg.GlobalIlluminationQuality`, `sg.ReflectionQuality` y `sg.ShadingQuality`. El programa comprueba la identidad y los valores antes de escribir. Descarta enlaces, claves duplicadas y números fuera de rango.

Estos perfiles conservan texturas, controles, archivos ejecutables, antitrampas y protecciones de Windows.
