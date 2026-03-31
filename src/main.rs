use anyhow::Result;
use clap::{Parser, Subcommand};
use colored::Colorize;

mod cmd;
mod config;
mod plugins;
mod repo;

use config::Config;
use plugins::create_plugin;
use repo::discover_repos;

#[derive(Parser)]
#[command(name = "git-poly")]
#[command(about = "Polyrepo workflow tool - submodule management made easy")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
    
    /// Plugin command and arguments (when no built-in command matches)
    #[arg(allow_hyphen_values = true)]
    plugin_args: Vec<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize polyrepo configuration
    Init,
    /// Check submodule version consistency
    Check,
    /// Sync submodule versions across repos (defaults to all inconsistent submodules)
    Sync {
        /// Submodule name to sync (optional, defaults to all inconsistent)
        submodule: Option<String>,
    },
    /// Clean submodule state
    Clean,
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
    
    // Handle init command first (doesn't need repos)
    if let Some(Commands::Init) = cli.command {
        return cmd::init::run().await;
    }
    
    // Load configuration
    let config = Config::load()?;
    
    // Discover repos from .gitmodules
    let mut repos = discover_repos()?;
    
    // Apply repository filters from config
    if config.repositories.exclude.is_empty() {
        // No exclusions, use default behavior
        if !config.repositories.root {
            repos.retain(|r| !r.is_root);
        }
        if !config.repositories.submodules {
            repos.retain(|r| r.is_root);
        }
    } else {
        // Apply exclusions
        repos.retain(|r| !config.repositories.exclude.contains(&r.name));
    }
    
    if repos.is_empty() {
        println!("{}", "No git repos found. Are you in a git repository?".yellow());
        return Ok(());
    }
    
    // Handle commands
    match cli.command {
        Some(Commands::Init) => cmd::init::run().await,
        Some(Commands::Check) => cmd::submodules::run_check().await,
        Some(Commands::Sync { submodule }) => cmd::submodules::run_sync(submodule).await,
        Some(Commands::Clean) => cmd::submodules::run_clean().await,
        Some(Commands::Status) => cmd::status::run(&repos).await,
        Some(Commands::Fetch) => cmd::fetch::run(&repos).await,
        Some(Commands::Pull { branch }) => cmd::pull::run(&repos, branch).await,
        Some(Commands::Push { branch }) => cmd::push::run(&repos, branch).await,
        Some(Commands::Add) => cmd::add::run(&repos).await,
        Some(Commands::Commit { message }) => cmd::commit::run(&repos, &message).await,
        Some(Commands::Diff) => cmd::diff::run(&repos).await,
        Some(Commands::Log { count }) => cmd::log::run(&repos, count).await,
        Some(Commands::Switch { branch, create }) => cmd::switch::run(&repos, &branch, create).await,
        Some(Commands::Acp { message }) => cmd::acp::run(&repos, &message).await,
        None => {
            // Try plugin command
            if cli.plugin_args.is_empty() {
                print_help(&config);
                return Ok(());
            }
            
            let plugin_name = &cli.plugin_args[0];
            let plugin_args = &cli.plugin_args[1..];
            
            // Check if it's a built-in command
            match plugin_name.as_str() {
                "init" => cmd::init::run().await,
                "check" => cmd::submodules::run_check().await,
                "sync" => cmd::submodules::run_sync(None).await,
                "clean" => cmd::submodules::run_clean().await,
                "status" => cmd::status::run(&repos).await,
                "fetch" => cmd::fetch::run(&repos).await,
                "pull" => cmd::pull::run(&repos, None).await,
                "push" => cmd::push::run(&repos, None).await,
                "add" => cmd::add::run(&repos).await,
                "commit" => {
                    if plugin_args.is_empty() {
                        return Err(anyhow::anyhow!("commit requires a message"));
                    }
                    cmd::commit::run(&repos, &plugin_args[0]).await
                },
                "diff" => cmd::diff::run(&repos).await,
                "log" => cmd::log::run(&repos, 5).await,
                "switch" => {
                    if plugin_args.is_empty() {
                        return Err(anyhow::anyhow!("switch requires a branch name"));
                    }
                    cmd::switch::run(&repos, &plugin_args[0], false).await
                },
                "acp" => {
                    if plugin_args.is_empty() {
                        return Err(anyhow::anyhow!("acp requires a message"));
                    }
                    cmd::acp::run(&repos, &plugin_args[0]).await
                },
                _ => {
                    // Try plugin
                    let plugin = create_plugin(plugin_name.clone(), &config)?;
                    plugin.execute(&repos, plugin_args, &config).await
                }
            }
        }
    }
}

fn print_help(config: &Config) {
    println!("Polyrepo workflow tool - submodule management made easy\n");
    
    println!("Built-in commands:");
    println!("  init      Initialize polyrepo configuration");
    println!("  check     Check submodule version consistency");
    println!("  sync      Sync shared dependency versions across repos");
    println!("  clean     Clean submodule state");
    println!("  status    Show status of all repos");
    println!("  fetch     Fetch all remotes in parallel");
    println!("  pull      Pull all repos in parallel");
    println!("  push      Push all repos in parallel");
    println!("  add       Stage all changes in all repos");
    println!("  commit    Commit staged changes in all repos");
    println!("  diff      Show diff summary of all repos");
    println!("  log       Show recent commits in all repos");
    println!("  switch    Switch all repos to a branch");
    println!("  acp       Atomic add-commit-push");
    
    if !config.plugins.is_empty() {
        println!("\nPlugin commands:");
        for (name, plugin) in &config.plugins {
            if let Some(help) = &plugin.help {
                println!("  {}    {}", name, help);
            } else {
                println!("  {}    {}", name, plugin.description);
            }
        }
    }
    
    println!("\nUse 'git poly <command> --help' for more information.");
}
