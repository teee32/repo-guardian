use colored::Colorize;

fn main() {
    if let Err(error) = repo_guardian::app::run() {
        eprintln!("{} {}", "error:".red().bold(), error);
        std::process::exit(1);
    }
}
