use crate::models::{ConversationMetadata, Project};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, serde::Serialize)]
pub struct ConversationLink {
    pub source_id: String,
    pub target_id: String,
    pub link_type: LinkType,
    pub confidence: f32,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub enum LinkType {
    DirectContinuation,  // Same project, continued session
    RelatedFeature,      // Same project, different feature
    SharedContext,       // References same files/concepts
    EvolutionPhase,      // Project evolution (v1 -> v2)
    BugFix,             // Fixing issues from previous conversation
    RefactoringSession,  // Refactoring previous work
}

pub struct ConversationLinker;

impl ConversationLinker {
    pub fn new() -> Self {
        Self
    }
    
    /// Detect links between all conversations
    pub fn detect_links(
        &self,
        conversations: &HashMap<String, ConversationMetadata>,
    ) -> Vec<ConversationLink> {
        let mut links = Vec::new();
        
        // First, add all manual links with 100% confidence
        for (id, meta) in conversations.iter() {
            for manual_link in &meta.manual_links {
                links.push(ConversationLink {
                    source_id: id.clone(),
                    target_id: manual_link.target_id.clone(),
                    link_type: LinkType::DirectContinuation, // Manual links are always direct
                    confidence: 1.0, // 100% confidence for manual links
                    evidence: vec![
                        format!("Manually linked by user"),
                        manual_link.notes.clone().unwrap_or_else(|| "User-defined relationship".to_string()),
                    ],
                });
            }
        }
        
        // Then do automatic detection
        let conv_list: Vec<_> = conversations.iter().collect();
        
        // Compare each conversation with others
        for i in 0..conv_list.len() {
            for j in i + 1..conv_list.len() {
                let (id1, meta1) = conv_list[i];
                let (id2, meta2) = conv_list[j];
                
                if let Some(link) = self.analyze_pair(id1, meta1, id2, meta2) {
                    links.push(link);
                }
            }
        }
        
        links
    }
    
    /// Analyze two conversations for potential links
    fn analyze_pair(
        &self,
        id1: &str,
        meta1: &ConversationMetadata,
        id2: &str,
        meta2: &ConversationMetadata,
    ) -> Option<ConversationLink> {
        let mut evidence = Vec::new();
        let mut confidence = 0.0;
        let mut link_type = LinkType::SharedContext;
        
        // Check project match
        if meta1.project.name == meta2.project.name {
            confidence += 0.4;
            evidence.push(format!("Same project: {}", meta1.project.name));
            
            // Check if it's a direct continuation (close in time)
            let time_diff = (meta1.timestamp - meta2.timestamp).num_hours().abs();
            if time_diff < 24 {
                confidence += 0.2;
                link_type = LinkType::DirectContinuation;
                evidence.push(format!("Close in time: {} hours apart", time_diff));
            }
        }
        
        // Check shared files
        let files1: HashSet<_> = meta1.files_mentioned.iter().collect();
        let files2: HashSet<_> = meta2.files_mentioned.iter().collect();
        let shared_files: Vec<_> = files1.intersection(&files2).collect();
        
        if !shared_files.is_empty() {
            confidence += 0.1 * shared_files.len().min(3) as f32;
            evidence.push(format!("{} shared files", shared_files.len()));
            
            // Sample shared files
            for (i, file) in shared_files.iter().take(3).enumerate() {
                evidence.push(format!("  - {}", file.display()));
            }
        }
        
        // Check shared tools
        let tools1: HashSet<_> = meta1.tools_used.iter().map(|t| &t.name).collect();
        let tools2: HashSet<_> = meta2.tools_used.iter().map(|t| &t.name).collect();
        let shared_tools: Vec<_> = tools1.intersection(&tools2).collect();
        
        if shared_tools.len() > 3 {
            confidence += 0.1;
            evidence.push(format!("{} shared tools", shared_tools.len()));
        }
        
        // Check category similarity
        if std::mem::discriminant(&meta1.category) == std::mem::discriminant(&meta2.category) {
            confidence += 0.05;
            evidence.push(format!("Same category: {:?}", meta1.category));
        }
        
        // Check for bug fix patterns
        if let Some(summary1) = &meta1.enhanced_summary {
            if let Some(summary2) = &meta2.enhanced_summary {
                if (summary1.contains("error") || summary1.contains("bug") || summary1.contains("fix")) &&
                   (summary2.contains("error") || summary2.contains("bug") || summary2.contains("fix")) &&
                   meta1.project.name == meta2.project.name {
                    link_type = LinkType::BugFix;
                    confidence += 0.1;
                    evidence.push("Both involve error/bug fixing".to_string());
                }
                
                // Check for refactoring patterns
                if (summary1.contains("refactor") || summary1.contains("improve") || summary1.contains("optimize")) &&
                   (summary2.contains("refactor") || summary2.contains("improve") || summary2.contains("optimize")) &&
                   meta1.project.name == meta2.project.name {
                    link_type = LinkType::RefactoringSession;
                    confidence += 0.1;
                    evidence.push("Both involve refactoring/improvements".to_string());
                }
            }
        }
        
        // Check for evolution patterns (v1 -> v2, etc)
        if meta1.project.name.contains(&meta2.project.name) || meta2.project.name.contains(&meta1.project.name) {
            if meta1.project.name != meta2.project.name {
                link_type = LinkType::EvolutionPhase;
                confidence += 0.15;
                evidence.push("Project name evolution detected".to_string());
            }
        }
        
        // Only create a link if confidence is high enough
        if confidence >= 0.3 {
            // Determine which conversation is source (earlier) and target (later)
            let (source_id, target_id) = if meta1.timestamp < meta2.timestamp {
                (id1.to_string(), id2.to_string())
            } else {
                (id2.to_string(), id1.to_string())
            };
            
            Some(ConversationLink {
                source_id,
                target_id,
                link_type,
                confidence,
                evidence,
            })
        } else {
            None
        }
    }
    
