use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScanTarget {
    GitHub { owner: String, repo: String },
    Local { path: String },
}

impl ScanTarget {
    pub fn display_name(&self) -> String {
        match self {
            Self::GitHub { owner, repo } => format!("{owner}/{repo}"),
            Self::Local { path } => path.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RepoFiles {
    pub readme: bool,
    pub license: bool,
    pub security_policy: bool,
    pub code_of_conduct: bool,
    pub contributing: bool,
    pub ci: bool,
    pub dependabot: bool,
    pub cargo_lock: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RepoSummary {
    pub name: String,
    pub full_name: String,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub license: Option<String>,
    pub default_branch: Option<String>,
    pub stars: Option<u64>,
    pub forks: Option<u64>,
    pub open_issues: Option<u64>,
    pub archived: bool,
    pub last_push: Option<String>,
    pub language: Option<String>,
    pub package_manager: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub security: u8,
    pub maintenance: u8,
    pub community: u8,
    pub supply_chain: u8,
}

impl ScoreBreakdown {
    pub fn overall(&self) -> u8 {
        let total = u16::from(self.security)
            + u16::from(self.maintenance)
            + u16::from(self.community)
            + u16::from(self.supply_chain);
        (total / 4) as u8
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScorecardSummary {
    pub enabled: bool,
    pub source: String,
    pub score: Option<f64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanRecord {
    pub id: String,
    pub scanned_at_epoch_secs: u64,
    pub target: ScanTarget,
    pub summary: RepoSummary,
    pub files: RepoFiles,
    pub breakdown: ScoreBreakdown,
    pub score: u8,
    pub top_fixes: Vec<String>,
    pub scorecard: ScorecardSummary,
    pub source_notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryStore {
    pub version: u8,
    pub scans: Vec<ScanRecord>,
}

impl Default for HistoryStore {
    fn default() -> Self {
        Self {
            version: 1,
            scans: Vec::new(),
        }
    }
}
