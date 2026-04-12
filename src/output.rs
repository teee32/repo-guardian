use colored::Colorize;

use crate::app::{AppError, AppResult};
use crate::model::ScanRecord;

pub fn print_scan(record: &ScanRecord, json: bool) -> AppResult<()> {
    if json {
        let body = serde_json::to_string_pretty(record).map_err(AppError::from)?;
        println!("{body}");
        return Ok(());
    }

    let target = record.target.display_name();
    let score = format_score(record.score);
    println!("{} {}", "Repo Guardian".bold(), target.bold());
    println!(
        "{} {} ({})",
        "score".blue().bold(),
        score,
        record.breakdown.band.label()
    );
    println!("{}", "breakdown".blue().bold());
    for category in &record.breakdown.categories {
        println!("  {}: {}", category.category.label(), category.score);
    }
    println!(
        "{} {}",
        "scanned_at".blue().bold(),
        record.scanned_at_epoch_secs
    );
    println!(
        "{} {}",
        "default_branch".blue().bold(),
        opt(&record.summary.default_branch)
    );
    println!(
        "{} {}",
        "license".blue().bold(),
        opt(&record.summary.license)
    );
    println!(
        "{} {}",
        "package_manager".blue().bold(),
        opt(&record.summary.package_manager)
    );
    println!(
        "{} {}",
        "archived".blue().bold(),
        yes_no(record.summary.archived)
    );
    println!();
    println!("{}", "signals".blue().bold());
    println!("  README: {}", yes_no(record.files.readme));
    println!("  LICENSE: {}", yes_no(record.files.license));
    println!("  SECURITY.md: {}", yes_no(record.files.security_policy));
    println!(
        "  CODE_OF_CONDUCT.md: {}",
        yes_no(record.files.code_of_conduct)
    );
    println!("  CONTRIBUTING.md: {}", yes_no(record.files.contributing));
    println!("  CI workflows: {}", yes_no(record.files.ci));
    println!("  Dependabot: {}", yes_no(record.files.dependabot));
    println!("  Cargo.lock: {}", yes_no(record.files.cargo_lock));

    if !record.top_fixes.is_empty() {
        println!();
        println!("{}", "top fixes".blue().bold());
        for fix in &record.top_fixes {
            println!("  - {fix}");
        }
    }

    if let Some(score) = record.scorecard.score {
        println!();
        println!(
            "{} {:.1}/10 via {}",
            "scorecard".blue().bold(),
            score,
            record.scorecard.source
        );
    }
    if let Some(note) = &record.scorecard.note {
        println!("{} {}", "scorecard_note".blue().bold(), note);
    }
    if !record.source_notes.is_empty() {
        println!();
        println!("{}", "notes".blue().bold());
        for note in &record.source_notes {
            println!("  - {note}");
        }
    }

    Ok(())
}

pub fn print_history(records: &[ScanRecord], json: bool) -> AppResult<()> {
    if json {
        let body = serde_json::to_string_pretty(records).map_err(AppError::from)?;
        println!("{body}");
        return Ok(());
    }

    if records.is_empty() {
        println!("No scan history yet.");
        return Ok(());
    }

    println!("{}", "Recent scans".bold());
    for record in records {
        println!(
            "- {} | score {} | scanned_at {}",
            record.target.display_name().bold(),
            format_score(record.score),
            record.scanned_at_epoch_secs
        );
    }
    Ok(())
}

fn opt(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or("-")
}

fn yes_no(value: bool) -> colored::ColoredString {
    if value { "yes".green() } else { "no".red() }
}

fn format_score(score: u8) -> colored::ColoredString {
    let score_text = format!("{score}/100");
    match score {
        85..=100 => score_text.green().bold(),
        70..=84 => score_text.yellow().bold(),
        _ => score_text.red().bold(),
    }
}
