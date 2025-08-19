use crate::models::{ConfigSuggestion, ConversationMetadata, CommandTemplate, AgentTemplate};
use crate::pattern_detector::PatternDetector;
use std::collections::HashMap;

pub struct ConfigGenerator {
    pattern_detector: PatternDetector,
}

impl ConfigGenerator {
    pub fn new() -> Self {
        Self {
            pattern_detector: PatternDetector::new(),
        }
    }

    pub fn generate_config_for_project(&self, 
        project_name: &str, 
        conversations: &[ConversationMetadata]
    ) -> ConfigSuggestion {
        // Aggregate all frameworks detected across conversations
        let mut framework_counts: HashMap<String, f32> = HashMap::new();
        let mut all_commands: HashMap<String, u32> = HashMap::new();
        let mut total_messages = 0;
        
        for conv in conversations {
            total_messages += conv.message_count;
            
            // Aggregate frameworks
            for framework in &conv.framework_patterns {
                *framework_counts.entry(framework.name.clone())
                    .or_insert(0.0) += framework.confidence;
            }
            
            // Aggregate commands
            for cmd in &conv.commands_used {
                *all_commands.entry(cmd.command.clone())
                    .or_insert(0) += cmd.count;
            }
        }
        
        // Get top frameworks
        let mut detected_frameworks: Vec<(String, f32)> = framework_counts.into_iter().collect();
        detected_frameworks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let detected_frameworks: Vec<String> = detected_frameworks
            .into_iter()
            .filter(|(_, confidence)| *confidence > 0.5)
            .map(|(name, _)| name)
            .collect();
        
        // Generate CLAUDE.md content
        let suggested_claude_md = self.generate_claude_md(
            project_name,
            &detected_frameworks,
            conversations
        );
        
        // Get recommended commands
        let recommended_commands = self.generate_command_recommendations(&all_commands);
        
        // Get recommended agents
        let recommended_agents = self.generate_agent_recommendations(conversations);
        
        // Calculate confidence based on data quality
        let confidence = self.calculate_confidence(conversations.len(), total_messages);
        
        ConfigSuggestion {
            project_name: project_name.to_string(),
            detected_frameworks,
            suggested_claude_md,
            recommended_commands,
            recommended_agents,
            confidence,
        }
    }

    fn generate_claude_md(&self, 
        project_name: &str, 
        frameworks: &[String],
        conversations: &[ConversationMetadata]
    ) -> String {
        let mut content = String::new();
        
        // Header
        content.push_str(&format!("# {} Configuration\n\n", project_name));
        
        // Project Context
        content.push_str("## Project Context\n");
        if !frameworks.is_empty() {
            content.push_str(&format!("This project uses: {}\n", frameworks.join(", ")));
        }
        
        // Analyze common patterns
        let patterns = self.analyze_conversation_patterns(conversations);
        if !patterns.is_empty() {
            content.push_str(&format!("\nCommon activities in this project:\n"));
            for pattern in patterns {
                content.push_str(&format!("- {}\n", pattern));
            }
        }
        
        content.push_str("\n## Coding Standards\n");
        content.push_str(&self.generate_coding_standards(frameworks));
        
        content.push_str("\n## Common Commands\n");
        content.push_str(&self.generate_command_section(conversations));
        
        content.push_str("\n## Project Structure\n");
        content.push_str(&self.generate_structure_section(conversations));
        
        content.push_str("\n## Best Practices\n");
        content.push_str(&self.generate_best_practices(frameworks));
        
        content
    }

    fn analyze_conversation_patterns(&self, conversations: &[ConversationMetadata]) -> Vec<String> {
        let mut patterns = Vec::new();
        let mut category_counts: HashMap<String, u32> = HashMap::new();
        
        for conv in conversations {
            let category = format!("{:?}", conv.category);
            *category_counts.entry(category).or_insert(0) += 1;
        }
        
        for (category, count) in category_counts {
            if count > conversations.len() as u32 / 10 { // More than 10% of conversations
                patterns.push(match category.as_str() {
                    "Debug" => "Debugging and error fixing".to_string(),
                    "Feature" => "Implementing new features".to_string(),
                    "Config" => "Configuration and setup".to_string(),
                    "Documentation" => "Writing documentation".to_string(),
                    "Optimization" => "Performance optimization".to_string(),
                    "Research" => "Research and analysis".to_string(),
                    _ => continue,
                });
            }
        }
        
        patterns
    }

    fn generate_coding_standards(&self, frameworks: &[String]) -> String {
        let mut standards = String::new();
        
        for framework in frameworks {
            match framework.as_str() {
                "React" => {
                    standards.push_str("- Use functional components with hooks\n");
                    standards.push_str("- Follow React naming conventions (PascalCase for components)\n");
                    standards.push_str("- Keep components small and focused\n");
                }
                "Django" => {
                    standards.push_str("- Follow PEP 8 style guide\n");
                    standards.push_str("- Use Django's built-in features\n");
                    standards.push_str("- Keep views thin, models fat\n");
                }
                "Rust" => {
                    standards.push_str("- Follow Rust naming conventions\n");
                    standards.push_str("- Prefer borrowing over cloning\n");
                    standards.push_str("- Use Result<T, E> for error handling\n");
                }
                "Node.js" => {
                    standards.push_str("- Use async/await for asynchronous operations\n");
                    standards.push_str("- Follow CommonJS or ES6 modules consistently\n");
                    standards.push_str("- Handle errors properly\n");
                }
                _ => {}
            }
        }
        
        if standards.is_empty() {
            standards.push_str("- Follow language-specific best practices\n");
            standards.push_str("- Write clean, readable code\n");
            standards.push_str("- Add comments for complex logic\n");
        }
        
        standards
    }

