mod manifest;

pub use manifest::Manifest;

use crate::config::FeedEntry;
use crate::converter::{generate_filename, html_to_markdown};
use crate::storage::Storage;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use feed_rs::parser;
use std::sync::Arc;
use tracing::{debug, info, warn};

/// Processed article ready for storage
#[derive(Debug, Clone)]
pub struct Article {
    pub id: String,
    pub title: String,
    pub content: String,
    pub link: Option<String>,
    pub published: DateTime<Utc>,
    pub authors: Vec<String>,
}

/// Feed processor handles fetching, parsing, and storing RSS articles
pub struct FeedProcessor {
    storage: Arc<dyn Storage>,
    http_client: reqwest::Client,
}

impl FeedProcessor {
    pub fn new(storage: Arc<dyn Storage>) -> Self {
        let http_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("rust-rss/0.1.0")
            .build()
            .expect("Failed to build HTTP client");

        Self {
            storage,
            http_client,
        }
    }

    /// Process a single feed: fetch, parse, deduplicate, and save new articles
    pub async fn process_feed(&self, feed: &FeedEntry) -> Result<ProcessResult> {
        info!("Processing feed: {}", feed.name);

        // Load existing manifest (for deduplication)
        let manifest_key = format!("{}/.manifest.json", feed.name);
        let mut manifest = self.load_manifest(&manifest_key).await?;

        // Fetch and parse the RSS feed
        let articles = self.fetch_feed(&feed.feed_link).await?;
        info!("Fetched {} articles from {}", articles.len(), feed.name);

        // Filter out already-seen articles
        let new_articles: Vec<_> = articles
            .into_iter()
            .filter(|a| !manifest.has_seen(&a.id))
            .collect();

        info!(
            "Found {} new articles for {}",
            new_articles.len(),
            feed.name
        );

        // Save new articles
        let mut saved_count = 0;
        for article in &new_articles {
            match self.save_article(&feed.name, article).await {
                Ok(()) => {
                    manifest.mark_seen(&article.id);
                    saved_count += 1;
                }
                Err(e) => {
                    warn!("Failed to save article '{}': {}", article.title, e);
                }
            }
        }

        // Update manifest
        manifest.last_updated = Utc::now();
        self.save_manifest(&manifest_key, &manifest).await?;

        Ok(ProcessResult {
            feed_name: feed.name.clone(),
            total_fetched: new_articles.len() + manifest.seen_ids.len() - saved_count,
            new_saved: saved_count,
            skipped_duplicates: new_articles.len() - saved_count,
        })
    }

    /// Fetch and parse RSS/Atom feed
    async fn fetch_feed(&self, url: &str) -> Result<Vec<Article>> {
        debug!("Fetching feed: {}", url);

        let response = self
            .http_client
            .get(url)
            .send()
            .await
            .context(format!("Failed to fetch {}", url))?;

        let bytes = response
            .bytes()
            .await
            .context("Failed to read response body")?;

        let feed = parser::parse(&bytes[..]).context("Failed to parse feed")?;

        let articles: Vec<Article> = feed
            .entries
            .into_iter()
            .map(|entry| {
                // Extract ID (prefer GUID, fallback to link or title hash)
                let id = entry.id.clone();

                // Extract title
                let title = entry
                    .title
                    .map(|t| t.content)
                    .unwrap_or_else(|| "Untitled".to_string());

                // Extract content (prefer content, fallback to summary)
                let html_content = entry
                    .content
                    .and_then(|c| c.body)
                    .or_else(|| entry.summary.map(|s| s.content))
                    .unwrap_or_default();

                // Convert HTML to Markdown
                let content = html_to_markdown(&html_content);

                // Extract link
                let link = entry.links.first().map(|l| l.href.clone());

                // Extract published date
                let published = entry.published.or(entry.updated).unwrap_or_else(Utc::now);

                // Extract authors
                let authors: Vec<String> = entry.authors.into_iter().map(|a| a.name).collect();

                Article {
                    id,
                    title,
                    content,
                    link,
                    published,
                    authors,
                }
            })
            .collect();

        Ok(articles)
    }

    /// Save article to storage as Markdown
    async fn save_article(&self, feed_name: &str, article: &Article) -> Result<()> {
        let filename = generate_filename(&article.published, &article.title);
        let key = format!("{}/{}", feed_name, filename);

        // Build Markdown content with frontmatter
        let markdown = self.build_markdown(article);

        debug!("Saving article: {}", key);
        self.storage
            .put(&key, markdown.as_bytes(), Some("text/markdown"))
            .await?;

        Ok(())
    }

    /// Build full Markdown document with frontmatter
    fn build_markdown(&self, article: &Article) -> String {
        let mut md = String::new();

        // YAML frontmatter
        md.push_str("---\n");
        md.push_str(&format!(
            "title: \"{}\"\n",
            article.title.replace('"', "\\\"")
        ));
        md.push_str(&format!("date: {}\n", article.published.to_rfc3339()));
        if let Some(link) = &article.link {
            md.push_str(&format!("link: {}\n", link));
        }
        if !article.authors.is_empty() {
            md.push_str(&format!("authors: [{}]\n", article.authors.join(", ")));
        }
        md.push_str("---\n\n");

        // Title as H1
        md.push_str(&format!("# {}\n\n", article.title));

        // Original link
        if let Some(link) = &article.link {
            md.push_str(&format!("[Read original]({})\n\n", link));
        }

        // Content
        md.push_str(&article.content);

        md
    }

    /// Load manifest from storage
    async fn load_manifest(&self, key: &str) -> Result<Manifest> {
        match self.storage.get(key).await? {
            Some(bytes) => {
                let manifest: Manifest =
                    serde_json::from_slice(&bytes).context("Failed to parse manifest")?;
                Ok(manifest)
            }
            None => Ok(Manifest::new()),
        }
    }

    /// Save manifest to storage
    async fn save_manifest(&self, key: &str, manifest: &Manifest) -> Result<()> {
        let json = serde_json::to_string_pretty(manifest)?;
        self.storage
            .put(key, json.as_bytes(), Some("application/json"))
            .await?;
        Ok(())
    }
}

/// Result of processing a single feed
#[derive(Debug)]
pub struct ProcessResult {
    pub feed_name: String,
    pub total_fetched: usize,
    pub new_saved: usize,
    pub skipped_duplicates: usize,
}

impl std::fmt::Display for ProcessResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {} new, {} duplicates skipped",
            self.feed_name, self.new_saved, self.skipped_duplicates
        )
    }
}
