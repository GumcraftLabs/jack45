# Hoja de ruta

Estado al 2026-12-26. Los detalles de cada función están en `docs/feature-parity.md`.

## Fase 0: investigación y decisión

Hecha.

- Investigación de Web API, Soloist, Librespot y política de Spotify (2026-12-15).
- PoC medida de Iced y Slint; se eligió Iced con tiny-skia (ADR 0001).
- Se eligió Soloist como motor local y se descartó Librespot (ADR 0002).

## Fase 1: base y autenticación

Hecha.

- Workspace modular con lints estrictos (`unsafe_code = forbid`, sin `unwrap` ni `expect` fuera de pruebas).
- OAuth PKCE con receptor loopback, validación de `state`, renovación de vuelo único y cierre de sesión.
- Secretos en el llavero del sistema, con alternativa explícita en memoria.

## Fase 2: Web API y reproducción

Hecha.

- Cliente de Web API con los formatos de 2026, reintentos y errores tipados.
- `PlaybackEngine`, `SoloistEngine` y `PlaybackController` con rutas local y remota.

## Fase 3: interfaz nativa

Hecha.

- Sistema de diseño (`jack45-ui`): tokens, íconos, loader de marca, lista virtualizada y textos.
- Pantallas:
  - Bienvenida
  - Inicio
  - Buscar
  - Biblioteca
  - Álbum
  - Playlist
  - Artista
  - Sonando
  - Dispositivos
  - Ajustes y Acerca de
- Componentes de la estructura: barra de reproducción, cola y menú contextual.
- Atajos de teclado.

## Fase 4: rendimiento

En curso.

- Medido sin sesión con `scripts/bench.sh`: arranque en frío y en caliente, reposo, espera con el loader, 4 minutos de sesión, cierre y listas virtualizadas de 100, 1000 y 10 000 filas (`docs/performance.md`).
- Falta medir con sesión real y Soloist sonando, contando el proceso de Soloist, y una sesión de varias horas.
- Falta instrumentar la latencia de interacción y los cuadros por segundo.
- Bajar el costo del loader con renderizado por software (37,5 % de un núcleo mientras anima).

## Fase 5: verificación con cuenta real

En curso. El 2026-12-25 se comprobó en Windows, con una cuenta y un Soloist reales: conectar la cuenta, reproducir, DJ Jack, siguiente y anterior, y las teclas multimedia.

Falta comprobar con una cuenta real:

- seek, volumen, aleatorio y repetición;
- «Me gusta» completo y los cambios en la biblioteca y las playlists;
- Linux y macOS.

## Fase 6: pulido

Pendiente.

- Controles multimedia del sistema.
  - Hecho: MPRIS en Linux y SMTC en Windows, con las teclas multimedia (también con Fn) dentro y fuera de la ventana.
  - SMTC comprobado en un Windows real el 2026-12-25.
  - Falta: Now Playing en macOS.
- Pantallas para crear, renombrar y reordenar playlists (la API ya está en el cliente).
- Seguir artistas, cuando se confirme el endpoint vigente.
- Accesibilidad para lectores de pantalla cuando Iced integre AccessKit, o un ADR nuevo si no ocurre.
- Paquetes por plataforma sin Soloist incluido, con enlace a su página oficial.
  - Hecho: asistente de instalación para Windows (`Jack45-Setup.exe`) y Linux (`jack45-setup`), con `scripts/package.sh`. Instala para el usuario actual y crea los accesos directos con el ícono.
  - Instalado sobre la 0.3.0 en un Windows real el 2026-12-25.
  - Hecho (0.4.0): desinstalador para Windows y Linux. Las pruebas pasan en Windows; falta el recorrido completo a mano.
  - Falta: firmar el `.exe` y crear los accesos directos en macOS.
- Reglas de Spotify.
  - Hecho (0.4.0): acuerdo de uso y política de privacidad, que se aceptan antes de conectar; carátulas sin recortar; vencimiento de la última cola de DJ Jack.
  - Riesgo asumido por Gumcraft Labs (2026-12-25): la política III.11 pide permiso escrito para las apps que replican la experiencia principal de Spotify, y Jack45 no lo tiene. Spotify puede limitar o cortar el acceso.
- Pruebas automáticas en GitHub (`.github/workflows/pruebas.yml`) y guía para colaborar. Hecho (0.4.0): pasan en Linux y en Windows.
- Idiomas. Hecho (0.5.0): la app, el acuerdo de uso, la política de privacidad y el README, en español y en inglés.
- Licencias.
  - Hecho (2026-12-25): textos MIT y Apache-2.0, condiciones de la marca (`MARCA.md`) y avisos de terceros dentro del ejecutable. `scripts/avisos.py` los genera y rechaza licencias no admitidas; solo cubre lo que se distribuye en Linux y Windows.
  - Hecho (2026-12-25): publicado en `GumcraftLabs/jack45`, con historial y autoría nuevos.
- Hecho: tema claro y oscuro, «Me gusta» completo y en aleatorio, mini reproductor y DJ Jack, que guarda su última cola y la deja detrás de la nueva. En Windows, Soloist ya no abre una consola.
  - Falta: confirmar con una cuenta real que Spotify acepta el contexto de «Me gusta» y el `offset` sobre una lista de canciones. DJ Jack ya se probó con datos reales (2026-12-25).

Jack45 no se publica ni se comercializa automáticamente. Según lo revisado en diciembre de 2026, la política de Spotify limita el uso comercial de las apps que reproducen música.