    fn generate_command_section(&self, conversations: &[ConversationMetadata]) -> String {
        let mut commands = HashMap::new();
        
        for conv in conversations {
            for cmd in &conv.commands_used {
                *commands.entry(&cmd.command).or_insert(0) += cmd.count;
            }
        }
        
        let mut section = String::new();
        let mut sorted_commands: Vec<_> = commands.into_iter().collect();
        sorted_commands.sort_by(|a, b| b.1.cmp(&a.1));
        
        for (cmd, count) in sorted_commands.iter().take(10) {
            section.push_str(&format!("- `{}` - Used {} times\n", cmd, count));
        }
        
        if section.is_empty() {
            section.push_str("No custom commands detected yet.\n");
        }
        
        section
    }

    fn generate_structure_section(&self, conversations: &[ConversationMetadata]) -> String {
        let mut file_patterns = HashMap::new();
        
        for conv in conversations {
            for file in &conv.files_mentioned {
                if let Some(ext) = file.extension() {
                    if let Some(ext_str) = ext.to_str() {
                        *file_patterns.entry(ext_str.to_string()).or_insert(0) += 1;
                    }
                }
            }
        }
        
        let mut section = String::new();
        section.push_str("Based on file usage patterns:\n");
        
        for (ext, count) in file_patterns.iter() {
            if *count > 5 {
                section.push_str(&format!("- `.{}` files are frequently modified\n", ext));
            }
        }
        
        section
    }

    fn generate_best_practices(&self, frameworks: &[String]) -> String {
        let mut practices = String::new();
        
        practices.push_str("- Test your changes before committing\n");
        practices.push_str("- Use meaningful commit messages\n");
        practices.push_str("- Keep functions small and focused\n");
        
        for framework in frameworks {
            match framework.as_str() {
                "React" => {
                    practices.push_str("- Use React DevTools for debugging\n");
                    practices.push_str("- Optimize re-renders with React.memo\n");
                }
                "Django" => {
                    practices.push_str("- Run migrations after model changes\n");
                    practices.push_str("- Use Django's admin interface for quick data management\n");
                }
                "Rust" => {
                    practices.push_str("- Run `cargo clippy` for linting\n");
                    practices.push_str("- Use `cargo fmt` for consistent formatting\n");
                }
                _ => {}
            }
        }
        
        practices
    }

    fn generate_command_recommendations(&self, commands: &HashMap<String, u32>) -> Vec<CommandTemplate> {
        let mut recommendations = Vec::new();
        
        // Add frequently used commands
        for (cmd, count) in commands {
            if *count > 5 {
                recommendations.push(CommandTemplate {
                    name: cmd.clone(),
                    description: format!("Frequently used command ({}x)", count),
                    content: format!("# /{}\n\n# Add your command logic here", cmd),
                    category: "project-specific".to_string(),
                });
            }
        }
        
        // Add some generic useful commands
        recommendations.push(CommandTemplate {
            name: "check-project".to_string(),
            description: "Run all project checks".to_string(),
            content: "# /check-project\n\nRun linting, type checking, and tests".to_string(),
            category: "utility".to_string(),
        });
        
        recommendations
    }

    fn generate_agent_recommendations(&self, conversations: &[ConversationMetadata]) -> Vec<AgentTemplate> {
        let mut agents = Vec::new();
        let mut has_debug = false;
        let mut has_test = false;
        let mut has_perf = false;
        
        for conv in conversations {
            match conv.category {
                crate::models::ConversationType::Debug => has_debug = true,
                crate::models::ConversationType::Optimization => has_perf = true,
                _ => {}
            }
            
            // Check for test-related content
            for summary in &conv.summaries {
                if summary.to_lowercase().contains("test") {
                    has_test = true;
                }
            }
        }
        
        if has_debug {
            agents.push(AgentTemplate {
                name: "project-debugger".to_string(),
                description: "Specialized debugging for this project".to_string(),
                triggers: vec!["error".to_string(), "bug".to_string(), "fix".to_string()],
                tools: vec!["Read".to_string(), "Edit".to_string(), "Bash".to_string()],
            });
        }
        
        if has_test {
            agents.push(AgentTemplate {
                name: "test-automator".to_string(),
                description: "Automated test generation and running".to_string(),
                triggers: vec!["test".to_string(), "spec".to_string(), "coverage".to_string()],
                tools: vec!["Write".to_string(), "Bash".to_string()],
            });
        }
        
        if has_perf {
            agents.push(AgentTemplate {
                name: "performance-tuner".to_string(),
                description: "Performance analysis and optimization".to_string(),
                triggers: vec!["slow".to_string(), "optimize".to_string(), "performance".to_string()],
                tools: vec!["Read".to_string(), "Edit".to_string(), "Bash".to_string()],
            });
        }
        
        agents
    }

    fn calculate_confidence(&self, conversation_count: usize, message_count: usize) -> f32 {
        // Base confidence on amount of data
        let conv_score = (conversation_count as f32 / 20.0).min(0.5); // Max 0.5 from conversations
        let msg_score = (message_count as f32 / 500.0).min(0.5); // Max 0.5 from messages
        
        conv_score + msg_score
    }
}