# ADR 0002: Motor de reproducción

- Estado: aceptada
- Fecha: 2026-12-16
- Fuentes revisadas: 2026-12-15

## Contexto

Para reproducir audio en el equipo, Jack45 necesita un dispositivo Spotify Connect local. Para controlar otros dispositivos de la cuenta le basta la Web API. El brief permite usar Spotify Soloist o Librespot según la viabilidad, y prohíbe:

- eludir DRM;
- simular ser el cliente oficial;
- usar credenciales de aplicaciones de terceros;
- asumir que Soloist puede redistribuirse dentro del instalador.

## Opciones

### Spotify Soloist (oficial)

Es un dispositivo Spotify Connect oficial, sin interfaz, que se ejecuta desde la línea de comandos. Fuentes:

- https://developer.spotify.com/personal/documentation/soloist
- https://developer.spotify.com/personal/documentation/soloist/reference/command-line
- https://developer.spotify.com/personal/documentation/soloist/reference/websocket-api
- https://developer.spotify.com/personal/documentation/soloist/concepts/authentication
- https://developer.spotify.com/personal/documentation/soloist/features

Lo que se verificó:

- **Plataformas:** Linux x86_64, arm64 y armv7; macOS arm64; Windows x86_64.
- **Requisitos:** cuenta Premium y una API key personal que se genera en el panel de Spotify for Developers. La key no se comparte ni se incrusta.
- **Vinculación:** se elige el dispositivo una vez desde una app oficial de Spotify en la misma red. La sesión queda en el data dir, y `--pair` la reinicia.
- **Control:** un WebSocket local (`--ws ADDR:PORT`) que acepta las órdenes:
  - `play`, `pause` y `seek`;
  - salto a la pista siguiente o anterior;
  - volumen, aleatorio y repetición;
  - agregar a la cola (`add_to_queue`, solo pistas);
  - consulta de estado y de cola.

  Además emite eventos de estado, posición, cola y vinculación. El WebSocket **no tiene autenticación, TLS ni validación de origen**, así que debe enlazarse solo a 127.0.0.1.
- **Caducidad:** cada build caduca a los 90 días y sale con código 10.
- **Licencia:** «Do not redistribute… Link users to this page». Jack45 no incluye el ejecutable. El usuario lo descarga de la página oficial y Jack45 enlaza a ella.
- **Lo que no documenta:** bitrate, normalización, gapless ni crossfade. Jack45 no los ofrece como controles.

### Librespot

Fuentes:

- https://github.com/librespot-org/librespot (0.8.0, 2025-11-10, MIT)
- https://github.com/librespot-org/librespot/issues/1649
- https://github.com/librespot-org/librespot/pull/1763

Lo que se verificó:

- **Bloqueo técnico.** En el issue #1649 («audio key error»), Spotify dejó de entregar claves de audio a las cuentas creadas después de cierta fecha. Afecta a todas las versiones, no hay solución y el issue se bloqueó el 2026-11-07. Spotify también anunció que los dispositivos eSDK v1, la familia a la que se parece librespot, están en retiro.
- **Bloqueo de política.** Su flujo OAuth usa un client id fijo que no pertenece a Jack45. Usarlo choca con dos prohibiciones del brief: «no utilizar credenciales de aplicaciones de terceros» y «no simular ser el cliente oficial».

## Decisión

1. **Spotify Soloist es el único motor local.** `SoloistEngine` implementa `PlaybackEngine` (`jack45-core`) y funciona en dos modos:
   - **administrado:** Jack45 lanza el proceso con `--ws 127.0.0.1:0`, lee el puerto de `ws.port` y lo detiene con SIGTERM;
   - **externo:** el usuario ya lo tiene corriendo y Jack45 se conecta a una dirección loopback.
2. **Web API para el resto.** Se usa para todo lo que no es audio local:
   - controlar otros dispositivos Connect;
   - iniciar un contexto con offset en el dispositivo local, que el motor no soporta;
   - leer el estado remoto y la cola.

   `PlaybackController` decide la ruta: si Soloist es el dispositivo activo, las órdenes van por el WebSocket; si no, por la Web API.
3. **Librespot no se integra.** No hay código de Librespot en el workspace.

## Consecuencias

- El usuario debe:
  - descargar Soloist;
  - generar su API key;
  - vincular el dispositivo una vez.

  Jack45 lo explica en Ajustes y en Dispositivos, con el enlace oficial.
- La API key solo vive en el llavero del sistema. Pero Soloist la recibe por argumento (`-k`), así que en Linux queda visible en `/proc/<pid>/cmdline` para los procesos del mismo usuario. Soloist no ofrece otro mecanismo. Jack45 lo advierte en Ajustes.
- Cuando Soloist caduca (código 10), se muestra «Tu Spotify Soloist caducó. Descarga la versión nueva desde Spotify.», con el enlace a Ajustes.
- La memoria y la CPU de Soloist cuentan en las metas de rendimiento (ver `docs/performance.md`). Todavía no se midieron porque hace falta una API key y una cuenta Premium vinculada.
- Sin Soloist, Jack45 funciona como control remoto de otros dispositivos de la cuenta.
