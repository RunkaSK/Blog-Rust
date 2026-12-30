[← Blog-Rust](../README.md)

# Guía de uso y compilación

[Notas](#notas-y-pestañas) · [Formato](#formato-y-archivos-de-texto) · [Modo Código](#modo-código) · [Recuperación](#sesión-y-recuperación) · [Atajos](#atajos-de-teclado) · [Compilar](#compilar)

Blog-Rust funciona en Windows 10 y 11. Para empezar, abre el ejecutable o pásale una o varias rutas de archivo al iniciarlo.

Cada archivo se abre en una pestaña de la misma ventana. Puedes seleccionar varios archivos en el cuadro **Abrir** o pasar varias rutas al ejecutable. Si abres un archivo que ya tiene pestaña, Blog-Rust la selecciona y conserva su contenido. Un asterisco indica cambios pendientes. Podrás guardarlos antes de cerrar.

## Notas y pestañas

Arrastra archivos desde el Explorador al área de escritura. **Archivo → Archivos recientes** muestra los últimos 12 archivos. Blog-Rust recuerda el cursor de hasta 100 documentos. Pulsa **+** para abrir una pestaña y **×** para cerrarla. Cuando las pestañas no caben, usa las flechas junto a **+**.

Arrastra las pestañas para ordenarlas. Haz clic derecho en una para fijarla a la izquierda, duplicarla en un borrador, copiar la ruta, abrir su carpeta, reabrir la última que cerraste o cerrar en grupo. Las pestañas fijadas quedan protegidas del cierre en grupo. Con **Ctrl+Mayús+T** puedes reabrir hasta 12 pestañas cerradas durante la sesión. Las que tienen ruta se vuelven a leer del disco. Los borradores sin nombre de menos de 4 MB se conservan temporalmente en memoria.

En **Archivo** puedes guardar, guardar como, guardar todo e imprimir. Si el archivo cambió desde que se abrió, se pide confirmación antes de sobrescribirlo. El mismo aviso protege los archivos recuperados desde borradores. En **Editar** puedes buscar en varias pestañas, distinguir mayúsculas, limitar la búsqueda a palabras completas y reemplazar en la pestaña activa. El recuento muestra hasta 10 000 coincidencias.

En **Formato** puedes cambiar la fuente, el tamaño, el ajuste de línea y el zoom. El formato solo cambia la vista. La barra inferior indica línea y columna, caracteres, palabras, zoom y estado de guardado. Si seleccionas texto, el recuento se refiere a la selección. El engranaje abre los ajustes. Pulsa el mismo botón o Esc para volver al documento.

## Formato y archivos de texto

La barra de texto normal aplica títulos, listas, negrita (Ctrl+B), cursiva (Ctrl+I) y tachado (Ctrl+Mayús+X) directamente en la vista. Selecciona el texto y pulsa el botón. El botón **Quitar formato** elimina los estilos de la selección. La tabla inserta columnas separadas por tabulaciones. Ctrl+K permite insertar una URL y Ctrl+clic abre direcciones web detectadas. La detección automática de enlaces está desactivada al cargar archivos de 512 KiB o más para reducir el trabajo inicial.

El archivo sigue siendo texto plano. Al usar la barra de estilos, Blog-Rust guarda una copia RTF local con el contenido y el formato en %LOCALAPPDATA%\Blog-Rust\Estilos. Se recupera al abrir la misma ruta si el contenido coincide. Los estilos no viajan con el TXT y pueden perderse al moverlo, duplicarlo, imprimirlo como texto o restaurar una versión del historial. Si eliminas el TXT, la copia local puede seguir en el equipo. Para borrar todas las copias de formato, cierra la aplicación y elimina el contenido de esa carpeta. Esto quita los estilos locales de todos los documentos.

## Modo Código

En **Formato → Modo de edición** puedes elegir cómo se muestra la pestaña activa.

- **Automático** identifica el lenguaje por la extensión del archivo. Reconoce Rust, Python, JavaScript, HTML, CSS, JSON, SQL, C, C++, PowerShell, XML, TOML y Markdown.
- **Texto normal** vuelve a la vista de notas y conserva el contenido y la extensión. También puedes seleccionarlo desde **Código** o pulsando el lenguaje en la barra inferior.
- **Lenguaje específico** permite elegir el resaltado para un borrador o un archivo con otra extensión.

En **Código** puedes configurar los números de línea, la línea activa, los colores, la sangría, las guías, el cierre automático, las parejas de delimitadores, la fuente, el tamaño y el ajuste de línea. La barra inferior muestra el lenguaje, la sangría y la codificación.

El resaltado usa reglas sencillas por línea. Puede ser impreciso con comentarios multilínea, cadenas complejas o texto con varios lenguajes. Las líneas de más de 32 000 unidades UTF-16 se muestran sin coloreado. Este editor de texto no compila ni ejecuta los archivos.

## Sesión y recuperación

Al cerrar la ventana, Blog-Rust recuerda el tamaño, la posición, el estado maximizado, el orden, el modo de cada pestaña y el cursor. Al volver se abren los archivos y borradores pendientes. Desactiva **Recordar pestañas** para decidir qué guardar al salir. Al cerrar una pestaña individual con cambios puedes guardar, descartar o cancelar.

La recuperación automática guarda los cambios localmente en %LOCALAPPDATA%\Blog-Rust cada dos segundos por defecto. Tras un cierre inesperado se ofrece recuperar la sesión. Los cambios más recientes pueden perderse si se interrumpe el programa antes del siguiente guardado. Para escribir en el archivo original usa **Guardar**.

**Archivo → Historial de borradores** conserva versiones locales, incluidas las anteriores a una sobrescritura. Se archiva el primer borrador y como máximo una versión automática cada cinco minutos por documento durante la edición. Por defecto se conservan 20 versiones por documento con un límite conjunto de 100 MB. Elige una versión para previsualizar, restaurar en una pestaña independiente o eliminar. **Borrar historial** conserva las pestañas y los borradores de la sesión actual.

## Atajos de teclado

| Acción | Atajo |
| --- | --- |
| Reabrir pestaña | Ctrl+Mayús+T |
| Buscar en pestañas | Ctrl+Mayús+F |
| Ir a línea | Ctrl+G |
| Fecha y hora | F5 |
| Comentar o descomentar | Ctrl+/ |
| Duplicar línea | Ctrl+D |
| Mover líneas | Alt+↑ o Alt+↓ |
| Nueva pestaña | `Ctrl+N` o `Ctrl+T` |
| Abrir | `Ctrl+O` |
| Guardar | `Ctrl+S` |
| Guardar como | `Ctrl+Mayús+S` |
| Guardar todo | `Ctrl+Alt+S` |
| Imprimir | `Ctrl+P` |
| Cerrar pestaña | `Ctrl+W` |
| Pestaña siguiente o anterior | `Ctrl+Tab` o `Ctrl+Mayús+Tab` |
| Seleccionar todo | `Ctrl+A` |
| Deshacer | `Ctrl+Z` |
| Rehacer | `Ctrl+Y` o `Ctrl+Mayús+Z` |
| Buscar o reemplazar | `Ctrl+F` o `Ctrl+H` |
| Coincidencia siguiente o anterior | `F3` o `Mayús+F3` |
| Cerrar la búsqueda | `Esc` |
| Ajustar el zoom | `Ctrl` y rueda del ratón, o `Ctrl` y las teclas `+` o `-` |
| Restablecer el zoom | `Ctrl+0` |
| Cortar, copiar y pegar | `Ctrl+X`, `Ctrl+C`, `Ctrl+V` |

## Codificación y saltos de línea

Los archivos nuevos se guardan en UTF-8 con saltos de línea de Windows. El editor también abre archivos UTF-8 con BOM, UTF-16 con BOM y Windows-1252. Al editar un archivo, usa el estilo del primer salto de línea. Si añades un carácter que Windows-1252 no puede representar, guarda el texto en UTF-8.

## Compilar

Necesitas Rust con Cargo y un enlazador para Windows x64. El editor usa la API de Windows y prescinde de dependencias externas de Cargo.

Desde la carpeta que contiene `Cargo.toml`, ejecuta las pruebas y compila la versión optimizada.

```powershell
cargo test --offline
cargo build --release --offline
```

Cargo usa el nombre del paquete, `bloc-claro`, para generar el ejecutable. Si quieres incluir el icono de Blog-Rust, ejecuta este paso opcional con Python 3 antes de abrir el editor.

```powershell
python embed_icon.py target\release\bloc-claro.exe
```

Para iniciar Blog-Rust desde PowerShell, ejecuta

```powershell
.\target\release\bloc-claro.exe
```
