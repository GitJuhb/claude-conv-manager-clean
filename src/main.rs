pub mod models;
pub mod parser;
pub mod pattern_detector;
pub mod project_detector;
pub mod namer;
pub mod haiku_namer;
pub mod groq_summarizer;
pub mod analytics;
pub mod anthropic_news;
pub mod reddit_scraper;
pub mod config_generator;
pub mod simple_search;
pub mod tantivy_search;
pub mod simple_server;
pub mod conversation_linker;
pub mod config;

use anyhow::Result;
use clap::{Parser as ClapParser, Subcommand};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use walkdir::WalkDir;

// use crate::simple_search::SimpleSearch;
use crate::tantivy_search::TantivySearch;
use crate::namer::ConversationNamer;
use crate::parser::ConversationParser;
use crate::project_detector::ProjectDetector;
use crate::simple_server::ConversationServer;
use crate::config::Config;

#[derive(ClapParser)]
#[command(name = "claude-conv")]
#[command(about = "Claude Conversation Manager - Organize and search your Claude conversations")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the web server (default)
    Serve {
        /// Port to listen on
        #[arg(short, long, default_value = "8080")]
        port: u16,
    },
    /// Index all conversations
    Index {
        /// Force reindex even if already indexed
        #[arg(short, long)]
        force: bool,
    },
    /// Search conversations
    Search {
        /// Search query
        query: String,
        /// Limit number of results
        #[arg(short, long, default_value = "10")]
        limit: usize,
    },
    /// Show statistics
    Stats,
    /// Resume a conversation in ghostty terminal
    Resume {
        /// Conversation ID to resume
        conversation_id: String,
    },
    /// Batch summarize all conversations
    Summarize {
        /// Groq model to use
        #[arg(short, long, default_value = "mixtral-8x7b-32768")]
        model: String,
        /// Use Anthropic Haiku as fallback
        #[arg(short = 'f', long)]
        haiku_fallback: bool,
        /// Force re-summarize even if already has summary
        #[arg(short = 'r', long)]
        force: bool,
    },
}

