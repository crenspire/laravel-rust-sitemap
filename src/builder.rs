//! Sitemaps and sitemap indexes built in code.

use std::sync::Arc;

use laravel::storage::Disk;
use laravel::time::Timestamp;

use crate::Url;
use crate::error::SitemapError;
use crate::generate::{Generated, base_url, config, sink, write};
use crate::sink::Output;
use crate::sink::Sink;
use crate::source::{Source, SourceFuture, Urls};
use crate::xml::render_index;

/// A sitemap built in code:
///
/// ```no_run
/// use crenspire_sitemap::{Sitemap, Url};
///
/// # async fn example() -> laravel::Result<()> {
/// Sitemap::new()
///     .add(Url::new("/").priority(1.0))
///     .add("/contact")
///     .write_to_disk(&laravel::storage::disk("public")?, "sitemap.xml")
///     .await?;
/// # Ok(()) }
/// ```
///
/// Its methods read the base URL and file limits from [`SitemapConfig`](crate::SitemapConfig),
/// so they run inside the application.
#[derive(Debug, Clone, Default)]
pub struct Sitemap {
    urls: Vec<Url>,
}

impl Sitemap {
    /// Returns an empty sitemap.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an entry: a [`Url`], or a path or URL.
    #[must_use]
    pub fn add(mut self, url: impl Into<Url>) -> Self {
        self.urls.push(url.into());
        self
    }

    /// The sitemap's entries.
    #[must_use]
    pub fn urls(&self) -> &[Url] {
        &self.urls
    }

    /// Returns the sitemap as one XML document.
    ///
    /// # Errors
    ///
    /// Fails with [`SitemapError::TooLarge`] when the sitemap needs an index, or when an entry
    /// is invalid.
    pub async fn render(&self) -> laravel::Result<String> {
        let config = config();
        let mut sink = sink(&config, Output::Memory(Vec::new()));
        self.collect(&mut sink).await?;
        let (_, _, output) = sink.finish().await?;
        let Output::Memory(mut parts) = output else {
            unreachable!("rendering happens in memory");
        };
        if parts.len() > 1 {
            return Err(SitemapError::TooLarge.into());
        }
        Ok(parts.remove(0))
    }

    /// Writes the sitemap to `path` on `disk`. A sitemap past 50,000 URLs or 50 MiB is written
    /// as a sitemap index at `path`, with its files beside it.
    ///
    /// # Errors
    ///
    /// Fails when an entry is invalid or the disk can't be written.
    pub async fn write_to_disk(self, disk: &Disk, path: &str) -> laravel::Result<Generated> {
        let sources: [Arc<dyn Source>; 1] = [Arc::new(self)];
        write(&config(), &sources, disk.clone(), path).await
    }
}

impl Source for Sitemap {
    fn collect<'a>(&'a self, sink: &'a mut Sink) -> SourceFuture<'a> {
        Box::pin(async move {
            for url in &self.urls {
                sink.add(url.clone())?;
            }
            Ok(())
        })
    }
}

impl From<Sitemap> for Urls {
    fn from(sitemap: Sitemap) -> Self {
        Self::new(sitemap.urls)
    }
}

/// A sitemap index built in code, listing sitemap files you write yourself.
#[derive(Debug, Clone, Default)]
pub struct SitemapIndex {
    entries: Vec<(String, Option<Timestamp>)>,
}

impl SitemapIndex {
    /// Returns an empty index.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the sitemap file at `loc`, absolute or relative to the base URL.
    #[must_use]
    pub fn add(mut self, loc: impl Into<String>, last_modified: Option<Timestamp>) -> Self {
        self.entries.push((loc.into(), last_modified));
        self
    }

    /// Returns the index as an XML document.
    #[must_use]
    pub fn render(&self) -> String {
        render_index(&base_url(&config()), &self.entries)
    }

    /// Writes the index to `path` on `disk`.
    ///
    /// # Errors
    ///
    /// Fails when the disk can't be written.
    pub async fn write_to_disk(&self, disk: &Disk, path: &str) -> laravel::Result<()> {
        disk.put(path, self.render()).await
    }
}
