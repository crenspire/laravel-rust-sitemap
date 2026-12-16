//! The package's settings, read from `SITEMAP_*` environment variables.

use laravel::config::Section;
use laravel::time::SignedDuration;

use crate::error::SitemapError;
use crate::xml::{MAX_BYTES, MAX_URLS};

/// The package's configuration section. Applications may change it in `with_config`:
///
/// ```no_run
/// use crenspire_sitemap::SitemapConfig;
/// use laravel::Application;
///
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<SitemapConfig>().max_urls = 10_000;
/// });
/// ```
#[derive(Debug, Clone, Section)]
pub struct SitemapConfig {
    /// The base URL that relative entries are joined to. `SITEMAP_URL`, or `APP_URL` when unset.
    #[env("SITEMAP_URL")]
    pub url: Option<String>,
    /// The storage disk that `sitemap:generate` writes to. Empty means the default disk.
    #[env("SITEMAP_DISK", default = "public")]
    pub disk: String,
    /// Where on the disk the sitemap (or its index) is written. Split files go beside it as
    /// `sitemap-1.xml`, `sitemap-2.xml`, and so on.
    #[env("SITEMAP_PATH", default = "sitemap.xml")]
    pub path: String,
    /// Serve the sitemap at `GET /sitemap.xml` (and its files at `GET /sitemaps/sitemap-N.xml`).
    #[env("SITEMAP_ROUTE", default = false)]
    pub route: bool,
    /// How long the route keeps a built sitemap in the cache, such as `1h` or `30m`. Zero builds
    /// it on every request.
    #[env("SITEMAP_CACHE_TTL", default = SignedDuration::from_hours(1))]
    pub cache_ttl: SignedDuration,
    /// Run `sitemap:generate` every day at `schedule_at`.
    #[env("SITEMAP_SCHEDULE", default = false)]
    pub schedule: bool,
    /// The time of day of the scheduled run.
    #[env("SITEMAP_SCHEDULE_AT", default = "03:00")]
    pub schedule_at: String,
    /// How many rows [`Models`](crate::Models) reads per query.
    #[env("SITEMAP_CHUNK_SIZE", default = 1000)]
    pub chunk_size: u64,
    /// The most entries per sitemap file, at most [`MAX_URLS`].
    #[section(default = MAX_URLS)]
    pub max_urls: usize,
    /// The largest a sitemap file may be, at most [`MAX_BYTES`].
    #[section(default = MAX_BYTES)]
    pub max_bytes: usize,
    /// Add the pages that the crawler finds from the homepage.
    #[env("SITEMAP_CRAWL", default = false)]
    pub crawl: bool,
    /// How many links deep the crawler follows from the homepage.
    #[env("SITEMAP_CRAWL_DEPTH", default = 3)]
    pub crawl_depth: u32,
    /// The most pages the crawler adds.
    #[env("SITEMAP_CRAWL_LIMIT", default = 500)]
    pub crawl_limit: usize,
    /// Obey `robots.txt`, robots meta tags, `X-Robots-Tag`, and `rel="nofollow"` links.
    #[env("SITEMAP_CRAWL_ROBOTS", default = true)]
    pub crawl_robots: bool,
    /// The crawler's `User-Agent`, which `robots.txt` groups match.
    #[env("SITEMAP_CRAWL_USER_AGENT", default = "crenspire-sitemap")]
    pub crawl_user_agent: String,
}

impl SitemapConfig {
    /// The base URL without a trailing slash: `url`, or the application's `APP_URL`.
    #[must_use]
    pub fn base_url(&self, app_url: &str) -> String {
        self.url
            .as_deref()
            .filter(|url| !url.trim().is_empty())
            .unwrap_or(app_url)
            .trim_end_matches('/')
            .to_owned()
    }

    /// Checks the settings, as the provider does at boot.
    ///
    /// # Errors
    ///
    /// Returns [`SitemapError::InvalidConfig`] describing the first invalid setting.
    pub fn check(&self, app_url: &str, disks: &[&str]) -> Result<(), SitemapError> {
        let invalid = |message: String| Err(SitemapError::InvalidConfig(message));
        let base = self.base_url(app_url);
        match url::Url::parse(&base) {
            Ok(parsed) if matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some() => {}
            _ => {
                return invalid(format!(
                    "the base URL `{base}` isn't an absolute http(s) URL: set SITEMAP_URL or APP_URL, such as https://example.com"
                ));
            }
        }
        if !self.disk.is_empty() && !disks.contains(&self.disk.as_str()) {
            return invalid(format!(
                "there's no disk named `{}`: set SITEMAP_DISK to a configured disk",
                self.disk
            ));
        }
        if self.path.is_empty() || self.path.starts_with('/') || !self.path.ends_with(".xml") {
            return invalid(format!(
                "the path `{}` must be relative to the disk and end in .xml: set SITEMAP_PATH",
                self.path
            ));
        }
        if !(1..=MAX_URLS).contains(&self.max_urls) {
            return invalid(format!(
                "max_urls is {}, but must be between 1 and {MAX_URLS}",
                self.max_urls
            ));
        }
        if !(1024..=MAX_BYTES).contains(&self.max_bytes) {
            return invalid(format!(
                "max_bytes is {}, but must be between 1024 and {MAX_BYTES}",
                self.max_bytes
            ));
        }
        if self.chunk_size == 0 {
            return invalid("SITEMAP_CHUNK_SIZE must be at least 1".to_owned());
        }
        if self.cache_ttl.is_negative() {
            return invalid("SITEMAP_CACHE_TTL may not be negative".to_owned());
        }
        if self.crawl_limit == 0 {
            return invalid("SITEMAP_CRAWL_LIMIT must be at least 1".to_owned());
        }
        Ok(())
    }
}
