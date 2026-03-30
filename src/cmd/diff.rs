use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use std::process::Command;

pub async fn run(repos: &[Repo]) -> Result<()> {
    println!("{}", "📊 Diff summary of all repos:".blue().bold());
    println!();
    
    let mut has_changes = false;
    
    for repo in repos {
        // Get short stat
        let stat_output = Command::new("git")
            .args(["diff", "--stat"])
            .current_dir(&repo.path)
            .output()?;
        
        let staged_output = Command::new("git")
            .args(["diff", "--cached", "--stat"])
            .current_dir(&repo.path)
            .output()?;
        
        let stat = String::from_utf8_lossy(&stat_output.stdout);
        let staged_stat = String::from_utf8_lossy(&staged_output.stdout);
        
        let unstaged_count = stat.lines().filter(|l| !l.is_empty()).count();
        let staged_count = staged_stat.lines().filter(|l| !l.is_empty()).count();
        
        if unstaged_count == 0 && staged_count == 0 {
            println!("  {} {} {}", "✨".green(), repo.name.cyan(), "(no changes)".dimmed());
            continue;
        }
        
        has_changes = true;
        let emoji = if repo.is_root { "🏠" } else { "📁" };
        
        println!("{} {}:", emoji, repo.name.cyan().bold());
        
        if staged_count > 0 {
            println!("  {} Staged changes:", "▶".blue());
            for line in staged_stat.lines().filter(|l| !l.is_empty() && !l.contains("files? changed")) {
                println!("    {}", line);
            }
        }
        
        if unstaged_count > 0 {
            println!("  {} Unstaged changes:", "▶".yellow());
            for line in stat.lines().filter(|l| !l.is_empty() && !l.contains("files? changed")) {
                println!("    {}", line);
            }
        }
        
        println!();
    }
    
    if !has_changes {
        println!("{}", "All repos are clean ✨".green());
    }
    
    Ok(())
}
