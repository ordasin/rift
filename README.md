# RIFT · Navegador gaming para Windows

**Desarrollado y escrito por [ordasin](https://github.com/ordasin).**

RIFT es un navegador experimental escrito en Rust para quienes quieren consultar una guía, mantener música de fondo o tener varias pestañas abiertas mientras juegan. Su función principal es **suspender las páginas ocultas y dejar que el usuario elija cuáles deben seguir activas**.

[Descargar RIFT 0.4 para Windows x64](https://github.com/ordasin/rift/releases/download/v0.4.0/RIFT-0.4.exe) · [Notas de la versión](https://github.com/ordasin/rift/releases/tag/v0.4.0) · [Informar de un problema](https://github.com/ordasin/rift/issues)

![Inicio de RIFT con buscador, accesos rápidos y monitor de recursos](docs/inicio.png)

## Primeros pasos

1. Necesitas Windows x64 y [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Si ya tienes el runtime, basta con descargar y ejecutar **RIFT-0.4.exe**. El binario es experimental y no está firmado.
2. Escribe una dirección o busca con DuckDuckGo. El inicio incluye accesos a Discord, YouTube, Twitch y Steam.
3. En una pestaña que deba seguir funcionando, pulsa **Proteger**. Es recomendable para llamadas, descargas y formularios importantes.
4. Activa **Gaming** o abre un juego reconocido. Las pestañas que WebView2 consiga suspender mostrarán **Zz**. Selecciona una para reanudarla.
5. Con **Fijar** puedes mantener la ventana encima de otras aplicaciones. En pantalla completa exclusiva la visibilidad depende del juego.

Puedes contrastar el archivo descargado con la huella SHA-256 publicada en las notas de versión mediante PowerShell.

~~~powershell
Get-FileHash .\RIFT-0.4.exe -Algorithm SHA256
~~~

## YouTube en una ventana flotante

1. Abre un vídeo en la web de escritorio de YouTube y pulsa **Flotar** en la barra superior.
2. La ventana se abre encima de las demás. Arrastra la barra de título para moverla y cualquier borde o esquina para cambiar su tamaño. El vídeo conserva su proporción. Si la ventana tiene otra forma, pueden aparecer bandas negras.
3. Pulsa **Fijada** para permitir que otras ventanas la cubran y **Fijar** para mantenerla encima otra vez. Puedes minimizar RIFT y seguir usando otras aplicaciones.
4. **Volver a RIFT**, **Volver** o la X del minirreproductor devuelven la misma vista a su pestaña. Mientras el vídeo está separado, la X de la ventana principal minimiza RIFT. Devuelve el vídeo para salir por completo.

Se admite una ventana flotante a la vez en páginas de vídeo de escritorio de YouTube (ruta /watch). RIFT mueve la vista de WebView2 existente a otra ventana de Windows. Shorts, reproductores insertados y otras plataformas quedan fuera de esta función. La posición superior puede no funcionar sobre juegos en pantalla completa exclusiva.

**YouTube Eco** se activa de forma predeterminada. Oculta el efecto ambiental, las recomendaciones laterales y los comentarios en las páginas compatibles. Pulsa **Eco · ON** para recuperar la vista completa o cambia la opción en **☰**. RIFT no modifica la resolución elegida por el reproductor. El resultado depende del vídeo, de la GPU y de la calidad automática de YouTube. Los cambios en la estructura de YouTube pueden afectar a estas funciones.

[Consultar novedades, correcciones y pruebas de la versión 0.4.0](CHANGELOG.md)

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

![Modo Gaming con fondo negro, tema violeta y segunda pestaña protegida](docs/gaming.png)

*El indicador Gaming y el botón Protegida muestran qué modo está activo y qué pestaña permanecerá despierta.*

### Detección de juegos

El detector comprueba nombres de procesos locales. Reconoce, entre otros, CS2, Valorant, Fortnite, GTA V, League of Legends, Elden Ring y Forza Horizon 5. Consulta [la lista del detector](src/perf.rs). Un proceso abierto puede activar Gaming aunque el juego esté minimizado.

Para añadir un juego, abre el archivo de abajo, escribe un nombre de ejecutable por línea y reinicia RIFT.

~~~powershell
notepad "$env:LOCALAPPDATA\Rift\0.2\juegos.txt"
~~~

Desactiva la detección en **☰ → Detectar juegos automáticamente**. Pulsar **Auto** durante una partida también desactiva la detección hasta que la vuelvas a habilitar.

## Interfaz y atajos

| Atajo | Acción |
| --- | --- |
| Ctrl + L | Seleccionar la dirección |
| Ctrl + T / Ctrl + W | Abrir / cerrar pestaña |
| Ctrl + Tab | Pasar a la pestaña siguiente |
| Ctrl + R o F5 | Recargar |
| Ctrl + D | Añadir o quitar un favorito |
| Ctrl + B / Ctrl + H | Ver favoritos / historial |
| Ctrl + J | Abrir las descargas de WebView2 |
| Ctrl + coma | Abrir ajustes |

En **☰** puedes cambiar el color, usar el fondo negro o de montaña, elegir un PNG personalizado, ocultar el monitor y gestionar el historial. El botón de inicio sustituye la página actual. Abre otra pestaña si quieres conservarla.

## Privacidad y almacenamiento

RIFT 0.4 conserva la carpeta de 0.2 para mantener los datos de quienes actualicen. Abre **%LOCALAPPDATA%\Rift\0.2** en el Explorador de Windows. Evita ejecutar ambas versiones a la vez.

| Archivo o carpeta | Contenido |
| --- | --- |
| state.json | Preferencias, favoritos e historial en texto claro. Incluye hasta 200 direcciones únicas. |
| Profile | Datos administrados por WebView2, como cookies, caché y sesiones. |
| juegos.txt | Lista adicional de procesos de juegos. |
| fondo.png | Imagen opcional que puedes seleccionar en los ajustes. |

Desactivar el historial detiene el registro de nuevas direcciones. Borrar el historial de RIFT conserva las cookies y los datos de WebView2. El filtro de anuncios usa una [lista local de dominios](src/engine.rs) y tiene cobertura limitada. Si interfiere con un sitio, desactívalo en ajustes y recarga.

## Cómo interpretar el consumo

El monitor toma muestras cada cinco segundos. **MiB priv.** estima la RAM física privada de RIFT y sus procesos descendientes de WebView2. El menú muestra también la suma de los conjuntos de trabajo, que puede contabilizar memoria compartida varias veces. La CPU se calcula respecto a los procesadores lógicos disponibles. La memoria dedicada de vídeo queda fuera de esta medición.

En una comparación local de la versión 0.3 en la portada de YouTube con perfiles nuevos, la última muestra indicó **284 MiB privados con los ajustes normales del motor y 255 MiB con los ajustes de ahorro**. La suma de los conjuntos de trabajo fue de 683 y 660 MiB, respectivamente. Son observaciones de una prueba breve en un equipo. No se midieron vídeos en reproducción, sesiones iniciadas ni FPS en juegos. El consumo de CPU durante la carga fue variable.

### Repetir la comparación

Ejecuta cada variante por separado en una carpeta con permiso de escritura. Cada prueba abre la portada de YouTube con un perfil temporal, registra muestras cada tres segundos y se cierra. La primera fila corresponde al estado previo a la navegación. Los registros se amplían en cada ejecución y los perfiles de prueba quedan en la carpeta temporal de Windows.

~~~powershell
Start-Process .\RIFT-0.4.exe -ArgumentList '--base' -Wait
Start-Process .\RIFT-0.4.exe -ArgumentList '--bench' -Wait
Get-Content .\base.log, .\eco.log
~~~

Ambas variantes usan el mismo código de RIFT. La segunda solicita al motor un modo de bajo consumo y optimización de memoria de JavaScript. Estos ajustes pueden afectar a la fluidez de páginas complejas.

## Arquitectura

RIFT usa el motor de Microsoft Edge WebView2, basado en Chromium. Rust gestiona la ventana, las pestañas, las preferencias y las decisiones de suspensión. Wry integra las vistas web en la ventana nativa.

| Módulo | Responsabilidad |
| --- | --- |
| [main.rs](src/main.rs) | Bucle de eventos Win32, acciones, navegación, configuración y ciclo de vida de pestañas. |
| [ui.rs](src/ui.rs) | Dibujo con GDI y GDI+, iconos, ratón y menús. |
| [engine.rs](src/engine.rs) | Eventos de WebView2, filtro de solicitudes, audio, descargas y suspensión. |
| [mini.rs](src/mini.rs) y [mini.js](src/mini.js) | Ventana flotante, ajuste de tamaño y presentación del vídeo. |
| [video.js](src/video.js) | Estilos reversibles de YouTube Eco. |
| [perf.rs](src/perf.rs) | Medición de memoria y CPU, presión de memoria y detección de juegos. |
| [build.rs](build.rs) y [rift.rc](rift.rc) | Integración del icono de Windows en el ejecutable. |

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

Las pruebas unitarias cubren navegación, reglas de suspensión, historial, favoritos y coincidencia de dominios. La prueba de integración utiliza una página local efímera y un perfil aislado. Comprueba el buscador, la gestión de pestañas, el filtro, la suspensión y reanudación, , la apertura del gestor de descargas, la separación de la vista web, la fijación, tres tamaños de ventana y el regreso a la pestaña. El código de salida 0 indica éxito y 42 indica que se agotó el tiempo.

## Informar de errores

Abre una [incidencia](https://github.com/ordasin/rift/issues) con la versión de Windows, la versión de RIFT, los pasos para reproducir el problema y el resultado esperado. Para problemas de rendimiento, incluye el número de pestañas, si había vídeo o audio, la resolución y la métrica de memoria que consultaste. Evita publicar cookies, direcciones privadas, archivos de perfil o capturas con información personal.
