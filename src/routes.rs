//! The optional `GET /sitemap.xml` route.

use laravel::container::Inject;
use laravel::prelude::*;

use crate::generate::Sitemaps;

fn xml(document: String) -> Response {
    document.with_header("content-type", "application/xml; charset=utf-8")
}

/// `GET /sitemap.xml`: the sitemap, or its index when it needs several files. `SITEMAP_ROUTE`
/// registers it.
///
/// # Errors
///
/// Fails when a source fails.
pub async fn show(sitemaps: Inject<Sitemaps>) -> laravel::Result<Response> {
    let mut documents = sitemaps.documents().await?;
    Ok(xml(documents.swap_remove(0)))
}

/// `GET /sitemaps/sitemap-N.xml`: the Nth file of a sitemap that needs an index.
///
/// # Errors
///
/// Fails with a `404` for a file the sitemap doesn't have, or when a source fails.
pub async fn show_file(Params(file): Params<String>, sitemaps: Inject<Sitemaps>) -> laravel::Result<Response> {
    let number = file
        .strip_prefix("sitemap-")
        .and_then(|rest| rest.strip_suffix(".xml"))
        .and_then(|number| number.parse::<usize>().ok())
        .filter(|number| *number >= 1)
        .ok_or_else(|| laravel::abort(404))?;
    let mut documents = sitemaps.documents().await?;
    if documents.len() == 1 || number >= documents.len() {
        return Err(laravel::abort(404));
    }
    Ok(xml(documents.swap_remove(number)))
}
