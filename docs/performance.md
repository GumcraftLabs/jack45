# Rendimiento

Mediciones del 2026-12-16 sobre la compilación release. Datos crudos en `docs/evidence/performance-2026-12-16.csv`.

**Alcance.** Todavía no hay una cuenta de Spotify conectada ni Soloist instalado, así que todo lo medido corresponde a Jack45 **sin sesión**: arranque, bienvenida, espera de inicio de sesión con el loader, cierre y las listas virtualizadas del ejemplo de `jack45-ui`. Los escenarios que necesitan reproducir o datos reales están marcados como bloqueados y no tienen cifra.

## Entorno

| | |
| --- | --- |
| Equipo | Lenovo 80TJ, AMD A6-7310 APU (4 núcleos, hasta 2,0 GHz), 6,7 GB de RAM |
| Sistema | Ubuntu 24.04.4 LTS, kernel 6.8.0-146-generic |
| Servidor gráfico | Xvfb 21.1.12 (pantalla 1600x1000x24, sin gestor de ventanas, escala 1) |
| Ventana | 1280x800 |
| Rust | 1.100.1, perfil release con `lto = "thin"`, `codegen-units = 1` y `strip = true` |
| Interfaz | Iced 0.14.0 |
| Renderer | tiny-skia 0.11.4 (por software; Xvfb no tiene GPU) |
| Llavero | keyring 4.2.0 sobre Secret Service (la sesión D-Bus del usuario respondió) |
| Motor de audio | Ninguno: Soloist no está instalado |

## Metodología

Todo se ejecuta con `scripts/bench.sh`, que usa un perfil temporal (`XDG_CONFIG_HOME`, `XDG_DATA_HOME` y `XDG_CACHE_HOME` en un directorio nuevo) y un `xdg-open` que no abre nada.

- **Ventana visible:** `scripts/xlaunch.py` escucha `MapNotify` en la ventana raíz antes de lanzar el proceso y anota cuándo se mapea la ventana `Jack45`. No se usa `xdotool search --sync`, porque revisa cada 500 ms (ver «Corrección del ADR 0001»).
- **Lista para usar:** momento en que aparece en el registro la línea `listo para usar`, que la app escribe al terminar el arranque. Para entonces ya consultó el llavero y decidió qué pantalla mostrar.
- **Arranque en frío (aproximado):** antes de cada lanzamiento, `scripts/evict-cache.py` saca de la caché de páginas, con `posix_fadvise(DONTNEED)`, el binario, las bibliotecas que mapea y las fuentes del sistema. No es un `drop_caches` completo porque eso requiere root, y el kernel conserva las páginas que otros procesos tienen mapeadas, como libc. Un arranque justo después de encender el equipo puede tardar más.
- **Arranque en caliente:** los mismos 5 lanzamientos, sin sacar nada de la caché.
- **Memoria:** `Rss`, `Pss` y `Private_Clean + Private_Dirty` de `/proc/<pid>/smaps_rollup`, sumando los procesos hijos vivos. MB significa MiB (1024 kB).
- **CPU:** `utime + stime` de `/proc/<pid>/stat` durante el intervalo indicado, en porcentaje de un núcleo y sumando los procesos hijos.
- **Cierre:** `scripts/xclose.py` envía `WM_DELETE_WINDOW`, igual que el botón de cerrar de un gestor de ventanas, y mide cuánto tarda el proceso en terminar.
- **Espera de inicio de sesión:** se escribe un Client ID ficticio (32 ceros) y se pulsa Enter. La app abre el listener de loopback en `127.0.0.1:8898` y muestra el loader. Como el navegador no se abre, no se contacta a Spotify.
- **Listas:** `scripts/measure.sh` con el ejemplo `virtual_list` de `jack45-ui`. Las filas son genéricas, sin carátulas. El scroll son 300 clics de rueda, uno cada 16 ms, en el centro de la ventana.

Para repetir las mediciones:

```bash
cargo build --release
cargo build --release -p jack45-ui --example virtual_list
Xvfb :99 -screen 0 1600x1000x24 -nolisten tcp &
DISPLAY=:99 scripts/bench.sh 240 > resultados.csv
```

Requiere xdotool, python3, `ss` y `pgrep`.

## Escenarios

