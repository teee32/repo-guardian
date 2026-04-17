use crate::local::LocalRepoInspection;
use crate::model::{CategoryScores, Finding, GitHubMetrics, ScorecardSummary};

pub fn collect_findings(
    local_summary: &LocalRepoInspection,
    github: &GitHubMetrics,
    scorecard: &ScorecardSummary,
    fix_skipped: bool,
) -> Vec<Finding> {
    let mut findings = local_summary
        .summary
        .missing_files
        .iter()
        .map(|missing| Finding {
            title: format!("Add {}", missing.suggested_path),
            detail: missing.description.clone(),
            category: match missing.key.as_str() {
                "security-policy" => "security".to_string(),
                "code-of-conduct" | "contributing-guide" => "community".to_string(),
                "dependabot" | "ci-workflow" | "license" => "supply-chain".to_string(),
                _ => "maintenance".to_string(),
            },
            priority: match missing.key.as_str() {
                "security-policy" | "license" => 95,
                "dependabot" => 88,
                "ci-workflow" => 84,
                "contributing-guide" => 78,
                _ => 72,
            },
            auto_fixable: missing.auto_fixable,
            file_path: Some(missing.suggested_path.clone()),
        })
        .collect::<Vec<_>>();

    if let Some(days) = github
        .last_commit_age_days
        .or(local_summary.summary.last_local_commit_age_days)
    {
        if days > 90 {
            findings.push(Finding {
                title: "Ship a maintenance pulse".to_string(),
                detail: format!(
                    "No commit activity for {days} days. A small release or triage pass will improve trust."
                ),
                category: "maintenance".to_string(),
                priority: 74,
                auto_fixable: false,
                file_path: None,
            });
        }
    }

    if let Some(hours) = github.pr_response_hours {
        if hours > 72 {
            findings.push(Finding {
                title: "Tighten PR response time".to_string(),
                detail: format!(
                    "Average PR response is about {hours} hours. Aim for < 72h to look actively maintained."
                ),
                category: "community".to_string(),
                priority: 70,
                auto_fixable: false,
                file_path: None,
            });
        }
    }

    if let Some(issues) = github.open_issues {
        if issues > 100 {
            findings.push(Finding {
                title: "Burn down issue backlog".to_string(),
                detail: format!(
                    "{issues} open issues is a lot to scan. Closing stale reports improves maintainer signal."
                ),
                category: "maintenance".to_string(),
                priority: 64,
                auto_fixable: false,
                file_path: None,
            });
        }
    }

    for weak_check in &scorecard.weak_checks {
        findings.push(Finding {
            title: format!("Improve Scorecard: {}", weak_check.name),
            detail: weak_check.reason.clone(),
            category: "security".to_string(),
            priority: 62,
            auto_fixable: false,
            file_path: None,
        });
    }

    if fix_skipped {
        findings.push(Finding {
            title: "Run --fix on a local checkout".to_string(),
            detail: "Auto-fix is local-only. Clone the repo and run `rgd scan --local . --fix` for one-shot templates.".to_string(),
            category: "maintenance".to_string(),
            priority: 58,
            auto_fixable: false,
            file_path: None,
        });
    }

    findings.sort_by_key(|finding| std::cmp::Reverse(finding.priority));
    findings
}

pub fn score_categories(
    local_summary: &LocalRepoInspection,
    github: &GitHubMetrics,
    scorecard: &ScorecardSummary,
) -> CategoryScores {
    let has = |path: &str| {
        !local_summary
            .summary
            .missing_files
            .iter()
            .any(|missing| missing.suggested_path == path)
    };

    let security_docs = average(&[
        bool_score(has("SECURITY.md")),
        bool_score(has("LICENSE")),
        bool_score(has(".github/workflows/ci.yml")),
    ]);
    let security = blend(&[(scorecard.normalized_score, 65), (security_docs, 35)]);

    let community_docs = average(&[
        bool_score(has("CODE_OF_CONDUCT.md")),
        bool_score(has("CONTRIBUTING.md")),
    ]);
    let stars = star_score(github.stars);
    let pr_speed = response_score(github.pr_response_hours);
    let community = blend(&[(community_docs, 45), (stars, 25), (pr_speed, 30)]);

    let supply_chain = blend(&[
        (scorecard.normalized_score, 55),
        (bool_score(has("LICENSE")), 20),
        (bool_score(has(".github/dependabot.yml")), 15),
        (bool_score(has(".github/workflows/ci.yml")), 10),
    ]);

    let freshness = activity_score(
        github
            .last_commit_age_days
            .or(local_summary.summary.last_local_commit_age_days),
    );
    let issue_score = issues_score(github.open_issues);
    let maintenance = blend(&[(freshness, 55), (issue_score, 25), (community_docs, 20)]);

    CategoryScores {
        security,
        community,
        supply_chain,
        maintenance,
    }
}

