//! Administración del proceso de Spotify Soloist.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use jack45_core::error::PlaybackError;
use tokio::process::{Child, Command};

/// Código de salida documentado para una versión caducada (90 días).
pub const EXIT_EXPIRED: i32 = 10;
const PORT_FILE: &str = "ws.port";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(20);
/// `CREATE_NO_WINDOW` de la API de Windows: el proceso no recibe consola.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone)]
pub struct SoloistLaunch {
    pub binary: PathBuf,
    pub device_name: String,
    /// API key personal de Soloist. Nunca se registra en logs.
    pub api_key: String,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    /// 0 = sin límite; si no, 100 MB como mínimo (requisito de Soloist).
    pub cache_size_mb: u32,
    pub initial_volume: Option<u8>,
}

impl std::fmt::Debug for SoloistLaunch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SoloistLaunch")
            .field("binary", &self.binary)
            .field("device_name", &self.device_name)
            .field("api_key", &"<redacted>")
            .field("data_dir", &self.data_dir)
            .finish_non_exhaustive()
    }
}

impl SoloistLaunch {
    /// Argumentos de línea de órdenes. La API key solo se puede entregar
    /// por argumento (`-k`); en Linux es visible para procesos del mismo
    /// equipo vía `/proc`. Ver docs/architecture.md.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec![
            "--device-name".into(),
            self.device_name.clone(),
            "--api-key".into(),
            self.api_key.clone(),
            "--ws".into(),
            "127.0.0.1:0".into(),
            "--data-dir".into(),
            self.data_dir.display().to_string(),
            "--cache-dir".into(),
            self.cache_dir.display().to_string(),
        ];
        let size = match self.cache_size_mb {
            0 => 0,
            n => n.max(100),
        };
        args.extend(["--cache-size".into(), size.to_string()]);
        if let Some(v) = self.initial_volume {
            args.extend(["--initial-volume".into(), v.min(100).to_string()]);
        }
        args
    }
}

#[derive(Debug)]
pub struct ManagedProcess {
    pub child: Child,
    pub ws_addr: SocketAddr,
}

/// Traduce el código de salida de Soloist a un error de dominio.
pub fn exit_error(code: Option<i32>) -> PlaybackError {
    match code {
        Some(EXIT_EXPIRED) => PlaybackError::EngineExpired,
        Some(c) => PlaybackError::EngineStart(format!("Soloist terminó con código {c}")),
        None => PlaybackError::EngineStart("Soloist terminó por una señal".into()),
    }
}

pub async fn spawn(launch: &SoloistLaunch) -> Result<ManagedProcess, PlaybackError> {
    if !launch.binary.is_file() {
        return Err(PlaybackError::EngineNotConfigured);
    }
    for dir in [&launch.data_dir, &launch.cache_dir] {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| PlaybackError::EngineStart(e.to_string()))?;
    }
    let port_file = launch.data_dir.join(PORT_FILE);
    // Un archivo de una ejecución anterior apuntaría a un puerto viejo.
    let _ = tokio::fs::remove_file(&port_file).await;

    let mut cmd = Command::new(&launch.binary);
    cmd.args(launch.args())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    // Soloist es un programa de consola: en Windows abriría su propia
    // ventana negra. Su salida ya se descarta, así que no hace falta.
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut child = cmd
        .spawn()
        .map_err(|e| PlaybackError::EngineStart(e.to_string()))?;

    let deadline = tokio::time::Instant::now() + STARTUP_TIMEOUT;
    let mut delay = Duration::from_millis(50);
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| PlaybackError::EngineStart(e.to_string()))?
        {
            return Err(exit_error(status.code()));
        }
        if let Some(port) = read_port(&port_file).await {
            return Ok(ManagedProcess {
                child,
                ws_addr: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            });
        }
        if tokio::time::Instant::now() >= deadline {
            let _ = child.start_kill();
            return Err(PlaybackError::EngineStart(
                "Soloist no abrió su puerto local a tiempo".into(),
            ));
        }
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(Duration::from_millis(500));
    }
}

/// Lee el puerto de `ws.port`. El formato documentado es el número del
/// puerto; se toleran espacios y saltos de línea.
pub async fn read_port(path: &Path) -> Option<u16> {
    let text = tokio::fs::read_to_string(path).await.ok()?;
    text.trim().parse().ok().filter(|p| *p != 0)
}

/// Pide a Soloist que termine (SIGTERM) y, si no lo hace, lo fuerza.
pub async fn stop(child: &mut Child) {
    #[cfg(unix)]
    if let Some(pid) = child
        .id()
        .and_then(|id| rustix::process::Pid::from_raw(id as i32))
    {
        let _ = rustix::process::kill_process(pid, rustix::process::Signal::TERM);
        if tokio::time::timeout(Duration::from_secs(3), child.wait())
            .await
            .is_ok()
        {
            return;
        }
    }
    let _ = child.kill().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch() -> SoloistLaunch {
        SoloistLaunch {
            binary: "/nonexistent/soloist".into(),
            device_name: "Jack45".into(),
            api_key: "k-secret".into(),
            data_dir: "/tmp/d".into(),
            cache_dir: "/tmp/c".into(),
            cache_size_mb: 50,
            initial_volume: Some(130),
        }
    }

    #[test]
    fn args_follow_documented_flags() {
        let a = launch().args();
        let pos = |f: &str| a.iter().position(|x| x == f).unwrap();
        assert_eq!(a[pos("--ws") + 1], "127.0.0.1:0");
        assert_eq!(a[pos("--cache-size") + 1], "100", "mínimo de Soloist");
        assert_eq!(a[pos("--initial-volume") + 1], "100");
        assert_eq!(a[pos("--device-name") + 1], "Jack45");
    }

    #[test]
    fn debug_hides_api_key() {
        assert!(!format!("{:?}", launch()).contains("k-secret"));
    }

    #[test]
    fn maps_exit_codes() {
        assert_eq!(exit_error(Some(10)), PlaybackError::EngineExpired);
        assert!(matches!(exit_error(Some(1)), PlaybackError::EngineStart(_)));
    }

    #[tokio::test]
    async fn missing_binary_is_not_configured() {
        assert_eq!(
            spawn(&launch()).await.unwrap_err(),
            PlaybackError::EngineNotConfigured
        );
    }

    #[tokio::test]
    async fn reads_port_file() {
        let dir = std::env::temp_dir().join(format!("jack45-port-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let f = dir.join("ws.port");
        tokio::fs::write(&f, "45123\n").await.unwrap();
        assert_eq!(read_port(&f).await, Some(45123));
        tokio::fs::write(&f, "nope").await.unwrap();
        assert_eq!(read_port(&f).await, None);
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
