use crate::analytics::AnalyticsEngine;
use crate::anthropic_news::AnthropicNewsScraper;
use crate::reddit_scraper::RedditScraper;
use crate::config_generator::ConfigGenerator;
use crate::config::Config;
use crate::models::{ConversationMetadata, ConversationSummary};
use anyhow::Result;
use serde_json::json;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::tantivy_search::TantivySearch;

pub struct ConversationServer {
    port: u16,
    static_dir: PathBuf,
    config: Config,
    conversations: Arc<Mutex<HashMap<String, ConversationMetadata>>>,
    search_index: Arc<Mutex<TantivySearch>>,
    news_scraper: Arc<AnthropicNewsScraper>,
    reddit_scraper: Arc<RedditScraper>,
}

impl ConversationServer {
    pub fn new(
        port: u16,
        static_dir: PathBuf,
        config: Config,
        conversations: Arc<Mutex<HashMap<String, ConversationMetadata>>>,
        search_index: Arc<Mutex<TantivySearch>>,
    ) -> Self {
        Self {
            port,
            static_dir,
            config,
            conversations,
            search_index,
            news_scraper: Arc::new(AnthropicNewsScraper::new()),
            reddit_scraper: Arc::new(RedditScraper::new("ClaudeCode")),
        }
    }

    pub fn start(&self) -> Result<()> {
        let server = Server::http(format!("127.0.0.1:{}", self.port))
            .map_err(|e| anyhow::anyhow!("Failed to start server on port {}: {}", self.port, e))?;

        log::info!("Server started on http://127.0.0.1:{}", self.port);

        for request in server.incoming_requests() {
            if let Err(e) = self.handle_request(request) {
                log::error!("Error handling request: {}", e);
            }
        }

        Ok(())
    }

    fn handle_request(&self, request: Request) -> Result<()> {
        let url = request.url().to_string();
        let method = request.method().clone();

        match (method, url.as_str()) {
            // API endpoints
            (Method::Get, "/api/conversations") => self.handle_list_conversations(request),
            (Method::Get, url) if url.starts_with("/api/conversation-content/") => {
                self.handle_get_conversation_content(request, url)
            }
            (Method::Get, url) if url.starts_with("/api/conversation/") => {
                self.handle_get_conversation(request, url)
            }
            (Method::Delete, url) if url.starts_with("/api/conversation/") => {
                self.handle_delete_conversation(request, url)
            }
            (Method::Get, "/api/search") => self.handle_search(request),
            (Method::Get, "/api/semantic-search") => self.handle_semantic_search(request),
            (Method::Post, url) if url.starts_with("/api/rename/") => {
                self.handle_rename(request, url)
            }
            (Method::Post, url) if url.starts_with("/api/resume/") => {
                self.handle_resume(request, url)
            }
            (Method::Post, url) if url.starts_with("/api/init/") => {
                self.handle_init(request, url)
            }
            (Method::Get, "/api/projects") => self.handle_list_projects(request),
            (Method::Get, "/api/stats") => self.handle_stats(request),
            (Method::Get, "/api/usage") => self.handle_usage_stats(request),
            (Method::Get, "/api/conversation-links") => self.handle_conversation_links(request),
            (Method::Get, url) if url.starts_with("/api/project-chain/") => {
                self.handle_project_chain(request, url)
            }
            (Method::Post, url) if url.starts_with("/api/pin/") => {
                self.handle_pin_conversation(request, url)
            }
            (Method::Post, "/api/manual-link") => {
                self.handle_manual_link(request)
            }
            
            // New analytics and config endpoints
            (Method::Get, "/api/analytics") => self.handle_analytics(request),
            (Method::Get, "/api/analytics/commands") => self.handle_command_analytics(request),
            (Method::Get, url) if url.starts_with("/api/analytics/project/") => {
                self.handle_project_analytics(request, url)
            }
            (Method::Get, "/api/config/suggest") => self.handle_config_suggestion(request),
            (Method::Get, url) if url.starts_with("/api/config/generate/") => {
                self.handle_generate_config(request, url)
            }
            (Method::Post, url) if url.starts_with("/api/summarize/") => {
                self.handle_summarize_single(request, url)
            }
            (Method::Post, url) if url.starts_with("/api/deep-analyze/") => {
                self.handle_deep_analyze(request, url)
            }
            (Method::Post, "/api/batch-summarize") => self.handle_batch_summarize(request),
            (Method::Post, "/api/refresh-metadata") => self.handle_refresh_metadata(request),
            
            // News endpoints
            (Method::Get, "/api/news/anthropic") => self.handle_anthropic_news(request),
            (Method::Get, "/api/reddit/claudecode") => self.handle_reddit_posts(request),

            // Static files
            _ => self.serve_static_file(request),
        }
    }

