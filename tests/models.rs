mod common;

use crenspire_sitemap::{ChangeFrequency, Models, SitemapServiceProvider, Sitemapable, Url};
use laravel::model::{create, model};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

laravel::db::migrations!(fn migrations = "tests/migrations");

#[model]
pub struct Post {
    pub id: i64,
    pub slug: String,
    pub published_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Sitemapable for Post {
    fn sitemap_urls(&self) -> Vec<Url> {
        vec![
            Url::new(format!("/posts/{}", self.slug))
                .last_modified(self.updated_at)
                .change_frequency(ChangeFrequency::Weekly),
        ]
    }
}

fn app() -> Application {
    common::configure(
        SitemapServiceProvider::new().source(Models::new(|| Post::query().filter(Post::published_at.is_not_null()))),
    )
    .with_envs([
        ("DB_CONNECTION", "sqlite"),
        ("DATABASE_URL", "sqlite::memory:"),
        ("SITEMAP_CHUNK_SIZE", "2"),
    ])
    .with_migrations(migrations())
    .refresh_database()
    .create()
}

#[laravel::test(app = app)]
async fn published_models_are_added_in_chunks(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    for slug in ["one", "two", "three", "four", "five"] {
        create!(Post {
            slug,
            published_at: laravel::now(),
        })
        .await?;
    }
    create!(Post { slug: "draft" }).await?;

    app.command("sitemap:generate")
        .await
        .assert_successful()
        .assert_error_output_contains("Wrote 5 URLs");

    let xml = common::read(&disk, "sitemap.xml").await;
    assert!(xml.contains("<loc>https://example.com/posts/one</loc>"));
    assert!(xml.contains("<loc>https://example.com/posts/five</loc>"));
    assert!(xml.contains("<changefreq>weekly</changefreq>"));
    assert!(!xml.contains("/posts/draft"));
    Ok(())
}
