# Setting up Anthropic API Key for Haiku Naming

The Claude Conversation Manager can use Claude Haiku to automatically generate better conversation names. This feature requires an Anthropic API key.

## Quick Setup

Run the setup script:
```bash
./setup-api-key.sh
```

## Manual Setup Options

### Option 1: Local File (Recommended for this project)
Create a file named `.anthropic-key` in the project directory:
```bash
echo "your-api-key-here" > .anthropic-key
chmod 600 .anthropic-key
```

### Option 2: Home Directory File (Recommended for multiple projects)
Create a file named `.anthropic-key` in your home directory:
```bash
echo "your-api-key-here" > ~/.anthropic-key
chmod 600 ~/.anthropic-key
```

### Option 3: Environment Variable
Add to your shell configuration file (`~/.bashrc`, `~/.zshrc`, etc.):
```bash
export ANTHROPIC_API_KEY="your-api-key-here"
```

## Priority Order

The system checks for the API key in this order:
1. `ANTHROPIC_API_KEY` environment variable
2. `.anthropic-key` file in the current directory
3. `.anthropic-key` file in your home directory

## Security Notes

- The `.anthropic-key` file is already in `.gitignore` to prevent accidental commits
- Always use `chmod 600` on key files to restrict access to your user only
- Never commit API keys to version control

## Testing

After setting up your API key, restart the Claude Conversation Manager. When conversations are loaded, they will automatically get better names using Haiku.

You can check the logs to see if the API key was loaded successfully:
```bash
tail -f server.log | grep "API key"
```