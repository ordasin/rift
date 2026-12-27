# Cambios de RIFT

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
