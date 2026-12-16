//! The `sitemap:generate` command.

use laravel::console::{Console, command};
use laravel::container::Inject;

use crate::generate::Sitemaps;

/// Write the sitemap to its storage disk.
#[command("sitemap:generate")]
pub async fn generate(
    /// Also add the pages the crawler finds from the homepage.
    #[arg(long)]
    crawl: bool,
    sitemaps: Inject<Sitemaps>,
    console: &mut Console,
) -> laravel::Result<()> {
    let generated = sitemaps.generate_crawling(crawl).await?;

    console.success(format!(
        "Wrote {} URLs to {}.",
        generated.urls,
        generated.files.join(", ")
    ));

    Ok(())
}
