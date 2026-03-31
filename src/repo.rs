use anyhow::Result;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Check if a directory is a git repository (handles both .git dir and .git file)
fn is_git_repo(path: &Path) -> bool {
    // Check for .git directory
    if path.join(".git").is_dir() {
        return true;
    }
    
    // Check for .git file (submodule case)
    let git_file = path.join(".git");
    if git_file.is_file() {
        if let Ok(content) = std::fs::read_to_string(&git_file) {
            return content.starts_with("gitdir:");
        }
    }
    
    false
}

#[derive(Debug, Clone)]
pub struct Repo {
    pub name: String,
    pub path: PathBuf,
    pub is_root: bool,
}

impl Repo {
    pub fn new(name: impl Into<String>, path: impl AsRef<Path>, is_root: bool) -> Self {
        Self {
            name: name.into(),
            path: path.as_ref().to_path_buf(),
            is_root,
        }
    }

    /// Get current branch or short hash if detached
    pub fn current_ref(&self) -> Result<String> {
        let output = Command::new("git")
            .args(["rev-parse", "--abbrev-ref", "HEAD"])
            .current_dir(&self.path)
            .output()?;

        let mut branch = String::from_utf8(output.stdout)?.trim().to_string();
        
        if branch == "HEAD" {
            // Detached, get short hash
            let output = Command::new("git")
                .args(["rev-parse", "--short", "HEAD"])
                .current_dir(&self.path)
                .output()?;
            branch = String::from_utf8(output.stdout)?.trim().to_string();
        }
        
        Ok(branch)
    }

    /// Get short status (-s)
    pub fn status_short(&self) -> Result<String> {
        let output = Command::new("git")
            .args(["status", "-s"])
            .current_dir(&self.path)
            .output()?;
        
        Ok(String::from_utf8(output.stdout)?)
    }

    /// Check if there are uncommitted changes
    pub fn has_changes(&self) -> Result<bool> {
        let output = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&self.path)
            .output()?;
        
        Ok(!output.stdout.is_empty())
    }

    /// Execute git fetch
    pub async fn fetch(&self) -> Result<()> {
        let path = self.path.clone();
        let name = self.name.clone();
        
        tokio::task::spawn_blocking(move || {
            let output = Command::new("git")
                .args(["fetch", "origin"])
                .current_dir(&path)
                .output()
                .map_err(|e| anyhow::anyhow!("{} fetch failed: {}", name, e))?;
            
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(anyhow::anyhow!("{} fetch error: {}", name, stderr));
            }
            
            Ok(())
        }).await.map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
    }

    /// Execute git pull
    pub async fn pull(&self, branch: &str) -> Result<()> {
        let path = self.path.clone();
        let name = self.name.clone();
        let branch = branch.to_string();
        
        tokio::task::spawn_blocking(move || {
            let output = Command::new("git")
                .args(["pull", "origin", &branch])
                .current_dir(&path)
                .output()
                .map_err(|e| anyhow::anyhow!("{} pull failed: {}", name, e))?;
            
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(anyhow::anyhow!("{} pull error: {}", name, stderr));
            }
            
            Ok(())
        }).await.map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
    }

    /// Execute git push
    pub async fn push(&self, branch: &str) -> Result<()> {
        let path = self.path.clone();
        let name = self.name.clone();
        let branch = branch.to_string();
        
        tokio::task::spawn_blocking(move || {
            let output = Command::new("git")
                .args(["push", "origin", &branch])
                .current_dir(&path)
                .output()
                .map_err(|e| anyhow::anyhow!("{} push failed: {}", name, e))?;
            
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(anyhow::anyhow!("{} push error: {}", name, stderr));
            }
            
            Ok(())
        }).await.map_err(|e| anyhow::anyhow!("Task join error: {}", e))?
    }
}

/// Discover repos from .gitmodules file
pub fn discover_repos() -> Result<Vec<Repo>> {
    let root = std::env::current_dir()?;
    let mut repos = vec![];
    
    // Add root repo
    if root.join(".git").exists() {
        repos.push(Repo::new("cohost", &root, true));
    }
    
    // Parse .gitmodules
    let gitmodules_path = root.join(".gitmodules");
    if gitmodules_path.exists() {
        let content = std::fs::read_to_string(&gitmodules_path)?;
        
        for line in content.lines() {
            if line.trim().starts_with("path = ") {
                let path_str = line.trim()
                    .strip_prefix("path = ")
                    .unwrap_or("")
                    .trim();
                
                let path = root.join(path_str);
                if path.exists() && is_git_repo(&path) {
                    let name = path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path_str);
                    
                    // Map full paths to short names
                    let display_name = match name {
                        "database" => "database",
                        "frontend" => "frontend",
                        "backend" => "backend",
                        _ => name,
                    };
                    
                    repos.push(Repo::new(display_name, path.clone(), false));
                }
            }
        }
    }
    
    // Fallback: check hardcoded paths if .gitmodules parsing fails
    if repos.len() <= 1 {
        let hardcoded = [
            ("database", root.join("database")),
            ("frontend", root.join("apps/frontend")),
            ("backend", root.join("apps/backend")),
        ];
        
        for (name, path) in hardcoded {
            if path.exists() && is_git_repo(&path) {
                // Check not already added
                if !repos.iter().any(|r| r.path == path) {
                    repos.push(Repo::new(name, path, false));
                }
            }
        }
    }
    
    Ok(repos)
}
