use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;

mod cmd;
mod repo;

use repo::discover_repos;

#[derive(Parser)]
#[command(name = "git-poly")]
#[command(about = "Polyrepo workflow tool - submodule management made easy")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show status of all repos
    Status,
    /// Fetch all remotes in parallel
    Fetch,
    /// Pull all repos in parallel
    Pull {
        /// Branch name (defaults to current branch of each repo)
        #[arg(short, long)]
        branch: Option<String>,
    },
    /// Push all repos in parallel
    Push {
        /// Branch name (defaults to current branch of each repo)
        #[arg(short, long)]
        branch: Option<String>,
    },
    /// Stage all changes in all repos
    Add,
    /// Commit staged changes in all repos
    Commit {
        /// Commit message
        message: String,
    },
    /// Show diff summary of all repos
    Diff,
    /// Show recent commits in all repos
    Log {
        /// Number of commits to show
        #[arg(short, long, default_value = "5")]
        count: usize,
    },
    /// Switch all repos to a branch
    Switch {
        /// Branch name to switch to
        branch: String,
        /// Create the branch if it doesn't exist
        #[arg(short, long)]
        create: bool,
    },
    /// Atomic add-commit-push: stage, commit in all repos, then push all
    Acp {
        /// Commit message
        message: String,
    },
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("{} {}", "Error:".red().bold(), e);
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    
    // Discover repos from .gitmodules
    let repos = discover_repos()?;
    
    if repos.is_empty() {
        println!("{}", "No git repos found. Are you in a git repository?".yellow());
        return Ok(());
    }
    
    match cli.command {
        Commands::Status => cmd::status::run(&repos).await,
        Commands::Fetch => cmd::fetch::run(&repos).await,
        Commands::Pull { branch } => cmd::pull::run(&repos, branch).await,
        Commands::Push { branch } => cmd::push::run(&repos, branch).await,
        Commands::Add => cmd::add::run(&repos).await,
        Commands::Commit { message } => cmd::commit::run(&repos, &message).await,
        Commands::Diff => cmd::diff::run(&repos).await,
        Commands::Log { count } => cmd::log::run(&repos, count).await,
        Commands::Switch { branch, create } => cmd::switch::run(&repos, &branch, create).await,
        Commands::Acp { message } => cmd::acp::run(&repos, &message).await,
    }
}