pub fn weighted_average(scores: &CategoryScores) -> u8 {
    blend(&[
        (scores.security, 35),
        (scores.community, 20),
        (scores.supply_chain, 20),
        (scores.maintenance, 25),
    ])
}

fn average(scores: &[u8]) -> u8 {
    if scores.is_empty() {
        return 50;
    }
    (scores.iter().map(|score| u64::from(*score)).sum::<u64>() / scores.len() as u64) as u8
}

fn blend(parts: &[(u8, u8)]) -> u8 {
    let numerator = parts
        .iter()
        .map(|(score, weight)| u64::from(*score) * u64::from(*weight))
        .sum::<u64>();
    let denominator = parts
        .iter()
        .map(|(_, weight)| u64::from(*weight))
        .sum::<u64>()
        .max(1);
    (numerator / denominator) as u8
}

fn bool_score(present: bool) -> u8 {
    if present {
        100
    } else {
        30
    }
}

fn star_score(stars: Option<u64>) -> u8 {
    match stars.unwrap_or(0) {
        0 => 30,
        1..=9 => 45,
        10..=49 => 65,
        50..=199 => 82,
        _ => 100,
    }
}

fn issues_score(issues: Option<u64>) -> u8 {
    match issues {
        None => 60,
        Some(0..=10) => 95,
        Some(11..=50) => 80,
        Some(51..=100) => 65,
        Some(101..=250) => 45,
        Some(_) => 30,
    }
}

fn activity_score(days: Option<u64>) -> u8 {
    match days {
        None => 55,
        Some(0..=7) => 100,
        Some(8..=30) => 86,
        Some(31..=90) => 68,
        Some(91..=180) => 45,
        Some(_) => 25,
    }
}

fn response_score(hours: Option<u64>) -> u8 {
    match hours {
        None => 55,
        Some(0..=24) => 100,
        Some(25..=72) => 85,
        Some(73..=168) => 65,
        Some(169..=336) => 45,
        Some(_) => 30,
    }
}

#[cfg(test)]
mod tests {
    use super::{collect_findings, score_categories, weighted_average};
    use crate::local::LocalRepoInspection;
    use crate::model::{DataSource, GitHubMetrics, LocalSummary, MissingFile, ScorecardSummary};

    #[test]
    fn weighted_average_stays_bounded() {
        let score = weighted_average(&crate::model::CategoryScores {
            security: 100,
            community: 80,
            supply_chain: 60,
            maintenance: 40,
        });
        assert_eq!(score, 73);
    }

    #[test]
    fn missing_security_policy_becomes_top_finding() {
        let local = LocalRepoInspection {
            summary: LocalSummary {
                missing_files: vec![MissingFile {
                    key: "security-policy".to_string(),
                    suggested_path: "SECURITY.md".to_string(),
                    description: "Add security policy".to_string(),
                    auto_fixable: true,
                }],
                ..Default::default()
            },
        };
        let findings = collect_findings(
            &local,
            &GitHubMetrics::default(),
            &ScorecardSummary {
                source: DataSource::Fallback,
                score_out_of_ten: Some(8.0),
                normalized_score: 80,
                weak_checks: vec![],
                note: None,
            },
            false,
        );
        assert_eq!(
            findings.first().map(|finding| finding.title.as_str()),
            Some("Add SECURITY.md")
        );
    }

    #[test]
    fn category_scores_reflect_missing_docs() {
        let local = LocalRepoInspection {
            summary: LocalSummary {
                missing_files: vec![MissingFile {
                    key: "code-of-conduct".to_string(),
                    suggested_path: "CODE_OF_CONDUCT.md".to_string(),
                    description: "Add conduct".to_string(),
                    auto_fixable: true,
                }],
                ..Default::default()
            },
        };
        let scores = score_categories(
            &local,
            &GitHubMetrics::default(),
            &ScorecardSummary {
                source: DataSource::Fallback,
                score_out_of_ten: Some(8.8),
                normalized_score: 88,
                weak_checks: vec![],
                note: None,
            },
        );
        assert!(scores.community < scores.security);
    }
}
