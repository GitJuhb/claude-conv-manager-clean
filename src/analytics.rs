use crate::models::{Analytics, DailyActivity, ConversationMetadata, ConversationType};
use chrono::{DateTime, Utc, Datelike};
use std::collections::HashMap;

pub struct AnalyticsEngine {
    conversations: Vec<ConversationMetadata>,
}

impl AnalyticsEngine {
    pub fn new(conversations: Vec<ConversationMetadata>) -> Self {
        Self { conversations }
    }

    pub fn calculate_analytics(&self) -> Analytics {
        let total_conversations = self.conversations.len();
        let total_messages = self.conversations.iter()
            .map(|c| c.message_count)
            .sum();
        let total_cost = self.conversations.iter()
            .map(|c| c.total_cost.total_cost_usd)
            .sum();

        // Count active projects
        let mut project_set = HashMap::new();
        for conv in &self.conversations {
            *project_set.entry(&conv.project.name).or_insert(0) += 1;
        }
        let active_projects = project_set.len();

        // Command frequency
        let command_frequency = self.calculate_command_frequency();
        
        // Tool frequency
        let tool_frequency = self.calculate_tool_frequency();
        
        // Daily activity
        let daily_activity = self.calculate_daily_activity();
        
        // Framework usage
        let framework_usage = self.calculate_framework_usage();
        
        // Category breakdown
        let category_breakdown = self.calculate_category_breakdown();

        Analytics {
            total_conversations,
            total_messages,
            total_cost,
            active_projects,
            command_frequency,
            tool_frequency,
            daily_activity,
            framework_usage,
            category_breakdown,
        }
    }

    fn calculate_command_frequency(&self) -> Vec<(String, u32)> {
        let mut command_counts: HashMap<String, u32> = HashMap::new();
        
        for conv in &self.conversations {
            for cmd in &conv.commands_used {
                *command_counts.entry(cmd.command.clone()).or_insert(0) += cmd.count;
            }
        }
        
        let mut frequency: Vec<(String, u32)> = command_counts.into_iter().collect();
        frequency.sort_by(|a, b| b.1.cmp(&a.1));
        frequency.truncate(20); // Top 20 commands
        frequency
    }

    fn calculate_tool_frequency(&self) -> Vec<(String, u32)> {
        let mut tool_counts: HashMap<String, u32> = HashMap::new();
        
        for conv in &self.conversations {
            for tool in &conv.tools_used {
                *tool_counts.entry(tool.name.clone()).or_insert(0) += tool.count;
            }
        }
        
        let mut frequency: Vec<(String, u32)> = tool_counts.into_iter().collect();
        frequency.sort_by(|a, b| b.1.cmp(&a.1));
        frequency.truncate(20); // Top 20 tools
        frequency
    }

    fn calculate_daily_activity(&self) -> Vec<DailyActivity> {
        let mut daily_map: HashMap<(i32, u32, u32), (u32, u32, f64)> = HashMap::new();
        
        for conv in &self.conversations {
            let date = conv.timestamp;
            let key = (date.year(), date.month(), date.day());
            
            let entry = daily_map.entry(key).or_insert((0, 0, 0.0));
            entry.0 += 1; // conversations
            entry.1 += conv.message_count as u32; // messages
            entry.2 += conv.total_cost.total_cost_usd; // cost
        }
        
        let mut activities: Vec<DailyActivity> = daily_map
            .into_iter()
            .map(|((year, month, day), (conversations, messages, cost))| {
                let date = DateTime::<Utc>::from_naive_utc_and_offset(
                    chrono::NaiveDate::from_ymd_opt(year, month, day)
                        .unwrap()
                        .and_hms_opt(0, 0, 0)
                        .unwrap(),
                    Utc
                );
                DailyActivity {
                    date,
                    conversations,
                    messages,
                    cost,
                }
            })
            .collect();
        
        activities.sort_by_key(|a| a.date);
        activities
    }

