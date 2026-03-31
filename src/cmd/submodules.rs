use crate::repo::discover_repos;
use anyhow::Result;
use colored::Colorize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
struct SharedDependency {
    name: String,
    version: String,
    repo: String,
    source: String, // package.json, requirements.txt, Cargo.toml, etc.
}

pub async fn run_check() -> Result<()> {
    println!("🔍 Checking submodule consistency...");
    println!();
    
    let repos = discover_repos()?;
    
    // 检查子模块一致性
    let mut consistent_count = 0;
    let mut inconsistent_count = 0;
    
    // 扫描所有仓库的 .gitmodules 和嵌套子模块
    let mut submodule_refs: HashMap<String, Vec<(String, String)>> = HashMap::new();
    
    for repo in &repos {
        // 1. 从 .gitmodules 解析
        if let Ok(submodules) = parse_gitmodules(&repo.path) {
            for (name, commit) in submodules {
                submodule_refs.entry(name.clone()).or_insert_with(Vec::new)
                    .push((repo.name.clone(), commit));
            }
        }
        
        // 2. 检测嵌套子模块（对于没有 .gitmodules 的 repo）
        if let Ok(nested) = detect_nested_submodules(&repo.path, &repo.name) {
            for (name, commit) in nested {
                // 避免重复添加
                let entry = submodule_refs.entry(name.clone()).or_insert_with(Vec::new);
                if !entry.iter().any(|(r, _)| r == &repo.name) {
                    entry.push((repo.name.clone(), commit));
                }
            }
        }
    }
    
    if submodule_refs.is_empty() {
        println!("ℹ️  No submodules found in any .gitmodules files");
        return Ok(());
    }
    
    // 检查每个子模块的版本一致性
    for (submodule_name, refs) in submodule_refs {
        if refs.len() > 1 {
            println!("📦 {}", submodule_name.cyan());
            
            let unique_commits: HashSet<_> = refs.iter().map(|(_, commit)| commit).collect();
            
            if unique_commits.len() == 1 {
                let commit = &refs[0].1;
                println!("  ✅ All {} repos use {}", refs.len().to_string().green(), &commit[..8].yellow());
                consistent_count += 1;
            } else {
                println!("  ⚠️  Inconsistent versions:");
                for (repo, commit) in &refs {
                    println!("    {} {}", repo.cyan(), &commit[..8].yellow());
                }
                inconsistent_count += 1;
                
                // 找出最常见的版本
                let mut commit_counts = HashMap::new();
                for (_, commit) in &refs {
                    *commit_counts.entry(commit).or_insert(0) += 1;
                }
                
                let most_common = commit_counts.iter()
                    .max_by_key(|(_, &count)| count)
                    .map(|(commit, _)| *commit);
                
                if let Some(common_commit) = most_common {
                    println!("  💡 Most common: {}", &common_commit[..8].green());
                    println!("     Run {} to sync", format!("git poly sync {} {}", submodule_name, &common_commit[..8]).cyan());
                }
            }
            println!();
        } else {
            // 只有一个仓库使用的子模块，跳过
            println!("📦 {} (used by {} only)", submodule_name.dimmed(), refs[0].0.dimmed());
        }
    }
    
    // 总结
    if inconsistent_count == 0 {
        println!("✅ All {} shared submodules are consistent", consistent_count.to_string().green());
    } else {
        println!("⚠️  {} submodules inconsistent, {} consistent", 
            inconsistent_count.to_string().yellow(), 
            consistent_count.to_string().green()
        );
    }
    
    Ok(())
}

pub async fn run_sync(submodule_name: Option<String>) -> Result<()> {
    println!("� Syncing submodule versions...");
    println!();
    
    let repos = discover_repos()?;
    
    // 收集所有子模块信息
    let mut submodule_refs: HashMap<String, Vec<(String, String)>> = HashMap::new();
    
    for repo in &repos {
        if let Ok(submodules) = parse_gitmodules(&repo.path) {
            for (name, commit) in submodules {
                submodule_refs.entry(name.clone()).or_insert_with(Vec::new)
                    .push((repo.name.clone(), commit));
            }
        }
    }
    
    if submodule_refs.is_empty() {
        println!("ℹ️  No submodules found");
        return Ok(());
    }
    
    // 确定要同步的子模块
    let submodules_to_sync: Vec<String> = if let Some(name) = submodule_name {
        if submodule_refs.contains_key(&name) {
            vec![name]
        } else {
            println!("❌ Submodule '{}' not found", name.red());
            return Ok(());
        }
    } else {
        // 找出有多个版本的子模块
        submodule_refs
            .iter()
            .filter(|(_, refs)| {
                let unique: std::collections::HashSet<_> = refs.iter().map(|(_, c)| c).collect();
                unique.len() > 1
            })
            .map(|(name, _)| name.clone())
            .collect()
    };
    
    if submodules_to_sync.is_empty() {
        println!("✅ All submodules are already consistent");
        return Ok(());
    }
    
    // 同步每个子模块
    for submodule_name in submodules_to_sync {
        sync_submodule(&submodule_name, &submodule_refs[&submodule_name], &repos).await?;
    }
    
    println!("✅ Submodule sync complete");
    Ok(())
}

