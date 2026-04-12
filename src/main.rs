mod app;
mod cli;
mod fix;
mod history;
mod model;
mod output;
mod scorecard;

use std::process::ExitCode;

use app::run;
use clap::Parser;
use cli::Cli;

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
