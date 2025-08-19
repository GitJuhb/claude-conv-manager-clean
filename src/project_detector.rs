use crate::models::{ConversationMetadata, Language, Project, Tool};
use lazy_static::lazy_static;
use regex::Regex;
use std::collections::HashMap;
use std::path::PathBuf;

pub struct ProjectDetector {
    patterns: HashMap<String, ProjectPattern>,
}

struct ProjectPattern {
    name: String,
    file_patterns: Vec<String>,
    tool_patterns: Vec<String>,
    language: Option<Language>,
    keywords: Vec<String>,
}

lazy_static! {
    static ref PROJECT_PATTERNS: HashMap<&'static str, ProjectPattern> = {
        let mut m = HashMap::new();
        
        m.insert("nixos", ProjectPattern {
            name: "NixOS Configuration".to_string(),
            file_patterns: vec![
                "flake.nix".to_string(),
                "configuration.nix".to_string(),
                "home.nix".to_string(),
                "hardware-configuration.nix".to_string(),
            ],
            tool_patterns: vec!["nix".to_string(), "nixos-rebuild".to_string()],
            language: Some(Language::Nix),
            keywords: vec!["nixos".to_string(), "nix".to_string(), "flake".to_string()],
        });
        
        m.insert("rust", ProjectPattern {
            name: "Rust Project".to_string(),
            file_patterns: vec![
                "Cargo.toml".to_string(),
                "Cargo.lock".to_string(),
                "*.rs".to_string(),
            ],
            tool_patterns: vec!["cargo".to_string(), "rustc".to_string(), "clippy".to_string()],
            language: Some(Language::Rust),
            keywords: vec!["rust".to_string(), "cargo".to_string(), "crate".to_string()],
        });
        
        m.insert("javascript", ProjectPattern {
            name: "JavaScript Project".to_string(),
            file_patterns: vec![
                "package.json".to_string(),
                "*.js".to_string(),
                "*.jsx".to_string(),
                "*.mjs".to_string(),
            ],
            tool_patterns: vec!["npm".to_string(), "yarn".to_string(), "pnpm".to_string(), "bun".to_string()],
            language: Some(Language::JavaScript),
            keywords: vec!["javascript".to_string(), "node".to_string(), "react".to_string()],
        });
        
        m.insert("typescript", ProjectPattern {
            name: "TypeScript Project".to_string(),
            file_patterns: vec![
                "tsconfig.json".to_string(),
                "*.ts".to_string(),
                "*.tsx".to_string(),
            ],
            tool_patterns: vec!["tsc".to_string(), "npm".to_string(), "yarn".to_string()],
            language: Some(Language::TypeScript),
            keywords: vec!["typescript".to_string(), "types".to_string(), "interface".to_string()],
        });
        
        m.insert("python", ProjectPattern {
            name: "Python Project".to_string(),
            file_patterns: vec![
                "requirements.txt".to_string(),
                "setup.py".to_string(),
                "pyproject.toml".to_string(),
                "*.py".to_string(),
            ],
            tool_patterns: vec!["python".to_string(), "pip".to_string(), "poetry".to_string()],
            language: Some(Language::Python),
            keywords: vec!["python".to_string(), "django".to_string(), "flask".to_string()],
        });
        
        m
    };
}

impl ProjectDetector {
    pub fn new() -> Self {
        Self {
            patterns: HashMap::new(),
        }
    }

    pub fn detect_project(&self, metadata: &ConversationMetadata) -> Project {
        // Priority 1: Check file paths for project indicators
        if let Some(project) = self.detect_from_files(&metadata.files_mentioned) {
            return project;
        }

        // Priority 2: Check tool usage
        if let Some(project) = self.detect_from_tools(&metadata.tools_used) {
            return project;
        }

        // Priority 3: Check conversation content
        if let Some(project) = self.detect_from_summaries(&metadata.summaries) {
            return project;
        }

        // Priority 4: Try to extract from file paths
        if let Some(project) = self.extract_project_from_paths(&metadata.files_mentioned) {
            return project;
        }

        Project::default()
    }

    fn detect_from_files(&self, files: &[PathBuf]) -> Option<Project> {
        let mut scores: HashMap<&str, usize> = HashMap::new();

        for file in files {
            let file_str = file.to_string_lossy();
            let file_name = file.file_name()?.to_string_lossy();

            for (key, pattern) in PROJECT_PATTERNS.iter() {
                for file_pattern in &pattern.file_patterns {
                    if self.matches_pattern(&file_name, file_pattern) || 
                       self.matches_pattern(&file_str, file_pattern) {
                        *scores.entry(key).or_insert(0) += 1;
                    }
                }
            }
        }

        // Find the best match
        let best_match = scores.into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(key, _)| key)?;

