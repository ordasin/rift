# Cambios de RIFT

## 0.13.1 · Correcciones

- «Guardar la página entera» salía cortada con la web ampliada y con franjas blancas con la web reducida. Ahora sale completa a cualquier tamaño.
- Una captura se apunta en la lista de Descargas al momento, no solo al cerrar RIFT.
- Si quitas «Color según el fondo», elegir otra foto ya no lo vuelve a activar.
- El reloj compacto se ajusta al ancho de la fecha nueva a medianoche.
- En la lista de todas las pestañas, «Nueva pestaña» salía en español en los demás idiomas, y las privadas no se distinguían.

## 0.13.0 · Capturas y color a tu gusto

### Nuevo

- Capturas de página: guarda lo que se ve, guarda la página entera o copia lo que se ve. Con el botón derecho, con Ctrl + Shift + S o desde Ajustes. Van a Imágenes › RIFT y salen también en Descargas. Las páginas de más de 16.384 píxeles de alto se guardan hasta ahí, y RIFT avisa.
- Color según el fondo: al elegir una foto, RIFT saca de ella el color de botones, pestañas e interruptores. Se puede quitar en Personalizar y vuelve el que tenías.
- Tres relojes para el inicio: clásico, fino y compacto. La hora y la fecha llevan una sombra suave y se leen también sobre fotos claras.

### Aspecto

- Descargas tiene la misma cabecera limpia y los mismos iconos finos que Ajustes, con un color para cada tipo de archivo.

## 0.12.0 · Más limpio y más elegante

### Aspecto

- Ajustes: iconos finos y sin cuadros de color, cabecera más pequeña y más ajustes a la vista. El color del tema queda para lo que está activo.
- La pestaña abierta se une a la barra de la dirección.
- Las pestañas dormidas conservan el logo de su web, atenuado, en vez de cambiarlo por una luna. Si una web aún no tiene logo, se ve su inicial.
- Accesos del inicio: cristal más claro y, al señalarlos, un brillo con el color de cada web. En ventanas pequeñas el nombre ya no queda pegado al borde.

### Privacidad

- Para mostrar los logos al reabrir, RIFT guarda en tu equipo el de cada pestaña que se vaya a restaurar. Nunca los de las privadas, ni con el historial desactivado.

## 0.11.0 · Más suave y más privado

### Aspecto y movimiento

- Letras e iconos sin bordes de sierra ni colores en los cantos.
- Las listas de Ajustes y Descargas se desplazan de forma continua con la rueda, en vez de saltar.
- Los interruptores se deslizan y el marcador de sección viaja de una a otra.
- Panel de descargas nuevo: resumen arriba, un color por tipo de archivo, el logo real de cada programa y una barra de progreso que avanza sin saltos. Cada descarga lleva al lado sus botones para abrir la carpeta y quitarla de la lista.

### Seguridad y privacidad

Todo viene encendido y se puede apagar en Ajustes › Privacidad y datos.

- Preferir HTTPS: abre la versión cifrada de cada web. Si no la tiene, vuelve sola a la normal.
- Limpiar enlaces: quita los códigos de seguimiento, como `utm_source`, `gclid` o `fbclid`.
- Pedir que no me sigan: envía la señal GPC a las webs.
- Ocultar IP en WebRTC: con una VPN, las webs no ven las otras direcciones del equipo.
- Las pestañas privadas usan siempre la protección estricta contra rastreo.

### Correcciones

- Los avisos ya no se colocan por encima de otras aplicaciones: si RIFT está detrás, esperan a que vuelvas.
- Descargar un archivo ya no muestra un aviso al empezar ni al terminar. Solo avisa si se interrumpe.

## 0.10.1 · Primera vez en RIFT

- Al abrir RIFT por primera vez, una ventana te deja elegir el buscador, el tema y lo básico: bloquear anuncios, recuperar tus pestañas, detectar juegos y guardar el historial. Cada cambio se ve al momento, y todo se puede cambiar después en Ajustes.
- Si ya usabas RIFT, no aparece y tus ajustes no cambian.

## 0.10.0

### Aspecto

- La memoria y el procesador se leen ahora sobre su propia gráfica en vivo, sin iconos.
- El modo Gaming es un botón junto a las descargas. Encendido, toma el color del tema. Las pestañas ganan ese espacio.
- Ajustes: cada sección tiene su color y la versión que usas está siempre a la vista.

