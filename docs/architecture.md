# Arquitectura

Jack45 es un workspace de Rust con seis crates. Las dependencias van en un solo sentido, de la interfaz hacia el dominio:

```
jack45-app ──► jack45-ui ──► jack45-core
    │                            ▲
    ├──► jack45-playback ────────┤
    │        └──► jack45-spotify ┤
    └──► jack45-auth ────────────┘
```

| Crate | Responsabilidad | Depende de |
| --- | --- | --- |
| `jack45-core` | Modelo de dominio (URIs, pistas, álbumes, playlists, estado de reproducción), errores tipados, capacidades y el trait `PlaybackEngine`. Sin red ni interfaz. | serde, thiserror, futures |
| `jack45-auth` | OAuth PKCE (verifier, challenge y `state`), receptor loopback del callback, intercambio y renovación de tokens, sesión con renovación de vuelo único y almacén de secretos (llavero o solo memoria). | core, reqwest (rustls con aws-lc-rs), keyring, tokio |
| `jack45-spotify` | Cliente de Web API: transporte con reintentos, clasificación de errores (401, 403, 404, 429 y 5xx), DTOs con los formatos de 2026 y su traducción al dominio. | core, auth (trait `TokenSource`), reqwest |
| `jack45-playback` | `SoloistEngine` (proceso, WebSocket y actor) y `PlaybackController`, que elige la ruta local o remota. | core, spotify, tokio, tokio-tungstenite |
| `jack45-ui` | Sistema de diseño nativo en Iced: tokens, estilos, íconos, loader, componentes, lista virtualizada y textos de marca. No hace red. | core, iced |
| `jack45-app` | Binario `jack45`: configuración TOML, caché de imágenes, estado, mensajes, `update`, suscripciones, vistas, asistente de instalación, desinstalador y controles multimedia del sistema. | todos, zbus (Linux), souvlaki y winreg (Windows) |

Fuera del workspace, `vendor/iced_tiny_skia` es el renderer de software de Iced 0.14.1 con un parche propio. Ver «Renderer».

## Asistente de instalación

No es un programa aparte: es el mismo binario `jack45`, que abre el asistente cuando recibe `--setup` o cuando el ejecutable se llama `*setup*` (como `Jack45-Setup.exe` y `jack45-setup`). Así usa el mismo login, el mismo llavero y la misma configuración que la app.

- **Estado y pasos:** `app/setup.rs` (`SetupState`, `SetupStep` y `SetupMsg`). Cada paso guarda lo suyo al avanzar:
  - el Client ID y el motor de reproducción van a `config.toml`;
  - la sesión y la API key van al llavero.
- **Vistas:** `view/setup.rs`. Usa los componentes de la app; el título es de Besley.
- **Instalación:** `install.rs`. Corre en `spawn_blocking`, así que `update` nunca se bloquea.
  1. Copia el ejecutable a la carpeta de programas del usuario (con un `.new` y un rename, para no dejar uno a medias).
  2. Crea los accesos directos:
     - en Linux, un `.desktop` con `StartupWMClass=jack45`, que coincide con el `application_id` de la ventana, y el ícono PNG en `hicolor`;
     - en Windows, `.lnk` creados con `mslnk`.
  3. En Windows, registra el desinstalador en `HKCU\…\Uninstall\Jack45`, para que Jack45 aparezca en «Aplicaciones instaladas».

  En macOS avisa que todavía no crea accesos directos.
- **Licencias:** `legal.rs` lleva incrustadas las licencias de Jack45 y los avisos de terceros. El asistente deja una copia al instalar y Ajustes la abre con el editor de texto del sistema.
- **Ícono:** `icon.rs` rasteriza `assets/brand/icono-app.svg` con resvg para la ventana y el PNG de Linux. En Windows, `build.rs` arma un `.ico` de 16 a 256 px y lo incrusta con `embed-resource`. Bajo 32 px usa los trazos de `simbolo-chico-noche.svg`, como pide la marca.

## Idiomas

