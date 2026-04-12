use crate::model::{Finding, GeneratedFile, GitHubMetrics, HistoryEntry, ScanReport, Suggestion};
use crate::time::{age_label, hours_label, relative_unix_label};
use colored::{ColoredString, Colorize};
use std::collections::HashMap;

pub fn print_scan(report: &ScanReport) {
    println!();
    println!("{} {}", "🛡".bright_green(), "Repo Guardian".bold());
    println!("{}", report.target.display.bright_white().bold());
    println!("{}", "─".repeat(56).dimmed());
    println!(
        "{} {}",
        score_chip(report.overall_score),
        status_label(report.overall_score).bold()
    );
    println!();
    println!("{}", "Breakdown".bold());
    print_score_line("Security", report.category_scores.security);
    print_score_line("Community", report.category_scores.community);
    print_score_line("Supply chain", report.category_scores.supply_chain);
    print_score_line("Maintenance", report.category_scores.maintenance);
    println!();
    println!("{}", "Signals".bold());
    print_metric("GitHub", &source_badge(report.github.source.label()));
    let scorecard_value = match report.scorecard.score_out_of_ten {
        Some(score) => format!(
            "{score:.1}/10 {}",
            source_badge(report.scorecard.source.label())
        ),
        None => format!("n/a {}", source_badge(report.scorecard.source.label())),
    };
    print_metric("Scorecard", &scorecard_value);
    print_metric(
        "Stars",
        &report
            .github
            .stars
            .map(|value| value.to_string())
            .unwrap_or_else(|| "n/a".to_string()),
    );
    print_metric(
        "Open issues",
        &report
            .github
            .open_issues
            .map(|value| value.to_string())
            .unwrap_or_else(|| "n/a".to_string()),
    );
    print_metric(
        "Last commit",
        &format!(
            "{}{}",
            age_label(
                report
                    .github
                    .last_commit_age_days
                    .or(report.local.last_local_commit_age_days)
            ),
            report
                .github
                .last_commit_at
                .as_ref()
                .or(report.local.last_local_commit_at.as_ref())
                .map(|value| format!(" • {value}"))
                .unwrap_or_default()
        ),
    );
    print_metric("PR response", &hours_label(report.github.pr_response_hours));

    if !report.local.missing_files.is_empty() {
        println!();
        println!("{}", "Missing files".bold());
        for missing in &report.local.missing_files {
            let auto = if missing.auto_fixable {
                "auto-fix".bright_green()
            } else {
                "manual".yellow()
            };
            println!(
                "  • {} {} — {}",
                missing.suggested_path.bold(),
                format!("[{auto}]").dimmed(),
                missing.description.dimmed()
            );
        }
    }

    if !report.top_suggestions.is_empty() {
        println!();
        println!("{}", "Top 3 fixes".bold());
        for suggestion in &report.top_suggestions {
            print_suggestion(suggestion);
        }
    }

    print_generated_files(&report.fixes_applied);
    print_notes(&report.notes);
    print_findings_summary(&report.findings, &report.github);
}

pub fn print_history(history: &[HistoryEntry]) {
    println!("{}", "Recent scans".bold());
    println!("{}", "─".repeat(72).dimmed());
    if history.is_empty() {
        println!("No cached scans yet.");
        return;
    }

    let rows = build_history_rows(history);
    for row in rows.iter().rev() {
        let delta = row
            .delta
            .map(render_delta)
            .unwrap_or_else(|| "   ·".dimmed().to_string());
        println!(
            "{}  {}  {:<6}  {:<10} {}",
            score_chip(row.entry.overall_score),
            delta,
            row.entry.mode.bold(),
            relative_unix_label(row.entry.scanned_at).dimmed(),
            row.entry.target
        );
    }
}

fn print_metric(label: &str, value: &str) {
    println!("  {:<14} {}", label.dimmed(), value);
}

