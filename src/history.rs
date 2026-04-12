use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;

use crate::app::{AppError, AppResult};
use crate::model::{HistoryStore, ScanRecord};

pub fn append(record: &ScanRecord) -> AppResult<()> {
    let path = history_path();
    let Some(parent) = path.parent() else {
        return Err(AppError::new("history path has no parent directory"));
    };
    fs::create_dir_all(parent)?;

    let mut store = load_store()?;
    store.scans.push(record.clone());
    write_store(&path, &store)?;
    Ok(())
}

pub fn list(limit: usize) -> AppResult<Vec<ScanRecord>> {
    let mut scans = load_store()?.scans;
    scans.reverse();
    if scans.len() > limit {
        scans.truncate(limit);
    }
    Ok(scans)
}

fn load_store() -> AppResult<HistoryStore> {
    let path = history_path();
    if !path.exists() {
        return Ok(HistoryStore::default());
    }

    let raw = fs::read_to_string(&path)?;
    if raw.trim().is_empty() {
        return Ok(HistoryStore::default());
    }

    serde_json::from_str(&raw).map_err(|error| {
        AppError::new(format!(
            "failed to parse history file {}: {error}",
            path.display()
        ))
    })
}

fn write_store(path: &PathBuf, store: &HistoryStore) -> AppResult<()> {
    let tmp_path = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(store).map_err(AppError::from)?;
    fs::write(&tmp_path, body)?;
    fs::rename(&tmp_path, path).or_else(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            fs::remove_file(path)?;
            fs::rename(&tmp_path, path)
        } else {
            Err(error)
        }
    })?;
    Ok(())
}

fn history_path() -> PathBuf {
    cache_root().join("history.json")
}

fn cache_root() -> PathBuf {
    if let Ok(path) = env::var("RGD_CACHE_DIR") {
        return PathBuf::from(path);
    }
    if let Ok(path) = env::var("XDG_CACHE_HOME") {
        return PathBuf::from(path).join("rgd");
    }
    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home).join(".cache").join("rgd");
    }
    PathBuf::from(".rgd")
}