async fn sync_submodule(name: &str, refs: &[(String, String)], repos: &[crate::repo::Repo]) -> Result<()> {
    println!("📦 {}", name.cyan());
    println!();
    
    // 1. 获取 cohost 的分支作为基准
    let cohost = repos.iter().find(|r| r.is_root).ok_or_else(|| {
        anyhow::anyhow!("Cohost root repo not found")
    })?;
    
    let cohost_branch = get_current_branch(&cohost.path)?;
    println!("  📍 Cohost branch: {}", cohost_branch.cyan());
    
    // 2. 找出每个 repo 中 submodule 的 commit 和对应的 branch
    let mut repo_commits: Vec<(String, String, String)> = Vec::new(); // (repo_name, commit, branch)
    for (repo_name, commit) in refs {
        let repo = repos.iter().find(|r| r.name == *repo_name).ok_or_else(|| {
            anyhow::anyhow!("Repository {} not found", repo_name)
        })?;
        let branch = get_submodule_branch(&repo.path, name, &cohost_branch)?;
        repo_commits.push((repo_name.clone(), commit.clone(), branch));
    }
    
    // 3. 找出"最新"的 commit（假设：已 push 到远程的那个是最新的）
    // 策略：检查哪个 commit 在远程分支上
    let submodule_path = get_submodule_path(&cohost.path, name)?;
    let cohost_submodule_full = cohost.path.join(&submodule_path);
    
    let target_commit = find_latest_commit_on_remote(&repo_commits, &cohost_submodule_full, &cohost_branch).await?;
    println!("  🎯 Target version: {}", &target_commit[..8].green());
    println!();
    
    // 4. 找到拥有 target_commit 的那个 repo（最新的），确保它已 push
    let latest_repo = repo_commits.iter()
        .find(|(_, commit, _)| commit == &target_commit)
        .map(|(name, _, _)| name.clone())
        .ok_or_else(|| anyhow::anyhow!("Cannot find repo with target commit"))?;
    
    println!("  📤 Ensuring {} (latest) is pushed...", latest_repo.cyan());
    if let Some(repo) = repos.iter().find(|r| r.name == latest_repo) {
        if let Err(e) = ensure_pushed(&repo.path).await {
            println!("    ⚠️  Push check: {}", e);
        }
    }
    
    // 5. 同步其他 repo（不包括最新的那个）
    let other_repos: Vec<&str> = repo_commits.iter()
        .filter(|(name, commit, _)| commit != &target_commit && name != &latest_repo)
        .map(|(name, _, _)| name.as_str())
        .collect();
    
    if other_repos.is_empty() {
        println!("  ✅ All repos already at target version");
        return Ok(());
    }
    
    // 6. 同步每个其他 repo 中的子模块
    for repo_name in other_repos {
        let repo = repos.iter().find(|r| r.name == repo_name).ok_or_else(|| {
            anyhow::anyhow!("Repository {} not found", repo_name)
        })?;
        
        println!("  🔄 Syncing {}...", repo_name.cyan());
        
        // 获取子模块路径
        let submodule_path = get_submodule_path(&repo.path, name)?;
        let full_path = repo.path.join(&submodule_path);
        
        // 在子模块中拉取并切换到目标版本
        match sync_submodule_to_commit_safe(&full_path, &target_commit, &cohost_branch).await {
            Ok(_) => {
                println!("    ✓ Updated to {}", &target_commit[..8].green());
            }
            Err(e) => {
                println!("    ❌ Failed: {}", e);
                continue;
            }
        }
        
        // 在父仓库中暂存子模块更改
        let output = Command::new("git")
            .args(["add", &submodule_path])
            .current_dir(&repo.path)
            .output()?;
        
        if output.status.success() {
            println!("    ✓ Staged changes");
        }
        
        println!();
    }
    
    // 提示用户提交
    println!("  💡 Run 'git poly acp \"chore: sync {} submodule\"' to commit", name);
    println!();
    
    Ok(())
}

