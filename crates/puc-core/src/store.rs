//! Atomic JSON file storage inside the plugin data folder.
//!
//! Writes go to a temporary file first and are then renamed over the target, so
//! a crash mid-write cannot leave a half-written profile behind.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const MAX_STORE_BYTES: u64 = 8 * 1024 * 1024;

/// A storage failure.
#[derive(Debug)]
pub enum StoreError {
    /// The path was absolute or tried to leave the data folder.
    UnsafePath(String),
    /// Reading or writing failed.
    Io(io::Error),
    /// The file did not contain valid JSON.
    Json(serde_json::Error),
    /// The file did not contain valid TOML.
    TomlDe(toml::de::Error),
    /// A value could not be serialised to TOML.
    TomlSer(toml::ser::Error),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsafePath(path) => write!(f, "unsafe storage path '{path}'"),
            Self::Io(error) => write!(f, "storage I/O error: {error}"),
            Self::Json(error) => write!(f, "storage JSON error: {error}"),
            Self::TomlDe(error) => write!(f, "storage TOML error: {error}"),
            Self::TomlSer(error) => write!(f, "storage TOML error: {error}"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::TomlDe(error) => Some(error),
            Self::TomlSer(error) => Some(error),
            Self::UnsafePath(_) => None,
        }
    }
}

impl From<io::Error> for StoreError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl From<toml::de::Error> for StoreError {
    fn from(value: toml::de::Error) -> Self {
        Self::TomlDe(value)
    }
}

impl From<toml::ser::Error> for StoreError {
    fn from(value: toml::ser::Error) -> Self {
        Self::TomlSer(value)
    }
}

fn too_large(relative: &str) -> StoreError {
    StoreError::Io(io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{relative} is larger than the {MAX_STORE_BYTES} byte limit"),
    ))
}

/// A JSON store rooted at a directory.
#[derive(Debug, Clone)]
pub struct JsonStore {
    base: PathBuf,
}

