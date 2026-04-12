use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use indicatif::{ProgressBar, ProgressStyle};
use reqwest::blocking::Client;
use reqwest::header::{ACCEPT, HeaderMap, HeaderValue, USER_AGENT};
use serde::Deserialize;

use crate::cli::{Cli, Command, ListArgs, ScanArgs};
use crate::fix;
use crate::history;
use crate::model::{RepoFiles, RepoSummary, ScanRecord, ScanTarget, ScoreBreakdown};
use crate::output;
use crate::scorecard;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug)]
pub struct AppError {
    message: String,
}

impl AppError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl Display for AppError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        Self::new(value.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(value: reqwest::Error) -> Self {
        Self::new(value.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(value: serde_json::Error) -> Self {
        Self::new(value.to_string())
    }
}

impl From<toml::de::Error> for AppError {
    fn from(value: toml::de::Error) -> Self {
        Self::new(value.to_string())
    }
}

pub fn run(cli: Cli) -> AppResult<()> {
    match cli.command {
        Command::Scan(args) => {
            let json = args.json;
            let record = scan(args)?;
            output::print_scan(&record, json)
        }
        Command::List(args) => list_history(args),
    }
}

fn list_history(args: ListArgs) -> AppResult<()> {
    let records = history::list(args.limit)?;
    output::print_history(&records, args.json)
}

fn scan(args: ScanArgs) -> AppResult<ScanRecord> {
    let spinner = spinner();
    let (target, mut summary, mut files, mut notes) = if let Some(path) = args.local.as_deref() {
        spinner.set_message("scanning local repository");
        scan_local(path)?
    } else if let Some(repo) = args.repo.as_deref() {
        if args.fix {
            return Err(AppError::new(
                "--fix is only supported when scanning a local repository",
            ));
        }
        spinner.set_message("querying GitHub repository");
        scan_github(repo)?
    } else {
        return Err(AppError::new(
            "either OWNER/REPO or --local PATH is required",
        ));
    };

    if args.fix {
        spinner.set_message("generating local fix templates");
        let ScanTarget::Local { path } = &target else {
            return Err(AppError::new(
                "--fix is only supported when scanning a local repository",
            ));
        };

        let created = fix::apply_local_fixes(Path::new(path), &summary.name, &files)?;
        if created.is_empty() {
            notes.push("--fix found no missing supported templates".to_string());
        } else {
            notes.push(format!("--fix generated {} missing file(s)", created.len()));
            for relative_path in &created {
                notes.push(format!("created {}", relative_path.display()));
            }

            let (_, refreshed_summary, refreshed_files, refresh_notes) =
                scan_local(Path::new(path))?;
            summary = refreshed_summary;
            files = refreshed_files;
            notes.extend(refresh_notes);
        }
    }

    spinner.set_message("running scorecard fallback");
    let scorecard = scorecard::run(&target);
    if let Some(note) = &scorecard.note {
        notes.push(note.clone());
    }

    let breakdown = compute_breakdown(&summary, &files, scorecard.score);
    let score = breakdown.overall();
    let record = ScanRecord {
        id: format!(
            "{}-{}",
            target.display_name().replace('/', "_"),
            now_epoch_secs()
        ),
        scanned_at_epoch_secs: now_epoch_secs(),
        target,
        summary,
        files: files.clone(),
        breakdown,
        score,
        top_fixes: collect_top_fixes(&files),
        scorecard,
        source_notes: notes,
    };
    history::append(&record)?;
    spinner.finish_with_message("scan complete");
    Ok(record)
}

fn scan_local(path: &Path) -> AppResult<(ScanTarget, RepoSummary, RepoFiles, Vec<String>)> {
    let canonical = fs::canonicalize(path)
        .map_err(|error| AppError::new(format!("failed to access {}: {error}", path.display())))?;
    let name = canonical
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("local-repo")
        .to_string();
    let path_string = canonical.display().to_string();

    let mut files = RepoFiles {
        readme: exists_any(&canonical, &["README.md", "README"]),
        license: exists_any(&canonical, &["LICENSE", "LICENSE.md"]),
        security_policy: exists_any(&canonical, &["SECURITY.md"]),
        code_of_conduct: exists_any(&canonical, &["CODE_OF_CONDUCT.md"]),
        contributing: exists_any(&canonical, &["CONTRIBUTING.md"]),
        ci: canonical.join(".github/workflows").is_dir()
            || canonical.join(".gitlab-ci.yml").is_file(),
        dependabot: canonical.join(".github/dependabot.yml").is_file()
            || canonical.join(".github/dependabot.yaml").is_file(),
        cargo_lock: canonical.join("Cargo.lock").is_file(),
    };

    let mut summary = RepoSummary {
        name: name.clone(),
        full_name: path_string.clone(),
        description: None,
        homepage: None,
        license: files.license.then_some("present".to_string()),
        default_branch: None,
        stars: None,
        forks: None,
        open_issues: None,
        archived: false,
        last_push: None,
        language: detect_language(&canonical),
        package_manager: detect_package_manager(&canonical),
    };
    let mut notes = vec!["local scan uses filesystem heuristics only".to_string()];

    if let Some(cargo_manifest) = read_cargo_package(&canonical.join("Cargo.toml"))? {
        summary.name = cargo_manifest.name;
        summary.description = cargo_manifest.description;
        summary.homepage = cargo_manifest.homepage;
        if let Some(license) = cargo_manifest.license {
            summary.license = Some(license);
            files.license = true;
        }
        notes.push("loaded package metadata from Cargo.toml".to_string());
    }

    Ok((
        ScanTarget::Local { path: path_string },
        summary,
        files,
        notes,
    ))
}

fn scan_github(input: &str) -> AppResult<(ScanTarget, RepoSummary, RepoFiles, Vec<String>)> {
    let (owner, repo) = parse_owner_repo(input)?;
    let client = github_client()?;
    let metadata = client
        .get(format!("https://api.github.com/repos/{owner}/{repo}"))
        .send()?
        .error_for_status()?
        .json::<GitHubRepo>()?;
    let tree = client
        .get(format!(
            "https://api.github.com/repos/{owner}/{repo}/git/trees/{}?recursive=1",
            metadata.default_branch
        ))
        .send()?
        .error_for_status()?
        .json::<GitHubTreeResponse>()?;

    let files = RepoFiles {
        readme: tree.contains_any(&["README.md", "README"]),
        license: metadata.license.is_some(),
        security_policy: tree.contains("SECURITY.md"),
        code_of_conduct: tree.contains("CODE_OF_CONDUCT.md"),
        contributing: tree.contains("CONTRIBUTING.md"),
        ci: tree.contains_prefix(".github/workflows/") || tree.contains(".gitlab-ci.yml"),
        dependabot: tree.contains(".github/dependabot.yml")
            || tree.contains(".github/dependabot.yaml"),
        cargo_lock: tree.contains("Cargo.lock"),
    };

    let summary = RepoSummary {
        name: metadata.name,
        full_name: metadata.full_name,
        description: metadata.description,
        homepage: metadata.homepage,
        license: metadata.license.map(|license| license.spdx_id),
        default_branch: Some(metadata.default_branch),
        stars: Some(metadata.stargazers_count),
        forks: Some(metadata.forks_count),
        open_issues: Some(metadata.open_issues_count),
        archived: metadata.archived,
        last_push: metadata.pushed_at,
        language: metadata.language,
        package_manager: detect_remote_package_manager(&tree),
    };

    Ok((
        ScanTarget::GitHub { owner, repo },
        summary,
        files,
        vec![
            "remote scan uses GitHub REST metadata and a recursive tree walk".to_string(),
            "unauthenticated GitHub API may be rate limited on heavily repeated scans".to_string(),
        ],
    ))
}

fn compute_breakdown(
    summary: &RepoSummary,
    files: &RepoFiles,
    scorecard_score: Option<f64>,
) -> ScoreBreakdown {
    let mut security = 35_u8;
    if files.security_policy {
        security = security.saturating_add(20);
    }
    if files.dependabot {
        security = security.saturating_add(15);
    }
    if files.ci {
        security = security.saturating_add(10);
    }
    if files.license {
        security = security.saturating_add(5);
    }
    if let Some(score) = scorecard_score {
        security = security.saturating_add((score.round() as u8).min(15));
    }

    let mut maintenance = 30_u8;
    if files.readme {
        maintenance = maintenance.saturating_add(20);
    }
    if files.contributing {
        maintenance = maintenance.saturating_add(15);
    }
    if files.cargo_lock {
        maintenance = maintenance.saturating_add(10);
    }
    if summary.default_branch.is_some() {
        maintenance = maintenance.saturating_add(10);
    }
    if summary.archived {
        maintenance = maintenance.saturating_sub(25);
    }

    let mut community = 25_u8;
    if files.readme {
        community = community.saturating_add(25);
    }
    if files.code_of_conduct {
        community = community.saturating_add(20);
    }
    if files.contributing {
        community = community.saturating_add(20);
    }
    if summary.homepage.is_some() {
        community = community.saturating_add(10);
    }

    let mut supply_chain = 35_u8;
    if files.license {
        supply_chain = supply_chain.saturating_add(15);
    }
    if files.dependabot {
        supply_chain = supply_chain.saturating_add(20);
    }
    if files.cargo_lock {
        supply_chain = supply_chain.saturating_add(10);
    }
    if summary.package_manager.is_some() {
        supply_chain = supply_chain.saturating_add(10);
    }

    ScoreBreakdown::new(security, maintenance, community, supply_chain)
}

fn collect_top_fixes(files: &RepoFiles) -> Vec<String> {
    let mut fixes = Vec::new();
    if !files.security_policy {
        fixes.push("Add SECURITY.md so maintainers can receive vulnerability reports.".to_string());
    }
    if !files.code_of_conduct {
        fixes.push("Add CODE_OF_CONDUCT.md to set contribution expectations.".to_string());
    }
    if !files.contributing {
        fixes.push("Add CONTRIBUTING.md with setup, test, and review guidance.".to_string());
    }
    if !files.dependabot {
        fixes.push("Enable Dependabot to catch stale or vulnerable dependencies.".to_string());
    }
    if !files.ci {
        fixes.push("Add CI workflows so every change is validated automatically.".to_string());
    }
    if !files.readme {
        fixes.push("Create a README with installation, usage, and maintenance notes.".to_string());
    }
    fixes.truncate(3);
    fixes
}

fn exists_any(root: &Path, names: &[&str]) -> bool {
    names.iter().any(|name| root.join(name).is_file())
}

fn read_cargo_package(path: &Path) -> AppResult<Option<CargoPackage>> {
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path)?;
    let manifest: CargoManifest = toml::from_str(&raw)?;
    Ok(manifest.package)
}

fn detect_language(root: &Path) -> Option<String> {
    if root.join("Cargo.toml").is_file() {
        Some("Rust".to_string())
    } else if root.join("package.json").is_file() {
        Some("JavaScript/TypeScript".to_string())
    } else if root.join("pyproject.toml").is_file() {
        Some("Python".to_string())
    } else {
        None
    }
}

fn detect_package_manager(root: &Path) -> Option<String> {
    if root.join("Cargo.toml").is_file() {
        Some("cargo".to_string())
    } else if root.join("package-lock.json").is_file() || root.join("package.json").is_file() {
        Some("npm".to_string())
    } else if root.join("pyproject.toml").is_file() {
        Some("python".to_string())
    } else {
        None
    }
}

fn detect_remote_package_manager(tree: &GitHubTreeResponse) -> Option<String> {
    if tree.contains("Cargo.toml") {
        Some("cargo".to_string())
    } else if tree.contains("package.json") || tree.contains("package-lock.json") {
        Some("npm".to_string())
    } else if tree.contains("pyproject.toml") {
        Some("python".to_string())
    } else {
        None
    }
}

fn parse_owner_repo(input: &str) -> AppResult<(String, String)> {
    let trimmed = input.trim().trim_matches('/');
    let mut parts = trimmed.split('/');
    let owner = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::new("repository must be in owner/repo form"))?;
    let repo = parts
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::new("repository must be in owner/repo form"))?;
    if parts.next().is_some() {
        return Err(AppError::new("repository must be in owner/repo form"));
    }
    Ok((owner.to_string(), repo.to_string()))
}