fn select_target_version(refs: &[(String, String)]) -> Result<String> {
    // 统计每个版本的出现次数
    let mut commit_counts: HashMap<&String, usize> = HashMap::new();
    for (_, commit) in refs {
        *commit_counts.entry(commit).or_insert(0) += 1;
    }
    
    // 选择最常见的版本
    let target = commit_counts.iter()
        .max_by_key(|(_, &count)| count)
        .map(|(commit, _)| (*commit).clone())
        .ok_or_else(|| anyhow::anyhow!("No commits found"))?;
    
    Ok(target)
}

async fn push_local_changes(repo_path: &Path, submodule_name: &str) -> Result<()> {
    // 检查是否有本地更改
    let output = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(repo_path)
        .output()?;
    
    if output.stdout.is_empty() {
        return Ok(());
    }
    
    // 获取当前分支
    let output = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(repo_path)
        .output()?;
    
    let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
    
    println!("    📤 Pushing local changes to {}...", branch.cyan());
    
    // 推送更改
    let output = Command::new("git")
        .args(["push", "origin", &branch])
        .current_dir(repo_path)
        .output()?;
    
    if output.status.success() {
        println!("    ✓ Changes pushed");
    } else {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("Push failed: {}", error));
    }
    
    Ok(())
}

fn get_submodule_path(repo_path: &Path, submodule_name: &str) -> Result<String> {
    let gitmodules_path = repo_path.join(".gitmodules");
    let content = fs::read_to_string(gitmodules_path)?;
    
    let mut current_name = String::new();
    
    for line in content.lines() {
        let line = line.trim();
        
        if line.starts_with("[submodule ") {
            if let Some(start) = line.find('"') {
                if let Some(end) = line[start + 1..].find('"') {
                    current_name = line[start + 1..start + 1 + end].to_string();
                }
            }
        } else if line.starts_with("path = ") && current_name == submodule_name {
            return Ok(line[7..].trim().to_string());
        }
    }
    
    Err(anyhow::anyhow!("Submodule {} not found in .gitmodules", submodule_name))
}

// 获取当前分支名
fn get_current_branch(repo_path: &Path) -> Result<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(repo_path)
        .output()?;
    
    if output.status.success() {
        let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(branch)
    } else {
        Err(anyhow::anyhow!("Failed to get current branch"))
    }
}

// 获取子模块所在分支（优先使用 cohost 的分支名）
fn get_submodule_branch(repo_path: &Path, submodule_name: &str, cohost_branch: &str) -> Result<String> {
    let submodule_path = get_submodule_path(repo_path, submodule_name)?;
    let full_path = repo_path.join(&submodule_path);
    
    // 检查子模块是否有 cohost 的同名分支
    let output = Command::new("git")
        .args(["branch", "-r", "--list", &format!("origin/{}", cohost_branch)])
        .current_dir(&full_path)
        .output()?;
    
    let has_branch = !String::from_utf8_lossy(&output.stdout).trim().is_empty();
    
    if has_branch {
        Ok(cohost_branch.to_string())
    } else {
        // 回退到子模块的当前分支
        get_current_branch(&full_path)
    }
}

// 找出在远程分支上的最新 commit
async fn find_latest_commit_on_remote(
    repo_commits: &[(String, String, String)], 
    submodule_path: &Path,
    branch: &str
) -> Result<String> {
    // 先 fetch 确保有远程信息
    let output = Command::new("git")
        .args(["fetch", "origin"])
        .current_dir(submodule_path)
        .output()?;
    
    if !output.status.success() {
        return Err(anyhow::anyhow!("Failed to fetch submodule"));
    }
    
    let remote_ref = format!("origin/{}", branch);
    
    // 检查每个 commit 是否在远程分支上
    for (repo_name, commit, _) in repo_commits {
        // 检查 commit 是否是 remote_ref 的祖先
        let output = Command::new("git")
            .args(["merge-base", "--is-ancestor", commit, &remote_ref])
            .current_dir(submodule_path)
            .output()?;
        
        if output.status.success() {
            // 这个 commit 在远程分支上，可能是最新的
            // 但我们还需要确认它比其他不在远程上的 commit 要新
            return Ok(commit.clone());
        }
    }
    
    // 如果没有 commit 在远程分支上，使用之前的最常见策略
    let mut commit_counts: std::collections::HashMap<&String, usize> = std::collections::HashMap::new();
    for (_, commit, _) in repo_commits {
        *commit_counts.entry(commit).or_insert(0) += 1;
    }
    
    commit_counts.iter()
        .max_by_key(|(_, &count)| count)
        .map(|(commit, _)| (*commit).clone())
        .ok_or_else(|| anyhow::anyhow!("No commits found"))
}

