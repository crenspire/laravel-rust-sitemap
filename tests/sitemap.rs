mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use crenspire_sitemap::{
    ChangeFrequency, FromFn, Image, Sitemap, SitemapConfig, SitemapIndex, SitemapServiceProvider, Url, Urls,
};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn pages() -> Application {
    common::configure(
        SitemapServiceProvider::new().source(Urls::new([
            Url::new("/"),
            Url::new("/about"),
            Url::new("https://example.com/pricing")
                .priority(0.8)
                .change_frequency(ChangeFrequency::Monthly),
        ])),
    )
    .create()
}

fn split() -> Application {
    common::configure(SitemapServiceProvider::new().source(Urls::new(["/a", "/b", "/c", "/d", "/e"])))
        .with_config(|config, _| config.section_mut::<SitemapConfig>().max_urls = 2)
        .with_env("SITEMAP_ROUTE", "true")
        .create()
}

#[laravel::test(app = pages)]
async fn the_command_writes_the_sources_to_the_disk(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    app.command("sitemap:generate")
        .await
        .assert_successful()
        .assert_error_output_contains("Wrote 3 URLs");

    let xml = common::read(&disk, "sitemap.xml").await;
    for expected in [
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
        "<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\"",
        "<loc>https://example.com/</loc>",
        "<loc>https://example.com/about</loc>",
        "<loc>https://example.com/pricing</loc><changefreq>monthly</changefreq><priority>0.8</priority>",
    ] {
        assert!(xml.contains(expected), "expected {expected} in {xml}");
    }
    Ok(())
}

#[laravel::test(app = split)]
async fn a_large_sitemap_is_split_under_an_index(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    app.command("sitemap:generate").await.assert_successful();

    let index = common::read(&disk, "sitemap.xml").await;
    assert!(index.contains("<sitemapindex"));
    assert!(index.contains("sitemap-1.xml</loc>") && index.contains("sitemap-3.xml</loc>"));
    assert!(
        common::read(&disk, "sitemap-1.xml")
            .await
            .contains("https://example.com/b")
    );
    assert!(
        common::read(&disk, "sitemap-3.xml")
            .await
            .contains("https://example.com/e")
    );
    Ok(())
}

#[laravel::test(app = split)]
async fn the_route_serves_the_index_and_its_files(app: Application) {
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see("<loc>https://example.com/sitemaps/sitemap-2.xml</loc>");
    app.get("/sitemaps/sitemap-2.xml")
        .await
        .assert_ok()
        .assert_see("<loc>https://example.com/c</loc>");
    app.get("/sitemaps/sitemap-4.xml").await.assert_not_found();
    app.get("/sitemaps/other.xml").await.assert_not_found();
}

static BUILDS: AtomicUsize = AtomicUsize::new(0);

fn counted() -> Application {
    common::configure(SitemapServiceProvider::new().source(FromFn::new(|| {
        BUILDS.fetch_add(1, Ordering::SeqCst);
        Ok(vec![Url::new("/about")])
    })))
    .with_env("SITEMAP_ROUTE", "true")
    .create()
}

#[laravel::test(app = counted)]
async fn the_route_keeps_the_sitemap_in_the_cache(app: Application) {
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_see("https://example.com/about");
    app.get("/sitemap.xml").await.assert_ok();

    assert_eq!(BUILDS.load(Ordering::SeqCst), 1);
}

#[laravel::test(app = pages)]
async fn the_route_is_off_unless_enabled(app: Application) {
    app.get("/sitemap.xml").await.assert_not_found();
}

#[laravel::test(app = pages)]
async fn a_sitemap_built_in_code_has_alternates_and_images(_app: Application) -> laravel::Result<()> {
    let modified: Timestamp = "2026-12-01T09:00:00Z".parse().expect("a timestamp");
    let xml = Sitemap::new()
        .add(
            Url::new("/en/about")
                .last_modified(modified)
                .alternate("/nl/over-ons", "nl")
                .image(Image::new("/images/team.jpg").title("The team & friends")),
        )
        .render()
        .await?;

    assert!(xml.contains("<loc>https://example.com/en/about</loc><lastmod>2026-12-01T09:00:00Z</lastmod>"));
    assert!(xml.contains("<xhtml:link rel=\"alternate\" hreflang=\"nl\" href=\"https://example.com/nl/over-ons\"/>"));
    assert!(xml.contains("<image:title>The team &amp; friends</image:title>"));
    Ok(())
}

#[laravel::test(app = pages)]
async fn an_index_built_in_code(_app: Application) {
    let xml = SitemapIndex::new().add("/sitemaps/pages.xml", None).render();

    assert!(xml.contains("<sitemap><loc>https://example.com/sitemaps/pages.xml</loc></sitemap>"));
}

fn www() -> Application {
    common::configure(SitemapServiceProvider::new().source(Urls::new(["/"])))
        .with_env("SITEMAP_URL", "https://www.example.org/")
        .create()
}

#[laravel::test(app = www)]
async fn sitemap_url_overrides_app_url(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    app.command("sitemap:generate").await.assert_successful();

    assert!(
        common::read(&disk, "sitemap.xml")
            .await
            .contains("<loc>https://www.example.org/</loc>")
    );
    Ok(())
}

#[laravel::test]
async fn an_invalid_base_url_stops_the_application() {
    let error = common::configure(SitemapServiceProvider::new())
        .with_env("SITEMAP_URL", "example.com")
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("isn't an absolute http(s) URL"), "{error}");
}

#[laravel::test]
async fn a_missing_disk_stops_the_application() {
    let error = common::configure(SitemapServiceProvider::new())
        .with_env("SITEMAP_DISK", "nope")
        .create()
        .boot()
        .await
        .expect_err("booting should fail")
        .to_string();

    assert!(error.contains("no disk named `nope`"), "{error}");
}
