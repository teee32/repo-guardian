use crate::cache::CacheStore;
use crate::cli::{ListArgs, ScanArgs};
use crate::config::AppConfig;
use crate::error::{AppError, AppResult};
use crate::fix;
use crate::github::GitHubClient;
use crate::local::{self, LocalRepoInspection};
use crate::model::{DataSource, GitHubMetrics, ScanReport, Suggestion, TargetSummary};
use crate::report;
use crate::scorecard;
use crate::scoring::{collect_findings, score_categories, weighted_average};
use crate::time::now_unix_secs;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone)]
struct RemoteRepo {
    owner: String,
    repo: String,
    remote_url: String,
}

#[derive(Debug, Clone)]
struct ScanContext {
    ttl: u64,
    local_path: Option<PathBuf>,
    local_summary: LocalRepoInspection,
    fixes_applied: Vec<crate::model::GeneratedFile>,
}

pub async fn run_scan(args: ScanArgs, config: AppConfig, cache: CacheStore) -> AppResult<()> {
    validate_scan_args(&args)?;

    let ttl = if args.cache == 0 {
        config.cache_ttl()
    } else {
        args.cache
    };
    let progress = (!args.json).then(progress_bar);
    tick(&progress, "Resolving target");

    let local_path = args.local.as_deref().map(local::detect_repo_root);
    let mut local_summary = inspect_local(local_path.as_deref())?;

    if args.fix {
        if let Some(path) = local_path.as_deref() {
            tick(&progress, "Applying local fixes");
            let repo_name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("repository")
                .to_string();
            let fixes_applied =
                fix::apply_templates(path, &local_summary.summary.missing_files, &repo_name)?;
            if !fixes_applied.is_empty() {
                local_summary = local::inspect(path)?;
                let report = build_report(
                    &args,
                    ScanContext {
                        ttl,
                        local_path: local_path.clone(),
                        local_summary,
                        fixes_applied,
                    },
                    &config,
                    cache,
                    progress,
                )
                .await?;
                return finish_report(report, args.json);
            }
        }
    }

    let report = build_report(
        &args,
        ScanContext {
            ttl,
            local_path: local_path.clone(),
            local_summary,
            fixes_applied: Vec::new(),
        },
        &config,
        cache,
        progress,
    )
    .await?;
    finish_report(report, args.json)
}

pub fn run_list(args: ListArgs, cache: CacheStore) -> AppResult<()> {
    let mut history = cache.load_history()?;
    if history.len() > args.limit {
        let start = history.len() - args.limit;
        history = history.split_off(start);
    }
    if args.json {
        println!("{}", serde_json::to_string_pretty(&history)?);
    } else {
        report::print_history(&history);
    }
    Ok(())
}

fn validate_scan_args(args: &ScanArgs) -> AppResult<()> {
    if args.local.is_none() && args.target.is_none() {
        return Err(AppError::Message(
            "expected `rgd scan <owner/repo>` or `rgd scan --local <path>`.".to_string(),
        ));
    }
    if args.local.is_some() && args.target.is_some() {
        return Err(AppError::Message(
            "choose either a remote target or `--local`, not both.".to_string(),
        ));
    }
    Ok(())
}

fn inspect_local(local_path: Option<&Path>) -> AppResult<LocalRepoInspection> {
    match local_path {
        Some(path) => local::inspect(path),
        None => Ok(LocalRepoInspection {
            summary: Default::default(),
        }),
    }
}

