use crate::error::AppResult;
use crate::model::{HistoryEntry, ScanReport};
use crate::time::now_unix_secs;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct CacheStore {
    root: PathBuf,
}

#[derive(Debug, Clone)]
pub struct CacheHit<T> {
    pub value: T,
    pub fresh: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheEnvelope<T> {
    saved_at: u64,
    value: T,
}

impl CacheStore {
    pub fn new(root: PathBuf) -> AppResult<Self> {
        fs::create_dir_all(root.join("api"))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn load<T>(
        &self,
        namespace: &str,
        key: &str,
        ttl_secs: u64,
    ) -> AppResult<Option<CacheHit<T>>>
    where
        T: DeserializeOwned,
    {
        let path = self.entry_path(namespace, key);
        if !path.exists() {
            return Ok(None);
        }

        let content = fs::read_to_string(path)?;
        let envelope: CacheEnvelope<T> = serde_json::from_str(&content)?;
        let fresh = now_unix_secs().saturating_sub(envelope.saved_at) <= ttl_secs;
        Ok(Some(CacheHit {
            value: envelope.value,
            fresh,
        }))
    }

    pub fn save<T>(&self, namespace: &str, key: &str, value: &T) -> AppResult<()>
    where
        T: Serialize,
    {
        let path = self.entry_path(namespace, key);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let envelope = CacheEnvelope {
            saved_at: now_unix_secs(),
            value,
        };
        fs::write(path, serde_json::to_vec_pretty(&envelope)?)?;
        Ok(())
    }

    pub fn load_history(&self) -> AppResult<Vec<HistoryEntry>> {
        let path = self.history_path();
        if !path.exists() {
            return Ok(Vec::new());
        }
        let content = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&content)?)
    }

    pub fn append_history(&self, report: &ScanReport) -> AppResult<()> {
        let mut history = self.load_history()?;
        history.push(HistoryEntry {
            scanned_at: report.scanned_at,
            target: report.target.display.clone(),
            overall_score: report.overall_score,
            mode: report.target.mode.clone(),
        });
        if history.len() > 100 {
            let drain = history.len() - 100;
            history.drain(0..drain);
        }
        if let Some(parent) = self.history_path().parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(self.history_path(), serde_json::to_vec_pretty(&history)?)?;
        Ok(())
    }

    pub fn cache_scan_report(&self, report: &ScanReport) -> AppResult<()> {
        let key = sanitize_key(&report.target.display);
        self.save("reports", &key, report)
    }

    fn history_path(&self) -> PathBuf {
        self.root.join("history.json")
    }

    fn entry_path(&self, namespace: &str, key: &str) -> PathBuf {
        self.root
            .join(namespace)
            .join(format!("{}.json", sanitize_key(key)))
    }
}

fn sanitize_key(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{sanitize_key, CacheEnvelope, CacheStore};
    use crate::model::{
        CategoryScores, GitHubMetrics, LocalSummary, ScanReport, ScorecardSummary, TargetSummary,
    };
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn cache_load_marks_stale_after_ttl() {
        let cache = CacheStore::new(temp_path("ttl")).expect("cache");
        let path = cache.root().join("api/key.json");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("mkdir");
        }
        let envelope = CacheEnvelope {
            saved_at: 1,
            value: 42u32,
        };
        fs::write(path, serde_json::to_vec(&envelope).expect("json")).expect("write");
        let hit = cache
            .load::<u32>("api", "key", 0)
            .expect("load")
            .expect("hit");
        assert_eq!(hit.value, 42);
        assert!(!hit.fresh);
    }

    #[test]
    fn history_append_trims_to_latest_hundred() {
        let cache = CacheStore::new(temp_path("history")).expect("cache");
        for index in 0..105u64 {
            cache.append_history(&sample_report(index)).expect("append");
        }
        let history = cache.load_history().expect("history");
        assert_eq!(history.len(), 100);
        assert_eq!(history.first().map(|entry| entry.scanned_at), Some(5));
        assert_eq!(history.last().map(|entry| entry.scanned_at), Some(104));
    }

    #[test]
    fn sanitize_key_collapses_symbols() {
        assert_eq!(
            sanitize_key("https://github.com/openai/codex"),
            "https___github_com_openai_codex"
        );
    }

    fn sample_report(index: u64) -> ScanReport {
        ScanReport {
            scanned_at: index,
            target: TargetSummary {
                mode: "local".to_string(),
                display: format!("repo-{index}"),
                owner: None,
                repo: None,
                remote_url: None,
                local_path: None,
            },
            overall_score: 80,
            category_scores: CategoryScores {
                security: 80,
                community: 80,
                supply_chain: 80,
                maintenance: 80,
            },
            github: GitHubMetrics::default(),
            scorecard: ScorecardSummary {
                source: crate::model::DataSource::Fallback,
                score_out_of_ten: Some(8.0),
                normalized_score: 80,
                weak_checks: vec![],
                note: None,
            },
            local: LocalSummary::default(),
            findings: vec![],
            top_suggestions: vec![],
            fixes_applied: vec![],
            notes: vec![],
        }
    }

    fn temp_path(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let suffix = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("repo-guardian-cache-{label}-{suffix}"));
        let _ = std::fs::remove_dir_all(&path);
        path
    }
}
