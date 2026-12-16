//! Where a sitemap's entries come from.

use std::future::Future;
use std::pin::Pin;

use crate::Url;
use crate::sink::Sink;

/// The future a [`Source`] returns.
pub type SourceFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send + 'a>>;

/// Produces entries for a sitemap by adding them to a [`Sink`]. Sources run inside the
/// application's context, so they may query the database or build route URLs:
///
/// ```no_run
/// use crenspire_sitemap::{Sink, Source, SourceFuture, Url};
///
/// struct Pages;
///
/// impl Source for Pages {
///     fn collect<'a>(&'a self, sink: &'a mut Sink) -> SourceFuture<'a> {
///         Box::pin(async move {
///             sink.add(Url::new("/about"))?;
///             Ok(())
///         })
///     }
/// }
/// ```
pub trait Source: Send + Sync + 'static {
    /// Adds the source's entries to `sink`.
    fn collect<'a>(&'a self, sink: &'a mut Sink) -> SourceFuture<'a>;
}

/// A [`Source`] of fixed entries, such as paths on the base URL:
///
/// ```
/// use crenspire_sitemap::{Url, Urls};
///
/// let pages = Urls::new(["/", "/about", "/pricing"]);
/// let featured = Urls::new([Url::new("/pricing").priority(0.9)]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Urls(Vec<Url>);

impl Urls {
    /// Returns a source of `urls`.
    #[must_use]
    pub fn new<U: Into<Url>>(urls: impl IntoIterator<Item = U>) -> Self {
        Self(urls.into_iter().map(Into::into).collect())
    }
}

impl Source for Urls {
    fn collect<'a>(&'a self, sink: &'a mut Sink) -> SourceFuture<'a> {
        Box::pin(async move {
            for url in &self.0 {
                sink.add(url.clone())?;
            }
            Ok(())
        })
    }
}

/// A [`Source`] whose entries a function returns each time the sitemap is built. Use it for
/// route URLs, which need the application's context:
///
/// ```no_run
/// use crenspire_sitemap::{FromFn, Url};
/// # async fn pricing() {}
///
/// let routes = FromFn::new(|| Ok(vec![Url::new(laravel::url::route(pricing, ())?)]));
/// ```
pub struct FromFn(Box<dyn Fn() -> laravel::Result<Vec<Url>> + Send + Sync>);

impl FromFn {
    /// Returns a source of the entries `entries` returns.
    #[must_use]
    pub fn new(entries: impl Fn() -> laravel::Result<Vec<Url>> + Send + Sync + 'static) -> Self {
        Self(Box::new(entries))
    }
}

impl std::fmt::Debug for FromFn {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("FromFn")
    }
}

impl Source for FromFn {
    fn collect<'a>(&'a self, sink: &'a mut Sink) -> SourceFuture<'a> {
        Box::pin(async move {
            for url in (self.0)()? {
                sink.add(url)?;
            }
            Ok(())
        })
    }
}

/// A model that has entries in the sitemap, usually its own page. Return none to leave a row
/// out.
pub trait Sitemapable {
    /// The model's sitemap entries.
    fn sitemap_urls(&self) -> Vec<Url>;
}

#[cfg(feature = "database")]
pub use self::models::Models;

#[cfg(feature = "database")]
mod models {
    use std::marker::PhantomData;

    use laravel::db::Builder;
    use laravel::model::Model;
    use laravel::stream::TryStreamExt;

    use super::{Sitemapable, Source, SourceFuture};
    use crate::sink::Sink;

    /// A [`Source`] of every row of the model `M` that a query returns, read in chunks of
    /// `SITEMAP_CHUNK_SIZE` rows ordered by primary key, so large tables never load at once:
    ///
    /// ```ignore
    /// Models::new(|| Post::query().filter(Post::published_at.is_not_null()))
    /// ```
    pub struct Models<M> {
        query: Box<dyn Fn() -> Builder<M> + Send + Sync>,
        model: PhantomData<fn() -> M>,
    }

    impl<M> Models<M> {
        /// Returns a source of the rows `query` returns. It builds the query anew each time the
        /// sitemap is built.
        #[must_use]
        pub fn new(query: impl Fn() -> Builder<M> + Send + Sync + 'static) -> Self {
            Self {
                query: Box::new(query),
                model: PhantomData,
            }
        }
    }

    impl<M> std::fmt::Debug for Models<M> {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("Models")
        }
    }

    impl<M: Model + Sitemapable> Source for Models<M> {
        fn collect<'a>(&'a self, sink: &'a mut Sink) -> SourceFuture<'a> {
            Box::pin(async move {
                let mut pages = (self.query)().chunk_by_id(sink.chunk_size());
                while let Some(rows) = pages.try_next().await? {
                    for row in &rows {
                        for url in row.sitemap_urls() {
                            sink.add(url)?;
                        }
                    }
                    sink.flush().await?;
                }
                Ok(())
            })
        }
    }
}
