# iced_tiny_skia 0.14.1 con el parche de Jack45

Copia del crate `iced_tiny_skia` 0.14.1 de crates.io: carpeta `tiny_skia` de iced-rs/iced en el commit `0ecf6066`. Es el renderer de software de Iced, el que Jack45 usa por omisión. Licencia MIT (`LICENSE`). El `Cargo.toml` raíz lo usa en lugar del de crates.io con `[patch.crates-io]`.

No es código de Jack45. Conserva el estilo de Iced (`rustfmt.toml`) y queda fuera del workspace, así que no le aplican las reglas de lint de Jack45 (por ejemplo, el aviso por `expect`). Cada cambio lleva el comentario «Parche de Jack45».

## Qué corrige

El renderer repinta solo las zonas que cambiaron entre un cuadro y el siguiente. En 0.14.1, en seis casos esas zonas no cubrían todo lo que se dibujaba. Lo que quedaba fuera seguía en pantalla hasta un repintado completo, por ejemplo al cambiar el tamaño de la ventana.

| # | Caso | Lo que se veía | Dónde |
| --- | --- | --- | --- |
| 1 | Para un texto se usaba la caja que mide el diseño, pero las letras se dibujan alineadas a píxeles enteros y su tinta sale de esa caja. | Puntos sueltos junto a los números de canción de DJ Jack al desplazar. | `layer.rs`: `text_damage` e `ink_margin` (2 px más un cuarto de la línea, que se cuenta hasta 64 px) |
| 2 | Un rectángulo en el borde de una capa suaviza su borde 1 px fuera de ella, y ese píxel no se limpiaba. | La esquina del borde de la fila que suena quedaba repetida al desplazar. | `layer.rs`: `Layer::damage`. Es el commit `d9ea1201` de iced-rs/iced, que no salió en ninguna versión 0.14. Lo mismo se aplica a las capas que cambian, aparecen o desaparecen (`window/compositor.rs`) |
| 3 | Las figuras de un canvas también suavizan 1 px fuera de su caja. | Una raya bajo el aviso del llavero, donde había estado el loader. | `layer.rs`: `Layer::damage` |
| 4 | Al comparar dos grupos de texto, la zona del texto nuevo se calculaba con el desplazamiento del grupo anterior. | Faltaba el título «Jack45» de la pantalla de conexión después del loader. | `layer.rs`: `Layer::damage` |
| 5 | Un texto se dibujaba sin recorte si su caja cabía en la zona, pero su tinta caía fuera, sobre píxeles que esa pasada no había limpiado. Con dos zonas vecinas, la tinta se sumaba dos veces. | La punta de la «J» de «Jack arma» se veía más clara al borde del scroll. | `engine.rs`: `ink_region`, y `lib.rs`, que le pasa la zona y la capa |
| 6 | La posición de una imagen se truncaba en píxeles de la imagen. Una imagen ampliada quedaba corrida hasta un píxel ampliado hacia arriba y a la izquierda, fuera de su caja. | Al pasar de una playlist a Ajustes quedaba una franja de 2 px de la carátula (64 px estirada a 200). La carátula, además, quedaba mal ubicada. | `raster.rs`: la imagen se ubica en su posición exacta |

Estado en Iced, revisado el 2026-12-20: el caso 2 está corregido en `master`, pero no salió en ninguna versión publicada. Los casos 1, 3, 4 y 5 siguen igual en `master`, donde el renderer `tiny_skia` se reemplazó por `vello_cpu`, todavía en borrador. El caso 6 no se revisó en `master`.

## Por qué una copia

El cálculo de las zonas es interno del renderer: la app no puede corregirlo desde fuera. Hasta 0.3.0, Jack45 rodeaba el problema obligando a repintar todo el contenido al cambiar de pantalla (`shell::repaint_on_change`). Eso no cubría el desplazamiento, la desaparición del loader ni el título de la conexión. Con el parche, ese truco se quitó. Cambiar a `wgpu` lo evitaría, porque repinta todo en cada cuadro, pero gasta más CPU sin GPU y más memoria. Ver `docs/adr/0001-ui-framework.md`.

## Cómo se verificó

Con `scripts/restos.py` o el mismo método desde el arnés de pruebas, en Xvfb, contra la compilación de depuración y `scripts/mock_spotify.py`. El método captura la ventana, fuerza un repintado completo y vuelve a capturar. Todo píxel que cambie más de 8 niveles de 255 es un resto.

| Prueba | Sin el parche | Con el parche |
| --- | --- | --- |
| Pantalla de conexión, después del loader | Raya de 6 px y título ausente | 0 |
| DJ Jack con la sesión anterior, rueda abajo 1, 2, 3 y 6 pasos, y de vuelta arriba | 0 a 5 píxeles por prueba | 0 |
| Cambio entre las 11 pantallas, en distinto orden, sin el truco de `repaint_on_change` | — | 0 (con los casos 1 a 5 corregidos y sin el 6: franja de 400 px al pasar de una playlist a Ajustes) |
| Rueda en Inicio, Me gusta, una playlist, Ajustes, Biblioteca, Sonando y la cola | — | 0 |
| Menú contextual, mini reproductor, búsqueda, canción siguiente y anterior | — | 0 |
| Tema claro: conexión, cambios de pantalla y rueda en DJ Jack | — | 0 |

En un Windows real (2026-12-25, tema claro) se comparó a la vista, sin contar píxeles: la 0.3.0 dejaba una línea en la barra lateral al salir de una playlist y una raya al bajar en Inicio; con el parche (0.3.1) no aparecen.

Quedan diferencias de 1 a 3 niveles en bordes suavizados, por redondeo. Ya estaban antes y no se ven. En Buscar, el cursor del campo parpadea: si cambia entre las dos capturas, el script lo cuenta, pero no es un resto.

El rendimiento se midió con `scripts/bench.sh`, antes y después: ver «Parche del renderer» en `docs/performance.md`.

## Al actualizar Iced

1. Revisa si la nueva versión trae estas correcciones: compara con `diff -ru` el crate nuevo y esta carpeta.
2. Si las trae todas, borra esta carpeta y la entrada `[patch.crates-io]` del `Cargo.toml` raíz.
3. Si no, copia el crate nuevo aquí y vuelve a aplicar los cambios marcados con «Parche de Jack45».
4. Repite las pruebas de la tabla con `scripts/restos.py`.
