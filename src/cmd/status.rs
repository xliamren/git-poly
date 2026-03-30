use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;

pub async fn run(repos: &[Repo]) -> Result<()> {
    println!("{}", "📊 Status of all repos:".blue().bold());
    println!();
    
    for repo in repos {
        let ref_name = repo.current_ref()?;
        let status = repo.status_short()?;
        
        let emoji = if repo.is_root { "🏠" } else { "📁" };
        let changes_indicator = if status.is_empty() { 
            "✨ clean".green() 
        } else { 
            format!("{} modified", status.lines().count()).yellow() 
        };
        
        println!("{} {}: {} ({})", 
            emoji,
            repo.name.cyan().bold(),
            ref_name.magenta(),
            changes_indicator
        );
        
        // Print status details if dirty
        if !status.is_empty() {
            for line in status.lines() {
                println!("   {}", line);
            }
        }
    }
    
    println!();
    Ok(())
}