        let pattern = PROJECT_PATTERNS.get(best_match)?;
        
        Some(Project {
            name: pattern.name.clone(),
            path: self.find_project_root(files),
            language: pattern.language.clone(),
            framework: None,
            auto_detected: true,
        })
    }

    fn detect_from_tools(&self, tools: &[Tool]) -> Option<Project> {
        let mut scores: HashMap<&str, usize> = HashMap::new();

        for tool in tools {
            for (key, pattern) in PROJECT_PATTERNS.iter() {
                if pattern.tool_patterns.iter().any(|t| t == &tool.name) {
                    *scores.entry(key).or_insert(0) += tool.count as usize;
                }
            }
        }

        let best_match = scores.into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(key, _)| key)?;

        let pattern = PROJECT_PATTERNS.get(best_match)?;
        
        Some(Project {
            name: pattern.name.clone(),
            path: None,
            language: pattern.language.clone(),
            framework: None,
            auto_detected: true,
        })
    }

    fn detect_from_summaries(&self, summaries: &[String]) -> Option<Project> {
        let combined = summaries.join(" ").to_lowercase();
        let mut scores: HashMap<&str, usize> = HashMap::new();

        for (key, pattern) in PROJECT_PATTERNS.iter() {
            for keyword in &pattern.keywords {
                if combined.contains(keyword) {
                    *scores.entry(key).or_insert(0) += 1;
                }
            }
        }

        let best_match = scores.into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(key, _)| key)?;

        let pattern = PROJECT_PATTERNS.get(best_match)?;
        
        Some(Project {
            name: pattern.name.clone(),
            path: None,
            language: pattern.language.clone(),
            framework: None,
            auto_detected: true,
        })
    }

    fn extract_project_from_paths(&self, files: &[PathBuf]) -> Option<Project> {
        // Try to find common project directories
        let project_indicators = vec![
            "GitJuhb", "projects", "src", "dev", "code", "repos"
        ];

        for file in files {
            let path_str = file.to_string_lossy();
            for indicator in &project_indicators {
                if let Some(pos) = path_str.find(indicator) {
                    // Try to extract the next path component as project name
                    let after = &path_str[pos + indicator.len()..];
                    let parts: Vec<&str> = after.split('/').filter(|s| !s.is_empty()).collect();
                    
                    if let Some(project_name) = parts.first() {
                        return Some(Project {
                            name: project_name.to_string(),
                            path: Some(PathBuf::from(format!("{}/{}", &path_str[..pos + indicator.len()], project_name))),
                            language: None,
                            framework: None,
                            auto_detected: true,
                        });
                    }
                }
            }
        }

        None
    }

    fn find_project_root(&self, files: &[PathBuf]) -> Option<PathBuf> {
        // Find the most common directory prefix
        if files.is_empty() {
            return None;
        }

        let mut common_prefix = files[0].parent()?.to_path_buf();
        
        for file in files.iter().skip(1) {
            while !file.starts_with(&common_prefix) && common_prefix.pop() {
                // Keep popping until we find common prefix
            }
        }

        Some(common_prefix)
    }

    fn matches_pattern(&self, text: &str, pattern: &str) -> bool {
        if pattern.contains('*') {
            let regex_pattern = pattern.replace('.', r"\.").replace('*', ".*");
            match Regex::new(&regex_pattern) {
                Ok(re) => re.is_match(text),
                Err(_) => false,
            }
        } else {
            text.contains(pattern)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_detection_from_files() {
        let detector = ProjectDetector::new();
        
        let mut metadata = ConversationMetadata {
            id: "test".to_string(),
            original_file: PathBuf::from("test.jsonl"),
            generated_name: "test".to_string(),
            user_name: None,
            project: Project::default(),
            tags: vec![],
            summaries: vec![],
            timestamp: chrono::Utc::now(),
            tools_used: vec![],
            files_mentioned: vec![
                PathBuf::from("/home/user/projects/my-rust-app/Cargo.toml"),
                PathBuf::from("/home/user/projects/my-rust-app/src/main.rs"),
            ],
            related_conversations: vec![],
            category: crate::models::ConversationType::Other,
        };

        let project = detector.detect_project(&metadata);
        assert_eq!(project.name, "Rust Project");
        assert_eq!(project.language, Some(Language::Rust));
    }
}