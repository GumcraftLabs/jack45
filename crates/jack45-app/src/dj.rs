//! DJ Jack: sets de tu propia música, con una frase que cuenta qué viene.
//!
//! Límites, a propósito:
//! - No habla en voz alta ni mezcla: la política para desarrolladores de
//!   Spotify prohíbe encadenar, mezclar o superponer su contenido con otro
//!   audio. Las canciones suenan enteras, una tras otra, y Jack habla en
//!   pantalla.
//! - No descubre música nueva: las recomendaciones y los artistas
//!   relacionados ya no están disponibles para apps nuevas. Trabaja con lo
//!   que la API sí entrega: lo que más escuchas, lo que escuchaste hace poco,
//!   tus me gusta, lo nuevo de artistas que sigues y tus playlists.
//! - Cada frase dice algo cierto de las canciones que siguen; nada se
//!   inventa.
//!
//! Jack arma varios sets por adelantado y los manda juntos, como una sola
//! lista. No usa la cola de Spotify: lo encolado suena una vez y sale de la
//! lista, así que «anterior» se lo salta y vuelve a la última canción que no
//! era de la cola (comprobado con Soloist en Windows el 2026-12-25).
//!
//! La cola que armó Jack se guarda en disco a medida que suena, así un corte
//! de luz no la pierde. Una sesión nueva siempre arma sets nuevos, pero deja
//! la anterior detrás: «anterior» llega a ella.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};

use jack45_core::model::Track;
use jack45_core::uri::SpotifyUri;
use jack45_core::{Error, Result};
use jack45_spotify::SpotifyClient;

use crate::rng::Rng;

/// Canciones por set: unos 25 a 30 minutos.
pub const SET_LEN: usize = 8;
/// Un set con menos canciones no se arma.
const MIN_SET: usize = 3;
/// Artistas seguidos que se revisan para buscar lanzamientos.
const ARTISTS_TO_CHECK: usize = 6;
/// Sets que Jack tiene listos después del que suena.
const SETS_AHEAD: usize = 5;
/// Canciones de la sesión anterior que se guardan, y las que quedan detrás
/// de la que suena en cada orden.
pub const PAST_TRACKS: usize = 42;
/// Canciones como máximo en una orden de reproducción de DJ Jack: lo de
/// atrás, el set que suena y los que siguen. Spotify no publica un máximo.
pub const MAX_CONTEXT: usize = PAST_TRACKS + SET_LEN * (SETS_AHEAD + 1);
/// Pasado este punto de la canción, «anterior» la reinicia en vez de
/// retroceder. Es lo que hace Soloist (visto el 2026-12-25).
const RESTART_AFTER: Duration = Duration::from_secs(3);
/// Cuánto se espera a que suene lo pedido antes de volver a creerle al
/// motor sobre qué canción va.
const HEADING_TTL: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetKind {
    /// Lo que más escuchas (`/me/top/tracks`).
    Top,
    /// Me gusta que no están en lo último que escuchaste.
    Forgotten,
    /// Lo último que guardaste en Me gusta.
    RecentlySaved,
    /// El lanzamiento más reciente de artistas que sigues.
    NewReleases,
    /// Una de tus playlists.
    Playlist,
}

impl SetKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Top => "Lo que más escuchas",
            Self::Forgotten => "Me gusta olvidados",
            Self::RecentlySaved => "Recién guardadas",
            Self::NewReleases => "Lanzamientos",
            Self::Playlist => "Tu playlist",
        }
    }
}

/// Orden en que Jack alterna los sets.
const ROTATION: [SetKind; 5] = [
    SetKind::Top,
    SetKind::Forgotten,
    SetKind::NewReleases,
    SetKind::RecentlySaved,
    SetKind::Playlist,
];

#[derive(Debug, Clone)]
pub struct Release {
    pub artist: String,
    pub tracks: Vec<Track>,
}

/// Material del que salen los sets. Cada parte puede venir vacía si la API
/// no la entregó.
#[derive(Debug, Clone, Default)]
pub struct DjPool {
    pub top: Vec<Track>,
    pub recent: Vec<Track>,
    pub liked_latest: Vec<Track>,
    pub liked_more: Vec<Track>,
    pub releases: Vec<Release>,
    pub playlist: Option<(String, Vec<Track>)>,
}