### Ajustes nuevos

- Navegador: carpeta de descargas y sugerencias locales.
- Pestañas: preguntar al cerrar si hay varias abiertas.
- Juego: silenciar las pestañas mientras juegas. El vídeo flotante sigue sonando.
- Aspecto: tema claro u oscuro para las webs, animaciones, y reloj y fecha.
- Privacidad: protección contra rastreo normal o estricta, borrar cookies y caché, y borrar el historial al cerrar.

### Correcciones

- La vista previa de una pestaña no aparecía si el ratón se movía lo más mínimo.
- La vista previa sale también en pestañas que no has abierto desde que arrancó RIFT. Para ello se guarda en tu equipo una imagen pequeña de cada pestaña que se vaya a restaurar. Nunca de las privadas, ni con el historial o la vista previa desactivados.

## 0.9.0

### Uso diario

- Contraseñas: RIFT ofrece guardarlas y las rellena la próxima vez. Pregunta siempre antes, las cifra Windows y nunca se guardan desde una pestaña privada. Se desactiva o se borran todas en Ajustes › Privacidad y datos.
- Las pestañas se mueven arrastrándolas, también las fijadas.
- Tamaño de la página: cada web recuerda el suyo. Si no es el normal, el porcentaje aparece en la barra. Ctrl + más, Ctrl + menos y Ctrl + 0.
- La lista de descargas se conserva al cerrar RIFT, hasta 50 archivos. Con el historial desactivado no se guarda, y las de pestañas privadas tampoco.

### Aspecto

- Vista previa de la página al dejar el ratón sobre una pestaña. Solo está en memoria, y no se toma en modo Gaming ni en pestañas privadas.
- Grupos de pestañas con nombre y color. Se pliegan con un clic y vuelven al reabrir la sesión.
- Descargas: icono de cada archivo, velocidad y tiempo restante.

## 0.8.7 · Descargas que no se quedan paradas

- Los programas (`.exe` y similares) que SmartScreen retiene ya no se quedan parados al 100 %: RIFT pregunta si quieres conservarlos o descartarlos. Si cierras la pregunta, quedan como «Retenida · Revisar».
- Las descargas que se abren en otra pestaña o ventana muestran su avance y terminan.
- Si una web quiere bajar varios archivos, RIFT pregunta si se lo permites. Antes la pregunta no se veía y las descargas se paraban.
- Cerrar una pestaña ya no corta la descarga que salió de ella.
- Si el servidor corta la conexión, los reintentos ya no crean filas repetidas en el panel.

## 0.8.6 · RIFT se instala solo

- **Ventana de instalación** la primera vez que se abre, con dos opciones: **Instalar** o **Usar sin instalar**. No pide permisos de administrador.
- Al instalarse, RIFT aparece en el menú Inicio, en el escritorio si quieres y en Aplicaciones de Windows.
- **Desinstalador propio.** Conserva tus datos salvo que pidas borrarlos.
- Selector con los diez idiomas en la propia ventana.
- También se puede instalar más tarde desde **⚙ → Información → Instalar RIFT**.
- Si falta WebView2, RIFT ofrece ir a la descarga oficial de Microsoft.

## 0.8.5 · Movimiento continuo

- Al abrir o cerrar un panel en el inicio, el logo, el buscador y los accesos **se desplazan hasta su sitio** en vez de saltar.
- Los paneles entran con un fundido y un movimiento más fino que un píxel. En el inicio también **salen con animación**; antes desaparecían de golpe.
- Las secciones de los ajustes se funden de una a otra.
- Las pestañas se abren, se cierran y se cambian con una transición corta.
- Cada fotograma dibuja solo la zona que se mueve.

## 0.8.4 · Actualizaciones más rápidas

- RIFT busca versiones nuevas **cada 3 horas** mientras está abierto. Antes esperaba 20.
- Si el reloj del equipo se atrasa, la búsqueda ya no se queda parada.

## 0.8.3 · Avisos de actualización

- RIFT se sigue actualizando solo y ahora **avisa al terminar**: la primera vez que se abre la versión nueva, dice a cuál se ha actualizado.
- El aviso de que hay una versión lista ya no se pierde. Si RIFT está minimizado, detrás de otra ventana, a pantalla completa o en una partida, espera a que vuelvas.

