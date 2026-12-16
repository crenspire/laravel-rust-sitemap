//! Building the sitemap from the configured sources.

use std::sync::Arc;

use laravel::storage::{self, Disk};
use laravel::time::ExactDuration;

use crate::config::SitemapConfig;
use crate::crawler::Crawl;
use crate::sink::{Output, Sink, part_path};
use crate::source::Source;
use crate::xml::{Splitter, absolute, render_index};

/// The cache key under which the sitemap route keeps the built documents.
pub const CACHE_KEY: &str = "sitemap:documents";

/// A sitemap that was written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Generated {
    /// How many entries the sitemap holds.
    pub urls: usize,
    /// The paths written: the sitemap (or its index) first.
    pub files: Vec<String>,
}

/// The package's service: the configured sources, and the ways to build a sitemap from them.
/// Inject it with `Inject<Sitemaps>`.
#[derive(Clone)]
pub struct Sitemaps {
    sources: Arc<[Arc<dyn Source>]>,
}

impl std::fmt::Debug for Sitemaps {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Sitemaps")
            .field("sources", &self.sources.len())
            .finish()
    }
}

/// The package's settings, from the application's context.
pub(crate) fn config() -> SitemapConfig {
    laravel::config().section::<SitemapConfig>().clone()
}

/// The base URL that relative entries are joined to.
pub(crate) fn base_url(config: &SitemapConfig) -> String {
    config.base_url(&laravel::config().app.url)
}

pub(crate) fn sink(config: &SitemapConfig, output: Output) -> Sink {
    Sink::new(
        Splitter::new(base_url(config), config.max_urls, config.max_bytes),
        output,
        config.chunk_size,
    )
}

impl Sitemaps {
    pub(crate) fn new(sources: Arc<[Arc<dyn Source>]>) -> Self {
        Self { sources }
    }

    /// The sources that build the sitemap: the provider's, then the crawler when `SITEMAP_CRAWL`
    /// is on.
    fn sources(&self, config: &SitemapConfig, crawl: bool) -> Vec<Arc<dyn Source>> {
        let mut sources = self.sources.to_vec();
        if config.crawl || crawl {
            sources.push(Arc::new(Crawl));
        }
        sources
    }

    /// Builds the sitemap and writes it to `SITEMAP_DISK` at `SITEMAP_PATH`, as
    /// `sitemap:generate` does. A sitemap too large for one file is written as a sitemap index
    /// with its files beside it, and files of an earlier, larger sitemap are deleted. It also
    /// forgets the copy the route keeps in the cache.
    ///
    /// # Errors
    ///
    /// Fails when a source fails, or the disk can't be written.
    pub async fn generate(&self) -> laravel::Result<Generated> {
        self.generate_crawling(false).await
    }

    /// Like [`generate`](Self::generate), adding the crawler's pages when `crawl` is true even if
    /// `SITEMAP_CRAWL` is off.
    ///
    /// # Errors
    ///
    /// Fails when a source fails, or the disk can't be written.
    pub async fn generate_crawling(&self, crawl: bool) -> laravel::Result<Generated> {
        let config = config();
        let disk = disk(&config)?;
        let sources = self.sources(&config, crawl);
        let generated = write(&config, &sources, disk, &config.path).await?;
        laravel::cache::forget(CACHE_KEY).await?;
        Ok(generated)
    }

    /// The documents the route serves: the sitemap (or its index) first, then each file of a
    /// split sitemap. They're kept in the cache for `SITEMAP_CACHE_TTL`.
    pub(crate) async fn documents(&self) -> laravel::Result<Vec<String>> {
        let config = config();
        if config.cache_ttl.is_zero() {
            return self.build(&config).await;
        }
        let ttl = ExactDuration::from(config.cache_ttl);
        laravel::cache::remember(CACHE_KEY, ttl, || self.build(&config)).await
    }

    async fn build(&self, config: &SitemapConfig) -> laravel::Result<Vec<String>> {
        let mut sink = sink(config, Output::Memory(Vec::new()));
        for source in self.sources(config, false) {
            source.collect(&mut sink).await?;
            sink.flush().await?;
        }
        let (_, _, output) = sink.finish().await?;
        let Output::Memory(parts) = output else {
            unreachable!("the route builds in memory");
        };
        if parts.len() == 1 {
            return Ok(parts);
        }
        let entries: Vec<_> = (1..=parts.len())
            .map(|number| (format!("/sitemaps/sitemap-{number}.xml"), None))
            .collect();
        let mut documents = vec![render_index(&base_url(config), &entries)];
        documents.extend(parts);
        Ok(documents)
    }
}

/// The disk that `sitemap:generate` writes to.
pub(crate) fn disk(config: &SitemapConfig) -> laravel::Result<Disk> {
    if config.disk.is_empty() {
        storage::default_disk()
    } else {
        storage::disk(&config.disk)
    }
}

/// Writes the sitemap of `sources` to `path` on `disk`.
pub(crate) async fn write(
    config: &SitemapConfig,
    sources: &[Arc<dyn Source>],
    disk: Disk,
    path: &str,
) -> laravel::Result<Generated> {
    let mut sink = sink(
        config,
        Output::Disk {
            disk: disk.clone(),
            path: path.to_owned(),
            first: None,
            files: Vec::new(),
        },
    );
    for source in sources {
        source.collect(&mut sink).await?;
        sink.flush().await?;
    }
    let (urls, parts, output) = sink.finish().await?;
    let Output::Disk { first, files, .. } = output else {
        unreachable!("the sitemap is written to a disk");
    };

    let mut generated = Generated {
        urls,
        files: vec![path.to_owned()],
    };
    let keep = if let Some(only) = first {
        disk.put(path, only).await?;
        0
    } else {
        let mut entries = Vec::with_capacity(parts);
        for file in &files {
            let link = match disk.url(file).await {
                Ok(link) => link,
                Err(_) => absolute(&base_url(config), file),
            };
            entries.push((link, None));
        }
        disk.put(path, render_index(&base_url(config), &entries)).await?;
        generated.files.extend(files);
        parts
    };

    let mut number = keep + 1;
    while disk.exists(&part_path(path, number)).await? {
        disk.delete(&part_path(path, number)).await?;
        number += 1;
    }
    Ok(generated)
}
