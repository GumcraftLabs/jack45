# Paridad de funciones

Fuentes revisadas el 2026-12-15:

- Referencia de Web API: https://developer.spotify.com/personal/documentation/web-api
- Cambios de 2026: febrero, marzo, mayo, julio y diciembre, en `…/references/changes/*`.
- Política para desarrolladores: https://developer.spotify.com/policy (vigente desde el 2027-01-07).
- Documentación de Soloist: https://developer.spotify.com/personal/documentation/soloist

Estados:

- **Implementado:** el código existe y tiene pruebas automáticas contra servidores simulados, pero, salvo que la fila diga «comprobado», **todavía no se ha probado con una cuenta real de Spotify** (ver «Estado» en el README).
- **Solo cliente:** la llamada a la API existe en `jack45-spotify`, pero aún no tiene pantalla.
- **Pendiente:** es viable y no está hecho.
- **No disponible:** ni la API ni el motor lo permiten.
- **Descartado:** contradice la política de Spotify o las reglas del proyecto.

Prioridades: P0 es imprescindible para un cliente usable y P3 es deseable.

| Funcionalidad | Prioridad | API o motor | Viabilidad | Permisos | Limitaciones | Estado |
| --- | --- | --- | --- | --- | --- | --- |
| Conectar cuenta (OAuth PKCE) | P0 | Accounts `/authorize` y `/api/token` | Viable | Client ID propio del usuario (app Personal) | Redirect solo por loopback `127.0.0.1` (no `localhost`). Sin Client Secret | Implementado |
| Renovar sesión sin duplicar renovaciones | P0 | `/api/token` `refresh_token` | Viable | — | Si el refresh token se revoca, hay que conectar de nuevo | Implementado (prueba: 8 tareas concurrentes, 1 renovación) |
| Cerrar sesión | P0 | — | Viable | — | Borra el refresh token del llavero y la caché de audio de Soloist | Implementado |
| Guardar secretos en el llavero | P0 | Secret Service, Keychain o Credential Manager | Viable | — | Sin llavero: sesión solo en memoria, con aviso | Implementado |
| Asistente de instalación y acceso directo | P1 | — | Viable | — | Windows y Linux, solo para el usuario actual; macOS sin accesos directos. El `.exe` no está firmado | Implementado; comprobado en Windows (2026-12-25) |
| Desinstalador | P1 | — | Viable | — | Windows y Linux. Borra también los datos, salvo que se pida conservarlos | Implementado; en Windows, sin probar |
| Aceptar el acuerdo de uso y la política de privacidad | P0 | — | Lo exigen los términos V.11 y V.12 | — | Antes de conectar. Se piden de nuevo si cambian | Implementado |
| Perfil | P1 | `GET /me` | Viable | — | Desde febrero de 2026 no trae país, email, producto ni seguidores | Implementado |
| Búsqueda | P0 | `GET /search` | Viable | — | Máximo 10 resultados por tipo; offset + limit ≤ 1000 | Implementado (debounce de 300 ms con cancelación; sin paginar) |
| Filtros de búsqueda por tipo | P1 | `GET /search?type=` | Viable | — | — | Implementado |
| Reproducir pista, álbum, playlist, artista o podcast | P0 | `PUT /me/player/play` dirigido al dispositivo local o activo | Viable | `user-modify-playback-state`, Premium | El offset solo vale para álbumes y playlists | Implementado |
| Pausar y reanudar | P0 | Soloist `pause`/`play`; `PUT /me/player/pause` y `/play` | Viable | `user-modify-playback-state` | — | Implementado |
| Siguiente y anterior | P0 | Soloist `skip_next`/`skip_prev`; `POST /me/player/next` y `/previous` | Viable | `user-modify-playback-state` | Se habilita según `available_actions` | Implementado; comprobado en Windows (2026-12-25) |
| Adelantar o retroceder (seek) | P0 | Soloist `seek`; `PUT /me/player/seek` | Viable | `user-modify-playback-state` | — | Implementado |
| Volumen | P0 | Soloist `set_volume`; `PUT /me/player/volume` | Viable | `user-modify-playback-state` | Algunos dispositivos remotos no permiten cambiar el volumen | Implementado |
| Aleatorio | P1 | Soloist `set_shuffle`; `PUT /me/player/shuffle` | Viable | `user-modify-playback-state` | — | Implementado |
| Repetir (apagado, contexto, pista) | P1 | Soloist `set_repeat_*`; `PUT /me/player/repeat` | Viable | `user-modify-playback-state` | Soloist necesita dos órdenes por cambio | Implementado |
| Ver la cola | P1 | Soloist `get_queue` / `queue_changed`; `GET /me/player/queue` | Viable | `user-read-playback-state` | En remoto no se sabe el origen de cada elemento | Implementado |
| Agregar a la cola | P1 | Soloist `add_to_queue`; `POST /me/player/queue` | Viable | `user-modify-playback-state` | Soloist solo acepta pistas | Implementado |
| Reordenar o quitar de la cola | P2 | — | No hay endpoint ni orden de Soloist | — | — | No disponible (no se muestran controles) |
| Lista de dispositivos y transferencia | P1 | `GET /me/player/devices`, `PUT /me/player` | Viable | `user-read-playback-state`, `user-modify-playback-state` | — | Implementado |
| Estado de un dispositivo remoto | P1 | `GET /me/player` | Viable | `user-read-playback-state` | Consulta cada 5 s mientras suena y cada 20 s si no; solo con la ventana enfocada | Implementado |
| Reproducción local en el equipo | P0 | Spotify Soloist (WebSocket local) | Viable con Premium y API key | API key personal de Soloist | El usuario descarga Soloist (no se redistribuye), que caduca cada 90 días | Implementado; comprobado con Soloist en Windows (2026-12-25) |
| Canciones guardadas (Me gusta) | P0 | `GET /me/tracks` | Viable | `user-library-read` | — | Implementado (lista virtualizada, con total y entrada propia en el menú) |
| Reproducir Me gusta completo y en aleatorio | P0 | `PUT /me/player/play` con `context_uri` `spotify:user:{id}:collection` | Viable, pero ese contexto no está en la referencia | `user-modify-playback-state` | Es la URI que la propia API informa como contexto de Me gusta. Si Spotify la rechaza, suenan las canciones cargadas (hasta 50) y queda registro | Implementado; sin probar con cuenta real |
| DJ de Spotify (DJ Livi y otros) | P2 | — | No hay API pública | — | — | No disponible |
| DJ Jack: sets con tu música | P2 | `/me/top/tracks`, `/me/player/recently-played`, `/me/tracks`, `/me/following`, `/artists/{id}/albums`, `/albums/{id}/tracks`, `/me/playlists`, `/playlists/{id}/items`, `PUT /me/player/play` | Viable | `user-top-read`, `user-read-recently-played`, `user-library-read`, `user-follow-read`, `playlist-read-private`, `user-modify-playback-state` | Sin voz ni mezcla (política III.7). Sin descubrimiento: recomendaciones y artistas relacionados no existen para apps nuevas. Solo playlists propias. Los sets van en una sola lista, no en la cola. La última cola guardada vence a los 7 días, porque los términos IV.3 solo permiten guardar datos de forma temporal. La cola anterior queda detrás con `offset` sobre una lista de canciones, que Spotify no documenta: si lo rechaza, «anterior» vuelve a mandar la lista desde la canción previa | Implementado; comprobado en Windows (2026-12-25) |
| Tema claro y oscuro | P1 | Local | Viable | — | Se cambia en Ajustes y se guarda en `config.toml` | Implementado |
| Mini reproductor | P2 | Local (ventana de Iced) | Viable | — | Misma ventana, cuadrada (336×336) y siempre encima; Ctrl+M o Esc para volver | Implementado |
| Álbumes, podcasts y episodios guardados | P1 | `GET /me/albums`, `/me/shows`, `/me/episodes` | Viable | `user-library-read` | — | Implementado |
| Artistas seguidos | P1 | `GET /me/following?type=artist` | Viable | `user-follow-read` | Paginación por cursor `after` | Implementado |
| Guardar o quitar de la biblioteca | P1 | `PUT`/`DELETE /me/library?uris=`, `GET /me/library/contains` | Viable | `user-library-modify`, `user-library-read` | Lotes de 40 URIs | Implementado (menú contextual y encabezado de álbum) |
| Seguir o dejar de seguir artistas | P2 | Por verificar tras los cambios de 2026 | Sin verificar | `user-follow-modify` | No se confirmó el endpoint vigente | Pendiente |
| Playlists del usuario | P0 | `GET /me/playlists` | Viable | `playlist-read-private` | — | Implementado |
| Ver una playlist | P0 | `GET /playlists/{id}` y `/items` | Viable | `playlist-read-private` | 100 elementos por página, con carga al desplazarse | Implementado (virtualizada) |
| Crear playlist | P2 | `POST /me/playlists` | Viable | `playlist-modify-*` | — | Solo cliente |
| Renombrar o editar descripción | P2 | `PUT /playlists/{id}` | Viable | `playlist-modify-*` | — | Solo cliente |
| Agregar a una playlist | P1 | `POST /playlists/{id}/items` | Viable | `playlist-modify-*` | Lotes de 100; solo playlists propias o colaborativas | Implementado |
| Quitar de una playlist | P1 | `DELETE /playlists/{id}/items` | Viable | `playlist-modify-*` | Usa `snapshot_id` | Implementado |
| Reordenar una playlist | P2 | `PUT /playlists/{id}/items` (`range_start`, `insert_before`) | Viable | `playlist-modify-*` | — | Solo cliente (falta arrastrar y soltar) |
| Detalle de álbum | P0 | `GET /albums/{id}` y `/tracks` | Viable | — | — | Implementado |
| Detalle de artista: álbumes y sencillos | P1 | `GET /artists/{id}`, `/albums?include_groups=` | Viable | — | — | Implementado |
| Canciones más populares del artista | P2 | `/artists/{id}/top-tracks` | Eliminado en febrero de 2026 | — | — | No disponible |
| Novedades y categorías | P3 | Endpoints de browse | Eliminados en febrero de 2026 | — | — | No disponible |
| Escuchado hace poco | P1 | `GET /me/player/recently-played` | Viable | `user-read-recently-played` | — | Implementado (Inicio) |
| Lo que más escuchas | P2 | `GET /me/top/tracks` | Viable | `user-top-read` | — | Implementado (Inicio) |
| Abrir en Spotify | P0 | Enlace `open.spotify.com` en el navegador | Viable | — | Lo exige la política de diseño | Implementado |
| Logo oficial de Spotify junto al contenido | P0 | Archivo oficial incluido | Viable | — | Blanco o negro según el tema, con el tamaño y el espacio que piden las normas de Spotify. Sale en todas las pantallas con contenido, en el mini reproductor y, como ícono, en la barra inferior | Implementado |
| Letras | P3 | — | No hay API pública | — | — | No disponible |
| Crossfade, mezcla y locución sobre la música | P3 | — | La política III.7 prohíbe encadenar, mezclar o superponer contenido de Spotify con otro audio, y Soloist no lo expone | — | Por eso DJ Jack habla en pantalla | Descartado |
| Normalización y calidad de audio | P3 | — | Soloist no lo documenta | — | — | No disponible (no se muestran controles) |
| Ecualizador | P3 | — | Soloist entrega el audio directo a PipeWire, PulseAudio, Core Audio o WASAPI | — | — | No disponible |
| Descargas sin conexión | — | — | Prohibido (política de caché y DRM) | — | — | Descartado |
| Audiolibros | P3 | Endpoints de audiobooks | Viable | — | — | Pendiente |
| Atajos de teclado | P0 | Local | Viable | — | — | Implementado |
| Interfaz en español y en inglés | P2 | Local | Viable | — | Usa el idioma del sistema; se cambia en Ajustes | Implementado |
| Menú contextual | P1 | Local | Viable | — | Hoja centrada (clic derecho o botón «Más acciones») | Implementado |
| Lectores de pantalla | P1 | — | Iced 0.14 no tiene AccessKit | — | Ver ADR 0001 | No disponible |
| Controles multimedia del sistema y teclas multimedia (también con Fn) | P2 | MPRIS por D-Bus (Linux), SMTC (Windows) | Viable | — | Sin lista de pistas ni volumen en MPRIS. macOS solo con la ventana al frente | Implementado; SMTC comprobado en Windows (2026-12-25) |
| Actividad de amigos, Jam, Canvas | P3 | — | No hay API pública | — | — | No disponible |
| Telemetría o analítica | — | — | Prohibida por el brief | — | — | Descartado (no existe) |
