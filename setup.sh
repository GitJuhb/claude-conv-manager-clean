#!/bin/bash

# Claude Conversation Manager Setup Script
# Automatically detects Claude conversation directories and sets up the tool

set -e

echo "🚀 Claude Conversation Manager Setup"
echo "======================================"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Function to print colored output
info() {
    echo -e "${BLUE}ℹ️  $1${NC}"
}

success() {
    echo -e "${GREEN}✅ $1${NC}"
}

warning() {
    echo -e "${YELLOW}⚠️  $1${NC}"
}

error() {
    echo -e "${RED}❌ $1${NC}"
}

# Check if Rust is installed
check_rust() {
    if ! command -v cargo &> /dev/null; then
        error "Rust is not installed. Please install Rust from https://rustup.rs/"
        exit 1
    fi
    success "Rust is installed: $(rustc --version)"
}

# Detect Claude conversation directories
detect_claude_dirs() {
    info "Detecting Claude conversation directories..."
    
    CLAUDE_DIRS=()
    
    # Common locations
    if [ -d "$HOME/.claude/projects" ]; then
        CLAUDE_DIRS+=("$HOME/.claude/projects")
    fi
    
    if [ -d "$HOME/.claude/conversations" ]; then
        CLAUDE_DIRS+=("$HOME/.claude/conversations")
    fi
    
    if [ -d "$HOME/.claude-instance-2/projects" ]; then
        CLAUDE_DIRS+=("$HOME/.claude-instance-2/projects")
    fi
    
    # Look for project-specific Claude directories
    find "$HOME" -maxdepth 3 -name ".claude" -type d 2>/dev/null | while read -r dir; do
        if [ -d "$dir" ] && [ "$(ls -A "$dir" 2>/dev/null)" ]; then
            CLAUDE_DIRS+=("$dir")
        fi
    done
    
    if [ ${#CLAUDE_DIRS[@]} -eq 0 ]; then
        warning "No Claude conversation directories found."
        warning "You may need to manually configure the conversation directory."
        return 1
    fi
    
    success "Found ${#CLAUDE_DIRS[@]} Claude conversation directories:"
    for dir in "${CLAUDE_DIRS[@]}"; do
        echo "  📁 $dir"
    done
    
    # Use the first directory as default
    echo "${CLAUDE_DIRS[0]}"
}

# Create configuration files
create_config() {
    local claude_dir="$1"
    
    info "Creating configuration files..."
    
    # Create .env file
    cat > .env << EOF
# Claude Conversation Manager Configuration
# Customize these paths for your system

# Directory containing Claude conversations (JSONL files)
CLAUDE_CONV_DIR=$claude_dir

# File to store conversation metadata cache
CLAUDE_METADATA_FILE=$HOME/.claude-conv-metadata.json

# Directory for Tantivy search index
CLAUDE_INDEX_DIR=$HOME/.claude-conv-tantivy-index

# Port for the web server (default: 8080)
CLAUDE_SERVER_PORT=8080

# API Keys (optional - for enhanced features)
# ANTHROPIC_API_KEY=your_anthropic_key_here
# GROQ_API_KEY=your_groq_key_here

# Enable terminal integration for conversation resumption (default: true)
CLAUDE_ENABLE_TERMINAL=true
EOF
    
    success "Created .env configuration file"
    
    # Create config.toml
    cat > config.toml << EOF
# Claude Conversation Manager Configuration
# TOML format configuration file

conversations_dir = "$claude_dir"
metadata_file = "$HOME/.claude-conv-metadata.json"
index_dir = "$HOME/.claude-conv-tantivy-index"
server_port = 8080
enable_terminal_integration = true

# Additional search paths for conversations
additional_search_paths = [
    "~/.claude/conversations/",
    "~/*/claude/",
    "~/*/.claude/"
]

# API keys can also be set here (or use .env file)
# anthropic_api_key = "your_key_here"
# groq_api_key = "your_key_here"
EOF
    
    success "Created config.toml configuration file"
}

# Build the project
build_project() {
    info "Building Claude Conversation Manager..."
    
    if cargo build --release; then
        success "Build completed successfully!"
        echo ""
        echo "📍 Binary location: ./target/release/claude-conv-manager"
    else
        error "Build failed. Please check the error messages above."
        exit 1
    fi
}

# Setup API keys (optional)
setup_api_keys() {
    echo ""
    echo "🔑 API Key Setup (Optional)"
    echo "=========================="
    echo "For enhanced features, you can configure API keys:"
    echo ""
    echo "1. Anthropic API Key - For AI-powered conversation naming"
    echo "2. Groq API Key - For batch conversation summarization"
    echo ""
    
    read -p "Would you like to set up API keys now? (y/N): " setup_keys
    
    if [[ $setup_keys =~ ^[Yy]$ ]]; then
        echo ""
        read -p "Enter your Anthropic API key (or press Enter to skip): " anthropic_key
        if [ -n "$anthropic_key" ]; then
            sed -i.bak "s/# ANTHROPIC_API_KEY=your_anthropic_key_here/ANTHROPIC_API_KEY=$anthropic_key/" .env
            success "Anthropic API key configured"
        fi
        
        read -p "Enter your Groq API key (or press Enter to skip): " groq_key
        if [ -n "$groq_key" ]; then
            sed -i.bak "s/# GROQ_API_KEY=your_groq_key_here/GROQ_API_KEY=$groq_key/" .env
            success "Groq API key configured"
        fi
        
        # Clean up backup file
        rm -f .env.bak
    fi
}

# Create desktop entry (Linux only)
create_desktop_entry() {
    if [ "$OSTYPE" == "linux-gnu" ] && command -v desktop-file-validate &> /dev/null; then
        info "Creating desktop entry..."
        
        mkdir -p "$HOME/.local/share/applications"
        
        cat > "$HOME/.local/share/applications/claude-conv-manager.desktop" << EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Claude Conversation Manager
Comment=Manage and search Claude conversations
Exec=$(pwd)/target/release/claude-conv-manager serve
Icon=applications-office
Terminal=false
Categories=Development;Office;
EOF
        
        if desktop-file-validate "$HOME/.local/share/applications/claude-conv-manager.desktop"; then
            success "Desktop entry created"
        fi
    fi
}

# Print usage instructions
print_usage() {
    echo ""
    echo "🎉 Setup Complete!"
    echo "=================="
    echo ""
    echo "You can now use Claude Conversation Manager with the following commands:"
    echo ""
    echo "📊 Index conversations:"
    echo "  ./target/release/claude-conv-manager index"
    echo ""
    echo "🚀 Start web server:"
    echo "  ./target/release/claude-conv-manager serve"
    echo ""
    echo "🔍 Search conversations:"
    echo "  ./target/release/claude-conv-manager search \"your query\""
    echo ""
    echo "📈 View statistics:"
    echo "  ./target/release/claude-conv-manager stats"
    echo ""
    echo "🌐 Web interface will be available at: http://localhost:8080"
    echo ""
    echo "📝 Configuration files:"
    echo "  - .env (environment variables)"
    echo "  - config.toml (TOML configuration)"
    echo ""
    echo "For more options, run: ./target/release/claude-conv-manager --help"
}

# Main setup flow
main() {
    echo ""
    info "Starting setup process..."
    
    # Check prerequisites
    check_rust
    
    # Detect Claude directories
    if claude_dir=$(detect_claude_dirs); then
        create_config "$claude_dir"
    else
        warning "Using default configuration. You may need to edit .env or config.toml"
        create_config "$HOME/.claude/projects"
    fi
    
    # Build the project
    build_project
    
    # Optional API key setup
    setup_api_keys
    
    # Create desktop entry on Linux
    create_desktop_entry
    
    # Print usage instructions
    print_usage
}

# Run main function
main