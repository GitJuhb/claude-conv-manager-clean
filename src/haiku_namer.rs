use anyhow::Result;
use serde::{Deserialize, Serialize};
use crate::models::ConversationMetadata;

#[derive(Debug, Serialize)]
struct HaikuRequest {
    model: String,
    messages: Vec<HaikuMessage>,
    max_tokens: u32,
    temperature: f32,
}

#[derive(Debug, Serialize)]
struct HaikuMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct HaikuResponse {
    content: Vec<HaikuContent>,
}

#[derive(Debug, Deserialize)]
struct HaikuContent {
    text: String,
}

pub struct HaikuNamer {
    api_key: Option<String>,
}

impl HaikuNamer {
    pub fn new() -> Self {
        // Try to read API key from multiple sources
        let api_key = 
            // First try environment variable
            std::env::var("ANTHROPIC_API_KEY").ok()
                .and_then(|k| {
                    let trimmed = k.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                })
            // Then try a local .anthropic-key file in the project directory
            .or_else(|| {
                let key_file = ".anthropic-key";
                match std::fs::read_to_string(key_file) {
                    Ok(key) => {
                        let trimmed = key.trim();
                        if !trimmed.is_empty() {
                            log::info!("Successfully read API key from {}", key_file);
                            Some(trimmed.to_string())
                        } else {
                            None
                        }
                    }
                    Err(_) => None
                }
            })
            // Then try home directory
            .or_else(|| {
                let home_key_file = dirs::home_dir()
                    .map(|p| p.join(".anthropic-key"))
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .map(|k| k.trim().to_string());
                
                if home_key_file.is_some() {
                    log::info!("Successfully read API key from ~/.anthropic-key");
                }
                home_key_file
            });
        
        if let Some(ref key) = api_key {
            if key.starts_with("sk-ant-") {
                log::info!("Valid ANTHROPIC_API_KEY loaded successfully");
            } else {
                log::warn!("API key found but doesn't start with 'sk-ant-': {}", &key[..5.min(key.len())]);
            }
        } else {
            log::warn!("No ANTHROPIC_API_KEY found - Haiku naming will use fallback");
        }
        
        Self { api_key }
    }
    
    pub async fn generate_name(&self, metadata: &ConversationMetadata, content_preview: &str) -> Result<String> {
        // If no API key, fall back to the existing naming
        let api_key = match &self.api_key {
            Some(key) => key,
            None => {
                log::warn!("No ANTHROPIC_API_KEY found, using default naming");
                return Ok(metadata.generated_name.clone());
            }
        };
        
        // Prepare the prompt
        let prompt = format!(
            "Generate a concise, descriptive name for this conversation. \
            The name should be 3-6 words that capture the main topic.\n\n\
            Project: {}\n\
            Category: {:?}\n\
            Tools used: {}\n\
            Summary: {}\n\
            Content preview: {}\n\n\
            Respond with ONLY the conversation name, nothing else.",
            metadata.project.name,
            metadata.category,
            metadata.tools_used.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "),
            metadata.summaries.first().unwrap_or(&String::new()),
            &content_preview[..content_preview.len().min(500)]
        );
        
        let request = HaikuRequest {
            model: "claude-3-haiku-20240307".to_string(),
            messages: vec![
                HaikuMessage {
                    role: "user".to_string(),
                    content: prompt,
                }
            ],
            max_tokens: 50,
            temperature: 0.3,
        };
        
        // Make the API call
        let client = reqwest::Client::new();
        let response = client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await?;
        
        if !response.status().is_success() {
            log::error!("Haiku API error: {}", response.status());
            return Ok(metadata.generated_name.clone());
        }
        
        let haiku_response: HaikuResponse = response.json().await?;
        
        if let Some(content) = haiku_response.content.first() {
            let name = content.text.trim().to_string();
            // Validate the name
            if !name.is_empty() && name.len() < 100 && !name.contains('\n') {
                return Ok(name);
            }
        }
        
        // Fall back to default name
        Ok(metadata.generated_name.clone())
    }
}

// Function to update conversation names in batch
pub async fn update_conversation_names(
    conversations: &mut std::collections::HashMap<String, ConversationMetadata>,
    content_map: &std::collections::HashMap<String, String>,
) -> Result<()> {
    let namer = HaikuNamer::new();
    
    for (id, metadata) in conversations.iter_mut() {
        // Skip if already has a user-defined name
        if metadata.user_name.is_some() {
            continue;
        }
        
        // Get content preview
        let content = content_map.get(id).map(|s| s.as_str()).unwrap_or("");
        
        // Try to generate a better name
        match namer.generate_name(metadata, content).await {
            Ok(new_name) => {
                log::info!("Generated name for {}: {}", id, new_name);
                metadata.generated_name = new_name;
            }
            Err(e) => {
                log::warn!("Failed to generate name for {}: {}", id, e);
            }
        }
        
        // Rate limit to avoid API throttling
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
    }
    
    Ok(())
}