## 0.8.2 · A los hercios de tu monitor

### Fluidez

- **Las animaciones siguen el refresco real del monitor** en el que está la ventana, sea de 60, 144, 165, 240 Hz u otro. Con varios monitores se usa el de la ventana.
- **Cambiar de tema es unas tres veces más fluido.** A 2560×1392 y 165 Hz se ven unos 44 fotogramas donde antes había entre 11 y 15.
- Los paneles empiezan a moverse cuando ya están dibujados, así que no se saltan el principio.
- Con la misma distribución solo se dibuja lo que cambia, también en el inicio.

### Rendimiento

- **La primera página se abre antes.** Al pasar el ratón por un acceso o empezar a escribir, el motor web se prepara sin bloquear la ventana. La pausa al abrirla baja de unos 690 ms a unos 55 ms. Si no se abre ninguna página en un minuto, el motor se apaga.

## 0.8.1 · Menos trabajo y más estabilidad

### Rendimiento

- **La barra solo dibuja lo que cambia.** Al pasar de una página a otra, el tiempo dedicado a dibujar baja de unos 86 ms a cerca de 8 ms en el equipo de prueba.
- Los avisos seguidos de una página, como un título que parpadea, se dibujan juntos.
- El historial y los títulos se guardan cada pocos segundos, no en cada paso.
- Los fondos se generan entre un 10 y un 30 % más rápido.

### Estabilidad

- Abrir RIFT por segunda vez enseña la ventana que ya está abierta. Antes había dos a la vez y podían pisarse los ajustes.
- Un corte de luz mientras se guarda ya no deja los ajustes a medias. Si el archivo está dañado, se aparta como `state-roto.json` en lugar de perderse.
- Si RIFT se cierra por un fallo propio, deja el motivo en `errores.txt`, dentro de su carpeta de datos. No se envía a nadie.

### Aspecto

- GitHub muestra su icono real.

## 0.8.0 · Fondos vivos, cristal y pantalla completa

### Novedades

- **Cuatro temas nuevos:** Synth, Aurora, Dune y Rose, con vista previa de cada uno.
- **Siete fondos dibujados por RIFT** (Aura, Aurora, Neón, Dunas, Nebulosa, Ciudad y Relieve) que toman el color elegido. No son imágenes: apenas añaden peso al ejecutable.
- **Cristal esmerilado** en la barra, los accesos y los paneles del inicio.
- **Animaciones** al pasar el ratón, cambiar de pestaña, de fondo o de panel. Se desactivan en modo Gaming o si Windows pide menos movimiento, y en reposo no gastan procesador.
- **Indicador de RAM y CPU** con medidores circulares e iconos propios, y un mando en el modo Gaming.
- **Más fluidez:** los fondos se preparan en segundo plano y las animaciones siguen el refresco del monitor. Cada fotograma al abrir un panel pasa de unos 23 ms a cerca de 1 ms en el equipo de prueba.
- **Ajustes** rediseñados: secciones con iconos, una explicación corta en cada opción y valores a la vista.
- **Atajos:** F11, Ctrl + 1 a 9 y Ctrl + Mayús + Tab. El botón central del ratón cierra pestañas y abre los accesos en otra.

### Correcciones

- El vídeo a pantalla completa ocupa todo el monitor. Antes solo llenaba la pestaña.
- Las ventanas que abre una página siguen conectadas con ella, como necesitan muchos inicios de sesión y pagos.
- Los formularios que abren otra pestaña ya no pierden sus datos.
- Una página que se cierra sola cierra también su pestaña, en lugar de dejarla en negro.
- Si el motor web se cierra por un error, RIFT vuelve a cargar la página.
- Si la imagen de fondo ya no existe, se usa la del tema en lugar de un fondo negro. Si está dañada, un fondo dibujado.

## 0.7.0 · Uso diario, idiomas y nuevo aspecto

### Novedades

