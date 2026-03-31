use crate::config::Config;
use crate::repo::Repo;
use anyhow::Result;
use async_trait::async_trait;
use colored::Colorize;
use std::process::Command;

#[async_trait]
pub trait Plugin {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    async fn execute(&self, repos: &[Repo], args: &[String], config: &Config) -> Result<()>;
    fn help(&self) -> Option<&str> { None }
}

pub struct ScriptPlugin {
    name: String,
    config: Config,
}

impl ScriptPlugin {
    pub fn new(name: String, config: Config) -> Self {
        Self { name, config }
    }
}

#[async_trait]
impl Plugin for ScriptPlugin {
    fn name(&self) -> &str {
        &self.name
    }
    
    fn description(&self) -> &str {
        &self.config.plugins[&self.name].description
    }
    
    async fn execute(&self, repos: &[Repo], args: &[String], _config: &Config) -> Result<()> {
        let plugin_config = &self.config.plugins[&self.name];
        
        println!("🔧 Running {}...", self.name.cyan().bold());
        println!();
        
        if plugin_config.parallel {
            // 并行执行
            let mut handles = vec![];
            
            for repo in repos {
                let script = plugin_config.script.clone();
                let plugin_args = plugin_config.args.clone();
                let args = args.to_vec();
                let repo_path = repo.path.clone();
                let env = plugin_config.env.clone();
                let repo_name = repo.name.clone();
                
                let handle = tokio::spawn(async move {
                    let mut cmd = Command::new(&script);
                    cmd.current_dir(&repo_path);
                    
                    // 添加参数
                    for arg in &plugin_args {
                        let expanded = expand_template(arg, &args, &repo_name);
                        cmd.arg(expanded);
                    }
                    
                    // 添加用户参数
                    for arg in args {
                        cmd.arg(arg);
                    }
                    
                    // 设置环境变量
                    for (key, value) in &env {
                        cmd.env(key, value);
                    }
                    
                    let output = cmd.output()?;
                    
                    if output.status.success() {
                        println!("  ✅ {}: success", repo_name.cyan());
                    } else {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        println!("  ❌ {}: {}", repo_name.cyan(), stderr.trim());
                    }
                    
                    Ok::<(), anyhow::Error>(())
                });
                
                handles.push(handle);
            }
            
            // 等待所有任务完成
            for handle in handles {
                handle.await??;
            }
        } else {
            // 串行执行
            for repo in repos {
                let mut cmd = Command::new(&plugin_config.script);
                cmd.current_dir(&repo.path);
                
                // 添加参数
                for arg in &plugin_config.args {
                    let expanded = expand_template(arg, args, &repo.name);
                    cmd.arg(expanded);
                }
                
                // 添加用户参数
                for arg in args {
                    cmd.arg(arg);
                }
                
                // 设置环境变量
                for (key, value) in &plugin_config.env {
                    cmd.env(key, value);
                }
                
                println!("  📁 {}: running {}", repo.name.cyan(), plugin_config.script);
                
                let output = cmd.output()?;
                
                if output.status.success() {
                    println!("  ✅ {}: success", repo.name.cyan());
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    println!("  ❌ {}: {}", repo.name.cyan(), stderr.trim());
                    return Err(anyhow::anyhow!("Plugin {} failed for {}", self.name, repo.name));
                }
            }
        }
        
        println!();
        println!("✓ Plugin {} completed", self.name.cyan());
        Ok(())
    }
    
    fn help(&self) -> Option<&str> {
        self.config.plugins[&self.name].help.as_deref()
    }
}

fn expand_template(template: &str, args: &[String], repo_name: &str) -> String {
    template
        .replace("{{command}}", args.first().unwrap_or(&String::new()))
        .replace("{{target}}", args.get(1).unwrap_or(&String::new()))
        .replace("{{repo}}", repo_name)
}

pub fn create_plugin(name: String, config: &Config) -> Result<Box<dyn Plugin>> {
    if let Some(plugin_config) = config.plugins.get(&name) {
        let plugin = ScriptPlugin::new(name, config.clone());
        Ok(Box::new(plugin))
    } else {
        Err(anyhow::anyhow!("Plugin '{}' not found", name))
    }
}
