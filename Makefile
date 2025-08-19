# Claude Unified Project Makefile

.PHONY: all build install run stop clean test help

# Default target
all: build

# Help command
help:
	@echo "Claude Unified Project - Available commands:"
	@echo "  make install      - Install all dependencies"
	@echo "  make build        - Build both backend and CLI"
	@echo "  make run          - Run all services"
	@echo "  make run-backend  - Run only the Rust backend"
	@echo "  make run-cli      - Run only the CLI service"
	@echo "  make stop         - Stop all services"
	@echo "  make clean        - Clean build artifacts"
	@echo "  make test         - Run all tests"
	@echo "  make index        - Index conversations"

# Install dependencies
install: install-backend install-cli

install-backend:
	@echo "Installing Rust dependencies..."
	cd backend && cargo fetch

install-cli:
	@echo "Installing Node.js dependencies..."
	cd cli && npm install

# Build commands
build: build-backend build-cli

build-backend:
	@echo "Building Rust backend..."
	cd backend && cargo build --release

build-cli:
	@echo "Building CLI tool..."
	cd cli && npm run build 2>/dev/null || true

# Run commands
run: run-backend run-cli run-frontend
	@echo "All services are running!"
	@echo "Frontend: http://localhost:8000"
	@echo "Backend API: http://localhost:8080"
	@echo "CLI Analytics: http://localhost:3001"

run-backend:
	@echo "Starting Rust backend..."
	cd backend && ./target/release/claude-conv-manager serve &

run-cli:
	@echo "Starting CLI analytics service..."
	cd cli && npm run analytics:start &

run-frontend:
	@echo "Starting frontend server..."
	cd frontend && python3 -m http.server 8000 &

# Stop all services
stop:
	@echo "Stopping all services..."
	@pkill -f "claude-conv-manager serve" || true
	@pkill -f "npm run analytics:start" || true
	@pkill -f "python3 -m http.server" || true
	@echo "All services stopped."

# Clean build artifacts
clean: clean-backend clean-cli

clean-backend:
	@echo "Cleaning Rust build artifacts..."
	cd backend && cargo clean

clean-cli:
	@echo "Cleaning Node.js artifacts..."
	cd cli && rm -rf node_modules

# Test commands
test: test-backend test-cli

test-backend:
	@echo "Running Rust tests..."
	cd backend && cargo test

test-cli:
	@echo "Running CLI tests..."
	cd cli && npm test

# Index conversations
index:
	@echo "Indexing conversations..."
	cd backend && ./target/release/claude-conv-manager index

# Development commands
dev: dev-backend dev-cli dev-frontend
	@echo "Running in development mode..."

dev-backend:
	cd backend && cargo run -- serve &

dev-cli:
	cd cli && npm start &

dev-frontend:
	cd frontend && python3 -m http.server 8000 &

# Docker commands (future enhancement)
docker-build:
	@echo "Docker support coming soon..."

docker-run:
	@echo "Docker support coming soon..."