# Claude Conversation Manager Setup Script for Windows
# PowerShell version

param(
    [switch]$SkipBuild,
    [switch]$SkipApiKeys
)

# Colors for output
function Write-Info { 
    Write-Host "ℹ️  $args" -ForegroundColor Blue 
}
function Write-Success { 
    Write-Host "✅ $args" -ForegroundColor Green 
}
function Write-Warning { 
    Write-Host "⚠️  $args" -ForegroundColor Yellow 
}
function Write-Error { 
    Write-Host "❌ $args" -ForegroundColor Red 
}

Write-Host "🚀 Claude Conversation Manager Setup" -ForegroundColor Cyan
Write-Host "======================================" -ForegroundColor Cyan
Write-Host ""

# Check if Rust is installed
function Test-Rust {
    Write-Info "Checking Rust installation..."
    
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Write-Error "Rust is not installed. Please install Rust from https://rustup.rs/"
        exit 1
    }
    
    $rustVersion = cargo --version
    Write-Success "Rust is installed: $rustVersion"
}

# Detect Claude conversation directories
function Find-ClaudeDirectories {
    Write-Info "Detecting Claude conversation directories..."
    
    $claudeDirs = @()
    $homeDir = $env:USERPROFILE
    
    # Common locations
    $possibleDirs = @(
        "$homeDir\.claude\projects",
        "$homeDir\.claude\conversations", 
        "$homeDir\.claude-instance-2\projects"
    )
    
    foreach ($dir in $possibleDirs) {
        if (Test-Path $dir) {
            $claudeDirs += $dir
        }
    }
    
    # Look for project-specific Claude directories
    try {
        Get-ChildItem -Path $homeDir -Directory -Recurse -Depth 2 -Name ".claude" -ErrorAction SilentlyContinue | ForEach-Object {
            $fullPath = Join-Path $homeDir $_
            if (Test-Path $fullPath) {
                $claudeDirs += $fullPath
            }
        }
    } catch {
        # Ignore errors from permission issues
    }
    
    if ($claudeDirs.Count -eq 0) {
        Write-Warning "No Claude conversation directories found."
        Write-Warning "You may need to manually configure the conversation directory."
        return $null
    }
    
    Write-Success "Found $($claudeDirs.Count) Claude conversation directories:"
    foreach ($dir in $claudeDirs) {
        Write-Host "  📁 $dir"
    }
    
    # Return the first directory as default
    return $claudeDirs[0]
}

# Create configuration files
function New-ConfigurationFiles {
    param([string]$claudeDir)
    
    Write-Info "Creating configuration files..."
    
    # Create .env file
    $envContent = @"
# Claude Conversation Manager Configuration
# Customize these paths for your system

# Directory containing Claude conversations (JSONL files)
CLAUDE_CONV_DIR=$claudeDir

# File to store conversation metadata cache
CLAUDE_METADATA_FILE=$env:USERPROFILE\.claude-conv-metadata.json

# Directory for Tantivy search index
CLAUDE_INDEX_DIR=$env:USERPROFILE\.claude-conv-tantivy-index

# Port for the web server (default: 8080)
CLAUDE_SERVER_PORT=8080

# API Keys (optional - for enhanced features)
# ANTHROPIC_API_KEY=your_anthropic_key_here
# GROQ_API_KEY=your_groq_key_here

# Enable terminal integration for conversation resumption (default: true)
CLAUDE_ENABLE_TERMINAL=true
"@
    
    $envContent | Out-File -FilePath ".env" -Encoding UTF8
    Write-Success "Created .env configuration file"
    
    # Create config.toml
    $configContent = @"
# Claude Conversation Manager Configuration
# TOML format configuration file

conversations_dir = "$($claudeDir -replace '\\', '\\')"
metadata_file = "$($env:USERPROFILE -replace '\\', '\\')\.claude-conv-metadata.json"
index_dir = "$($env:USERPROFILE -replace '\\', '\\')\.claude-conv-tantivy-index"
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
"@
    
    $configContent | Out-File -FilePath "config.toml" -Encoding UTF8
    Write-Success "Created config.toml configuration file"
}

