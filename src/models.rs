use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationCost {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
    pub cache_read_tokens: u64,
    pub total_cost_usd: f64,
    pub model: String,
}

impl Default for ConversationCost {
    fn default() -> Self {
        Self {
            input_tokens: 0,
            output_tokens: 0,
            cache_creation_tokens: 0,
            cache_read_tokens: 0,
            total_cost_usd: 0.0,
            model: "unknown".to_string(),
        }
    }
}

impl ConversationCost {
    pub fn add_usage(&mut self, usage: &serde_json::Value, model: &str) {
        if let Some(input) = usage.get("input_tokens").and_then(|v| v.as_u64()) {
            self.input_tokens += input;
        }
        if let Some(output) = usage.get("output_tokens").and_then(|v| v.as_u64()) {
            self.output_tokens += output;
        }
        if let Some(cache_creation) = usage.get("cache_creation_input_tokens").and_then(|v| v.as_u64()) {
            self.cache_creation_tokens += cache_creation;
        }
        if let Some(cache_read) = usage.get("cache_read_input_tokens").and_then(|v| v.as_u64()) {
            self.cache_read_tokens += cache_read;
        }
        self.model = model.to_string();
        self.total_cost_usd = self.calculate_cost();
    }

    pub fn calculate_cost(&self) -> f64 {
        match self.model.as_str() {
            m if m.contains("opus") => {
                (self.input_tokens as f64 * 0.015 + 
                 self.output_tokens as f64 * 0.075 + 
                 self.cache_creation_tokens as f64 * 0.01875 +
                 self.cache_read_tokens as f64 * 0.00015) / 1000.0
            }
            m if m.contains("sonnet") => {
                (self.input_tokens as f64 * 0.003 + 
                 self.output_tokens as f64 * 0.015 +
                 self.cache_creation_tokens as f64 * 0.00375 +
                 self.cache_read_tokens as f64 * 0.00003) / 1000.0
            }
            m if m.contains("haiku") => {
                (self.input_tokens as f64 * 0.00025 + 
                 self.output_tokens as f64 * 0.00125 +
                 self.cache_creation_tokens as f64 * 0.0003 +
                 self.cache_read_tokens as f64 * 0.000003) / 1000.0
            }
            _ => 0.0
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationEntry {
    #[serde(rename = "type")]
    pub entry_type: String,
    pub type_field: Option<String>,
    pub uuid: String,
    pub timestamp: String,
    pub message: Option<Message>,
    pub summary: Option<String>,
    #[serde(rename = "leafUuid")]
    pub leaf_uuid: Option<String>,
    #[serde(rename = "toolUseResult")]
    pub tool_use_result: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: MessageContent,
    pub model: Option<String>,
    pub usage: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MessageContent {
    Text(String),
    Array(Vec<ContentItem>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentItem {
    #[serde(rename = "type")]
    pub content_type: String,
    pub text: Option<String>,
    pub name: Option<String>,
    pub input: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationMetadata {
    pub id: String,
    pub original_file: PathBuf,
    pub generated_name: String,
    pub user_name: Option<String>,
    pub project: Project,
    pub tags: Vec<Tag>,
    pub summaries: Vec<String>,
    pub enhanced_summary: Option<String>,  // Groq/Haiku generated comprehensive summary
    pub timestamp: DateTime<Utc>,
    pub tools_used: Vec<Tool>,
    pub files_mentioned: Vec<PathBuf>,
    pub related_conversations: Vec<String>,
    pub category: ConversationType,
    pub message_count: usize,
    pub total_cost: ConversationCost,
    pub commands_used: Vec<CommandUsage>,
    pub framework_patterns: Vec<FrameworkPattern>,
    pub suggested_templates: Vec<ProjectTemplate>,
    pub is_pinned: bool,  // Whether conversation is pinned to top
    pub manual_links: Vec<ManualLink>,  // User-defined links with 100% confidence
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualLink {
    pub target_id: String,
    pub link_type: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub path: Option<PathBuf>,
    pub language: Option<Language>,
    pub framework: Option<String>,
    pub auto_detected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Language {
    Rust,
    JavaScript,
    TypeScript,
    Python,
    Nix,
    Go,
    Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandUsage {
    pub command: String,
    pub count: u32,
    pub contexts: Vec<String>,
    pub first_used: DateTime<Utc>,
    pub last_used: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameworkPattern {
    pub name: String,
    pub confidence: f32,
    pub indicators: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTemplate {
    pub name: String,
    pub framework: String,
    pub suggested_config: String,
    pub recommended_commands: Vec<String>,
    pub recommended_agents: Vec<String>,
    pub recommended_mcps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tag {
    pub name: String,
    pub auto_generated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConversationType {
    Debug,
    Feature,
    Config,
    Documentation,
    Optimization,
    Research,
    Other,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SearchResult {
    pub conversation_id: String,
    pub score: f32,
    pub snippet: String,
    pub metadata: ConversationMetadata,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConversationSummary {
    pub id: String,
    pub name: String,
    pub project: String,
    pub timestamp: DateTime<Utc>,
    pub category: ConversationType,
    pub preview: String,
    pub message_count: usize,
    pub total_cost_usd: f64,
    pub enhanced_summary: Option<String>,
    pub generated_name: String,
    pub user_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProjectStats {
    pub name: String,
    pub conversation_count: usize,
    pub last_activity: DateTime<Utc>,
    pub primary_language: Option<Language>,
    pub common_tools: Vec<Tool>,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: "Uncategorized".to_string(),
            path: None,
            language: None,
            framework: None,
            auto_detected: true,
        }
    }
}

// Structured Deep Analysis Types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredAnalysis {
    pub goals_achievements: GoalsSection,
    pub implementation_journey: ImplementationSection,
    pub tools_resources: ToolsResourcesSection,
    pub critical_analysis: CriticalAnalysisSection,
    pub prompting_critique: PromptingCritiqueSection,
    pub knowledge_extracted: KnowledgeSection,
    pub continuation_strategy: ContinuationSection,
    pub next_steps: NextStepsSection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalsSection {
    pub anticipated_goals: Vec<Goal>,
    pub emergent_goals: Vec<Goal>,
    pub success_rate: String,
    pub unplanned_discoveries: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goal {
    pub description: String,
    pub status: GoalStatus,
    pub outcome: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GoalStatus {
    Achieved,
    NotAchieved,
    Partial,
    InProgress,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImplementationSection {
    pub plan_evolution: Vec<PlanEvolution>,
    pub execution_steps: Vec<ExecutionStep>,
    pub critical_decisions: Vec<CriticalDecision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanEvolution {
    pub from: String,
    pub to: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionStep {
    pub step: String,
    pub status: bool,
    pub outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriticalDecision {
    pub decision: String,
    pub rationale: String,
    pub outcome: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolsResourcesSection {
    pub tools_used: Vec<ToolUsage>,
    pub external_apis: Vec<ExternalAPI>,
    pub links_referenced: Vec<LinkReference>,
    pub code_patterns: Vec<CodePattern>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolUsage {
    pub name: String,
    pub category: String,
    pub count: u32,
    pub purpose: String,
    pub effectiveness: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalAPI {
    pub service: String,
    pub endpoint: String,
    pub purpose: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkReference {
    pub url: String,
    pub context: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodePattern {
    pub pattern: String,
    pub files: Vec<String>,
    pub reusable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CriticalAnalysisSection {
    pub better_tools: Vec<ToolImprovement>,
    pub architectural_improvements: Vec<ArchitecturalImprovement>,
    pub process_improvements: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolImprovement {
    pub used: String,
    pub better: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchitecturalImprovement {
    pub current: String,
    pub better: String,
    pub benefit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptingCritiqueSection {
    pub strengths: Vec<String>,
    pub improvements: Vec<PromptImprovement>,
    pub patterns_noticed: Vec<String>,
    pub recommendations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptImprovement {
    pub original_prompt: String,
    pub better_prompt: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeSection {
    pub key_learnings: Vec<Learning>,
    pub reusable_solutions: Vec<ReusableSolution>,
    pub gotchas_discovered: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Learning {
    pub lesson: String,
    pub context: String,
    pub applies_to: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReusableSolution {
    pub solution: String,
    pub code: Option<String>,
    pub applicable: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContinuationSection {
    pub this_conversation: ConversationContext,
    pub related_conversations: Vec<RelatedConversation>,
    pub project_evolution: ProjectEvolution,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationContext {
    pub id: String,
    pub project: String,
    pub phase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelatedConversation {
    pub id: String,
    pub relation: String,
    pub learnings_applied: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectEvolution {
    pub project: String,
    pub total_conversations: u32,
    pub feature_progression: Vec<String>,
    pub accumulated_context: Vec<String>,
    pub technical_debt_log: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextStepsSection {
    pub immediate_improvements: Vec<Task>,
    pub future_enhancements: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub task: String,
    pub priority: String,
    pub effort: String,
}

impl ConversationType {
    pub fn from_keywords(text: &str) -> Self {
        let lower = text.to_lowercase();
        
        if lower.contains("error") || lower.contains("fix") || lower.contains("debug") {
            ConversationType::Debug
        } else if lower.contains("implement") || lower.contains("add") || lower.contains("feature") {
            ConversationType::Feature
        } else if lower.contains("config") || lower.contains("setup") || lower.contains("install") {
            ConversationType::Config
        } else if lower.contains("document") || lower.contains("readme") || lower.contains("comment") {
            ConversationType::Documentation
        } else if lower.contains("optimize") || lower.contains("performance") || lower.contains("speed") {
            ConversationType::Optimization
        } else if lower.contains("research") || lower.contains("understand") || lower.contains("analyze") {
            ConversationType::Research
        } else {
            ConversationType::Other
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Analytics {
    pub total_conversations: usize,
    pub total_messages: usize,
    pub total_cost: f64,
    pub active_projects: usize,
    pub command_frequency: Vec<(String, u32)>,
    pub tool_frequency: Vec<(String, u32)>,
    pub daily_activity: Vec<DailyActivity>,
    pub framework_usage: Vec<(String, u32)>,
    pub category_breakdown: Vec<(ConversationType, u32)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyActivity {
    pub date: DateTime<Utc>,
    pub conversations: u32,
    pub messages: u32,
    pub cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigSuggestion {
    pub project_name: String,
    pub detected_frameworks: Vec<String>,
    pub suggested_claude_md: String,
    pub recommended_commands: Vec<CommandTemplate>,
    pub recommended_agents: Vec<AgentTemplate>,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandTemplate {
    pub name: String,
    pub description: String,
    pub content: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTemplate {
    pub name: String,
    pub description: String,
    pub triggers: Vec<String>,
    pub tools: Vec<String>,
}