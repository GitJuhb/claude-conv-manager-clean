use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RedditPost {
    pub id: String,
    pub title: String,
    pub url: String,
    pub author: String,
    pub score: i32,
    pub num_comments: i32,
    pub created_utc: DateTime<Utc>,
    pub selftext: Option<String>,
    pub permalink: String,
    pub flair: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RedditResponse {
    data: RedditData,
}

#[derive(Debug, Deserialize)]
struct RedditData {
    children: Vec<RedditChild>,
}

#[derive(Debug, Deserialize)]
struct RedditChild {
    data: RedditPostData,
}

#[derive(Debug, Deserialize)]
struct RedditPostData {
    id: String,
    title: String,
    author: String,
    score: i32,
    num_comments: i32,
    created_utc: f64,
    selftext: Option<String>,
    permalink: String,
    url: String,
    link_flair_text: Option<String>,
}

pub struct RedditScraper {
    cache: Arc<Mutex<RedditCache>>,
    client: reqwest::Client,
    subreddit: String,
}

struct RedditCache {
    posts: Vec<RedditPost>,
    last_updated: Option<Instant>,
    cache_duration: Duration,
}

impl RedditScraper {
    pub fn new(subreddit: &str) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("Mozilla/5.0 (compatible; ClaudeConvManager/1.0; +https://github.com/user/claude-conv-manager)")
            .build()
            .unwrap();

        Self {
            cache: Arc::new(Mutex::new(RedditCache {
                posts: Vec::new(),
                last_updated: None,
                cache_duration: Duration::from_secs(3600), // 1 hour cache
            })),
            client,
            subreddit: subreddit.to_string(),
        }
    }

    pub async fn get_posts(&self, force_refresh: bool) -> Result<Vec<RedditPost>> {
        let mut cache = self.cache.lock().unwrap();
        
        // Check if cache is valid
        if !force_refresh {
            if let Some(last_updated) = cache.last_updated {
                if last_updated.elapsed() < cache.cache_duration {
                    log::info!("Returning cached Reddit posts ({} posts)", cache.posts.len());
                    return Ok(cache.posts.clone());
                }
            }
        }
        
        // Release lock before making network request
        drop(cache);
        
        // Fetch fresh posts
        log::info!("Fetching fresh Reddit posts from r/{}", self.subreddit);
        let posts = self.scrape_posts().await?;
        
        // Update cache
        let mut cache = self.cache.lock().unwrap();
        cache.posts = posts.clone();
        cache.last_updated = Some(Instant::now());
        
        log::info!("Cached {} Reddit posts", posts.len());
        Ok(posts)
    }

    async fn scrape_posts(&self) -> Result<Vec<RedditPost>> {
        // Reddit's JSON API endpoint
        let url = format!("https://www.reddit.com/r/{}.json?limit=50&raw_json=1", self.subreddit);
        
        let response = self.client
            .get(&url)
            .send()
            .await?;
        
        if !response.status().is_success() {
            return Err(anyhow::anyhow!("Reddit API returned status: {}", response.status()));
        }
        
        let reddit_response: RedditResponse = response.json().await?;
        
        let posts: Vec<RedditPost> = reddit_response.data.children
            .into_iter()
            .map(|child| {
                let data = child.data;
                RedditPost {
                    id: data.id,
                    title: data.title,
                    url: if data.url.starts_with("/r/") {
                        format!("https://www.reddit.com{}", data.url)
                    } else {
                        data.url
                    },
                    author: data.author,
                    score: data.score,
                    num_comments: data.num_comments,
                    created_utc: DateTime::from_timestamp(data.created_utc as i64, 0)
                        .unwrap_or_else(|| Utc::now()),
                    selftext: data.selftext.filter(|s| !s.is_empty()),
                    permalink: format!("https://www.reddit.com{}", data.permalink),
                    flair: data.link_flair_text,
                }
            })
            .collect();
        
        Ok(posts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_reddit_scraping() {
        let scraper = RedditScraper::new("ClaudeCode");
        let posts = scraper.get_posts(true).await.unwrap();
        
        assert!(!posts.is_empty());
        
        // Check first post has required fields
        if let Some(first) = posts.first() {
            assert!(!first.title.is_empty());
            assert!(!first.author.is_empty());
            assert!(first.permalink.starts_with("https://www.reddit.com/r/ClaudeCode/"));
        }
    }
}