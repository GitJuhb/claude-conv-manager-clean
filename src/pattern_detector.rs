use crate::models::{CommandUsage, FrameworkPattern, ProjectTemplate, CommandTemplate, AgentTemplate};
use chrono::Utc;
use regex::Regex;
use std::collections::HashMap;

pub struct PatternDetector {
    command_regex: Regex,
    framework_patterns: HashMap<String, Vec<&'static str>>,
}

impl PatternDetector {
    pub fn new() -> Self {
        Self {
            command_regex: Regex::new(r"^/(\w+)(?:\s+(.*))?$").unwrap(),
            framework_patterns: Self::init_framework_patterns(),
        }
    }

    fn init_framework_patterns() -> HashMap<String, Vec<&'static str>> {
        let mut patterns = HashMap::new();
        
        // React patterns
        patterns.insert("React".to_string(), vec![
            "react", "jsx", "useState", "useEffect", "component", "props", 
            "render", "ReactDOM", "create-react-app", "next.js", "gatsby"
        ]);
        
        // Vue patterns
        patterns.insert("Vue".to_string(), vec![
            "vue", "v-model", "v-if", "v-for", "mounted", "computed", 
            "methods", "template", "nuxt", "vuex", "vue-router"
        ]);
        
        // Angular patterns
        patterns.insert("Angular".to_string(), vec![
            "angular", "@Component", "@Injectable", "ngOnInit", "Observable",
            "HttpClient", "RouterModule", "FormBuilder", "ng serve"
        ]);
        
        // Node.js patterns
        patterns.insert("Node.js".to_string(), vec![
            "require", "module.exports", "express", "app.listen", "npm",
            "package.json", "node_modules", "process.env", "async/await"
        ]);
        
        // Python/Django patterns
        patterns.insert("Django".to_string(), vec![
            "django", "models.py", "views.py", "urls.py", "manage.py",
            "makemigrations", "migrate", "admin.py", "settings.py"
        ]);
        
        // Flask patterns
        patterns.insert("Flask".to_string(), vec![
            "flask", "app.route", "@app.route", "render_template",
            "request", "jsonify", "Flask(__name__)", "app.run()"
        ]);
        
        // FastAPI patterns
        patterns.insert("FastAPI".to_string(), vec![
            "fastapi", "uvicorn", "@app.get", "@app.post", "BaseModel",
            "Optional", "typing", "async def", "await"
        ]);
        
        // Rust patterns
        patterns.insert("Rust".to_string(), vec![
            "cargo", "Cargo.toml", "fn main", "impl", "trait", "match",
            "Result<", "Option<", "unwrap", "expect", "derive", "struct", "enum"
        ]);
        
        // Go patterns
        patterns.insert("Go".to_string(), vec![
            "package main", "func main", "import", "go mod", "go.mod",
            "goroutine", "channel", "defer", "interface{}", "err != nil"
        ]);
        
