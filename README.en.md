# Jack45

[Léelo en español](README.md)

**Your music, weightless.**

Desktop client for Spotify, native and written in Rust. The interface is built with [Iced](https://github.com/iced-rs/iced) and uses no browser, WebView or Electron.

> Jack45 is independent and not affiliated with Spotify.

> **This project was built 100% with AI.** Claude, by Anthropic, wrote the code, the tests and the documentation with Claude Code. Gumcraft Labs decided what to build and tried it out.

## Status

Version 0.5.0, in development. What already works:

- Connecting to Spotify with OAuth PKCE, with the session stored in the system keyring.
- Home, search, library (playlists, songs, albums, artists, podcasts and episodes), albums, playlists and artists.
- Local playback with [Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist) and remote control of other Spotify Connect devices.
- All of your liked songs, in order or shuffled, with their own entry in the menu.
- DJ Jack: sets built from your music (what you play most, forgotten likes, new releases from artists you follow, and your playlists), with a line that tells you what's coming. It talks on screen, not over the music, and it doesn't discover new music because the API no longer allows it. Spotify's own DJ has no public API. The last queue is saved to disk as it grows: when you start again, even after a power cut, it builds a new queue and leaves the old one behind it, and “Previous” takes you back. The saved queue expires after 7 days.
- Media keys, including the ones used with Fn: play, pause, next and previous. They work with Jack45 in front and, thanks to MPRIS on Linux and SMTC on Windows, from any other window too.
- In Spanish and English: it uses your system's language, and you can change it in Settings.
- Light and dark themes, in Settings.
- An always-visible mini player (Ctrl+M; Esc goes back).
- Playback bar, queue, devices, context menu and keyboard shortcuts.
- An installer for Windows and Linux, which leaves a shortcut with the Jack45 icon on your Desktop, and an uninstaller.

It has automated tests against simulated Spotify and Soloist servers. It was tried with a real account on Windows on December 25, 2026: connecting, playback with Soloist, DJ Jack, next and previous, and the media keys. The rest, and Linux and macOS with a real account, is still untested.

The details of each feature, with its limits, are in [docs/feature-parity.md](docs/feature-parity.md) (in Spanish).

Performance measured without a session on an AMD A6-7310 with software rendering (details in [docs/performance.md](docs/performance.md), in Spanish):

- warm start of 158 ms until ready, and 1.38 s cold (approximate);
- 25.2 MB of RSS and 0.03% CPU at rest, on the welcome screen;
- lists of 10,000 rows with 17.5 MB of RSS.

There are no figures yet with an account connected or while playing.

## Requirements

- A Spotify Premium account. Spotify requires Premium to play music, and for the owner of a Personal app to be able to use it.
- Linux, macOS or Windows with a graphical desktop.
- To build it, Rust 1.88 or later. The repository pins the toolchain in `rust-toolchain.toml`.

## Getting started

The installer takes you through it step by step. When it finishes, Jack45 is on your Desktop with its icon and everything you set up.

### 1. Get the installer

Download it from [Releases](https://github.com/GumcraftLabs/jack45/releases):

- `Jack45-Setup.exe` for Windows;
- `jack45-setup` for Linux.

`SHA256SUMS` lets you check that the download arrived complete.

You can also build it from this repository:

```bash
scripts/package.sh
```

The result is left in `dist/`. The Windows one is only built if the cross compiler is available; see “Building for Windows”.

### 2. Open it

- **Windows:** double-click `Jack45-Setup.exe`. The file isn't signed, so Windows may show “Windows protected your PC”. Choose “More info” and then “Run anyway”.
- **Linux:** make it executable and open it:

  ```bash
  chmod +x jack45-setup && ./jack45-setup
  ```

### 3. Follow the five steps

Before you start, the installer shows you the [terms of use](ACUERDO.en.md) and the [privacy policy](PRIVACIDAD.en.md). You have to accept both to continue.

1. **Create your Spotify app.** The installer opens the Spotify for Developers dashboard. There you create a Personal app, which is yours alone: everyone uses their own Client ID. Then you add the Redirect URI `http://127.0.0.1:8898/callback`, which you can copy with a button. Jack45 doesn't use a Client Secret.
2. **Paste its Client ID.** The installer checks that it has the right format (32 letters and numbers).
3. **Connect your account.** Your browser opens so you can authorize Jack45 on Spotify. Jack45 never sees your password. You can also leave this for later.
4. **Choose where the music plays:**
   - **On your other devices:** Jack45 controls what plays on your phone, a speaker or another computer with Spotify.
   - **On this computer, with Soloist:**
     1. Download Spotify Soloist from its [official page](https://developer.spotify.com/personal/documentation/soloist). Jack45 doesn't include it.
     2. Point to where you saved the program.
     3. Save your personal API key in the keyring.
     4. When you open Jack45, choose “Jack45” from the device list in an official Spotify app on the same network. You only need to do it once.
5. **Create the shortcut.** Choose whether you want a shortcut on the Desktop, in the applications menu or in the Start menu, and then “Install”.

At the end, “Open Jack45” opens the app already connected. From then on, open it with the Desktop shortcut.

### What it installs, and where

It installs for your user only and doesn't ask for administrator rights. The installed program carries no credentials: the session and the API key stay in the system keyring, and the rest in `config.toml` (see “Configuration”).

| | Windows | Linux |
| --- | --- | --- |
| Program | `%LOCALAPPDATA%\Programs\Jack45\jack45.exe` | `~/.local/bin/jack45` |
| Desktop | `Jack45.lnk` | `jack45.desktop` |
| Menu | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Jack45.lnk` | `~/.local/share/applications/jack45.desktop` |
| Icon | Inside the `.exe` | `~/.local/share/icons/hicolor/256x256/apps/jack45.png` |
| Licenses | `%LOCALAPPDATA%\Programs\Jack45\LICENCIAS.txt` | `~/.local/share/doc/jack45/LICENCIAS.txt` |
| Configuration | `%APPDATA%\Jack45\config\config.toml` | `~/.config/jack45/config.toml` |
| Uninstaller | “Installed apps”, in Windows Settings | Right-click the Jack45 icon |

On Linux, if the Desktop won't open the shortcut, right-click Jack45 and choose “Allow Launching”.

To change something later, open Settings in Jack45 or run the installer again. Running it again replaces the installed program and keeps your configuration.

### Uninstalling

Choose whichever way you prefer:

- in Jack45, Settings and then “Uninstall Jack45”;
- on Windows, Settings, Installed apps, Jack45;
- on Linux, right-click the Jack45 icon and choose “Uninstall Jack45”.

It deletes the program and its shortcuts. It also deletes your session, your API key, your configuration and the data Soloist keeps for Jack45, unless you choose to keep them. The Soloist program you downloaded isn't touched.

To remove its permission on Spotify too, log in to your account on Spotify's site and open the apps page ([Spotify help](https://support.spotify.com/article/spotify-on-other-apps/)).

### Without the installer

```bash
cargo run --release -p jack45-app
```

The app asks you to accept the terms of use and the privacy policy, and then for the Client ID and the connection to Spotify. Soloist is set up in Settings.

## Configuration

The configuration lives in `config.toml`, in the system's configuration folder. On Linux that's `~/.config/jack45/config.toml`. It only stores values that aren't secret:

```toml
[spotify]
client_id = "…"
callback_port = 8898

[playback]
engine = "soloist"      # or "remote"
mode = "managed"        # or "external"
soloist_binary = "/path/to/soloist"
device_name = "Jack45"

[appearance]
language = "en"         # or "es"; without this line, the system's
show_queue = true
reduce_motion = false

[cache]
images_mb = 48

[legal]
accepted = "2026-12-26" # accepted version of the terms and the policy
```

Spotify's refresh token and the Soloist API key are **only** stored in the system keyring. If the keyring isn't available, the session lasts until you close Jack45, and the app tells you so.

## Development

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release
```

The tests run by themselves on every change, on Linux and Windows ([.github/workflows/pruebas.yml](.github/workflows/pruebas.yml)). To propose a change, read the [contributing guide](CONTRIBUTING.md) (in Spanish). It also explains how to add a language.

### Building for Windows

From Linux, with the MinGW-w64 cross compiler:

```bash
sudo apt install gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
scripts/package.sh windows
```

The Windows icon is generated at build time from `assets/brand/icono-app.svg` and embedded in the `.exe` (see `crates/jack45-app/build.rs`). On Windows you can also build directly with `cargo build --release -p jack45-app`. To make the result open the installer, rename `jack45.exe` to `Jack45-Setup.exe` or open it with `--setup`.

### Measuring performance

To measure performance (it needs an X server, such as Xvfb, plus xdotool and python3):

```bash
cargo build --release -p jack45-ui --example virtual_list
scripts/bench.sh 240 > results.csv
```

The technical documentation is in Spanish:

- Architecture: [docs/architecture.md](docs/architecture.md).
- Design: [docs/design.md](docs/design.md).
- Measurements: [docs/performance.md](docs/performance.md).
- Decisions: [docs/adr/](docs/adr/).
- Roadmap: [docs/roadmap.md](docs/roadmap.md).

## Privacy

Jack45 has no telemetry, analytics or trackers. It only connects to Spotify (`accounts.spotify.com`, `api.spotify.com` and its image CDNs) and to Soloist on your own computer. Covers are only kept in memory.

The details are in the [privacy policy](PRIVACIDAD.en.md). To use the program you have to accept it together with the [terms of use](ACUERDO.en.md); you can read both in Settings. Contact: gumcraftlabs@gmail.com.

## Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

The application to SignPath Foundation is in progress; until then, executables are not signed. Only executables that GitHub Actions builds from this repository are signed, and every signature is approved by hand.

- Committers and reviewers: [GumcraftLabs](https://github.com/GumcraftLabs).
- Approvers: [GumcraftLabs](https://github.com/GumcraftLabs), the repository owner.
- Privacy: see [above](#privacy) and the [privacy policy](PRIVACIDAD.en.md).

The full policy is at [gumcraftlabs.github.io/jack45/en/code-signing/](https://gumcraftlabs.github.io/jack45/en/code-signing/).

## License

You can use Jack45's code under the [MIT](LICENSE-MIT) or the [Apache-2.0](LICENSE-APACHE) license, at your option. Unless you state otherwise, anything you submit for inclusion in Jack45 is licensed under both, without any additional terms or conditions.

The name “Jack45” and its logo aren't covered by those licenses: [MARCA.en.md](MARCA.en.md) explains what you can do with them.

- The Besley typeface is distributed under the SIL Open Font License 1.1 (`assets/fonts/OFL-Besley.txt`).
- `vendor/iced_tiny_skia` is a patched copy of Iced's software renderer, under the MIT license (`vendor/iced_tiny_skia/LICENSE`).
- Credits for every library inside the program are in [assets/legal/avisos-de-terceros.txt](assets/legal/avisos-de-terceros.txt). You can also open them from Settings, under “View licenses”.

Spotify, Spotify Soloist and their logos are trademarks of Spotify AB. The logo in `assets/spotify/` isn't covered by Jack45's licenses either: it only identifies Spotify content, and [its own note](assets/spotify/LEEME.md) (in Spanish) explains how it's used.