fn print_score_line(label: &str, score: u8) {
    let filled = usize::from(score / 10).min(10);
    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(10 - filled));
    println!("  {:<12} {:>3}  {}", label, score, bar_color(score, &bar));
}

fn print_suggestion(suggestion: &Suggestion) {
    let auto = if suggestion.auto_fixable {
        "auto-fix".bright_green()
    } else {
        "manual".yellow()
    };
    println!(
        "  {} {} {}\n     {}",
        priority_badge(suggestion.priority),
        suggestion.title.bold(),
        format!("[{auto}]").dimmed(),
        suggestion.detail.dimmed(),
    );
}

fn status_label(score: u8) -> ColoredString {
    match score {
        85..=100 => "Excellent".bright_green(),
        70..=84 => "Healthy".green(),
        50..=69 => "Needs attention".yellow(),
        _ => "At risk".red(),
    }
}

fn score_chip(score: u8) -> ColoredString {
    format!("{:>3}/100", score).bold().color(match score {
        85..=100 => colored::Color::BrightGreen,
        70..=84 => colored::Color::Green,
        50..=69 => colored::Color::Yellow,
        _ => colored::Color::Red,
    })
}

fn bar_color(score: u8, bar: &str) -> ColoredString {
    match score {
        85..=100 => bar.bright_green(),
        70..=84 => bar.green(),
        50..=69 => bar.yellow(),
        _ => bar.red(),
    }
}

fn priority_badge(priority: u8) -> ColoredString {
    match priority {
        85..=100 => "[P1]".red().bold(),
        70..=84 => "[P2]".yellow().bold(),
        _ => "[P3]".cyan().bold(),
    }
}

fn source_badge(label: &str) -> ColoredString {
    match label {
        "live" => format!("[{label}]").bright_green(),
        "cache" => format!("[{label}]").green(),
        "stale-cache" => format!("[{label}]").yellow(),
        "fallback" => format!("[{label}]").yellow(),
        "local" => format!("[{label}]").cyan(),
        _ => format!("[{label}]").dimmed(),
    }
}

fn render_delta(delta: i16) -> String {
    match delta.cmp(&0) {
        std::cmp::Ordering::Greater => format!("{:+}", delta).bright_green().to_string(),
        std::cmp::Ordering::Less => format!("{:+}", delta).red().to_string(),
        std::cmp::Ordering::Equal => "  0".dimmed().to_string(),
    }
}

fn print_generated_files(files: &[GeneratedFile]) {
    if files.is_empty() {
        return;
    }
    println!();
    println!("{}", "Auto-fix applied".bold());
    for file in files {
        println!("  ✅ {} {}", file.action.bright_green(), file.path.bold());
    }
}

fn print_notes(notes: &[String]) {
    if notes.is_empty() {
        return;
    }
    println!();
    println!("{}", "Notes".bold());
    for note in notes {
        println!("  • {}", note.dimmed());
    }
}

fn print_findings_summary(findings: &[Finding], github: &GitHubMetrics) {
    if findings.is_empty() {
        println!();
        println!(
            "{}",
            "No urgent findings — nice work.".bright_green().bold()
        );
        return;
    }

    let high_priority = findings
        .iter()
        .filter(|finding| finding.priority >= 80)
        .count();
    println!();
    println!(
        "{} {} total findings • {} high priority • GitHub {}",
        "Summary".bold(),
        findings.len(),
        high_priority,
        github.source.label()
    );
}

fn build_history_rows<'a>(history: &'a [HistoryEntry]) -> Vec<HistoryRow<'a>> {
    let mut previous_scores = HashMap::<&str, u8>::new();
    let mut rows = Vec::with_capacity(history.len());
    for entry in history {
        let delta = previous_scores
            .insert(entry.target.as_str(), entry.overall_score)
            .map(|prev| i16::from(entry.overall_score) - i16::from(prev));
        rows.push(HistoryRow { entry, delta });
    }
    rows
}

struct HistoryRow<'a> {
    entry: &'a HistoryEntry,
    delta: Option<i16>,
}
