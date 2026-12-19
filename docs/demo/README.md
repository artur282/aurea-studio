# Demo de Aurea Studio

Video de 60 segundos (grabado con la versión v1.11.0): [`demo.mp4`](demo.mp4). Las capturas de abajo reflejan la interfaz Pressing Room actual, con estilos y paletas de color seleccionables.

[![Biblioteca de Aurea Studio](library.png)](demo.mp4)

## Guion del video

| Tiempo | Pantalla | Qué muestra |
|---|---|---|
| 0–10 s | Library | Biblioteca local con un EPUB y un PDF importados; detalle con conversión y exportación. |
| 10–20 s | Voices | Runtime de Piper instalado por la app, catálogo público y voces descargadas. |
| 20–30 s | Jobs | Historial de trabajos con estado, progreso y voz. |
| 30–40 s | Settings | Apariencia (tema, estilo y paleta), carpetas, voz/velocidad por defecto, caché, idioma y actualizaciones; persistencia en SQLite. |
| 40–50 s | Library | Vuelta al detalle del libro y a los botones de exportación. |
| 50–60 s | Voices | Catálogo de voces como cierre. |

## Reproducir la demo

    cargo run -q -p aurea-studio -- --data-dir /tmp/aurea-demo ui

El video se grabó sobre X11 con `ffmpeg -f x11grab` y se controló con `computer-use-linux`. No usa voz en off ni recursos externos.

## Capturas

- `library.png`: biblioteca y detalle de un libro.
- `settings.png`: pantalla de ajustes.

Las capturas se generan desde los snapshots de `crates/aurea-ui/tests/snapshots`.
