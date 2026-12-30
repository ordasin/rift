# RIFT · Navegador gaming para Windows

**Desarrollado y escrito por [ordasin](https://github.com/ordasin).**

RIFT es un navegador experimental escrito en Rust para quienes quieren consultar una guía, mantener música de fondo o tener varias pestañas abiertas mientras juegan. Su función principal es **suspender las páginas ocultas y dejar que el usuario elija cuáles deben seguir activas**.

[Descargar RIFT 0.13.0 para Windows x64](https://github.com/ordasin/rift/releases/download/v0.13.0/RIFT-0.13.0.exe) · [Notas de la versión](https://github.com/ordasin/rift/releases/tag/v0.13.0) · [Informar de un problema](https://github.com/ordasin/rift/issues)

[Ver las capturas de RIFT](docs/galeria.md) · [Novedades y correcciones](CHANGELOG.md)

## Novedades de la 0.8: fondos vivos, cristal y fluidez

![Inicio de RIFT 0.8 con el tema Aurora](docs/inicio08.png)

- **Cuatro temas nuevos y siete fondos** dibujados por RIFT con el color que elijas, en **Personalizar**.
- **Ajustes por secciones**, con iconos y una explicación corta en cada opción.
- **Vídeo a pantalla completa** en todo el monitor, y F11 para cualquier página.
- **Inicios de sesión en ventana emergente:** la ventana sigue conectada con la página que la abrió.
- **Animaciones al ritmo del monitor**, que se apagan en modo Gaming.

| Temas y fondos | Ajustes |
| --- | --- |
| ![Selector de temas y fondos](docs/temas08.png) | ![Ajustes por secciones](docs/ajustes08.png) |

## Novedades de la 0.7: listo para el día a día

| Función | Qué hace | Dónde está |
| --- | --- | --- |
| **Pestaña privada** | No guarda historial, cookies ni sesiones. Las descargas sí se conservan. | Ctrl + Mayús + N o **⚙** |
| **Reabrir pestaña** | Recupera las últimas 25 cerradas en la sesión. | Ctrl + Mayús + T o clic derecho en una pestaña |
| **Buscador** | DuckDuckGo, Google, Bing, Brave Search, Ecosia o Qwant. | **⚙ → Buscador** |
| **Importar favoritos** | Copia los de Chrome, Edge, Brave, Vivaldi y Opera sin modificarlos. | **⚙ → Importar favoritos** |
| **Navegador predeterminado** | Registra RIFT en Windows y abre la ventana donde puedes elegirlo. | **⚙ → Navegador predeterminado** |
| **Actualización automática** | Descarga la versión nueva, comprueba su huella SHA-256 y la usa al volver a abrir RIFT. Avisa cuando está lista y cuando ya se ha actualizado. | **⚙ → Actualizar solo** |
| **Instalación opcional** | Crea los accesos directos y un desinstalador, sin permisos de administrador. También funciona sin instalar. | Al abrir RIFT por primera vez o **⚙ → Instalar RIFT** |
| **Diez idiomas** | Sigue el idioma de Windows y se puede cambiar al momento. | **⚙ → Idioma** |
| **Traducir la página** | Abre la versión de Google Traductor en otra pestaña. | Clic derecho en la página |
| **Descargas** | Progreso, cancelar, reintentar y abrir el archivo o su carpeta. | Ctrl + J |
| **Accesos del inicio** | Hasta ocho, para añadir, ordenar, renombrar o quitar. | **Añadir** y clic derecho |

![Lista de sugerencias](docs/sugerencias07.png)

## Menos memoria mientras juegas

![Panel de rendimiento con pestañas hibernadas y RIFT Boost](docs/panel06.png)

| Función | Qué hace | Dónde está |
| --- | --- | --- |
| **Hibernar** | Descarga de la memoria las pestañas inactivas. Se conservan en la barra con ☾ y se recargan al seleccionarlas. | Panel de rendimiento o **⚙** |
| **RIFT Boost** | Activa Gaming, hiberna las pestañas inactivas y minimiza RIFT. | Botón inferior del panel |
| **RIFT Vault** | Guarda en disco las pestañas abiertas como grupo y las cierra. Al abrir el grupo solo se carga la pestaña seleccionada. | Panel o **⚙** |
| **RIFT Ghost** | Vuelve translúcida la ventana flotante y deja que los clics la atraviesen. | Ctrl + Alt + G o el botón con forma de ojo |
| **YouTube Ultra Eco** | Quita animaciones y previsualizaciones, y pide como máximo 720p, o 480p en la ventana flotante. Desactivado de forma predeterminada. | **⚙** |
| **Grupos de pestañas** | Con nombre y color. Un clic en la etiqueta pliega el grupo; el clic derecho cambia el nombre o el color, lo deshace o lo cierra. | Clic derecho en la pestaña |
| **Vista previa** | Imagen de la página al dejar el ratón sobre su pestaña. Al cerrar se guarda en tu equipo una imagen pequeña de las pestañas que se van a restaurar, nunca de las privadas. Se desactiva en **⚙ → Aspecto**. | Automática |
| **Contraseñas** | Pregunta antes de guardarlas y las rellena después. Las guarda WebView2, cifradas por Windows. | **⚙ → Privacidad y datos** |
| **Tamaño de la página** | Cada web recuerda el suyo. | Ctrl + más, Ctrl + menos, Ctrl + 0 o **⚙** |
| **Pestañas fijadas** | Hasta 8 pestañas compactas al principio de la barra. Se conservan al cerrar RIFT y no se cargan hasta que las eliges. | Clic derecho en la pestaña |
| **Línea de carga** | Indica que la página se está cargando. Avanza por etapas, no mide un porcentaje exacto. | Bajo la barra de direcciones |
| **Panel de ajustes** | Reúne las opciones por secciones, con interruptores. Se recorre con la rueda o las flechas. | **⚙** o Ctrl + coma |
| **Color del tema** | Cambia el color de acento. Los tonos muy oscuros se aclaran para que se lean. Elegir un tema recupera su color. | Personalizar |
| **Recuperación** | Tras un cierre inesperado devuelve las pestañas sin cargarlas. Opcionalmente, también al abrir RIFT con normalidad. | Automática o **⚙** |

Hibernar equivale a cerrar la página: **se pierde lo escrito en formularios sin enviar**. RIFT excluye las pestañas protegidas, las que suenan y las que tienen descargas en curso. De forma predeterminada solo se hiberna a mano. En **⚙** puedes hacerlo tras 30 o 60 minutos.

## Temas nativos

Pulsa **Personalizar** en la esquina inferior derecha de una pestaña nueva. El diseño se aplica de inmediato y se guarda en el perfil. Carbon combina carbón y rojo, Phantom usa tonos violeta, Ice utiliza azul glaciar y OLED combina fondo negro con detalles blancos. Synth, Aurora, Dune y Rose usan fondos dibujados por RIFT.

| Carbon | Phantom con el panel de rendimiento |
| --- | --- |
| ![Carbon](docs/carbon05.png) | ![Phantom](docs/phantom05.png) |
| **Ice** | **OLED** |
| ![Ice](docs/ice05.png) | ![OLED](docs/oled05.png) |

- **Elegir imagen** permite usar un PNG, JPG o BMP local, incluidas imágenes 4K. Conserva el archivo en su ubicación. Los fondos distribuidos son de menor resolución y se adaptan al área de inicio.
- Puedes desactivar el reloj y la fecha. Se ocultan en las ventanas más pequeñas para dejar sitio al buscador.
- Las sugerencias se calculan localmente con favoritos, historial y accesos rápidos. Puedes deshabilitarlas en Personalizar. Al confirmar una búsqueda se abre el buscador elegido, DuckDuckGo de forma predeterminada.
- Pulsa el indicador de RAM y CPU o elige **⚙ → Rendimiento**. El panel muestra las últimas 48 muestras en gráficas con escala automática, las pestañas y el botón **Suspender inactivas**. La nota musical indica audio detectado por WebView2. El favicon depende del sitio.
- La interfaz se dibuja en Rust mediante Win32 y GDI+. WebView2 sigue siendo el motor de las páginas web. Los controles del minirreproductor se comunican con el vídeo mediante JavaScript.

## Primeros pasos

1. Necesitas Windows x64 y [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Si ya tienes el runtime, basta con descargar y ejecutar **RIFT-0.13.0.exe**. El binario es experimental y no lleva firma digital, así que Windows puede mostrar un aviso de editor desconocido. Incluye en sus propiedades el autor y la versión.
2. Escribe una dirección o una búsqueda. El inicio incluye accesos a Discord, YouTube, Twitch y Steam.
3. En una pestaña que deba seguir funcionando, pulsa **Proteger**. Es recomendable para llamadas, descargas y formularios importantes.
4. Activa **Gaming** o abre un juego reconocido. Las pestañas que WebView2 consiga suspender mostrarán **Zz**. Selecciona una para reanudarla.
5. Con **⚙ → Fijar o soltar ventana** puedes mantener la ventana encima de otras aplicaciones. En pantalla completa exclusiva la visibilidad depende del juego.

Puedes contrastar el archivo descargado con la huella SHA-256 publicada en las notas de versión mediante PowerShell.

~~~powershell
Get-FileHash .\RIFT-0.13.0.exe -Algorithm SHA256
~~~

## YouTube en una ventana flotante

![Ventana flotante de RIFT 0.5 durante la reproducción](docs/flotante05.png)

*Captura de la prueba con [Silent Heavy Rain on a Cottage](https://www.youtube.com/watch?v=PR4rPb_MTOs), de Josu Relax. La barra de RIFT se ha ocultado y quedan visibles los controles del vídeo.*

1. Abre un vídeo en la web de escritorio de YouTube y pulsa **Flotar** en la barra superior.
2. La ventana se abre encima de las demás. Arrastra el vídeo desde cualquier punto para llevar la ventana donde quieras. Un clic sin mover sigue pausando o reanudando. Arrastra un borde para cambiar el tamaño. Mueve el ratón sobre el vídeo para mostrar la barra. El vídeo conserva su proporción. Si la ventana tiene otra forma, pueden aparecer bandas negras.
3. La chincheta alterna la fijación. La barra incluye reproducción y pausa, volumen −/+, pantalla completa, regreso a la pestaña y cierre. Se oculta tras unos dos segundos sin movimiento. Haz doble clic en el centro de la barra para ampliar o restaurar. Puedes minimizar RIFT y seguir usando otras aplicaciones.
4. Gira la rueda del ratón sobre la barra para ajustar la opacidad. **Ctrl + Alt + G** activa Ghost y el mismo atajo lo desactiva. **Ctrl + Alt + P** pausa o reanuda desde cualquier aplicación. RIFT recuerda la posición y el tamaño.
5. La flecha de retorno, **Volver** o la X del minirreproductor devuelven la misma vista a su pestaña. Mientras el vídeo está separado, la X de la ventana principal minimiza RIFT. Devuelve el vídeo para salir por completo.

Se admite una ventana flotante a la vez en páginas de vídeo de escritorio de YouTube (ruta /watch). RIFT mueve la vista de WebView2 existente a otra ventana de Windows. Shorts, reproductores insertados y otras plataformas quedan fuera de esta función. La posición superior puede no funcionar sobre juegos en pantalla completa exclusiva.

**YouTube Eco** se activa de forma predeterminada. Oculta el efecto ambiental, las recomendaciones laterales y los comentarios en las páginas compatibles. Pulsa **Eco · ON** para recuperar la vista completa o cambia la opción en **⚙**. Este modo no modifica la resolución elegida por el reproductor. **Ultra Eco** sí intenta limitarla mediante funciones de YouTube sin documentar, que pueden dejar de funcionar. El resultado depende del vídeo, de la GPU y de la calidad automática de YouTube. Los cambios en la estructura de YouTube pueden afectar a estas funciones.

[Consultar novedades y correcciones de cada versión](CHANGELOG.md)

## Cómo administra los recursos

| Situación | Comportamiento |
| --- | --- |
| Inicio | Win32 y GDI+ dibujan la página inicial. El motor web se crea al abrir una web. |
| Pestaña oculta o ventana minimizada | RIFT solicita a WebView2 un nivel de consumo bajo. |
| Navegación normal | La suspensión se intenta después de 5 minutos de inactividad. En ajustes puedes elegir 1, 5 o 15 minutos, o desactivar el temporizador. |
| Windows indica al menos un 85 % de RAM en uso | Con el temporizador activado, una pestaña oculta puede suspenderse tras 30 segundos. |
| Gaming | Se intenta suspender de inmediato cada vista oculta elegible, incluso si el temporizador está desactivado. |
| Audio o protección manual | RIFT omite las vistas protegidas y las que WebView2 identifica como reproductoras de audio. |

WebView2 decide si acepta cada solicitud de suspensión. No hay un límite rígido de RAM o CPU. Volver a una pestaña la reactiva. Si quieres que una aplicación siga procesando mensajes aunque esté en silencio, usa **Proteger**.

Pulsa **Suspender inactivas** en el panel para solicitar la suspensión sin dejar Gaming activado. Las pestañas protegidas y las que reproducen audio quedan excluidas.

*El indicador Gaming y el botón Protegida muestran qué modo está activo y qué pestaña permanecerá despierta.*

### Detección de juegos

El detector comprueba nombres de procesos locales. Reconoce, entre otros, CS2, Valorant, Fortnite, GTA V, League of Legends, Elden Ring y Forza Horizon 5. Consulta [la lista del detector](src/perf.rs). Un proceso abierto puede activar Gaming aunque el juego esté minimizado.

Para añadir un juego, abre el archivo de abajo, escribe un nombre de ejecutable por línea y reinicia RIFT.

~~~powershell
notepad "$env:LOCALAPPDATA\Rift\0.2\juegos.txt"
~~~

Desactiva la detección en **⚙ → Detectar juegos automáticamente**. Pulsar **Auto** durante una partida también desactiva la detección hasta que la vuelvas a habilitar.

## Interfaz y atajos

| Atajo | Acción |
| --- | --- |
| Ctrl + L | Seleccionar la dirección |
| Ctrl + T / Ctrl + W | Abrir / cerrar pestaña |
| Ctrl + Mayús + T | Reabrir la última pestaña cerrada |
| Ctrl + Mayús + N | Abrir una pestaña privada |
| Ctrl + 1 a 9 | Ir a una pestaña |
| F11 | Pantalla completa |
| Ctrl + Tab | Pasar a la pestaña siguiente |
| Ctrl + R o F5 | Recargar |
| Ctrl + D | Añadir o quitar un favorito |
| Ctrl + B / Ctrl + H | Ver favoritos / historial |
| Ctrl + J | Abrir el panel de descargas |
| Ctrl + coma | Abrir ajustes |
| Ctrl + Alt + G | Activar o desactivar Ghost, con el vídeo flotante abierto |
| Ctrl + Alt + P | Pausar o reanudar el vídeo flotante |

Usa **⚙** para abrir los ajustes, gestionar el historial, mostrar el monitor y acceder a Personalizar. El botón de inicio abre una pestaña nueva cuando estás en una web.

## Privacidad y almacenamiento

RIFT 0.8 conserva la carpeta de 0.2 para mantener los datos de quienes actualicen. Abre **%LOCALAPPDATA%\Rift\0.2** en el Explorador de Windows. Evita ejecutar ambas versiones a la vez.

| Archivo o carpeta | Contenido |
| --- | --- |
| state.json | Preferencias, favoritos, historial, últimas 50 descargas, tamaño de cada web, pestañas fijadas y grupos de Vault en texto claro. El historial incluye hasta 200 direcciones únicas. |
| session.json | Pestañas abiertas, para recuperarlas tras un cierre inesperado. Se borra al salir con normalidad, salvo que actives la restauración. No se escribe si el historial está desactivado. |
| Profile | Datos administrados por WebView2, como cookies, caché y sesiones. |
| juegos.txt | Lista adicional de procesos de juegos. |
| bloqueo.txt | Dominios que añades al bloqueador. |
| icons | Iconos de los accesos que añades al inicio. |
| fondo.png | Imagen opcional que puedes seleccionar en los ajustes. |

Desactivar el historial detiene el registro de nuevas direcciones. Borrar el historial de RIFT conserva las pestañas fijadas, los grupos de Vault, las cookies y los datos de WebView2. El filtro de anuncios usa una [lista local de dominios](src/ads.txt) y tiene cobertura limitada. Si interfiere con un sitio, desactívalo en ajustes y recarga.

### Conexiones propias

RIFT consulta GitHub cada tres horas, mientras está abierto, para saber si hay una versión nueva, nunca durante una partida. No envía identificadores ni datos de navegación. El archivo se descarga de las versiones publicadas en este repositorio y se descarta si su huella SHA-256 no coincide con la que indica GitHub. La versión nueva ocupa el sitio de la anterior y conserva el nombre del archivo. Puedes desactivarlo en **⚙ → Actualizar solo**. Traducir una página envía su dirección a Google, solo cuando eliges esa opción.

## Cómo interpretar el consumo

El monitor toma muestras cada cinco segundos. **RAM** estima la RAM física privada de RIFT y sus procesos descendientes de WebView2. El panel de ajustes muestra también la suma de los conjuntos de trabajo, que puede contabilizar memoria compartida varias veces. La CPU se calcula respecto a los procesadores lógicos disponibles. El color cambia a ámbar desde 1000 MB o un 25 % de CPU, y a rojo desde 2000 MB o un 50 %. La memoria dedicada de vídeo queda fuera de esta medición.

En una comparación local de la versión 0.3 en la portada de YouTube con perfiles nuevos, la última muestra indicó **284 MiB privados con los ajustes normales del motor y 255 MiB con los ajustes de ahorro**. La suma de los conjuntos de trabajo fue de 683 y 660 MiB, respectivamente. Son observaciones de una prueba breve en un equipo. No se midieron vídeos en reproducción, sesiones iniciadas ni FPS en juegos. El consumo de CPU durante la carga fue variable.

### Repetir la comparación

Ejecuta cada variante por separado en una carpeta con permiso de escritura. Cada prueba abre la portada de YouTube con un perfil temporal, registra muestras cada tres segundos y se cierra. La primera fila corresponde al estado previo a la navegación. Los registros se amplían en cada ejecución y los perfiles de prueba quedan en la carpeta temporal de Windows.

~~~powershell
Start-Process .\RIFT-0.13.0.exe -ArgumentList '--base' -Wait
Start-Process .\RIFT-0.13.0.exe -ArgumentList '--bench' -Wait
Get-Content .\base.log, .\eco.log
~~~

Ambas variantes usan el mismo código de RIFT. La segunda solicita al motor un modo de bajo consumo y optimización de memoria de JavaScript. Estos ajustes pueden afectar a la fluidez de páginas complejas.

## Arquitectura

RIFT usa el motor de Microsoft Edge WebView2, basado en Chromium. Rust gestiona la ventana, las pestañas, las preferencias y las decisiones de suspensión. Wry integra las vistas web en la ventana nativa.

| Módulo | Responsabilidad |
| --- | --- |
| [main.rs](src/main.rs) | Bucle de eventos Win32, acciones, navegación, configuración y ciclo de vida de pestañas. |
| [design.rs](src/design.rs) | Temas, fondos, logotipo, reloj, sugerencias y gráficas. |
| [ui.rs](src/ui.rs) | Dibujo con GDI y GDI+, iconos, ratón y menús. |
| [pop.rs](src/pop.rs) | Sugerencias, avisos y etiquetas de ayuda. |
| [lang.rs](src/lang.rs) | Idiomas. Los textos están en [langs.txt](src/langs.txt), una línea por mensaje. |
| [sites.rs](src/sites.rs) | Accesos del inicio. |
| [ask.rs](src/ask.rs) | Preguntas y avisos propios. |
| [scene.rs](src/scene.rs) | Fondos dibujados y cristal. |
| [anim.rs](src/anim.rs) | Animaciones. |
| [stage.rs](src/stage.rs) | Movimiento del inicio al abrir y cerrar paneles. |
| [install.rs](src/install.rs) | Instalación, accesos directos y desinstalación. |
| [setup.rs](src/setup.rs) | Ventana para instalar y desinstalar. |
| [seek.rs](src/seek.rs) | Buscadores. |
| [import.rs](src/import.rs) | Favoritos de otros navegadores. |
| [system.rs](src/system.rs) | Registro como navegador y enlaces de otros programas. |
| [update.rs](src/update.rs) | Actualización automática y comprobación de la huella. |
| [tabs.rs](src/tabs.rs) | Barra de pestañas, grupos y vista previa. |
| [down.rs](src/down.rs) | Seguimiento y panel de descargas. |
| [block.rs](src/block.rs) | Lista de dominios bloqueados y retirada de huecos. |
| [engine.rs](src/engine.rs) | Eventos de WebView2, filtro de solicitudes, audio, descargas y suspensión. |
| [mini.rs](src/mini.rs) y [mini.js](src/mini.js) | Ventana flotante, ajuste de tamaño y presentación del vídeo. |
| [video.js](src/video.js) | Estilos reversibles de YouTube Eco y Ultra Eco, y límite de calidad. |
| [session.rs](src/session.rs) | Hibernación, Vault y recuperación de pestañas. |
| [settings.rs](src/settings.rs) | Panel lateral de ajustes. |
| [perf.rs](src/perf.rs) | Medición de memoria y CPU, presión de memoria y detección de juegos. |
| [build.rs](build.rs) y [rift.rc](rift.rc) | Icono y datos de versión del ejecutable. |

## Compilar y probar

Instala Rust estable para Windows x64 con la cadena MSVC, Visual Studio Build Tools con las herramientas de C++ y Windows SDK. Para ejecutar la aplicación y la prueba de integración necesitas WebView2 Runtime.

~~~powershell
git clone https://github.com/ordasin/rift.git
cd rift
cargo test --release --locked
cargo build --release --locked
$p = Start-Process .\target\release\rift.exe -ArgumentList '--smoke' -Wait -PassThru
$p.ExitCode
~~~

Las pruebas unitarias cubren navegación, reglas de suspensión, historial, favoritos y coincidencia de dominios. La prueba de integración utiliza una página local efímera y un perfil aislado. Comprueba el buscador, la gestión de pestañas, el filtro, la suspensión y reanudación, la apertura del gestor de descargas, la separación de la vista web, la fijación, tres tamaños de ventana, el estilo de Ghost, el regreso a la pestaña, la hibernación, Vault y el archivo de sesión. El código de salida 0 indica éxito y 42 indica que se agotó el tiempo.

## Informar de errores

Abre una [incidencia](https://github.com/ordasin/rift/issues) con la versión de Windows, la versión de RIFT, los pasos para reproducir el problema y el resultado esperado. Para problemas de rendimiento, incluye el número de pestañas, si había vídeo o audio, la resolución y la métrica de memoria que consultaste. Evita publicar cookies, direcciones privadas, archivos de perfil o capturas con información personal.

## Licencia

RIFT se distribuye con la [licencia MIT](LICENSE). Los iconos de Discord, YouTube, Twitch y Steam pertenecen a sus titulares y quedan fuera de ella.