fn github_client() -> AppResult<Client> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("repo-guardian/0.1"));
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/vnd.github+json"),
    );
    Client::builder()
        .default_headers(headers)
        .timeout(std::time::Duration::from_secs(10))
        .connect_timeout(std::time::Duration::from_secs(5))
        .build()
        .map_err(AppError::from)
}

fn spinner() -> ProgressBar {
    let spinner = ProgressBar::new_spinner();
    let style = ProgressStyle::with_template("{spinner:.green} {msg}")
        .unwrap_or_else(|_| ProgressStyle::default_spinner())
        .tick_chars("⠋⠙⠸⠴⠦⠇");
    spinner.set_style(style);
    spinner.enable_steady_tick(std::time::Duration::from_millis(80));
    spinner
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Debug, Deserialize)]
struct CargoManifest {
    package: Option<CargoPackage>,
}

#[derive(Debug, Deserialize)]
struct CargoPackage {
    name: String,
    description: Option<String>,
    homepage: Option<String>,
    license: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubTreeResponse {
    tree: Vec<GitHubTreeEntry>,
}

impl GitHubTreeResponse {
    fn contains(&self, wanted: &str) -> bool {
        self.tree.iter().any(|entry| entry.path == wanted)
    }

    fn contains_any(&self, wanted: &[&str]) -> bool {
        wanted.iter().any(|path| self.contains(path))
    }

