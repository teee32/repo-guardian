use colored::Colorize;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    if let Err(error) = repo_guardian::app::run().await {
        eprintln!("{} {}", "error:".red().bold(), error);
        std::process::exit(1);
    }
}
