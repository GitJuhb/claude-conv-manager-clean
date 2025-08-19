use crate::models::*;
use crate::pattern_detector::PatternDetector;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use regex::Regex;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub struct ConversationParser {
    file_path_regex: Regex,
    tool_name_regex: Regex,
    pattern_detector: PatternDetector,
}

impl ConversationParser {
    pub fn new() -> Self {
        Self {
            file_path_regex: Regex::new(r"(?i)(/[a-z0-9_\-/.]+\.[a-z0-9]+)").unwrap(),
            tool_name_regex: Regex::new(r#""name"\s*:\s*"([^"]+)""#).unwrap(),
            pattern_detector: PatternDetector::new(),
        }
    }

    pub fn parse_conversation_file(&self, path: &Path) -> Result<Vec<ConversationEntry>> {
        let file = File::open(path)
            .with_context(|| format!("Failed to open conversation file: {:?}", path))?;
        let reader = BufReader::new(file);
        let mut entries = Vec::new();

        for (line_num, line) in reader.lines().enumerate() {
            let line = line.with_context(|| format!("Failed to read line {} from {:?}", line_num + 1, path))?;
            
            if line.trim().is_empty() {
                continue;
            }

            match serde_json::from_str::<ConversationEntry>(&line) {
                Ok(entry) => entries.push(entry),
                Err(e) => {
                    log::warn!("Failed to parse line {} in {:?}: {}", line_num + 1, path, e);
                }
            }
        }

        Ok(entries)
    }

    pub fn extract_metadata(&self, entries: &[ConversationEntry], file_path: &Path) -> Result<ConversationMetadata> {
        let id = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let mut summaries = Vec::new();
        let mut tools_used = Vec::new();
        let mut files_mentioned = HashSet::new();
        let mut first_timestamp = None;
        let mut text_content = String::new();
        let mut tool_counts = std::collections::HashMap::new();
        let mut message_count = 0;
        let mut total_cost = ConversationCost::default();

        for entry in entries {
            // Extract summaries from summary-type entries
            if entry.entry_type == "summary" || entry.type_field.as_deref() == Some("summary") {
                if let Some(summary) = &entry.summary {
                    summaries.push(summary.clone());
                }
            }

            // Extract timestamp
            if first_timestamp.is_none() {
                if let Ok(ts) = DateTime::parse_from_rfc3339(&entry.timestamp) {
                    first_timestamp = Some(ts.with_timezone(&Utc));
                }
            }

            // Extract message content
            if let Some(message) = &entry.message {
                message_count += 1;
                
                // Extract usage and cost information
                if let (Some(usage), Some(model)) = (&message.usage, &message.model) {
                    total_cost.add_usage(usage, model);
                }
                
                match &message.content {
                    MessageContent::Text(text) => {
                        text_content.push_str(text);
                        text_content.push('\n');
                        self.extract_file_paths(text, &mut files_mentioned);
                    }
                    MessageContent::Array(items) => {
                        for item in items {
                            if let Some(text) = &item.text {
                                text_content.push_str(text);
                                text_content.push('\n');
                                self.extract_file_paths(text, &mut files_mentioned);
                            }
                            
                            // Extract tool usage
                            if item.content_type == "tool_use" {
                                if let Some(name) = &item.name {
                                    *tool_counts.entry(name.clone()).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                }
            }

            // Extract tool results
            if let Some(tool_result) = &entry.tool_use_result {
                if let Ok(tool_str) = serde_json::to_string(tool_result) {
                    self.extract_file_paths(&tool_str, &mut files_mentioned);
                }
            }
        }

        // Convert tool counts to Tool structs
        for (name, count) in tool_counts {
            tools_used.push(Tool { name, count });
        }

        // Sort tools by usage count
        tools_used.sort_by(|a, b| b.count.cmp(&a.count));

        // Generate initial name
        let generated_name = self.generate_initial_name(&summaries, &text_content, first_timestamp.as_ref());

        // Detect commands and patterns
        let commands_used = self.pattern_detector.detect_commands(&text_content);
        let framework_patterns = self.pattern_detector.detect_frameworks(&text_content);
        let suggested_templates = self.pattern_detector.suggest_templates(&framework_patterns);

        Ok(ConversationMetadata {
            id,
            original_file: file_path.to_path_buf(),
            generated_name,
            user_name: None,
            project: Project::default(),
            tags: Vec::new(),
            summaries,
            enhanced_summary: None,
            timestamp: first_timestamp.unwrap_or_else(Utc::now),
            tools_used,
            files_mentioned: files_mentioned.into_iter().collect(),
            related_conversations: Vec::new(),
            category: ConversationType::from_keywords(&text_content),
            message_count,
            total_cost,
            commands_used,
            framework_patterns,
            suggested_templates,
            is_pinned: false,
            manual_links: Vec::new(),
        })
    }

    fn extract_file_paths(&self, text: &str, files: &mut HashSet<PathBuf>) {
        for cap in self.file_path_regex.captures_iter(text) {
            if let Some(path_match) = cap.get(1) {
                let path = path_match.as_str();
                // Filter out common false positives
                if !path.contains("http://") && !path.contains("https://") && path.len() > 5 {
                    files.insert(PathBuf::from(path));
                }
            }
        }
    }

    fn generate_initial_name(&self, summaries: &[String], content: &str, timestamp: Option<&DateTime<Utc>>) -> String {
        let date_prefix = timestamp
            .map(|ts| ts.format("%Y%m%d").to_string())
            .unwrap_or_else(|| "unknown".to_string());

        // Try to use the first meaningful summary
        if let Some(summary) = summaries.first() {
            let slug = self.slugify(summary);
            if !slug.is_empty() && slug != "summary" {
                return format!("{}-{}", date_prefix, slug);
            }
        }

        // Fall back to extracting from content
        let first_meaningful = content
            .lines()
            .find(|line| {
                let line = line.trim();
                line.len() > 10 && !line.starts_with('{') && !line.starts_with('[')
            })
            .unwrap_or("conversation");

        let slug = self.slugify(&first_meaningful[..first_meaningful.len().min(50)]);
        format!("{}-{}", date_prefix, slug)
    }

    fn slugify(&self, text: &str) -> String {
        text.to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .take(5)
            .collect::<Vec<_>>()
            .join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify() {
        let parser = ConversationParser::new();
        assert_eq!(parser.slugify("Hello, World!"), "hello-world");
        assert_eq!(parser.slugify("NixOS Configuration Setup"), "nixos-configuration-setup");
        assert_eq!(parser.slugify("Fix TypeScript error: missing types"), "fix-typescript-error-missing-types");
    }

    #[test]
    fn test_conversation_type_detection() {
        assert!(matches!(ConversationType::from_keywords("fix error in code"), ConversationType::Debug));
        assert!(matches!(ConversationType::from_keywords("implement new feature"), ConversationType::Feature));
        assert!(matches!(ConversationType::from_keywords("setup nixos configuration"), ConversationType::Config));
    }
}