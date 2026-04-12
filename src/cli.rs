use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "rgd",
    version,
    about = "Repo Guardian — tiny GitHub repo health checks"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Scan a GitHub repository or a local checkout.
    Scan(ScanArgs),
    /// Show scan history from the local cache.
    List(ListArgs),
}

#[derive(Debug, Args)]
pub struct ScanArgs {
    /// Remote target, for example `owner/repo` or `https://github.com/owner/repo`.
    pub target: Option<String>,

    /// Scan a local repository path instead of a remote repo.
    #[arg(long)]
    pub local: Option<PathBuf>,

    /// Print machine-readable JSON.
    #[arg(long)]
    pub json: bool,

    /// Generate missing local best-practice files when possible.
    #[arg(long)]
    pub fix: bool,

    /// Cache time-to-live in seconds.
    #[arg(long, default_value_t = 3_600)]
    pub cache: u64,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Print machine-readable JSON.
    #[arg(long)]
    pub json: bool,

    /// Number of records to show.
    #[arg(long, default_value_t = 20)]
    pub limit: usize,
}
