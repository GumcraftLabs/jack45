# Diseño

La fuente de verdad visual es la skill de marca `jack45-brand`. Este documento explica cómo se aplica en la app nativa. Los tokens viven en `crates/jack45-ui/src/theme.rs` y ningún widget define colores por su cuenta.

## Principios

- **Serenidad visual.** Ante la duda, se quita un elemento.
- **Un solo protagonista por pantalla:** la carátula en Sonando, el título en Inicio, la lista en Biblioteca.
- **Distribución propia.** Navegación a la izquierda, contenido al centro, cola a la derecha y barra de reproducción abajo. No copia la disposición de Spotify.

## Color (tema oscuro)

| Token | Valor | Uso en la app |
| --- | --- | --- |
| Noche | `#0B1B1A` | Fondo de la ventana (≈60 %) |
| Telón | `#14302D` | Navegación, cola, barra de reproducción, tarjetas y menú (≈20 %) |
| Escarcha | `#F4F8F6` | Texto principal |
| Bruma | `#D5E6E1` | Texto suave y fondo de botones al pasar el cursor |
| Niebla | `#7FA8A1` | Texto secundario (subtítulos, duraciones) |
| Pino | `#1F5F57` | Rieles, separadores, selección y fondo de carátulas que aún no cargan |
| Luna | `#6FDCC6` | Acento: reproducir, progreso, selección, pista actual. Texto encima siempre en Noche |
| Ámbar | `#E9A05B` | Avisos que piden atención, uno por pantalla, con texto en Noche |

Contrastes:

| Texto sobre fondo | Contraste |
| --- | --- |
| Escarcha sobre Noche | 16,5:1 |
| Escarcha sobre Telón | 13,2:1 |
| Escarcha sobre Pino (navegación seleccionada) | 6,9:1 |
| Niebla sobre Noche | 6,8:1 |
| Niebla sobre Telón | 5,4:1 |
| Noche sobre Niebla (insignia «E») | 6,8:1 |
| Noche sobre Luna | 10,7:1 |
| Noche sobre Ámbar | 8,1:1 |

Todos superan 4,5:1. Se calcularon con la fórmula de luminancia relativa de WCAG 2.1.

## Tipografía

- **Besley 500**, incluida en el binario (OFL 1.1). Se usa solo en títulos propios de Jack45:
  - «Jack45»;
  - «Hola. Pon algo bueno.»;
  - nombres de secciones como «Tu biblioteca» o «A continuación».

  **Nunca** se usa en nombres de canciones, artistas, álbumes o playlists.
- **Fuente del sistema** (sans-serif por defecto) para todo lo demás, como recomienda Spotify y sin descargar nada.

| Nivel | Fuente | Tamaño |
| --- | --- | --- |
| Título grande | Besley 500 | 56 |
| Título | Besley 500 | 28 |
| Subtítulo de sección | Besley 500 | 20 |
| Título de contenido (álbum, playlist) | Sistema, seminegrita | 28 |
| Texto | Sistema | 15 |
| Etiqueta y botón | Sistema | 15 |
| Leyenda | Sistema | 13 |

## Forma

- **Radios:**

  | Elemento | Radio |
  | --- | --- |
  | Controles | 8 px |
  | Tarjetas | 12 px |
  | Botón de reproducir | 18 px |
  | Carátulas chicas | 4 px |
  | Carátulas grandes (≥120 px) | 8 px |

- **Sin sombras ni degradados.** La profundidad sale de poner Telón sobre Noche. El fondo del menú contextual es Noche translúcida, un velo plano.
- **Íconos.** Son propios, de línea, sobre grilla de 24 px, con trazo de 1,8 px y puntas y uniones redondas (`jack45-ui/src/icons.rs`). El color se aplica al mostrarlos.
- **Zonas de clic.** Todos los botones de ícono miden 44×44 px. Las filas miden 56 px.

## Logo

- Se usan los SVG aprobados de `assets/brand/` sin modificar:
  - `logo-escarcha.svg` en la navegación, a 120 px de ancho (el mínimo es 96);
  - `simbolo-escarcha.svg` en la bienvenida y en Acerca de;
  - `icono-app.svg` como ícono de ventana.
- El sombrero solo se inclina en el loader.

## Loader

`jack45-ui/src/loader.rs` dibuja el sombrero y el bigote con los trazados originales y aplica los keyframes de `docs/loader-reference.html`:

| Fase | Duración | Qué pasa |
| --- | --- | --- |
| Giro | 1,33 s | El bigote da 360° sobre su eje (64, 98), lento al partir y rápido al final |
| Asiento | 0,75 s | La punta golpea el sombrero, que sube 5 px y se inclina 11° sobre (112, 67), y rebota a −2° y +1° |
| Pausa | 1,5 s | Nada se mueve |

El bigote lleva un trazo de 4 px del color de fondo con unión redonda, igual que el original.

Se muestra solo si la espera supera los 400 ms. Queda quieto con «Reducir movimiento» y no anima con la ventana minimizada. Durante la pausa la app no dibuja cuadros: programa un único despertar.

## Atribución de Spotify

Todo contenido de Spotify va con su marca:

- **Inicio, Buscar, Tu biblioteca y DJ Jack:** el logo completo, a la derecha del título.
- **Álbum, playlist, artista y Sonando:** el logo completo y el enlace «Abrir en Spotify», que abre `open.spotify.com` en el navegador.
- **Mini reproductor:** el logo completo, que a la vez es ese enlace.
- **Barra inferior:** el ícono solo, porque el logo completo no cabe.

El logo va completo (ícono y nombre), con 70 px de ancho y 10 px libres alrededor: blanco en el tema oscuro y negro en el claro. El verde no se usa porque Spotify solo lo permite sobre blanco o negro puros. Los archivos y sus condiciones están en `assets/spotify/LEEME.md`. Las carátulas se muestran sin recortar: si una no es cuadrada, se ve entera y al centro de su espacio (`widgets::cover`, con `ContentFit::Contain`).

## Voz

Los textos de la app están en `jack45-ui/src/copy/`, un archivo por idioma (español e inglés). Hablan poco y de tú, sin signos de exclamación ni códigos de error. Algunos ejemplos:

- **Bienvenida:** «Hola. Pon algo bueno.»
- **Carga:** «Un momento. Ya suena.»
- **Error de red:** «Se cortó la conexión. Tu cola sigue aquí.»
- **Sin Premium:** «Para reproducir necesitas Spotify Premium.»
- **Lista vacía:** «Aún no hay nada. Busca una canción y empezamos.»
- **Descriptor:** «Cliente de escritorio para Spotify». Aviso: «Jack45 es independiente y no está afiliado a Spotify.»

En inglés se mantiene la voz: «Hello. Put on something good.», «The connection dropped. Your queue is still here.» Se adapta, no se traduce palabra por palabra.

Las pruebas verifican que ningún texto tenga exclamaciones, que en el archivo en inglés no quede español y que los mensajes de error no digan «Error» ni muestren códigos HTTP.

## Accesibilidad

- Iced 0.14 no expone la interfaz a lectores de pantalla (ver ADR 0001).
- Mientras tanto:
  - todas las acciones de reproducción y navegación tienen atajo de teclado (lista en Ajustes);
  - todos los íconos tienen tooltip con su nombre;
  - la selección se marca con borde además de color;
  - la pista actual se marca en Luna;
  - el contenido explícito lleva la insignia «E».
- El campo de búsqueda recibe el foco con Ctrl+K.