    fn contains_prefix(&self, prefix: &str) -> bool {
        self.tree.iter().any(|entry| entry.path.starts_with(prefix))
    }
}

#[derive(Debug, Deserialize)]
struct GitHubTreeEntry {
    path: String,
}

#[derive(Debug, Deserialize)]
struct GitHubRepo {
    name: String,
    full_name: String,
    description: Option<String>,
    homepage: Option<String>,
    default_branch: String,
    stargazers_count: u64,
    forks_count: u64,
    open_issues_count: u64,
    archived: bool,
    pushed_at: Option<String>,
    language: Option<String>,
    license: Option<GitHubLicense>,
}

#[derive(Debug, Deserialize)]
struct GitHubLicense {
    spdx_id: String,
}

#[cfg(test)]
mod tests {
    use super::{collect_top_fixes, compute_breakdown, parse_owner_repo};
    use crate::cli::{Cli, Command, ScanArgs};
    use crate::model::{RepoFiles, RepoSummary};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_owner_repo() {
        let (owner, repo) = parse_owner_repo("openai/openai-rust").expect("valid repo");
        assert_eq!(owner, "openai");
        assert_eq!(repo, "openai-rust");
    }

    #[test]
    fn rejects_invalid_repo_reference() {
        assert!(parse_owner_repo("missing").is_err());
        assert!(parse_owner_repo("too/many/segments").is_err());
    }