fn main() -> Result<()> {
    env_logger::init();

    let cli = Cli::parse();
    let config = Config::load()?;

    match cli.command {
        None | Some(Commands::Serve { .. }) => {
            let port = if let Some(Commands::Serve { port }) = cli.command {
                port
            } else {
                config.server_port
            };

            // Load or build conversation metadata
            let conversations = load_or_build_metadata(&config)?;
            
            // Build Tantivy search index
            log::info!("Initializing search index...");
            let index_path = &config.index_dir;
            let mut search_index = TantivySearch::new(&index_path)?;
            
            // Index all conversations if index is empty
            if !index_path.join("meta.json").exists() {
                log::info!("Building search index for {} conversations...", conversations.len());
                for (_id, metadata) in &conversations {
                    // Build content from summaries
                    let content = format!(
                        "{} {} {}",
                        metadata.summaries.join(" "),
                        metadata.generated_name,
                        metadata.user_name.as_ref().unwrap_or(&String::new())
                    );
                    search_index.index_conversation(metadata, content)?;
                }
                search_index.commit()?;
                log::info!("Search index built successfully");
            }
            
            let conversations = Arc::new(Mutex::new(conversations));
            let search_index = Arc::new(Mutex::new(search_index));

            // Start server
            let static_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let server = ConversationServer::new(port, static_dir, config, conversations, search_index);
            server.start()?;
        }
        Some(Commands::Index { force: _ }) => {
            log::info!("Building conversation metadata...");
            let conversations = build_metadata(&config)?;
            save_metadata(&conversations, &config.metadata_file)?;
            log::info!("Indexed {} conversations", conversations.len());
        }
        Some(Commands::Search { query, limit }) => {
            let conversations = load_or_build_metadata(&config)?;
            
            // Use Tantivy search
            let index_path = &config.index_dir;
            let mut search = TantivySearch::new(&index_path)?;
            
            // Index all conversations if index is empty
            if !index_path.join("meta.json").exists() {
                log::info!("Building Tantivy search index...");
                for (_id, metadata) in &conversations {
                    // Build content from summaries
                    let content = format!(
                        "{} {} {}",
                        metadata.summaries.join(" "),
                        metadata.generated_name,
                        metadata.user_name.as_ref().unwrap_or(&String::new())
                    );
                    search.index_conversation(metadata, content)?;
                }
                search.commit()?;
                log::info!("Search index built successfully");
            }
            
            let results = search.search(&query, limit, None)?;
            
            for (id, score, snippet) in results {
                println!("ID: {} (score: {:.2})", id, score);
                println!("  {}", snippet);
                println!();
            }
        }
        Some(Commands::Stats) => {
            let conversations = load_or_build_metadata(&config)?;
            
            println!("Total conversations: {}", conversations.len());
            
            let mut projects: HashMap<String, usize> = HashMap::new();
            let mut categories: HashMap<String, usize> = HashMap::new();
            
            for (_, meta) in &conversations {
                *projects.entry(meta.project.name.clone()).or_insert(0) += 1;
                *categories.entry(format!("{:?}", meta.category)).or_insert(0) += 1;
            }
            
            println!("\nProjects:");
            let mut projects: Vec<_> = projects.into_iter().collect();
            projects.sort_by(|a, b| b.1.cmp(&a.1));
            for (name, count) in projects {
                println!("  {}: {}", name, count);
            }
            
            println!("\nCategories:");
            let mut categories: Vec<_> = categories.into_iter().collect();
            categories.sort_by(|a, b| b.1.cmp(&a.1));
            for (name, count) in categories {
                println!("  {}: {}", name, count);
            }
        }
        Some(Commands::Resume { conversation_id }) => {
            let conversations = load_or_build_metadata(&config)?;
            
            if let Some(metadata) = conversations.get(&conversation_id) {
                // Build the claude command with just the session ID
                let mut command = std::process::Command::new("claude");
                command.args(&["--dangerously-skip-permissions", "--resume", &conversation_id]);
                
                println!("Resuming conversation: {}", metadata.user_name.as_ref().unwrap_or(&metadata.generated_name));
                println!("Running: claude --dangerously-skip-permissions --resume \"{}\"", conversation_id);
                
                // Execute in ghostty terminal
                let mut ghostty_command = std::process::Command::new("ghostty");
                ghostty_command.args(&[
                    "-e",
                    &format!("claude --dangerously-skip-permissions --resume \"{}\"", conversation_id)
                ]);
                
                ghostty_command.spawn()?;
            } else {
                eprintln!("Conversation not found: {}", conversation_id);
                std::process::exit(1);
            }
        }
        Some(Commands::Summarize { model, haiku_fallback, force }) => {
            log::info!("Loading conversations for batch summarization...");
            let mut conversations = load_or_build_metadata(&config)?;
            
            // Load full content for all conversations
            log::info!("Loading conversation content...");
            let mut content_map = std::collections::HashMap::new();
            for (id, metadata) in &conversations {
                if let Ok(content) = std::fs::read_to_string(&metadata.original_file) {
                    // Get first few messages as preview
                    let lines: Vec<&str> = content.lines().take(50).collect();
                    let preview = lines.join("\n");
                    content_map.insert(id.clone(), preview);
                }
            }
            
            // Filter conversations that need summarization
            let needs_summary = if force {
                conversations.len()
            } else {
                conversations.iter()
                    .filter(|(_, m)| m.enhanced_summary.is_none() || m.user_name.is_none())
                    .count()
            };
            
            println!("Found {} conversations needing summarization", needs_summary);
            println!("Using Groq model: {}", model);
            println!("Haiku fallback: {}", haiku_fallback);
            println!();
            println!("Available Groq models:");
            for m in groq_summarizer::GROQ_MODELS {
                println!("  - {}", m);
            }
            println!();
            
            // Create runtime for async operation
            let runtime = tokio::runtime::Runtime::new()?;
            
            println!("Starting async batch summarization...");
            
            // Run batch summarization
            let result = runtime.block_on(async {
                groq_summarizer::batch_summarize_conversations(
                    &mut conversations,
                    &content_map,
                    &model,
                    haiku_fallback,
                    force,
                ).await
            });
            
            match result {
                Ok(_) => println!("Batch summarization completed successfully!"),
                Err(e) => {
                    eprintln!("Batch summarization failed: {}", e);
                    return Err(e);
                }
            }
            
            // Save updated metadata
            save_metadata(&conversations, &config.metadata_file)?;
            println!("Metadata saved successfully!");
        }
    }

    Ok(())
}