| # | Escenario | Estado | Resultado |
| --- | --- | --- | --- |
| 1 | Arranque en frío | Medido, aproximado | Ventana a los 1316 ms y lista a los 1381 ms (medianas de 5; máximos 1325 y 1388 ms) |
| 2 | Arranque en caliente | Medido | Ventana a los 128 ms y lista a los 158 ms (máximos 129 y 161 ms) |
| 3 | Aplicación abierta sin reproducir | Medido sin sesión | Bienvenida: RSS 25,2 MB, PSS 20,5 MB, memoria privada 18,1 MB, 10 hilos, 0 procesos hijos. CPU 0,03 % durante 60 s |
| 4 | Reproducción durante cinco minutos | Bloqueado | Requiere cuenta Premium, Client ID y Soloist. Al medirlo hay que sumar el proceso de Soloist |
| 5 | Navegación entre álbumes | Bloqueado | Requiere sesión |
| 6 | Búsqueda | Bloqueado | Requiere sesión |
| 7 | Scroll en una playlist extensa | Medido con datos genéricos | 10 000 filas: RSS 17,5 MB en reposo y 17,6 MB tras el scroll. CPU 95,8 % de un núcleo mientras gira la rueda (ver «Listas virtualizadas») |
| 8 | Reproducción con ventana minimizada | Bloqueado | Requiere reproducir. Además, Xvfb no tiene gestor de ventanas que minimice. La lógica está cubierta por una prueba (ver más abajo) |
| 9 | Cambio frecuente de canciones | Bloqueado | Requiere sesión y motor |
| 10 | Sesión prolongada | Medido en parte | 240 s esperando el inicio de sesión con el loader animado: RSS de 25,5 a 25,6 MB (+100 kB) |
| 11 | Reconexión después de perder internet | Bloqueado | Requiere sesión. Cortar la red del equipo también requiere privilegios |
| 12 | Cierre y liberación de recursos | Medido sin sesión | Con el inicio de sesión pendiente: 19 ms desde `WM_DELETE_WINDOW` hasta que el proceso termina. Se guarda la configuración, el puerto 8898 queda libre y no sigue ningún proceso |

### Espera de inicio de sesión (loader)

| Métrica | Valor |
| --- | ---: |
| RSS | 25,5 MB |
| PSS | 20,7 MB |
| CPU promedio en 30 s | 37,5 % de un núcleo |
| Listener de loopback abierto | 1 |

El loader dibuja cuadros cada 16 ms durante el giro y el asiento (2,08 s de cada ciclo de 3,58 s) y no despierta a la app durante la pausa de 1,5 s. Con renderizado por software, cada cuadro cuesta CPU. Esto pasa solo mientras hay una espera visible de más de 400 ms. Nada se anima con movimiento reducido ni con la ventana minimizada.

### Sesión prolongada

RSS cada 30 s, en kB: 26080, 26080, 26080, 26116, 26148, 26156, 26164, 26172 y 26180.

El aumento es de 100 kB en 4 minutos y se va frenando. Este tramo es demasiado corto para descartar un crecimiento lento. Falta una sesión de horas con cuenta real.

### Listas virtualizadas

| Filas | Ventana visible | RSS reposo | PSS reposo | CPU reposo (20 s) | CPU scroll | RSS tras scroll |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 86 ms | 17,8 MB | 13,1 MB | 0,00 % | 15,2 % | 18,0 MB |
| 1000 | 86 ms | 17,7 MB | 13,0 MB | 0,00 % | 89,8 % | 18,0 MB |
| 10 000 | 88 ms | 17,5 MB | 12,8 MB | 0,00 % | 95,8 % | 17,6 MB |

- La memoria no depende del largo de la lista: solo se construyen las filas visibles más 6 de margen por arriba y 6 por abajo.
- Con 100 filas la CPU de scroll es menor porque la lista se acaba pronto. En una captura, 40 clics de rueda avanzaron 86 filas (unos 120 px por clic). Así, una lista de 100 filas llega al final cerca del clic 40 de 300, y desde ahí la rueda ya no redibuja nada.
- Scroll sostenido con 10 000 filas (3600 clics de rueda, unos 60 s): RSS de 17,8 a 18,0 MB (+216 kB).
- Mientras la rueda gira, el renderer por software ocupa casi un núcleo completo de este procesador. No se midió la tasa de cuadros. En equipos con GPU, la feature `wgpu` mueve ese trabajo a la tarjeta.

### Tamaño de los binarios

| Binario | Tamaño |
| --- | ---: |
| `jack45` (release, sin símbolos) | 19,3 MB (20 203 992 bytes) |
| `virtual_list` (ejemplo) | 8,8 MB (9 222 176 bytes) |

No se midió qué aporta cada dependencia. Las principales que el ejemplo no incluye son TLS (rustls con aws-lc-rs), el cliente HTTP, la decodificación de imágenes, keyring y resvg.

### Comportamiento con la ventana minimizada

Sin un gestor de ventanas no se puede medir. El código hace esto:

- al perder el foco, la app consulta `window::is_minimized`;
- si la ventana está minimizada, se suspenden el tick de 1 s de la barra de progreso y el loader;
- la consulta del estado remoto solo corre con la ventana enfocada.

La prueba `loader_waits_400_ms_and_sleeps_when_hidden` (`crates/jack45-app/src/app.rs`) verifica que el loader no aparece antes de 400 ms y que deja de despertar a la app si la ventana está minimizada o si se pidió movimiento reducido.

## Metas iniciales frente a lo medido

