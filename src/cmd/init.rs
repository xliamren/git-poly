use crate::repo::discover_repos;
use anyhow::{anyhow, Result};
use colored::Colorize;
use std::fs;
use std::path::Path;

pub async fn run() -> Result<()> {
    println!("🚀 Initializing polyrepo configuration...");
    println!();
    
    // 1. 检查是否在 Git 仓库中
    if !Path::new(".git").exists() {
        return Err(anyhow!("❌ Not in a git repository. Run 'git init' first."));
    }
    
    // 2. 创建 .gitpoly 配置
    if Path::new(".gitpoly").exists() {
        println!("ℹ️  {} already exists", ".gitpoly".cyan());
        println!("   Use 'git poly status' to check current configuration");
        return Ok(());
    }
    
    create_default_config()?;
    println!("✓ Created {}", ".gitpoly".cyan());
    
    // 3. 创建示例插件脚本目录
    create_plugin_scripts()?;
    println!("✓ Created {}", "scripts/".cyan());
    
    // 4. 验证 polyrepo 结构
    validate_polyrepo_structure()?;
    
    println!();
    println!("🎉 Polyrepo initialized!");
    println!();
    println!("Next steps:");
    println!("  1. Edit {} to customize", ".gitpoly".cyan());
    println!("  2. Add plugin scripts to {}", "scripts/".cyan());
    println!("  3. Run {} to see available commands", "git poly".cyan());
    
    Ok(())
}

fn create_default_config() -> Result<()> {
    let config_content = r#"# .gitpoly - git-poly configuration

[general]
parallel = 4
default_remote = "origin"

[repositories]
submodules = true
root = true
fallback = []

[commands]
status.format = "compact"
fetch.prune = true
pull.rebase = false

[plugins.env]
description = "Environment variable management"
script = "scripts/env-sync.sh"
parallel = false
help = "env [push|pull] [frontend|backend|all] [environment]"
args = ["{{command}}", "{{target}}", "{{env}}"]

[plugins.dev]
description = "Development server management"
script = "scripts/dev.sh"
parallel = false
help = "dev [start|stop|restart] [frontend|backend|db|all]"
args = ["{{command}}", "{{target}}"]

[plugins.db]
description = "Database operations"
script = "scripts/db.sh"
parallel = false
help = "db [migrate|reset|migrate-local|create NAME]"
args = ["{{command}}", "{{target}}"]
"#;
    
    fs::write(".gitpoly", config_content)?;
    Ok(())
}

fn create_plugin_scripts() -> Result<()> {
    // 创建 scripts 目录
    fs::create_dir_all("scripts")?;
    
    // 创建示例 env-sync.sh
    let env_sync_content = r#"#!/bin/bash
# Environment variable management script
# Usage: scripts/env-sync.sh [push|pull] [frontend|backend] [environment]

set -e

COMMAND=$1
TARGET=$2
ENV=${3:-production}

echo "🔧 Environment sync: $COMMAND $TARGET ($ENV)"
echo "TODO: Implement environment sync logic"
echo "See scripts/env-push-frontend.sh for reference"
"#;
    
    fs::write("scripts/env-sync.sh", env_sync_content)?;
    
    // 创建示例 dev.sh
    let dev_content = r#"#!/bin/bash
# Development server management
# Usage: scripts/dev.sh [start|stop|restart] [frontend|backend|db|all]

set -e

COMMAND=$1
TARGET=$2

echo "🔧 Dev server: $COMMAND $TARGET"
echo "TODO: Implement dev server management"
echo "See justfile 'start' command for reference"
"#;
    
    fs::write("scripts/dev.sh", dev_content)?;
    
    // 创建示例 db.sh
    let db_content = r#"#!/bin/bash
# Database operations
# Usage: scripts/db.sh [migrate|reset|migrate-local|create NAME]

set -e

COMMAND=$1
TARGET=$2

echo "🔧 Database: $COMMAND $TARGET"
echo "TODO: Implement database operations"
echo "See justfile 'db' command for reference"
"#;
    
    fs::write("scripts/db.sh", db_content)?;
    
    // 设置执行权限
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for script in ["env-sync.sh", "dev.sh", "db.sh"] {
            let path = format!("scripts/{}", script);
            let mut perms = fs::metadata(&path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&path, perms)?;
        }
    }
    
    Ok(())
}

fn validate_polyrepo_structure() -> Result<()> {
    println!("🔍 Validating polyrepo structure...");
    
    // 发现仓库
    let repos = discover_repos()?;
    
    if repos.is_empty() {
        println!("  ⚠️  No submodules found. This is okay for a single-repo setup.");
    } else {
        println!("  ✓ Found {} repo(s):", repos.len());
        for repo in &repos {
            let emoji = if repo.is_root { "🏠" } else { "📁" };
            println!("    {} {}", emoji, repo.name.cyan());
        }
    }
    
    // 检查 .gitmodules
    if Path::new(".gitmodules").exists() {
        println!("  ✓ Found {}", ".gitmodules".cyan());
    } else {
        println!("  ℹ️  No {} found (single-repo mode)", ".gitmodules".cyan());
    }
    
    // 检查常见目录
    let common_dirs = ["apps", "packages", "services", "libs"];
    let found_dirs: Vec<&str> = common_dirs.iter()
        .filter(|&&dir| Path::new(dir).exists())
        .copied()
        .collect();
    
    if !found_dirs.is_empty() {
        println!("  ✓ Found common directories: {}", found_dirs.join(", ").cyan());
    }
    
    Ok(())
}