- **Actualización automática:** RIFT consulta GitHub una vez al día, descarga la versión nueva, comprueba su huella SHA-256 y la usa al volver a abrirlo. Nunca durante una partida. Se desactiva en Ajustes → Actualizar solo. La 0.6 no la incluye: ese salto se hace a mano.
- **Pestaña privada** (Ctrl + Mayús + N): no guarda historial, cookies ni sesiones. Los enlaces que abre también son privados.
- **Reabrir pestaña cerrada** (Ctrl + Mayús + T), hasta 25 por sesión.
- **Buscador a elegir:** DuckDuckGo, Google, Bing, Brave Search, Ecosia o Qwant.
- **Importar favoritos** de Chrome, Edge, Brave, Vivaldi y Opera. Los favoritos y el historial se muestran por su título.
- **Navegador predeterminado:** RIFT se registra en Windows y los enlaces de otros programas se abren en la ventana que ya esté abierta.
- **Indicador de RAM y CPU** rediseñado, con barras y un color que avisa si el consumo sube.
- **Sugerencias rehechas:** un único panel redondeado bajo el buscador, con iconos, títulos y la coincidencia resaltada. Se elige con las flechas, Intro o el ratón. Incluye pestañas abiertas, favoritos, historial y búsquedas anteriores. Dentro de una web ya no empuja la página. Solo aparece con RIFT activo.
- **Panel de descargas** (Ctrl + J): progreso, cancelar, reintentar, abrir el archivo o su carpeta. El icono de la barra muestra el avance. La lista dura hasta cerrar RIFT; los archivos se conservan.
- **Diez idiomas:** español, inglés, portugués, francés, alemán, italiano, catalán, polaco, ruso y chino simplificado. RIFT sigue el de Windows y se cambia al momento en Ajustes → Aspecto → Idioma. Al reiniciar, también se pide ese idioma a las webs.
- **Traducir esta página**, en el menú del botón derecho, al idioma de RIFT. Abre la versión de Google Traductor en otra pestaña. La dirección solo se envía a Google al elegir la opción. No funciona en páginas que requieren tu sesión.
- **Bloqueador ampliado:** de 36 a más de 250 dominios de anuncios, seguimiento y ventanas emergentes. Retira huecos de anuncios habituales y bloquea ventanas que se abren sin un clic. Puedes añadir dominios en Ajustes → Mis dominios bloqueados. No elimina los anuncios de vídeo de YouTube.
- **Aspecto:** accesos translúcidos, pestaña activa con marca de color, paneles con iconos y tarjetas, temas con muestra, siete colores de acento, gráficas con relleno, etiquetas de ayuda y avisos dentro de la ventana.
- **Accesos del inicio editables:** hasta ocho. Se añaden con el botón Añadir o con clic derecho en una pestaña; con clic derecho en el acceso se mueven, renombran o quitan. En ventanas pequeñas solo se ven los que caben.
- **Menú del botón derecho oscuro** en las webs, con las mismas opciones. La ventana flotante conserva el de Edge.
- **Preguntas y avisos con el estilo de RIFT** en lugar de las ventanas de Windows.
- Las pestañas fijadas de Twitch, Steam, YouTube y Discord muestran su icono sin cargar la página.

### Correcciones

- Windows podía dibujar un marco gris clásico alrededor de la ventana.
- Una pestaña con una descarga en curso ya no se suspende. RIFT avisa antes de cerrarla.
- Los enlaces que solo descargan ya no dejan una pestaña en blanco.
- Al cerrar una pestaña abierta desde un enlace se vuelve a la original.
- Borrar el historial borra también los títulos guardados para las sugerencias, salvo los de favoritos.
- RIFT pasa a tener licencia MIT.
- El ejecutable incluye el autor y la versión en sus propiedades.

## 0.6.0 · Hibernación, Vault, Ghost y Boost

### Novedades

