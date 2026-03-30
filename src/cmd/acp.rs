use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use std::process::Command;

pub async fn run(repos: &[Repo], message: &str) -> Result<()> {
    println!("{}", "💾 Phase 1: Committing changes locally...".blue().bold());
    println!();
    
    let mut committed = vec![];
    let mut failed = vec![];
    
    for repo in repos {
        let repo_name = &repo.name;
        
        // Check if there are changes to commit
        match repo.has_changes() {
            Ok(false) => {
                println!("  {} {} {}", "⏭️".dimmed(), repo_name.cyan(), "no changes".dimmed());
                continue;
            }
            Ok(true) => {}
            Err(e) => {
                println!("  {} {} - failed to check: {}", "❌".red(), repo_name.cyan(), e);
                failed.push((repo_name.clone(), e.to_string()));
                continue;
            }
        }
        
        // Stage all changes
        let stage_result = Command::new("git")
            .args(["add", "-A"])
            .current_dir(&repo.path)
            .output();
        
        if let Err(e) = stage_result {
            println!("  {} {} - stage failed: {}", "❌".red(), repo_name.cyan(), e);
            failed.push((repo_name.clone(), e.to_string()));
            continue;
        }
        
        // Commit
        let commit_result = Command::new("git")
            .args(["commit", "-m", message])
            .current_dir(&repo.path)
            .output();
        
        match commit_result {
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr);
                if output.status.success() || stderr.contains("nothing to commit") {
                    println!("  {} {}: committed", "✅".green(), repo_name.cyan());
                    committed.push(repo.clone());
                } else {
                    println!("  {} {} - commit failed: {}", "❌".red(), repo_name.cyan(), stderr);
                    failed.push((repo_name.clone(), stderr.to_string()));
                }
            }
            Err(e) => {
                println!("  {} {} - commit error: {}", "❌".red(), repo_name.cyan(), e);
                failed.push((repo_name.clone(), e.to_string()));
            }
        }
    }
    
    if committed.is_empty() && failed.is_empty() {
        println!();
        println!("{}", "🤷 Nothing to commit".yellow());
        return Ok(());
    }
    
    if !failed.is_empty() && committed.is_empty() {
        println!();
        println!("{}", "✗ All commits failed".red().bold());
        return Err(anyhow::anyhow!("Failed to commit in any repo"));
    }
    
    // Phase 2: Push all committed repos
    println!();
    println!("{}", "🚀 Phase 2: Pushing to remote...".blue().bold());
    println!();
    
    let mut push_failed = vec![];
    
    for repo in &committed {
        let branch = repo.current_ref()?;
        
        match repo.push(&branch).await {
            Ok(_) => {
                println!("  {} {}: pushed to {}", "✅".green(), repo.name.cyan(), branch.magenta());
            }
            Err(e) => {
                println!("  {} {} - push failed: {}", "❌".red(), repo.name.cyan(), e);
                push_failed.push((repo.name.clone(), e.to_string()));
            }
        }
    }
    
    println!();
    
    if push_failed.is_empty() {
        println!("{}", "🎉 Atomic ACP complete!".green().bold());
    } else {
        println!("{}", "⚠️  Some pushes failed. Commits are local, you may need to push manually.".yellow().bold());
        return Err(anyhow::anyhow!("Push failed for some repos"));
    }
    
    Ok(())
}
