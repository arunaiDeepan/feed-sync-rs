use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Application configuration loaded from environment
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Is running as cron job (IS_CRON=true)
    pub is_cron: bool,
    /// Storage configuration
    pub storage: StorageConfig,
}

/// Storage backend configuration
#[derive(Debug, Clone)]
pub enum StorageConfig {
    Local {
        path: String,
    },
    S3 {
        endpoint: Option<String>,
        bucket: String,
        region: String,
        access_key: String,
        secret_key: String,
    },
}

/// Feed configuration file structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedConfig {
    #[serde(rename = "rss-feeds")]
    pub rss_feeds: Vec<FeedEntry>,
}

/// Individual feed entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedEntry {
    pub name: String,
    #[serde(rename = "feed-link")]
    pub feed_link: String,
}

impl AppConfig {
    /// Load configuration from environment variables
    pub fn from_env() -> Result<Self> {
        let is_cron = std::env::var("IS_CRON")
            .map(|v| v.to_lowercase() == "true" || v == "1")
            .unwrap_or(false);

        let storage_type = std::env::var("STORAGE_TYPE").unwrap_or_else(|_| "local".to_string());

        let storage = match storage_type.to_lowercase().as_str() {
            "s3" => StorageConfig::S3 {
                endpoint: std::env::var("S3_ENDPOINT").ok(),
                bucket: std::env::var("S3_BUCKET").context("S3_BUCKET not set")?,
                region: std::env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
                access_key: std::env::var("AWS_ACCESS_KEY_ID")
                    .context("AWS_ACCESS_KEY_ID not set")?,
                secret_key: std::env::var("AWS_SECRET_ACCESS_KEY")
                    .context("AWS_SECRET_ACCESS_KEY not set")?,
            },
            _ => StorageConfig::Local {
                path: std::env::var("LOCAL_PATH").unwrap_or_else(|_| "./data".to_string()),
            },
        };

        Ok(Self { is_cron, storage })
    }
}

impl FeedConfig {
    /// Load feed configuration from a local YAML file
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        let content = std::fs::read_to_string(path.as_ref())
            .context(format!("Failed to read {}", path.as_ref().display()))?;
        Self::from_yaml(&content)
    }

    /// Parse feed configuration from YAML string
    pub fn from_yaml(yaml: &str) -> Result<Self> {
        serde_yaml::from_str(yaml).context("Failed to parse feeds YAML")
    }

    /// Serialize to YAML
    pub fn to_yaml(&self) -> Result<String> {
        serde_yaml::to_string(self).context("Failed to serialize feeds to YAML")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_feeds_yaml() {
        let yaml = r#"
rss-feeds:
  - name: Pragmatic-engineer
    feed-link: https://blog.pragmaticengineer.com/rss/
  - name: Hacker-News
    feed-link: https://news.ycombinator.com/rss
"#;
        let config = FeedConfig::from_yaml(yaml).unwrap();
        assert_eq!(config.rss_feeds.len(), 2);
        assert_eq!(config.rss_feeds[0].name, "Pragmatic-engineer");
    }
}