- **Hibernar** descarga de la memoria las pestañas inactivas y las conserva en la barra. Quedan excluidas las protegidas, las que suenan y las que tienen descargas en curso. Es manual de forma predeterminada, con temporizador opcional de 30 o 60 minutos.
- **RIFT Boost** activa Gaming, hiberna y minimiza con un botón.
- **RIFT Vault** guarda grupos de pestañas en disco. Solo cierra las páginas cuando el grupo ya está guardado.
- **RIFT Ghost** hace translúcida la ventana flotante y deja pasar los clics. Solo se activa si el atajo para salir, Ctrl + Alt + G, está libre. Ctrl + Alt + P pausa el vídeo desde otras aplicaciones. La rueda sobre la barra del vídeo flotante cambia su opacidad.
- **YouTube Ultra Eco**, opcional, quita animaciones y previsualizaciones e intenta limitar la calidad a 720p, o a 480p en la ventana flotante.
- **Pestañas fijadas:** hasta ocho, con clic derecho. Se conservan al cerrar RIFT, no se cierran por error y muestran el icono del sitio o su inicial.
- **Línea de carga** bajo la barra de direcciones.
- **Color de acento** a elegir. Los tonos muy oscuros se aclaran para que el texto se lea.
- **Panel de ajustes** lateral por secciones, con interruptores, en lugar del menú desplegable.
- Bordes suavizados en pestañas, botones, campos e interruptores. Esquinas más redondas y sin contorno gris en los accesos del inicio. En Windows 11, las ventanas tienen esquinas redondeadas y no muestran el filo del sistema.
- Los iconos oscuros, como el de GitHub, llevan un fondo claro para distinguirse en la barra.
- Las páginas empiezan a cargar sobre el color del tema en lugar de blanco. Una web de fondo blanco se sigue viendo blanca en cuanto se dibuja.
- **Vídeo flotante:** se arrastra desde cualquier punto del vídeo, sin pausarlo. Ya no se pega a los bordes del monitor.
- **Interfaz más fluida:** solo se redibuja la zona que cambia y el fondo del inicio se escala una vez por tamaño. En la prueba local, pasar el ratón por los accesos del inicio bajó de unos 84 ms a menos de 1 ms por dibujo.
- Recuperación de pestañas tras un cierre inesperado y restauración opcional al abrir. Las páginas se cargan al seleccionarlas.

### Correcciones y rendimiento

- La interfaz se adapta mientras se estira la ventana. Antes esperaba a soltar el borde.
- Las acciones se atienden al momento, sin esperar al siguiente evento de Windows.
- Flotar un vídeo ya no despierta la pestaña vecina si está hibernada.
- La ventana flotante recuerda posición, tamaño y opacidad. Si su monitor ya no está conectado, vuelve a la posición inicial.
- Con RIFT minimizado, el monitor toma muestras cada 15 segundos en lugar de cada 5. La detección de juegos puede tardar ese tiempo.
- La calidad se vuelve a aplicar cuando YouTube cambia de vídeo o termina un anuncio, sin consultas periódicas.
- En modo Ghost se detiene la consulta periódica del ratón.

### Comprobaciones

Catorce pruebas unitarias y una prueba de integración con WebView2. En ventana real se comprobó la recuperación de pestañas, la hibernación, el paso de clics en Ghost, el límite de calidad (720p en la pestaña, 360p flotando un vídeo que no ofrecía 480p), las pestañas fijadas, la línea de carga, el panel de ajustes, el arrastre del vídeo flotante y el cambio de tamaño de la ventana. La tabla se midió antes de los últimos cambios visuales y de fluidez.

Una medición por versión, mismo equipo, perfiles nuevos y las mismas cuatro páginas. Memoria privada de RIFT y WebView2:

| Situación | 0.5 | 0.6 |
| --- | ---: | ---: |
| Cuatro páginas abiertas | 176 MiB | 183 MiB |
| Tras «Suspender» (0.5) u «Hibernar» (0.6) | 276 MiB | 154 MiB |
| Después, minimizado | 120 MiB | 38 MiB |
| CPU minimizado, 10 segundos | 0,17 % | 0,06 % |

El ahorro procede de hibernar. Con las mismas páginas activas, el consumo es similar. Son muestras breves y pueden variar. No se ha medido el impacto en FPS.

## 0.5.0 · Temas, rendimiento y reproductor compacto

### Interfaz e inicio

- Nueva barra sin título de Windows, controles integrados, pestañas redondeadas, favicons, indicador de audio y menús oscuros dibujados por RIFT.
- Logotipo vectorial, accesos a Discord, YouTube, Twitch y Steam con iconos de sus sitios, reloj y fecha opcionales.
- Cuatro temas seleccionables en Personalizar. Se admiten fondos locales PNG, JPG y BMP, también en 4K. Los fondos incluidos son de menor resolución.
- Sugerencias locales en ambos campos de búsqueda. El botón de inicio permite conservar la página anterior en otra pestaña.

### Vídeo y rendimiento

