use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Directory containing Claude conversations (JSONL files)
    pub conversations_dir: PathBuf,
    
    /// File to store conversation metadata cache
    pub metadata_file: PathBuf,
    
    /// Directory for Tantivy search index
    pub index_dir: PathBuf,
    
    /// Port for the web server
    #[serde(default = "default_port")]
    pub server_port: u16,
    
    /// Optional Anthropic API key for AI naming
    pub anthropic_api_key: Option<String>,
    
    /// Optional Groq API key for summarization
    pub groq_api_key: Option<String>,
    
    /// Additional conversation directory patterns to search
    #[serde(default)]
    pub additional_search_paths: Vec<String>,
    
    /// Whether to enable terminal integration for conversation resumption
    #[serde(default = "default_true")]
    pub enable_terminal_integration: bool,
}

fn default_port() -> u16 {
    8080
}

fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        
        Self {
            conversations_dir: home_dir.join(".claude").join("projects"),
            metadata_file: home_dir.join(".claude-conv-metadata.json"),
            index_dir: home_dir.join(".claude-conv-tantivy-index"),
            server_port: 8080,
            anthropic_api_key: None,
            groq_api_key: None,
            additional_search_paths: vec![
                "~/.claude/conversations/".to_string(),
                "~/*/claude/".to_string(),
                "~/*/.claude/".to_string(),
            ],
            enable_terminal_integration: true,
        }
    }
}

impl Config {
    /// Load configuration from file, environment variables, and defaults
    pub fn load() -> Result<Self> {
        // Load .env file if it exists
        if let Err(_) = dotenv::dotenv() {
            // .env file doesn't exist or couldn't be loaded, continue with defaults
        }
        
        let mut config = Self::default();
        
        // Try to load from config.toml
        if let Ok(config_content) = fs::read_to_string("config.toml") {
            if let Ok(file_config) = toml::from_str::<Config>(&config_content) {
                config = file_config;
            }
        }
        
        // Override with environment variables
        config.load_from_env()?;
        
        // Expand tilde paths
        config.expand_paths()?;
        
        Ok(config)
    }
    
    fn load_from_env(&mut self) -> Result<()> {
        if let Ok(dir) = std::env::var("CLAUDE_CONV_DIR") {
            self.conversations_dir = PathBuf::from(dir);
        }
        
        if let Ok(file) = std::env::var("CLAUDE_METADATA_FILE") {
            self.metadata_file = PathBuf::from(file);
        }
        
        if let Ok(dir) = std::env::var("CLAUDE_INDEX_DIR") {
            self.index_dir = PathBuf::from(dir);
        }
        
        if let Ok(port) = std::env::var("CLAUDE_SERVER_PORT") {
            self.server_port = port.parse().unwrap_or(8080);
        }
        
        if let Ok(key) = std::env::var("ANTHROPIC_API_KEY") {
            self.anthropic_api_key = Some(key);
        }
        
        if let Ok(key) = std::env::var("GROQ_API_KEY") {
            self.groq_api_key = Some(key);
        }
        
        if let Ok(enable) = std::env::var("CLAUDE_ENABLE_TERMINAL") {
            self.enable_terminal_integration = enable.parse().unwrap_or(true);
        }
        
        Ok(())
    }
    
    fn expand_paths(&mut self) -> Result<()> {
        self.conversations_dir = expand_tilde_path(&self.conversations_dir)?;
        self.metadata_file = expand_tilde_path(&self.metadata_file)?;
        self.index_dir = expand_tilde_path(&self.index_dir)?;
        Ok(())
    }
    
    /// Discover Claude conversation directories automatically
    pub fn discover_conversation_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        
        // Add the primary configured directory
        if self.conversations_dir.exists() {
            dirs.push(self.conversations_dir.clone());
        }
        
        let home_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        
        // Common Claude conversation locations
        let common_paths = vec![
            home_dir.join(".claude").join("projects"),
            home_dir.join(".claude").join("conversations"),
            home_dir.join(".claude-instance-2").join("projects"),
        ];
        
        for path in common_paths {
            if path.exists() && !dirs.contains(&path) {
                // Look for subdirectories that might contain conversations
                if let Ok(entries) = fs::read_dir(&path) {
                    for entry in entries.flatten() {
                        if entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                            dirs.push(entry.path());
                        }
                    }
                }
            }
        }
        
        // Search for project-specific Claude directories
        for pattern in &self.additional_search_paths {
            if let Some(expanded) = expand_glob_pattern(pattern, &home_dir) {
                for path in expanded {
                    if path.exists() && !dirs.contains(&path) {
                        dirs.push(path);
                    }
                }
            }
        }
        
        dirs
    }
    
    /// Create a sample config file
    pub fn create_sample_config() -> Result<()> {
        let config = Self::default();
        let toml_content = toml::to_string_pretty(&config)?;
        fs::write("config.toml.example", toml_content)?;
        Ok(())
    }
    
    /// Create a sample .env file
    pub fn create_sample_env() -> Result<()> {
        let content = r#"# Claude Conversation Manager Configuration
# Copy this file to .env and customize as needed

# Directory containing Claude conversations (JSONL files)
# CLAUDE_CONV_DIR=/path/to/.claude/projects

# File to store conversation metadata cache
# CLAUDE_METADATA_FILE=/path/to/.claude-conv-metadata.json

# Directory for Tantivy search index
# CLAUDE_INDEX_DIR=/path/to/.claude-conv-tantivy-index

# Port for the web server (default: 8080)
# CLAUDE_SERVER_PORT=8080

# API Keys (optional - for enhanced features)
# ANTHROPIC_API_KEY=your_anthropic_key_here
# GROQ_API_KEY=your_groq_key_here

# Enable terminal integration for conversation resumption (default: true)
# CLAUDE_ENABLE_TERMINAL=true
"#;
        fs::write(".env.example", content)?;
        Ok(())
    }
}

/// Expand ~ to home directory in paths
fn expand_tilde_path(path: &Path) -> Result<PathBuf> {
    let path_str = path.to_string_lossy();
    if path_str.starts_with("~/") {
        let home_dir = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("Cannot determine home directory"))?;
        Ok(home_dir.join(&path_str[2..]))
    } else if path_str == "~" {
        dirs::home_dir().ok_or_else(|| anyhow::anyhow!("Cannot determine home directory"))
    } else {
        Ok(path.to_path_buf())
    }
}

/// Expand glob patterns like ~/*/claude/
fn expand_glob_pattern(pattern: &str, home_dir: &Path) -> Option<Vec<PathBuf>> {
    let expanded = if pattern.starts_with("~/") {
        home_dir.join(&pattern[2..]).to_string_lossy().to_string()
    } else {
        pattern.to_string()
    };
    
    if expanded.contains('*') {
        // Simple glob expansion for common patterns
        if let Some(parent) = Path::new(&expanded).parent() {
            if let Ok(entries) = fs::read_dir(parent) {
                let mut matches = Vec::new();
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        // Check if this directory matches our pattern
                        let dir_name = path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("");
                        
                        // Simple wildcard matching
                        if expanded.ends_with("*/claude/") && path.join("claude").exists() {
                            matches.push(path.join("claude"));
                        } else if expanded.ends_with("*/.claude/") && path.join(".claude").exists() {
                            matches.push(path.join(".claude"));
                        }
                    }
                }
                return Some(matches);
            }
        }
    }
    
    Some(vec![PathBuf::from(expanded)])
}