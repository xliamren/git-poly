use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use tokio::task::JoinSet;

pub async fn run(repos: &[Repo], branch: Option<String>) -> Result<()> {
    let branch_display = branch.as_deref().unwrap_or("<current>");
    println!("{} {}", "📥 Pulling all repos in parallel...".blue().bold(), format!("(branch: {})", branch_display).dimmed());
    println!();
    
    let mut set = JoinSet::new();
    
    // Spawn all pull tasks concurrently
    for repo in repos {
        let repo = repo.clone();
        let branch = branch.clone();
        
        set.spawn(async move {
            let target_branch = branch.unwrap_or_else(|| {
                repo.current_ref().unwrap_or_else(|_| "main".to_string())
            });
            
            match repo.pull(&target_branch).await {
                Ok(_) => Ok((repo.name, target_branch)),
                Err(e) => Err((repo.name, e.to_string())),
            }
        });
    }
    
    // Collect results
    let mut errors = vec![];
    while let Some(result) = set.join_next().await {
        match result {
            Ok(Ok((name, branch))) => {
                println!("  {} {} pulled {}", "✅".green(), name.cyan(), format!("({})", branch).dimmed());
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
        println!("{}", "✓ All repos updated".green());
    } else {
        println!("{}", format!("✗ {} repo(s) failed", errors.len()).red());
        return Err(anyhow::anyhow!("Some pulls failed"));
    }
    
    Ok(())
}
