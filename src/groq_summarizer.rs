use anyhow::Result;
use serde::{Deserialize, Serialize};
use crate::models::ConversationMetadata;
use std::time::Duration;

#[derive(Debug, Serialize)]
struct GroqRequest {
    model: String,
    messages: Vec<GroqMessage>,
    max_tokens: u32,
    temperature: f32,
}

#[derive(Debug, Serialize)]
struct GroqMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct GroqResponse {
    choices: Vec<GroqChoice>,
}

#[derive(Debug, Deserialize)]
struct GroqChoice {
    message: GroqMessageResponse,
}

#[derive(Debug, Deserialize)]
struct GroqMessageResponse {
    content: String,
}

pub struct GroqSummarizer {
    api_key: Option<String>,
    client: reqwest::Client,
}

impl GroqSummarizer {
    pub fn new() -> Self {
        // Try to read API key from multiple sources
        let api_key = 
            // First try environment variable
            std::env::var("GROQ_API_KEY").ok()
                .and_then(|k| {
                    let trimmed = k.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                })
            // Then try a local .groq-key file
            .or_else(|| {
                let key_file = ".groq-key";
                match std::fs::read_to_string(key_file) {
                    Ok(key) => {
                        let trimmed = key.trim();
                        if !trimmed.is_empty() {
                            log::info!("Successfully read Groq API key from {}", key_file);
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
                    .map(|p| p.join(".groq-key"))
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .map(|k| k.trim().to_string());
                
                if home_key_file.is_some() {
                    log::info!("Successfully read Groq API key from ~/.groq-key");
                }
                home_key_file
            });
        
        if api_key.is_some() {
            log::info!("Groq API key loaded successfully");
        } else {
            log::warn!("No GROQ_API_KEY found - Groq summarization will be unavailable");
        }
        
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap();
        
        Self { api_key, client }
    }
    
    pub fn is_available(&self) -> bool {
        self.api_key.is_some()
    }
    
    pub async fn summarize_conversation(
        &self, 
        metadata: &ConversationMetadata, 
        content_preview: &str,
        model: &str,
    ) -> Result<(String, String)> {
        let api_key = match &self.api_key {
            Some(key) => key,
            None => {
                return Err(anyhow::anyhow!("Groq API key not configured"));
            }
        };
        
        // Prepare the prompt for structured summary
        let prompt = format!(
            "Analyze this conversation and provide a structured summary:\n\n\
            1. TITLE: A clear, searchable name (4-8 words) that captures the main topic\n\
            2. SUMMARY: A concise overview (1-2 sentences) of what the conversation was about\n\
            3. KEY_POINTS: 3-5 bullet points of the most important aspects, decisions, or discoveries\n\
            4. TECHNICAL_DETAILS: Specific technologies, tools, commands, or error messages mentioned\n\
            5. OUTCOME: What was achieved, resolved, or what next steps were identified\n\n\
            Context:\n\
            - Project: {}\n\
            - Category: {:?}\n\
            - Tools used: {}\n\
            - Previous summary: {}\n\n\
            Conversation preview:\n{}\n\n\
            Format your response EXACTLY as follows:\n\
            TITLE: <descriptive title>\n\
            SUMMARY: <1-2 sentence overview>\n\
            KEY_POINTS:\n\
            - <important point 1>\n\
            - <important point 2>\n\
            - <important point 3>\n\
            TECHNICAL_DETAILS: <tools, technologies, errors>\n\
            OUTCOME: <what was resolved or next steps>",
            metadata.project.name,
            metadata.category,
            metadata.tools_used.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "),
            metadata.summaries.first().unwrap_or(&String::new()),
            &content_preview[..content_preview.len().min(2000)]
        );
        
        let request = GroqRequest {
            model: model.to_string(),
            messages: vec![
                GroqMessage {
                    role: "user".to_string(),
                    content: prompt,
                }
            ],
            max_tokens: 1000,  // Doubled to accommodate structured summaries
            temperature: 0.3,
        };
        
        // Make the API call
        let response = self.client
            .post("https://api.groq.com/openai/v1/chat/completions")
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;
        
        if !response.status().is_success() {
            let error_text = response.text().await?;
            log::error!("Groq API error: {}", error_text);
            return Err(anyhow::anyhow!("Groq API error: {}", error_text));
        }
        
        let groq_response: GroqResponse = response.json().await?;
        
        if let Some(choice) = groq_response.choices.first() {
            let content = &choice.message.content;
            
            // Parse the structured response
            let lines: Vec<&str> = content.lines().collect();
            let mut title = metadata.user_name.clone().unwrap_or_else(|| metadata.generated_name.clone());
            let mut summary_text = String::new();
            let mut key_points = Vec::new();
            let mut technical_details = String::new();
            let mut outcome = String::new();
            
            let mut current_section = "";
            let mut in_key_points = false;
            
            for line in lines {
                let trimmed = line.trim();
                
                if let Some(t) = trimmed.strip_prefix("TITLE: ") {
                    title = t.trim().to_string();
                    current_section = "title";
                    in_key_points = false;
                } else if let Some(s) = trimmed.strip_prefix("SUMMARY: ") {
                    summary_text = s.trim().to_string();
                    current_section = "summary";
                    in_key_points = false;
                } else if trimmed == "KEY_POINTS:" {
                    current_section = "key_points";
                    in_key_points = true;
                } else if let Some(td) = trimmed.strip_prefix("TECHNICAL_DETAILS: ") {
                    technical_details = td.trim().to_string();
                    current_section = "technical";
                    in_key_points = false;
                } else if let Some(o) = trimmed.strip_prefix("OUTCOME: ") {
                    outcome = o.trim().to_string();
                    current_section = "outcome";
                    in_key_points = false;
                } else if in_key_points && trimmed.starts_with("- ") {
                    key_points.push(trimmed[2..].to_string());
                } else if !trimmed.is_empty() {
                    // Continuation of previous section
                    match current_section {
                        "summary" => {
                            summary_text.push(' ');
                            summary_text.push_str(trimmed);
                        }
                        "technical" => {
                            technical_details.push(' ');
                            technical_details.push_str(trimmed);
                        }
                        "outcome" => {
                            outcome.push(' ');
                            outcome.push_str(trimmed);
                        }
                        _ => {}
                    }
                }
            }
            
            // Construct enhanced summary with all sections
            let enhanced_summary = format!(
                "{}\n\n**Key Points:**\n{}\n\n**Technical Details:** {}\n\n**Outcome:** {}",
                summary_text,
                key_points.iter().map(|p| format!("• {}", p)).collect::<Vec<_>>().join("\n"),
                technical_details,
                outcome
            );
            
            Ok((title, enhanced_summary))
        } else {
            Err(anyhow::anyhow!("No response from Groq"))
        }
    }
    
    pub async fn deep_analyze_conversation(
        &self,
        metadata: &ConversationMetadata,
        full_content: &str,
        model: &str,
    ) -> Result<String> {
        let api_key = match &self.api_key {
            Some(key) => key,
            None => {
                return Err(anyhow::anyhow!("Groq API key not configured"));
            }
        };
        
        // Limit content based on model to avoid token limits
        // With higher tier, we can send more content to GPT OSS models
        let content_limit = if model.contains("gpt-oss-120b") {
            80_000  // GPT OSS 120B can handle more with higher tier
        } else if model.contains("gpt-oss") {
            50_000  // GPT OSS 20B 
        } else {
            60_000  // Other models
        };
        
        let truncated_content = if full_content.len() > content_limit {
            &full_content[..content_limit]
        } else {
            full_content
        };
        
        // Prepare the prompt for structured analysis
        let prompt = format!(
            r#"Analyze this Claude conversation and provide a STRUCTURED ANALYSIS in valid JSON format.

Context:
- Project: {}
- Category: {:?}
- Tools used: {}
- Message count: {}

Full Conversation (truncated if needed):
{}

Generate a comprehensive structured analysis following this EXACT JSON schema:

{{
  "goals_achievements": {{
    "anticipated_goals": [
      {{
        "description": "What the user initially wanted to achieve",
        "status": "Achieved|NotAchieved|Partial",
        "outcome": "What actually happened",
        "reason": "Why it succeeded/failed (optional)"
      }}
    ],
    "emergent_goals": [
      {{
        "description": "Goals that emerged during the conversation",
        "status": "Achieved|NotAchieved|Partial|InProgress",
        "outcome": "What happened",
        "reason": "Why this goal emerged"
      }}
    ],
    "success_rate": "X/Y goals achieved (Z%)",
    "unplanned_discoveries": ["List of unexpected findings or insights"]
  }},
  
  "implementation_journey": {{
    "plan_evolution": [
      {{
        "from": "Initial approach",
        "to": "Changed approach",
        "why": "Reason for the change"
      }}
    ],
    "execution_steps": [
      {{
        "step": "Description of what was done",
        "status": true,
        "outcome": "Result or impact"
      }}
    ],
    "critical_decisions": [
      {{
        "decision": "What decision was made",
        "rationale": "Why this decision",
        "outcome": "Impact of the decision"
      }}
    ]
  }},
  
  "tools_resources": {{
    "tools_used": [
      {{
        "name": "Tool name",
        "category": "Development|Debugging|Testing|Documentation",
        "count": 10,
        "purpose": "What it was used for",
        "effectiveness": "High|Medium|Low"
      }}
    ],
    "external_apis": [
      {{
        "service": "API/Service name",
        "endpoint": "Specific endpoint if applicable",
        "purpose": "What it was used for"
      }}
    ],
    "links_referenced": [
      {{
        "url": "https://example.com",
        "context": "Why this link was referenced"
      }}
    ],
    "code_patterns": [
      {{
        "pattern": "Description of the pattern",
        "files": ["file1.rs", "file2.js"],
        "reusable": true
      }}
    ]
  }},
  
  "critical_analysis": {{
    "better_tools": [
      {{
        "used": "What tool/approach was actually used",
        "better": "What would have been better",
        "why": "Why it would be better"
      }}
    ],
    "architectural_improvements": [
      {{
        "current": "Current implementation",
        "better": "Better approach",
        "benefit": "What improvement this would bring"
      }}
    ],
    "process_improvements": [
      "Should have written tests first",
      "Could have used feature flags"
    ]
  }},
  
  "prompting_critique": {{
    "strengths": [
      "User was clear about X",
      "Good use of specific examples"
    ],
    "improvements": [
      {{
        "original_prompt": "The actual prompt used",
        "better_prompt": "How it could be improved",
        "why": "Why this would be more effective"
      }}
    ],
    "patterns_noticed": [
      "Pattern in user's prompting style"
    ],
    "recommendations": [
      "Start with success criteria",
      "Include more context"
    ]
  }},
  
  "knowledge_extracted": {{
    "key_learnings": [
      {{
        "lesson": "What was learned",
        "context": "Specific situation where this applies",
        "applies_to": ["Similar scenarios", "Related problems"]
      }}
    ],
    "reusable_solutions": [
      {{
        "solution": "Description of the solution",
        "code": "Optional code snippet",
        "applicable": ["Where this can be reused"]
      }}
    ],
    "gotchas_discovered": [
      "Unexpected issue or quirk discovered"
    ]
  }},
  
  "continuation_strategy": {{
    "this_conversation": {{
      "id": "{}",
      "project": "{}",
      "phase": "What phase of the project this represents"
    }},
    "related_conversations": [
      {{
        "id": "related-conv-id",
        "relation": "How it relates to this conversation",
        "learnings_applied": ["What was learned and applied"]
      }}
    ],
    "project_evolution": {{
      "project": "{}",
      "total_conversations": 1,
      "feature_progression": [
        "Feature 1 -> conversations involved",
        "Feature 2 -> conversations involved"
      ],
      "accumulated_context": [
        "What has been established so far"
      ],
      "technical_debt_log": [
        "Known issues to address"
      ]
    }}
  }},
  
  "next_steps": {{
    "immediate_improvements": [
      {{
        "task": "What should be done next",
        "priority": "HIGH|MEDIUM|LOW",
        "effort": "Estimated time/complexity"
      }}
    ],
    "future_enhancements": [
      "Longer-term improvements"
    ]
  }}
}}

IMPORTANT: 
- Extract actual tools, links, and patterns from the conversation
- Identify what the user was trying to achieve vs what was accomplished
- Critique both the approach taken AND the user's prompting
- Suggest concrete improvements
- Return ONLY valid JSON, no markdown formatting or extra text"#,
            metadata.project.name,
            metadata.category,
            metadata.tools_used.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "),
            metadata.message_count,
            truncated_content,
            metadata.id,
            metadata.project.name,
            metadata.project.name
        );
        
        let request = GroqRequest {
            model: model.to_string(),
            messages: vec![
                GroqMessage {
                    role: "user".to_string(),
                    content: prompt,
                }
            ],
            max_tokens: 16384,  // Increased for comprehensive analysis with higher tier
            temperature: 0.2,  // Lower for consistent JSON generation
        };
        
        // Make the API call
        let response = self.client
            .post("https://api.groq.com/openai/v1/chat/completions")
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await?;
        
        if !response.status().is_success() {
            let error_text = response.text().await?;
            log::error!("Groq API error during deep analysis: {}", error_text);
            return Err(anyhow::anyhow!("Groq API error: {}", error_text));
        }
        
        let groq_response: GroqResponse = response.json().await?;
        
        if let Some(choice) = groq_response.choices.first() {
            let mut analysis = choice.message.content.clone();
            
            // Strip markdown code blocks if present
            if analysis.starts_with("```json") {
                analysis = analysis.strip_prefix("```json").unwrap_or(&analysis).to_string();
            }
            if analysis.starts_with("```") {
                analysis = analysis.strip_prefix("```").unwrap_or(&analysis).to_string();
            }
            if analysis.ends_with("```") {
                analysis = analysis.strip_suffix("```").unwrap_or(&analysis).to_string();
            }
            
            // Trim any leading/trailing whitespace
            analysis = analysis.trim().to_string();
            
            // Validate it's valid JSON
            match serde_json::from_str::<serde_json::Value>(&analysis) {
                Ok(_) => Ok(analysis),
                Err(e) => {
                    log::error!("Invalid JSON in deep analysis response: {}", e);
                    log::debug!("Raw response: {}", analysis);
                    // Return a fallback message
                    Err(anyhow::anyhow!("Failed to parse structured analysis. The model may have returned invalid JSON."))
                }
            }
        } else {
            Err(anyhow::anyhow!("No response from Groq"))
        }
    }
}

// Available Groq models
pub const GROQ_MODELS: &[&str] = &[
    "openai/gpt-oss-20b",      // GPT OSS 20B - Lower cost option ($0.10/1M input)
    "openai/gpt-oss-120b",     // GPT OSS 120B - OpenAI's flagship open source model
    "llama-3.3-70b-versatile", // Latest Llama 3.3 standard
    "llama-3.1-70b-versatile", // Llama 3.1 70B
    "llama-3.1-8b-instant",    // Very fast
    "llama3-70b-8192",         // Llama 3.0 70B
    "llama3-8b-8192",          // Llama 3.0 8B
    "llama3-groq-70b-8192-tool-use-preview", // Tool use
    "llama3-groq-8b-8192-tool-use-preview",  // Tool use small
    "llama-3.2-11b-vision-preview", // Vision model
    "llama-3.2-3b-preview",    // Small model
    "llama-3.2-1b-preview",    // Tiny model
    "llama-3.2-90b-vision-preview", // Large vision model
    "mixtral-8x7b-32768",      // Fast, good quality
    "gemma2-9b-it",            // Good balance
    "gemma-7b-it",             // Smaller Gemma
];

pub async fn batch_summarize_conversations(
    conversations: &mut std::collections::HashMap<String, ConversationMetadata>,
    content_map: &std::collections::HashMap<String, String>,
    model: &str,
    use_haiku_fallback: bool,
    force: bool,
) -> Result<()> {
    let groq = GroqSummarizer::new();
    let haiku = if use_haiku_fallback {
        Some(crate::haiku_namer::HaikuNamer::new())
    } else {
        None
    };
    
    let total = conversations.len();
    let mut processed = 0;
    let mut groq_success = 0;
    let mut haiku_success = 0;
    let mut failures = 0;
    let mut last_request_time = std::time::Instant::now();
    let rate_limit_delay = std::time::Duration::from_millis(2100); // 2.1 seconds between requests for 30 RPM limit
    
    log::info!("Starting batch summarization of {} conversations with model {}", total, model);
    log::info!("Force flag: {}, Groq available: {}, Haiku fallback: {}", force, groq.is_available(), use_haiku_fallback);
    
    let mut needs_processing = 0;
    for (_, metadata) in conversations.iter() {
        if force || metadata.enhanced_summary.is_none() || metadata.enhanced_summary.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
            needs_processing += 1;
        }
    }
    log::info!("Conversations needing processing: {}", needs_processing);
    
    for (id, metadata) in conversations.iter_mut() {
        processed += 1;
        
        // Skip if already has enhanced_summary set (unless force flag is used)
        if !force && metadata.enhanced_summary.is_some() && !metadata.enhanced_summary.as_ref().unwrap().is_empty() {
            log::debug!("Skipping {} - already has enhanced_summary", id);
            continue;
        }
        
        // Get content preview
        let content = content_map.get(id).map(|s| s.as_str()).unwrap_or("");
        
        // Try Groq first
        let mut success = false;
        if groq.is_available() {
            // Rate limiting - wait if needed
            let elapsed = last_request_time.elapsed();
            if elapsed < rate_limit_delay {
                let sleep_duration = rate_limit_delay - elapsed;
                tokio::time::sleep(sleep_duration).await;
            }
            last_request_time = std::time::Instant::now();
            
            match groq.summarize_conversation(metadata, content, model).await {
                Ok((name, summary)) => {
                    log::info!("[{}/{}] Groq summarized: {} -> {}", processed, total, id, name);
                    metadata.user_name = Some(name);
                    metadata.enhanced_summary = Some(summary.clone());
                    if metadata.summaries.is_empty() {
                        metadata.summaries = vec![summary];
                    }
                    groq_success += 1;
                    success = true;
                }
                Err(e) => {
                    log::warn!("[{}/{}] Groq failed for {}: {}", processed, total, id, e);
                }
            }
        }
        
        // Try Haiku as fallback
        if !success && use_haiku_fallback {
            if let Some(haiku_namer) = &haiku {
                match haiku_namer.generate_name(metadata, content).await {
                    Ok(name) => {
                        log::info!("[{}/{}] Haiku fallback for {}: {}", processed, total, id, name);
                        metadata.user_name = Some(name);
                        haiku_success += 1;
                        success = true;
                    }
                    Err(e) => {
                        log::warn!("[{}/{}] Haiku also failed for {}: {}", processed, total, id, e);
                    }
                }
            }
        }
        
        if !success {
            failures += 1;
        }
        
        // Additional small delay to be safe (already have main rate limiting above)
        // Remove this extra delay since we already have the 2.1s rate limit above
    }
    
    log::info!(
        "Batch summarization complete: {} total, {} Groq, {} Haiku, {} failed",
        processed, groq_success, haiku_success, failures
    );
    
    Ok(())
}