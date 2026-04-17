use crate::cache::CacheStore;
use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::model::{DataSource, GitHubMetrics};
use crate::time::{age_in_days, duration_hours_between};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[derive(Debug)]
pub struct GitHubClient {
    base_url: String,
    cache_ttl_secs: u64,
    cache: CacheStore,
    http: Client,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct RepoResponse {
    stargazers_count: u64,
    open_issues_count: u64,
    default_branch: Option<String>,
    pushed_at: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct CommitEnvelope {
    commit: CommitNode,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct CommitNode {
    author: Option<CommitAuthor>,
    committer: Option<CommitAuthor>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct CommitAuthor {
    date: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct PullRequestEnvelope {
    created_at: String,
    updated_at: String,
    merged_at: Option<String>,
}

#[derive(Debug, Clone)]
struct Fetch<T> {
    value: T,
    source: DataSource,
}

impl GitHubClient {
    pub fn new(config: &AppConfig, cache: CacheStore, cache_ttl_secs: u64) -> AppResult<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static("repo-guardian/0.1.0"));
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        if let Some(token) = &config.github_token {
            let value = format!("Bearer {token}");
            headers.insert(
                AUTHORIZATION,
                HeaderValue::from_str(&value)
                    .map_err(|error| AppError::Message(format!("invalid github token: {error}")))?,
            );
        }

        let http = Client::builder().default_headers(headers).build()?;
        Ok(Self {
            base_url: config.github_api_base().trim_end_matches('/').to_string(),
            cache_ttl_secs,
            cache,
            http,
        })
    }

    pub async fn fetch_metrics(&self, owner: &str, repo: &str) -> AppResult<GitHubMetrics> {
        let repo_key = format!("repo-{owner}-{repo}");
        let repo_url = format!("{}/repos/{owner}/{repo}", self.base_url);

        let pulls_key = format!("pulls-{owner}-{repo}");
        let pulls_url = format!(
            "{}/repos/{owner}/{repo}/pulls?state=closed&per_page=10&sort=updated&direction=desc",
            self.base_url
        );

        let (repo_response, pulls) = tokio::try_join!(
            self.fetch_json::<RepoResponse>(repo_key, repo_url),
            self.fetch_json::<Vec<PullRequestEnvelope>>(pulls_key, pulls_url)
        )?;

        let default_branch = repo_response
            .value
            .default_branch
            .clone()
            .unwrap_or_else(|| "HEAD".to_string());
        let commits_key = format!("commits-{owner}-{repo}-{default_branch}");
        let commits_url = format!(
            "{}/repos/{owner}/{repo}/commits?per_page=1&sha={default_branch}",
            self.base_url
        );
        let commits = self
            .fetch_json::<Vec<CommitEnvelope>>(commits_key, commits_url)
            .await?;

        let last_commit_at = commits
            .value
            .first()
            .and_then(|commit| {
                commit
                    .commit
                    .author
                    .as_ref()
                    .and_then(|author| author.date.clone())
                    .or_else(|| {
                        commit
                            .commit
                            .committer
                            .as_ref()
                            .and_then(|committer| committer.date.clone())
                    })
            })
            .or_else(|| repo_response.value.pushed_at.clone());

        let pr_response_hours = average_pr_response_hours(&pulls.value);
        let source = merge_sources([repo_response.source, commits.source, pulls.source]);

        Ok(GitHubMetrics {
            source,
            stars: Some(repo_response.value.stargazers_count),
            open_issues: Some(repo_response.value.open_issues_count),
            last_commit_age_days: last_commit_at.as_deref().and_then(age_in_days),
            last_commit_at,
            pr_response_hours,
        })
    }

    async fn fetch_json<T>(&self, cache_key: String, url: String) -> AppResult<Fetch<T>>
    where
        T: DeserializeOwned + Serialize + Clone + Send + 'static,
    {
        let cache_for_load = self.cache.clone();
        let cache_key_for_load = cache_key.clone();
        let ttl = self.cache_ttl_secs;
        let cache_hit: Option<crate::cache::CacheHit<T>> = tokio::task::spawn_blocking(move || {
            cache_for_load.load::<T>("api", &cache_key_for_load, ttl)
        })
        .await
        .map_err(|error| AppError::Message(format!("cache load task panicked: {error}")))??;

        if let Some(hit) = cache_hit {
            if hit.fresh {
                return Ok(Fetch {
                    value: hit.value,
                    source: DataSource::Cache,
                });
            }
        }

        #[cfg(debug_assertions)]
        if std::env::var("RGD_TRACE_CONCURRENCY").is_ok() {
            eprintln!(
                "[TRACE] fetch_json start url={} t={:?}",
                url,
                std::time::Instant::now()
            );
        }

        match self.http.get(&url).send().await {
            Ok(response) => {
                let response = response.error_for_status()?;
                let parsed: T = response.json().await?;

                let cache_for_save = self.cache.clone();
                let cache_key_for_save = cache_key.clone();
                let parsed_for_cache = parsed.clone();
                tokio::task::spawn_blocking(move || {
                    cache_for_save.save("api", &cache_key_for_save, &parsed_for_cache)
                })
                .await
                .map_err(|error| {
                    AppError::Message(format!("cache save task panicked: {error}"))
                })??;

                Ok(Fetch {
                    value: parsed,
                    source: DataSource::Live,
                })
            }
            Err(error) => {
                let cache_for_stale = self.cache.clone();
                let cache_key_for_stale = cache_key.clone();
                let stale_hit: Option<crate::cache::CacheHit<T>> =
                    tokio::task::spawn_blocking(move || {
                        cache_for_stale.load::<T>("api", &cache_key_for_stale, u64::MAX)
                    })
                    .await
                    .map_err(|error| {
                        AppError::Message(format!("cache stale task panicked: {error}"))
                    })??;

                if let Some(hit) = stale_hit {
                    return Ok(Fetch {
                        value: hit.value,
                        source: DataSource::StaleCache,
                    });
                }
                Err(AppError::Http(error))
            }
        }
    }
}

fn average_pr_response_hours(pulls: &[PullRequestEnvelope]) -> Option<u64> {
    let mut total = 0u64;
    let mut count = 0u64;
    for pull in pulls {
        let end = pull.merged_at.as_deref().unwrap_or(&pull.updated_at);
        if let Some(hours) = duration_hours_between(&pull.created_at, end) {
            total = total.saturating_add(hours);
            count += 1;
        }
    }
    total.checked_div(count)
}

fn merge_sources<const N: usize>(sources: [DataSource; N]) -> DataSource {
    if sources
        .iter()
        .any(|source| matches!(source, DataSource::StaleCache))
    {
        DataSource::StaleCache
    } else if sources
        .iter()
        .any(|source| matches!(source, DataSource::Live))
    {
        DataSource::Live
    } else if sources
        .iter()
        .all(|source| matches!(source, DataSource::Cache))
    {
        DataSource::Cache
    } else {
        DataSource::Unavailable
    }
}

#[cfg(test)]
mod tests {
    use super::average_pr_response_hours;

    #[test]
    fn pr_response_hours_is_none_for_empty_input() {
        assert_eq!(average_pr_response_hours(&[]), None);
    }
}