impl DjPool {
    pub fn is_empty(&self) -> bool {
        self.top.is_empty()
            && self.liked_latest.is_empty()
            && self.liked_more.is_empty()
            && self.releases.is_empty()
            && self.playlist.as_ref().is_none_or(|(_, t)| t.is_empty())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DjSet {
    pub kind: SetKind,
    /// Lo que dice Jack antes del set.
    pub intro: String,
    pub tracks: Vec<Track>,
}

/// Sesión de DJ: elige sets sin repetir canciones.
#[derive(Debug, Clone)]
pub struct Dj {
    pool: DjPool,
    rng: Rng,
    played: HashSet<SpotifyUri>,
    turn: usize,
    sets: usize,
}

impl Dj {
    pub fn new(pool: DjPool, rng: Rng) -> Self {
        Self {
            pool,
            rng,
            played: HashSet::new(),
            turn: 0,
            sets: 0,
        }
    }

    /// Canciones que no deben volver a sonar en esta sesión.
    pub fn skip<'a>(&mut self, uris: impl IntoIterator<Item = &'a SpotifyUri>) {
        self.played.extend(uris.into_iter().cloned());
    }

    /// El próximo set de la rotación que tenga suficientes canciones
    /// nuevas. `None` cuando ya no queda material.
    pub fn next_set(&mut self) -> Option<DjSet> {
        for _ in 0..ROTATION.len() {
            let kind = ROTATION[self.turn % ROTATION.len()];
            self.turn += 1;
            if let Some(mut set) = self.build(kind) {
                for t in &set.tracks {
                    self.played.insert(t.uri.clone());
                }
                if self.sets == 0 {
                    set.intro = format!("Hola, soy Jack. {}", set.intro);
                }
                self.sets += 1;
                return Some(set);
            }
        }
        None
    }

    fn fresh(&self, tracks: &[Track]) -> Vec<Track> {
        let mut seen = HashSet::new();
        tracks
            .iter()
            .filter(|t| t.playable != Some(false))
            .filter(|t| !self.played.contains(&t.uri) && seen.insert(t.uri.clone()))
            .cloned()
            .collect()
    }

    fn build(&mut self, kind: SetKind) -> Option<DjSet> {
        let (intro, mut tracks) = match kind {
            SetKind::Top => (
                "Empezamos con lo que más escuchas últimamente.".to_string(),
                self.fresh(&self.pool.top),
            ),
            SetKind::Forgotten => {
                let recent: HashSet<_> = self.pool.recent.iter().map(|t| &t.uri).collect();
                let mut all = self.pool.liked_more.clone();
                all.extend(self.pool.liked_latest.iter().cloned());
                let candidates: Vec<Track> = self
                    .fresh(&all)
                    .into_iter()
                    .filter(|t| !recent.contains(&t.uri))
                    .collect();
                (
                    "Ahora, canciones que guardaste y que no aparecen en lo último que escuchaste."
                        .to_string(),
                    candidates,
                )
            }
            SetKind::RecentlySaved => (
                "Vamos con lo último que guardaste en Me gusta.".to_string(),
                self.fresh(&self.pool.liked_latest),
            ),
            SetKind::NewReleases => {
                let mut artists = Vec::new();
                let mut tracks = Vec::new();
                for r in &self.pool.releases {
                    let room = SET_LEN.saturating_sub(tracks.len());
                    let fresh: Vec<Track> = self.fresh(&r.tracks).into_iter().take(room).collect();
                    if fresh.is_empty() {
                        continue;
                    }
                    if !artists.contains(&r.artist) {
                        artists.push(r.artist.clone());
                    }
                    tracks.extend(fresh);
                }
                (
                    format!(
                        "Lo más reciente de artistas que sigues: {}.",
                        join_spanish(&artists)
                    ),
                    tracks,
                )
            }
            SetKind::Playlist => match &self.pool.playlist {
                Some((name, list)) => (
                    format!("Ahora, un recorrido por tu playlist «{name}»."),
                    self.fresh(list),
                ),
                None => (String::new(), Vec::new()),
            },
        };
        if tracks.len() < MIN_SET {
            return None;
        }
        // Lo último guardado y los lanzamientos van en su orden; el resto se
        // mezcla para que cada sesión suene distinta.
        if matches!(kind, SetKind::Top | SetKind::Forgotten | SetKind::Playlist) {
            self.rng.shuffle(&mut tracks);
        }
        tracks.truncate(SET_LEN);
        Some(DjSet {
            kind,
            intro,
            tracks,
        })
    }
}

/// Estado de DJ Jack en la app.
#[derive(Debug, Clone, Default)]
pub enum DjState {
    #[default]
    Off,
    Loading(std::time::Instant),
    On(Box<DjRun>),
    Failed(Error),
}

/// Una sesión en marcha: la sesión anterior, los sets de esta (los que ya
/// sonaron, el actual y los planificados) y por dónde va.
#[derive(Debug, Clone)]
pub struct DjRun {
    dj: Dj,
    /// La última cola de la sesión anterior.
    pub past: Vec<DjSet>,
    /// Sets de esta sesión, en orden.
    sets: Vec<DjSet>,
    /// El set que suena, dentro de `sets`.
    current: usize,
    /// El set más avanzado que ha sonado.
    reached: usize,
    /// Índice en `timeline` de la última canción que sonó.
    at: usize,
    /// Hasta dónde llega (sin incluirlo) la última lista enviada a Spotify.
    sent_end: usize,
    /// Lo último que se pidió y todavía no suena.
    heading: Option<(usize, Instant)>,
    /// Ya no quedan canciones nuevas para otro set.
    exhausted: bool,
    /// Ya se avisó que no queda material.
    told_end: bool,
}

/// Lo que cambió al sonar otra canción.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Follow {
    /// Empezó un set que no había sonado: su frase.
    pub started: Option<String>,
    /// La lista enviada se acaba y hay más sets: volver a mandarla desde
    /// esta canción.
    pub extend: Option<usize>,
    /// Suena la última y no queda material.
    pub ran_out: bool,
}