- Minirreproductor sin barra del sistema, con controles de reproducción, volumen, fijación y pantalla completa. La barra se oculta automáticamente. Las esquinas redondeadas dependen del soporte de Windows.
- Arrastra la parte central de la barra para mover el vídeo y acoplarlo a los bordes del monitor. Un doble clic en el centro permite ampliar y restaurar.
- Panel lateral con gráficas de CPU y RAM, estado de las pestañas, Gaming y suspensión manual de páginas inactivas.
- Se evita reconstruir toda la interfaz al actualizar las gráficas. No se añade otro motor para el inicio o los ajustes.

### Correcciones y ajustes

- Las cajas de búsqueda vacías vuelven a mostrar el texto de ayuda. Las sugerencias dejan espacio para escribir y se cierran con Esc.
- El botón de inicio conserva la web que estabas viendo y abre una nueva pestaña.
- Al cambiar de tamaño, el vídeo ocupa el área disponible sin deformarse. La barra flotante se adapta a ventanas estrechas y recupera su tamaño al salir de pantalla completa.
- Las gráficas y el reloj actualizan las zonas que han cambiado. Los botones de la ventana se integran en la barra de pestañas.

[Ver las siete capturas de RIFT 0.5](docs/galeria.md)

### Comprobaciones

Siete pruebas unitarias y una prueba de integración local con WebView2. Se han comprobado los cuatro temas, la carga de los cuatro iconos, la presencia de las gráficas, el acoplamiento, el doble clic, la ocultación de los controles y el cambio de tamaño del vídeo. Se revisó la reproducción real en una ventana flotante. No se ha medido el impacto en FPS ni se garantiza una reducción de memoria respecto a la versión 0.4.

## 0.4.0 · Vídeo flotante para YouTube

### Novedades

- **Flotar** separa la vista activa de YouTube sin abrir otra copia del vídeo. La ventana queda fijada por defecto. Se puede mover, redimensionar, desfijar y devolver a la pestaña.
- El minirreproductor queda fuera de la suspensión de pestañas. Al minimizar la ventana principal, el vídeo puede seguir reproduciéndose.
- **YouTube Eco** oculta el fondo ambiental, las recomendaciones y los comentarios. El ajuste es reversible. No fuerza una calidad ni un códec.

### Correcciones y rendimiento

- Se corrigió una pantalla negra detectada al separar el vídeo. El elemento de vídeo heredaba una altura de cero. Ahora se ajusta al área visible y mantiene su proporción.
- La vista responde directamente al evento de tamaño de Windows durante el arrastre. Se omiten medidas repetidas y se desactivan las transiciones de tamaño del reproductor flotante. Los controles se adaptan al ancho, con un mínimo de ventana de 200 × 166 píxeles de Windows.
- Se sustituyó la consulta del ratón cada 100 ms por una notificación de Windows cuando el puntero sale del área.
- El monitor evita reconstruir toda la interfaz en cada muestra. Se omiten actualizaciones de títulos idénticos y se procesan solo los caracteres útiles de cada nombre de proceso.
- El inicio evita cargar el fondo de montaña al separar el vídeo de la última pestaña.
- Ctrl + W en el reproductor flotante devuelve el vídeo al navegador.

### Verificación y límites

Se ejecutaron seis pruebas unitarias y una prueba de integración local con WebView2. Se comprobó el traslado de la vista, el estado superior de la ventana, el ajuste en 240 × 200, 860 × 535 y 480 × 334, y el regreso a RIFT.

En pruebas manuales con [un vídeo silencioso de Josu Relax](https://www.youtube.com/watch?v=PR4rPb_MTOs) se observó imagen en el minirreproductor y avance del vídeo al regresar a la pestaña. Las mediciones usaron perfiles temporales. YouTube varió la resolución automáticamente y se observaron fotogramas perdidos durante el arranque. Las muestras breves no demuestran una reducción sostenida de CPU o RAM. Las cifras de la portada de YouTube en el README corresponden a otra prueba sin reproducción.

## 0.3.0 · Interfaz y gestión de recursos

- Interfaz nativa con iconos de navegación, buscador y accesos rápidos.
- Monitor de memoria privada y CPU, detección de juegos y suspensión de pestañas.
- Favoritos, historial, descargas y filtro básico de dominios.
