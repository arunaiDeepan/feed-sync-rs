use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Manifest for tracking seen articles per feed
/// Stored as .manifest.json in each feed's directory
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// Last time this manifest was updated
    pub last_updated: DateTime<Utc>,
    /// Set of article IDs that have been processed
    #[serde(default)]
    pub seen_ids: HashSet<String>,
}

impl Manifest {
    /// Create a new empty manifest
    pub fn new() -> Self {
        Self {
            last_updated: Utc::now(),
            seen_ids: HashSet::new(),
        }
    }

    /// Check if an article ID has been seen
    pub fn has_seen(&self, id: &str) -> bool {
        self.seen_ids.contains(id)
    }

    /// Mark an article ID as seen
    pub fn mark_seen(&mut self, id: &str) {
        self.seen_ids.insert(id.to_string());
    }

    /// Get the number of seen articles
    pub fn len(&self) -> usize {
        self.seen_ids.len()
    }

    /// Check if manifest is empty
    pub fn is_empty(&self) -> bool {
        self.seen_ids.is_empty()
    }
}

impl Default for Manifest {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_manifest_dedup() {
        let mut manifest = Manifest::new();

        assert!(!manifest.has_seen("article-1"));

        manifest.mark_seen("article-1");
        assert!(manifest.has_seen("article-1"));
        assert!(!manifest.has_seen("article-2"));

        assert_eq!(manifest.len(), 1);
    }

    #[test]
    fn test_manifest_serialization() {
        let mut manifest = Manifest::new();
        manifest.mark_seen("test-id");

        let json = serde_json::to_string(&manifest).unwrap();
        let parsed: Manifest = serde_json::from_str(&json).unwrap();

        assert!(parsed.has_seen("test-id"));
    }
}
