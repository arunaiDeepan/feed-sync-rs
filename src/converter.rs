/// Convert HTML content to Markdown
///
/// This strips HTML tags and converts to clean Markdown format
/// for smaller file sizes and better readability.
pub fn html_to_markdown(html: &str) -> String {
    // Use html2md for conversion
    let markdown = html2md::parse_html(html);

    // Clean up excessive whitespace
    clean_markdown(&markdown)
}

/// Clean up markdown by removing excessive whitespace
fn clean_markdown(md: &str) -> String {
    let mut result = String::with_capacity(md.len());
    let mut prev_empty = false;

    for line in md.lines() {
        let trimmed = line.trim();

        if trimmed.is_empty() {
            if !prev_empty {
                result.push('\n');
                prev_empty = true;
            }
        } else {
            result.push_str(trimmed);
            result.push('\n');
            prev_empty = false;
        }
    }

    result.trim().to_string()
}

/// Generate a URL-safe slug from a title
pub fn slugify(title: &str) -> String {
    slug::slugify(title)
}

/// Generate filename from date and title
/// Format: YYYY-MM-DD_slugified-title.md
pub fn generate_filename(date: &chrono::DateTime<chrono::Utc>, title: &str) -> String {
    let date_str = date.format("%Y-%m-%d").to_string();
    let slug = slugify(title);

    // Limit slug length to prevent overly long filenames
    let slug = if slug.len() > 100 {
        slug[..100].to_string()
    } else {
        slug
    };

    format!("{}_{}.md", date_str, slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_html_to_markdown() {
        let html = "<h1>Title</h1><p>Hello <strong>world</strong>!</p>";
        let md = html_to_markdown(html);
        assert!(md.contains("Title"));
        assert!(md.contains("**world**"));
    }

    #[test]
    fn test_slugify() {
        assert_eq!(slugify("Hello World!"), "hello-world");
        assert_eq!(slugify("Rust 2024: What's New"), "rust-2024-what-s-new");
    }

    #[test]
    fn test_generate_filename() {
        use chrono::TimeZone;
        let date = chrono::Utc.with_ymd_and_hms(2026, 1, 24, 0, 0, 0).unwrap();
        let filename = generate_filename(&date, "My Article Title");
        assert_eq!(filename, "2026-01-24_my-article-title.md");
    }
}
