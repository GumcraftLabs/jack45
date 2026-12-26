# Colaborar con Jack45

Gracias por querer ayudar. Esta guía explica cómo proponer cambios y qué revisar antes de enviarlos.

Jack45 fue desarrollado 100 % con IA. Puedes usarla también, si entiendes y pruebas lo que envías: respondes por tu cambio igual que si lo hubieras escrito a mano.

## Antes de empezar

- **Encontraste un error:** abre un issue con tu sistema, la versión de Jack45 (está en Ajustes), qué hiciste y qué pasó. `JACK45_LOG=debug` muestra más registros.
- **Tienes una idea o un cambio grande:** abre un issue primero, para acordarlo antes de que le dediques tiempo.
- **Es un arreglo chico:** envía el pull request directamente.

Nunca pegues tu API key, tus tokens ni la dirección completa que se abre al conectar tu cuenta.

### Problemas de seguridad

No abras un issue público. Escribe a gumcraftlabs@gmail.com con los pasos para reproducirlo.

## Preparar tu equipo

Necesitas Rust; `rust-toolchain.toml` fija la versión. Para compilar y abrir Jack45:

```bash
cargo run -p jack45-app
```

No hace falta una cuenta de Spotify para recorrer la interfaz. En una terminal, abre el servidor de prueba:

```bash
python3 scripts/mock_spotify.py 8899 /tmp/ordenes.jsonl
```

Y en otra, Jack45 conectado a él:

```bash
JACK45_DEV_API=http://127.0.0.1:8899/v1 JACK45_DEV_ACCOUNTS=http://127.0.0.1:8899 cargo run -p jack45-app
```

La arquitectura está en [docs/architecture.md](docs/architecture.md), y el diseño, en [docs/design.md](docs/design.md).

## Antes de enviar

Estas comprobaciones también corren solas en cada pull request, en Linux y en Windows:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
scripts/avisos.py --check
```

- Agrega una prueba para lo que cambies. Las pruebas no usan la red ni cuentas reales.
- Si agregas o actualizas una biblioteca, corre `scripts/avisos.py` e incluye el archivo que genera.
- Si cambias la interfaz, agrega una captura en tema claro y otra en oscuro.
- Escribe los comentarios en español. Los textos que ve la persona van en todos los idiomas, en `crates/jack45-ui/src/copy/`.
- Si cambias el README, el acuerdo o la política, cambia también su versión en inglés (`.en.md`).
- Explica en el pull request qué cambia y por qué.

## Agregar un idioma

1. Copia `crates/jack45-ui/src/copy/en.rs` con el código del idioma, por ejemplo `pt.rs`, y traduce los textos. Si falta alguno, no compila.
2. Súmalo a `Lang`, en `copy/mod.rs`, y a `LanguageKind`, en `crates/jack45-app/src/config.rs`.
3. Traduce el acuerdo de uso, la política de privacidad y las condiciones de la marca, y agrégalos en `crates/jack45-app/src/legal.rs`.
4. Mantén la voz: frases cortas y cercanas, sin signos de exclamación. Adapta, no traduzcas palabra por palabra.

## Lo que no se acepta

- Saltarse DRM, publicidad, límites o requisitos de Premium.
- Usar credenciales de otras apps, incluir un Client ID en el código o hacerse pasar por el cliente oficial.
- Incluir o redistribuir Spotify Soloist.
- Telemetría, analítica o publicidad.
- Guardar secretos fuera del llavero del sistema.
- Interfaces hechas con un navegador: Electron, Tauri, WebView o similares.
- Cifras de rendimiento sin una medición que las respalde.

Las reglas completas están en [CLAUDE.md](CLAUDE.md).

## Licencia

Lo que envíes queda bajo las licencias [MIT](LICENSE-MIT) y [Apache-2.0](LICENSE-APACHE), como el resto del código. El nombre y el logo tienen sus propias condiciones, en [MARCA.md](MARCA.md).
