<p align="center">
  <img src="assets/blog-rust.png" width="72" alt="">
</p>

<h1 align="center">Blog-Rust</h1>

<p align="center">
  <strong>Un bloc de notas basado en Windows pero reconstruido en Rust.</strong><br>
  Organiza tus apuntes en pestañas, busca en todas a la vez y retoma tus borradores al volver.
</p>

<p align="center">
  <a href="#instalación-en-windows"><strong>Descargar e instalar</strong></a> &nbsp; · &nbsp;
  <a href="#primeros-pasos">Primeros pasos</a> &nbsp; · &nbsp;
  <a href="docs/Guia-de-desarrollo.md#atajos-de-teclado">Atajos</a> &nbsp; · &nbsp;
  <a href="#rendimiento">Rendimiento</a> &nbsp; · &nbsp;
  <a href="docs/Guia-de-desarrollo.md#compilar">Compilación</a>
</p>

<p align="center">
  <a href="assets/blog-rust-tema-oscuro.png">
    <img src="assets/blog-rust-tema-oscuro.png" width="860" alt="Cuaderno de proyecto en tema oscuro con títulos, cursiva, una lista y tres pestañas abiertas">
  </a>
</p>

<table>
  <tr>
    <td width="50%" valign="top">
      <a href="assets/blog-rust-busqueda.png"><img src="assets/blog-rust-busqueda.png" alt="Búsqueda de la palabra borrador en tema claro con cuatro resultados entre las pestañas"></a>
      <br><br>
      <strong>Búsqueda entre pestañas</strong>
      <p>Pulsa <kbd>Ctrl</kbd> + <kbd>Mayús</kbd> + <kbd>F</kbd> para encontrar una frase aunque hayas olvidado en qué nota la escribiste.</p>
    </td>
    <td width="50%" valign="top">
      <a href="assets/blog-rust-modo-codigo.png"><img src="assets/blog-rust-modo-codigo.png" alt="Archivo resumen.rs en modo Código con líneas numeradas, guías de sangría y sintaxis de Rust resaltada"></a>
      <br><br>
      <strong>Modo Código</strong>
      <p>Abre un archivo <code>.rs</code> o <code>.py</code> junto a tus notas. El editor reconoce el lenguaje y activa el resaltado, la numeración y la sangría automática.</p>
    </td>
  </tr>
</table>

## Instalación en Windows

**Windows 10 y 11 de 64 bits** · Versión beta portátil

1. [**Descarga Blog-Rust.exe**](https://github.com/RunkaSK/Blog-Rust/releases/download/v0.1.0-beta/Blog-Rust.exe).
2. Abre la carpeta **Descargas** y mueve `Blog-Rust.exe` a donde quieras conservarlo, por ejemplo, al **Escritorio**.
3. Haz doble clic en **Blog-Rust.exe**. El editor se abre directamente y ya puedes escribir.

Para volver a usarlo, abre el mismo archivo. Si quieres tenerlo siempre a mano, haz clic derecho en el ejecutable y elige **Anclar a Inicio**.

**¿No empieza la descarga?** Inicia sesión en GitHub con una cuenta que tenga acceso al repositorio. Abre la [página de la beta](https://github.com/RunkaSK/Blog-Rust/releases/tag/v0.1.0-beta) y, en **Assets**, selecciona **Blog-Rust.exe**. Los archivos *Source code* contienen el código fuente.

## Primeros pasos

1. **Crea una nota** con <kbd>Ctrl</kbd> + <kbd>N</kbd> o arrastra uno o varios archivos desde el Explorador.
2. **Dale formato** con títulos, listas y negritas. Al guardar con <kbd>Ctrl</kbd> + <kbd>S</kbd>, el archivo `.txt` conserva el texto plano. [Los estilos se guardan en el equipo](docs/Guia-de-desarrollo.md#formato-y-archivos-de-texto).
3. **Organiza tus pestañas** arrastrándolas. Haz clic derecho para fijar una nota o duplicarla en un borrador.
4. **Recupera una versión anterior** desde **Archivo → Historial de borradores**. Puedes revisarla en otra pestaña antes de decidir qué guardar.

[Guía de uso](docs/Guia-de-desarrollo.md) · [Lenguajes y ajustes del modo Código](docs/Guia-de-desarrollo.md#modo-código) · [Sesión y recuperación](docs/Guia-de-desarrollo.md#sesión-y-recuperación)

## Rendimiento

En las pruebas con archivos de 10 MiB, Blog-Rust usó menos memoria y tardó más en abrir el documento que el Bloc de notas de Windows.

| Medición | Blog-Rust | Bloc de notas de Windows |
| :--- | ---: | ---: |
| Apertura de 4 KiB | **87 ms** | 437 ms |
| Apertura de 5 MiB | **515 ms** | 621 ms |
| Apertura de 10 MiB | 934 ms | **683 ms** |
| RAM residente con 10 MiB abiertos | **70,7 MiB** | 185,7 MiB |
| Salto del cursor en 10 MiB | **4,14 ms** | 11,44 ms |

Medianas en Windows 11 con un Intel Core i5-11400F. Se hicieron diez rondas por editor para 4 KiB y 10 MiB, y tres para 5 MiB.

[Ver la metodología, los datos originales y las pruebas de hasta 100 MiB](docs/Comparativa-Beta-GitHub.md)
