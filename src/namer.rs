use crate::models::{ConversationEntry, ConversationMetadata, ConversationType, MessageContent};
use regex::Regex;

pub struct ConversationNamer {
    strategies: Vec<Box<dyn NamingStrategy>>,
}

pub trait NamingStrategy: Send + Sync {
    fn generate_name(&self, entries: &[ConversationEntry], metadata: &ConversationMetadata) -> Option<String>;
}

struct TaskBasedNaming;
struct ErrorFixNaming;
struct ConfigNaming;
struct FeatureNaming;
struct ResearchNaming;

impl ConversationNamer {
    pub fn new() -> Self {
        Self {
            strategies: vec![
                Box::new(TaskBasedNaming),
                Box::new(ErrorFixNaming),
                Box::new(ConfigNaming),
                Box::new(FeatureNaming),
                Box::new(ResearchNaming),
            ],
        }
    }

    pub fn generate_name(&self, entries: &[ConversationEntry], metadata: &ConversationMetadata) -> String {
        let date_prefix = metadata.timestamp.format("%Y%m%d").to_string();

        // Try each strategy in order
        for strategy in &self.strategies {
            if let Some(name) = strategy.generate_name(entries, metadata) {
                return format!("{}-{}", date_prefix, name);
            }
        }

        // Fallback to summary-based naming
        self.fallback_name(metadata, &date_prefix)
    }

    fn fallback_name(&self, metadata: &ConversationMetadata, date_prefix: &str) -> String {
        if let Some(first_summary) = metadata.summaries.first() {
            let slug = slugify(first_summary, 50);
            format!("{}-{}", date_prefix, slug)
        } else {
            format!("{}-conversation-{}", date_prefix, &metadata.id[..8])
        }
    }
}

