use super::Storage;
use anyhow::{Context, Result};
use async_trait::async_trait;
use s3::bucket::Bucket;
use s3::creds::Credentials;
use s3::region::Region;
use tracing::debug;

/// S3-compatible storage implementation
/// Works with AWS S3, MinIO, IBM COS, GCP GCS, etc.
pub struct S3Storage {
    bucket: Box<Bucket>,
}

impl S3Storage {
    /// Create new S3 storage client
    ///
    /// # Arguments
    /// * `endpoint` - S3-compatible endpoint URL (e.g., "http://localhost:9000" for MinIO)
    /// * `bucket` - Bucket name
    /// * `region` - AWS region
    /// * `access_key` - Access key ID
    /// * `secret_key` - Secret access key
    pub async fn new(
        endpoint: Option<&str>,
        bucket_name: &str,
        region: &str,
        access_key: &str,
        secret_key: &str,
    ) -> Result<Self> {
        let credentials = Credentials::new(Some(access_key), Some(secret_key), None, None, None)?;

        let region = match endpoint {
            Some(ep) => Region::Custom {
                region: region.to_string(),
                endpoint: ep.to_string(),
            },
            None => region.parse().unwrap_or(Region::UsEast1),
        };

        let bucket = Bucket::new(bucket_name, region, credentials)?.with_path_style();

        Ok(Self { bucket })
    }

    /// Create from environment variables
    pub async fn from_env() -> Result<Self> {
        let endpoint = std::env::var("S3_ENDPOINT").ok();
        let bucket = std::env::var("S3_BUCKET").context("S3_BUCKET not set")?;
        let region = std::env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".to_string());
        let access_key = std::env::var("AWS_ACCESS_KEY_ID").context("AWS_ACCESS_KEY_ID not set")?;
        let secret_key =
            std::env::var("AWS_SECRET_ACCESS_KEY").context("AWS_SECRET_ACCESS_KEY not set")?;

        Self::new(
            endpoint.as_deref(),
            &bucket,
            &region,
            &access_key,
            &secret_key,
        )
        .await
    }
}

#[async_trait]
impl Storage for S3Storage {
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        debug!("S3 GET: {}/{}", self.bucket.name(), key);

        match self.bucket.get_object(key).await {
            Ok(response) => {
                if response.status_code() == 200 {
                    Ok(Some(response.to_vec()))
                } else if response.status_code() == 404 {
                    Ok(None)
                } else {
                    anyhow::bail!(
                        "S3 GET failed with status {}: {}",
                        response.status_code(),
                        key
                    );
                }
            }
            Err(e) => {
                let err_str = e.to_string();
                if err_str.contains("404") || err_str.contains("NoSuchKey") {
                    Ok(None)
                } else {
                    Err(e).context(format!("Failed to get {}", key))
                }
            }
        }
    }

    async fn put(&self, key: &str, content: &[u8], content_type: Option<&str>) -> Result<()> {
        debug!("S3 PUT: {}/{}", self.bucket.name(), key);

        let ct = content_type.unwrap_or("application/octet-stream");

        self.bucket
            .put_object_with_content_type(key, content, ct)
            .await
            .context(format!("Failed to put {}", key))?;

        Ok(())
    }

    async fn exists(&self, key: &str) -> Result<bool> {
        debug!("S3 HEAD: {}/{}", self.bucket.name(), key);

        match self.bucket.head_object(key).await {
            Ok((_, code)) => Ok(code == 200),
            Err(e) => {
                let err_str = e.to_string();
                if err_str.contains("404") || err_str.contains("NotFound") {
                    Ok(false)
                } else {
                    Err(e).context(format!("Failed to head {}", key))
                }
            }
        }
    }

    async fn delete(&self, key: &str) -> Result<()> {
        debug!("S3 DELETE: {}/{}", self.bucket.name(), key);

        self.bucket
            .delete_object(key)
            .await
            .context(format!("Failed to delete {}", key))?;

        Ok(())
    }

    async fn list(&self, prefix: &str) -> Result<Vec<String>> {
        debug!("S3 LIST: {}/{}", self.bucket.name(), prefix);

        let results = self
            .bucket
            .list(prefix.to_string(), None)
            .await
            .context(format!("Failed to list {}", prefix))?;

        let mut entries = Vec::new();
        for result in results {
            for object in result.contents {
                entries.push(object.key);
            }
        }

        Ok(entries)
    }
}
