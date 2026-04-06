mod local;
mod s3;

pub use local::LocalStorage;
pub use s3::S3Storage;

use anyhow::Result;
use async_trait::async_trait;

/// Abstract storage interface for both local filesystem and S3-compatible storage
#[async_trait]
pub trait Storage: Send + Sync {
    /// Get object content as bytes
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;

    /// Put object content
    async fn put(&self, key: &str, content: &[u8], content_type: Option<&str>) -> Result<()>;

    /// Check if object exists
    async fn exists(&self, key: &str) -> Result<bool>;

    /// Delete an object
    async fn delete(&self, key: &str) -> Result<()>;

    /// List objects with a prefix
    async fn list(&self, prefix: &str) -> Result<Vec<String>>;
}
