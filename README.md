# Jack45

[Read this in English](README.en.md)

**Tu música, sin peso.**

Cliente de escritorio para Spotify, nativo y escrito en Rust. La interfaz está hecha con [Iced](https://github.com/iced-rs/iced) y no usa navegador, WebView ni Electron.

> Jack45 es independiente y no está afiliado a Spotify.

> **Este proyecto fue desarrollado 100 % con IA.** Claude, de Anthropic, escribió el código, las pruebas y la documentación con Claude Code. Gumcraft Labs decidió qué construir y lo probó.

## Estado

Versión 0.5.0, en desarrollo. Ya funciona:

- Conexión con Spotify por OAuth PKCE, con la sesión guardada en el llavero del sistema.
- Inicio, búsqueda, biblioteca (playlists, canciones, álbumes, artistas, podcasts y episodios), álbumes, playlists y artistas.
- Reproducción local con [Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist) y control remoto de otros dispositivos Spotify Connect.
- «Me gusta» completo, en orden o en aleatorio, con su propia entrada en el menú.
- DJ Jack: sets armados con tu música (lo que más escuchas, me gusta olvidados, lo nuevo de artistas que sigues y tus playlists), con una frase que cuenta qué viene. Habla en pantalla, no sobre la música, y no descubre música nueva porque la API ya no lo permite. El DJ de Spotify (DJ Livi) no tiene API pública. Guarda en disco la última cola a medida que crece: al volver a empezar, incluso después de un corte de luz, arma una cola nueva y deja la anterior detrás, a la que se vuelve con «Anterior». La cola guardada vence a los 7 días.
- Teclas multimedia, también las que se usan con Fn: reproducir, pausar, siguiente y anterior. Funcionan con Jack45 al frente y, gracias a MPRIS en Linux y SMTC en Windows, también desde cualquier otra ventana.
- En español y en inglés: usa el idioma de tu sistema y se cambia en Ajustes.
- Tema claro y oscuro, en Ajustes.
- Mini reproductor siempre visible (Ctrl+M; Esc vuelve).
- Barra de reproducción, cola, dispositivos, menú contextual y atajos de teclado.
- Asistente de instalación para Windows y Linux, que deja un acceso directo con el ícono de Jack45 en el Escritorio, y desinstalador.

Tiene pruebas automáticas contra servidores simulados de Spotify y de Soloist. Con una cuenta real se probó en Windows el 25 de diciembre de 2026: la conexión, la reproducción con Soloist, DJ Jack, siguiente y anterior, y las teclas multimedia. Lo demás, y Linux y macOS con una cuenta real, está por probar.

Los detalles de cada función, con sus límites, están en [docs/feature-parity.md](docs/feature-parity.md).

Rendimiento medido sin sesión en un AMD A6-7310 con renderizado por software (detalles en [docs/performance.md](docs/performance.md)):

- arranque en caliente de 158 ms hasta estar lista, y de 1,38 s en frío (aproximado);
- 25,2 MB de RSS y 0,03 % de CPU en reposo, en la pantalla de bienvenida;
- listas de 10 000 filas con 17,5 MB de RSS.

Todavía no hay cifras con una cuenta conectada ni reproduciendo.

## Requisitos

- Cuenta de Spotify Premium. Spotify exige Premium para reproducir, y para que el dueño de una app Personal pueda usarla.
- Linux, macOS o Windows con escritorio gráfico.
- Rust 1.88 o superior. El repositorio fija la toolchain en `rust-toolchain.toml`.

## Primeros pasos

El asistente de instalación te lleva paso a paso. Al terminar, Jack45 queda en tu Escritorio con su ícono y con todo lo que configuraste.

### 1. Consigue el asistente

Descárgalo desde [Releases](https://github.com/GumcraftLabs/jack45/releases):

- `Jack45-Setup.exe` para Windows;
- `jack45-setup` para Linux.

`SHA256SUMS` sirve para comprobar que la descarga llegó completa.

También puedes compilarlo desde este repositorio:

```bash
scripts/package.sh
```

El resultado queda en `dist/`. El de Windows solo se genera si está el compilador cruzado; ver «Compilar para Windows».

### 2. Ábrelo

- **Windows:** haz doble clic en `Jack45-Setup.exe`. Como el archivo no está firmado, Windows puede mostrar «Windows protegió tu PC». Elige «Más información» y después «Ejecutar de todas formas».
- **Linux:** dale permiso de ejecución y ábrelo:

  ```bash
  chmod +x jack45-setup && ./jack45-setup
  ```

### 3. Sigue los cinco pasos

Antes de empezar, el asistente te muestra el [acuerdo de uso](ACUERDO.md) y la [política de privacidad](PRIVACIDAD.md). Hay que aceptar los dos para seguir.

1. **Crea tu app de Spotify.** El asistente abre el panel de Spotify for Developers. Ahí creas una app Personal, que es solo tuya: cada persona usa su propio Client ID. Después le agregas la Redirect URI `http://127.0.0.1:8898/callback`, que puedes copiar con un botón. Jack45 no usa Client Secret.
2. **Pega su Client ID.** El asistente revisa que tenga el formato correcto (32 letras y números).
3. **Conecta tu cuenta.** Se abre tu navegador para que autorices a Jack45 en Spotify. Jack45 nunca ve tu contraseña. También puedes dejarlo para después.
4. **Elige dónde suena la música:**
   - **En tus otros dispositivos:** Jack45 controla lo que suena en tu teléfono, un parlante u otro equipo con Spotify.
   - **En este equipo, con Soloist:**
     1. Descarga Spotify Soloist desde su [página oficial](https://developer.spotify.com/personal/documentation/soloist). Jack45 no lo incluye.
     2. Indica dónde quedó el programa.
     3. Guarda tu API key personal en el llavero.
     4. Al abrir Jack45, elige «Jack45» en la lista de dispositivos de una app oficial de Spotify en la misma red. Solo hace falta una vez.
5. **Crea el acceso directo.** Eliges si quieres acceso directo en el Escritorio, en el menú de aplicaciones o en el menú Inicio, y luego «Instalar».

Al final, «Abrir Jack45» abre la app ya conectada. Desde entonces se abre con el acceso directo del Escritorio.

### Qué instala y dónde

Se instala solo para tu usuario y no pide permisos de administrador. El programa instalado no lleva credenciales: la sesión y la API key quedan en el llavero del sistema, y el resto en `config.toml` (ver «Configuración»).

| | Windows | Linux |
| --- | --- | --- |
| Programa | `%LOCALAPPDATA%\Programs\Jack45\jack45.exe` | `~/.local/bin/jack45` |
| Escritorio | `Jack45.lnk` | `jack45.desktop` |
| Menú | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Jack45.lnk` | `~/.local/share/applications/jack45.desktop` |
| Ícono | Dentro del `.exe` | `~/.local/share/icons/hicolor/256x256/apps/jack45.png` |
| Licencias | `%LOCALAPPDATA%\Programs\Jack45\LICENCIAS.txt` | `~/.local/share/doc/jack45/LICENCIAS.txt` |
| Configuración | `%APPDATA%\Jack45\config\config.toml` | `~/.config/jack45/config.toml` |
| Desinstalador | «Aplicaciones instaladas», en la Configuración de Windows | Clic derecho en el ícono de Jack45 |

En Linux, si el Escritorio no abre el acceso directo, haz clic derecho en Jack45 y elige «Permitir lanzar».

Para cambiar algo después, abre Ajustes en Jack45 o vuelve a ejecutar el asistente. Si lo ejecutas de nuevo, reemplaza el programa instalado y conserva tu configuración.

### Desinstalar

Elige el camino que prefieras:

- en Jack45, Ajustes y luego «Desinstalar Jack45»;
- en Windows, Configuración, Aplicaciones instaladas, Jack45;
- en Linux, clic derecho en el ícono de Jack45 y «Desinstalar Jack45».

Borra el programa y sus accesos directos. También borra tu sesión, tu API key, tu configuración y los datos que Soloist guarda para Jack45, salvo que elijas conservarlos. El programa de Soloist que descargaste no se toca.

Para quitarle además el permiso en Spotify, entra a tu cuenta en el sitio de Spotify y abre la página de aplicaciones ([ayuda de Spotify](https://support.spotify.com/article/spotify-on-other-apps/)).

### Sin asistente

```bash
cargo run --release -p jack45-app
```

La app te pide aceptar el acuerdo de uso y la política de privacidad, y después el Client ID y la conexión con Spotify. Soloist se configura en Ajustes.

## Configuración

La configuración vive en `config.toml`, en la carpeta de configuración del sistema. En Linux es `~/.config/jack45/config.toml`. Solo guarda valores que no son secretos:

```toml
[spotify]
client_id = "…"
callback_port = 8898

[playback]
engine = "soloist"      # o "remote"
mode = "managed"        # o "external"
soloist_binary = "/ruta/a/soloist"
device_name = "Jack45"

[appearance]
language = "es"         # o "en"; sin esta línea, el del sistema
show_queue = true
reduce_motion = false

[cache]
images_mb = 48

[legal]
accepted = "2026-12-26" # versión aceptada del acuerdo y la política
```

El refresh token de Spotify y la API key de Soloist **solo** se guardan en el llavero del sistema. Si el llavero no está disponible, la sesión dura hasta cerrar Jack45 y la app lo avisa.

## Desarrollo

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

Las pruebas corren solas en cada cambio, en Linux y en Windows ([.github/workflows/pruebas.yml](.github/workflows/pruebas.yml)). Para proponer un cambio, lee la [guía para colaborar](CONTRIBUTING.md).

### Compilar para Windows

Desde Linux, con el compilador cruzado de MinGW-w64:

```bash
sudo apt install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
scripts/package.sh windows
```

El ícono de Windows se genera al compilar, desde `assets/brand/icono-app.svg`, y queda dentro del `.exe` (ver `crates/jack45-app/build.rs`). En Windows también se puede compilar directamente con `cargo build --release -p jack45-app`. Para que el resultado abra el asistente, renombra `jack45.exe` a `Jack45-Setup.exe` o ábrelo con `--setup`.

### Medir el rendimiento

Para medir el rendimiento (necesita un servidor X, como Xvfb, además de xdotool y python3):

```bash
cargo build --release -p jack45-ui --example virtual_list
scripts/bench.sh 240 > resultados.csv
```

- La arquitectura está en [docs/architecture.md](docs/architecture.md).
- El diseño está en [docs/design.md](docs/design.md).
- Las mediciones están en [docs/performance.md](docs/performance.md).
- Las decisiones están en [docs/adr/](docs/adr/).
- La hoja de ruta está en [docs/roadmap.md](docs/roadmap.md).

## Privacidad

Jack45 no tiene telemetría, analítica ni rastreadores. Solo se conecta con Spotify (`accounts.spotify.com`, `api.spotify.com` y sus CDN de imágenes) y con Soloist en tu propio equipo. Las carátulas se guardan solo en memoria.

El detalle está en la [política de privacidad](PRIVACIDAD.md). Para usar el programa hay que aceptarla junto con el [acuerdo de uso](ACUERDO.md); ambos se pueden leer en Ajustes. Contacto: gumcraftlabs@gmail.com.

## Política de firma de código (Code signing policy)

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

La postulación a SignPath Foundation está en curso; mientras tanto, los ejecutables no van firmados. Solo se firman los que GitHub Actions compila desde este repositorio, y cada firma se aprueba a mano.

- Autores y revisores: [GumcraftLabs](https://github.com/GumcraftLabs).
- Aprobación de cada firma: [GumcraftLabs](https://github.com/GumcraftLabs), dueño del repositorio.
- Privacidad: ver [arriba](#privacidad) y la [política de privacidad](PRIVACIDAD.md).

La política completa está en [gumcraftlabs.github.io/jack45/firma/](https://gumcraftlabs.github.io/jack45/firma/).

## Licencia

El código de Jack45 se puede usar bajo la licencia [MIT](LICENSE-MIT) o la [Apache-2.0](LICENSE-APACHE), a elección. Salvo que digas lo contrario, lo que envíes para incluir en Jack45 queda bajo ambas, sin condiciones adicionales.

El nombre «Jack45» y su logo no se incluyen en esas licencias: [MARCA.md](MARCA.md) explica qué puedes hacer con ellos.

- La tipografía Besley se distribuye bajo SIL Open Font License 1.1 (`assets/fonts/OFL-Besley.txt`).
- `vendor/iced_tiny_skia` es una copia parchada del renderer de software de Iced, bajo licencia MIT (`vendor/iced_tiny_skia/LICENSE`).
- Los créditos de todas las bibliotecas que van dentro del programa están en [assets/legal/avisos-de-terceros.txt](assets/legal/avisos-de-terceros.txt). También puedes abrirlos desde Ajustes, en «Ver licencias».

Spotify, Spotify Soloist y sus logos son marcas de Spotify AB. El logo de `assets/spotify/` tampoco se incluye en las licencias de Jack45: solo identifica el contenido de Spotify, y [su propia nota](assets/spotify/LEEME.md) explica cómo se usa.
