# Cambios de RIFT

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
