//! Writing sitemap XML by hand, and splitting a sitemap into files.

use std::fmt::Write as _;

use laravel::time::Timestamp;

use crate::Url;
use crate::error::SitemapError;

/// The most `<url>` entries one sitemap file may hold.
pub const MAX_URLS: usize = 50_000;

/// The largest one uncompressed sitemap file may be: 50 MiB.
pub const MAX_BYTES: usize = 50 << 20;

const HEADER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
const URLSET_OPEN: &str = "<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" \
    xmlns:xhtml=\"http://www.w3.org/1999/xhtml\" \
    xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">\n";
const URLSET_CLOSE: &str = "</urlset>\n";

/// Escapes text for XML element content and attribute values.
pub(crate) fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// Returns `loc` joined to `base`, unless it's already an absolute URL.
pub(crate) fn absolute(base: &str, loc: &str) -> String {
    if url::Url::parse(loc).is_ok() {
        return loc.to_owned();
    }
    format!("{}/{}", base.trim_end_matches('/'), loc.trim_start_matches('/'))
}

/// The `<url>` element for `url`, with relative URLs joined to `base`.
pub(crate) fn encode_url(base: &str, url: &Url) -> Result<String, SitemapError> {
    if url.loc.trim().is_empty() {
        return Err(SitemapError::EmptyLoc);
    }
    let mut xml = String::from("<url>");
    let _ = write!(xml, "<loc>{}</loc>", escape(&absolute(base, &url.loc)));
    if let Some(at) = url.last_modified {
        let _ = write!(xml, "<lastmod>{at}</lastmod>");
    }
    if let Some(frequency) = url.change_frequency {
        let _ = write!(xml, "<changefreq>{frequency}</changefreq>");
    }
    if let Some(priority) = url.priority.filter(|priority| *priority > 0.0) {
        let _ = write!(xml, "<priority>{:.1}</priority>", priority.clamp(0.0, 1.0));
    }
    for alternate in &url.alternates {
        let _ = write!(
            xml,
            "<xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{}\"/>",
            escape(&alternate.locale),
            escape(&absolute(base, &alternate.url))
        );
    }
    for image in &url.images {
        let _ = write!(
            xml,
            "<image:image><image:loc>{}</image:loc>",
            escape(&absolute(base, &image.url))
        );
        if let Some(caption) = &image.caption {
            let _ = write!(xml, "<image:caption>{}</image:caption>", escape(caption));
        }
        if let Some(title) = &image.title {
            let _ = write!(xml, "<image:title>{}</image:title>", escape(title));
        }
        xml.push_str("</image:image>");
    }
    xml.push_str("</url>\n");
    Ok(xml)
}

/// Returns a `<sitemapindex>` document listing `entries`.
pub(crate) fn render_index(base: &str, entries: &[(String, Option<Timestamp>)]) -> String {
    let mut xml = String::from(HEADER);
    xml.push_str("<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
    for (loc, last_modified) in entries {
        let _ = write!(xml, "<sitemap><loc>{}</loc>", escape(&absolute(base, loc)));
        if let Some(at) = last_modified {
            let _ = write!(xml, "<lastmod>{at}</lastmod>");
        }
        xml.push_str("</sitemap>\n");
    }
    xml.push_str("</sitemapindex>\n");
    xml
}

/// Streams entries into sitemap files of at most `max_urls` entries and `max_bytes` bytes.
#[derive(Debug)]
pub(crate) struct Splitter {
    base: String,
    max_urls: usize,
    max_bytes: usize,
    buffer: String,
    count: usize,
    parts: usize,
    total: usize,
    finished: Vec<(usize, String)>,
}

impl Splitter {
    pub(crate) fn new(base: String, max_urls: usize, max_bytes: usize) -> Self {
        Self {
            base,
            max_urls,
            max_bytes,
            buffer: String::new(),
            count: 0,
            parts: 0,
            total: 0,
            finished: Vec::new(),
        }
    }

    /// Adds `url` to the current file, finishing that file first when `url` doesn't fit.
    pub(crate) fn add(&mut self, url: &Url) -> Result<(), SitemapError> {
        let entry = encode_url(&self.base, url)?;
        if HEADER.len() + URLSET_OPEN.len() + URLSET_CLOSE.len() + entry.len() > self.max_bytes {
            return Err(SitemapError::EntryTooLarge(url.loc.clone()));
        }
        if self.count > 0
            && (self.count >= self.max_urls || self.buffer.len() + entry.len() + URLSET_CLOSE.len() > self.max_bytes)
        {
            self.finish();
        }
        if self.count == 0 {
            self.buffer.push_str(HEADER);
            self.buffer.push_str(URLSET_OPEN);
        }
        self.buffer.push_str(&entry);
        self.count += 1;
        self.total += 1;
        Ok(())
    }

    fn finish(&mut self) {
        if self.count == 0 {
            self.buffer.push_str(HEADER);
            self.buffer.push_str(URLSET_OPEN);
        }
        self.buffer.push_str(URLSET_CLOSE);
        self.parts += 1;
        self.finished.push((self.parts, std::mem::take(&mut self.buffer)));
        self.count = 0;
    }

    /// Finishes the last file. A sitemap without entries still gets one empty file.
    pub(crate) fn close(&mut self) {
        if self.count > 0 || self.parts == 0 {
            self.finish();
        }
    }

    /// Takes the files finished so far, numbered from 1.
    pub(crate) fn take_finished(&mut self) -> Vec<(usize, String)> {
        std::mem::take(&mut self.finished)
    }

    /// How many entries were added.
    pub(crate) const fn total(&self) -> usize {
        self.total
    }

    /// How many files were finished.
    pub(crate) const fn parts(&self) -> usize {
        self.parts
    }
}
