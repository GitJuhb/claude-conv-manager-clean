# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Claude Conversation Manager is a Rust-based tool for intelligently managing, analyzing, and enhancing Claude conversations. It provides comprehensive conversation management with advanced analytics, configuration generation, and real-time search capabilities.

## Development Commands

### Building and Running
- `cargo build --release` - Build optimized release binary
- `cargo run -- serve` - Run development server (port 8080)
- `cargo run -- serve --port 3000` - Run server on custom port
- `cargo run -- index` - Index conversations for the first time
- `cargo run -- index --force` - Force reindex all conversations
- `cargo run -- search "query" --limit 20` - Search conversations via CLI
- `cargo run -- stats` - Show conversation statistics
- `cargo run -- resume CONVERSATION_ID` - Resume conversation in ghostty terminal

### Production Commands
- `./target/release/claude-conv-manager serve` - Start production server
- `./target/release/claude-conv-manager index` - Index conversations
- `./target/release/claude-conv-manager summarize --model mixtral-8x7b-32768` - Batch summarize conversations

### Testing and Quality
- `cargo test` - Run all tests
- `cargo clippy` - Run linter
- `cargo fmt` - Format code

### API Key Management
- `./setup-api-key.sh` - Set up Anthropic API key for AI naming
- `./test_groq_key.sh` - Test Groq API for summarization
- `./test_haiku.sh` - Test Haiku integration for conversation naming

## Architecture Overview

### Core Components

#### Backend (Rust)
- **Parser** (`parser.rs`) - Enhanced JSONL parser with command and framework detection
- **Analytics Engine** (`analytics.rs`) - Comprehensive usage statistics and cost tracking
- **Pattern Detector** (`pattern_detector.rs`) - Identifies commands, frameworks, and usage patterns
- **Project Detector** (`project_detector.rs`) - Categorizes conversations by programming languages/frameworks
- **Smart Namer** (`namer.rs`, `haiku_namer.rs`) - Generates descriptive names using multiple strategies
- **Search Engine** (`tantivy_search.rs`) - Full-text search with Tantivy indexing
- **Config Generator** (`config_generator.rs`) - Creates project-specific CLAUDE.md configurations
- **HTTP Server** (`simple_server.rs`) - RESTful API server using tiny_http

#### Data Models (`models.rs`)
- `ConversationMetadata` - Complete conversation metadata with costs, categories, and summaries
- `ConversationCost` - Token usage and cost tracking with model-specific pricing
- `Project` - Project detection with programming language and framework identification
- `ConversationCategory` - Automatic categorization (Debug, Feature, Config, Research, Other)

#### Frontend (Vanilla Stack)
- **Unified Dashboard** (`index.html`) - Single interface for conversations, analytics, and configuration
- **Real-time Updates** (`app.js`) - Live status indicators and WebSocket integration
- **Dark Theme** (`style.css`) - Modern dark-themed UI with CSS Grid/Flexbox

### Key Features

#### Conversation Management
- **Automatic Project Detection**: Identifies programming languages, frameworks (React, Vue, Django, FastAPI, Rust, Go, etc.)
- **Smart Categorization**: Automatically categorizes conversations as Debug, Feature, Config, Research, or Other
- **AI-Powered Naming**: Uses Anthropic Haiku API for descriptive conversation names
- **Cost Tracking**: Monitors API usage costs with model-specific pricing (Opus, Sonnet, Haiku)
- **Fast Search**: Tantivy-based full-text search with ranking and snippets

#### Analytics & Insights
- **Command Detection**: Tracks slash commands and custom commands used in conversations
- **Framework Pattern Detection**: Identifies technology usage patterns across conversations
- **Usage Analytics**: Visualize conversation frequency, tool usage, and cost analysis
- **Daily Activity Tracking**: Monitor Claude usage patterns over time

#### Configuration Generation
- **Automatic CLAUDE.md Generation**: Creates project-specific configuration files based on usage patterns
- **Template Suggestions**: Recommends commands and agents based on workflow analysis
- **Framework-Specific Best Practices**: Generates coding standards based on detected frameworks

## File Structure

```
claude-conv-manager/
├── src/
│   ├── main.rs              # CLI entry point and command handling
│   ├── models.rs            # Core data structures and cost models
│   ├── parser.rs            # JSONL parser with pattern detection
│   ├── pattern_detector.rs  # Command and framework detection logic
│   ├── analytics.rs         # Analytics engine with comprehensive metrics
│   ├── config_generator.rs  # CLAUDE.md generation based on patterns
│   ├── project_detector.rs  # Programming language and framework detection
│   ├── namer.rs             # Rule-based conversation naming strategies
│   ├── haiku_namer.rs       # AI-powered naming using Anthropic Haiku
│   ├── groq_summarizer.rs   # Batch summarization using Groq API
│   ├── tantivy_search.rs    # Full-text search implementation
│   ├── simple_server.rs     # HTTP server with comprehensive API endpoints
│   └── conversation_linker.rs # Related conversations detection
├── conversations/           # Web interface for conversation browsing
├── index.html              # Unified dashboard
├── app.js                  # Frontend controller with real-time updates
├── style.css               # Dark theme styling
└── Cargo.toml              # Rust dependencies
```

