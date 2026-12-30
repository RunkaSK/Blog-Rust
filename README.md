<p align="center">
  <img src="assets/blog-rust.png" width="96" height="96" alt="Icono de Blog-Rust">
</p>

<h1 align="center">Blog-Rust</h1>

<p align="center"><strong>Bloc de notas y editor de código para Windows, escrito en Rust.</strong></p>
<p align="center"><code>BETA PÚBLICA</code> · <code>WINDOWS x64</code> · <code>EXE PORTÁTIL</code></p>
<p align="center">
  <a href="https://github.com/TU-USUARIO/Blog-Rust/releases/tag/v0.1.0-beta"><strong>↓ Descargar beta</strong></a>
  &nbsp;·&nbsp;
  <a href="#rendimiento">Ver rendimiento</a>
</p>

<p align="center">
  <img src="assets/blog-rust-tema-oscuro.png" width="800" alt="Blog-Rust en tema oscuro con una nota, títulos, viñetas y varias pestañas">
</p>

<details>
  <summary>Ver capturas del modo Código y de búsqueda</summary>

  <h3>Modo Código</h3>
  <img src="assets/blog-rust-modo-codigo.png" width="800" alt="Editor de Rust con números de línea y resaltado de sintaxis">

  <h3>Búsqueda entre pestañas</h3>
  <img src="assets/blog-rust-busqueda.png" width="800" alt="Tema claro y búsqueda de borrador con cuatro coincidencias en las pestañas abiertas">
</details>

## Funciones

- **Pestañas** para abrir varios archivos en una ventana, fijarlos y reabrir los que cerraste.
- **Formato visual** con títulos, listas, negrita, cursiva y tachado. Blog-Rust conserva los estilos localmente y guarda los archivos .txt como texto plano.
- **Modo Código** con detección por extensión, números de línea, resaltado de sintaxis y sangría automática.
- **Búsqueda** entre pestañas, temas claro y oscuro y recuperación de borradores.

## Rendimiento

| Prueba | Blog-Rust | Bloc de notas de Windows |
|:---|---:|---:|
| Abrir un archivo de 4 KiB | **87 ms** | 437 ms |
| Abrir un archivo de 5 MiB | **515 ms** | 621 ms |
| Abrir un archivo de 10 MiB | 934 ms | **683 ms** |
| RAM residente con 10 MiB abiertos | **70,7 MiB** | 185,7 MiB |
| Salto del cursor en el mismo archivo de 10 MiB | **4,14 ms** | 11,44 ms |

Medianas en el mismo equipo con Windows 11 y un Intel Core i5-11400F. Se hicieron diez rondas por editor para 4 KiB y 10 MiB, y tres para 5 MiB. La prueba ampliada de 100 MiB midió 10,30 s en Blog-Rust y 3,06 s en el Bloc de notas en una ronda por editor. [Metodología, resultados completos y datos originales](docs/Comparativa-Beta-GitHub.md).

## Empezar

Descarga **Blog-Rust.exe** desde la beta y ábrelo. Usa **+** para crear una pestaña o arrastra un archivo sobre el editor. Para editar un documento como código, abre un archivo con una extensión reconocida, como .rs o .py.


## Desarrollo

[Guía de compilación, atajos y detalles del editor](docs/Guia-de-desarrollo.md).
