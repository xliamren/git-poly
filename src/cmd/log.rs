use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use std::process::Command;

pub async fn run(repos: &[Repo], count: usize) -> Result<()> {
    println!("{} {}", "📜 Recent commits in all repos:".blue().bold(), format!("(last {})", count).dimmed());
    println!();
    
    for repo in repos {
        let output = Command::new("git")
            .args(["log", "--oneline", "-n", &count.to_string(), "--decorate"])
            .current_dir(&repo.path)
            .output()?;
        
        let log = String::from_utf8_lossy(&output.stdout);
        
        let emoji = if repo.is_root { "🏠" } else { "📁" };
        let ref_name = repo.current_ref()?;
        
        println!("{} {} ({}):", emoji, repo.name.cyan().bold(), ref_name.magenta());
        
        if log.trim().is_empty() {
            println!("  {} (no commits)", "∅".dimmed());
        } else {
            for line in log.lines() {
                // Highlight commit hash
                let parts: Vec<&str> = line.splitn(2, ' ').collect();
                if parts.len() == 2 {
                    let hash = parts[0];
                    let msg = parts[1];
                    println!("  {} {}", hash.yellow(), msg);
                } else {
                    println!("  {}", line);
                }
            }
        }
        
        println!();
    }
    
    Ok(())
}