Los textos viven en `jack45-ui/src/copy/`: `mod.rs` define `Texts`, una estructura con todos los textos, y cada idioma es un archivo que la llena (`es.rs`, `en.rs`). Si a uno le falta un texto, no compila. Las vistas los piden con `copy::t()` cada vez que se dibujan, así que el cambio de idioma se ve al instante.

- **Cuál se usa:** el de `appearance.language` en `config.toml` y, si no está, el del sistema (`sys-locale`). Español si el sistema está en español; inglés en los demás casos. Se elige en Ajustes.
- **Qué no se traduce:** los registros, siempre en español, y lo que viene de Spotify.
- **Lanzador de Linux:** el `.desktop` lleva los dos idiomas y elige el sistema.
- **Lo ya dicho:** un aviso abierto o la frase de DJ Jack que está en pantalla quedan en el idioma en que se crearon.

## Acuerdo de uso y política de privacidad

`ACUERDO.md` y `PRIVACIDAD.md`, y sus versiones en inglés (`.en.md`), van dentro del ejecutable (`legal.rs`) y los dibuja `view/legal.rs`, que entiende un Markdown mínimo: título, secciones, listas y párrafos de una línea.

- **Cuándo se piden:** en el asistente, después de la bienvenida. Fuera de él, al arrancar (`Phase::Consent`), antes de restaurar la sesión o de conectar una cuenta. `connect` también lo exige.
- **Qué se guarda:** `legal.accepted` en `config.toml`, con la versión aceptada (`legal::VERSION`). Si los textos cambian, se cambia la versión junto con su fecha y se piden otra vez. Una prueba comprueba que coincidan.

## Desinstalador

Es el mismo binario con `--uninstall` (`app/uninstall.rs` y `view/uninstall.rs`). Se abre desde Ajustes, desde «Aplicaciones instaladas» en Windows y desde el menú del lanzador en Linux.

- `install::uninstall` borra solo rutas conocidas: los accesos directos, el ícono, las licencias, la entrada del registro y el programa. Una carpeta se borra solo si quedó vacía y es de Jack45.
- Con «Borrar también mi sesión y mi configuración» (activado de partida) borra además `config.toml`, la última cola de DJ Jack, las carpetas de Soloist que administra Jack45 y los dos secretos del llavero.
- Un paso que falla no detiene a los demás: al final se dice qué quedó.
- Windows no deja borrar un programa abierto. Al cerrar la ventana, un `cmd` sin consola espera 2 s y lo borra junto con su carpeta (`delete_after_exit`). Las pruebas lo comprueban en Windows, también con el programa abierto; falta el recorrido completo a mano.

## Hilos y tareas

- **Hilo de interfaz.** Iced corre `update` y `view` en el hilo principal. `update` nunca bloquea: cada operación de red o disco se devuelve como `Task`.
- **Runtime Tokio.** Es el executor de Iced (feature `tokio`). Ahí corren las peticiones HTTP, el receptor del callback OAuth y el actor de Soloist.
- **Hilos de bloqueo.** El llavero del sistema, la decodificación de carátulas y el guardado de la cola de DJ Jack usan `spawn_blocking`.
- **Controles del sistema.** En Linux, el servicio MPRIS vive en una suscripción y usa el executor propio de zbus. En Windows, SMTC vive en un hilo propio (`jack45-smtc`) que espera en un canal, sin sondeo.

## Flujo de datos

1. Al arrancar, `boot` consulta el llavero en un hilo de bloqueo, con un límite de 10 s. Si el llavero falla, se usa `SessionOnlyStore` y se muestra un aviso explícito.
2. Si falta aceptar el acuerdo de uso o la política de privacidad, se piden antes de seguir. Después, si hay refresh token y Client ID, `Session::restore` restaura la sesión y la primera llamada renueva el access token. Si no, se muestra la bienvenida.
3. Para conectar:
   - `PendingLogin::begin` abre el receptor en `127.0.0.1:8898` y arma la URL de autorización con `state` y el challenge S256;
   - el navegador del sistema abre esa URL;
   - `complete` valida `state` e intercambia el código;
   - `Session::from_login` guarda el refresh token en el llavero.
