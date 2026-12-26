# CLAUDE.md

Guía para trabajar en Jack45 con agentes de código.

## Qué es

Jack45 es un cliente de escritorio nativo para Spotify, escrito en Rust con Iced. La marca se define en la skill `jack45-brand`; cómo se aplica en la app está en `docs/design.md`.

## Reglas que no se negocian

- **Nada de navegador para la interfaz:** prohibidos Electron, Tauri, WebView, CEF, HTML/CSS, frameworks JS y servidores HTTP locales que sirvan pantallas. El navegador del sistema solo se abre para OAuth y para enlaces que pida el usuario.
- **Secretos:**
  - nunca un Client Secret;
  - los tokens y la API key de Soloist van solo en el llavero (`jack45-auth/src/store.rs`);
  - nada secreto en TOML, logs, SQLite ni en el repositorio;
  - si el llavero falla, se usa `SessionOnlyStore` y se avisa al usuario, nunca un archivo en texto plano.
- **Spotify:**
  - no eludir DRM, publicidad, límites ni requisitos de Premium;
  - no usar credenciales de otras apps ni simular ser el cliente oficial;
  - no redistribuir Soloist;
  - no inventar endpoints: verificar contra la documentación vigente y registrar la fecha.
- **Sin telemetría.**
- **Sin datos simulados en la app.** Los datos de prueba viven solo en los módulos de pruebas, en el ejemplo de rendimiento y en `scripts/mock_spotify.py`, un servidor local que solo se usa con builds de depuración.
- **Sin cifras inventadas.** Toda afirmación de rendimiento sale de una medición documentada en `docs/performance.md`.
- **Lo que no existe no se muestra.** Si el motor o la API no permiten algo, no se dibuja el control. Para eso están `PlaybackCapabilities` y `LibraryCapabilities`.
- **Marca:**
  - Besley solo en títulos propios;
  - sin sombras, degradados ni emojis;
  - textos con la voz de la marca, en `jack45-ui/src/copy/` (`es.rs` y `en.rs`). Ningún texto visible se escribe en las vistas: va en todos los idiomas y se usa con `copy::t()`.

## Estructura

Ver `docs/architecture.md`. En resumen:

- `crates/jack45-core`: dominio, errores y trait `PlaybackEngine`.
- `crates/jack45-auth`: PKCE, callback, sesión y llavero.
- `crates/jack45-spotify`: cliente de Web API.
- `crates/jack45-playback`: Soloist y el controlador.
- `crates/jack45-ui`: sistema de diseño en Iced.
- `crates/jack45-app`: binario `jack45`.
- `web/`: landing de Jack45 en Astro, en español y en inglés, publicada en GitHub Pages por `.github/workflows/web.yml`. Es la página de descarga, no la interfaz de la app: la regla de «nada de navegador» sigue valiendo para la app.
- `poc/`: PoC de Iced y Slint, fuera del workspace. Se usa solo como evidencia del ADR 0001.
- `vendor/iced_tiny_skia`: renderer de software de Iced 0.14.1, parchado para que no deje restos al repintar. Está fuera del workspace y conserva el estilo de Iced. Ver su `PARCHE.md`.

## Comandos

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

Para ejecutar la app (necesita una sesión gráfica):

```bash
cargo run --release -p jack45-app
```

Para medir el rendimiento: `scripts/bench.sh` (ver `docs/performance.md`). Toda cifra nueva sale de ahí o de otro script del repositorio.

Para recorrer la interfaz sin cuenta real (solo builds de depuración):

```bash
python3 scripts/mock_spotify.py 8899 /tmp/ordenes.jsonl
JACK45_DEV_API=http://127.0.0.1:8899/v1 JACK45_DEV_ACCOUNTS=http://127.0.0.1:8899 cargo run -p jack45-app
```

El servidor entrega datos ficticios, acepta el login con cualquier `code` y anota cada orden de reproducción en el JSONL. Con `rechazar-coleccion` como tercer argumento rechaza el contexto de «Me gusta», y con `rechazar-desplazamiento`, el `offset` sobre una lista de canciones (DJ Jack), para probar cada plan B. Las variables solo aceptan `http://127.0.0.1:` y en release se ignoran.

Para trabajar en la landing (Node 22.23 o superior; sus textos están en `web/src/i18n/copy.ts` y sus cifras salen de `docs/performance.md`):

```bash
cd web && npm ci && npm run dev
```

Para empaquetar el asistente de instalación: `scripts/package.sh` (deja `dist/jack45-setup` y `dist/Jack45-Setup.exe`). El asistente es el mismo binario `jack45` con `--setup` o con «setup» en el nombre; el desinstalador, con `--uninstall`. El ejecutable nunca lleva credenciales.

Los releases públicos no se arman a mano: los compila `.github/workflows/release.yml` al empujar una etiqueta `vX.Y.Z`, firma el `.exe` con SignPath cuando está configurado y deja un borrador. Ver `docs/release.md`.

Los avisos de terceros (`assets/legal/avisos-de-terceros.txt`) van dentro del ejecutable. Hay que regenerarlos cuando cambian `Cargo.lock` o la versión de Rust; `scripts/package.sh` no empaqueta si están desactualizados:

```bash
scripts/avisos.py            # regenera
scripts/avisos.py --check    # solo comprueba
```

El acuerdo de uso (`ACUERDO.md`) y la política de privacidad (`PRIVACIDAD.md`) también van dentro y hay que aceptarlos antes de conectar. Si cambia lo que dicen, o qué datos usa o guarda la app, actualiza los textos en los dos idiomas (`ACUERDO.en.md`, `PRIVACIDAD.en.md`), su fecha y `legal::VERSION`: así Jack45 vuelve a pedirlos.

Para buscar restos de dibujo, con la app abierta en ese servidor: `scripts/restos.py` (ver `vendor/iced_tiny_skia/PARCHE.md`).

`JACK45_LOG=debug` activa más registros. `ICED_BACKEND=wgpu` elige la GPU si se compiló con `--features wgpu`.

## Estilo de código

- Edición 2024 y toolchain fijada en `rust-toolchain.toml`.
- Sin `unwrap` ni `expect` fuera de pruebas: clippy los marca y CI usa `-D warnings`.
- `unsafe_code = "forbid"`.
- Los errores se propagan con `jack45_core::Error`. La interfaz los traduce con `copy::error_message`.
- `update` nunca bloquea: red y disco van en `Task`, y el llavero y la decodificación en `spawn_blocking`.
- Comentarios, registros y documentación en español.