/// Qué hacer con «anterior».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    /// Que lo resuelva Spotify.
    Engine,
    /// Volver al comienzo de la canción.
    Restart,
    /// Sonar desde este índice de `timeline`.
    PlayAt(usize),
}

impl DjRun {
    /// Arma la sesión y sus primeros sets. Evita repetir canciones de la
    /// sesión anterior mientras alcance el material; si no alcanza, las
    /// permite antes que no sonar nada.
    pub fn start(pool: DjPool, rng: Rng, past: Vec<DjSet>) -> Option<Self> {
        let mut dj = Dj::new(pool.clone(), rng.clone());
        dj.skip(past.iter().flat_map(|s| s.tracks.iter().map(|t| &t.uri)));
        let (dj, first) = match dj.next_set() {
            Some(first) => (dj, first),
            None => {
                let mut dj = Dj::new(pool, rng);
                let first = dj.next_set()?;
                (dj, first)
            }
        };
        let at = past.iter().map(|s| s.tracks.len()).sum();
        let mut run = Self {
            dj,
            past,
            sets: vec![first],
            current: 0,
            reached: 0,
            at,
            sent_end: 0,
            heading: None,
            exhausted: false,
            told_end: false,
        };
        run.plan();
        Some(run)
    }

    /// Completa los sets que siguen al actual.
    fn plan(&mut self) {
        while !self.exhausted && self.sets.len() <= self.current + SETS_AHEAD {
            match self.dj.next_set() {
                Some(set) => self.sets.push(set),
                None => self.exhausted = true,
            }
        }
    }

    /// El set que suena.
    pub fn now(&self) -> Option<&DjSet> {
        self.sets.get(self.current)
    }

    /// El que sigue, si queda material.
    pub fn next(&self) -> Option<&DjSet> {
        self.sets.get(self.current + 1)
    }

    /// Canciones de la sesión anterior.
    pub fn past_len(&self) -> usize {
        self.past.iter().map(|s| s.tracks.len()).sum()
    }

    /// Dónde empieza un set dentro de `timeline`.
    fn start_of(&self, set: usize) -> usize {
        self.past_len()
            + self
                .sets
                .iter()
                .take(set)
                .map(|s| s.tracks.len())
                .sum::<usize>()
    }

    /// Dónde empieza el set actual dentro de `timeline`.
    pub fn now_start(&self) -> usize {
        self.start_of(self.current)
    }

    /// Dónde empieza el set siguiente dentro de `timeline`.
    pub fn next_start(&self) -> Option<usize> {
        self.next().map(|_| self.start_of(self.current + 1))
    }

    /// Todo, en orden: la sesión anterior y los sets de esta.
    fn timeline(&self) -> impl Iterator<Item = &SpotifyUri> {
        self.past
            .iter()
            .chain(&self.sets)
            .flat_map(|s| s.tracks.iter().map(|t| &t.uri))
    }

    /// La orden de reproducción para sonar desde `at` (índice en
    /// `timeline`): hasta `PAST_TRACKS` canciones detrás, para que
    /// «anterior» llegue a ellas, y lo que sigue por delante. Devuelve las
    /// URIs y la posición inicial.
    pub fn order(&mut self, at: usize) -> (Vec<SpotifyUri>, usize) {
        let all: Vec<SpotifyUri> = self.timeline().cloned().collect();
        let at = at.min(all.len().saturating_sub(1));
        let from = at
            .saturating_sub(PAST_TRACKS)
            .min(all.len().saturating_sub(MAX_CONTEXT));
        let to = (from + MAX_CONTEXT).min(all.len());
        self.sent_end = to;
        self.heading = Some((at, Instant::now()));
        (all[from..to].to_vec(), at - from)
    }

