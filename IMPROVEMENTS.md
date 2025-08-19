# Claude Conversation Manager - Improvements

## Completed Improvements

### 1. Fixed Scrolling Issue ✓
- Added proper height calculation to `.conversation-viewer` to ensure content scrolls correctly
- Set height to `calc(100vh - var(--header-height) - var(--nav-height))`

### 2. Added Message Count and Cost Information ✓
- Updated data models to include:
  - `message_count`: Total number of messages in the conversation
  - `total_cost`: Object containing `input_tokens`, `output_tokens`, `total_cost_usd`, and `model`
- Display message count and cost in:
  - Conversation list items
  - Detailed conversation viewer
- Added styled badges for better visibility

### 3. Added --resume Functionality ✓
- New CLI command: `claude-conv resume <conversation_id>`
- Opens the conversation in ghostty terminal with:
  ```bash
  claude --dangerously-skip-permissions --resume <jsonl_path>
  ```
- Added "Resume in Terminal" button in the web UI
- Shows success notification when launching terminal

### 4. Fixed Summaries Not Being Populated ✓
- Corrected parser to look for entries with `type: "summary"`
- Summaries are now properly extracted from JSONL files
- Display summaries in conversation preview and detailed view

### 5. Integrated Claude Haiku for Better Conversation Naming ✓
- Created `haiku_namer` module for AI-powered conversation naming
- Uses Claude 3 Haiku model for cost-effective name generation
- Considers:
  - Project context
  - Category
  - Tools used
  - Content preview
- Requires `ANTHROPIC_API_KEY` environment variable
- Falls back to default naming if API is unavailable

### 6. Improved Search Functionality ✓
- Added Tantivy full-text search engine integration
- Created `tantivy_search` module with:
  - Indexed fields: title, content, project, category, tools, files
  - Support for project filtering
  - Relevance-based scoring
  - Snippet extraction
- Maintains backward compatibility with simple search

## Usage

### Web Interface
```bash
# Start the web server (default port 8080)
cargo run

# Or specify a custom port
cargo run -- serve --port 3000
```

### CLI Commands
```bash
# Index conversations
cargo run -- index

# Search conversations
cargo run -- search "query text" --limit 20

# Show statistics
cargo run -- stats

# Resume a conversation in terminal
cargo run -- resume <conversation_id>
```

### Environment Variables
- `ANTHROPIC_API_KEY`: Required for Haiku-powered conversation naming

## Technical Details

### New Dependencies
- `tantivy = "0.22"` - Full-text search engine
- `tokio = { version = "1", features = ["rt", "time"] }` - Async runtime
- `reqwest = { version = "0.11", features = ["json", "rustls-tls"] }` - HTTP client

### Cost Calculation
Currently displays placeholder costs (0.0). To implement actual cost calculation:
1. Parse model information from conversation entries
2. Count input/output tokens from message content
3. Apply model-specific pricing rates

### Search Index Location
Tantivy index is stored at `~/.claude-conv-index/`