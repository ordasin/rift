# RIFT 0.3 para Windows

Ejecuta RIFT-0.3.exe con Microsoft Edge WebView2 instalado. La primera página usa Win32 y GDI+. WebView2 se inicia al abrir una web. La búsqueda usa DuckDuckGo. El perfil se guarda en %LOCALAPPDATA%\Rift\0.2 y se comparte con RIFT 0.2. Cierra la versión anterior antes de abrir esta.

## Gaming y consumo

Cada 5 segundos se estima la RAM física privada de RIFT y los procesos de WebView2 que dependen de él. Si el sistema no proporciona esa cifra, la barra muestra el total de los conjuntos de trabajo. En el menú ☰ aparece también la suma, que puede incluir páginas de memoria compartidas varias veces. No se incluye la memoria dedicada de la GPU. La CPU se calcula respecto a todos los procesadores lógicos. La primera lectura parte de cero. El monitor no mide FPS ni GPU.

Gaming solicita la suspensión de las pestañas ocultas. En modo normal el plazo inicial es de 5 minutos. Si Windows informa de al menos un 85 % de memoria usada, el plazo baja a 30 segundos. Desactivar la suspensión por tiempo también desactiva esa reducción. Gaming se controla por separado. WebView2 puede rechazar la suspensión. Zz indica que la ha confirmado. La memoria liberada depende de cada página. La pestaña visible (salvo al minimizar), las protegidas y las que reproducen audio quedan fuera del intento de suspensión. Pulsa Proteger o ◆ para mantener una llamada o descarga importante.

La detección automática comprueba si hay procesos de juegos conocidos abiertos, incluso minimizados. Incluye CS2, Valorant, Fortnite, GTA V y otros. Añade nombres de ejecutables en minúsculas, uno por línea, a %LOCALAPPDATA%\Rift\0.2\juegos.txt y reinicia RIFT. Al pulsar Auto durante una partida se desactiva la detección hasta volver a activarla en ☰.

## Controles

- Ctrl + L selecciona la dirección. Ctrl + T abre una pestaña. Ctrl + W la cierra. Ctrl + Tab avanza. F5 o Ctrl + R recarga.
- Ctrl + D añade o quita un favorito. Ctrl + B muestra favoritos. Ctrl + H muestra las últimas 200 direcciones únicas. Al pulsar una dirección se abre una pestaña.
- Ctrl + J abre el gestor integrado de WebView2 desde una página web. El botón de inicio reemplaza el contenido de la pestaña actual.
- Ctrl + coma abre ajustes. Elige un color, una imagen de montaña o un fondo negro. Para usar tu propia imagen guarda un PNG en %LOCALAPPDATA%\Rift\0.2\fondo.png y elige Fondo personalizado.
- El filtro local bloquea solicitudes a una lista fija de dominios y subdominios. Si una web falla, desactívalo en ajustes y recarga.
- Historial y favoritos se guardan en texto claro en state.json. Borrar el historial de RIFT no borra los datos del perfil WebView2. Usa una única instancia para evitar conflictos al guardar.

## Desarrollo

Con Rust estable y las herramientas de compilación MSVC, ejecuta cargo build --release --locked desde esta carpeta. Ejecuta cargo test --release --locked para las pruebas unitarias. El argumento --smoke inicia una prueba con un servidor local efímero y un perfil temporal separado. El código de salida 0 indica éxito y 42 indica que se agotó el tiempo.

## Cambios de rendimiento

La ventana de inicio libera la imagen del fondo al navegar. Las vistas ocultas solicitan el nivel bajo de consumo de WebView2 y las visibles vuelven al normal. Se filtran las solicitudes por dominio antes de enviarlas a Rust. El modo predeterminado solicita que el motor optimice el uso de memoria. Estos ajustes pueden afectar a la fluidez de páginas complejas. El modo normal del motor está disponible con --base únicamente para la prueba de rendimiento automatizada.

Para repetir la medición usa --base o --bench en lanzamientos separados desde una carpeta con permiso de escritura. Cada variante abre la portada de YouTube con un perfil temporal nuevo, toma muestras cada tres segundos y se cierra. Los datos se añaden a base.log o eco.log. No se reproduce un vídeo. La primera fila usa la memoria anterior a la navegación. No uses las cifras de la portada para estimar la reproducción de vídeo. Las pruebas dejan sus perfiles en la carpeta temporal de Windows.
