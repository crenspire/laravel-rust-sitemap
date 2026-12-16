mod common;

use crenspire_sitemap::SitemapServiceProvider;
use laravel::http::client;
use laravel::storage;
use laravel::testing::prelude::*;

fn crawling() -> Application {
    common::configure(SitemapServiceProvider::new())
        .with_env("SITEMAP_CRAWL", "true")
        .create()
}

fn page(body: &str) -> client::FakeResponse {
    client::response()
        .header("content-type", "text/html; charset=utf-8")
        .body(format!("<!DOCTYPE html><html><head></head><body>{body}</body></html>"))
}

#[laravel::test(app = crawling)]
async fn the_crawler_adds_the_pages_it_finds(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let _http = client::fake()
        .with("example.com/robots.txt", "User-agent: *\nDisallow: /admin\n")
        .with(
            "example.com/about",
            page(r#"<a href="/team#people">Team</a> <a href="/about">Self</a>"#),
        )
        .with("example.com/team", page(r#"<a href="/deep">Deep</a>"#))
        .with("example.com/deep", page("Deep"))
        .with("example.com/secret", page(r#"<meta name="robots" content="noindex">"#))
        .with(
            "example.com",
            page(
                r#"<a href="/about">About</a>
                <a href="https://example.com/secret">Secret</a>
                <a href="/admin/users">Admin</a>
                <a href="/sponsored" rel="nofollow sponsored">Sponsor</a>
                <a href="https://other.example.org/">Elsewhere</a>
                <a href="mailto:hi@example.com">Mail</a>
                <a href="/logo.png">Logo</a>"#,
            ),
        )
        .prevent_stray_requests();

    app.command("sitemap:generate").await.assert_successful();

    let xml = common::read(&disk, "sitemap.xml").await;
    for expected in ["/</loc>", "/about</loc>", "/team</loc>", "/deep</loc>"] {
        assert!(
            xml.contains(&format!("<loc>https://example.com{expected}")),
            "{expected} in {xml}"
        );
    }
    for unexpected in [
        "/secret",
        "/admin",
        "/sponsored",
        "other.example.org",
        "mailto:",
        "logo.png",
        "#people",
    ] {
        assert!(!xml.contains(unexpected), "{unexpected} in {xml}");
    }
    Ok(())
}

fn shallow() -> Application {
    common::configure(SitemapServiceProvider::new())
        .with_envs([("SITEMAP_CRAWL", "true"), ("SITEMAP_CRAWL_DEPTH", "1")])
        .create()
}

#[laravel::test(app = shallow)]
async fn the_crawler_stops_at_its_depth(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let _http = client::fake()
        .with("example.com/robots.txt", 404)
        .with("example.com/one", page(r#"<a href="/two">Two</a>"#))
        .with("example.com", page(r#"<a href="/one">One</a>"#))
        .prevent_stray_requests();

    app.command("sitemap:generate").await.assert_successful();

    let xml = common::read(&disk, "sitemap.xml").await;
    assert!(xml.contains("<loc>https://example.com/one</loc>"));
    assert!(!xml.contains("/two"));
    Ok(())
}

fn limited() -> Application {
    common::configure(SitemapServiceProvider::new())
        .with_env("SITEMAP_CRAWL_LIMIT", "1")
        .create()
}

#[laravel::test(app = limited)]
async fn the_crawl_flag_crawls_when_the_setting_is_off(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;
    let http = client::fake()
        .with("example.com/robots.txt", 404)
        .with("example.com", page(r#"<a href="/one">One</a>"#));

    app.command("sitemap:generate --crawl")
        .await
        .assert_successful()
        .assert_error_output_contains("Wrote 1 URLs");

    http.assert_sent(|request| request.url() == "https://example.com/");
    http.assert_not_sent(|request| request.url() == "https://example.com/one");
    Ok(())
}
