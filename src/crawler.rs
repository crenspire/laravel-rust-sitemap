//! The opt-in crawler, which finds pages by following links from the homepage.

use std::collections::{HashSet, VecDeque};

use laravel::http::client;
use laravel::time::ToSpan;
use url::Url as Link;

use crate::Url;
use crate::generate::{base_url, config};
use crate::robots::Robots;
use crate::sink::Sink;
use crate::source::{Source, SourceFuture};

/// File types the crawler doesn't fetch, since they aren't pages.
const SKIPPED: &[&str] = &[
    "css", "js", "json", "xml", "txt", "png", "jpg", "jpeg", "gif", "svg", "webp", "ico", "avif", "pdf", "zip", "gz",
    "mp3", "mp4", "webm", "woff", "woff2",
];

/// A [`Source`] that crawls the site from the homepage of the base URL and adds every page it
/// reaches: links on the same host, up to `SITEMAP_CRAWL_DEPTH` deep, at most
/// `SITEMAP_CRAWL_LIMIT` pages. With `SITEMAP_CRAWL_ROBOTS`, it skips paths `robots.txt`
/// disallows, pages marked `noindex`, and links marked `rel="nofollow"`.
///
/// It sends requests with Laravel's HTTP client, so `client::fake()` fakes them in tests. A
/// page that fails to load is skipped and logged.
#[derive(Debug, Clone, Copy, Default)]
pub struct Crawl;

impl Source for Crawl {
    fn collect<'a>(&'a self, sink: &'a mut Sink) -> SourceFuture<'a> {
        Box::pin(crawl(sink))
    }
}

#[derive(Default)]
struct Page {
    links: Vec<String>,
    noindex: bool,
    nofollow: bool,
}

async fn crawl(sink: &mut Sink) -> laravel::Result<()> {
    let config = config();
    let start =
        Link::parse(&format!("{}/", base_url(&config))).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let host = start.host_str().unwrap_or_default().to_owned();
    let agent = config.crawl_user_agent.clone();
    let robots = if config.crawl_robots {
        load_robots(&start, &agent).await
    } else {
        None
    };

    let mut queue = VecDeque::from([(start.to_string(), 0_u32)]);
    let mut seen = HashSet::from([start.to_string()]);
    let mut added = 0;
    while let Some((link, depth)) = queue.pop_front() {
        if added >= config.crawl_limit {
            break;
        }
        let Some(page) = fetch(&link, &host, &agent, robots.as_ref(), config.crawl_robots).await else {
            continue;
        };
        if !page.noindex {
            sink.add(Url::new(link.as_str()))?;
            added += 1;
        }
        if page.nofollow || depth >= config.crawl_depth {
            continue;
        }
        for next in page.links {
            if seen.insert(next.clone()) {
                queue.push_back((next, depth + 1));
            }
        }
    }
    Ok(())
}

async fn load_robots(start: &Link, agent: &str) -> Option<Robots> {
    let robots = start.join("/robots.txt").ok()?;
    let response = client::get(robots.as_str())
        .user_agent(agent)
        .timeout(15.seconds())
        .await
        .ok()?;
    response.successful().then(|| Robots::parse(&response.text(), agent))
}

/// Loads `link`, returning what the crawler learned when it's an HTML page on `host` that
/// `robots.txt` allows.
async fn fetch(link: &str, host: &str, agent: &str, robots: Option<&Robots>, obey: bool) -> Option<Page> {
    let parsed = Link::parse(link).ok()?;
    let target = match parsed.query() {
        Some(query) => format!("{}?{query}", parsed.path()),
        None => parsed.path().to_owned(),
    };
    if robots.is_some_and(|robots| !robots.allowed(&target)) {
        return None;
    }
    let response = match client::get(link).user_agent(agent).timeout(15.seconds()).await {
        Ok(response) => response,
        Err(error) => {
            report_failure(link, &error.to_string());
            return None;
        }
    };
    if !response.successful() {
        return None;
    }
    let final_url = Link::parse(response.url()).unwrap_or(parsed);
    if final_url.host_str() != Some(host) {
        return None;
    }
    if let Some(content_type) = response.header("content-type")
        && !content_type.to_ascii_lowercase().starts_with("text/html")
    {
        return None;
    }
    if obey
        && response
            .header("x-robots-tag")
            .is_some_and(|tag| tag.to_ascii_lowercase().contains("noindex"))
    {
        return Some(Page {
            noindex: true,
            ..Page::default()
        });
    }
    Some(parse(&response.text(), final_url, host, obey))
}

fn report_failure(link: &str, error: &str) {
    laravel::report(laravel::Error::msg(format!(
        "The sitemap crawler couldn't load {link}: {error}"
    )));
}

/// Reads a page's links and robots meta tag.
fn parse(html: &str, mut base: Link, host: &str, obey: bool) -> Page {
    let mut page = Page::default();
    let mut hrefs = Vec::new();
    for (name, attributes) in crate::html::tags(html) {
        let attribute = |key: &str| {
            attributes
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        match name.as_str() {
            "base" => {
                if let Some(href) = attribute("href")
                    && let Ok(joined) = base.join(href)
                {
                    base = joined;
                }
            }
            "meta" if obey && attribute("name").is_some_and(|name| name.eq_ignore_ascii_case("robots")) => {
                let content = attribute("content").unwrap_or_default().to_ascii_lowercase();
                page.noindex |= content.contains("noindex") || content.contains("none");
                page.nofollow |= content.contains("nofollow") || content.contains("none");
            }
            "a" => {
                if obey && attribute("rel").is_some_and(|rel| rel.to_ascii_lowercase().contains("nofollow")) {
                    continue;
                }
                if let Some(href) = attribute("href") {
                    hrefs.push(href.to_owned());
                }
            }
            _ => {}
        }
    }
    page.links = hrefs.iter().filter_map(|href| normalize(&base, href, host)).collect();
    page
}

/// Resolves `href` against `base`, keeping it only when it's a page on `host`.
fn normalize(base: &Link, href: &str, host: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let mut link = base.join(href).ok()?;
    if !matches!(link.scheme(), "http" | "https") || link.host_str() != Some(host) {
        return None;
    }
    let extension = link
        .path()
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    if extension.is_some_and(|extension| !extension.contains('/') && SKIPPED.contains(&extension.as_str())) {
        return None;
    }
    link.set_fragment(None);
    Some(link.to_string())
}
