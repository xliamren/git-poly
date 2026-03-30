use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use tokio::task::JoinSet;

pub async fn run(repos: &[Repo]) -> Result<()> {
    println!("{}", "📡 Fetching all repos in parallel...".blue().bold());
    println!();
    
    let mut set = JoinSet::new();
    
    // Spawn all fetch tasks concurrently
    for repo in repos {
        set.spawn(fetch_one(repo.clone()));
    }
    
    // Collect results
    let mut errors = vec![];
    while let Some(result) = set.join_next().await {
        match result {
            Ok(Ok((name, true))) => {
                println!("  {} {}", "✅".green(), name.cyan());
            }
            Ok(Ok((name, false))) => {
                println!("  {} {} {}", "⚠️".yellow(), name.cyan(), "(no changes)".dimmed());
            }
            Ok(Err((name, e))) => {
                println!("  {} {} - {}", "❌".red(), name.cyan(), e);
                errors.push((name, e));
            }
            Err(e) => {
                println!("  {} Task error: {}", "❌".red(), e);
            }
        }
    }
    
    println!();
    
    if errors.is_empty() {
        println!("{}", "✓ All repos fetched successfully".green());
    } else {
        println!("{}", format!("✗ {} repo(s) failed", errors.len()).red());
        return Err(anyhow::anyhow!("Some fetches failed"));
    }
    
    Ok(())
}

async fn fetch_one(repo: Repo) -> Result<(String, bool), (String, String)> {
    let name = repo.name.clone();
    
    match repo.fetch().await {
        Ok(_) => Ok((name, true)),
        Err(e) => Err((name, e.to_string())),
    }
}
