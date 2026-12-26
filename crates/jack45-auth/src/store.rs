//! Almacenamiento de secretos.
//!
//! Jack45 guarda el refresh token de Spotify y la API key de Soloist solo en
//! el llavero del sistema (Secret Service, Keychain o Credential Manager).
//! Si el llavero no funciona, se usa [`SessionOnlyStore`]: nada se escribe
//! en disco y la interfaz avisa que habrá que conectar de nuevo al abrir.

use std::collections::HashMap;
use std::sync::Mutex;

pub const SERVICE: &str = "jack45";
pub const KEY_SPOTIFY_REFRESH: &str = "spotify-refresh-token";
pub const KEY_SOLOIST_API: &str = "soloist-api-key";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("el llavero del sistema no está disponible: {0}")]
    Unavailable(String),
    #[error("no se pudo usar el llavero: {0}")]
    Failed(String),
}

/// Operaciones bloqueantes: llamarlas fuera del hilo de interfaz y fuera
/// de los hilos del runtime asíncrono (`spawn_blocking`).
pub trait SecretStore: Send + Sync + std::fmt::Debug {
    fn load(&self, key: &str) -> Result<Option<String>, StoreError>;
    fn save(&self, key: &str, value: &str) -> Result<(), StoreError>;
    fn delete(&self, key: &str) -> Result<(), StoreError>;
    /// `false` si los secretos se pierden al cerrar Jack45.
    fn persistent(&self) -> bool;
}

#[derive(Debug, Default)]
pub struct KeyringStore;

impl KeyringStore {
    fn entry(key: &str) -> Result<keyring::Entry, StoreError> {
        keyring::Entry::new(SERVICE, key).map_err(map_keyring)
    }
}

fn map_keyring(e: keyring::Error) -> StoreError {
    match e {
        keyring::Error::PlatformFailure(_) | keyring::Error::NoStorageAccess(_) => {
            StoreError::Unavailable(e.to_string())
        }
        other => StoreError::Failed(other.to_string()),
    }
}

impl SecretStore for KeyringStore {
    fn load(&self, key: &str) -> Result<Option<String>, StoreError> {
        match Self::entry(key)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(map_keyring(e)),
        }
    }

    fn save(&self, key: &str, value: &str) -> Result<(), StoreError> {
        Self::entry(key)?.set_password(value).map_err(map_keyring)
    }

    fn delete(&self, key: &str) -> Result<(), StoreError> {
        match Self::entry(key)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(map_keyring(e)),
        }
    }

    fn persistent(&self) -> bool {
        true
    }
}

/// Secretos solo en memoria, mientras Jack45 está abierto.
#[derive(Debug, Default)]
pub struct SessionOnlyStore {
    values: Mutex<HashMap<String, String>>,
}

impl SecretStore for SessionOnlyStore {
    fn load(&self, key: &str) -> Result<Option<String>, StoreError> {
        let values = self
            .values
            .lock()
            .map_err(|_| StoreError::Failed("estado interno".into()))?;
        Ok(values.get(key).cloned())
    }

    fn save(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.values
            .lock()
            .map_err(|_| StoreError::Failed("estado interno".into()))?
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.values
            .lock()
            .map_err(|_| StoreError::Failed("estado interno".into()))?
            .remove(key);
        Ok(())
    }

    fn persistent(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_store_round_trip() {
        let s = SessionOnlyStore::default();
        assert_eq!(s.load("k").unwrap(), None);
        s.save("k", "v").unwrap();
        assert_eq!(s.load("k").unwrap().as_deref(), Some("v"));
        s.delete("k").unwrap();
        s.delete("k").unwrap();
        assert_eq!(s.load("k").unwrap(), None);
        assert!(!s.persistent());
    }
}
