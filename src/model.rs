use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub scanned_at: u64,
    pub target: TargetSummary,
    pub overall_score: u8,
    pub category_scores: CategoryScores,
    pub github: GitHubMetrics,
    pub scorecard: ScorecardSummary,
    pub local: LocalSummary,
    pub findings: Vec<Finding>,
    pub top_suggestions: Vec<Suggestion>,
    pub fixes_applied: Vec<GeneratedFile>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetSummary {
    pub mode: String,
    pub display: String,
    pub owner: Option<String>,
    pub repo: Option<String>,
    pub remote_url: Option<String>,
    pub local_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryScores {
    pub security: u8,
    pub community: u8,
    pub supply_chain: u8,
    pub maintenance: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubMetrics {
    pub source: DataSource,
    pub stars: Option<u64>,
    pub open_issues: Option<u64>,
    pub last_commit_at: Option<String>,
    pub last_commit_age_days: Option<u64>,
    pub pr_response_hours: Option<u64>,
}

impl Default for GitHubMetrics {
    fn default() -> Self {
        Self {
            source: DataSource::Unavailable,
            stars: None,
            open_issues: None,
            last_commit_at: None,
            last_commit_age_days: None,
            pr_response_hours: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScorecardSummary {
    pub source: DataSource,
    pub score_out_of_ten: Option<f64>,
    pub normalized_score: u8,
    pub weak_checks: Vec<WeakCheck>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeakCheck {
    pub name: String,
    pub score_out_of_ten: Option<f64>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LocalSummary {
    pub repo_root: Option<String>,
    pub is_git_repo: bool,
    pub detected_remote: Option<String>,
    pub last_local_commit_at: Option<String>,
    pub last_local_commit_age_days: Option<u64>,
    pub missing_files: Vec<MissingFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissingFile {
    pub key: String,
    pub suggested_path: String,
    pub description: String,
    pub auto_fixable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub title: String,
    pub detail: String,
    pub category: String,
    pub priority: u8,
    pub auto_fixable: bool,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suggestion {
    pub title: String,
    pub detail: String,
    pub priority: u8,
    pub auto_fixable: bool,
    pub file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedFile {
    pub path: String,
    pub action: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub scanned_at: u64,
    pub target: String,
    pub overall_score: u8,
    pub mode: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DataSource {
    Live,
    Cache,
    StaleCache,
    Local,
    Fallback,
    Unavailable,
}

impl DataSource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Cache => "cache",
            Self::StaleCache => "stale-cache",
            Self::Local => "local",
            Self::Fallback => "fallback",
            Self::Unavailable => "unavailable",
        }
    }
}