4. `SpotifyClient` recibe un `Arc<dyn TokenSource>`. Ante un 401 pide una renovación y reintenta una sola vez. Si varias peticiones necesitan renovar al mismo tiempo, comparten la misma renovación.
5. El motor local publica `PlaybackEvent`s por un canal `broadcast`, que la app consume con `Subscription::run_with`. El estado remoto se consulta con `GET /me/player` solo cuando hace falta (ver «Reposo»).

## Reproducción

```
App ──► PlaybackController ──┬─► SoloistEngine ──WebSocket──► Spotify Soloist (proceso)
                             └─► SpotifyClient ──HTTPS──────► Web API (dispositivo activo)
```

- **Ruta local:** cuando Soloist está vinculado y es el dispositivo activo.
- **Ruta remota:** en cualquier otro caso.
- **Reproducir un contexto con offset:** siempre va por Web API, dirigido al id del dispositivo local cuando existe.
- **Actor de Soloist:**
  - correlaciona cada orden con su `command_result` y responde `Rejected` ante un `error`;
  - si la conexión se corta, reintenta con backoff de 0,5 a 10 s y relee `ws.port`;
  - si el proceso sale con código 10, emite `Stopped(EngineExpired)`;
  - en Windows, Soloist se lanza con `CREATE_NO_WINDOW`, así que no abre una consola (su salida ya va a `null`).
- **Capacidades:** `PlaybackCapabilities` dice qué controles existen y `AvailableActions`, cuáles están habilitados ahora. Lo que el motor no soporta no se dibuja.

## Reposo

Para llegar a un consumo de CPU cercano a cero en reposo, la app solo programa suscripciones cuando hacen falta:

| Suscripción | Cuándo | Frecuencia |
| --- | --- | --- |
| Avance del progreso | Solo si algo suena y la ventana no está minimizada | 1 Hz |
| Estado remoto | Solo en ruta remota y con la ventana enfocada | 5 s si suena, 20 s si no |
| Loader | Solo si hay una espera visible | Un despertar a los 400 ms, cuadros cada 16 ms durante el giro y el asiento, y un único despertar al final de la pausa de 1,5 s; nada con movimiento reducido o la ventana minimizada |
| Eventos del motor | Mientras el motor existe | Por evento |

## Renderer

- Por omisión, Iced dibuja con tiny-skia, por software. En cada cuadro repinta solo las zonas que cambiaron.
- En Iced 0.14.1, en seis casos esas zonas no cubrían todo lo que se dibujaba. Al desplazar o al reemplazar contenido quedaban restos de cuadros anteriores, y en un caso un texto nuevo no se dibujaba.
- Jack45 usa una copia del crate con el cálculo corregido: `vendor/iced_tiny_skia`, que se activa con `[patch.crates-io]` en el `Cargo.toml` raíz. Qué cambia, por qué y cómo se verificó está en `vendor/iced_tiny_skia/PARCHE.md`.
- Para buscar restos: `scripts/restos.py` compara la ventana con un repintado completo.
- Con `wgpu` no hace falta, porque repinta todo en cada cuadro.

## Memoria

- **Listas virtualizadas** (`jack45_ui::widgets::virtual_list`): solo se construyen las filas visibles más 6 de margen. Con 10 000 filas se crean unas 25.
- **Carátulas** (`jack45-app/src/images.rs`):
  - se pide la imagen más chica que cubra el tamaño en pantalla;
  - se reduce a 96, 304 o 640 px al decodificar;
  - las descargas se limitan a 4 simultáneas;
  - la caché en memoria es un LRU con presupuesto de bytes (`cache.images_mb`, 48 MB por defecto).

  Nada se guarda en disco.
- **Datos de pantalla:** se guardan solo Inicio, las pestañas de Biblioteca ya abiertas y el detalle actual. Al cerrar sesión se borra todo.

## Tema

