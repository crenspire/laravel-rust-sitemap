# Sitemap for Laravel Rust

<!-- crenspire:header -->
![Laravel Rust 0.4](https://img.shields.io/badge/Laravel%20Rust-0.4-ff2d20) ![Rust 1.99+](https://img.shields.io/badge/rust-1.99%2B-dea584) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Also available for Laravel Go: [crenspire/laravel-go-sitemap](https://github.com/crenspire/laravel-go-sitemap).

<!-- crenspire:docs -->
**Documentation:** [crenspire.github.io/laravel-rust-sitemap](https://crenspire.github.io/laravel-rust-sitemap/)

Generate XML sitemaps for your [Laravel Rust](https://github.com/laravel/rust-framework) application, in the spirit of `spatie/laravel-sitemap`. The Rust counterpart of [`github.com/crenspire/laravel-go-sitemap`](https://github.com/crenspire/laravel-go-sitemap) for Laravel Go, with the same settings.

> [!NOTE]
> Laravel Rust is in beta (0.x). This crate targets `laravel-rust` 0.4 and may need changes when the framework releases breaking changes.

## Installation

```shell
cargo add crenspire-sitemap                      # add --features database for Models
```

```rust
use crenspire_sitemap::{Models, SitemapServiceProvider, Urls};

Application::configure().with_providers(|providers| {
    providers.add(
        SitemapServiceProvider::new()
            .source(Urls::new(["/", "/about", "/pricing"]))
            .source(Models::new(|| Post::query().filter(Post::published_at.is_not_null()))),
    );
})
```

## Configuration

| Variable | Default | Description |
| --- | --- | --- |
| `SITEMAP_URL` | `APP_URL` | The base URL that relative entries are joined to. |
| `SITEMAP_DISK` | `public` | The disk `sitemap:generate` writes to. Set it to an empty string in code (`section_mut`) for the default disk. |
| `SITEMAP_PATH` | `sitemap.xml` | Where the sitemap (or its index) goes. |
| `SITEMAP_ROUTE` | `false` | Serve the sitemap at `GET /sitemap.xml` (and `/sitemaps/sitemap-N.xml`). |
| `SITEMAP_CACHE_TTL` | `1h` | How long the route caches the sitemap (`30m`, `2h`, `0s`...). |
| `SITEMAP_SCHEDULE` / `SITEMAP_SCHEDULE_AT` | `false` / `03:00` | Run `sitemap:generate` daily. |
| `SITEMAP_CHUNK_SIZE` | `1000` | Rows per query for `Models`. |
| `SITEMAP_CRAWL`, `SITEMAP_CRAWL_DEPTH`, `SITEMAP_CRAWL_LIMIT` | `false`, `3`, `500` | The opt-in crawler. |
| `SITEMAP_CRAWL_ROBOTS`, `SITEMAP_CRAWL_USER_AGENT` | `true`, `crenspire-sitemap` | Obey robots rules; the crawler's user agent. |

`max_urls` and `max_bytes` (50,000 and 50 MiB) may be lowered in code. An invalid setting stops the application at boot.

## Building sitemaps

```rust
use crenspire_sitemap::{ChangeFrequency, Image, Sitemap, Url};

Sitemap::new()
    .add(Url::new("/").priority(1.0).change_frequency(ChangeFrequency::Daily))
    .add(Url::new("/en/about").alternate("/nl/over-ons", "nl").image(Image::new("/team.jpg").title("Our team")))
    .write_to_disk(&laravel::storage::disk("public")?, "sitemap.xml")
    .await?;
```

`render()` returns the XML instead; `SitemapIndex` builds an index of files you write yourself.

## Sources

A `Source` adds entries to a `Sink`. The crate provides `Urls` (fixed entries), `FromFn` (a function run at build time, e.g. for `laravel::url::route`), `Models` (every row of a `Sitemapable` model, read with `chunk_by_id`), and `Crawl`.

```rust
impl Sitemapable for Post {
    fn sitemap_urls(&self) -> Vec<Url> {
        vec![Url::new(format!("/posts/{}", self.slug)).last_modified(self.updated_at)]
    }
}
```

## Generating and serving

`laravel sitemap:generate [--crawl]` (or `Inject<Sitemaps>` and `generate()`) writes the sitemap to the disk, splitting it into `sitemap-N.xml` files under an index at `SITEMAP_PATH` past either limit, deleting leftover files, and forgetting the route's cached copy. With `SITEMAP_ROUTE=true`, `GET /sitemap.xml` builds it on demand and caches it.

## Crawling

`SITEMAP_CRAWL=true` adds the pages found by following same-host links from the homepage with Laravel's HTTP client (fake it with `client::fake()`), obeying `robots.txt`, robots meta tags, `X-Robots-Tag`, and `rel="nofollow"`.

## Testing

```shell
cargo test --all-features
```

## Roadmap

- Gzip-compressed files, news and video extensions.

## More packages

This package is one of crenspire's community packages for Laravel Rust. See them all at [github.com/crenspire](https://github.com/crenspire).

## License

MIT. See [LICENSE](LICENSE).