    /// Lo que se guarda: lo que sonó de esta sesión, con el set más
    /// avanzado entero.
    pub fn memory(&self, user: &str) -> DjMemory {
        DjMemory {
            user: user.to_owned(),
            sets: self.sets.iter().take(self.reached + 1).cloned().collect(),
        }
        .trimmed()
    }

    /// Dónde está una canción en `timeline`. Si se repite (una de la sesión
    /// anterior que volvió a tocar), la más cercana a `near`.
    fn find(&self, uri: &SpotifyUri, near: usize) -> Option<usize> {
        self.timeline()
            .enumerate()
            .filter(|(_, u)| *u == uri)
            .map(|(i, _)| i)
            .min_by_key(|i| i.abs_diff(near))
    }

    /// Lo pedido hace un momento que todavía no suena.
    fn pending(&self) -> Option<usize> {
        self.heading
            .filter(|(_, since)| since.elapsed() < HEADING_TTL)
            .map(|(i, _)| i)
    }

    /// Sigue la canción que suena, hacia adelante o hacia atrás. Una
    /// canción ajena (de la cola de la persona) no mueve nada.
    pub fn follow(&mut self, playing: &SpotifyUri) -> Follow {
        let near = self.pending().unwrap_or(self.at);
        let Some(i) = self.find(playing, near) else {
            return Follow::default();
        };
        if self.pending().is_some_and(|h| h != i) {
            // Aún suena la de antes de la orden.
            return Follow::default();
        }
        let changed = self.heading.take().is_some() || i != self.at;
        self.at = i;
        let mut out = Follow::default();
        if !changed {
            return out;
        }
        if i >= self.past_len() {
            let set = (0..self.sets.len())
                .rev()
                .find(|s| self.start_of(*s) <= i)
                .unwrap_or(0);
            self.current = set;
            if set > self.reached {
                self.reached = set;
                out.started = self.now().map(|s| s.intro.clone());
            }
            self.plan();
        }
        let total = self.start_of(self.sets.len());
        if total > self.sent_end && i + SET_LEN >= self.sent_end {
            out.extend = Some(i);
        }
        if self.exhausted && i + 1 == total && !self.told_end {
            self.told_end = true;
            out.ran_out = true;
        }
        out
    }

    /// Si «anterior» tiene adónde ir según la lista de Jack.
    pub fn can_go_back(&self, playing: &SpotifyUri) -> bool {
        self.find(playing, self.at).is_some_and(|i| i > 0)
    }

    /// Resuelve «anterior». Lo normal es que lo haga Spotify; cuando dice
    /// que no hay nada antes (la lista enviada empieza en esa canción) y
    /// Jack sí tiene algo detrás, se manda la lista desde la previa.
    pub fn back(&self, playing: &SpotifyUri, position: Duration, engine_can: bool) -> Back {
        if let Some(i) = self.pending() {
            // Varias pulsaciones seguidas: cada una cuenta.
            return Back::PlayAt(i.saturating_sub(1));
        }
        if engine_can {
            return Back::Engine;
        }
        match self.find(playing, self.at) {
            Some(i) if i > 0 => {
                if position > RESTART_AFTER {
                    Back::Restart
                } else {
                    Back::PlayAt(i - 1)
                }
            }
            _ => Back::Engine,
        }
    }
}

/// La última cola que armó Jack, guardada para la sesión siguiente. Solo
/// URIs, nombres y carátulas de canciones: nada secreto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DjMemory {
    /// Cuenta de Spotify dueña de la cola: otra cuenta no la ve.
    pub user: String,
    pub sets: Vec<DjSet>,
}

impl DjMemory {
    /// Los sets más recientes que caben en `PAST_TRACKS`, enteros.
    pub fn trimmed(mut self) -> Self {
        let mut total = 0;
        let keep = self
            .sets
            .iter()
            .rev()
            .take_while(|s| {
                total += s.tracks.len();
                total <= PAST_TRACKS
            })
            .count();
        self.sets.drain(..self.sets.len() - keep);
        self.sets.retain(|s| !s.tracks.is_empty());
        self
    }

    pub fn track_count(&self) -> usize {
        self.sets.iter().map(|s| s.tracks.len()).sum()
    }
}

/// Cuánto dura la última cola guardada. Los términos de Spotify (IV.3) solo
/// permiten guardar datos suyos de forma temporal.
pub const MEMORY_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Si la cola guardada ya venció, según la última vez que se escribió. Una
/// fecha futura (el reloj cambió) solo se acepta si es por menos de ese plazo.
fn expired(saved: SystemTime, now: SystemTime) -> bool {
    match now.duration_since(saved) {
        Ok(age) => age >= MEMORY_TTL,
        Err(ahead) => ahead.duration() >= MEMORY_TTL,
    }
}

