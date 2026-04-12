use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScanTarget {
    #[serde(rename = "github", alias = "git_hub")]
    GitHub { owner: String, repo: String },
    #[serde(rename = "local")]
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScoreBand {
    Excellent,
    Good,
    Fair,
    Poor,
}

impl ScoreBand {
    pub fn label(self) -> &'static str {
        match self {
            Self::Excellent => "excellent",
            Self::Good => "good",
            Self::Fair => "fair",
            Self::Poor => "poor",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Security,
    Maintenance,
    Community,
    SupplyChain,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Self::Security => "Security",
            Self::Maintenance => "Maintenance",
            Self::Community => "Community",
            Self::SupplyChain => "Supply Chain",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryScore {
    pub category: Category,
    pub score: u8,
    pub weight: u8,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub security: u8,
    pub maintenance: u8,
    pub community: u8,
    pub supply_chain: u8,
    pub total_score: u8,
    pub band: ScoreBand,
    pub categories: Vec<CategoryScore>,
}

impl ScoreBreakdown {
    pub fn new(security: u8, maintenance: u8, community: u8, supply_chain: u8) -> Self {
        Self::repo_guardian_default(security, maintenance, community, supply_chain)
    }

    pub fn repo_guardian_default(
        security: u8,
        maintenance: u8,
        community: u8,
        supply_chain: u8,
    ) -> Self {
        let categories = vec![
            CategoryScore {
                category: Category::Security,
                score: security,
                weight: 35,
                summary: summary_for_score(security, "security posture"),
            },
            CategoryScore {
                category: Category::Maintenance,
                score: maintenance,
                weight: 25,
                summary: summary_for_score(maintenance, "maintenance signals"),
            },
            CategoryScore {
                category: Category::Community,
                score: community,
                weight: 20,
                summary: summary_for_score(community, "community readiness"),
            },
            CategoryScore {
                category: Category::SupplyChain,
                score: supply_chain,
                weight: 20,
                summary: summary_for_score(supply_chain, "dependency hygiene"),
            },
        ];
        let weighted_total = categories.iter().fold(0_u32, |acc, category| {
            acc + u32::from(category.score) * u32::from(category.weight)
        });
        let total_score = (weighted_total / 100) as u8;
        let band = score_band(total_score);
        Self {
            security,
            maintenance,
            community,
            supply_chain,
            total_score,
            band,
            categories,
        }
    }

    pub fn overall(&self) -> u8 {
        self.total_score
    }
}

pub fn score_band(score: u8) -> ScoreBand {
    match score {
        85..=100 => ScoreBand::Excellent,
        70..=84 => ScoreBand::Good,
        50..=69 => ScoreBand::Fair,
        _ => ScoreBand::Poor,
    }
}

fn summary_for_score(score: u8, label: &str) -> String {
    match score_band(score) {
        ScoreBand::Excellent => format!("strong {label}"),
        ScoreBand::Good => format!("healthy {label}"),
        ScoreBand::Fair => format!("mixed {label}"),
        ScoreBand::Poor => format!("needs work on {label}"),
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