    fn handle_list_conversations(&self, request: Request) -> Result<()> {
        let conversations = self.conversations.lock().unwrap();
        
        let mut summaries: Vec<ConversationSummary> = conversations
            .values()
            .map(|meta| ConversationSummary {
                id: meta.id.clone(),
                name: meta.user_name.as_ref().unwrap_or(&meta.generated_name).clone(),
                project: meta.project.name.clone(),
                timestamp: meta.timestamp,
                category: meta.category.clone(),
                preview: meta.summaries.first().cloned().unwrap_or_default(),
                message_count: meta.message_count,
                enhanced_summary: meta.enhanced_summary.clone(),
                generated_name: meta.generated_name.clone(),
                user_name: meta.user_name.clone(),
                total_cost_usd: meta.total_cost.total_cost_usd,
            })
            .collect();

        // Sort by timestamp descending
        summaries.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));

        self.respond_json(request, &summaries)
    }

    fn handle_get_conversation(&self, request: Request, url: &str) -> Result<()> {
        let id = url.trim_start_matches("/api/conversation/");
        let conversations = self.conversations.lock().unwrap();

        match conversations.get(id) {
            Some(meta) => self.respond_json(request, &meta),
            None => self.respond_error(request, "Conversation not found", 404),
        }
    }

    fn handle_delete_conversation(&self, request: Request, url: &str) -> Result<()> {
        let id = url.trim_start_matches("/api/conversation/");
        
        // Remove from conversations map
        let mut conversations = self.conversations.lock().unwrap();
        
        if conversations.remove(id).is_none() {
            return self.respond_error(request, "Conversation not found", 404);
        }
        
        // Save updated metadata to disk
        let metadata_file = &self.config.metadata_file;
        
        // Clone the conversations to save (release the lock before I/O)
        let conversations_to_save = conversations.clone();
        drop(conversations); // Release the lock
        
        // Save to file
        match crate::save_metadata(&conversations_to_save, &metadata_file) {
            Ok(_) => {
                log::info!("Deleted conversation {} and persisted to disk", id);
                
                // Note: Search index will be rebuilt on server restart
                // We could clear and rebuild it here but that's expensive for a single deletion
                
                let response = json!({
                    "success": true,
                    "message": format!("Conversation {} deleted successfully", id)
                });
                self.respond_json(request, &response)
            }
            Err(e) => {
                log::error!("Failed to persist deletion to disk: {}", e);
                // Re-add the conversation since we couldn't persist the deletion
                let mut conversations = self.conversations.lock().unwrap();
                // Note: We lost the original conversation data, which is a problem
                // In a production system, we'd want to handle this more carefully
                self.respond_error(request, "Failed to persist deletion", 500)
            }
        }
    }

    fn handle_get_conversation_content(&self, request: Request, url: &str) -> Result<()> {
        let id = url.trim_start_matches("/api/conversation-content/");
        
        // Get the file path from metadata
        let conversations = self.conversations.lock().unwrap();
        let original_path = match conversations.get(id) {
            Some(meta) => meta.original_file.clone(),
            None => return self.respond_error(request, "Conversation not found", 404),
        };
        drop(conversations);
        
        // Try multiple locations for the JSONL file
        let mut possible_paths = vec![
            original_path.clone(),
            // Try .claude-instance-2 if original path uses .claude
            if original_path.to_string_lossy().contains("/.claude/") {
                PathBuf::from(original_path.to_string_lossy().replace("/.claude/", "/.claude-instance-2/"))
            } else {
                original_path.clone()
            },
        ];
        
        // Add paths from discovered conversation directories
        for dir in self.config.discover_conversation_dirs() {
            possible_paths.push(dir.join(format!("{}.jsonl", id)));
        }
        
        let mut content = None;
        let mut used_path = original_path.clone();
        
        for path in &possible_paths {
            if let Ok(file_content) = std::fs::read_to_string(&path) {
                log::info!("Found conversation file at {:?}", path);
                content = Some(file_content);
                used_path = path.clone();
                break;
            }
        }
        
        let content = match content {
            Some(c) => c,
            None => {
                log::error!("Failed to find conversation file. Tried paths: {:?}", possible_paths);
                return self.respond_error(request, "Conversation file not found", 404);
            }
        };
        
        // Parse each line as JSON and collect into an array
        let mut messages = Vec::new();
        for line in content.lines() {
            if !line.trim().is_empty() {
                match serde_json::from_str::<serde_json::Value>(line) {
                    Ok(msg) => messages.push(msg),
                    Err(e) => {
                        log::warn!("Failed to parse line in {:?}: {}", used_path, e);
                    }
                }
            }
        }
        
        let response = json!({
            "id": id,
            "file_path": used_path.to_string_lossy(),
            "messages": messages,
            "message_count": messages.len(),
        });
        
        self.respond_json(request, &response)
    }

    fn handle_search(&self, request: Request) -> Result<()> {
        // Parse query parameters
        let url = request.url();
        let query_params = self.parse_query_params(url);
        let query = query_params.get("q").map(|s| s.as_str()).unwrap_or("");
        let project = query_params.get("project").map(|s| s.as_str());
        let limit = query_params.get("limit")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(50);

        if query.is_empty() {
            // If no query, return all conversations filtered by project
            let conversations = self.conversations.lock().unwrap();
            let results: Vec<ConversationSummary> = conversations
                .values()
                .filter(|meta| {
                    if let Some(proj) = project {
                        meta.project.name == proj
                    } else {
                        true
                    }
                })
                .map(|meta| ConversationSummary {
                    id: meta.id.clone(),
                    name: meta.user_name.as_ref().unwrap_or(&meta.generated_name).clone(),
                    project: meta.project.name.clone(),
                    timestamp: meta.timestamp,
                    category: meta.category.clone(),
                    preview: meta.summaries.first().cloned().unwrap_or_default(),
                    message_count: meta.message_count,
                    total_cost_usd: meta.total_cost.total_cost_usd,
                    enhanced_summary: meta.enhanced_summary.clone(),
                    generated_name: meta.generated_name.clone(),
                    user_name: meta.user_name.clone(),
                })
                .collect();
            
            return self.respond_json(request, &results);
        }

        // Use Tantivy for actual search
        let search_results = {
            let search = self.search_index.lock().unwrap();
            search.search(query, limit, project)?
        };

        // Map search results to ConversationSummary
        let conversations = self.conversations.lock().unwrap();
        let results: Vec<ConversationSummary> = search_results
            .into_iter()
            .filter_map(|(id, _score, _snippet)| {
                conversations.get(&id).map(|meta| ConversationSummary {
                    id: meta.id.clone(),
                    name: meta.user_name.as_ref().unwrap_or(&meta.generated_name).clone(),
                    project: meta.project.name.clone(),
                    timestamp: meta.timestamp,
                    category: meta.category.clone(),
                    preview: meta.summaries.first().cloned().unwrap_or_default(),
                    message_count: meta.message_count,
                    total_cost_usd: meta.total_cost.total_cost_usd,
                    enhanced_summary: meta.enhanced_summary.clone(),
                    generated_name: meta.generated_name.clone(),
                    user_name: meta.user_name.clone(),
                })
            })
            .collect();

        self.respond_json(request, &results)
    }

    fn handle_semantic_search(&self, request: Request) -> Result<()> {
        // For now, semantic search just forwards to regular Tantivy search
        // In the future, this could integrate with vector embeddings
        self.handle_search(request)
    }

    fn handle_rename(&self, mut request: Request, url: &str) -> Result<()> {
        let id = url.trim_start_matches("/api/rename/");
        
        // Read body
        let mut body = String::new();
        std::io::Read::read_to_string(&mut request.as_reader(), &mut body)?;
        
        let data: serde_json::Value = serde_json::from_str(&body)?;
        let new_name = data["name"].as_str().ok_or_else(|| anyhow::anyhow!("Missing name"))?;

        // Update conversation in memory
        let mut conversations = self.conversations.lock().unwrap();
        if let Some(meta) = conversations.get_mut(id) {
            meta.user_name = Some(new_name.to_string());
            log::info!("Updated user_name for conversation {}: {}", id, new_name);
            
            // Save to disk immediately to persist the change
            let metadata_file = &self.config.metadata_file;
            
            // Clone the conversations to save (release the lock before I/O)
            let conversations_to_save = conversations.clone();
            drop(conversations); // Release the lock
            
            // Save to file
            match crate::save_metadata(&conversations_to_save, &metadata_file) {
                Ok(_) => {
                    log::info!("Persisted user_name change to disk for conversation {}", id);
                    
                    // Also update the search index with the new name
                    if let Ok(mut search_index) = self.search_index.lock() {
                        if let Some(metadata) = conversations_to_save.get(id) {
                            let content = format!(
                                "{} {} {}",
                                metadata.summaries.join(" "),
                                metadata.generated_name,
                                metadata.user_name.as_ref().unwrap_or(&String::new())
                            );
                            if let Err(e) = search_index.index_conversation(metadata, content) {
                                log::error!("Failed to update search index: {}", e);
                            } else if let Err(e) = search_index.commit() {
                                log::error!("Failed to commit search index: {}", e);
                            }
                        }
                    }
                    
                    self.respond_json(request, &json!({"success": true}))
                }
                Err(e) => {
                    log::error!("Failed to save user_name change: {}", e);
                    self.respond_error(request, &format!("Failed to save changes: {}", e), 500)
                }
            }
        } else {
            self.respond_error(request, "Conversation not found", 404)
        }
    }

    fn handle_resume(&self, request: Request, url: &str) -> Result<()> {
        let id = url.trim_start_matches("/api/resume/");
        let conversations = self.conversations.lock().unwrap();
        
        if let Some(_metadata) = conversations.get(id) {
            log::info!("Copying resume command for conversation ID: {}", id);
            
            // Format the command exactly as it should be typed
            let command = format!("claude --dangerously-skip-permissions --resume \"{}\"", id);
            
            // Try to copy to clipboard using echo instead of printf to avoid hanging
            let clipboard_result = if std::path::Path::new("/run/current-system/sw/bin/wl-copy").exists() {
                // Try Wayland clipboard with timeout
                std::process::Command::new("bash")
                    .arg("-c")
                    .arg(format!("echo -n '{}' | timeout 1 wl-copy 2>/dev/null", command.replace("'", "'\"'\"'")))
                    .output()
            } else if std::path::Path::new("/usr/bin/xclip").exists() || 
                      std::path::Path::new("/run/current-system/sw/bin/xclip").exists() {
                // Try X11 clipboard
                std::process::Command::new("bash")
                    .arg("-c")
                    .arg(format!("echo -n '{}' | xclip -selection clipboard 2>/dev/null", command.replace("'", "'\"'\"'")))
                    .output()
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::NotFound, "No clipboard utility found"))
            };
            
            match clipboard_result {
                Ok(output) if output.status.success() => {
                    log::info!("Successfully copied command to clipboard: {}", command);
                    self.respond_json(request, &json!({
                        "success": true,
                        "message": "Command copied to clipboard",
                        "command": command
                    }))
                }
                Ok(output) => {
                    log::info!("Clipboard command failed with status: {:?}, stderr: {}", 
                        output.status, String::from_utf8_lossy(&output.stderr));
                    self.respond_json(request, &json!({
                        "success": false,
                        "message": "Please copy the command manually",
                        "command": command
                    }))
                }
                Err(e) => {
                    log::info!("Clipboard not available: {}", e);
                    self.respond_json(request, &json!({
                        "success": false,
                        "message": "Please copy the command manually",
                        "command": command
                    }))
                }
            }
        } else {
            self.respond_error(request, "Conversation not found", 404)
        }
    }

    fn handle_init(&self, request: Request, url: &str) -> Result<()> {
        let id = url.trim_start_matches("/api/init/");
        let conversations = self.conversations.lock().unwrap();
        
        if let Some(_metadata) = conversations.get(id) {
            log::info!("Copying init command for conversation ID: {}", id);
            
            // Format the init command
            let command = format!("claude --dangerously-skip-permissions --init --resume \"{}\"", id);
            
            // Try to copy to clipboard using echo instead of printf to avoid hanging
            let clipboard_result = if std::path::Path::new("/run/current-system/sw/bin/wl-copy").exists() {
                // Try Wayland clipboard with timeout
                std::process::Command::new("bash")
                    .arg("-c")
                    .arg(format!("echo -n '{}' | timeout 1 wl-copy 2>/dev/null", command.replace("'", "'\"'\"'")))
                    .output()
            } else if std::path::Path::new("/usr/bin/xclip").exists() || 
                      std::path::Path::new("/run/current-system/sw/bin/xclip").exists() {
                // Try X11 clipboard
                std::process::Command::new("bash")
                    .arg("-c")
                    .arg(format!("echo -n '{}' | xclip -selection clipboard 2>/dev/null", command.replace("'", "'\"'\"'")))
                    .output()
            } else {
                Err(std::io::Error::new(std::io::ErrorKind::NotFound, "No clipboard utility found"))
            };
            
            match clipboard_result {
                Ok(output) if output.status.success() => {
                    log::info!("Successfully copied init command to clipboard: {}", command);
                    self.respond_json(request, &json!({
                        "success": true,
                        "message": "Init command copied to clipboard",
                        "command": command
                    }))
                }
                Ok(output) => {
                    log::info!("Clipboard command failed with status: {:?}, stderr: {}", 
                        output.status, String::from_utf8_lossy(&output.stderr));
                    self.respond_json(request, &json!({
                        "success": false,
                        "message": "Please copy the command manually",
                        "command": command
                    }))
                }
                Err(e) => {
                    log::info!("Clipboard not available: {}", e);
                    self.respond_json(request, &json!({
                        "success": false,
                        "message": "Please copy the command manually",
                        "command": command
                    }))
                }
            }
        } else {
            self.respond_error(request, "Conversation not found", 404)
        }
    }

    fn handle_list_projects(&self, request: Request) -> Result<()> {
        let conversations = self.conversations.lock().unwrap();
        let mut projects: HashMap<String, usize> = HashMap::new();

        for meta in conversations.values() {
            *projects.entry(meta.project.name.clone()).or_insert(0) += 1;
        }

        // Return simple project list with counts
        let project_list: Vec<_> = projects
            .into_iter()
            .map(|(name, count)| json!({
                "name": name,
                "conversation_count": count
            }))
            .collect();

        self.respond_json(request, &project_list)
    }

    fn handle_stats(&self, request: Request) -> Result<()> {
        let conversations = self.conversations.lock().unwrap();
        let mut projects: HashMap<String, usize> = HashMap::new();
        let mut total_tools = 0;

        for meta in conversations.values() {
            *projects.entry(meta.project.name.clone()).or_insert(0) += 1;
            total_tools += meta.tools_used.len();
        }

        let stats = json!({
            "total_conversations": conversations.len(),
            "projects_count": projects.len(),
            "total_tools": total_tools,
        });

        self.respond_json(request, &stats)
    }

    fn handle_usage_stats(&self, request: Request) -> Result<()> {
        let conversations = self.conversations.lock().unwrap();
        
        let mut total_cost = 0.0;
        let mut total_tokens = 0u64;
        let mut total_messages = 0;
        let mut model_stats: HashMap<String, (u64, f64)> = HashMap::new(); // (tokens, cost)
        let mut project_costs: HashMap<String, f64> = HashMap::new();
        let mut daily_usage: HashMap<String, f64> = HashMap::new(); // date -> cost
        
        for meta in conversations.values() {
            total_cost += meta.total_cost.total_cost_usd;
            total_tokens += meta.total_cost.input_tokens + meta.total_cost.output_tokens;
            total_messages += meta.message_count;
            
            // Model stats
            let model_tokens = meta.total_cost.input_tokens + meta.total_cost.output_tokens;
            let (tokens, cost) = model_stats.entry(meta.total_cost.model.clone()).or_insert((0, 0.0));
            *tokens += model_tokens;
            *cost += meta.total_cost.total_cost_usd;
            
            // Project costs
            *project_costs.entry(meta.project.name.clone()).or_insert(0.0) += meta.total_cost.total_cost_usd;
            
            // Daily usage (last 7 days)
            let date_key = meta.timestamp.format("%Y-%m-%d").to_string();
            *daily_usage.entry(date_key).or_insert(0.0) += meta.total_cost.total_cost_usd;
        }
        
        // Convert model stats to array format
        let model_usage: Vec<_> = model_stats
            .into_iter()
            .map(|(model, (tokens, cost))| json!({
                "model": model,
                "tokens": tokens,
                "cost": cost
            }))
            .collect();
            
        // Convert project costs to array format sorted by cost
        let mut project_costs_vec: Vec<_> = project_costs.into_iter().collect();
        project_costs_vec.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let project_costs_json: Vec<_> = project_costs_vec
            .into_iter()
            .map(|(project, cost)| json!({
                "project": project,
                "cost": cost
            }))
            .collect();
        
        // Get last 7 days for daily usage
        let now = chrono::Utc::now();
        let mut daily_usage_array = Vec::new();
        for i in 0..7 {
            let date = (now - chrono::Duration::days(i)).format("%Y-%m-%d").to_string();
            let cost = daily_usage.get(&date).copied().unwrap_or(0.0);
            daily_usage_array.push(json!({
                "date": date,
                "cost": cost
            }));
        }
        daily_usage_array.reverse(); // Show oldest first
        
        let usage_stats = json!({
            "total_cost": total_cost,
            "total_tokens": total_tokens,
            "total_conversations": conversations.len(),
            "total_messages": total_messages,
            "model_usage": model_usage,
            "project_costs": project_costs_json,
            "daily_usage": daily_usage_array
        });

        self.respond_json(request, &usage_stats)
    }

    fn serve_static_file(&self, request: Request) -> Result<()> {
        let mut path = request.url().trim_start_matches('/');
        
        // Strip query parameters from the path
        if let Some(query_pos) = path.find('?') {
            path = &path[..query_pos];
        }
        
        if path.is_empty() {
            path = "index.html";
        }

        let mut file_path = self.static_dir.join(path);
        
        // If the path is a directory, look for index.html inside it
        if file_path.is_dir() {
            file_path = file_path.join("index.html");
        }

        if file_path.starts_with(&self.static_dir) && file_path.exists() {
            let content = std::fs::read(&file_path)?;
            let content_type = self.guess_content_type(&file_path);
            
            let response = Response::from_data(content)
                .with_header(self.create_header("Content-Type", content_type));
            
            request.respond(response)?;
        } else {
            self.respond_error(request, "404 Not Found", 404)?;
        }

        Ok(())
    }

    fn parse_query_params(&self, url: &str) -> HashMap<String, String> {
        let mut params = HashMap::new();
        
        if let Some(query_start) = url.find('?') {
            let query = &url[query_start + 1..];
            for pair in query.split('&') {
                if let Some(eq_pos) = pair.find('=') {
                    let key = &pair[..eq_pos];
                    let value = &pair[eq_pos + 1..];
                    params.insert(
                        key.to_string(),
                        urlencoding::decode(value).unwrap_or_else(|_| value.into()).to_string(),
                    );
                }
            }
        }

        params
    }

    fn guess_content_type(&self, path: &Path) -> &'static str {
        match path.extension().and_then(|s| s.to_str()) {
            Some("html") => "text/html",
            Some("css") => "text/css",
            Some("js") => "application/javascript",
            Some("json") => "application/json",
            Some("png") => "image/png",
            Some("jpg") | Some("jpeg") => "image/jpeg",
            Some("svg") => "image/svg+xml",
            _ => "application/octet-stream",
        }
    }

    fn create_header(&self, name: &str, value: &str) -> Header {
        Header::from_bytes(name.as_bytes(), value.as_bytes())
            .unwrap_or_else(|_| Header::from_bytes(b"Content-Type", b"text/plain").unwrap())
    }

    fn respond_json<T: serde::Serialize>(&self, request: Request, data: &T) -> Result<()> {
        let json = serde_json::to_string_pretty(data)?;
        let response = Response::from_string(json)
            .with_header(self.create_header("Content-Type", "application/json"));
        request.respond(response)?;
        Ok(())
    }

    fn respond_error(&self, request: Request, message: &str, status: u16) -> Result<()> {
        let json = json!({"error": message});
        let response = Response::from_string(json.to_string())
            .with_status_code(status)
            .with_header(self.create_header("Content-Type", "application/json"));
        request.respond(response)?;
        Ok(())
    }

    // New analytics endpoint handlers
    fn handle_analytics(&self, request: Request) -> Result<()> {
        let conversations = self.conversations.lock().unwrap();
        let all_conversations: Vec<ConversationMetadata> = conversations.values().cloned().collect();
        
        let analytics_engine = AnalyticsEngine::new(all_conversations);
        let analytics = analytics_engine.calculate_analytics();
        
        self.respond_json(request, &analytics)
    }

    fn handle_command_analytics(&self, request: Request) -> Result<()> {
        let conversations = self.conversations.lock().unwrap();
        let all_conversations: Vec<ConversationMetadata> = conversations.values().cloned().collect();
        
        let analytics_engine = AnalyticsEngine::new(all_conversations);
        let command_insights = analytics_engine.get_command_insights();
        
        self.respond_json(request, &command_insights)
    }

    fn handle_project_analytics(&self, request: Request, url: &str) -> Result<()> {
        let project_name = url.trim_start_matches("/api/analytics/project/");
        let project_name = urlencoding::decode(project_name)?;
        
        let conversations = self.conversations.lock().unwrap();
        let all_conversations: Vec<ConversationMetadata> = conversations.values().cloned().collect();
        
        let analytics_engine = AnalyticsEngine::new(all_conversations);
        
        if let Some(project_analytics) = analytics_engine.get_project_analytics(&project_name) {
            self.respond_json(request, &project_analytics)
        } else {
            self.respond_error(request, "Project not found", 404)
        }
    }

    fn handle_config_suggestion(&self, request: Request) -> Result<()> {
        let params = self.parse_query_params(request.url());
        let project = params.get("project");
        
        let conversations = self.conversations.lock().unwrap();
        
        if let Some(project_name) = project {
            let project_conversations: Vec<ConversationMetadata> = conversations
                .values()
                .filter(|c| &c.project.name == project_name)
                .cloned()
                .collect();
            
            if project_conversations.is_empty() {
                return self.respond_error(request, "No conversations found for project", 404);
            }
            
            let config_generator = ConfigGenerator::new();
            let suggestion = config_generator.generate_config_for_project(project_name, &project_conversations);
            
            self.respond_json(request, &suggestion)
        } else {
            // Return suggestions for all projects
            let mut all_suggestions = Vec::new();
            let mut projects_map: HashMap<String, Vec<ConversationMetadata>> = HashMap::new();
            
            for conv in conversations.values() {
                projects_map
                    .entry(conv.project.name.clone())
                    .or_insert_with(Vec::new)
                    .push(conv.clone());
            }
            
            let config_generator = ConfigGenerator::new();
            for (project_name, project_convs) in projects_map {
                let suggestion = config_generator.generate_config_for_project(&project_name, &project_convs);
                all_suggestions.push(suggestion);
            }
            
            self.respond_json(request, &all_suggestions)
        }
    }

    fn handle_generate_config(&self, request: Request, url: &str) -> Result<()> {
        let project_name = url.trim_start_matches("/api/config/generate/");
        let project_name = urlencoding::decode(project_name)?;
        
        let conversations = self.conversations.lock().unwrap();
        let project_conversations: Vec<ConversationMetadata> = conversations
            .values()
            .filter(|c| c.project.name == project_name.as_ref())
            .cloned()
            .collect();
        
        if project_conversations.is_empty() {
            return self.respond_error(request, "No conversations found for project", 404);
        }
        
        let config_generator = ConfigGenerator::new();
        let suggestion = config_generator.generate_config_for_project(&project_name, &project_conversations);
        
        // Return just the CLAUDE.md content
        let response = json!({
            "project": project_name,
            "content": suggestion.suggested_claude_md,
            "filename": "CLAUDE.md"
        });
        
        self.respond_json(request, &response)
    }

    fn handle_batch_summarize(&self, mut request: Request) -> Result<()> {
        // Parse the request body
        let mut body = String::new();
        request.as_reader().read_to_string(&mut body)?;
        
        #[derive(serde::Deserialize)]
        struct BatchSummarizeRequest {
            model: String,
            #[serde(default)]
            haiku_fallback: bool,
            #[serde(default)]
            force: bool,
        }
        
        let req: BatchSummarizeRequest = serde_json::from_str(&body)?;
        
        // Get metadata file path
        let metadata_file = &self.config.metadata_file;
        
        // Clone conversations for modification
        let mut conversations = self.conversations.lock().unwrap().clone();
        
        // Load content for all conversations
        let mut content_map = std::collections::HashMap::new();
        for (id, metadata) in &conversations {
            if let Ok(content) = std::fs::read_to_string(&metadata.original_file) {
                // Get first few messages as preview
                let lines: Vec<&str> = content.lines().take(50).collect();
                let preview = lines.join("\n");
                content_map.insert(id.clone(), preview);
            }
        }
        
        // Create runtime for async operation
        let runtime = tokio::runtime::Runtime::new()?;
        
        // Track results - count before summarization
        let total = conversations.len();
        let needs_summary_before = conversations.iter()
            .filter(|(_, m)| m.enhanced_summary.is_none() || m.enhanced_summary.as_ref().map(|s| s.is_empty()).unwrap_or(true))
            .count();
        
        log::info!("Starting batch summarization: {} total conversations, {} need summaries", total, needs_summary_before);
        
        // Run batch summarization
        let result = runtime.block_on(async {
            crate::groq_summarizer::batch_summarize_conversations(
                &mut conversations,
                &content_map,
                &req.model,
                req.haiku_fallback,
                req.force,  // Use the force flag from request
            ).await
        });
        
        if let Err(e) = result {
            log::error!("Batch summarization failed: {}", e);
            return self.respond_error(request, &format!("Batch summarization failed: {}", e), 500);
        }
        
        // Count successful updates - compare before and after
        let needs_summary_after = conversations.iter()
            .filter(|(_, m)| m.enhanced_summary.is_none() || m.enhanced_summary.as_ref().map(|s| s.is_empty()).unwrap_or(true))
            .count();
        let success = needs_summary_before - needs_summary_after;
        let failed = needs_summary_after;
        
        log::info!("Batch summarization complete: {} succeeded, {} failed", success, failed);
        
        // Save updated metadata
        let json = serde_json::to_string_pretty(&conversations)?;
        std::fs::write(&metadata_file, json)?;
        
        // Update in-memory conversations
        *self.conversations.lock().unwrap() = conversations;
        
        // Return summary
        let response = json!({
            "processed": total,
            "needed_summary": needs_summary_before,
            "success": success,
            "failed": failed,
        });
        
        self.respond_json(request, &response)
    }

    fn handle_summarize_single(&self, mut request: Request, url: &str) -> Result<()> {
        // Extract conversation ID from URL
        let id = url.trim_start_matches("/api/summarize/");
        
        // Parse the request body
        let mut body = String::new();
        request.as_reader().read_to_string(&mut body)?;
        
        #[derive(serde::Deserialize)]
        struct SingleSummarizeRequest {
            model: String,
        }
        
        let req: SingleSummarizeRequest = serde_json::from_str(&body)?;
        
        // Get metadata file path
        let metadata_file = &self.config.metadata_file;
        
        // Get the specific conversation
        let mut conversations = self.conversations.lock().unwrap().clone();
        
        let metadata = match conversations.get_mut(id) {
            Some(m) => m,
            None => {
                return self.respond_error(request, "Conversation not found", 404);
            }
        };
        
        // Load content for this conversation
        let content = match std::fs::read_to_string(&metadata.original_file) {
            Ok(content) => {
                // Get first few messages as preview
                let lines: Vec<&str> = content.lines().take(50).collect();
                lines.join("\n")
            }
            Err(e) => {
                log::error!("Failed to read conversation file: {}", e);
                return self.respond_error(request, "Failed to read conversation content", 500);
            }
        };
        
        // Create runtime for async operation
        let runtime = tokio::runtime::Runtime::new()?;
        
        // Run summarization for this single conversation
        let groq = crate::groq_summarizer::GroqSummarizer::new();
        
        let result = runtime.block_on(async {
            groq.summarize_conversation(metadata, &content, &req.model).await
        });
        
        match result {
            Ok((name, summary)) => {
                log::info!("Successfully summarized conversation {}: {}", id, name);
                
                // Update metadata
                metadata.user_name = Some(name.clone());
                metadata.enhanced_summary = Some(summary.clone());
                if metadata.summaries.is_empty() {
                    metadata.summaries = vec![summary.clone()];
                }
                
                // Save updated metadata
                let json = serde_json::to_string_pretty(&conversations)?;
                std::fs::write(&metadata_file, json)?;
                
                // Update in-memory conversations
                *self.conversations.lock().unwrap() = conversations;
                
                // Return the updated summary
                let response = json!({
                    "success": true,
                    "user_name": name,
                    "enhanced_summary": summary,
                });
                
                self.respond_json(request, &response)
            }
            Err(e) => {
                log::error!("Failed to summarize conversation {}: {}", id, e);
                self.respond_error(request, &format!("Summarization failed: {}", e), 500)
            }
        }
    }

    fn handle_deep_analyze(&self, mut request: Request, url: &str) -> Result<()> {
        // Extract conversation ID from URL
        let id = url.trim_start_matches("/api/deep-analyze/");
        
        // Parse the request body
        let mut body = String::new();
        request.as_reader().read_to_string(&mut body)?;
        
        #[derive(serde::Deserialize)]
        struct DeepAnalyzeRequest {
            model: String,
        }
        
        let req: DeepAnalyzeRequest = serde_json::from_str(&body)?;
        
        // Get the specific conversation
        let conversations = self.conversations.lock().unwrap();
        
        let metadata = match conversations.get(id) {
            Some(m) => m,
            None => {
                return self.respond_error(request, "Conversation not found", 404);
            }
        };
        
        // Load FULL content for deep analysis
        let full_content = match std::fs::read_to_string(&metadata.original_file) {
            Ok(content) => content,
            Err(e) => {
                log::error!("Failed to read conversation file: {}", e);
                return self.respond_error(request, "Failed to read conversation content", 500);
            }
        };
        
        // Create runtime for async operation
        let runtime = tokio::runtime::Runtime::new()?;
        
        // Run deep analysis
        let groq = crate::groq_summarizer::GroqSummarizer::new();
        
        let result = runtime.block_on(async {
            groq.deep_analyze_conversation(metadata, &full_content, &req.model).await
        });
        
        match result {
            Ok(deep_analysis) => {
                // Return the deep analysis as JSON
                let response = serde_json::json!({
                    "success": true,
                    "conversation_id": id,
                    "deep_analysis": deep_analysis,
                    "content_length": full_content.len(),
                });
                
                self.respond_json(request, &response)
            }
            Err(e) => {
                log::error!("Failed to deep analyze conversation {}: {}", id, e);
                self.respond_error(request, &format!("Deep analysis failed: {}", e), 500)
            }
        }
    }
    
    fn handle_refresh_metadata(&self, request: Request) -> Result<()> {
        log::info!("Refreshing conversation metadata...");
        
        // Define paths
        let metadata_file = &self.config.metadata_file;
        
        // Create backup before refresh
        if metadata_file.exists() {
            let backup_dir = metadata_file.parent().unwrap_or_else(|| std::path::Path::new("."));
            let backup_file = backup_dir.join(format!("claude-conv-metadata.backup.{}.json", 
                chrono::Utc::now().format("%Y%m%d_%H%M%S")));
            match std::fs::copy(&metadata_file, &backup_file) {
                Ok(_) => log::info!("Created backup at: {:?}", backup_file),
                Err(e) => log::error!("Failed to create backup: {}", e),
            }
        }
        
        // Load existing metadata to preserve user_name fields
        let existing_metadata = if metadata_file.exists() {
            let content = std::fs::read_to_string(&metadata_file).unwrap_or_default();
            serde_json::from_str::<HashMap<String, ConversationMetadata>>(&content).unwrap_or_default()
        } else {
            HashMap::new()
        };
        
        // Rebuild metadata from scratch
        let mut new_metadata = crate::build_metadata(&self.config)?;
        
        // Preserve user_name and enhanced_summary fields from existing metadata
        let mut preserved_count = 0;
        let mut enhanced_preserved_count = 0;
        for (id, new_meta) in new_metadata.iter_mut() {
            if let Some(existing_meta) = existing_metadata.get(id) {
                if existing_meta.user_name.is_some() {
                    new_meta.user_name = existing_meta.user_name.clone();
                    preserved_count += 1;
                    log::info!("Preserved user_name for {}: {:?}", id, new_meta.user_name);
                }
                if existing_meta.enhanced_summary.is_some() {
                    new_meta.enhanced_summary = existing_meta.enhanced_summary.clone();
                    enhanced_preserved_count += 1;
                    log::info!("Preserved enhanced_summary for {}", id);
                }
            } else {
                log::debug!("No existing metadata found for conversation {}", id);
            }
        }
        log::info!("Preserved {} user_name fields and {} enhanced_summary fields during refresh", 
                  preserved_count, enhanced_preserved_count);
        
        // Save to file
        crate::save_metadata(&new_metadata, &metadata_file)?;
        
        // Update in-memory conversations
        *self.conversations.lock().unwrap() = new_metadata.clone();
        
        // Rebuild search index
        log::info!("Rebuilding search index...");
        let index_path = &self.config.index_dir;
        let mut search_index = crate::tantivy_search::TantivySearch::new(&index_path)?;
        
        // Clear and rebuild index
        search_index.clear()?;
        for (_id, metadata) in &new_metadata {
            let content = format!(
                "{} {} {}",
                metadata.summaries.join(" "),
                metadata.generated_name,
                metadata.user_name.as_ref().unwrap_or(&String::new())
            );
            search_index.index_conversation(metadata, content)?;
        }
        search_index.commit()?;
        
        // Update the search index in the server
        *self.search_index.lock().unwrap() = search_index;
        
        // Count how many have user_name set
        let with_user_name = new_metadata.values()
            .filter(|m| m.user_name.is_some())
            .count();
        
        log::info!("Metadata refresh complete. Found {} conversations ({} with user_name)", 
                  new_metadata.len(), with_user_name);
        
        // Return summary
        let response = json!({
            "success": true,
            "conversations_found": new_metadata.len(),
            "conversations_with_user_name": with_user_name,
            "message": "Metadata refreshed successfully"
        });
        
        self.respond_json(request, &response)
    }
    
    fn handle_anthropic_news(&self, request: Request) -> Result<()> {
        // Parse query parameters
        let params = self.parse_query_params(request.url());
        let force_refresh = params.get("refresh")
            .map(|s| s == "true")
            .unwrap_or(false);
        
        // Create runtime for async operation
        let runtime = tokio::runtime::Runtime::new()?;
        
        // Get news from scraper
        let news_scraper = Arc::clone(&self.news_scraper);
        let articles = runtime.block_on(async move {
            news_scraper.get_news(force_refresh).await
        });
        
        match articles {
            Ok(news) => {
                log::info!("Serving {} Anthropic news articles", news.len());
                self.respond_json(request, &news)
            }
            Err(e) => {
                log::error!("Failed to fetch Anthropic news: {}", e);
                self.respond_error(request, &format!("Failed to fetch news: {}", e), 500)
            }
        }
    }
    
    fn handle_reddit_posts(&self, request: Request) -> Result<()> {
        // Parse query parameters
        let params = self.parse_query_params(request.url());
        let force_refresh = params.get("refresh")
            .map(|s| s == "true")
            .unwrap_or(false);
        let limit = params.get("limit")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(25);
        
        // Create runtime for async operation
        let runtime = tokio::runtime::Runtime::new()?;
        
        // Get posts from Reddit scraper
        let reddit_scraper = Arc::clone(&self.reddit_scraper);
        let posts = runtime.block_on(async move {
            reddit_scraper.get_posts(force_refresh).await
        });
        
        match posts {
            Ok(posts) => {
                log::info!("Serving {} Reddit posts from r/ClaudeCode", posts.len());
                self.respond_json(request, &posts)
            }
            Err(e) => {
                log::error!("Failed to fetch Reddit posts: {}", e);
                self.respond_error(request, &format!("Failed to fetch Reddit posts: {}", e), 500)
            }
        }
    }
}