impl NamingStrategy for TaskBasedNaming {
    fn generate_name(&self, entries: &[ConversationEntry], _metadata: &ConversationMetadata) -> Option<String> {
        let task_keywords = ["implement", "create", "add", "build", "set up", "setup", "make", "develop"];
        
        for entry in entries {
            if let Some(message) = &entry.message {
                if message.role == "user" {
                    let text = extract_text(&message.content).to_lowercase();
                    
                    for keyword in &task_keywords {
                        if text.contains(keyword) {
                            // Extract the task description after the keyword
                            if let Some(pos) = text.find(keyword) {
                                let after_keyword = &text[pos + keyword.len()..];
                                let task = extract_task_phrase(after_keyword);
                                if !task.is_empty() {
                                    return Some(format!("{}-{}", keyword.replace(' ', "-"), slugify(&task, 40)));
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

impl NamingStrategy for ErrorFixNaming {
    fn generate_name(&self, entries: &[ConversationEntry], metadata: &ConversationMetadata) -> Option<String> {
        if !matches!(metadata.category, ConversationType::Debug) {
            return None;
        }

        let error_keywords = ["error", "bug", "fix", "issue", "problem", "crash", "fail"];
        
        for entry in entries {
            if let Some(message) = &entry.message {
                let text = extract_text(&message.content).to_lowercase();
                
                for keyword in &error_keywords {
                    if text.contains(keyword) {
                        // Try to extract error type or description
                        let error_desc = extract_error_description(&text);
                        if !error_desc.is_empty() {
                            return Some(format!("fix-{}", slugify(&error_desc, 40)));
                        }
                    }
                }
            }
        }
        None
    }
}

impl NamingStrategy for ConfigNaming {
    fn generate_name(&self, entries: &[ConversationEntry], metadata: &ConversationMetadata) -> Option<String> {
        if !matches!(metadata.category, ConversationType::Config) {
            return None;
        }

        let config_keywords = ["configure", "setup", "install", "config", "settings"];
        
        for entry in entries {
            if let Some(message) = &entry.message {
                if message.role == "user" {
                    let text = extract_text(&message.content).to_lowercase();
                    
                    for keyword in &config_keywords {
                        if text.contains(keyword) {
                            // Extract what is being configured
                            let config_target = extract_config_target(&text);
                            if !config_target.is_empty() {
                                return Some(format!("setup-{}", slugify(&config_target, 40)));
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

impl NamingStrategy for FeatureNaming {
    fn generate_name(&self, entries: &[ConversationEntry], metadata: &ConversationMetadata) -> Option<String> {
        if !matches!(metadata.category, ConversationType::Feature) {
            return None;
        }

        for entry in entries {
            if let Some(message) = &entry.message {
                if message.role == "user" {
                    let text = extract_text(&message.content);
                    let feature = extract_feature_name(&text);
                    if !feature.is_empty() {
                        return Some(format!("feature-{}", slugify(&feature, 40)));
                    }
                }
            }
        }
        None
    }
}

impl NamingStrategy for ResearchNaming {
    fn generate_name(&self, entries: &[ConversationEntry], metadata: &ConversationMetadata) -> Option<String> {
        if !matches!(metadata.category, ConversationType::Research) {
            return None;
        }

        let research_keywords = ["understand", "analyze", "research", "explore", "investigate", "find out", "learn"];
        
        for entry in entries {
            if let Some(message) = &entry.message {
                if message.role == "user" {
                    let text = extract_text(&message.content).to_lowercase();
                    
                    for keyword in &research_keywords {
                        if text.contains(keyword) {
                            let topic = extract_research_topic(&text);
                            if !topic.is_empty() {
                                return Some(format!("research-{}", slugify(&topic, 40)));
                            }
                        }
                    }
                }
            }
        }
        None
    }
}

// Helper functions

fn extract_text(content: &MessageContent) -> String {
    match content {
        MessageContent::Text(text) => text.clone(),
        MessageContent::Array(items) => {
            items.iter()
                .filter_map(|item| item.text.as_ref())
                .cloned()
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

fn slugify(text: &str, max_len: usize) -> String {
    text.chars()
        .take(max_len)
        .map(|c| if c.is_alphanumeric() { c.to_lowercase().to_string() } else { "-".to_string() })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty() && s.len() > 1)
        .take(6)
        .collect::<Vec<_>>()
        .join("-")
}

fn extract_task_phrase(text: &str) -> String {
    // Extract up to the first sentence or 50 chars
    let end = text.find('.').unwrap_or(50.min(text.len()));
    text[..end].trim().to_string()
}

fn extract_error_description(text: &str) -> String {
    // Try to find error type or description
    let patterns = [
        r"error[:\s]+([a-zA-Z0-9\s]+)",
        r"(\w+)\s+error",
        r"failed to\s+([a-zA-Z0-9\s]+)",
    ];
    
    for pattern in &patterns {
        if let Ok(re) = Regex::new(pattern) {
            if let Some(cap) = re.captures(text) {
                if let Some(match_str) = cap.get(1) {
                    return match_str.as_str().trim().to_string();
                }
            }
        }
    }
    
    "error".to_string()
}

fn extract_config_target(text: &str) -> String {
    // Look for common config targets
    let targets = ["nixos", "vim", "neovim", "git", "bash", "zsh", "terminal", "editor", "theme"];
    
    for target in &targets {
        if text.contains(target) {
            return target.to_string();
        }
    }
    
    // Try to extract from "configure X" or "setup X"
    let patterns = [
        r"configure\s+([a-zA-Z0-9]+)",
        r"setup\s+([a-zA-Z0-9]+)",
        r"install\s+([a-zA-Z0-9]+)",
    ];
    
    for pattern in &patterns {
        if let Ok(re) = Regex::new(pattern) {
            if let Some(cap) = re.captures(text) {
                if let Some(match_str) = cap.get(1) {
                    return match_str.as_str().trim().to_string();
                }
            }
        }
    }
    
    "config".to_string()
}

fn extract_feature_name(text: &str) -> String {
    // Look for feature descriptions
    let patterns = [
        r"add\s+(?:a\s+)?([a-zA-Z0-9\s]+)\s+(?:feature|functionality|button|component)",
        r"implement\s+(?:a\s+)?([a-zA-Z0-9\s]+)",
        r"create\s+(?:a\s+)?([a-zA-Z0-9\s]+)\s+(?:feature|component|system)",
    ];
    
    for pattern in &patterns {
        if let Ok(re) = Regex::new(pattern) {
            if let Some(cap) = re.captures(&text.to_lowercase()) {
                if let Some(match_str) = cap.get(1) {
                    return match_str.as_str().trim().to_string();
                }
            }
        }
    }
    
    "feature".to_string()
}

fn extract_research_topic(text: &str) -> String {
    // Extract what is being researched
    let patterns = [
        r"understand\s+(?:how\s+)?([a-zA-Z0-9\s]+)",
        r"research\s+(?:about\s+)?([a-zA-Z0-9\s]+)",
        r"explore\s+([a-zA-Z0-9\s]+)",
    ];
    
    for pattern in &patterns {
        if let Ok(re) = Regex::new(pattern) {
            if let Some(cap) = re.captures(text) {
                if let Some(match_str) = cap.get(1) {
                    let topic = match_str.as_str().trim();
                    // Limit to first few words
                    let words: Vec<&str> = topic.split_whitespace().take(3).collect();
                    return words.join(" ");
                }
            }
        }
    }
    
    "topic".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify() {
        assert_eq!(slugify("Hello, World!", 20), "hello-world");
        assert_eq!(slugify("Fix TypeScript error: missing types", 50), "fix-typescript-error-missing-types");
        assert_eq!(slugify("a b c d e f g h", 50), ""); // All single chars are filtered
    }

    #[test]
    fn test_extract_error_description() {
        assert_eq!(extract_error_description("error: undefined variable"), "undefined variable");
        assert_eq!(extract_error_description("typescript error in main.ts"), "typescript");
        assert_eq!(extract_error_description("failed to compile"), "compile");
    }
}