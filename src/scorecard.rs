use crate::cache::CacheStore;
use crate::error::AppResult;
use crate::model::{DataSource, ScorecardSummary, WeakCheck};
use serde::{Deserialize, Serialize};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Deserialize, Serialize, Clone)]
struct ScorecardCliOutput {
    score: Option<f64>,
    #[serde(default)]
    checks: Vec<ScorecardCheck>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct ScorecardCheck {
    name: String,
    score: Option<f64>,
    #[serde(default)]
    reason: String,
}

pub fn inspect(
    cache: &CacheStore,
    cache_ttl_secs: u64,
    remote_url: Option<&str>,
    local_missing: usize,
) -> AppResult<ScorecardSummary> {
    inspect_with(
        cache,
        cache_ttl_secs,
        remote_url,
        local_missing,
        run_scorecard,
    )
}

fn inspect_with<F>(
    cache: &CacheStore,
    cache_ttl_secs: u64,
    remote_url: Option<&str>,
    local_missing: usize,
    runner: F,
) -> AppResult<ScorecardSummary>
where
    F: Fn(&str) -> Result<Output, String>,
{
    let Some(remote_url) = remote_url else {
        return Ok(fallback(
            local_missing,
            "scorecard skipped: no GitHub remote",
        ));
    };

    let cache_key = format!("scorecard-{remote_url}");
    if let Some(hit) = cache.load::<ScorecardCliOutput>("api", &cache_key, cache_ttl_secs)? {
        if hit.fresh {
            return Ok(from_output(hit.value, DataSource::Cache, None));
        }
    }

    match runner(remote_url) {
        Ok(output) if output.status.success() => {
            let parsed: ScorecardCliOutput = serde_json::from_slice(&output.stdout)?;
            cache.save("api", &cache_key, &parsed)?;
            Ok(from_output(parsed, DataSource::Live, None))
        }
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if let Some(hit) = cache.load::<ScorecardCliOutput>("api", &cache_key, u64::MAX)? {
                return Ok(from_output(
                    hit.value,
                    DataSource::StaleCache,
                    Some(format!("scorecard failed, reused stale cache: {stderr}")),
                ));
            }
            Ok(fallback(
                local_missing,
                &format!("scorecard unavailable: {stderr}"),
            ))
        }
        Err(error) => {
            if let Some(hit) = cache.load::<ScorecardCliOutput>("api", &cache_key, u64::MAX)? {
                return Ok(from_output(
                    hit.value,
                    DataSource::StaleCache,
                    Some(format!("scorecard fallback after command issue: {error}")),
                ));
            }
            Ok(fallback(local_missing, &error))
        }
    }
}

fn from_output(
    output: ScorecardCliOutput,
    source: DataSource,
    note: Option<String>,
) -> ScorecardSummary {
    let normalized_score = output
        .score
        .map(|value| (value * 10.0).round().clamp(0.0, 100.0) as u8)
        .unwrap_or(50);
    let weak_checks = output
        .checks
        .into_iter()
        .filter(|check| check.score.unwrap_or(10.0) < 7.0)
        .take(4)
        .map(|check| WeakCheck {
            name: check.name,
            score_out_of_ten: check.score,
            reason: check.reason,
        })
        .collect();

    ScorecardSummary {
        source,
        score_out_of_ten: output.score,
        normalized_score,
        weak_checks,
        note,
    }
}

fn fallback(local_missing: usize, note: &str) -> ScorecardSummary {
    let penalty = (local_missing as u8).saturating_mul(8);
    let normalized = 88u8.saturating_sub(penalty).max(35);
    ScorecardSummary {
        source: DataSource::Fallback,
        score_out_of_ten: Some(f64::from(normalized) / 10.0),
        normalized_score: normalized,
        weak_checks: Vec::new(),
        note: Some(note.to_string()),
    }
}

fn run_scorecard(remote_url: &str) -> Result<Output, String> {
    let mut child = Command::new("scorecard")
        .args(["--format", "json", "--repo", remote_url])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            format!("scorecard binary not found; using lightweight fallback ({error})")
        })?;

    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                return child
                    .wait_with_output()
                    .map_err(|error| format!("scorecard output failure: {error}"));
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(
                    "scorecard timed out after 8s; continuing with built-in heuristics".to_string(),
                );
            }
            Ok(None) => thread::sleep(Duration::from_millis(100)),
            Err(error) => return Err(format!("scorecard status failure: {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::inspect_with;
    use crate::cache::CacheStore;
    use crate::model::DataSource;
    use std::env;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn falls_back_without_remote() {
        let cache = CacheStore::new(temp_path("scorecard-no-remote")).expect("cache");
        let summary = inspect_with(&cache, 1, None, 2, |_remote| unreachable!()).expect("summary");
        assert!(matches!(summary.source, DataSource::Fallback));
        assert!(summary
            .note
            .unwrap_or_default()
            .contains("no GitHub remote"));
    }

    #[test]
    fn reuses_stale_cache_when_runner_fails() {
        let cache = CacheStore::new(temp_path("scorecard-stale")).expect("cache");
        let path = cache
            .root()
            .join("api")
            .join("scorecard_https___github_com_openai_codex.json");
        std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        std::fs::write(
            &path,
            serde_json::to_vec(&serde_json::json!({
                "saved_at": 1,
                "value": {
                    "score": 9.1,
                    "checks": [{
                        "name": "Binary-Artifacts",
                        "score": 5.0,
                        "reason": "missing release provenance"
                    }]
                }
            }))
            .expect("json"),
        )
        .expect("write cache");

        let summary = inspect_with(
            &cache,
            0,
            Some("https://github.com/openai/codex"),
            0,
            |_remote| Err("simulated failure".to_string()),
        )
        .expect("summary");

        assert!(matches!(summary.source, DataSource::StaleCache));
        assert_eq!(summary.normalized_score, 91);
        assert_eq!(summary.weak_checks.len(), 1);
    }

    fn temp_path(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let suffix = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("repo-guardian-{label}-{suffix}"));
        let _ = std::fs::remove_dir_all(&path);
        path
    }
}