- `jack45-ui::theme` guarda el modo (oscuro o claro) en un atómico global; `role::*()` devuelve el color del modo activo y `theme()` el `Theme` de Iced ya armado para cada modo.
- Los colores siguen la marca: en claro, Escarcha de fondo, Bruma en paneles, Noche en texto, Pino en lo secundario y el progreso, y el botón de reproducir en Noche con ícono Luna. Niebla nunca es texto sobre claro.
- El modo se guarda en `appearance.theme` de `config.toml` y se cambia en vivo desde Ajustes.

## Me gusta

- Se reproduce como contexto `spotify:user:{id}:collection`, que sigue más allá de lo cargado. Esa URI es la que la API informa al sonar Me gusta, pero la referencia de `PUT /me/player/play` no la documenta.
- Si Spotify responde 400, 403 o 404, suenan las canciones ya cargadas (hasta 50), y se deja un registro informativo.
- En aleatorio, empieza en una canción al azar y luego activa el aleatorio del dispositivo.

## Mini reproductor

- Es la misma ventana: `window::resize` a 336×336, tamaño mínimo ajustado y nivel `AlwaysOnTop`. Al salir vuelve al tamaño y nivel anteriores.
- Mientras está en mini no se actualiza el tamaño que se guarda al cerrar.

## DJ Jack

- `dj.rs` es puro y tiene pruebas: rota cinco tipos de set (lo que más escuchas, me gusta que no están en lo último que escuchaste, recién guardadas, lo nuevo de artistas seguidos y una playlist propia), de 3 a 8 canciones, sin repetir canciones en la sesión.
- `load_pool` reúne el material; cada fuente es opcional, así que un permiso que falte solo quita ese tipo de set.
- **Una sola lista, sin la cola de Spotify.** Jack tiene cinco sets listos después del que suena y los manda juntos con `PUT /me/player/play`. Hasta la 0.3.0 el set siguiente se encolaba con `AddToQueue`, y eso rompía «anterior»: una canción de la cola suena una vez y sale de la lista, así que desde la cuarta canción del segundo set se volvía a la última del primero, y «siguiente» tampoco regresaba (visto con Soloist en Windows el 2026-12-25). Ni la Web API ni Soloist documentan ese comportamiento.
- `DjRun::follow` sigue la canción que suena, hacia adelante y hacia atrás: el set que la contiene pasa a ser el actual, y su frase se avisa solo la primera vez.
- Cuando la lista enviada va en su último set y hay más material, se vuelve a enviar desde la misma canción y el mismo punto (`position_ms`). Ocurre cada cinco sets, al empezar una canción.
- «Otro set» reproduce la lista desde el set siguiente.
- **La última cola:**
  - se guarda en `<datos>/dj-jack.json` al empezar cada set, con ese set entero; los planificados que no han sonado no se guardan;
  - se escribe en un temporal, se baja a disco con `sync_all` y se renombra, para que un corte de luz deje la versión anterior o la nueva, nunca media;
  - guarda sets enteros, hasta 42 canciones (`PAST_TRACKS`);
  - lleva el id de la cuenta y solo se muestra a esa cuenta;
  - se borra al cerrar sesión.
- **Sesión nueva:** siempre arma sets nuevos y, mientras alcance el material, evita las canciones de la cola anterior.
- **Reproducción (`DjRun::order`):**
  - suena con `PlayTarget::TracksAt`: hasta 42 canciones detrás de la elegida y lo que sigue por delante, 90 como máximo (`MAX_CONTEXT`). La referencia no publica un límite para `uris` (revisada el 2026-12-25);
  - elegir una canción de la sesión anterior usa la misma lista desde esa posición;
  - la referencia documenta `offset` solo para álbumes y playlists, así que si Spotify responde 400 suena desde la misma canción sin lo anterior detrás, y se deja un registro informativo.