    fn calculate_framework_usage(&self) -> Vec<(String, u32)> {
        let mut framework_counts: HashMap<String, u32> = HashMap::new();
        
        for conv in &self.conversations {
            for pattern in &conv.framework_patterns {
                if pattern.confidence > 0.3 {
                    *framework_counts.entry(pattern.name.clone()).or_insert(0) += 1;
                }
            }
        }
        
        let mut usage: Vec<(String, u32)> = framework_counts.into_iter().collect();
        usage.sort_by(|a, b| b.1.cmp(&a.1));
        usage
    }

    fn calculate_category_breakdown(&self) -> Vec<(ConversationType, u32)> {
        let mut category_counts: HashMap<ConversationType, u32> = HashMap::new();
        
        for conv in &self.conversations {
            *category_counts.entry(conv.category.clone()).or_insert(0) += 1;
        }
        
        let mut breakdown: Vec<(ConversationType, u32)> = category_counts.into_iter().collect();
        breakdown.sort_by(|a, b| b.1.cmp(&a.1));
        breakdown
    }

    pub fn get_project_analytics(&self, project_name: &str) -> Option<Analytics> {
        let project_conversations: Vec<&ConversationMetadata> = self.conversations
            .iter()
            .filter(|c| c.project.name == project_name)
            .collect();
        
        if project_conversations.is_empty() {
            return None;
        }
        
        // Create a temporary analytics engine for the project
        let project_convs: Vec<ConversationMetadata> = project_conversations
            .into_iter()
            .cloned()
            .collect();
        
        let project_engine = AnalyticsEngine::new(project_convs);
        Some(project_engine.calculate_analytics())
    }

    pub fn get_recent_activity(&self, days: i64) -> Vec<ConversationMetadata> {
        let cutoff = Utc::now() - chrono::Duration::days(days);
        
        self.conversations
            .iter()
            .filter(|c| c.timestamp > cutoff)
            .cloned()
            .collect()
    }

    pub fn get_command_insights(&self) -> Vec<CommandInsight> {
        let mut insights = Vec::new();
        let mut command_patterns: HashMap<String, CommandPattern> = HashMap::new();
        
        for conv in &self.conversations {
            for cmd in &conv.commands_used {
                let pattern = command_patterns
                    .entry(cmd.command.clone())
                    .or_insert_with(|| CommandPattern {
                        command: cmd.command.clone(),
                        total_uses: 0,
                        unique_conversations: 0,
                        common_contexts: HashMap::new(),
                        related_frameworks: HashMap::new(),
                    });
                
                pattern.total_uses += cmd.count;
                pattern.unique_conversations += 1;
                
                // Track contexts
                for context in &cmd.contexts {
                    *pattern.common_contexts.entry(context.clone()).or_insert(0) += 1;
                }
                
                // Track related frameworks
                for framework in &conv.framework_patterns {
                    if framework.confidence > 0.3 {
                        *pattern.related_frameworks.entry(framework.name.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
        
        for (_, pattern) in command_patterns {
            if pattern.total_uses > 5 { // Only include frequently used commands
                insights.push(CommandInsight {
                    command: pattern.command,
                    usage_frequency: pattern.total_uses,
                    conversation_count: pattern.unique_conversations,
                    top_contexts: pattern.common_contexts
                        .into_iter()
                        .collect::<Vec<_>>()
                        .into_iter()
                        .take(5)
                        .map(|(k, _)| k)
                        .collect(),
                    associated_frameworks: pattern.related_frameworks
                        .into_iter()
                        .collect::<Vec<_>>()
                        .into_iter()
                        .take(3)
                        .map(|(k, _)| k)
                        .collect(),
                });
            }
        }
        
        insights.sort_by(|a, b| b.usage_frequency.cmp(&a.usage_frequency));
        insights
    }
}

#[derive(Debug, Clone)]
struct CommandPattern {
    command: String,
    total_uses: u32,
    unique_conversations: u32,
    common_contexts: HashMap<String, u32>,
    related_frameworks: HashMap<String, u32>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CommandInsight {
    pub command: String,
    pub usage_frequency: u32,
    pub conversation_count: u32,
    pub top_contexts: Vec<String>,
    pub associated_frameworks: Vec<String>,
}