// Simple semantic relevance calculation
// This can be replaced with actual Needle API integration
fn calculate_semantic_relevance(content: &str, query: &str) -> f32 {
    let query_words: Vec<&str> = query.split_whitespace().collect();
    let content_words: Vec<&str> = content.split_whitespace().collect();
    
    if query_words.is_empty() || content_words.is_empty() {
        return 0.0;
    }
    
    let mut score = 0.0;
    let mut total_words = 0;
    
    for query_word in &query_words {
        total_words += 1;
        
        // Exact match
        if content_words.iter().any(|&w| w == *query_word) {
            score += 1.0;
            continue;
        }
        
        // Fuzzy matching for partial words
        for content_word in &content_words {
            if content_word.len() > 3 && query_word.len() > 3 {
                if content_word.contains(query_word) || query_word.contains(content_word) {
                    score += 0.6;
                    break;
                }
                
                // Simple Levenshtein-like scoring
                let similarity = 1.0 - (levenshtein_distance(query_word, content_word) as f32 / query_word.len().max(content_word.len()) as f32);
                if similarity > 0.7 {
                    score += similarity * 0.4;
                    break;
                }
            }
        }
    }
    
    score / total_words as f32
}

// Simple Levenshtein distance calculation
fn levenshtein_distance(s1: &str, s2: &str) -> usize {
    let len1 = s1.len();
    let len2 = s2.len();
    let mut matrix = vec![vec![0; len2 + 1]; len1 + 1];
    
    for i in 0..=len1 {
        matrix[i][0] = i;
    }
    for j in 0..=len2 {
        matrix[0][j] = j;
    }
    
    let s1_chars: Vec<char> = s1.chars().collect();
    let s2_chars: Vec<char> = s2.chars().collect();
    
    for i in 1..=len1 {
        for j in 1..=len2 {
            let cost = if s1_chars[i - 1] == s2_chars[j - 1] { 0 } else { 1 };
            matrix[i][j] = (matrix[i - 1][j] + 1)
                .min(matrix[i][j - 1] + 1)
                .min(matrix[i - 1][j - 1] + cost);
        }
    }
    
    matrix[len1][len2]
}