/// Borra la cola guardada si venció. Se llama al abrir Jack45, aunque no haya
/// una cuenta conectada.
pub async fn expire_memory(path: PathBuf) {
    let Ok(saved) = tokio::fs::metadata(&path).await.and_then(|m| m.modified()) else {
        return;
    };
    if expired(saved, SystemTime::now()) {
        forget_memory(path).await;
    }
}

/// Lee la última cola. Sin archivo, si venció o si no se entiende, no hay cola.
pub async fn load_memory(path: PathBuf) -> Option<DjMemory> {
    expire_memory(path.clone()).await;
    let text = match tokio::fs::read_to_string(&path).await {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            tracing::warn!("no se pudo leer la última cola de DJ Jack: {e}");
            return None;
        }
    };
    match serde_json::from_str::<DjMemory>(&text) {
        Ok(m) => Some(m.trimmed()),
        Err(e) => {
            tracing::warn!("la última cola de DJ Jack no se entiende y se ignora: {e}");
            None
        }
    }
}

/// Guarda la cola en un archivo temporal, lo baja a disco y lo renombra:
/// un corte de luz deja la versión anterior o la nueva, nunca media.
pub async fn save_memory(path: PathBuf, memory: DjMemory) {
    let r = tokio::task::spawn_blocking(move || write_atomic(&path, &memory)).await;
    match r {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!("no se pudo guardar la cola de DJ Jack: {e}"),
        Err(e) => tracing::warn!("no se pudo guardar la cola de DJ Jack: {e}"),
    }
}

fn write_atomic(path: &Path, memory: &DjMemory) -> std::io::Result<()> {
    use std::io::Write;
    let text = serde_json::to_vec(memory)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&text)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&tmp, path)
}

/// Borra la cola guardada (al cerrar sesión).
pub async fn forget_memory(path: PathBuf) {
    if let Err(e) = tokio::fs::remove_file(&path).await
        && e.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("no se pudo borrar la cola de DJ Jack: {e}");
    }
}

/// «A», «A y B», «A, B y C».
fn join_spanish(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} y {last}", rest.join(", ")),
    }
}