fn load_or_build_metadata(
    config: &Config,
) -> Result<HashMap<String, models::ConversationMetadata>> {
    if config.metadata_file.exists() {
        log::info!("Loading metadata from cache...");
        let content = std::fs::read_to_string(&config.metadata_file)?;
        let metadata: HashMap<String, models::ConversationMetadata> = serde_json::from_str(&content)?;
        Ok(metadata)
    } else {
        log::info!("Building metadata for the first time...");
        let metadata = build_metadata(config)?;
        save_metadata(&metadata, &config.metadata_file)?;
        Ok(metadata)
    }
}

fn build_metadata(
    config: &Config,
) -> Result<HashMap<String, models::ConversationMetadata>> {
    let parser = ConversationParser::new();
    let project_detector = ProjectDetector::new();
    let namer = ConversationNamer::new();
    let mut conversations = HashMap::new();

    // Enhanced conversation discovery
    let search_paths = config.discover_conversation_dirs();
    log::info!("Found {} conversation paths to search", search_paths.len());
    
    let mut total_files = 0;
    let mut processed = 0;
    
    // Count total files first
    for search_path in &search_paths {
        for _ in WalkDir::new(&search_path)
            .max_depth(5)  // Limit search depth
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| is_valid_conversation_file(e.path()))
        {
            total_files += 1;
        }
    }
    
    log::info!("Found {} conversation files to process", total_files);

    for search_path in search_paths {
        log::info!("Searching in: {:?}", search_path);
        
        for entry in WalkDir::new(&search_path)
            .max_depth(5)  // Limit search depth
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| is_valid_conversation_file(e.path()))
        {
            let path = entry.path();
            processed += 1;
            log::info!("Processing ({}/{}): {:?}", processed, total_files, path);

        match parser.parse_conversation_file(path) {
            Ok(entries) => {
                if let Ok(mut metadata) = parser.extract_metadata(&entries, path) {
                    // Detect project
                    metadata.project = project_detector.detect_project(&metadata);
                    
                    // Generate smart name
                    metadata.generated_name = namer.generate_name(&entries, &metadata);
                    
                    // Try to generate AI-powered name if API key exists
                    let api_key = std::env::var("ANTHROPIC_API_KEY").unwrap_or_default();
                    if !api_key.is_empty() && metadata.user_name.is_none() {
                        log::info!("Generating AI name for conversation {}", metadata.id);
                        let runtime = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .unwrap();
                        
                        // Get first 1000 chars of conversation for context
                        let content_preview = entries.iter()
                            .filter_map(|e| e.message.as_ref())
                            .filter_map(|m| match &m.content {
                                models::MessageContent::Text(t) => Some(t.clone()),
                                models::MessageContent::Array(items) => {
                                    items.iter()
                                        .filter_map(|i| i.text.clone())
                                        .next()
                                }
                            })
                            .take(5)
                            .collect::<Vec<_>>()
                            .join(" ")
                            .chars()
                            .take(1000)
                            .collect::<String>();
                        
                        let ai_name = runtime.block_on(async {
                            let haiku_namer = crate::haiku_namer::HaikuNamer::new();
                            haiku_namer.generate_name(&metadata, &content_preview).await
                        });
                        
                        match ai_name {
                            Ok(new_name) => {
                                log::info!("Generated AI name for {}: {}", metadata.id, new_name);
                                metadata.generated_name = new_name;
                            }
                            Err(e) => {
                                log::warn!("Failed to generate AI name for {}: {}", metadata.id, e);
                            }
                        }
                    } else if api_key.is_empty() && processed == 1 {
                        log::warn!("ANTHROPIC_API_KEY not set - using default naming for all conversations");
                    }
                    
                    conversations.insert(metadata.id.clone(), metadata);
                }
            }
            Err(e) => {
                log::error!("Failed to parse {:?}: {}", path, e);
            }
        }
        }
    }

    Ok(conversations)
}

