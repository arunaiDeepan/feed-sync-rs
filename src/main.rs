use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use rust_rss::{
    config::{AppConfig, FeedConfig, StorageConfig},
    feed::FeedProcessor,
    storage::{LocalStorage, S3Storage, Storage},
};
use std::sync::Arc;
use tokio::task::JoinSet;
use tracing::{error, info};
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Parser)]
#[command(name = "rust-rss")]
#[command(about = "RSS feed fetcher with S3/Local storage support", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Sync all feeds from configuration
    Sync {
        /// Path to feeds.yaml configuration file (ignored in cron mode)
        #[arg(short, long, default_value = "feeds.yaml")]
        config: String,
    },
    /// Sync a single feed by URL
    Fetch {
        /// Feed name (used as directory name)
        #[arg(short, long)]
        name: String,
        /// Feed URL
        #[arg(short, long)]
        url: String,
    },
    /// List all articles for a feed or list configured feeds
    #[command(visible_alias = "ls")]
    #[command(group(
        clap::ArgGroup::new("list_mode")
            .required(true)
            .args(["feed", "feeds"]),
    ))]
    List {
        /// Name of the feed to list articles for (e.g., --feed aws-blog)
        #[arg(long)]
        feed: Option<String>,
        
        /// List all configured feed names as bullet points
        #[arg(long)]
        feeds: bool,
        
        /// Path to feeds.yaml configuration file (ignored in cron mode)
        #[arg(short, long, default_value = "feeds.yaml")]
        config: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load .env file if present
    let _ = dotenvy::dotenv();

    // Load app configuration
    let app_config = AppConfig::from_env()?;

    // Setup logging
    setup_logging(app_config.is_cron);

    info!(
        "Starting rust-rss (mode: {})",
        if app_config.is_cron { "cron" } else { "cli" }
    );

    // Create storage backend
    let storage = create_storage(&app_config.storage).await?;

    // Run based on mode
    if app_config.is_cron {
        run_cron_mode(storage).await
    } else {
        let cli = Cli::parse();
        run_cli_mode(cli, storage).await
    }
}

/// Setup logging based on mode
fn setup_logging(is_cron: bool) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    if is_cron {
        // JSON logging for K8s/cloud environments
        fmt()
            .with_env_filter(filter)
            .json()
            .with_target(false)
            .init();
    } else {
        // Human-readable logging for CLI
        fmt()
            .with_env_filter(filter)
            .with_target(false)
            .with_level(true)
            .init();
    }
}

/// Create storage backend from configuration
async fn create_storage(config: &StorageConfig) -> Result<Arc<dyn Storage>> {
    match config {
        StorageConfig::Local { path } => {
            info!("Using local storage: {}", path);
            Ok(Arc::new(LocalStorage::new(path)))
        }
        StorageConfig::S3 {
            endpoint,
            bucket,
            region,
            access_key,
            secret_key,
        } => {
            info!(
                "Using S3 storage: {}{}",
                endpoint.as_deref().unwrap_or("AWS"),
                format!("/{}", bucket)
            );
            let storage =
                S3Storage::new(endpoint.as_deref(), bucket, region, access_key, secret_key).await?;
            Ok(Arc::new(storage))
        }
    }
}

/// Run in cron mode: load feeds from storage and process all
async fn run_cron_mode(storage: Arc<dyn Storage>) -> Result<()> {
    info!("Running in cron mode");

    // Load feeds.yaml from storage
    let feeds_yaml = storage
        .get("feeds.yaml")
        .await?
        .context("feeds.yaml not found in storage - upload it first")?;

    let feeds_yaml = String::from_utf8(feeds_yaml).context("Invalid UTF-8 in feeds.yaml")?;

    let feed_config = FeedConfig::from_yaml(&feeds_yaml)?;
    info!("Loaded {} feeds from storage", feed_config.rss_feeds.len());

    // Process all feeds concurrently
    let processor = Arc::new(FeedProcessor::new(storage));
    let mut tasks = JoinSet::new();

    for feed in feed_config.rss_feeds {
        let processor = Arc::clone(&processor);
        tasks.spawn(async move { processor.process_feed(&feed).await });
    }

    let mut total_new = 0;
    let mut total_errors = 0;

    while let Some(result) = tasks.join_next().await {
        match result {
            Ok(Ok(result)) => {
                info!("{}", result);
                total_new += result.new_saved;
            }
            Ok(Err(e)) => {
                error!("Feed processing failed: {}", e);
                total_errors += 1;
            }
            Err(e) => {
                error!("Task panicked: {}", e);
                total_errors += 1;
            }
        }
    }

    info!(
        "Cron job complete: {} new articles, {} errors",
        total_new, total_errors
    );

    if total_errors > 0 {
        std::process::exit(1);
    }

    Ok(())
}

/// Run in CLI mode with subcommands
async fn run_cli_mode(cli: Cli, storage: Arc<dyn Storage>) -> Result<()> {
    let processor = Arc::new(FeedProcessor::new(Arc::clone(&storage)));

    match cli.command {
        Commands::Sync { config } => {
            let feed_config =
                FeedConfig::from_file(&config).context(format!("Failed to load {}", config))?;

            info!("Syncing {} feeds", feed_config.rss_feeds.len());

            // Process all feeds concurrently
            let mut tasks = JoinSet::new();

            for feed in feed_config.rss_feeds {
                let processor = Arc::clone(&processor);
                tasks.spawn(async move {
                    let name = feed.name.clone();
                    (name, processor.process_feed(&feed).await)
                });
            }

            while let Some(result) = tasks.join_next().await {
                match result {
                    Ok((_, Ok(result))) => println!("✓ {}", result),
                    Ok((name, Err(e))) => eprintln!("✗ {}: {}", name, e),
                    Err(e) => eprintln!("✗ task panicked: {}", e),
                }
            }
        }
        Commands::Fetch { name, url } => {
            let feed = rust_rss::FeedEntry {
                name: name.clone(),
                feed_link: url,
            };

            match processor.process_feed(&feed).await {
                Ok(result) => println!("✓ {}", result),
                Err(e) => {
                    eprintln!("✗ {}: {}", name, e);
                    std::process::exit(1);
                }
            }
        }
        Commands::List { feed, feeds, config } => {
            if feeds {
                let feed_config =
                    FeedConfig::from_file(&config).context(format!("Failed to load {}", config))?;
                
                println!("Configured feeds:");
                for feed_item in feed_config.rss_feeds {
                    println!("  - {}", feed_item.name);
                }
                return Ok(());
            }

            if let Some(feed_name) = feed {
                let articles = storage.list(&format!("{}/", feed_name)).await?;
                let articles: Vec<_> = articles
                    .iter()
                    .filter(|a| a.ends_with(".md") && !a.contains(".manifest"))
                    .collect();

                if articles.is_empty() {
                    println!("No articles found for feed: {}", feed_name);
                } else {
                    println!("Articles in {}:", feed_name);
                    for article in articles {
                        println!("  - {}", article);
                    }
                }
            } else {
                eprintln!("error: please provide either --feed <name> or --feeds");
                std::process::exit(1);
            }
        }
    }

    Ok(())
}