        patterns
    }

    pub fn detect_commands(&self, text: &str) -> Vec<CommandUsage> {
        let mut commands = Vec::new();
        let mut command_map: HashMap<String, CommandUsage> = HashMap::new();
        
        for line in text.lines() {
            if let Some(captures) = self.command_regex.captures(line.trim()) {
                if let Some(command) = captures.get(1) {
                    let cmd_name = command.as_str().to_string();
                    let context = captures.get(2)
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_default();
                    
                    command_map.entry(cmd_name.clone())
                        .and_modify(|usage| {
                            usage.count += 1;
                            usage.contexts.push(context.clone());
                            usage.last_used = Utc::now();
                        })
                        .or_insert(CommandUsage {
                            command: cmd_name,
                            count: 1,
                            contexts: vec![context],
                            first_used: Utc::now(),
                            last_used: Utc::now(),
                        });
                }
            }
        }
        
        commands.extend(command_map.into_values());
        commands
    }

    pub fn detect_frameworks(&self, text: &str) -> Vec<FrameworkPattern> {
        let mut detected_frameworks = Vec::new();
        let text_lower = text.to_lowercase();
        
        for (framework, patterns) in &self.framework_patterns {
            let mut matches = 0;
            let mut matched_indicators = Vec::new();
            
            for pattern in patterns {
                if text_lower.contains(pattern) {
                    matches += 1;
                    matched_indicators.push(pattern.to_string());
                }
            }
            
            if matches > 0 {
                let confidence = (matches as f32 / patterns.len() as f32).min(1.0);
                detected_frameworks.push(FrameworkPattern {
                    name: framework.clone(),
                    confidence,
                    indicators: matched_indicators,
                });
            }
        }
        
        // Sort by confidence
        detected_frameworks.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());
        detected_frameworks
    }

    pub fn suggest_templates(&self, frameworks: &[FrameworkPattern]) -> Vec<ProjectTemplate> {
        let mut templates = Vec::new();
        
        for framework in frameworks {
            if framework.confidence > 0.3 {
                templates.push(self.create_template_for_framework(&framework.name));
            }
        }
        
        templates
    }

    fn create_template_for_framework(&self, framework: &str) -> ProjectTemplate {
        match framework {
            "React" => ProjectTemplate {
                name: "React Application".to_string(),
                framework: "React".to_string(),
                suggested_config: self::REACT_CLAUDE_MD.to_string(),
                recommended_commands: vec![
                    "/generate-component".to_string(),
                    "/test-react".to_string(),
                    "/optimize-bundle".to_string(),
                ],
                recommended_agents: vec![
                    "frontend-specialist".to_string(),
                    "performance-optimizer".to_string(),
                ],
                recommended_mcps: vec![
                    "browser-automation".to_string(),
                    "bundler-stats".to_string(),
                ],
            },
            "Django" => ProjectTemplate {
                name: "Django Application".to_string(),
                framework: "Django".to_string(),
                suggested_config: self::DJANGO_CLAUDE_MD.to_string(),
                recommended_commands: vec![
                    "/create-model".to_string(),
                    "/generate-api".to_string(),
                    "/test-django".to_string(),
                ],
                recommended_agents: vec![
                    "backend-specialist".to_string(),
                    "database-optimizer".to_string(),
                ],
                recommended_mcps: vec![
                    "postgres-client".to_string(),
                    "redis-cache".to_string(),
                ],
            },
            "Rust" => ProjectTemplate {
                name: "Rust Application".to_string(),
                framework: "Rust".to_string(),
                suggested_config: self::RUST_CLAUDE_MD.to_string(),
                recommended_commands: vec![
                    "/cargo-check".to_string(),
                    "/optimize-rust".to_string(),
                    "/generate-tests".to_string(),
                ],
                recommended_agents: vec![
                    "rust-backend-expert".to_string(),
                    "performance-optimizer".to_string(),
                ],
                recommended_mcps: vec![
                    "cargo-tools".to_string(),
                    "llvm-tools".to_string(),
                ],
            },
            _ => ProjectTemplate {
                name: format!("{} Application", framework),
                framework: framework.to_string(),
                suggested_config: format!("# {} Project Configuration\n\nCustom configuration for {} projects.", framework, framework),
                recommended_commands: vec![],
                recommended_agents: vec![],
                recommended_mcps: vec![],
            }
        }
    }

    pub fn extract_command_templates(commands: &[CommandUsage]) -> Vec<CommandTemplate> {
        commands.iter()
            .filter(|cmd| cmd.count > 2) // Only suggest frequently used commands
            .map(|cmd| CommandTemplate {
                name: cmd.command.clone(),
                description: format!("Used {} times in this project", cmd.count),
                content: format!("# /{}\n\nCustom command based on usage patterns.", cmd.command),
                category: "project-specific".to_string(),
            })
            .collect()
    }

    pub fn suggest_agents_from_patterns(text: &str) -> Vec<AgentTemplate> {
        let mut agents = Vec::new();
        let text_lower = text.to_lowercase();
        
        if text_lower.contains("debug") || text_lower.contains("error") {
            agents.push(AgentTemplate {
                name: "debug-investigator".to_string(),
                description: "Specialized debugging agent for this project".to_string(),
                triggers: vec!["error".to_string(), "debug".to_string(), "fix".to_string()],
                tools: vec!["Read".to_string(), "Edit".to_string(), "Bash".to_string()],
            });
        }
        
        if text_lower.contains("test") || text_lower.contains("spec") {
            agents.push(AgentTemplate {
                name: "test-writer".to_string(),
                description: "Automated test generation for this project".to_string(),
                triggers: vec!["test".to_string(), "spec".to_string(), "coverage".to_string()],
                tools: vec!["Write".to_string(), "Read".to_string(), "Bash".to_string()],
            });
        }
        
        agents
    }
}

// Template configurations
const REACT_CLAUDE_MD: &str = r#"# React Project Configuration

## Project Context
This is a React application using modern React patterns and hooks.

## Coding Standards
- Use functional components with hooks
- Prefer TypeScript for type safety
- Follow React best practices for performance
- Use proper prop validation

## Commands
- `/generate-component` - Create new React components
- `/test-react` - Generate React Testing Library tests
- `/optimize-bundle` - Analyze and optimize bundle size

## Preferred Libraries
- State Management: Redux Toolkit or Zustand
- Routing: React Router v6
- Styling: CSS Modules or Styled Components
- Testing: Jest + React Testing Library
"#;

const DJANGO_CLAUDE_MD: &str = r#"# Django Project Configuration

## Project Context
This is a Django web application following Django best practices.

## Coding Standards
- Follow PEP 8 style guide
- Use Django's built-in features
- Write comprehensive tests
- Proper model design with migrations

## Commands
- `/create-model` - Generate Django models
- `/generate-api` - Create REST API endpoints
- `/test-django` - Generate Django test cases

## Preferred Libraries
- REST API: Django REST Framework
- Authentication: Django-allauth
- Background Tasks: Celery
- Database: PostgreSQL
"#;

const RUST_CLAUDE_MD: &str = r#"# Rust Project Configuration

## Project Context
This is a Rust application focusing on performance and safety.

## Coding Standards
- Follow Rust naming conventions
- Prefer borrowing over cloning
- Use Result<T, E> for error handling
- Write comprehensive documentation

## Commands
- `/cargo-check` - Run cargo check with clippy
- `/optimize-rust` - Performance optimization suggestions
- `/generate-tests` - Create unit and integration tests

## Preferred Libraries
- Async Runtime: Tokio
- Web Framework: Axum or Actix
- Serialization: Serde
- Error Handling: anyhow + thiserror
"#;