// 确保 repo 的改动已 push
async fn ensure_pushed(repo_path: &Path) -> Result<()> {
    // 获取当前分支
    let branch = get_current_branch(repo_path)?;
    
    // 检查是否有未 push 的提交
    let output = Command::new("git")
        .args(["log", &format!("origin/{}..{}", branch, branch), "--oneline"])
        .current_dir(repo_path)
        .output()?;
    
    let unpushed = String::from_utf8_lossy(&output.stdout);
    
    if !unpushed.trim().is_empty() {
        println!("    📤 Pushing {} commits to origin/{}...", unpushed.lines().count(), branch);
        
        let output = Command::new("git")
            .args(["push", "origin", &branch])
            .current_dir(repo_path)
            .output()?;
        
        if output.status.success() {
            println!("    ✓ Pushed successfully");
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("Push failed: {}", error));
        }
    } else {
        println!("    ✓ Already up to date on remote");
    }
    
    Ok(())
}

// 安全地同步子模块到目标 commit（避免 detached HEAD）
async fn sync_submodule_to_commit_safe(
    submodule_path: &Path, 
    commit: &str, 
    branch: &str
) -> Result<()> {
    // 1. 获取远程最新
    let output = Command::new("git")
        .args(["fetch", "origin"])
        .current_dir(submodule_path)
        .output()?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("Fetch failed: {}", error));
    }
    
    // 2. 检查目标 commit 是否在远程分支上
    let remote_ref = format!("origin/{}", branch);
    let output = Command::new("git")
        .args(["branch", "-r", "--contains", commit])
        .current_dir(submodule_path)
        .output()?;
    
    let contains_output = String::from_utf8_lossy(&output.stdout);
    let is_on_remote = contains_output.contains(&remote_ref);
    
    if is_on_remote {
        // commit 在远程分支上，可以直接 checkout 分支
        let output = Command::new("git")
            .args(["checkout", branch])
            .current_dir(submodule_path)
            .output()?;
        
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("Checkout branch failed: {}", error));
        }
        
        // 确保在目标 commit（如果分支已经超前了，需要 reset）
        let output = Command::new("git")
            .args(["reset", "--hard", commit])
            .current_dir(submodule_path)
            .output()?;
        
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("Reset to commit failed: {}", error));
        }
    } else {
        // commit 不在远程上，这是一个本地 commit
        // 先 checkout 到分支，然后 merge 这个 commit
        let output = Command::new("git")
            .args(["checkout", branch])
            .current_dir(submodule_path)
            .output()?;
        
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("Checkout branch failed: {}", error));
        }
        
        // merge 目标 commit
        let output = Command::new("git")
            .args(["merge", commit, "-m", &format!("Merge {}", &commit[..8])])
            .current_dir(submodule_path)
            .output()?;
        
        if !output.status.success() {
            // merge 失败，可能是冲突，尝试直接 reset
            println!("    ⚠️  Merge failed, trying reset...");
            let output = Command::new("git")
                .args(["reset", "--hard", commit])
                .current_dir(submodule_path)
                .output()?;
            
            if !output.status.success() {
                let error = String::from_utf8_lossy(&output.stderr);
                return Err(anyhow::anyhow!("Failed to sync to commit: {}", error));
            }
        }
    }
    
    Ok(())
}

async fn sync_submodule_to_commit(submodule_path: &Path, commit: &str) -> Result<()> {
    // 获取远程最新
    let output = Command::new("git")
        .args(["fetch", "origin"])
        .current_dir(submodule_path)
        .output()?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("Fetch failed: {}", error));
    }
    
    // 切换到目标提交
    let output = Command::new("git")
        .args(["checkout", commit])
        .current_dir(submodule_path)
        .output()?;
    
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow::anyhow!("Checkout failed: {}", error));
    }
    
    Ok(())
}

