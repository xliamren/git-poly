use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub repositories: RepositoriesConfig,
    #[serde(default)]
    pub commands: CommandsConfig,
    #[serde(default)]
    pub plugins: HashMap<String, PluginConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            repositories: RepositoriesConfig::default(),
            commands: CommandsConfig::default(),
            plugins: HashMap::new(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct GeneralConfig {
    #[serde(default = "default_parallel")]
    pub parallel: usize,
    #[serde(default = "default_remote")]
    pub default_remote: String,
}

fn default_parallel() -> usize { 4 }
fn default_remote() -> String { "origin".to_string() }

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct RepositoriesConfig {
    #[serde(default)]
    pub submodules: bool,
    #[serde(default)]
    pub root: bool,
    #[serde(default)]
    pub fallback: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct CommandsConfig {
    #[serde(default)]
    pub status: StatusConfig,
    #[serde(default)]
    pub fetch: FetchConfig,
    #[serde(default)]
    pub pull: PullConfig,
}

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct StatusConfig {
    #[serde(default)]
    pub format: String,
}

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct FetchConfig {
    #[serde(default)]
    pub prune: bool,
}

#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct PullConfig {
    #[serde(default)]
    pub rebase: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct PluginConfig {
    pub description: String,
    pub script: String,
    #[serde(default)]
    pub parallel: bool,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub help: Option<String>,
    #[serde(default)]
    pub env: HashMap<String, String>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let mut config = Config::default();
        
        // 1. 系统配置
        if let Ok(content) = fs::read_to_string("/etc/gitpoly/config") {
            let system_config: Config = toml::from_str(&content)
                .map_err(|e| anyhow::anyhow!("Failed to parse system config: {}", e))?;
            config.merge(system_config);
        }
        
        // 2. 用户配置
        if let Some(home) = dirs::home_dir() {
            let user_config = home.join(".gitpoly");
            if let Ok(content) = fs::read_to_string(user_config) {
                let user_config: Config = toml::from_str(&content)
                    .map_err(|e| anyhow::anyhow!("Failed to parse user config: {}", e))?;
                config.merge(user_config);
            }
        }
        
        // 3. 项目配置
        if Path::new(".gitpoly").exists() {
            let content = fs::read_to_string(".gitpoly")
                .map_err(|e| anyhow::anyhow!("Failed to read .gitpoly: {}", e))?;
            let project_config: Config = toml::from_str(&content)
                .map_err(|e| anyhow::anyhow!("Failed to parse .gitpoly: {}", e))?;
            config.merge(project_config);
        }
        
        Ok(config)
    }
    
    fn merge(&mut self, other: Config) {
        // 合并 general 配置
        if other.general.parallel != default_parallel() {
            self.general.parallel = other.general.parallel;
        }
        if other.general.default_remote != default_remote() {
            self.general.default_remote = other.general.default_remote;
        }
        
        // 合并 repositories 配置
        if other.repositories.submodules {
            self.repositories.submodules = other.repositories.submodules;
        }
        if other.repositories.root {
            self.repositories.root = other.repositories.root;
        }
        if !other.repositories.fallback.is_empty() {
            self.repositories.fallback = other.repositories.fallback;
        }
        if !other.repositories.exclude.is_empty() {
            self.repositories.exclude = other.repositories.exclude;
        }
        
        // 合并 commands 配置
        if !other.commands.status.format.is_empty() {
            self.commands.status.format = other.commands.status.format;
        }
        if other.commands.fetch.prune {
            self.commands.fetch.prune = other.commands.fetch.prune;
        }
        if other.commands.pull.rebase {
            self.commands.pull.rebase = other.commands.pull.rebase;
        }
        
        // 合并 plugins
        for (name, plugin) in other.plugins {
            self.plugins.insert(name, plugin);
        }
    }
    
    pub fn get_parallel_count(&self) -> usize {
        if self.general.parallel == 0 {
            num_cpus::get()
        } else {
            self.general.parallel
        }
    }
}