## API Endpoints

### Conversation Management
- `GET /api/conversations` - List all conversations with metadata
- `GET /api/conversation/:id` - Get specific conversation details
- `GET /api/search?q=query&project=name` - Search conversations
- `GET /api/semantic-search?q=query` - Enhanced semantic search
- `POST /api/rename/:id` - Rename a conversation
- `POST /api/resume/:id` - Resume conversation in ghostty terminal

### Analytics & Statistics
- `GET /api/stats` - Overall statistics (total conversations, projects, categories)
- `GET /api/usage` - Detailed usage statistics with cost analysis
- `GET /api/analytics` - Comprehensive analytics data
- `GET /api/analytics/commands` - Command usage insights and frequency
- `GET /api/analytics/project/:name` - Project-specific analytics

### Configuration & Projects
- `GET /api/projects` - List all detected projects with conversation counts
- `GET /api/config/suggest` - Get configuration suggestions based on usage patterns
- `GET /api/config/generate/:project` - Generate CLAUDE.md for specific project

## Key Algorithms

### Project Detection Strategy
1. **File Pattern Analysis**: Detects programming languages from file extensions and imports
2. **Framework Detection**: Identifies React, Vue, Angular, Django, Flask, FastAPI, Rust frameworks
3. **Tool Detection**: Recognizes build tools, testing frameworks, and development environments
4. **Conversation Content Analysis**: Analyzes commands and code snippets for technology patterns

### Cost Calculation Logic (`models.rs:46-70`)
- **Opus**: $0.015/1K input tokens, $0.075/1K output tokens
- **Sonnet**: $0.003/1K input tokens, $0.015/1K output tokens  
- **Haiku**: $0.00025/1K input tokens, $0.00125/1K output tokens
- **Cache Tokens**: Special pricing for cache creation and read operations

### Conversation Search Architecture
- **Tantivy Index**: Full-text search with BM25 ranking
- **Content Indexing**: Combines summaries, generated names, and user names
- **Real-time Updates**: Incremental indexing for new conversations
- **Snippet Generation**: Highlighted search result previews

## Configuration Files

### Dependencies (`Cargo.toml`)
- **Web Server**: `tiny_http` for lightweight HTTP serving
- **Search Engine**: `tantivy` for full-text search capabilities
- **JSON Processing**: `serde` and `serde_json` for data serialization
- **CLI Framework**: `clap` for command-line argument parsing
- **Async Runtime**: `tokio` and `reqwest` for API integrations
- **File Watching**: `notify` for real-time file system monitoring

### Environment Variables
- `ANTHROPIC_API_KEY` - Required for AI-powered conversation naming
- `GROQ_API_KEY` - Required for batch conversation summarization
- `HOME` - Used to locate Claude conversation directories

## Data Persistence

### Conversation Storage Locations
The application automatically discovers conversations in multiple locations:
- `~/.claude/projects/` - Primary Claude conversation directory
- `~/.claude/conversations/` - Alternative conversation location
- `~/*/claude/` - Project-specific Claude directories
- Individual project `.claude` directories

### Metadata Cache
- `~/.claude-conv-metadata.json` - Cached conversation metadata with automatic backup
- `~/.claude-conv-tantivy-index/` - Tantivy search index directory
- Automatic backup creation for files containing AI summaries

## Development Workflow

### Initial Setup
1. Ensure Rust is installed (latest stable)
2. Build the project: `cargo build --release`
3. Set up API keys: `./setup-api-key.sh`
4. Index conversations: `./target/release/claude-conv-manager index`

### Development Iteration
1. Make code changes
2. Test with: `cargo run -- serve`
3. Test search: `cargo run -- search "query"`
4. Run tests: `cargo test`
5. Format code: `cargo fmt`
6. Check linting: `cargo clippy`

### Performance Considerations
- **Release Mode**: Always use `cargo build --release` for production
- **Search Index**: Tantivy index is built incrementally for performance
- **Memory Usage**: Conversations are loaded into memory for fast access
- **File Watching**: Uses efficient file system notifications for real-time updates

## Integration Points

### Terminal Integration
- **Ghostty Terminal**: Automatic terminal launching for conversation resumption
- **Claude CLI**: Direct integration with `claude --resume` command
- **Session Management**: Conversation ID-based session resumption

### API Integrations
- **Anthropic Haiku**: AI-powered conversation naming
- **Groq API**: Batch conversation summarization with multiple model support
- **Reddit Scraper**: ClaudeCode community insights
- **News Integration**: Anthropic news and updates tracking

## Troubleshooting

### Common Issues
- **High CPU Usage**: Ensure using release build (`cargo build --release`)
- **Missing Conversations**: Check conversation directory paths in logs
- **Search Not Working**: Rebuild index with `cargo run -- index --force`
- **API Errors**: Verify API keys are set correctly

### Debug Commands
- `RUST_LOG=debug cargo run -- serve` - Enable debug logging
- `./test.sh` - Run integration tests
- `./verify-integration.sh` - Verify all components working