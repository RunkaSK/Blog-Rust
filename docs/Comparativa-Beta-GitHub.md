[← Blog-Rust](../README.md) · [Notas de la beta](../RELEASE.md)

# Blog-Rust Beta frente al Bloc de notas de Windows

Windows 11 compilación 26300 · 11th Gen Intel(R) Core(TM) i5-11400F @ 2.60GHz · Bloc de notas 11.2609.11.0

[Apertura y memoria](#apertura-y-memoria) · [Navegación y CPU](#navegación-y-cpu) · [Método](#método) · [Pruebas adicionales](#pruebas-adicionales)

## Apertura y memoria

Los valores son medianas. Los guiones indican que la prueba inicial terminó sin una medición válida. Para 50 y 100 MiB, consulta las [pruebas con espera ampliada](#pruebas-adicionales).

| Archivo | Apertura Blog-Rust (ms) | Apertura Windows (ms) | RAM Blog-Rust (MiB) | RAM Windows (MiB) | Rondas Blog-Rust / Windows |
|---|---:|---:|---:|---:|---:|
| 4 KiB | 87 | 437 | 17,5 | 140,8 | 10 / 10 |
| 1 MiB | 195 | 530 | 22,9 | 146,9 | 3 / 3 |
| 5 MiB | 515 | 621 | 45,2 | 166,7 | 3 / 3 |
| 10 MiB | 934 | 683 | 70,7 | 185,7 | 10 / 10 |
| 25 MiB | 2190 | 1107 | 151,4 | 250,9 | 3 / 3 |
| 50 MiB | — | 1665 | — | 352,3 | 0 / 3 |
| 100 MiB | — | — | — | — | 0 / 0 |
| Python · 6,68 MiB | 659 | 563 | 53,7 | 171,0 | 3 / 3 |
| TXT · 6,91 MiB | 678 | 512 | 57,8 | 172,2 | 3 / 3 |

## Navegación y CPU

| Archivo | Salto Blog-Rust (ms) | Salto Windows (ms) | CPU de 60 saltos Blog-Rust (ms) | CPU de 60 saltos Windows (ms) | P95 apertura Blog-Rust / Windows (ms) |
|---|---:|---:|---:|---:|---:|
| 4 KiB | 2,10 | 4,61 | 117 | 445 | 103 / 506 |
| 1 MiB | 3,11 | 5,14 | 203 | 609 | — / — |
| 5 MiB | 4,24 | 5,95 | 297 | 703 | — / — |
| 10 MiB | 4,14 | 11,44 | 266 | 1117 | 1141 / 757 |
| 25 MiB | 6,40 | 29,23 | 391 | 2109 | — / — |
| 50 MiB | — | 59,48 | — | 3812 | — / — |
| 100 MiB | — | — | — | — | — / — |
| Python · 6,68 MiB | 3,12 | 7,75 | 297 | 688 | — / — |
| TXT · 6,91 MiB | 4,93 | 8,85 | 312 | 1203 | — / — |

**Tamaño del ejecutable** · Blog-Rust 1,26 MiB · Bloc de notas 3,06 MiB.

## Método

- Mismo equipo y mismos archivos en ambos editores. Procesos nuevos, copias temporales, caché de archivos de Windows y orden alternado. Las rondas de calentamiento de 4 KiB y 10 MiB quedaron fuera de las medianas.
- La apertura termina al confirmar la longitud del texto y una respuesta tras colocar el cursor en el inicio. La RAM residente del proceso con el editor se mide 650 ms después. Los datos individuales incluyen memoria privada, pico de RAM y CPU en reposo.
- La navegación mide 60 saltos entre el inicio y cerca del final. Mide respuesta a mensajes y CPU acumulada del proceso. Los percentiles de apertura se publican para las series de diez rondas.
- Blog-Rust se probó con un perfil temporal y detección automática de Python. El Bloc de notas usó sus preferencias instaladas. La comparativa cubre apertura y navegación en una pestaña.
- La prueba funcional de Blog-Rust cubrió edición, guardado, pestañas y recuperación. Quedan por medir de forma comparable búsqueda, guardado, escritura sostenida, recuperación y RAM con muchas pestañas.

SHA-256 de Blog-Rust · ecadcc6f2e5511bef17e22cac12bfdf18435d519a17aafcd931ffb029d9837c8.

[Mediciones individuales](Mediciones-Blog-Rust-vs-Windows.json)

## Ejecuciones con error

- 50 MiB · Blog-Rust · ronda 1. El detalle figura en el JSON.
- 100 MiB · Blog-Rust · ronda 1. El detalle figura en el JSON.
- 100 MiB · Bloc de notas · ronda 1. El detalle figura en el JSON.

## Pruebas adicionales

- Blog-Rust · escritura sintética e inserción verificada en 3 rondas, mediana de 0,580 ms. La prueba alternó inserción y eliminación en un archivo temporal.
- Blog-Rust · RAM residente con 10 pestañas 17,8 MiB, 25 pestañas 18,1 MiB, 50 pestañas 18,6 MiB, 100 pestañas 19,6 MiB.
- Bloc de notas · escritura sintética e inserción verificada en 3 rondas, mediana de 2,720 ms. La prueba alternó inserción y eliminación en un archivo temporal.
- Bloc de notas · sin cifra de pestañas por falta de un recuento verificable con el mismo método.

| Comprobación de carga completa con espera ampliada | Blog-Rust | Windows |
|---|---:|---:|
| 50 MiB | 5674 ms | 1733 ms |
| 100 MiB | 10299 ms | 3055 ms |

Una ejecución por editor y tamaño. Esta prueba mide hasta la confirmación de longitud con un plazo de lectura de 20 segundos.

[Datos de las pruebas adicionales](Mediciones-Edicion-y-Pestanas.json)
