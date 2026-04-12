use colored::{ColoredString, Colorize};

use crate::model::{CategoryScore, ScoreBand, ScoreBreakdown, score_band};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Always,
    Never,
}

#[must_use]
pub fn render_console_report(breakdown: &ScoreBreakdown, color_mode: ColorMode) -> String {
    let mut lines = Vec::with_capacity(breakdown.categories.len() + 4);
    let total_line = format!(
        "Health score: {}/100 ({})",
        breakdown.total_score,
        breakdown.band.label()
    );
    lines.push(colorize(total_line, breakdown.band, color_mode));
    lines.push(String::from(""));
    lines.push(String::from("Breakdown"));
    lines.extend(
        breakdown
            .categories
            .iter()
            .map(|category| render_category_line(category, color_mode)),
    );
    lines.join("\n")
}

fn render_category_line(category: &CategoryScore, color_mode: ColorMode) -> String {
    let bar = score_bar(category.score);
    let line = format!(
        "- {:<12} {:>3}/100  {}  wt {:>2}%  {}",
        category.category.label(),
        category.score,
        bar,
        category.weight,
        category.summary
    );
    colorize(line, score_band(category.score), color_mode)
}

fn colorize(text: String, band: ScoreBand, color_mode: ColorMode) -> String {
    match color_mode {
        ColorMode::Always => apply_band_color(text, band).to_string(),
        ColorMode::Never => text,
    }
}

fn apply_band_color(text: String, band: ScoreBand) -> ColoredString {
    match band {
        ScoreBand::Excellent => text.bright_green().bold(),
        ScoreBand::Good => text.green(),
        ScoreBand::Fair => text.yellow(),
        ScoreBand::Poor => text.red().bold(),
    }
}

fn score_bar(score: u8) -> String {
    let filled = usize::from(score.div_ceil(10));
    let empty = 10usize.saturating_sub(filled);
    format!("{}{}", "█".repeat(filled), "░".repeat(empty))
}

#[cfg(test)]
mod tests {
    use super::{ColorMode, render_console_report, score_bar};
    use crate::model::ScoreBreakdown;

    #[test]
    fn renders_weighted_breakdown_without_color() {
        let report = render_console_report(
            &ScoreBreakdown::repo_guardian_default(92, 76, 81, 64),
            ColorMode::Never,
        );

        assert!(report.contains("Health score: 80/100 (good)"));
        assert!(report.contains("Security"));
        assert!(report.contains("Supply Chain"));
        assert!(report.contains("wt 35%"));
        assert!(report.contains("wt 25%"));
    }

    #[test]
    fn renders_ansi_when_color_is_enabled() {
        colored::control::set_override(true);
        let report = render_console_report(
            &ScoreBreakdown::repo_guardian_default(92, 76, 81, 64),
            ColorMode::Always,
        );

        assert!(report.contains("\u{1b}["));
        colored::control::unset_override();
    }

    #[test]
    fn score_bar_rounds_up_small_non_zero_scores() {
        assert_eq!(score_bar(0), "░░░░░░░░░░");
        assert_eq!(score_bar(1), "█░░░░░░░░░");
        assert_eq!(score_bar(91), "██████████");
    }
}