/// Reúne el material. Cada fuente es opcional: si una falla (por ejemplo,
/// un permiso que la cuenta no dio), DJ Jack sigue con las demás.
pub async fn load_pool(api: SpotifyClient, me: Option<String>, mut rng: Rng) -> Result<DjPool> {
    let mut pool = DjPool {
        top: api.top_tracks().await.unwrap_or_default(),
        recent: api
            .recently_played()
            .await
            .map(|v| v.into_iter().map(|r| r.track).collect())
            .unwrap_or_default(),
        ..DjPool::default()
    };

    if let Ok(first) = api.saved_tracks(0).await {
        let total = first.total as usize;
        let page = first.items.len().max(1);
        pool.liked_latest = first.items;
        // Otra página al azar, para no quedarse siempre con lo más nuevo.
        if total > page {
            let pages = total.div_ceil(page);
            let pick = 1 + rng.below(pages - 1);
            if let Ok(more) = api.saved_tracks((pick * page) as u32).await {
                pool.liked_more = more.items;
            }
        }
    }

    if let Ok((mut artists, _)) = api.followed_artists(None).await {
        rng.shuffle(&mut artists);
        for artist in artists.into_iter().take(ARTISTS_TO_CHECK) {
            let Ok(albums) = api.artist_albums(&artist.uri, "album,single", 0).await else {
                continue;
            };
            // Las fechas vienen como «AAAA», «AAAA-MM» o «AAAA-MM-DD»: el
            // orden de texto sirve para elegir la más nueva.
            let Some(latest) = albums
                .items
                .into_iter()
                .max_by(|a, b| a.release_date.cmp(&b.release_date))
            else {
                continue;
            };
            if let Ok(tracks) = api.album_tracks(&latest, 0).await {
                pool.releases.push(Release {
                    artist: artist.name,
                    tracks: tracks.items.into_iter().take(2).collect(),
                });
            }
        }
        // Lo más nuevo primero.
        pool.releases.reverse();
    }

    if let Ok(lists) = api.my_playlists(0).await {
        // Solo las propias: desde 2026 la API no entrega los elementos de
        // playlists ajenas a apps en modo de desarrollo.
        let mut own: Vec<_> = lists
            .items
            .into_iter()
            .filter(|p| me.as_deref() == Some(p.owner_id.as_str()))
            .collect();
        if !own.is_empty() {
            let p = own.swap_remove(rng.below(own.len()));
            if let Ok(items) = api.playlist_tracks(&p.uri, 0).await {
                pool.playlist = Some((p.name, items.items));
            }
        }
    }

    if pool.is_empty() {
        return Err(Error::NotFound);
    }
    Ok(pool)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use jack45_core::model::ArtistRef;
    use std::time::Duration;

    fn t(n: u32) -> Track {
        Track {
            uri: SpotifyUri::parse(&format!("spotify:track:t{n}")).unwrap(),
            name: format!("Canción {n}"),
            artists: vec![ArtistRef {
                uri: SpotifyUri::parse("spotify:artist:a1").unwrap(),
                name: "A".into(),
            }],
            album: None,
            duration: Duration::from_secs(180),
            explicit: false,
            playable: None,
        }
    }

    fn range(a: u32, b: u32) -> Vec<Track> {
        (a..b).map(t).collect()
    }

    #[test]
    fn sets_rotate_greet_once_and_never_repeat_songs() {
        let pool = DjPool {
            top: range(0, 20),
            recent: range(0, 5),
            liked_latest: range(10, 40),
            liked_more: range(40, 60),
            releases: vec![
                Release {
                    artist: "Uno".into(),
                    tracks: range(100, 102),
                },
                Release {
                    artist: "Dos".into(),
                    tracks: range(102, 104),
                },
                Release {
                    artist: "Tres".into(),
                    tracks: range(104, 106),
                },
            ],
            playlist: Some(("Domingo".into(), range(200, 230))),
        };
        let mut dj = Dj::new(pool, Rng::new(3));
        let mut seen = HashSet::new();
        let mut kinds = Vec::new();
        while let Some(set) = dj.next_set() {
            assert!(set.tracks.len() >= MIN_SET && set.tracks.len() <= SET_LEN);
            for tr in &set.tracks {
                assert!(seen.insert(tr.uri.clone()), "se repitió {}", tr.uri);
            }
            if kinds.is_empty() {
                assert!(set.intro.starts_with("Hola, soy Jack. "));
            } else {
                assert!(!set.intro.contains("Hola"));
            }
            kinds.push(set.kind);
        }
        assert_eq!(&kinds[..5], &ROTATION);
        let releases = kinds.iter().filter(|k| **k == SetKind::NewReleases).count();
        assert_eq!(
            releases, 1,
            "seis canciones de lanzamientos caben en un set"
        );
    }

    #[test]
    fn forgotten_skips_recent_plays_and_release_intro_names_artists() {
        let pool = DjPool {
            recent: range(0, 10),
            liked_latest: range(0, 14),
            releases: vec![
                Release {
                    artist: "Uno".into(),
                    tracks: range(100, 101),
                },
                Release {
                    artist: "Dos".into(),
                    tracks: range(101, 102),
                },
                Release {
                    artist: "Tres".into(),
                    tracks: range(102, 103),
                },
            ],
            ..DjPool::default()
        };
        let mut dj = Dj::new(pool, Rng::new(9));
        let first = dj.next_set().unwrap();
        assert_eq!(first.kind, SetKind::Forgotten);
        assert!(
            first
                .tracks
                .iter()
                .all(|tr| !range(0, 10).iter().any(|r| r.uri == tr.uri))
        );
        let second = dj.next_set().unwrap();
        assert_eq!(second.kind, SetKind::NewReleases);
        assert_eq!(
            second.intro,
            "Lo más reciente de artistas que sigues: Uno, Dos y Tres."
        );
    }

    fn set(kind: SetKind, a: u32, b: u32) -> DjSet {
        DjSet {
            kind,
            intro: format!("Set {a}"),
            tracks: range(a, b),
        }
    }

    fn uri(n: u32) -> SpotifyUri {
        t(n).uri
    }

    /// Lo que Spotify hace con una lista: «anterior» no pasa de su primera
    /// canción. Con `rejects_offset`, no acepta empezar a mitad de ella.
    struct Player {
        list: Vec<SpotifyUri>,
        index: usize,
        rejects_offset: bool,
    }

    impl Player {
        fn new(rejects_offset: bool) -> Self {
            Self {
                list: Vec::new(),
                index: 0,
                rejects_offset,
            }
        }

        fn play(&mut self, run: &mut DjRun, at: usize) -> Follow {
            let (list, start) = run.order(at);
            assert!(list.len() <= MAX_CONTEXT);
            (self.list, self.index) = if self.rejects_offset {
                (list[start..].to_vec(), 0)
            } else {
                (list, start)
            };
            run.follow(&self.now())
        }

        fn now(&self) -> SpotifyUri {
            self.list[self.index].clone()
        }

        fn next(&mut self, run: &mut DjRun) -> Follow {
            self.index += 1;
            let f = run.follow(&self.now());
            if let Some(at) = f.extend {
                let song = self.now();
                self.play(run, at);
                assert_eq!(self.now(), song, "extender no cambia la canción");
            }
            f
        }

        fn back(&mut self, run: &mut DjRun) {
            match run.back(&self.now(), Duration::ZERO, self.index > 0) {
                Back::Engine => {
                    self.index = self.index.saturating_sub(1);
                    run.follow(&self.now());
                }
                Back::PlayAt(i) => {
                    self.play(run, i);
                }
                Back::Restart => panic!("recién empezó: debía retroceder"),
            }
        }
    }

    /// Una sesión con 8 canciones de la anterior detrás, y su primera
    /// canción.
    pub(crate) fn run_with_past() -> (DjRun, SpotifyUri) {
        let pool = DjPool {
            top: range(100, 150),
            liked_latest: range(200, 250),
            liked_more: range(300, 350),
            playlist: Some(("Domingo".into(), range(400, 450))),
            ..DjPool::default()
        };
        let run = DjRun::start(pool, Rng::new(4), vec![set(SetKind::Top, 0, 8)]).unwrap();
        let first = run.now().unwrap().tracks[0].uri.clone();
        (run, first)
    }

    fn all(run: &DjRun) -> Vec<SpotifyUri> {
        run.timeline().cloned().collect()
    }

    /// El error visto en Windows: en la cuarta canción del segundo set,
    /// «anterior» volvía a la última del primero.
    #[test]
    fn going_back_from_an_advanced_set_visits_every_song() {
        for rejects_offset in [false, true] {
            let (mut run, first) = run_with_past();
            let mut p = Player::new(rejects_offset);
            let start = run.now_start();
            p.play(&mut run, start);
            assert_eq!(p.now(), first);
            for _ in 0..11 {
                p.next(&mut run);
            }
            let songs = all(&run);
            assert_eq!(p.now(), songs[start + 11]);
            assert_eq!(run.now_start(), start + 8, "cuarta del segundo set");
            for i in (0..start + 11).rev() {
                assert!(run.can_go_back(&p.now()));
                p.back(&mut run);
                assert_eq!(p.now(), songs[i], "sin offset: {rejects_offset}");
            }
            assert_eq!(p.now(), uri(0), "llega al comienzo de la anterior");
            assert!(!run.can_go_back(&p.now()));
            // Y hacia adelante vuelve por el mismo camino.
            for song in &songs[1..start + 12] {
                p.next(&mut run);
                assert_eq!(&p.now(), song);
            }
        }
    }

    #[test]
    fn sets_start_once_and_the_list_grows_until_the_music_runs_out() {
        for rejects_offset in [false, true] {
            let (mut run, _) = run_with_past();
            let mut p = Player::new(rejects_offset);
            let start = run.now_start();
            p.play(&mut run, start);
            let (mut heard, mut intros, mut ended) = (vec![p.now()], 0, 0);
            while p.index + 1 < p.list.len() {
                let f = p.next(&mut run);
                heard.push(p.now());
                intros += usize::from(f.started.is_some());
                ended += usize::from(f.ran_out);
            }
            assert_eq!(heard, all(&run)[start..], "suena todo, una vez y en orden");
            assert!(
                heard.len() > MAX_CONTEXT,
                "hubo que mandar más de una lista"
            );
            assert_eq!((intros, ended), (run.sets.len() - 1, 1));
            assert!(run.next().is_none());
        }
    }

    #[test]
    fn going_back_shows_the_earlier_set_without_greeting_again() {
        let (mut run, _) = run_with_past();
        let mut p = Player::new(false);
        let start = run.now_start();
        p.play(&mut run, start);
        for _ in 0..7 {
            assert_eq!(p.next(&mut run), Follow::default());
        }
        assert!(p.next(&mut run).started.is_some());
        p.back(&mut run);
        assert_eq!(run.now_start(), start);
        assert_eq!(p.next(&mut run).started, None);
        // Lo guardado llega hasta el set más avanzado que sonó.
        assert_eq!(run.memory("persona").sets.len(), 2);
    }

    #[test]
    fn previous_restarts_late_in_the_song_and_counts_every_press() {
        let (mut run, first) = run_with_past();
        let start = run.now_start();
        run.order(start);
        run.follow(&first);
        let late = Duration::from_secs(43);
        assert_eq!(run.back(&first, late, false), Back::Restart);
        assert_eq!(run.back(&first, late, true), Back::Engine);
        assert_eq!(
            run.back(&first, Duration::ZERO, false),
            Back::PlayAt(start - 1)
        );
        // Otra pulsación antes de que suene lo pedido.
        run.order(start - 1);
        assert_eq!(
            run.follow(&first),
            Follow::default(),
            "aún suena la de antes"
        );
        assert_eq!(run.back(&first, late, false), Back::PlayAt(start - 2));
        // Una canción que la persona agregó a la cola es cosa de Spotify.
        run.order(start);
        run.follow(&first);
        assert_eq!(run.follow(&uri(999)), Follow::default());
        assert_eq!(run.back(&uri(999), Duration::ZERO, true), Back::Engine);
    }

    #[test]
    fn new_session_avoids_past_songs_and_keeps_them_behind() {
        let pool = DjPool {
            top: range(0, 16),
            ..DjPool::default()
        };
        let past = vec![set(SetKind::Top, 0, 8)];
        let mut run = DjRun::start(pool, Rng::new(4), past).unwrap();
        let now = run.now().unwrap().tracks.clone();
        assert!(now.iter().all(|tr| !range(0, 8).contains(tr)));
        let (uris, start) = run.order(run.now_start());
        assert_eq!(start, 8, "empieza en el set nuevo");
        assert_eq!(uris[..8], (0..8).map(uri).collect::<Vec<_>>()[..]);
        // Una canción de la sesión anterior: la misma lista, desde ella.
        assert_eq!(run.order(3), (uris, 3));
    }

    #[test]
    fn new_session_repeats_past_songs_only_when_nothing_else_is_left() {
        let pool = DjPool {
            top: range(0, 8),
            ..DjPool::default()
        };
        let run = DjRun::start(pool, Rng::new(4), vec![set(SetKind::Top, 0, 8)]).unwrap();
        assert_eq!(run.now().unwrap().tracks.len(), 8);
        assert!(DjRun::start(DjPool::default(), Rng::new(4), Vec::new()).is_none());
    }

    #[test]
    fn memory_keeps_whole_recent_sets_and_round_trips() {
        let sets: Vec<DjSet> = (0..7)
            .map(|i| set(SetKind::Top, i * 8, i * 8 + 8))
            .collect();
        let m = DjMemory {
            user: "persona".into(),
            sets,
        }
        .trimmed();
        assert_eq!(m.track_count(), 40);
        assert_eq!(m.sets[0].tracks[0].uri, uri(16));
        let text = serde_json::to_string(&m).unwrap();
        assert!(text.contains(r#""kind":"top""#));
        assert_eq!(serde_json::from_str::<DjMemory>(&text).unwrap(), m);
    }

    #[test]
    fn memory_is_saved_atomically_and_forgotten() {
        let dir = std::env::temp_dir().join(format!("jack45-dj-{}", std::process::id()));
        let path = dir.join("dj-jack.json");
        let m = DjMemory {
            user: "persona".into(),
            sets: vec![set(SetKind::Forgotten, 1, 4)],
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async {
            assert_eq!(load_memory(path.clone()).await, None);
            save_memory(path.clone(), m.clone()).await;
            assert!(!path.with_extension("json.tmp").exists());
            assert_eq!(load_memory(path.clone()).await, Some(m));
            std::fs::write(&path, "{ roto").unwrap();
            assert_eq!(load_memory(path.clone()).await, None);
            forget_memory(path.clone()).await;
            assert!(!path.exists());
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn memory_expires_after_a_week() {
        let day = Duration::from_secs(24 * 60 * 60);
        let now = SystemTime::now();
        assert!(!expired(now, now));
        assert!(!expired(now - day * 6, now));
        assert!(expired(now - day * 7, now));
        // El reloj se atrasó: poco se perdona, mucho no.
        assert!(!expired(now + day, now));
        assert!(expired(now + day * 30, now));

        let dir = std::env::temp_dir().join(format!("jack45-dj-vence-{}", std::process::id()));
        let path = dir.join("dj-jack.json");
        let m = DjMemory {
            user: "persona".into(),
            sets: vec![set(SetKind::Top, 1, 4)],
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async {
            save_memory(path.clone(), m.clone()).await;
            expire_memory(path.clone()).await;
            assert_eq!(load_memory(path.clone()).await, Some(m));
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(now - day * 8)
                .unwrap();
            assert_eq!(load_memory(path.clone()).await, None);
            assert!(!path.exists(), "la cola vencida se borra del disco");
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn empty_pool_gives_no_set() {
        let mut dj = Dj::new(DjPool::default(), Rng::new(1));
        assert!(dj.next_set().is_none());
        assert!(DjPool::default().is_empty());
    }
}
