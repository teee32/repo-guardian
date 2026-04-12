use crate::error::AppResult;
use serde::Deserialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    pub cache_ttl_secs: Option<u64>,
    pub github_token: Option<String>,
    pub github_api_base: Option<String>,
    pub cache_dir: Option<PathBuf>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            cache_ttl_secs: Some(3_600),
            github_token: env::var("GITHUB_TOKEN").ok(),
            github_api_base: Some("https://api.github.com".to_string()),
            cache_dir: None,
        }
    }
}

impl AppConfig {
    pub fn load() -> AppResult<Self> {
        let mut config = Self::default();
        for path in candidate_paths() {
            if path.exists() {
                let content = fs::read_to_string(&path)?;
                let parsed: Self = toml::from_str(&content)?;
                config.merge(parsed);
                break;
            }
        }
        Ok(config)
    }

    pub fn cache_ttl(&self) -> u64 {
        self.cache_ttl_secs.unwrap_or(3_600)
    }

    pub fn github_api_base(&self) -> &str {
        self.github_api_base
            .as_deref()
            .unwrap_or("https://api.github.com")
    }

    pub fn cache_root(&self) -> PathBuf {
        if let Some(path) = &self.cache_dir {
            return path.clone();
        }

        if let Ok(value) = env::var("REPO_GUARDIAN_CACHE_DIR") {
            return PathBuf::from(value);
        }

        if let Ok(path) = env::var("XDG_CACHE_HOME") {
            return Path::new(&path).join("repo-guardian");
        }

        if let Ok(home) = env::var("HOME") {
            return Path::new(&home).join(".cache").join("repo-guardian");
        }

        PathBuf::from(".repo-guardian-cache")
    }

    fn merge(&mut self, other: Self) {
        if other.cache_ttl_secs.is_some() {
            self.cache_ttl_secs = other.cache_ttl_secs;
        }
        if other.github_token.is_some() {
            self.github_token = other.github_token;
        }
        if other.github_api_base.is_some() {
            self.github_api_base = other.github_api_base;
        }
        if other.cache_dir.is_some() {
            self.cache_dir = other.cache_dir;
        }
    }
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    paths.push(PathBuf::from(".repo-guardian.toml"));
    if let Ok(value) = env::var("REPO_GUARDIAN_CONFIG") {
        paths.push(PathBuf::from(value));
    }
    if let Ok(home) = env::var("HOME") {
        paths.push(Path::new(&home).join(".config/repo-guardian/config.toml"));
    }
    paths
}