# Build the project
function Build-Project {
    if ($SkipBuild) {
        Write-Info "Skipping build as requested..."
        return
    }
    
    Write-Info "Building Claude Conversation Manager..."
    
    try {
        cargo build --release
        Write-Success "Build completed successfully!"
        Write-Host ""
        Write-Host "📍 Binary location: .\target\release\claude-conv-manager.exe"
    }
    catch {
        Write-Error "Build failed. Please check the error messages above."
        exit 1
    }
}

# Setup API keys (optional)
function Set-ApiKeys {
    if ($SkipApiKeys) {
        Write-Info "Skipping API key setup as requested..."
        return
    }
    
    Write-Host ""
    Write-Host "🔑 API Key Setup (Optional)" -ForegroundColor Cyan
    Write-Host "==========================" -ForegroundColor Cyan
    Write-Host "For enhanced features, you can configure API keys:"
    Write-Host ""
    Write-Host "1. Anthropic API Key - For AI-powered conversation naming"
    Write-Host "2. Groq API Key - For batch conversation summarization"
    Write-Host ""
    
    $setupKeys = Read-Host "Would you like to set up API keys now? (y/N)"
    
    if ($setupKeys -match '^[Yy]') {
        Write-Host ""
        $anthropicKey = Read-Host "Enter your Anthropic API key (or press Enter to skip)"
        if ($anthropicKey) {
            $envContent = Get-Content ".env" -Raw
            $envContent = $envContent -replace "# ANTHROPIC_API_KEY=your_anthropic_key_here", "ANTHROPIC_API_KEY=$anthropicKey"
            $envContent | Out-File -FilePath ".env" -Encoding UTF8
            Write-Success "Anthropic API key configured"
        }
        
        $groqKey = Read-Host "Enter your Groq API key (or press Enter to skip)"
        if ($groqKey) {
            $envContent = Get-Content ".env" -Raw
            $envContent = $envContent -replace "# GROQ_API_KEY=your_groq_key_here", "GROQ_API_KEY=$groqKey"
            $envContent | Out-File -FilePath ".env" -Encoding UTF8
            Write-Success "Groq API key configured"
        }
    }
}

# Print usage instructions
function Show-Usage {
    Write-Host ""
    Write-Host "🎉 Setup Complete!" -ForegroundColor Green
    Write-Host "==================" -ForegroundColor Green
    Write-Host ""
    Write-Host "You can now use Claude Conversation Manager with the following commands:"
    Write-Host ""
    Write-Host "📊 Index conversations:" -ForegroundColor Yellow
    Write-Host "  .\target\release\claude-conv-manager.exe index"
    Write-Host ""
    Write-Host "🚀 Start web server:" -ForegroundColor Yellow
    Write-Host "  .\target\release\claude-conv-manager.exe serve"
    Write-Host ""
    Write-Host "🔍 Search conversations:" -ForegroundColor Yellow
    Write-Host "  .\target\release\claude-conv-manager.exe search `"your query`""
    Write-Host ""
    Write-Host "📈 View statistics:" -ForegroundColor Yellow
    Write-Host "  .\target\release\claude-conv-manager.exe stats"
    Write-Host ""
    Write-Host "🌐 Web interface will be available at: http://localhost:8080" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "📝 Configuration files:" -ForegroundColor Yellow
    Write-Host "  - .env (environment variables)"
    Write-Host "  - config.toml (TOML configuration)"
    Write-Host ""
    Write-Host "For more options, run: .\target\release\claude-conv-manager.exe --help"
}

# Main setup flow
function Main {
    Write-Host ""
    Write-Info "Starting setup process..."
    
    # Check prerequisites
    Test-Rust
    
    # Detect Claude directories
    $claudeDir = Find-ClaudeDirectories
    if (-not $claudeDir) {
        Write-Warning "Using default configuration. You may need to edit .env or config.toml"
        $claudeDir = "$env:USERPROFILE\.claude\projects"
    }
    
    # Create configuration
    New-ConfigurationFiles -claudeDir $claudeDir
    
    # Build the project
    Build-Project
    
    # Optional API key setup
    Set-ApiKeys
    
    # Print usage instructions
    Show-Usage
}

# Error handling
trap {
    Write-Error "An error occurred: $_"
    exit 1
}

# Run main function
Main