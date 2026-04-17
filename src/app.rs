use crate::cache::CacheStore;
use crate::cli::{Cli, Commands};
use crate::config::AppConfig;
use crate::error::AppResult;
use crate::scan::{run_list, run_scan};
use clap::Parser;

pub async fn run() -> AppResult<()> {
    let cli = Cli::parse();
    let config = AppConfig::load()?;
    let cache = CacheStore::new(config.cache_root())?;

    match cli.command {
        Commands::Scan(args) => run_scan(args, config, cache).await,
        Commands::List(args) => run_list(args, cache),
    }
}
