# ADR 0001: Framework de interfaz

- Estado: aceptada
- Fecha: 2026-12-16
- Fuentes revisadas: 2026-12-15

## Contexto

Jack45 tiene que ser una app de escritorio nativa. No puede usar navegador,
WebView, Electron, Tauri ni HTML/CSS para su interfaz. El brief prefiere Iced
y acepta Slint. Antes de decidir, se construyó la misma prueba de concepto
(PoC) en ambos frameworks y se midió.

Versiones evaluadas:

| | Iced | Slint |
| --- | --- | --- |
| Versión | 0.14.0 (2025-12-07) | 1.19.1 (2026-11-24) |
| Licencia | MIT | GPL-3.0, Royalty-free 2.0 (exige mostrar el widget AboutSlint o un badge) o comercial |
| MSRV | 1.88 | 1.95 |
| Renderers | wgpu (GPU) y tiny-skia (software), elegibles con `ICED_BACKEND` | femtovg (OpenGL), Skia y software |
| Accesibilidad | Sin AccessKit en 0.14: no expone árbol a lectores de pantalla | AccessKit incluido |
| Dependencias de sistema (Linux) | Ninguna para compilar | libfontconfig (o `RUST_FONTCONFIG_DLOPEN=1` más la feature `fontconfig-dlopen` de fontique) |

Fuentes:

- https://github.com/iced-rs/iced (CHANGELOG 0.14.0, `Cargo.toml`)
- https://github.com/slint-ui/slint (CHANGELOG 1.19.1, `LICENSE.md`)
- https://slint.dev/terms-and-conditions (Royalty-free License 2.0)

## Prueba de concepto

Las dos PoC (`poc/ui-iced`, `poc/ui-slint`) muestran lo mismo:

- las tres zonas de Jack45 con la barra de reproducción;
- una lista de 10 000 filas;
- el loader con los keyframes de `docs/loader-reference.html`, que se activa con `POC_LOADER=1`.

Para medir se usó `poc/measure.sh`:

- **Arranque:** tiempo desde el lanzamiento hasta que la ventana se mapea, medido con `scripts/xlaunch.py` (escucha `MapNotify`). Se toma la mediana de 5 lanzamientos después de uno de calentamiento. Ver la nota (3).
- **RSS y PSS en reposo:** se leen 5 s después de abrir la ventana.
- **CPU en reposo:** promedio durante 20 s.
- **CPU de scroll:** 300 clics de rueda, uno cada 16 ms.
- **CPU del loader:** promedio durante 10 s.

Entorno de medición:

- Ubuntu 24.04, 4 núcleos y 6,7 GB de RAM.
- Xvfb 1600x1000, ventana de 1280x800.
- Sin GPU: wgpu usa lavapipe (Vulkan por software).
- Binarios release con `lto = "thin"`, `codegen-units = 1` y `strip`.

Resultados (`docs/adr/evidence/0001-poc-results.csv`; arranque en `0001-poc-startup-xlaunch.csv`):

| Variante | Arranque | RSS reposo | PSS reposo | CPU reposo | CPU scroll | CPU loader |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| iced + wgpu (lavapipe) | 974 ms | 163,7 MB | 136,8 MB | 0,05 % | 303,8 % | 311,7 % |
| iced + tiny-skia | 424 ms | 23,8 MB | 18,4 MB | 0,05 % | 96,0 % | 69,1 % (1) |
| iced + tiny-skia, timer 16 ms | — (3) | 24,1 MB | 18,6 MB | 0,05 % | 95,6 % | 36,3 % |
| slint + femtovg | 1289 ms | 145,0 MB | 115,4 MB | 0,00 % | 189,6 % | 113,5 % |
| slint + software | 664 ms | 27,7 MB | 21,6 MB | 0,00 % | 51,0 % | 5,4 % (2) |

1. Con `window::frames()` y sin vsync en Xvfb, Iced dibuja tantos cuadros como puede. Con un timer de 16 ms, que es lo que usa la app, el consumo baja a 36,3 %.
2. Esta cifra no es comparable con las demás. La hoja de cuadros (`evidence/0001-loader-frames.png`) muestra que **el renderer por software de Slint no aplica rotaciones arbitrarias**: el bigote nunca gira. El 5,4 % corresponde a un loader que no anima lo que la marca pide.
3. **Corrección del 2026-12-16.** La primera versión de este ADR medía el arranque con `xdotool search --sync`, que revisa cada 500 ms, y por eso daba escalones de 500 ms (1027, 526, 1528 y 1027 ms). Se volvió a medir con `scripts/xlaunch.py`. El orden de las variantes no cambió. La fila del timer de 16 ms usa el mismo binario y el mismo arranque que la anterior, así que no se repitió. El CSV original conserva la columna antigua.

Tamaño de los binarios release sin símbolos: Iced 16,2 MB y Slint 21,2 MB.

Capturas: `evidence/0001-poc-iced.png` y `evidence/0001-poc-slint.png`.

Las cifras salen de renderizado por software sobre Xvfb. En un escritorio con GPU real, wgpu y femtovg cambian mucho. No se publican como cifras de producto.

## Decisión

Se usa **Iced 0.14 con tiny-skia (software) como renderer por defecto**. wgpu queda disponible con la feature `wgpu` del crate `jack45-app`, y con ambos compilados se elige con `ICED_BACKEND=wgpu`.

Motivos, en orden:

1. **Fidelidad del loader.** Iced rota el bigote y el sombrero según los keyframes de la marca. El renderer por software de Slint no lo hace.
2. **Memoria.** Con tiny-skia, Iced queda en 24 MB de RSS en reposo, que es la mejor cifra medida y deja margen para la meta de menos de 100 MB.
3. **Arranque.** 424 ms, el más rápido de las variantes medidas.
4. **Licencia.** MIT es compatible con la licencia futura MIT/Apache-2.0 de Jack45, sin badge obligatorio ni GPL.
5. **Compilación.** No necesita pkg-config ni fontconfig, así que se compila en máquinas sin herramientas de sistema.
6. **Preferencia del brief.**

## Consecuencias y contrapartidas

- **Accesibilidad.** Iced 0.14 no expone la interfaz a lectores de pantalla. Para compensar en parte, Jack45 ofrece:
  - atajos de teclado para toda la reproducción y la navegación;
  - tooltips en todos los íconos;
  - estados que no dependen solo del color (bordes, íconos, texto);
  - contraste de al menos 4,5:1.

  Es la principal deuda de esta decisión. Se revisará cuando Iced integre AccessKit (ver `docs/roadmap.md`).
- **CPU de scroll.** Al desplazarse, tiny-skia gastó más CPU (96 %) que el renderer por software de Slint (51 %). Las listas de Jack45 están virtualizadas, así que el costo no crece con el largo de la lista.
- **API.** La API de Iced cambia entre versiones menores. La versión queda fijada en 0.14 y la UI vive aislada en `jack45-ui` y `jack45-app`.
- **Canvas.** El loader se dibuja con `canvas` a partir de los trazados SVG originales, interpretados por `jack45-ui/src/svg_path.rs`. Para que el trazo sea igual en wgpu y tiny-skia, se escalan las coordenadas y no el marco.
