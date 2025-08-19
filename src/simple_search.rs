use anyhow::Result;
use std::collections::HashMap;
use crate::models::ConversationMetadata;

pub struct SimpleSearch {
    conversations: HashMap<String, (ConversationMetadata, String)>,
}

impl SimpleSearch {
    pub fn new() -> Self {
        Self {
            conversations: HashMap::new(),
        }
    }

    pub fn index_conversation(&mut self, metadata: &ConversationMetadata, content: &str) -> Result<()> {
        self.conversations.insert(
            metadata.id.clone(),
            (metadata.clone(), content.to_lowercase()),
        );
        Ok(())
    }

    pub fn search(&self, query: &str, limit: usize, project_filter: Option<&str>) -> Result<Vec<(String, f32, String)>> {
        let query_lower = query.to_lowercase();
        let mut results: Vec<(String, f32, String)> = Vec::new();

        for (id, (metadata, content)) in &self.conversations {
            // Apply project filter if specified
            if let Some(project) = project_filter {
                if metadata.project.name != project {
                    continue;
                }
            }

            // Simple scoring based on occurrences
            let score = content.matches(&query_lower).count() as f32;
            if score > 0.0 {
                // Extract snippet around first match
                let snippet = if let Some(pos) = content.find(&query_lower) {
                    let start = pos.saturating_sub(50);
                    let end = (pos + query_lower.len() + 50).min(content.len());
                    content[start..end].to_string()
                } else {
                    metadata.generated_name.clone()
                };

                results.push((id.clone(), score, snippet));
            }
        }

        // Sort by score descending
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        results.truncate(limit);

        Ok(results)
    }

    pub fn clear(&mut self) -> Result<()> {
        self.conversations.clear();
        Ok(())
    }
}