pub async fn run_clean() -> Result<()> {
    println!("🧹 Cleaning submodule state...");
    println!();
    
    let repos = discover_repos()?;
    
    for repo in &repos {
        if !repo.is_root {
            // 重置子模块到跟踪的版本
            let output = Command::new("git")
                .args(["reset", "--hard", "HEAD"])
                .current_dir(&repo.path)
                .output()?;
                
            if output.status.success() {
                println!("  ✓ {} reset to tracked version", repo.name.cyan());
            } else {
                let error = String::from_utf8_lossy(&output.stderr);
                println!("  ❌ {} failed: {}", repo.name.cyan(), error.red());
            }
        }
    }
    
    // 清理未跟踪的文件
    println!();
    println!("🗑️  Cleaning untracked files...");
    
    let output = Command::new("git")
        .args(["submodule", "foreach", "git", "clean", "-fd"])
        .output()?;
    
    if output.status.success() {
        println!("✓ Untracked files cleaned");
    } else {
        let error = String::from_utf8_lossy(&output.stderr);
        println!("❌ Failed to clean untracked files: {}", error.red());
    }
    
    Ok(())
}

fn scan_dependencies(repos: &[crate::repo::Repo]) -> Result<Vec<SharedDependency>> {
    let mut deps = Vec::new();
    
    for repo in repos {
        // 扫描 package.json
        if let Ok(package_deps) = scan_package_json(&repo.path) {
            deps.extend(package_deps.into_iter().map(|(name, version)| SharedDependency {
                name,
                version,
                repo: repo.name.clone(),
                source: "package.json".to_string(),
            }));
        }
        
        // 扫描 requirements.txt
        if let Ok(req_deps) = scan_requirements_txt(&repo.path) {
            deps.extend(req_deps.into_iter().map(|(name, version)| SharedDependency {
                name,
                version,
                repo: repo.name.clone(),
                source: "requirements.txt".to_string(),
            }));
        }
        
        // 扫描 Cargo.toml
        if let Ok(cargo_deps) = scan_cargo_toml(&repo.path) {
            deps.extend(cargo_deps.into_iter().map(|(name, version)| SharedDependency {
                name,
                version,
                repo: repo.name.clone(),
                source: "Cargo.toml".to_string(),
            }));
        }
    }
    
    Ok(deps)
}

fn scan_package_json(repo_path: &Path) -> Result<HashMap<String, String>> {
    let package_json_path = repo_path.join("package.json");
    if !package_json_path.exists() {
        return Ok(HashMap::new());
    }
    
    let content = fs::read_to_string(package_json_path)?;
    let json: serde_json::Value = serde_json::from_str(&content)?;
    
    let mut deps = HashMap::new();
    
    if let Some(dependencies) = json.get("dependencies").and_then(|v| v.as_object()) {
        for (name, version) in dependencies {
            if let Some(version_str) = version.as_str() {
                deps.insert(name.clone(), version_str.to_string());
            }
        }
    }
    
    Ok(deps)
}

fn scan_requirements_txt(repo_path: &Path) -> Result<HashMap<String, String>> {
    let req_path = repo_path.join("requirements.txt");
    if !req_path.exists() {
        return Ok(HashMap::new());
    }
    
    let content = fs::read_to_string(req_path)?;
    let mut deps = HashMap::new();
    
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        
        // 简单解析：package==version
        if let Some((package, version)) = line.split_once("==") {
            deps.insert(package.trim().to_string(), version.trim().to_string());
        }
    }
    
    Ok(deps)
}

fn scan_cargo_toml(repo_path: &Path) -> Result<HashMap<String, String>> {
    let cargo_path = repo_path.join("Cargo.toml");
    if !cargo_path.exists() {
        return Ok(HashMap::new());
    }
    
    let content = fs::read_to_string(cargo_path)?;
    let toml: toml::Value = toml::from_str(&content)?;
    
    let mut deps = HashMap::new();
    
    if let Some(dependencies) = toml.get("dependencies").and_then(|v| v.as_table()) {
        for (name, version) in dependencies {
            if let Some(version_str) = version.as_str() {
                deps.insert(name.clone(), version_str.to_string());
            }
        }
    }
    
    Ok(deps)
}

fn find_latest_version(instances: &[&SharedDependency]) -> Result<String> {
    // 简单实现：选择最常见的版本
    let mut version_counts = HashMap::new();
    for instance in instances {
        *version_counts.entry(&instance.version).or_insert(0) += 1;
    }
    
    let most_common = version_counts.iter()
        .max_by_key(|(_, &count)| count)
        .map(|(version, _)| (*version).clone())
        .ok_or_else(|| anyhow::anyhow!("No versions found"))?;
    
    Ok(most_common)
}