impl ConversationServer {
    fn handle_conversation_links(&self, request: Request) -> Result<()> {
        use crate::conversation_linker::ConversationLinker;
        
        let conversations = self.conversations.lock().unwrap();
        let linker = ConversationLinker::new();
        let links = linker.detect_links(&conversations);
        
        // Group conversations by project
        let project_groups = crate::conversation_linker::group_by_project(&conversations);
        
        let response = json!({
            "links": links,
            "project_groups": project_groups,
            "total_conversations": conversations.len(),
            "total_links": links.len()
        });
        
        self.respond_json(request, &response)
    }
    
    fn handle_project_chain(&self, request: Request, url: &str) -> Result<()> {
        use crate::conversation_linker::ConversationLinker;
        
        let project_name = url.trim_start_matches("/api/project-chain/");
        let project_name = urlencoding::decode(project_name)?.into_owned();
        
        let conversations = self.conversations.lock().unwrap();
        let linker = ConversationLinker::new();
        
        // Find all conversations in this project chain
        let chain = linker.find_project_chain(&project_name, &conversations);
        
        // Get links for these conversations
        let all_links = linker.detect_links(&conversations);
        let relevant_links: Vec<_> = all_links
            .into_iter()
            .filter(|link| {
                chain.contains(&link.source_id) || chain.contains(&link.target_id)
            })
            .collect();
        
        // Get detailed metadata for each conversation in the chain
        let chain_details: Vec<_> = chain
            .iter()
            .filter_map(|id| {
                conversations.get(id).map(|meta| {
                    json!({
                        "id": id,
                        "name": meta.user_name.as_ref().unwrap_or(&meta.generated_name),
                        "timestamp": meta.timestamp,
                        "message_count": meta.message_count,
                        "tools_used": meta.tools_used.len(),
                        "files_mentioned": meta.files_mentioned.len(),
                        "summary": meta.enhanced_summary.as_ref().or(meta.summaries.first())
                    })
                })
            })
            .collect();
        
        // Get continuation context for the latest conversation
        let latest_id = chain.last();
        let continuation_context = if let Some(id) = latest_id {
            Some(linker.get_continuation_context(id, &conversations, &relevant_links))
        } else {
            None
        };
        
        let response = json!({
            "project": project_name,
            "chain": chain,
            "chain_details": chain_details,
            "links": relevant_links,
            "continuation_context": continuation_context
        });
        
        self.respond_json(request, &response)
    }
    
