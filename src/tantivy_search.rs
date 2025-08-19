use anyhow::Result;
use tantivy::{schema::*, Index, IndexWriter, ReloadPolicy, TantivyDocument};
use tantivy::collector::TopDocs;
use tantivy::query::QueryParser;
use tantivy::directory::MmapDirectory;
use std::path::Path;
use crate::models::ConversationMetadata;

pub struct TantivySearch {
    index: Index,
    writer: IndexWriter,
    id_field: Field,
    title_field: Field,
    content_field: Field,
    project_field: Field,
    category_field: Field,
    tools_field: Field,
    files_field: Field,
    commands_field: Field,
    frameworks_field: Field,
    cost_field: Field,
    timestamp_field: Field,
}

impl TantivySearch {
    pub fn new(index_path: &Path) -> Result<Self> {
        // Create schema
        let mut schema_builder = Schema::builder();
        
        // Stored fields
        let id_field = schema_builder.add_text_field("id", STRING | STORED);
        let title_field = schema_builder.add_text_field("title", TEXT | STORED);
        let content_field = schema_builder.add_text_field("content", TEXT | STORED);
        let project_field = schema_builder.add_text_field("project", STRING | STORED | FAST);
        let category_field = schema_builder.add_text_field("category", STRING | STORED | FAST);
        let tools_field = schema_builder.add_text_field("tools", TEXT);
        let files_field = schema_builder.add_text_field("files", TEXT);
        let commands_field = schema_builder.add_text_field("commands", TEXT | STORED);
        let frameworks_field = schema_builder.add_text_field("frameworks", TEXT | STORED);
        let cost_field = schema_builder.add_f64_field("cost", STORED | FAST);
        let timestamp_field = schema_builder.add_u64_field("timestamp", STORED | FAST);
        
        let schema = schema_builder.build();
        
        // Create or open index
        let index = if index_path.exists() {
            let dir = MmapDirectory::open(index_path)?;
            Index::open(dir)?
        } else {
            std::fs::create_dir_all(index_path)?;
            let _dir = MmapDirectory::open(index_path)?;
            Index::create_in_dir(index_path, schema.clone())?
        };
        
        let writer = index.writer(50_000_000)?; // 50MB heap
        
        Ok(Self {
            index,
            writer,
            id_field,
            title_field,
            content_field,
            project_field,
            category_field,
            tools_field,
            files_field,
            commands_field,
            frameworks_field,
            cost_field,
            timestamp_field,
        })
    }
    
    pub fn index_conversation(&mut self, metadata: &ConversationMetadata, content: String) -> Result<()> {
        let mut doc = TantivyDocument::default();
        
        doc.add_text(self.id_field, &metadata.id);
        doc.add_text(self.title_field, metadata.user_name.as_ref().unwrap_or(&metadata.generated_name));
        doc.add_text(self.content_field, &content);
        doc.add_text(self.project_field, &metadata.project.name);
        doc.add_text(self.category_field, &format!("{:?}", metadata.category));
        
        // Index tools used
        let tools_text = metadata.tools_used
            .iter()
            .map(|t| t.name.clone())
            .collect::<Vec<_>>()
            .join(" ");
        doc.add_text(self.tools_field, &tools_text);
        
        // Index files mentioned
        let files_text = metadata.files_mentioned
            .iter()
            .filter_map(|p| p.to_str())
            .collect::<Vec<_>>()
            .join(" ");
        doc.add_text(self.files_field, &files_text);
        
        // Index commands used
        let commands_text = metadata.commands_used
            .iter()
            .map(|c| c.command.clone())
            .collect::<Vec<_>>()
            .join(" ");
        doc.add_text(self.commands_field, &commands_text);
        
        // Index frameworks detected
        let frameworks_text = metadata.framework_patterns
            .iter()
            .map(|f| f.name.clone())
            .collect::<Vec<_>>()
            .join(" ");
        doc.add_text(self.frameworks_field, &frameworks_text);
        
        // Add cost
        doc.add_f64(self.cost_field, metadata.total_cost.total_cost_usd);
        
        // Add timestamp
        doc.add_u64(self.timestamp_field, metadata.timestamp.timestamp() as u64);
        
        self.writer.add_document(doc)?;
        Ok(())
    }
    
    pub fn commit(&mut self) -> Result<()> {
        self.writer.commit()?;
        Ok(())
    }
    
    pub fn search(&self, query_str: &str, limit: usize, project_filter: Option<&str>) -> Result<Vec<(String, f32, String)>> {
        let reader = self.index
            .reader_builder()
            .reload_policy(ReloadPolicy::OnCommitWithDelay)
            .try_into()?;
        
        let searcher = reader.searcher();
        
        // Build query
        let query_parser = QueryParser::for_index(&self.index, vec![
            self.title_field,
            self.content_field,
            self.tools_field,
            self.files_field,
            self.commands_field,
            self.frameworks_field,
        ]);
        
        let mut final_query_str = query_str.to_string();
        
        // Add project filter if specified
        if let Some(project) = project_filter {
            final_query_str = format!("({}) AND project:\"{}\"", query_str, project);
        }
        
        let query = query_parser.parse_query(&final_query_str)?;
        let top_docs = TopDocs::with_limit(limit);
        
        let results = searcher.search(&query, &top_docs)?;
        
        let mut output = Vec::new();
        
        for (score, doc_address) in results {
            let retrieved_doc: TantivyDocument = searcher.doc(doc_address)?;
            
            let id = retrieved_doc
                .get_first(self.id_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
                
            let title = retrieved_doc
                .get_first(self.title_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
                
            let content = retrieved_doc
                .get_first(self.content_field)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            
            // Extract snippet
            let snippet = if let Some(pos) = content.to_lowercase().find(&query_str.to_lowercase()) {
                let start = pos.saturating_sub(50);
                let end = (pos + query_str.len() + 50).min(content.len());
                format!("...{}...", &content[start..end])
            } else {
                title
            };
            
            output.push((id, score, snippet));
        }
        
        Ok(output)
    }
    
    pub fn clear(&mut self) -> Result<()> {
        // Delete all documents by creating a new index writer
        // This is the most efficient way to clear all documents
        drop(self.writer.rollback()?);
        self.writer = self.index.writer(50_000_000)?; // 50MB heap
        Ok(())
    }
}