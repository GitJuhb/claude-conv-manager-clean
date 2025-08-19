use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsArticle {
    pub id: String,
    pub title: String,
    pub url: String,
    pub date: DateTime<Utc>,
    pub category: String,
    pub description: String,
    pub image_url: Option<String>,
}

pub struct AnthropicNewsScraper {
    cache: Arc<Mutex<NewsCache>>,
    client: reqwest::Client,
}

struct NewsCache {
    articles: Vec<NewsArticle>,
    last_updated: Option<Instant>,
    cache_duration: Duration,
}

impl AnthropicNewsScraper {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("Mozilla/5.0 (compatible; ClaudeConvManager/1.0)")
            .build()
            .unwrap();

        Self {
            cache: Arc::new(Mutex::new(NewsCache {
                articles: Vec::new(),
                last_updated: None,
                cache_duration: Duration::from_secs(3600), // 1 hour cache
            })),
            client,
        }
    }

    pub async fn get_news(&self, force_refresh: bool) -> Result<Vec<NewsArticle>> {
        let mut cache = self.cache.lock().unwrap();
        
        // Check if cache is valid
        if !force_refresh {
            if let Some(last_updated) = cache.last_updated {
                if last_updated.elapsed() < cache.cache_duration {
                    log::info!("Returning cached Anthropic news ({} articles)", cache.articles.len());
                    return Ok(cache.articles.clone());
                }
            }
        }
        
        // Release lock before making network request
        drop(cache);
        
        // Fetch fresh news
        log::info!("Fetching fresh Anthropic news...");
        let articles = self.scrape_news().await?;
        
        // Update cache
        let mut cache = self.cache.lock().unwrap();
        cache.articles = articles.clone();
        cache.last_updated = Some(Instant::now());
        
        log::info!("Cached {} Anthropic news articles", articles.len());
        Ok(articles)
    }

    async fn scrape_news(&self) -> Result<Vec<NewsArticle>> {
        let url = "https://www.anthropic.com/news";
        let response = self.client.get(url).send().await?;
        let html = response.text().await?;
        
        let mut articles = Vec::new();
        
        // Parse the HTML to extract news articles
        // Look for article links and extract from the HTML structure
        let link_regex = regex::Regex::new(r#"href="/news/([^"]+)"#)?;
        let date_regex = regex::Regex::new(r#"(\w{3} \d{1,2}, \d{4})"#)?;
        
        // Find all article URLs first
        let mut seen_urls = HashMap::new();
        let mut article_data = Vec::new();
        
        for caps in link_regex.captures_iter(&html) {
            if let Some(slug_match) = caps.get(1) {
                let slug = slug_match.as_str();
                
                // Skip the main news page
                if slug.is_empty() {
                    continue;
                }
                
                let url = format!("/news/{}", slug);
                if seen_urls.contains_key(&url) {
                    continue;
                }
                seen_urls.insert(url.clone(), true);
                
                // Find the context around this link to extract title and metadata
                let link_start = caps.get(0).unwrap().start();
                let context_start = link_start.saturating_sub(2000);
                let context_end = link_start.saturating_add(2000).min(html.len());
                let context = &html[context_start..context_end];
                
                // Extract title - look for h3/h4 tags or bold text after the link
                let mut title = slug.replace("-", " ");
                
                // Try to find title in various patterns
                if let Some(title_match) = regex::Regex::new(&format!(r#"href="/news/{}"[^>]*>([^<]+)<"#, regex::escape(slug)))?.captures(context) {
                    if let Some(t) = title_match.get(1) {
                        let extracted_title = t.as_str().trim();
                        if !extracted_title.is_empty() && extracted_title.len() > 5 {
                            title = extracted_title.to_string();
                        }
                    }
                }
                
                // Alternative title pattern for card-based layouts
                if title == slug.replace("-", " ") {
                    if let Some(h3_match) = regex::Regex::new(r#"<h3[^>]*>([^<]+)</h3>"#)?.captures(context) {
                        if let Some(t) = h3_match.get(1) {
                            let extracted_title = t.as_str().trim();
                            if extracted_title.len() > 5 && !extracted_title.contains("className") {
                                title = extracted_title.to_string();
                            }
                        }
                    }
                }
                
                // Special case for known titles that don't extract well
                match slug {
                    "claude-opus-4-1" => title = "Introducing Claude Opus 4.1".to_string(),
                    "anthropic-raises-series-e-at-usd61-5b-post-money-valuation" => {
                        title = "Anthropic raises Series E at $61.5B post-money valuation".to_string()
                    },
                    "automate-security-reviews-with-claude-code" => {
                        title = "Automate security reviews with Claude Code".to_string()
                    },
                    "federal-government-departments-and-agencies-can-now-purchase-claude-through-the-gsa-schedule" => {
                        title = "Federal government departments and agencies can now purchase Claude through the GSA schedule".to_string()
                    },
                    "our-framework-for-developing-safe-and-trustworthy-agents" => {
                        title = "Our framework for developing safe and trustworthy agents".to_string()
                    },
                    "anthropic-signs-cms-health-tech-ecosystem-pledge-to-advance-healthcare-interoperability" => {
                        title = "Anthropic Signs CMS Health Tech Ecosystem Pledge to Advance Healthcare Interoperability".to_string()
                    },
                    "how-anthropic-teams-use-claude-code" => {
                        title = "How Anthropic teams use Claude Code".to_string()
                    },
                    "thoughts-on-america-s-ai-action-plan" => {
                        title = "Thoughts on America's AI Action Plan".to_string()
                    },
                    _ => {}
                }
                
                // Try to find date
                let mut date = Utc::now();
                if let Some(date_cap) = date_regex.captures(context) {
                    if let Some(date_str) = date_cap.get(1) {
                        // Parse date string like "Aug 6, 2025"
                        if let Ok(parsed_date) = chrono::NaiveDate::parse_from_str(
                            &date_str.as_str().replace(",", ""),
                            "%b %d %Y"
                        ) {
                            date = DateTime::from_naive_utc_and_offset(
                                parsed_date.and_hms_opt(0, 0, 0).unwrap(),
                                Utc
                            );
                        }
                    }
                }
                
                // Extract category from context
                let mut category = "General".to_string();
                let category_patterns = [
                    ("Announcements", "Announcements"),
                    ("Product", "Product"),
                    ("Policy", "Policy"),
                    ("Research", "Research"),
                    ("Case Study", "Case Study"),
                    ("Featured", "Featured"),
                ];
                
                for (pattern, cat) in &category_patterns {
                    if context.contains(pattern) {
                        category = cat.to_string();
                        break;
                    }
                }
                
                article_data.push((slug.to_string(), url, title, date, category));
            }
        }
        
        // Create articles from collected data
        for (id, url, title, date, category) in article_data {
            // Clean up title
            let clean_title = if title.chars().all(|c| c.is_lowercase() || c == ' ' || c == '-') {
                // Convert slug-like titles to proper case
                title.split_whitespace()
                    .map(|word| {
                        let mut chars = word.chars();
                        match chars.next() {
                            None => String::new(),
                            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                title
            };
            
            let article = NewsArticle {
                id,
                title: clean_title.clone(),
                url: format!("https://www.anthropic.com{}", url),
                date,
                category,
                description: format!("Read the latest update from Anthropic about {}", clean_title),
                image_url: None,
            };
            
            articles.push(article);
            
            // Limit to 50 most recent articles
            if articles.len() >= 50 {
                break;
            }
        }
        
        // Sort by date (newest first)
        articles.sort_by(|a, b| b.date.cmp(&a.date));
        
        log::info!("Scraped {} news articles from Anthropic", articles.len());
        
        Ok(articles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_news_scraping() {
        let scraper = AnthropicNewsScraper::new();
        let articles = scraper.get_news(true).await.unwrap();
        
        assert!(!articles.is_empty());
        assert!(articles.len() <= 50);
        
        // Check first article has required fields
        if let Some(first) = articles.first() {
            assert!(!first.title.is_empty());
            assert!(first.url.starts_with("https://www.anthropic.com/news/"));
            assert!(!first.category.is_empty());
        }
    }
}