    #[test]
    fn limits_top_fixes_to_three_items() {
        let files = RepoFiles::default();
        let fixes = collect_top_fixes(&files);
        assert_eq!(fixes.len(), 3);
    }

    #[test]
    fn computes_breakdown_into_score() {
        let summary = RepoSummary {
            default_branch: Some("main".to_string()),
            package_manager: Some("cargo".to_string()),
            ..RepoSummary::default()
        };
        let files = RepoFiles {
            readme: true,
            license: true,
            security_policy: true,
            code_of_conduct: true,
            contributing: true,
            ci: true,
            dependabot: true,
            cargo_lock: true,
        };
        let breakdown = compute_breakdown(&summary, &files, Some(9.0));
        assert!(breakdown.overall() >= 80);
    }

    #[test]
    fn fix_mode_creates_missing_local_templates() {
        let repo_root = temp_repo_root("fix-mode");
        fs::write(
            repo_root.join("Cargo.toml"),
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .expect("write manifest");
        // SAFETY: this test sets the process environment before spawning no
        // threads and only uses the variable within this test's execution.
        unsafe {
            std::env::set_var("RGD_CACHE_DIR", repo_root.join(".rgd-cache"));
        }

        let result = super::run(Cli {
            command: Command::Scan(ScanArgs {
                repo: None,
                local: Some(repo_root.clone()),
                fix: true,
                json: true,
            }),
        });

        assert!(result.is_ok());
        assert!(repo_root.join("SECURITY.md").is_file());
        assert!(repo_root.join("CODE_OF_CONDUCT.md").is_file());
        assert!(repo_root.join("CONTRIBUTING.md").is_file());

        fs::remove_dir_all(repo_root).expect("cleanup temp repo");
    }

    fn temp_repo_root(suffix: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("repo-guardian-{suffix}-{unique}"));
        fs::create_dir_all(&root).expect("create temp repo");
        root
    }
}
