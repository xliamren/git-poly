use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use std::process::Command;

pub async fn run(repos: &[Repo], message: &str) -> Result<()> {
    println!("{} {}", "💾 Committing changes in all repos...".blue().bold(), format!("(message: {})", message).dimmed());
    println!();
    
    let mut committed = vec![];
    let mut unchanged = vec![];
    let mut failed = vec![];
    
    for repo in repos {
        // Check if there are staged changes
        let staged_output = Command::new("git")
            .args(["diff", "--cached", "--quiet"])
            .current_dir(&repo.path)
            .output()?;
        
        let has_staged = !staged_output.status.success();
        
        if !has_staged {
            println!("  {} {} {}", "⏭️".dimmed(), repo.name.cyan(), "nothing to commit".dimmed());
            unchanged.push(repo.name.clone());
            continue;
        }
        
        // Commit
        let result = Command::new("git")
            .args(["commit", "-m", message])
            .current_dir(&repo.path)
            .output();
        
        match result {
            Ok(output) if output.status.success() => {
                println!("  {} {}: committed", "✅".green(), repo.name.cyan());
                committed.push(repo.name.clone());
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                // Handle "nothing to commit" as skip, not error
                if stderr.contains("nothing to commit") {
                    println!("  {} {} {}", "⏭️".dimmed(), repo.name.cyan(), "nothing to commit".dimmed());
                    unchanged.push(repo.name.clone());
                } else {
                    println!("  {} {} - {}", "❌".red(), repo.name.cyan(), stderr.trim());
                    failed.push((repo.name.clone(), stderr.to_string()));
                }
            }
            Err(e) => {
                println!("  {} {} - {}", "❌".red(), repo.name.cyan(), e);
                failed.push((repo.name.clone(), e.to_string()));
            }
        }
    }
    
    println!();
    
    if committed.is_empty() && failed.is_empty() {
        println!("{}", "🤷 No commits made".yellow());
    } else if failed.is_empty() {
        println!("{}", format!("✓ Committed {} repo(s)", committed.len()).green());
    } else {
        println!("{}", format!("⚠️ Committed {} repo(s), {} failed", committed.len(), failed.len()).yellow());
        return Err(anyhow::anyhow!("Some commits failed"));
    }
    
    Ok(())
}
