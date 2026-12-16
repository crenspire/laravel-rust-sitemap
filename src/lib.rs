//! XML sitemaps for [Laravel Rust](https://github.com/laravel/rust-framework), in the spirit of
//! `spatie/laravel-sitemap`.
//!
//! Register the provider with the sources of your sitemap's entries:
//!
//! ```no_run
//! use crenspire_sitemap::{SitemapServiceProvider, Urls};
//! use laravel::Application;
//!
//! Application::configure().with_providers(|providers| {
//!     providers.add(SitemapServiceProvider::new().source(Urls::new(["/", "/about", "/pricing"])));
//! });
//! ```
//!
//! Then run `laravel sitemap:generate`, which writes the sitemap to a storage disk and splits it
//! under a sitemap index past 50,000 URLs or 50 MiB; or set `SITEMAP_ROUTE=true` to serve it at
//! `GET /sitemap.xml`. With the `database` feature, [`Models`] adds every row of a model that
//! implements [`Sitemapable`], read in chunks. An opt-in [`Crawl`]er adds the pages it finds by
//! following links from the homepage.
//!
//! # Configuration
//!
//! [`SitemapConfig`] reads `SITEMAP_URL` (default `APP_URL`), `SITEMAP_DISK` (`public`),
//! `SITEMAP_PATH` (`sitemap.xml`), `SITEMAP_ROUTE`, `SITEMAP_CACHE_TTL` (`1h`),
//! `SITEMAP_SCHEDULE`, `SITEMAP_SCHEDULE_AT` (`03:00`), `SITEMAP_CHUNK_SIZE` (`1000`),
//! `SITEMAP_CRAWL`, `SITEMAP_CRAWL_DEPTH` (`3`), `SITEMAP_CRAWL_LIMIT` (`500`),
//! `SITEMAP_CRAWL_ROBOTS` (`true`), and `SITEMAP_CRAWL_USER_AGENT` (`crenspire-sitemap`).
//!
//! The package targets Laravel Rust 0.3, which is in beta, and may need changes when the framework
//! releases breaking changes.

#![warn(missing_docs)]

mod builder;
mod command;
mod config;
mod crawler;
mod entry;
mod error;
mod generate;
mod html;
mod robots;
mod routes;
mod sink;
mod source;
mod xml;

use std::sync::Arc;

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

pub use self::builder::{Sitemap, SitemapIndex};
pub use self::config::SitemapConfig;
pub use self::crawler::Crawl;
pub use self::entry::{Alternate, ChangeFrequency, Image, Url};
pub use self::error::SitemapError;
pub use self::generate::{CACHE_KEY, Generated, Sitemaps};
pub use self::routes::{show, show_file};
pub use self::sink::Sink;
#[cfg(feature = "database")]
pub use self::source::Models;
pub use self::source::{FromFn, Sitemapable, Source, SourceFuture, Urls};
pub use self::xml::{MAX_BYTES, MAX_URLS};

/// The package's service provider. Register it in `src/app.rs` with `with_providers`.
///
/// It reads [`SitemapConfig`], registers the [`Sitemaps`] service and the `sitemap:generate`
/// command, and, when configured, the `GET /sitemap.xml` route and a daily scheduled run. Boot
/// fails on an invalid setting.
#[derive(Clone, Default)]
pub struct SitemapServiceProvider {
    sources: Vec<Arc<dyn Source>>,
}

impl SitemapServiceProvider {
    /// Returns the provider without sources.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a source of the sitemap's entries. Sources run in the order you add them.
    #[must_use]
    pub fn source(mut self, source: impl Source) -> Self {
        self.sources.push(Arc::new(source));
        self
    }
}

impl std::fmt::Debug for SitemapServiceProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SitemapServiceProvider")
            .field("sources", &self.sources.len())
            .finish()
    }
}

impl ServiceProvider for SitemapServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.instance(Sitemaps::new(self.sources.clone().into()));
        app.discover(env!("CARGO_CRATE_NAME"));

        let config = app.config().section::<SitemapConfig>().clone();
        if config.route {
            app.routing().routes(|route| {
                route.get("/sitemap.xml", show);
                route.get("/sitemaps/{file}", show_file);
            });
        }
        if config.schedule {
            app.schedule().command("sitemap:generate").daily_at(&config.schedule_at);
        }
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        let config = app.config();
        let disks: Vec<&str> = config.filesystems.disks.keys().map(String::as_str).collect();
        config
            .section::<SitemapConfig>()
            .check(&config.app.url, &disks)
            .map_err(|error| laravel::abort_with(500, error.to_string()))
    }
}