    /// Find conversations that continue a specific project
    pub fn find_project_chain(
        &self,
        project_name: &str,
        conversations: &HashMap<String, ConversationMetadata>,
    ) -> Vec<String> {
        let mut chain = Vec::new();
        
        // Find all conversations for this project
        let mut project_convs: Vec<_> = conversations
            .iter()
            .filter(|(_, meta)| meta.project.name == project_name)
            .collect();
        
        // Sort by timestamp
        project_convs.sort_by_key(|(_, meta)| meta.timestamp);
        
        // Return the IDs in chronological order
        for (id, _) in project_convs {
            chain.push(id.clone());
        }
        
        chain
    }
    
    /// Get suggestions for continuing a project
    pub fn get_continuation_context(
        &self,
        current_id: &str,
        conversations: &HashMap<String, ConversationMetadata>,
        links: &[ConversationLink],
    ) -> ContinuationContext {
        let mut context = ContinuationContext {
            previous_conversations: Vec::new(),
            accumulated_files: HashSet::new(),
            accumulated_tools: HashSet::new(),
            known_issues: Vec::new(),
            project_phase: String::new(),
        };
        
        // Find all links related to this conversation
        let related_links: Vec<_> = links
            .iter()
            .filter(|l| l.target_id == current_id || l.source_id == current_id)
            .collect();
        
        // Get the current conversation
        if let Some(current_meta) = conversations.get(current_id) {
            context.project_phase = format!("Working on: {}", current_meta.project.name);
            
            // Find all conversations in the same project chain
            let chain = self.find_project_chain(&current_meta.project.name, conversations);
            
            for conv_id in &chain {
                if conv_id != current_id {
                    if let Some(meta) = conversations.get(conv_id) {
                        // Add to previous conversations
                        context.previous_conversations.push(conv_id.clone());
                        
                        // Accumulate files
                        for file in &meta.files_mentioned {
                            context.accumulated_files.insert(file.clone());
                        }
                        
                        // Accumulate tools
                        for tool in &meta.tools_used {
                            context.accumulated_tools.insert(tool.name.clone());
                        }
                        
                        // Extract known issues from summaries
                        if let Some(summary) = &meta.enhanced_summary {
                            if summary.contains("TODO") || summary.contains("FIXME") || summary.contains("issue") {
                                context.known_issues.push(format!(
                                    "From {}: Check for unresolved TODOs or issues",
                                    conv_id
                                ));
                            }
                        }
                    }
                }
            }
        }
        
        context
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ContinuationContext {
    pub previous_conversations: Vec<String>,
    pub accumulated_files: HashSet<std::path::PathBuf>,
    pub accumulated_tools: HashSet<String>,
    pub known_issues: Vec<String>,
    pub project_phase: String,
}

/// Group conversations by project for visualization
pub fn group_by_project(
    conversations: &HashMap<String, ConversationMetadata>,
) -> HashMap<String, Vec<String>> {
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    
    for (id, meta) in conversations {
        groups
            .entry(meta.project.name.clone())
            .or_insert_with(Vec::new)
            .push(id.clone());
    }
    
    // Sort each group by timestamp
    for (project, ids) in groups.iter_mut() {
        ids.sort_by_key(|id| {
            conversations.get(id).map(|m| m.timestamp).unwrap_or_default()
        });
    }
    
    groups
}