// Enhanced conversation discovery functions
fn discover_conversation_paths(base_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    
    // Add the base directory
    if base_dir.exists() {
        paths.push(base_dir.to_path_buf());
    }
    
    // Look for additional Claude conversation directories
    let home_dir = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .to_string_lossy()
        .to_string();
    let potential_paths = vec![
        format!("{}/.claude/projects", home_dir),
        format!("{}/.claude/conversations", home_dir),
        format!("{}/.claude/sessions", home_dir),
        format!("{}/Documents/claude-conversations", home_dir),
        // Removed Downloads - too many files to scan
    ];
    
    // Add GitJuhb project directories
    let gitjuhb_dir = PathBuf::from(&format!("{}/GitJuhb/GitJuhb", home_dir));
    if gitjuhb_dir.exists() {
        log::info!("Scanning GitJuhb directory for Claude projects...");
        // Look for .claude directories in each GitJuhb project
        if let Ok(entries) = std::fs::read_dir(&gitjuhb_dir) {
            for entry in entries {
                if let Ok(entry) = entry {
                    let project_path = entry.path();
                    if project_path.is_dir() {
                        let claude_dir = project_path.join(".claude");
                        if claude_dir.exists() && claude_dir.is_dir() {
                            log::info!("Found Claude directory in project: {:?}", project_path.file_name());
                            paths.push(claude_dir);
                        }
                    }
                }
            }
        }
    }
    
    for path_str in potential_paths {
        let path = PathBuf::from(path_str);
        if path.exists() && path.is_dir() {
            // Check if this directory contains JSONL files
            if has_conversation_files(&path) {
                paths.push(path);
            }
        }
    }
    
    // Remove duplicates
    paths.sort();
    paths.dedup();
    
    Ok(paths)
}

fn has_conversation_files(dir: &Path) -> bool {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if is_valid_conversation_file(&entry.path()) {
                return true;
            }
        }
    }
    false
}

fn is_valid_conversation_file(path: &Path) -> bool {
    // Check file extension
    if !path.extension().map_or(false, |ext| ext == "jsonl") {
        return false;
    }
    
    // Check file size (ignore empty files and very small files)
    if let Ok(metadata) = std::fs::metadata(path) {
        if metadata.len() < 50 {
            return false;
        }
    }
    
    // Check if file contains conversation-like content
    if let Ok(content) = std::fs::read_to_string(path) {
        let first_few_lines = content.lines().take(3).collect::<Vec<_>>().join("");
        
        // Look for conversation indicators
        if first_few_lines.contains("\"role\":") || 
           first_few_lines.contains("\"message\":") ||
           first_few_lines.contains("\"timestamp\":") ||
           first_few_lines.contains("\"uuid\":") {
            return true;
        }
    }
    
    false
}

fn save_metadata(
    metadata: &HashMap<String, models::ConversationMetadata>,
    metadata_file: &Path,
) -> Result<()> {
    // Create backup before overwriting if file exists and has summaries
    if metadata_file.exists() {
        // Check if existing file has summaries
        if let Ok(existing_json) = std::fs::read_to_string(metadata_file) {
            if let Ok(existing_metadata) = serde_json::from_str::<HashMap<String, models::ConversationMetadata>>(&existing_json) {
                let has_summaries = existing_metadata.values().any(|m| m.enhanced_summary.is_some());
                if has_summaries {
                    // Create timestamped backup
                    let backup_path = metadata_file.with_extension(format!("backup.{}", chrono::Utc::now().timestamp()));
                    if let Err(e) = std::fs::copy(metadata_file, &backup_path) {
                        log::warn!("Failed to create backup: {}", e);
                    } else {
                        log::info!("Created backup at {:?}", backup_path);
                        
                        // Keep only the 3 most recent backups
                        if let Some(parent) = metadata_file.parent() {
                            let mut backups: Vec<_> = std::fs::read_dir(parent)?
                                .filter_map(|entry| entry.ok())
                                .filter(|entry| {
                                    entry.file_name().to_string_lossy().contains(".backup.")
                                })
                                .collect();
                            
                            if backups.len() > 3 {
                                backups.sort_by_key(|e| e.metadata().ok().and_then(|m| m.modified().ok()));
                                // Remove oldest backups
                                for old_backup in backups.iter().take(backups.len() - 3) {
                                    let _ = std::fs::remove_file(old_backup.path());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    
    let json = serde_json::to_string_pretty(metadata)?;
    std::fs::write(metadata_file, json)?;
    Ok(())
}