impl JsonStore {
    /// Creates a store rooted at `base`.
    #[must_use]
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self { base: base.into() }
    }

    /// Returns the root directory.
    #[must_use]
    pub fn base(&self) -> &Path {
        &self.base
    }

    /// Creates the root directory if it does not exist.
    pub fn ensure_dir(&self) -> Result<(), StoreError> {
        fs::create_dir_all(&self.base)?;
        Ok(())
    }

    /// Reads a JSON value, returning `None` when the file does not exist.
    pub fn read<T: DeserializeOwned>(&self, relative: &str) -> Result<Option<T>, StoreError> {
        let path = self.resolve(relative)?;
        let length = match fs::metadata(&path) {
            Ok(metadata) => metadata.len(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(StoreError::Io(error)),
        };
        if length > MAX_STORE_BYTES {
            return Err(too_large(relative));
        }
        let bytes = fs::read(&path)?;
        if bytes.len() as u64 > MAX_STORE_BYTES {
            return Err(too_large(relative));
        }
        Ok(Some(serde_json::from_slice(&bytes)?))
    }

    /// Reads a JSON value or returns `T::default()` when the file is missing.
    pub fn read_or_default<T: DeserializeOwned + Default>(
        &self,
        relative: &str,
    ) -> Result<T, StoreError> {
        Ok(self.read(relative)?.unwrap_or_default())
    }

    /// Writes a JSON value atomically.
    pub fn write<T: Serialize>(&self, relative: &str, value: &T) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec_pretty(value)?;
        self.write_bytes(relative, &bytes)
    }

    /// Reads a UTF-8 text file, returning `None` when it does not exist.
    pub fn read_text(&self, relative: &str) -> Result<Option<String>, StoreError> {
        let path = self.resolve(relative)?;
        match fs::metadata(&path) {
            Ok(metadata) if metadata.len() > MAX_STORE_BYTES => Err(too_large(relative)),
            Ok(_) => {
                let text = fs::read_to_string(path).map_err(StoreError::Io)?;
                if text.len() as u64 > MAX_STORE_BYTES {
                    return Err(too_large(relative));
                }
                Ok(Some(text))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(StoreError::Io(error)),
        }
    }

    /// Writes a UTF-8 text file atomically.
    pub fn write_text(&self, relative: &str, text: &str) -> Result<(), StoreError> {
        self.write_bytes(relative, text.as_bytes())
    }

    /// Reads a TOML value, returning `None` when the file does not exist.
    pub fn read_toml<T: DeserializeOwned>(&self, relative: &str) -> Result<Option<T>, StoreError> {
        self.read_text(relative)?
            .map(|text| toml::from_str(&text).map_err(StoreError::TomlDe))
            .transpose()
    }

    /// Writes a TOML value atomically.
    pub fn write_toml<T: Serialize>(&self, relative: &str, value: &T) -> Result<(), StoreError> {
        let text = toml::to_string_pretty(value).map_err(StoreError::TomlSer)?;
        self.write_text(relative, &text)
    }

    fn write_bytes(&self, relative: &str, bytes: &[u8]) -> Result<(), StoreError> {
        if bytes.len() as u64 > MAX_STORE_BYTES {
            return Err(StoreError::Io(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{relative} would exceed the {MAX_STORE_BYTES} byte limit"),
            )));
        }
        let path = self.resolve(relative)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| StoreError::UnsafePath(relative.to_string()))?;
        let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temporary = path.with_file_name(format!(".{file_name}.{sequence}.tmp"));

        let written = (|| -> io::Result<()> {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(bytes)?;
            file.sync_all()
        })();
        if let Err(error) = written {
            let _ = fs::remove_file(&temporary);
            return Err(StoreError::Io(error));
        }

        if let Err(error) = fs::rename(&temporary, &path) {
            #[cfg(windows)]
            {
                // Windows refuses to replace an existing file with rename.
                let _ = fs::remove_file(&path);
                if fs::rename(&temporary, &path).is_ok() {
                    return Ok(());
                }
            }
            let _ = fs::remove_file(&temporary);
            return Err(StoreError::Io(error));
        }
        Ok(())
    }

    /// Returns `true` when the file exists.
    #[must_use]
    pub fn exists(&self, relative: &str) -> bool {
        self.resolve(relative).is_ok_and(|path| path.exists())
    }

    /// Removes a file, ignoring a missing file.
    pub fn remove(&self, relative: &str) -> Result<(), StoreError> {
        let path = self.resolve(relative)?;
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(StoreError::Io(error)),
        }
    }

    /// Lists JSON file stems inside a directory, sorted.
    pub fn list_json(&self, relative_dir: &str) -> Result<Vec<String>, StoreError> {
        let directory = self.resolve(relative_dir)?;
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(StoreError::Io(error)),
        };
        let mut names = Vec::new();
        for entry in entries.take(100_000) {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json")
                && let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
            {
                names.push(stem.to_string());
            }
        }
        names.sort();
        Ok(names)
    }

    /// Resolves a relative path, rejecting absolute paths and `..` components.
    pub fn resolve(&self, relative: &str) -> Result<PathBuf, StoreError> {
        let candidate = Path::new(relative);
        if relative.trim().is_empty() || candidate.is_absolute() {
            return Err(StoreError::UnsafePath(relative.to_string()));
        }
        for component in candidate.components() {
            match component {
                Component::Normal(_) => {}
                _ => return Err(StoreError::UnsafePath(relative.to_string())),
            }
        }
        Ok(self.base.join(candidate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Sample {
        name: String,
        value: u32,
    }

    fn temp_store() -> JsonStore {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("puc-core-store-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        JsonStore::new(path)
    }

    #[test]
    fn round_trips_values_and_creates_directories() {
        let store = temp_store();
        store.ensure_dir().unwrap();
        let value = Sample {
            name: "Alex".into(),
            value: 7,
        };
        store.write("players/abc.json", &value).unwrap();
        assert!(store.exists("players/abc.json"));
        assert_eq!(
            store.read::<Sample>("players/abc.json").unwrap(),
            Some(value)
        );
        assert_eq!(store.list_json("players").unwrap(), vec!["abc".to_string()]);
        assert!(
            store
                .read::<Sample>("players/missing.json")
                .unwrap()
                .is_none()
        );
        fs::remove_dir_all(store.base()).unwrap();
    }

    #[test]
    fn rejects_paths_that_escape_the_root() {
        let store = temp_store();
        assert!(matches!(
            store.resolve("../secret.json"),
            Err(StoreError::UnsafePath(_))
        ));
        assert!(matches!(
            store.resolve("/etc/passwd"),
            Err(StoreError::UnsafePath(_))
        ));
        assert!(matches!(
            store.resolve("./file.json"),
            Err(StoreError::UnsafePath(_))
        ));
    }

    #[test]
    fn malformed_json_is_reported() {
        let store = temp_store();
        store.ensure_dir().unwrap();
        let path = store.base().join("bad.json");
        fs::write(&path, b"{not json").unwrap();
        assert!(matches!(
            store.read::<Sample>("bad.json"),
            Err(StoreError::Json(_))
        ));
        fs::remove_dir_all(store.base()).unwrap();
    }

    #[test]
    fn overwriting_leaves_no_temporary_file() {
        let store = temp_store();
        store.ensure_dir().unwrap();
        store
            .write(
                "value.json",
                &Sample {
                    name: "a".into(),
                    value: 1,
                },
            )
            .unwrap();
        store
            .write(
                "value.json",
                &Sample {
                    name: "b".into(),
                    value: 2,
                },
            )
            .unwrap();
        let entries: Vec<String> = fs::read_dir(store.base())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
            .collect();
        assert_eq!(entries, vec!["value.json".to_string()]);
        fs::remove_dir_all(store.base()).unwrap();
    }
}
