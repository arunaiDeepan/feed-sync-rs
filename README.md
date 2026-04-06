# rust-rss

High-performance RSS feed fetcher with S3/Local storage support, deduplication, and Markdown output.

## Features

- **Multiple Storage Backends**: Local filesystem or S3-compatible (AWS S3, MinIO, IBM COS, GCP GCS)
- **Deduplication**: Per-feed manifest tracks seen articles, avoids re-processing
- **Markdown Output**: Converts HTML content to clean Markdown for smaller file sizes
- **CLI & CronJob Modes**: Interactive CLI or headless K8s CronJob mode
- **Parallel Feed Processing**: Fast execution across multiple feeds

## Installation

```bash
cargo build --release
```

## Usage

### CLI Mode

```bash
# Sync all feeds from config file
cargo run --release -- sync --config feeds.yaml

# Fetch a single feed
cargo run --release -- fetch --name "HN" --url "https://news.ycombinator.com/rss"

# List articles for a feed
cargo run --release -- list --feed "HN"
```

### CronJob Mode

Set environment variables and run:

```bash
IS_CRON=true STORAGE_TYPE=s3 cargo run --release
```

In cron mode, the tool reads `feeds.yaml` from the storage bucket root.

## Configuration

### Environment Variables

| Variable | Description | Default |
| ---------- | ------------- | --------- |
| `IS_CRON` | Enable cron mode (reads config from storage) | `false` |
| `STORAGE_TYPE` | `local` or `s3` | `local` |
| `LOCAL_PATH` | Base path for local storage | `./data` |
| `S3_ENDPOINT` | S3 endpoint URL (for MinIO, etc.) | - |
| `S3_BUCKET` | S3 bucket name | - |
| `S3_REGION` | AWS region | `us-east-1` |
| `AWS_ACCESS_KEY_ID` | S3 access key | - |
| `AWS_SECRET_ACCESS_KEY` | S3 secret key | - |

### feeds.yaml

```yaml
rss-feeds:
  - name: Hacker-News
    feed-link: https://news.ycombinator.com/rss
  - name: Rust-Blog
    feed-link: https://blog.rust-lang.org/feed.xml
```

## Storage Structure

```txt
bucket/
├── feeds.yaml              # Feed config (for cron mode)
├── Hacker-News/
│   ├── .manifest.json      # Deduplication tracking
│   ├── 2026-01-24_article-title.md
│   └── ...
└── Rust-Blog/
    ├── .manifest.json
    └── ...
```

## Output Format

Articles are saved as Markdown with YAML frontmatter:

```markdown
---
title: "Article Title"
date: 2026-01-24T12:00:00Z
link: https://example.com/article
authors: [Author Name]
---

# Article Title

[Read original](https://example.com/article)

Article content converted to Markdown...
```

## K8s CronJob Example

```yaml
apiVersion: batch/v1
kind: CronJob
metadata:
  name: rss-fetcher
spec:
  schedule: "0 */6 * * *"  # Every 6 hours
  jobTemplate:
    spec:
      template:
        spec:
          containers:
          - name: rss-fetcher
            image: your-registry/rust-rss:latest
            env:
            - name: IS_CRON
              value: "true"
            - name: STORAGE_TYPE
              value: "s3"
            - name: S3_BUCKET
              value: "rss-feeds"
            - name: S3_ENDPOINT
              value: "https://s3.example.com"
            - name: AWS_ACCESS_KEY_ID
              valueFrom:
                secretKeyRef:
                  name: s3-credentials
                  key: access-key
            - name: AWS_SECRET_ACCESS_KEY
              valueFrom:
                secretKeyRef:
                  name: s3-credentials
                  key: secret-key
          restartPolicy: OnFailure
```

## Web App Integration

To integrate with a web app:

1. Web app writes `feeds.yaml` to the S3 bucket root
2. CronJob reads `feeds.yaml` at startup
3. Zero coupling between web app and cron - fully stateless

---

*Note: This project was partially generated with AI (vibecoded).*
