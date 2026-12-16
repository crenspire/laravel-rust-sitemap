//! The package's errors.

use laravel::errors::Status;

/// Why a sitemap couldn't be built or written.
#[derive(Debug, thiserror::Error, Status)]
#[status(500)]
#[non_exhaustive]
pub enum SitemapError {
    /// An entry's `loc` is empty.
    #[error("a sitemap entry has an empty `loc`")]
    EmptyLoc,
    /// One entry alone is larger than a sitemap file may be.
    #[error("the sitemap entry for `{0}` alone is larger than a sitemap file may be")]
    EntryTooLarge(String),
    /// [`Sitemap::render`](crate::Sitemap::render) was asked for a sitemap that needs an index.
    #[error("the sitemap exceeds 50,000 URLs or 50 MiB, so it needs a sitemap index: write it with `write_to_disk`")]
    TooLarge,
    /// A setting is invalid. The application doesn't boot with it.
    #[error("sitemap: {0}")]
    InvalidConfig(String),
}