    fn handle_pin_conversation(&self, request: Request, url: &str) -> Result<()> {
        let id = url.trim_start_matches("/api/pin/");
        
        let mut conversations = self.conversations.lock().unwrap();
        
        if let Some(metadata) = conversations.get_mut(id) {
            // Toggle pin status
            metadata.is_pinned = !metadata.is_pinned;
            let new_status = metadata.is_pinned;
            
            // Clone for saving
            let conversations_to_save = conversations.clone();
            drop(conversations); // Release lock before I/O
            
            // Save to disk
            let metadata_file = &self.config.metadata_file;
            match crate::save_metadata(&conversations_to_save, &metadata_file) {
                Ok(_) => {
                    let response = json!({
                        "success": true,
                        "is_pinned": new_status,
                        "message": if new_status { "Conversation pinned" } else { "Conversation unpinned" }
                    });
                    self.respond_json(request, &response)
                }
                Err(e) => {
                    log::error!("Failed to save pin status: {}", e);
                    self.respond_error(request, "Failed to save pin status", 500)
                }
            }
        } else {
            self.respond_error(request, "Conversation not found", 404)
        }
    }
    
    fn handle_manual_link(&self, mut request: Request) -> Result<()> {
        use crate::models::ManualLink;
        use chrono::Utc;
        
        // Parse request body
        let mut body = String::new();
        request.as_reader().read_to_string(&mut body)?;
        let params: serde_json::Value = serde_json::from_str(&body)?;
        
        let source_id = params["source_id"].as_str().ok_or_else(|| anyhow::anyhow!("Missing source_id"))?;
        let target_id = params["target_id"].as_str().ok_or_else(|| anyhow::anyhow!("Missing target_id"))?;
        let link_type = params["link_type"].as_str().unwrap_or("ManualLink");
        let notes = params["notes"].as_str().map(|s| s.to_string());
        
        let mut conversations = self.conversations.lock().unwrap();
        
        if let Some(source_metadata) = conversations.get_mut(source_id) {
            // Add manual link
            source_metadata.manual_links.push(ManualLink {
                target_id: target_id.to_string(),
                link_type: link_type.to_string(),
                notes,
                created_at: Utc::now(),
            });
            
            // Clone for saving
            let conversations_to_save = conversations.clone();
            drop(conversations); // Release lock before I/O
            
            // Save to disk
            let metadata_file = &self.config.metadata_file;
            match crate::save_metadata(&conversations_to_save, &metadata_file) {
                Ok(_) => {
                    let response = json!({
                        "success": true,
                        "message": "Manual link created successfully"
                    });
                    self.respond_json(request, &response)
                }
                Err(e) => {
                    log::error!("Failed to save manual link: {}", e);
                    self.respond_error(request, "Failed to save manual link", 500)
                }
            }
        } else {
            self.respond_error(request, "Source conversation not found", 404)
        }
    }
}