| Meta | Objetivo | Medido | Lectura |
| --- | --- | --- | --- |
| Arranque en frío | Menos de 2 s | 1,38 s hasta estar lista (aproximado, sin sesión) | Se cumple en este equipo sin sesión. Con sesión se suman las llamadas a la API para la pantalla de Inicio |
| CPU en reposo | Cercana a 0 % | 0,03 % | Se cumple |
| CPU reproduciendo | La menor posible | — | Bloqueado |
| Memoria en reposo | Menos de 100 MB RSS | 25,2 MB (bienvenida, sin sesión) | Se cumple sin sesión. Con sesión hay que sumar las carátulas, cuya caché está limitada a 48 MB por defecto (`cache.images_mb`) |
| Memoria reproduciendo | Menos de 150 MB RSS en total | — | Bloqueado. Debe incluir el proceso de Soloist |
| Interacción local | Menos de 100 ms | — | No medido: falta instrumentar la latencia entre la entrada y el cuadro |
| Renderizado fluido | Navegación y scroll | CPU de scroll de 90 a 96 % de un núcleo con tiny-skia | No se midieron cuadros por segundo. En este procesador el renderer por software está cerca de su límite |
| Sin crecimiento sostenido | — | +100 kB en 4 min (loader) y +216 kB tras 3600 clics | Sin señales de fuga en tramos cortos. Falta una sesión de horas |
| Tamaño del ejecutable | Razonable | 19,3 MB | — |

## Comparación con el cliente oficial

No se hizo. El cliente oficial no está instalado en este equipo, instalarlo requiere privilegios, y una comparación justa necesita la misma cuenta reproduciendo lo mismo en ambos clientes. Mientras falte esa medición, no se puede afirmar que Jack45 consuma menos que el cliente oficial.

## Corrección del ADR 0001

La primera versión del ADR 0001 medía el arranque con `xdotool search --sync`, que revisa cada 500 ms. Por eso las cifras salían en escalones de 500 ms (526, 1027 y 1528 ms). Se volvieron a medir con `scripts/xlaunch.py`, con la mediana de 5 lanzamientos tras uno de calentamiento (`docs/adr/evidence/0001-poc-startup-xlaunch.csv`):

| Variante | Antes | Ahora |
| --- | ---: | ---: |
| iced + wgpu (lavapipe) | 1027 ms | 974 ms |
| iced + tiny-skia | 526 ms | 424 ms |
| slint + femtovg | 1528 ms | 1289 ms |
| slint + software | 1027 ms | 664 ms |

El orden no cambia e Iced con tiny-skia sigue siendo la variante más rápida, así que la decisión se mantiene. Las demás columnas del ADR no dependían de esa espera.

## Parche del renderer (2026-12-20)

Jack45 usa una copia parchada del renderer de software de Iced (`vendor/iced_tiny_skia`, ver su `PARCHE.md`). Con el parche, el renderer repinta zonas algo más grandes cuando algo cambia. En cambio, cuando nada cambia no se dibuja nada, igual que antes.

Se corrió `scripts/bench.sh 0` dos veces con cada binario, alternándolos, en el mismo equipo y entorno de arriba. El 0 omite la sesión prolongada.

- **Sin el parche:** el binario de la versión 0.3.0.
- **Con el parche:** los casos 1 a 5.

El caso 6 (imágenes) se agregó después. No toca ninguno de estos escenarios: sin sesión no se dibujan imágenes raster, y las filas del ejemplo no tienen carátulas. Datos crudos en `docs/evidence/performance-2026-12-20-renderer.csv`.

| Escenario | Sin el parche | Con el parche |
| --- | --- | --- |
| Arranque en caliente, lista (mediana) | 158 y 157 ms | 157 y 157 ms |
| Reposo en la bienvenida: CPU en 60 s | 0,02 y 0,02 % | 0,03 y 0,03 % |
| Reposo en la bienvenida: RSS | 25,8 y 25,6 MB | 25,7 y 25,7 MB |
| Espera de inicio de sesión con el loader: CPU en 30 s | 37,4 y 34,0 % | 36,4 y 37,2 % |
| Lista de 100 filas: CPU de scroll | 14,8 y 14,6 % | 15,0 y 15,4 % |
| Lista de 1000 filas: CPU de scroll | 89,2 y 89,4 % | 89,6 y 89,6 % |
| Lista de 10 000 filas: CPU de scroll | 89,8 y 96,0 % | 89,0 y 89,4 % |
| Scroll sostenido, 10 000 filas: RSS después | 17,8 y 17,8 MB | 17,9 y 17,9 MB |

Las diferencias no superan la variación entre dos corridas del mismo binario. La única excepción es la lista de 100 filas, con 0,5 puntos más, y no basta para afirmar un costo. En el reposo, 0,01 punto es un tic del reloj del sistema en 60 s. La CPU de scroll mide cuánto trabaja el renderer mientras gira la rueda, no cuántos cuadros dibuja.

## Pendiente

- Medir con cuenta real los escenarios 3 a 11, con la pantalla de Inicio cargada, Soloist reproduciendo y su proceso sumado.
- Medir una sesión de varias horas.
- Instrumentar la latencia de interacción y los cuadros por segundo.
- Repetir en un escritorio con GPU, con tiny-skia y con wgpu.
- Bajar el costo del loader con el renderer por software, por ejemplo redibujando solo su área.
