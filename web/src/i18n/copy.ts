// Textos de la landing, en los dos idiomas. Las cifras salen de docs/performance.md.
export type Lang = 'es' | 'en';

const repo = 'https://github.com/GumcraftLabs/jack45';
const blob = `${repo}/blob/main`;

export const links = {
  repo,
  releases: `${repo}/releases/latest`,
  windows: `${repo}/releases/latest/download/Jack45-Setup.exe`,
  linux: `${repo}/releases/latest/download/jack45-setup`,
  sums: `${repo}/releases/latest/download/SHA256SUMS`,
  gumcraft: 'https://github.com/GumcraftLabs',
  mail: 'mailto:gumcraftlabs@gmail.com',
  soloist: 'https://developer.spotify.com/personal/documentation/soloist',
};

export const copy = {
  es: {
    htmlLang: 'es',
    title: 'Jack45 · Cliente de escritorio para Spotify',
    description:
      'Jack45 es un cliente de escritorio nativo para Spotify, escrito en Rust. Sin navegador ni Electron.',
    other: { label: 'English', href: 'en/' },
    nav: { features: 'Qué hace', numbers: 'Cifras', start: 'Empezar', code: 'Código' },
    hero: {
      title: 'Tu música, sin peso.',
      lead: 'Cliente de escritorio para Spotify. Nativo, escrito en Rust, sin navegador ni Electron.',
      windows: 'Descargar para Windows',
      linux: 'Descargar para Linux',
      meta: 'Gratis y de código abierto. Necesita Spotify Premium.',
      sums: 'Comprobar la descarga',
      disclaimer: 'Jack45 es independiente y no está afiliado a Spotify.',
    },
    features: {
      title: 'Lo que ya hace',
      items: [
        ['Suena aquí o en otro lado', 'Reproduce en tu equipo con Spotify Soloist o controla lo que suena en tu teléfono o un parlante con Spotify Connect.'],
        ['Tu biblioteca completa', 'Playlists, canciones, álbumes, artistas, podcasts y episodios. «Me gusta» entero, en orden o en aleatorio.'],
        ['DJ Jack', 'Sets armados con tu música: lo que más escuchas, me gusta olvidados y lo nuevo de los artistas que sigues. Habla en pantalla, nunca sobre la canción.'],
        ['Teclas multimedia', 'Reproducir, pausar, siguiente y anterior, también desde cualquier otra ventana.'],
        ['Mini reproductor', 'Siempre visible con Ctrl+M. Esc te devuelve.'],
        ['Claro u oscuro, español o inglés', 'Usa el idioma de tu sistema y se cambia en Ajustes.'],
      ],
    },
    numbers: {
      title: 'Medido, no prometido',
      lead: 'Jack45 sin sesión, en un AMD A6-7310 con renderizado por software.',
      items: [
        ['158 ms', 'para estar lista, con arranque en caliente'],
        ['25,2 MB', 'de memoria en reposo, en la bienvenida'],
        ['17,5 MB', 'con una lista de 10 000 filas'],
      ],
      note: 'Aún no hay cifras con una cuenta conectada ni reproduciendo.',
      more: 'Cómo se midió',
    },
    start: {
      title: 'Empieza en cinco pasos',
      lead: 'El asistente de instalación te acompaña en cada uno. No pide permisos de administrador.',
      steps: [
        'Crea tu propia app Personal en Spotify for Developers. Cada persona usa su propio Client ID.',
        'Pega su Client ID en el asistente.',
        'Conecta tu cuenta. Autorizas en tu navegador; Jack45 nunca ve tu contraseña.',
        'Elige dónde suena: en este equipo con Soloist o en tus otros dispositivos.',
        'Crea el acceso directo y abre Jack45.',
      ],
      soloist: 'Soloist se descarga aparte, desde su página oficial.',
      guide: 'Guía completa',
    },
    honest: {
      title: 'Hecho a la vista',
      items: [
        ['Tus llaves, en tu llavero', 'La sesión y la API key quedan en el llavero del sistema. Sin Client Secret y sin telemetría.'],
        ['Hecho con IA', 'Claude, de Anthropic, escribió el código, las pruebas y la documentación con Claude Code. Gumcraft Labs decidió qué construir y lo probó.'],
        ['Código abierto', 'Licencia MIT o Apache 2.0, a tu elección. Asistente para Windows y Linux; en macOS se compila desde el código.'],
      ],
    },
    footer: {
      by: 'Jack45 es un proyecto de',
      contact: 'Contacto',
      agreement: 'Acuerdo de uso',
      privacy: 'Privacidad',
      agreementHref: `${blob}/ACUERDO.md`,
      privacyHref: `${blob}/PRIVACIDAD.md`,
      perfHref: `${blob}/docs/performance.md`,
      guideHref: `${repo}#primeros-pasos`,
      disclaimer: 'Jack45 es independiente y no está afiliado a Spotify. Spotify es una marca de Spotify AB.',
    },
  },
  en: {
    htmlLang: 'en',
    title: 'Jack45 · Desktop client for Spotify',
    description:
      'Jack45 is a native desktop client for Spotify, written in Rust. No browser, no Electron.',
    other: { label: 'Español', href: '' },
    nav: { features: 'Features', numbers: 'Numbers', start: 'Get started', code: 'Code' },
    hero: {
      title: 'Your music, weightless.',
      lead: 'Desktop client for Spotify. Native, written in Rust, with no browser and no Electron.',
      windows: 'Download for Windows',
      linux: 'Download for Linux',
      meta: 'Free and open source. Requires Spotify Premium.',
      sums: 'Verify the download',
      disclaimer: 'Jack45 is independent and not affiliated with Spotify.',
    },
    features: {
      title: 'What it already does',
      items: [
        ['Plays here or elsewhere', 'Plays on your computer with Spotify Soloist, or controls what plays on your phone or a speaker with Spotify Connect.'],
        ['Your whole library', 'Playlists, songs, albums, artists, podcasts and episodes. All of Liked Songs, in order or shuffled.'],
        ['DJ Jack', 'Sets built from your music: what you play most, forgotten likes and new releases from artists you follow. It talks on screen, never over the song.'],
        ['Media keys', 'Play, pause, next and previous, even from any other window.'],
        ['Mini player', 'Always on top with Ctrl+M. Esc takes you back.'],
        ['Light or dark, English or Spanish', 'Follows your system language and changes in Settings.'],
      ],
    },
    numbers: {
      title: 'Measured, not promised',
      lead: 'Jack45 signed out, on an AMD A6-7310 with software rendering.',
      items: [
        ['158 ms', 'to be ready, warm start'],
        ['25.2 MB', 'of memory at rest, on the welcome screen'],
        ['17.5 MB', 'with a 10,000-row list'],
      ],
      note: 'There are no numbers yet with an account connected or while playing.',
      more: 'How it was measured',
    },
    start: {
      title: 'Get started in five steps',
      lead: 'The setup assistant walks you through each one. No administrator rights needed.',
      steps: [
        'Create your own Personal app on Spotify for Developers. Everyone uses their own Client ID.',
        'Paste its Client ID into the assistant.',
        'Connect your account. You authorize in your browser; Jack45 never sees your password.',
        'Choose where music plays: on this computer with Soloist, or on your other devices.',
        'Create the shortcut and open Jack45.',
      ],
      soloist: 'Soloist is downloaded separately, from its official page.',
      guide: 'Full guide',
    },
    honest: {
      title: 'Built in the open',
      items: [
        ['Your keys, in your keychain', 'The session and API key stay in the system keychain. No Client Secret and no telemetry.'],
        ['Made with AI', 'Claude, by Anthropic, wrote the code, tests and documentation with Claude Code. Gumcraft Labs decided what to build and tested it.'],
        ['Open source', 'MIT or Apache 2.0 license, your choice. Installer for Windows and Linux; on macOS, build it from source.'],
      ],
    },
    footer: {
      by: 'Jack45 is a project by',
      contact: 'Contact',
      agreement: 'Terms of use',
      privacy: 'Privacy',
      agreementHref: `${blob}/ACUERDO.en.md`,
      privacyHref: `${blob}/PRIVACIDAD.en.md`,
      perfHref: `${blob}/docs/performance.md`,
      guideHref: `${blob}/README.en.md#getting-started`,
      disclaimer: 'Jack45 is independent and not affiliated with Spotify. Spotify is a trademark of Spotify AB.',
    },
  },
} as const;
