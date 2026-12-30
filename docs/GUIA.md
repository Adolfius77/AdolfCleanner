# Guía de AdolfCleanner

Cómo usar cada parte de la app, qué cambia en tu equipo y cómo volver atrás. Para descargarla, ve a la [página principal](../README.md).

- [Primeros pasos](#primeros-pasos)
- [Resumen](#resumen)
- [Subir FPS](#subir-fps)
- [Bajar la latencia](#bajar-la-latencia)
- [Gráficos por juego](#gráficos-por-juego)
- [Biblioteca](#biblioteca)
- [Perfil FPS](#perfil-fps)
- [Acceso directo al perfil de juego](#acceso-directo-al-perfil-de-juego)
- [Optimizar PC](#optimizar-pc)
- [Windows ligero](#windows-ligero)
- [Tu equipo](#tu-equipo)
- [Procesos y limpieza](#procesos-y-limpieza)
- [Desinstalar](#desinstalar)
- [Ajustes](#ajustes)
- [Colores de la interfaz](#colores-de-la-interfaz)
- [Idioma](#idioma)
- [Mascota](#mascota)
- [Actualizar](#actualizar)
- [Quitar AdolfCleanner](#quitar-adolfcleanner)

## Primeros pasos

- **Resumen** abre tu plan con **Subir FPS** y revisa los ajustes recomendados con **Optimizar todo**. El botón **Este equipo** abre el diagnóstico.
- Haz clic en **Procesador**, **Memoria RAM** o **Gráfica** para ampliar el gráfico. Los botones **15**, **30** y **60** cambian el máximo de lecturas recientes. El promedio y el pico se calculan con las mediciones disponibles. Pasa el ratón por el gráfico para ver una lectura. El contador inferior muestra cuántas hay. Los valores indican uso de recursos. Para los fotogramas por segundo, usa **Juegos → Medidor**.
- En **Aplicaciones** del resumen, pulsa el título **CPU** o **RAM** para ver primero las aplicaciones con mayor consumo. Abre la tarjeta del disco para ver las unidades disponibles.
- **Juegos** reúne en pestañas **Biblioteca**, **Perfil FPS**, **Gráficos**, **Medidor** y **Aplicaciones**. Con un Perfil FPS en marcha, el menú lleva directamente a su sesión. **Ctrl + Tab** y **Ctrl + Mayús + Tab** recorren las pestañas de Juegos, de Turbo, de Latencia y de Optimizar PC.
- La ventana se abre con el tamaño y la posición que tenía al cerrarla (también maximizada). Si aquel monitor ya no está conectado, se centra en la pantalla principal.
- **Actividad → Copiar diagnóstico** copia al portapapeles un informe para pedir ayuda: versión, compilación de Windows, gráfica, controlador, RAM, pantalla, opciones de la app y las últimas 25 acciones. No incluye tu nombre de usuario y cualquier ruta se sustituye por «(ruta omitida)». No se envía a ningún sitio: tú decides dónde pegarlo.
- **Actividad** guarda las últimas 200 acciones, también las de otros días, en `%LOCALAPPDATA%\Pulso\Actividad.txt`. Las rutas se quitan antes de guardarlas y el botón de la papelera vacía la lista.
- **Ctrl + K** abre el buscador local. Escribe «GPU», «inicio», «energía» o «FPS». Usa las flechas y **Enter** para abrir un resultado. **Esc** cierra la ventana. El buscador se limita a los destinos de la app y descarta la consulta al cerrarse. Optimizar y restaurar siguen requiriendo revisión y confirmación.

## Resumen

- **Optimizar todo** reúne en una sola revisión los cambios recomendados de toda la app, en cinco bloques con su interruptor: **Windows para jugar**, **Gráfica y procesador**, **Menos latencia**, **Perfil FPS automático** y **Gráficos de tus juegos**. El último empieza apagado porque cambia la imagen de los juegos. Todo se puede deshacer y no se quita ninguna protección. La gráfica pide permiso de administrador una vez; si lo cancelas, el resto se aplica igual. Al terminar se ve cómo fue cada bloque y puedes medir un juego para comprobar la ganancia.
- **Gráfica** muestra el uso de la GPU, su memoria de vídeo y su temperatura con los mismos datos que el Administrador de tareas, sin permisos de administrador. La temperatura aparece si el controlador la ofrece (WDDM 2.4 o posterior). Windows no da la del procesador sin un controlador especial, así que no se muestra.
- **Salud del PC**, junto a los botones, resume en una nota de 0 a 100 el espacio libre del disco del sistema (35 puntos), los ajustes de **Optimizar todo** sin aplicar (30), las apps que se abren al iniciar sesión (20) y los consejos de **Tu equipo** (15). Al pulsarla se ve cuánto aporta cada apartado y **Revisar** lleva a donde se arregla. Se recalcula al abrir el Resumen tras un cambio o cada dos minutos, y solo lee: no cambia nada.
- Los avisos aparecen unos segundos en una tarjeta flotante en la cabecera: en azul si todo salió bien y en ámbar si algo quedó pendiente. Siguen guardándose en **Actividad**.

## Subir FPS

- **Turbo → Tu plan** ordena de más a menos ganancia lo que falta por hacer en tu equipo, con un botón para cada paso.
- **Turbo** reúne 15 ajustes en cuatro pestañas: **Seguros**, **Avanzados**, **Inseguros** y **Reparar**. Antes de aplicar cada uno se explica qué hace, qué ganas y qué pierdes. Todos guardan el valor anterior.
- **Juegos → Medidor** cuenta los FPS reales de un juego durante 30 segundos, dice qué lo frena y compara el resultado con el que tenías antes de cambiar algo.
- **Jugar a 1080p** baja la pantalla al pulsar **Jugar** y la devuelve al cerrar el juego.

[TURBO.md](TURBO.md) detalla los valores que se escriben, las mediciones, las fuentes y los trucos descartados.

## Bajar la latencia

**Latencia** (en inglés, *input lag*) hace que todo el PC responda antes, no solo los juegos. V-Sync nunca se activa.

- **Windows y gráfica** reúne hasta 13 ajustes con un solo botón. Puedes dejar fuera los que no quieras y deshacerlos juntos o de uno en uno.
- **Mouse y pantalla** mide cuántas veces por segundo avisa tu mouse y dice si merece la pena cambiarlo.
- **Juegos** avisa si un juego tiene NVIDIA Reflex apagado o V-Sync activada, y lo corrige con una copia para volver atrás.
- **Conexión** pregunta 100 veces a tu router y a Internet y dice dónde nace el lag en línea.

[LATENCIA.md](LATENCIA.md) explica qué se escribe, qué se nota, las fuentes y lo que se descartó.

## Gráficos por juego

**Gráficos** detecta en segundo plano la configuración de Fortnite y otros juegos de Unreal Engine, GTA V, FiveM, League of Legends, Minecraft, Rocket League, Roblox, Apex Legends, Counter-Strike 2, Deadlock y Dota 2. Con varios juegos por mejorar, **Optimizar los N juegos** los prepara en un paso. Elige **Equilibrado** o **Más FPS** para reducir la carga gráfica de un juego. **Revisar** muestra los valores actuales y propuestos. **Restaurar** recupera los valores originales aunque hayas cerrado y vuelto a abrir la app. En Fortnite, los dos perfiles activan el modo Rendimiento. Si su archivo está protegido contra escritura, se desbloquea un momento, se cambian los valores revisados y se vuelve a proteger.

Consulta [cómo elegir, medir y restaurar los ajustes](GRAFICOS.md) para conocer las limitaciones, la ubicación del respaldo y la documentación oficial.

## Biblioteca

**Juegos → Biblioteca** lista los juegos instalados con Steam, Epic Games y Riot Games (League of Legends y VALORANT). Los datos salen de cada lanzador: `libraryfolders.vdf` y `appmanifest_*.acf` de Steam, los juegos que Epic registra como programas de Windows (`EpicGames-…`) o los manifiestos `.item` de su lanzador anterior, y `RiotClientInstalls.json` de Riot. Se leen como datos, con un límite de 1 MB por archivo, y se descartan identificadores con caracteres inesperados, rutas de red y herramientas de Steam como los redistribuibles o Wallpaper Engine.

Los juegos jugados más recientemente aparecen primero, con «Jugado hace…» bajo el nombre. La fecha sale de Steam (`LastPlayed`), de Epic (`last-played.json`) o de la última vez que pulsaste **Jugar**, que se guarda en `HKCU\Software\Pulso\Jugados`; el resto sigue por orden alfabético.

**Jugar** pide al lanzador oficial que abra el juego (`steam://rungameid/…`, el enlace de Epic Games o el cliente de Riot con `--launch-product`). AdolfCleanner nunca ejecuta el juego directamente. Mientras espera, comprueba cada 3 segundos si aparece un proceso dentro de la carpeta del juego que no sea un lanzador, antitrampas o informe de errores, que use al menos 100 MB y que siga ahí en la comprobación siguiente (así no se confunde con un arranque breve como `VALORANT.exe`); en cuanto empieza la partida aplica el Perfil FPS con las apps de la última vez y, al cerrarla, muestra el resumen. La espera se cancela con **Dejar de esperar** o sola a las 2 horas. No se puede abrir otro juego mientras hay un perfil en marcha.

## Perfil FPS

Ajustes temporales para una partida. Nada cambia hasta pulsar **Aplicar perfil**, y todo se restaura al cerrar el juego, al pulsar **Finalizar y restaurar** o al cerrar AdolfCleanner.

**Perfiles por juego**: al aplicar un perfil con un juego, AdolfCleanner recuerda qué apps pusiste en segundo plano. La próxima vez, **Automático** y el perfil automático proponen esas mismas apps si están abiertas. Solo se guardan nombres de ejecutables en `HKCU\Software\Pulso\PerfilesJuego`; nada sale del equipo.

**Resumen de la partida**: al terminar un perfil que duró al menos un minuto, se muestra la media y el máximo de CPU, RAM, GPU y temperatura de la gráfica durante la partida, la RAM liberada al empezar y qué limitó el rendimiento (gráfica, procesador, memoria o temperatura) con una recomendación. Para el informe se toma una lectura cada 2 segundos mientras dura el perfil, aunque la ventana esté minimizada o en la bandeja. Las cifras solo se guardan en memoria. Si la app tiene permisos de administrador, el resumen incluye los FPS de la partida.

**Automático** elige el juego abierto que más memoria usa. Los clientes y servicios que viven en la carpeta del juego (por ejemplo LeagueClientUx o el antitrampas) no cuentan como juego, y si el juego ya tiene una prioridad propia en Windows, se respeta en lugar de elegir otro proceso.

1. Abre el juego y entra en **Perfil FPS**. AdolfCleanner propone una selección automáticamente. Puedes repetirla con **Automático** o cambiarla con **Elegir apps**.
2. Pulsa **Revisar perfil**, comprueba el resumen y pulsa **Aplicar perfil**.

| Ajuste | Qué hace |
| --- | --- |
| Juego detectado | Reconoce juegos instalados en bibliotecas conocidas (Steam, Epic, Riot, Xbox, GOG, EA, Ubisoft, Rockstar, Roblox, Minecraft) o abiertos a pantalla completa sin barra de título. Si hay varios, elige el que más memoria usa. Recibe prioridad preferente y queda fuera del ahorro de energía por proceso. |
| Apps en segundo plano | Se sugieren hasta 10 apps abiertas que usen al menos 150 MB o un 1 % de CPU. Las apps de voz, transmisión y los lanzadores de juegos (Discord, OBS, Steam…) quedan fuera. Reciben prioridad reducida, ahorro de energía y prioridad de memoria baja. Con cuatro núcleos o más, trabajan solo en un cuarto de ellos y piden turno después en la gráfica, para dejar un carril libre al juego. |
| Liberar RAM | Al empezar, Windows retira de la RAM las páginas que esas apps no usan. La pantalla muestra la memoria recuperada. Las apps no se cierran: pueden tardar un instante en responder cuando vuelvas a ellas. |
| Modo de juego, alto rendimiento, grabación y Game Bar | Los mismos ajustes de **Optimizar PC**, aplicados solo durante la sesión. |
| Juegos en ventana | En Windows 11 compatible, activa el perfil antes de iniciar un juego DirectX 10 u 11 en ventana o sin bordes para probar la presentación de menor latencia. |
| Mouse preciso y sin avisos | Durante la partida, el mouse se mueve sin aceleración y pulsar Shift varias veces ya no abre la ventana de Teclas especiales, que saca al escritorio. |
| Resolución 1080p | Opcional. Tienes 15 segundos para confirmarla o se recupera la original. Con **Jugar a 1080p** activado en el plan, la pantalla baja antes de abrir el juego. |

La prioridad de memoria y la de CPU se restauran solo si ninguna otra app las cambió durante la sesión. Lo mismo vale para los ajustes de Windows. Si AdolfCleanner se cierra de forma inesperada durante una partida, restaura lo que quede en **Optimizar PC**: cada tarjeta marcada como «Aplicado» tiene **Restaurar**.

Los paquetes de optimización que circulan por internet suelen desactivar Windows Defender, las actualizaciones, el Control de cuentas o las protecciones del procesador. El Perfil FPS no hace nada de eso: solo cambia preferencias de tu usuario, con respaldo y restauración. Si uno de esos paquetes cambió algo en tu equipo, **Turbo → Reparar** lo detecta y lo devuelve a su valor original.

## Acceso directo al perfil de juego

En PowerShell, desde la carpeta donde está la app, abre la revisión del perfil con este comando.

```powershell
.\AdolfCleanner.exe --fps
```

Si esta versión ya está abierta, el comando recupera su ventana. Respeta cualquier diálogo pendiente. Si ya hay una sesión activa, se muestra su estado.

## Optimizar PC

1. Abre **Optimizar PC → Rendimiento**. AdolfCleanner lee la configuración del usuario actual. Las casillas aparecen desmarcadas.
2. Elige los cambios, pulsa **Revisar cambios** y comprueba los valores anteriores y propuestos. Puedes cancelar sin aplicar nada.
3. Pulsa **Aplicar cambios**. Revisa el resultado y consulta **Actividad** para ver el resultado de cada ajuste. Si cambiaste el modo de juego, vuelve a abrir el juego.
4. Para volver atrás, usa **Restaurar** en la tarjeta correspondiente o **Restaurar sección** dentro de la pestaña actual. Las opciones que ya estaban configuradas antes de usar AdolfCleanner quedan fuera de la restauración.

En **Inicio automático**, pulsa **Desactivar** junto a una app y confirma. Puedes seguir usándola normalmente. El cambio se aplica al volver a iniciar sesión. Pulsa **Restaurar** junto a la app si quieres que vuelva a abrirse al entrar a Windows. La lista está limitada a aplicaciones compatibles de tu cuenta. **Ver todas en Windows** abre la lista del sistema.

| Opción | Qué cambia | Qué conviene tener en cuenta |
| --- | --- | --- |
| Reapertura automática | Desactiva la reapertura de aplicaciones compatibles de la sesión anterior | Si aparece «Según Windows», el sistema no indica una preferencia explícita. El ahorro depende de qué aplicaciones suelas dejar abiertas. |
| Grabación de juegos | Desactiva el historial de capturas, las capturas de Xbox Game Bar y la grabación de juegos de Windows (`HistoricalCaptureEnabled`, `AppCaptureEnabled` y `GameDVR_Enabled`) | Dejarás de poder guardar clips y capturas con Game Bar. No controla grabadores de otras marcas. |
| Modo de juego de Windows | Activa la preferencia de juego del usuario | El efecto depende del título, el hardware y la versión de Windows. Puedes verificarlo en Configuración → Juegos → Modo de juego. |
| Plan de energía | Elige el plan Alto rendimiento si Windows ya lo ofrece | Puede aumentar la temperatura y el consumo de energía. En una portátil, considera la autonomía. |
| Animaciones de ventanas | Desactiva la transición al minimizar y restaurar | Cambia la respuesta visual del escritorio. |
| Animaciones de menús | Desactiva la transición en menús clásicos | Las aplicaciones con menús propios pueden conservar sus efectos. |
| Retraso de submenús | Abre los submenús al instante (Windows espera 400 ms) | Se restaura el valor exacto que tenías. |
| Teclado y mouse para jugar | Desactiva «Mejorar precisión del puntero» y los atajos de Teclas especiales, Teclas filtro y Teclas de alternancia | Solo se quitan los atajos (pulsar Shift cinco veces, mantener Shift derecho o Bloq Num). Si usas esas funciones de accesibilidad, siguen como estaban. |

Las opciones persisten después de salir. Las animaciones, el retraso de submenús y el teclado y mouse están en **Apariencia**. Para comprobar si hay una mejora en juegos, compara varias veces la misma escena con los mismos ajustes gráficos y cambia una sola opción a la vez. Eliminar animaciones del escritorio no garantiza más FPS.

Los accesos de **Abrir en Windows** permiten revisar las preferencias de gráficos por aplicación, capturas en segundo plano y modo de juego. Al volver, pulsa **Actualizar** para volver a leer los valores. Actualizar o cambiar de pestaña limpia la selección pendiente.

## Windows ligero

Esta pestaña de **Optimizar PC** reúne lo que más se repite en los repositorios y guías populares (WinUtil de Chris Titus Tech, Win11Debloat, guías y vídeos de optimización para jugar), pero solo lo que cumple tres reglas: es un ajuste de tu propia cuenta, no necesita permisos de administrador y se puede deshacer con **Restaurar**. Funciona igual que las demás pestañas: marcas, revisas, aplicas, y el valor original se guarda antes de escribir.

| Opción | Qué cambia | Qué conviene tener en cuenta |
| --- | --- | --- |
| Juegos en ventana optimizados | Activa «Optimizaciones para juegos en ventana» (`SwapEffectUpgradeEnable=1` dentro de `DirectXUserGlobalSettings`), sin tocar las demás preferencias de DirectX | Windows 11 22H2 o posterior. Afecta a juegos DirectX 10 y 11 en ventana o sin bordes. En algún juego puede aparecer tearing; si pasa, usa Restaurar. |
| Apps en segundo plano | Impide que las apps de la Tienda sigan ejecutándose cerradas (`GlobalUserDisabled`) | Esas apps dejan de avisar mientras están cerradas. Los programas clásicos no cambian. |
| Efectos de transparencia | Barra de tareas, menús e Inicio opacos (`EnableTransparency=0`) | Se aplica al momento. Solo es un cambio visual con algo menos de trabajo para la GPU. |
| Sugerencias y anuncios de Windows | Desactiva consejos, apps sugeridas en Inicio y Configuración, y la instalación silenciosa de apps promocionadas (`ContentDeliveryManager`) | No desinstala nada que ya tengas. |
| Búsqueda web en Inicio | Desactiva los resultados de Bing y los destacados de búsqueda (`BingSearchEnabled`, `IsDynamicSearchBoxEnabled`) | Algunas versiones de Windows 11 solo respetan la directiva de empresa, que necesita administrador. Los destacados sí se quitan siempre. |
| Finalizar tarea en la barra | Añade «Finalizar tarea» al clic derecho de la barra de tareas (`TaskbarEndTask`) | Windows 11 23H2 o posterior. Sirve para cerrar un juego que dejó de responder. |
| Privacidad de Windows | Quita el identificador de publicidad, las ofertas según tu uso y las encuestas (`AdvertisingInfo\Enabled`, `TailoredExperiencesWithDiagnosticDataEnabled` y `NumberOfSIUFInPeriod`) | Verás los mismos anuncios, pero no elegidos por lo que haces. No sube los FPS. |
| Sensor de almacenamiento | Lo activa solo para borrar archivos temporales de las apps cuando falta espacio | La papelera y Descargas quedan fuera. Complementa la Limpieza manual de AdolfCleanner. |

Los ajustes que necesitan administrador están en **Turbo**. Entre ellos, los dos que quitan una protección con una ganancia medida (integridad de memoria y VBS) tienen su propia pestaña, **Inseguros**. Quedan fuera de la app: desactivar Defender, UAC, las actualizaciones o servicios del sistema, quitar las protecciones contra Spectre y los «limpiadores» del registro y de RAM.

## Tu equipo

La última pestaña de **Optimizar PC** lee tu hardware y te dice qué conviene cambiar, con un botón para cada recomendación. Solo lee datos; no cambia nada por su cuenta.

| Tema | Qué revisa | Qué propone |
| --- | --- | --- |
| Resolución y GPU | Resolución de la pantalla principal y memoria de vídeo de la GPU | Si la GPU tiene menos de 6 GB y la pantalla supera 1080p, jugar a 1080p o usar FSR/NIS. Lleva a **Perfil FPS**. |
| Controlador de gráficos | Fecha del controlador instalado | Si tiene más de 6 meses, o si no incluye la corrección de NVIDIA para el fallo de rendimiento de Windows 11 de octubre de 2025, abre la página oficial de NVIDIA, AMD o Intel. |
| Programación de GPU acelerada | Si HAGS está activa | Abre la página de Gráficos de Windows. También está en **Turbo → Avanzados**. Pide reiniciar; según el juego puede ayudar o causar tirones. |
| Windows sin actualizar | La fecha de la última actualización instalada | Si pasaron tres meses, abre Windows Update. |
| No molestar al jugar | — | Abre Notificaciones para activar No molestar automático mientras juegas. |
| Aceleración de Discord | El archivo de ajustes de Discord (solo lectura) | Con una GPU de gama de entrada, recomienda desactivarla en Discord. |
| Cable de la pantalla | Si la pantalla está conectada a la gráfica integrada y hay otra mejor | Cambiar el cable al conector de la gráfica. |
| Conexión de la gráfica | Cuántas líneas PCI Express usa y cuántas admite | Con 4 o menos de sus 8 o 16, ponerla en la ranura más cercana al procesador. |
| Velocidad de la RAM | La que declara la BIOS y la que admite el módulo por su nombre | Si va más de un 10 % por debajo, activar XMP o EXPO en la BIOS. |
| Canales de la RAM | En qué ranuras están los módulos | Moverlos si comparten canal. Con un solo módulo, avisa de que dos iguales rinden más. |
| Memoria virtual | Si Windows tiene archivo de paginación | Dejar que Windows la administre: sin ella, un juego que llena la RAM se cierra sin avisar. |
| Resizable BAR | Cuánta memoria de vídeo ve el procesador, solo en las gráficas que lo admiten | Activarlo en la BIOS. En Intel Arc es necesario; en las demás depende del juego. |
| Portátil con batería | Si el equipo tiene batería y si está enchufado | Con batería, avisa de que Windows limita la CPU y la GPU y recomienda conectar el cargador. En sobremesa no aparece. |
| Frecuencia de pantalla | La frecuencia actual y la máxima que admite la pantalla con su resolución | Si está por debajo (por ejemplo 60 Hz en una pantalla de 144 Hz), abre la configuración de pantalla avanzada. |
| Gráfica integrada | Si la GPU principal casi no tiene memoria de vídeo propia | Calidad baja y FSR/XeSS en el juego. Sustituye a «Resolución y GPU». |
| Memoria RAM | La RAM instalada | Con 8 GB o menos, cerrar el navegador antes de jugar o usar el Perfil FPS. |
| Windows 10 | El número de compilación | Abre el Asistente de concentración en lugar de No molestar, oculta la programación de GPU antes de la versión 2004 y recuerda que Windows 10 ya no recibe actualizaciones de seguridad. |
| GPU para tus juegos | Cuántas GPU físicas hay y los juegos abiertos | Con dos GPU (portátiles), **Usar GPU dedicada** guarda la preferencia de alto rendimiento del juego en Windows (`GpuPreference=2`). El valor anterior queda en `HKCU\Software\Pulso\GpuV1` y **Restaurar** lo devuelve. Si después cambias la GPU en Windows, se respeta tu elección. |

Lo que ya está bien se agrupa en una fila final «Todo correcto». Si hay más avisos de los que caben, la lista se divide en páginas.

**Funciona en cualquier PC:** el ejecutable solo usa bibliotecas que vienen con Windows 10 y 11 (64 bits), no necesita instalar nada, y las opciones que dependen de la versión de Windows solo aparecen donde existen.

**Modo de energía:** en equipos sin el plan Alto rendimiento (muchos portátiles con Windows 11), la tarjeta **Plan de energía** pasa a ser **Modo de energía** y propone «Máximo rendimiento» con el equipo enchufado, igual que el control deslizante de Configuración. Se guarda el modo anterior y se puede restaurar.

## Procesos y limpieza

**Aplicaciones** permite priorizar un juego abierto (**Priorizar**) o reducir la prioridad de otras aplicaciones (**Segundo plano**). El antiguo apartado Modo juego se integró aquí y en Perfil FPS, que hacen lo mismo. AdolfCleanner no se lista a sí mismo. AdolfCleanner intenta devolver las prioridades originales al cerrarse normalmente. Si se fuerza su cierre, es posible que el ajuste permanezca hasta que termine el proceso afectado.

**Limpieza** abre en la pestaña **Discos**. Elige una unidad (C:, D: u otra fija) y pulsa **Analizar C:** (o la letra elegida), o **Todos los discos**. AdolfCleanner recorre todas las carpetas y muestra cuánto ocupan juegos, videos, imágenes, música, documentos, comprimidos, programas, datos de apps y Windows. El espacio que Windows no deja leer sin permisos de administrador aparece como *Protegido por Windows*.

| Vista | Qué hace |
| --- | --- |
| Recomendaciones | La Papelera lleva el aviso **Permanente**. **Seguro** incluye temporales de más de un día, caché de navegadores, caché de gráficos (NVIDIA, AMD, Intel, DirectX), informes de errores y caché de Discord, Steam y Spotify. **Revisa**: descargas sin cambios hace más de un mes, archivos de 100 MB o más sin modificar en seis meses y restos de actualizaciones de Windows. **No borrar**: Windows, programas, juegos instalados y memoria virtual. |
| Carpetas | Navega por el disco de mayor a menor tamaño y abre cualquier carpeta en el Explorador. |
| Archivos grandes | Los 400 archivos personales más grandes. Los marcados van a la **Papelera**, así que se pueden recuperar. |

**Revisar limpieza** abre una vista previa de los grupos *Seguro* y la Papelera del disco elegido. Si se incluye la Papelera, se advierte del vaciado permanente antes de confirmar. También puedes elegir un grupo por separado. Las carpetas de caché salen de una lista fija dentro de tu perfil; nunca de una ruta escrita a mano. Cada archivo se vuelve a comprobar antes de borrarlo y se omiten los que están en uso, los de solo lectura y los accesos directos a otras carpetas. Los archivos que se envían a la Papelera deben seguir teniendo el mismo tamaño y fecha que en el análisis y no pueden estar dentro de Windows. Los juegos y programas no se borran desde AdolfCleanner: desinstálalos desde su tienda o desde Configuración.

**Revisar archivos** (antes «Para revisar») muestra uno a uno los temporales, informes y descargas; también se llega desde el icono de documento de las recomendaciones *Archivos temporales* e *Informes de errores*. Revisa temporales e informes de error con al menos siete días desde su última modificación y descargas de instaladores o imágenes ISO de al menos 100 MB y treinta días. **Seleccionar todo** o **Ctrl+A** incluye todas las páginas del análisis actual, incluidas las descargas personales que aparezcan. Para excluir descargas e informes, usa **Seleccionar solo temporales**. Puedes desmarcar archivos individuales.

**Eliminar todo** requiere una confirmación con el número de archivos y su tamaño. Es definitivo y omite la Papelera. **Resguardar** mueve los elementos a `%LOCALAPPDATA%\Pulso\Resguardo` y permite recuperarlos sin sobrescribir otros archivos. El resguardo no libera espacio. Los archivos que cambien después del análisis o estén ocupados se omiten.

## Desinstalar

En la barra lateral, entra en **Desinstalar**. También puedes pulsar **Ctrl + K** y buscar «desinstalar». **Aplicaciones** sigue mostrando los procesos en ejecución.

### Elegir el disco

Pulsa **Disco C:**, **Disco D:** o la letra de otra unidad para filtrar la lista. **Todos los discos** vuelve a mostrar el catálogo completo. Los contadores de cada unidad tienen en cuenta la búsqueda. La selección se mantiene al ordenar, al actualizar y al cambiar entre Escritorio, Microsoft Store y Restos. Si hay más de tres unidades, usa las flechas de la fila de discos. **F5** actualiza el inventario y las unidades locales disponibles.

Cada fila indica su unidad. **Sin ubicación** agrupa las entradas que carecen de una ruta de instalación local identificable. En **Restos** se indica el disco de la carpeta encontrada, que puede ser distinto al del programa original. El selector solo cambia la lista, los totales y el informe. No mueve aplicaciones ni cambia el destino de instalación o de las descargas.

### Revisar y desinstalar

1. Elige **Escritorio** o **Microsoft Store**. Usa **Ctrl + Tab** para recorrer las tres pestañas, incluida **Restos**, y **Ctrl + Mayús + Tab** para retroceder. Escribe parte del nombre, el editor o la versión para buscar. **Esc** borra el filtro. Pulsa el título de una columna para ordenar por nombre, tamaño o fecha.
2. El icono de carpeta abre la ubicación cuando está disponible. Pulsa el nombre para revisar la aplicación y el método de desinstalación. **Cancelar** vuelve a la lista sin desinstalar.
3. Guarda tu trabajo. **Desinstalar** solicita la eliminación a Windows o abre el asistente del programa. **En Windows** lleva a Aplicaciones instaladas, donde debes localizar el nombre y confirmar. Si el asistente se cierra antes de terminar o usas Configuración, vuelve y pulsa **Actualizar** o **F5**.
4. **Restos** busca carpetas asociadas a los programas que dejaron de figurar en el inventario después de solicitar la desinstalación durante esta sesión. Revisa el contenido en el Explorador. Solo **Revisar caché** permite enviar a la Papelera archivos con extensión .tmp o .cache situados directamente en la subcarpeta Cache del programa en los datos locales del usuario. El botón requiere otra confirmación. Windows puede avisar si un archivo no cabe en la Papelera. Se omiten enlaces y archivos que han cambiado.

**Exportar** crea un informe HTML en Descargas con todas las páginas de la búsqueda y el disco elegidos. Se incluye la letra de la unidad y se excluyen las rutas completas, los comandos y la pestaña Restos. El informe puede revelar qué software usas. Revísalo antes de compartirlo.

### Quitar varias apps de Windows

En **Microsoft Store**, **Quitar varias** muestra hasta 20 apps que vienen con Windows. Las que Microsoft retiró y las que solo traen noticias, trucos o encuestas salen marcadas. El resto las eliges tú. Se quitan de tu cuenta con sus datos, y casi todas se pueden volver a instalar desde Microsoft Store.

Game Bar, la app de identidad de Xbox y Obtener ayuda no aparecen a propósito: Game Bar reparte los núcleos de algunos Ryzen X3D, varios juegos usan la identidad de Xbox para entrar y Obtener ayuda contiene los solucionadores de problemas de Windows.

### Alcance

La sección es una implementación propia inspirada en [Geek Uninstaller](https://geekuninstaller.com/). El proyecto no incluye ni ejecuta su binario. La app consulta las entradas de desinstalación de Windows y los paquetes principales compatibles de la cuenta actual. Las aplicaciones portátiles pueden no aparecer. Los datos que Windows no facilita se muestran con un guion. El total suma solo los tamaños registrados. La [fecha de Windows Installer](https://learn.microsoft.com/en-us/windows/win32/msi/uninstall-registry-key) puede reflejar una reparación o una actualización.

El inventario se actualiza en segundo plano. Antes de desinstalar, se vuelve a leer la entrada y se compara con la confirmada. Para MSI se comprueba el código y nombre del producto. Se aceptan asistentes locales de equipo en Archivos de programa con rutas y nombres reconocidos y sin argumentos adicionales. Para otras entradas se usa Configuración. Para los paquetes de Store se utiliza [RemovePackageAsync](https://learn.microsoft.com/en-us/uwp/api/windows.management.deployment.packagemanager.removepackageasync?view=winrt-26100) de la cuenta actual. Windows y los asistentes externos pueden pedir permisos o rechazar la operación.

AdolfCleanner no fuerza la eliminación de programas dañados ni borra claves del Registro para ocultarlos. Los asistentes de terceros controlan los archivos y ajustes que eliminan. **Restaurar todo** no reinstala software ni recupera sus datos.

## Ajustes

- **Iniciar con Windows** guarda en el inicio de sesión del usuario (`HKCU\...\Run`) la ruta de este ejecutable con `--tray`: se abre en la bandeja sin mostrar la ventana.
- **Perfil FPS automático** vigila cada 3 segundos si se abre un juego. Le da prioridad y lo restaura al cerrarlo. Solo pone apps en segundo plano si tú las elegiste antes para ese mismo juego (ver *Perfiles por juego*); no toca otros ajustes. Si terminas el perfil a mano, no vuelve a activarse con ese mismo juego. Con esta opción, cerrar la ventana deja AdolfCleanner en la bandeja; **Salir** en el menú de la bandeja lo cierra.
- **Restaurar todo** devuelve en un paso los ajustes de Windows, el inicio automático de apps, la GPU elegida por juego, las prioridades, el Perfil FPS, los ajustes de Turbo y los perfiles de juegos con respaldo válido. Se omiten los cambios posteriores. No recupera archivos eliminados ni programas desinstalados.
- **Avisar de versiones nuevas** viene activado. Una vez al día la app mira en GitHub cuál es la última. Con un Perfil FPS en marcha espera a que termines. No envía nada de tu equipo ni descarga nada: si hay otra más nueva, te lo dice al pie de la barra lateral. Si lo apagas, deja de mirar.
- **Buscar versión nueva** abre en tu navegador la última versión publicada. En la misma fila ves la que tienes. Cuando hay otra, el botón dice **Descargar**. Consulta [Actualizar](#actualizar).
- Solo se abre una copia de la app: si ya está abierta (o en la bandeja), se muestra esa ventana.

## Colores de la interfaz

El interruptor **Modo oscuro**, justo debajo de **Ajustes** en la barra lateral, cambia el tema al instante. También se puede enfocar con Tab y activar con la barra espaciadora. El tema claro es el inicial. La app conserva la elección al cerrarse, sin modificar el tema de Windows. Las ventanas del sistema y de otras aplicaciones conservan su propia apariencia.

## Idioma

En **Ajustes → Idioma** eliges entre español, inglés, portugués, francés, alemán, italiano, neerlandés, polaco, turco, indonesio, ruso, chino simplificado, japonés y coreano. El cambio es inmediato y se guarda en `HKCU\Software\Pulso` (valor `Idioma`). La primera vez, la app usa el idioma de Windows, o el inglés si no está en la lista.

**¿No está el tuyo?**

1. Pulsa **Guardar plantilla**. Deja en Descargas un archivo `.po` con todos los textos de la app.
2. Tradúcelo con un programa de traducción o con un asistente. Las instrucciones están al principio del archivo.
3. Pulsa **Abrir traducción** y elige el archivo. Lo que falte se verá en inglés.

La app comprueba cada texto antes de usarlo, guarda la traducción en `%LOCALAPPDATA%\Pulso\Idioma.po` y no envía nada a Internet. Después de actualizar AdolfCleanner, guarda otra plantilla: conserva lo que ya tradujiste y solo hay que completar lo nuevo. Los idiomas que se escriben de derecha a izquierda, como el árabe, se pueden cargar, pero la interfaz mantiene su orden de izquierda a derecha.

## Mascota

Adi es un robot limpiador original, dibujado con formas vectoriales. Aparece en Resumen, en Actividad cuando está vacía y en el resumen de la partida. Reacciona con las mediciones que la app ya hace: trabaja durante un análisis, juega con auriculares cuando hay un juego con prioridad, avisa si la gráfica pasa de 83 °C o si queda menos del 5 % del disco del sistema, celebra una salud de 90 o más y se duerme tras dos minutos sin usar la app. Si hay una versión nueva, te lo dice al abrir la app. Al tocarla salta y muestra un consejo. Se oculta en **Ajustes → Mascota**.

## Actualizar

Cuando hay una versión nueva, al pie de la barra lateral aparece **Versión nueva** con su número. La app avisa, pero no se cambia sola:

1. Pulsa el aviso y luego **Descargar**. Se abre en tu navegador la página de la versión: baja `AdolfCleanner.exe`.
2. Cierra la app. Si está en la bandeja de Windows, haz clic derecho sobre el icono y elige **Salir**.
3. Sustituye el archivo anterior por el nuevo.

Tus ajustes y los valores guardados para deshacer se conservan.

Las versiones 0.9.2 y 0.9.3 no avisan: baja la nueva desde la [página principal](../README.md#descargar).

## Quitar AdolfCleanner

1. En **Ajustes**, pulsa **Restaurar todo** si quieres recuperar los valores que tenías antes de usar la app.
2. Apaga **Iniciar con Windows** si lo activaste.
3. Cierra la app. Si está en la bandeja de Windows, haz clic derecho sobre el icono y elige **Salir**.
4. Borra `AdolfCleanner.exe`.

La app deja sus preferencias en `HKCU\Software\Pulso`, los valores originales de Turbo en `HKLM\SOFTWARE\AdolfCleanner` y la carpeta `%LOCALAPPDATA%\Pulso`. Puedes borrarlos después de restaurar. Antes mira si en `%LOCALAPPDATA%\Pulso\Resguardo` hay archivos que quieras conservar: son los que guardaste con **Resguardar**.