fn update_dependency_version(dep: &SharedDependency, new_version: &str) -> Result<bool> {
    // 这里需要根据不同的文件类型进行更新
    // 简化实现，实际需要解析和修改文件
    
    println!("    📝 Updating {} in {}", dep.source, dep.repo);
    
    // TODO: 实际的文件更新逻辑
    // - 读取文件
    // - 解析内容
    // - 更新版本
    // - 写回文件
    
    Ok(true)
}

fn parse_gitmodules(repo_path: &Path) -> Result<Vec<(String, String)>> {
    let gitmodules_path = repo_path.join(".gitmodules");
    if !gitmodules_path.exists() {
        return Ok(vec![]);
    }
    
    let content = fs::read_to_string(gitmodules_path)?;
    let mut submodules = Vec::new();
    
    let mut current_submodule = String::new();
    let mut current_path = String::new();
    
    for line in content.lines() {
        let line = line.trim();
        
        if line.starts_with("[submodule ") {
            // 如果有前一个子模块，先处理它
            if !current_submodule.is_empty() && !current_path.is_empty() {
                if let Ok(commit) = get_submodule_commit(repo_path, &current_path) {
                    submodules.push((current_submodule.clone(), commit));
                }
            }
            
            // 提取新的子模块名称
            if let Some(start) = line.find('"') {
                if let Some(end) = line[start + 1..].find('"') {
                    current_submodule = line[start + 1..start + 1 + end].to_string();
                }
            }
            current_path.clear();
        } else if line.starts_with("path = ") {
            current_path = line[7..].trim().to_string();
        } else if line.starts_with("url = ") {
            // 跳过 url，我们只关心 path
        }
    }
    
    // 处理最后一个子模块
    if !current_submodule.is_empty() && !current_path.is_empty() {
        if let Ok(commit) = get_submodule_commit(repo_path, &current_path) {
            submodules.push((current_submodule.clone(), commit));
        }
    }
    
    Ok(submodules)
}

fn map_path_to_name(path: &str) -> String {
    match path {
        "database" => "database".to_string(),
        "apps/frontend" => "frontend".to_string(),
        "apps/backend" => "backend".to_string(),
        _ => path.to_string(),
    }
}

fn get_submodule_commit(repo_path: &Path, submodule_path: &str) -> Result<String> {
    // 从父仓库获取子模块的提交
    let output = Command::new("git")
        .args(["rev-parse", "--verify", "HEAD:", submodule_path])
        .current_dir(repo_path)
        .output()?;
    
    if output.status.success() {
        let commit = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(commit)
    } else {
        // 如果上面的方法失败，尝试进入子模块目录
        let submodule_full_path = repo_path.join(submodule_path);
        if submodule_full_path.exists() {
            let output = Command::new("git")
                .args(["rev-parse", "HEAD"])
                .current_dir(&submodule_full_path)
                .output()?;
            
            if output.status.success() {
                let commit = String::from_utf8_lossy(&output.stdout).trim().to_string();
                Ok(commit)
            } else {
                Err(anyhow::anyhow!("Failed to get submodule commit for {}", submodule_path))
            }
        } else {
            Err(anyhow::anyhow!("Submodule directory not found: {}", submodule_path))
        }
    }
}

// 检测嵌套子模块（用于没有 .gitmodules 的 repo，如 frontend/backend）
fn detect_nested_submodules(repo_path: &Path, repo_name: &str) -> Result<Vec<(String, String)>> {
    let mut nested = Vec::new();
    
    // 扫描 repo 下的所有子目录，寻找 .git 文件/目录（表示 git 仓库）
    if let Ok(entries) = fs::read_dir(repo_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            
            // 跳过常见非子模块目录
            let dir_name = path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if matches!(dir_name, ".git" | "node_modules" | "target" | ".next" | "__pycache__" | ".venv" | "venv" | "dist" | "build") {
                continue;
            }
            
            // 检查是否有 .git 文件或目录
            let git_path = path.join(".git");
            if git_path.exists() {
                // 这是一个子模块，获取其 commit
                let submodule_name = dir_name.to_string();
                if let Ok(commit) = get_submodule_commit(repo_path, dir_name) {
                    nested.push((submodule_name, commit));
                }
            }
        }
    }
    
    Ok(nested)
}