async fn build_report(
    args: &ScanArgs,
    context: ScanContext,
    config: &AppConfig,
    cache: CacheStore,
    progress: Option<ProgressBar>,
) -> AppResult<ScanReport> {
    let local_path = context.local_path.as_deref();
    let local_summary = context.local_summary;
    let fixes_applied = context.fixes_applied;
    let ttl = context.ttl;
    let remote = resolve_remote(
        args.target.as_deref(),
        local_summary.summary.detected_remote.as_deref(),
    )?;

    tick(&progress, "Fetching GitHub signals");
    let github = fetch_github_metrics(&remote, config, cache.clone(), ttl).await;

    tick(&progress, "Running Scorecard checks");
    let scorecard = scorecard::inspect(
        &cache,
        ttl,
        remote.as_ref().map(|value| value.remote_url.as_str()),
        local_summary.summary.missing_files.len(),
    )?;

    tick(&progress, "Scoring health");
    let findings = collect_findings(
        &local_summary,
        &github,
        &scorecard,
        args.fix && local_path.is_none(),
    );
    let category_scores = score_categories(&local_summary, &github, &scorecard);
    let overall_score = weighted_average(&category_scores);
    let top_suggestions = findings
        .iter()
        .take(3)
        .map(|finding| Suggestion {
            title: finding.title.clone(),
            detail: finding.detail.clone(),
            priority: finding.priority,
            auto_fixable: finding.auto_fixable,
            file_path: finding.file_path.clone(),
        })
        .collect::<Vec<_>>();

    let mut notes = vec![format!("cache dir: {}", cache.root().display())];
    if remote.is_some() && matches!(github.source, DataSource::Unavailable) {
        notes.push(
            "GitHub API data unavailable; report fell back to local/static signals where possible."
                .to_string(),
        );
    }
    if let Some(note) = &scorecard.note {
        notes.push(note.clone());
    }
    if args.fix && local_path.is_none() {
        notes.push("--fix only works with --local; skipped remote auto-fix.".to_string());
    }

    let report = ScanReport {
        scanned_at: now_unix_secs(),
        target: build_target_summary(local_path, &remote, args.target.as_deref()),
        overall_score,
        category_scores,
        github,
        scorecard,
        local: local_summary.summary,
        findings,
        top_suggestions,
        fixes_applied,
        notes,
    };

    cache.append_history(&report)?;
    cache.cache_scan_report(&report)?;
    if let Some(bar) = progress {
        bar.finish_and_clear();
    }
    Ok(report)
}

fn resolve_remote(
    explicit_target: Option<&str>,
    detected_remote: Option<&str>,
) -> AppResult<Option<RemoteRepo>> {
    match (explicit_target, detected_remote) {
        (Some(target), _) => Ok(Some(parse_remote_target(target)?)),
        (None, Some(remote)) => Ok(parse_remote_target(remote).ok()),
        (None, None) => Ok(None),
    }
}

async fn fetch_github_metrics(
    remote: &Option<RemoteRepo>,
    config: &AppConfig,
    cache: CacheStore,
    ttl: u64,
) -> GitHubMetrics {
    let Some(remote) = remote else {
        return GitHubMetrics {
            source: DataSource::Local,
            ..GitHubMetrics::default()
        };
    };

    let unavailable = || GitHubMetrics {
        source: DataSource::Unavailable,
        ..GitHubMetrics::default()
    };

    match GitHubClient::new(config, cache, ttl) {
        Ok(client) => match client.fetch_metrics(&remote.owner, &remote.repo).await {
            Ok(metrics) => metrics,
            Err(_) => unavailable(),
        },
        Err(_) => unavailable(),
    }
}

fn build_target_summary(
    local_path: Option<&Path>,
    remote: &Option<RemoteRepo>,
    explicit_target: Option<&str>,
) -> TargetSummary {
    match (local_path, remote) {
        (Some(path), Some(remote)) => TargetSummary {
            mode: "local".to_string(),
            display: format!("{} ({}/{})", path.display(), remote.owner, remote.repo),
            owner: Some(remote.owner.clone()),
            repo: Some(remote.repo.clone()),
            remote_url: Some(remote.remote_url.clone()),
            local_path: Some(path.display().to_string()),
        },
        (Some(path), None) => TargetSummary {
            mode: "local".to_string(),
            display: path.display().to_string(),
            owner: None,
            repo: None,
            remote_url: None,
            local_path: Some(path.display().to_string()),
        },
        (None, Some(remote)) => TargetSummary {
            mode: "remote".to_string(),
            display: explicit_target.unwrap_or(&remote.remote_url).to_string(),
            owner: Some(remote.owner.clone()),
            repo: Some(remote.repo.clone()),
            remote_url: Some(remote.remote_url.clone()),
            local_path: None,
        },
        (None, None) => TargetSummary {
            mode: "remote".to_string(),
            display: explicit_target.unwrap_or("unknown").to_string(),
            owner: None,
            repo: None,
            remote_url: None,
            local_path: None,
        },
    }
}