- **«Anterior» (`App::previous`):** el botón, el atajo y la tecla multimedia pasan por ahí. Lo resuelve Spotify mientras ofrezca `skip_prev`; si no lo ofrece y Jack tiene algo detrás, se manda la lista desde la canción previa. Pasados 3 segundos reinicia la canción, como Soloist. Solo se aplica a lo que puso Jack: si se elige otra música, deja de intervenir.
- **Comprobado con una cuenta real** (0.3.1, Soloist en Windows, 2026-12-25): de la cuarta canción del segundo set a la tercera y de vuelta, hasta el primer set y la sesión anterior, y el paso al séptimo set después de reenviar la lista. No se midió si el reenvío produce un corte audible.
- No hay voz ni mezcla (política III.7) ni descubrimiento (recomendaciones y artistas relacionados no están disponibles para apps nuevas).

## Teclas multimedia

- Con la ventana enfocada, las teclas multimedia llegan como teclas (`media::from_key`). En X11 la tecla de reproducir llega como `MediaPlay` y alterna, como en otros reproductores.
- Desde cualquier lugar:
  - **Linux:** MPRIS 2.2 como `org.mpris.MediaPlayer2.jack45` (o con `.instance<pid>` si ya hay otro Jack45). Expone reproducir, pausar, alternar, siguiente, anterior, detener, `Seek`, `SetPosition` y `Raise`. No expone lista de pistas, volumen ni `OpenUri`. GNOME, KDE y la mayoría de los escritorios mandan ahí las teclas multimedia.
  - **Windows:** SMTC con `souvlaki`, que encapsula WinRT (el crate tiene `unsafe_code = "forbid"`). Necesita el HWND, que se pide con `window::run` al entrar en la sesión. Probado en un Windows real el 2026-12-25 con la 0.3.1: reproducir y pausar, siguiente y anterior responden con Jack45 al frente y detrás de otra ventana.
  - **macOS:** todavía no.
- `App::update` compara lo que suena con lo último enviado y solo avisa si cambió. El envío es un canal sin tope, así que nunca bloquea.
- Si una pulsación llega por los dos caminos (tecla y sistema) en menos de 400 ms, cuenta una vez (`MEDIA_ECHO`).
- Solo funciona con la sesión iniciada. Al cerrar sesión, se suelta el nombre en D-Bus.

## Seguridad

- **Credenciales:**
  - nunca hay Client Secret;
  - el Client ID está en `config.toml` porque es público en PKCE;
  - el refresh token y la API key de Soloist solo se guardan en el llavero;
  - los tipos con secretos (`TokenSet`, `Pkce`, `SoloistLaunch`, `Secret`) ocultan su valor en `Debug`, así que no pueden aparecer en logs.
- **Receptor OAuth:**
  - escucha en 127.0.0.1 y responde texto plano a una sola ruta;
  - valida `state` y se cierra después del callback;
  - no sirve interfaz.
- **WebSocket de Soloist:** no tiene autenticación, así que solo se aceptan direcciones loopback.
- **Instalación:** el programa instalado es una copia del asistente, sin datos agregados. Por eso nunca lleva credenciales.
- **Servidor de prueba:** `dev.rs` acepta `JACK45_DEV_API` y `JACK45_DEV_ACCOUNTS` solo en builds de depuración y solo con `http://127.0.0.1:`, y lo avisa en el registro. En release no existen.
- **Privacidad:**
  - no hay telemetría, analítica ni servicios de terceros. Jack45 solo habla con `accounts.spotify.com`, `api.spotify.com` y los CDN de imágenes de Spotify;
  - los controles del sistema (MPRIS, SMTC) reciben título, artistas, álbum y la URL de la carátula. El escritorio puede descargarla del mismo CDN para mostrarla;
  - la cola de DJ Jack en disco solo tiene URIs, nombres y carátulas, sin secretos, se borra al cerrar sesión y vence a los 7 días (`dj::MEMORY_TTL`). Se revisa al abrir Jack45, por la fecha del archivo.

## Errores

`jack45_core::Error` es un enum tipado:

- autenticación;
- red;
- límite de tasa o cuota agotada;
- reproducción;
- no soportado;
- dispositivo no disponible;
- permiso;
- Premium requerido;
- no encontrado;
- servidor;
- almacenamiento;
- datos inválidos.

`jack45_ui::copy::error_message` traduce cada variante a una frase con la voz de la marca. Si la sesión expiró, la app vuelve a la bienvenida.
