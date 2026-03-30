use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use std::process::Command;

pub async fn run(repos: &[Repo]) -> Result<()> {
    println!("{}", "📝 Staging all changes in all repos...".blue().bold());
    println!();
    
    let mut staged = vec![];
    let mut unchanged = vec![];
    let mut failed = vec![];
    
    for repo in repos {
        // Check if there are any changes (staged or unstaged)
        let output = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&repo.path)
            .output()?;
        
        let has_changes = !output.stdout.is_empty();
        
        if !has_changes {
            println!("  {} {} {}", "⏭️".dimmed(), repo.name.cyan(), "no changes".dimmed());
            unchanged.push(repo.name.clone());
            continue;
        }
        
        // Stage all changes
        let result = Command::new("git")
            .args(["add", "-A"])
            .current_dir(&repo.path)
            .output();
        
        match result {
            Ok(output) if output.status.success() => {
                println!("  {} {}: staged", "✅".green(), repo.name.cyan());
                staged.push(repo.name.clone());
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                println!("  {} {} - {}", "❌".red(), repo.name.cyan(), stderr.trim());
                failed.push((repo.name.clone(), stderr.to_string()));
            }
            Err(e) => {
                println!("  {} {} - {}", "❌".red(), repo.name.cyan(), e);
                failed.push((repo.name.clone(), e.to_string()));
            }
        }
    }
    
    println!();
    
    if staged.is_empty() && failed.is_empty() {
        println!("{}", "🤷 No changes to stage in any repo".yellow());
    } else if failed.is_empty() {
        println!("{}", format!("✓ Staged changes in {} repo(s)", staged.len()).green());
    } else {
        println!("{}", format!("⚠️ Staged {} repo(s), {} failed", staged.len(), failed.len()).yellow());
    }
    
    if !failed.is_empty() {
        return Err(anyhow::anyhow!("Some repos failed to stage"));
    }
    
    Ok(())
}
