use crate::repo::Repo;
use anyhow::Result;
use colored::Colorize;
use std::process::Command;
use tokio::task::JoinSet;

pub async fn run(repos: &[Repo], branch: &str, create: bool) -> Result<()> {
    let action = if create { "creating and switching to" } else { "switching to" };
    println!("{} {}", format!("🔄 {} all repos to", action).blue().bold(), branch.magenta());
    println!();
    
    let mut set = JoinSet::new();
    
    for repo in repos {
        let repo = repo.clone();
        let branch = branch.to_string();
        let create_flag = create;
        
        set.spawn(async move {
            let args = if create_flag {
                vec!["switch", "-c", &branch]
            } else {
                vec!["switch", &branch]
            };
            
            let output = Command::new("git")
                .args(&args)
                .current_dir(&repo.path)
                .output();
            
            match output {
                Ok(out) if out.status.success() => Ok((repo.name, branch)),
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    Err((repo.name, stderr.to_string()))
                }
                Err(e) => Err((repo.name, e.to_string())),
            }
        });
    }
    
    let mut errors = vec![];
    while let Some(result) = set.join_next().await {
        match result {
            Ok(Ok((name, branch))) => {
                println!("  {} {} → {}", "✅".green(), name.cyan(), branch.magenta());
            }
            Ok(Err((name, e))) => {
                println!("  {} {} - {}", "❌".red(), name.cyan(), e.trim());
                errors.push((name, e));
            }
            Err(e) => {
                println!("  {} Task error: {}", "❌".red(), e);
            }
        }
    }
    
    println!();
    
    if errors.is_empty() {
        println!("{}", "✓ All repos switched".green());
    } else {
        println!("{}", format!("✗ {} repo(s) failed", errors.len()).red());
        return Err(anyhow::anyhow!("Some switches failed"));
    }
    
    Ok(())
}
