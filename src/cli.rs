use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(author, version, about = "Lightweight repository health scanner")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Scan a GitHub repository or local checkout.
    Scan(ScanArgs),
    /// List prior scan history.
    List(ListArgs),
}

#[derive(Debug, Args)]
#[command(group(
    ArgGroup::new("target")
        .required(true)
        .args(["repo", "local"])
))]
pub struct ScanArgs {
    /// GitHub repository in owner/repo form.
    #[arg(value_name = "OWNER/REPO")]
    pub repo: Option<String>,
    /// Scan a local repository path.
    #[arg(long, value_name = "PATH")]
    pub local: Option<PathBuf>,
    /// Generate missing local repository policy files from built-in templates.
    #[arg(long)]
    pub fix: bool,
    /// Emit machine-readable JSON.
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Emit machine-readable JSON.
    #[arg(long)]
    pub json: bool,
    /// Maximum number of history entries to show.
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
}