fn parse_remote_target(value: &str) -> AppResult<RemoteRepo> {
    let trimmed = value.trim().trim_end_matches('/').trim_end_matches(".git");
    let path = if let Some(rest) = trimmed.strip_prefix("https://github.com/") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("http://github.com/") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("git@github.com:") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("ssh://git@github.com/") {
        rest
    } else {
        trimmed
    };

    let parts = path.split('/').collect::<Vec<_>>();
    if parts.len() != 2 || parts.iter().any(|part| part.is_empty()) {
        return Err(AppError::Message(format!(
            "unsupported repo target: {value}"
        )));
    }

    Ok(RemoteRepo {
        owner: parts[0].to_string(),
        repo: parts[1].to_string(),
        remote_url: format!("https://github.com/{}/{}", parts[0], parts[1]),
    })
}

fn finish_report(report: ScanReport, json: bool) -> AppResult<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        report::print_scan(&report);
    }
    Ok(())
}

fn progress_bar() -> ProgressBar {
    let bar = ProgressBar::new_spinner();
    let style = ProgressStyle::with_template("{spinner:.green} {msg}")
        .unwrap_or_else(|_| ProgressStyle::default_spinner());
    bar.set_style(style);
    bar.enable_steady_tick(Duration::from_millis(80));
    bar
}

fn tick(progress: &Option<ProgressBar>, message: &str) {
    if let Some(bar) = progress {
        bar.set_message(message.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::{build_report, parse_remote_target, run_scan, ScanContext};
    use crate::cache::CacheStore;
    use crate::cli::ScanArgs;
    use crate::config::AppConfig;
    use crate::local;
    use std::env;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn parses_owner_repo() {
        let remote = parse_remote_target("openai/codex").expect("remote");
        assert_eq!(remote.owner, "openai");
        assert_eq!(remote.repo, "codex");
    }

    #[test]
    fn parses_github_url() {
        let remote = parse_remote_target("https://github.com/openai/codex.git").expect("remote");
        assert_eq!(remote.remote_url, "https://github.com/openai/codex");
    }

    #[test]
    fn parses_ssh_style_github_url() {
        let remote = parse_remote_target("git@github.com:openai/codex.git").expect("remote");
        assert_eq!(remote.remote_url, "https://github.com/openai/codex");
    }

    #[test]
    fn rejects_invalid_target() {
        let error = parse_remote_target("not/a/valid/path/here").expect_err("invalid");
        assert!(error.to_string().contains("unsupported repo target"));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn build_report_for_local_repo_produces_local_mode() {
        let repo_root = temp_path("local-report");
        fs::create_dir_all(&repo_root).expect("mkdir");
        init_git_repo(&repo_root);

        let cache = CacheStore::new(temp_path("local-cache")).expect("cache");
        let local_summary = local::inspect(&repo_root).expect("inspect");
        let report = build_report(
            &ScanArgs {
                target: None,
                local: Some(repo_root.clone()),
                json: true,
                fix: false,
                cache: 60,
            },
            ScanContext {
                ttl: 60,
                local_path: Some(repo_root.clone()),
                local_summary,
                fixes_applied: vec![],
            },
            &AppConfig::default(),
            cache,
            None,
        )
        .await
        .expect("report");

        assert_eq!(report.target.mode, "local");
        assert_eq!(report.github.source.label(), "local");
        assert!(report.overall_score > 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn run_scan_rejects_conflicting_args() {
        let result = run_scan(
            ScanArgs {
                target: Some("openai/codex".to_string()),
                local: Some(temp_path("conflict")),
                json: true,
                fix: false,
                cache: 60,
            },
            AppConfig::default(),
            CacheStore::new(temp_path("conflict-cache")).expect("cache"),
        )
        .await;
        assert!(result.is_err());
    }

    fn init_git_repo(path: &PathBuf) {
        Command::new("git")
            .arg("init")
            .arg(path)
            .output()
            .expect("git init");
        fs::write(path.join("README.md"), "# temp\n").expect("write readme");
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["add", "."])
            .output()
            .expect("git add");
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args([
                "-c",
                "user.email=test@example.com",
                "-c",
                "user.name=Test",
                "commit",
                "-m",
                "init",
            ])
            .output()
            .expect("git commit");
    }

    fn temp_path(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let suffix = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("repo-guardian-scan-{label}-{suffix}"));
        let _ = std::fs::remove_dir_all(&path);
        path
    }
}
