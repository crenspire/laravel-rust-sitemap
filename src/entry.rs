//! One `<url>` entry of a sitemap.

use std::fmt;

use laravel::time::Timestamp;

/// How often the page at a URL is likely to change: the `<changefreq>` element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChangeFrequency {
    /// The page changes every time it's accessed.
    Always,
    /// Every hour.
    Hourly,
    /// Every day.
    Daily,
    /// Every week.
    Weekly,
    /// Every month.
    Monthly,
    /// Every year.
    Yearly,
    /// An archived page that never changes.
    Never,
}

impl ChangeFrequency {
    /// Returns the protocol's name for the frequency, such as `daily`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Hourly => "hourly",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
            Self::Yearly => "yearly",
            Self::Never => "never",
        }
    }
}

impl fmt::Display for ChangeFrequency {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A translation of a page: an `<xhtml:link rel="alternate" hreflang="..">` element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternate {
    /// The `hreflang` value, such as `en`, `nl-BE`, or `x-default`.
    pub locale: String,
    /// The translated page's URL, absolute or relative to the sitemap's base URL.
    pub url: String,
}

/// An image on a page: an `<image:image>` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Image {
    /// The image's URL, absolute or relative to the sitemap's base URL.
    pub url: String,
    /// The image's caption. Search engines may ignore it.
    pub caption: Option<String>,
    /// The image's title. Search engines may ignore it.
    pub title: Option<String>,
}

impl Image {
    /// Returns an image at `url`.
    #[must_use]
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// Sets the image's caption.
    #[must_use]
    pub fn caption(mut self, caption: impl Into<String>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// Sets the image's title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

/// One `<url>` entry of a sitemap:
///
/// ```
/// use crenspire_sitemap::{ChangeFrequency, Image, Url};
///
/// let url = Url::new("/en/about")
///     .change_frequency(ChangeFrequency::Monthly)
///     .priority(0.8)
///     .alternate("/nl/over-ons", "nl")
///     .image(Image::new("/images/team.jpg").title("Our team"));
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Url {
    /// The page's URL. A relative path such as `/about` is joined to the sitemap's base URL
    /// (`SITEMAP_URL`).
    pub loc: String,
    /// When the page last changed.
    pub last_modified: Option<Timestamp>,
    /// How often the page changes.
    pub change_frequency: Option<ChangeFrequency>,
    /// The page's priority relative to the site's other pages, from 0.1 to 1.0.
    pub priority: Option<f32>,
    /// The page's translations.
    pub alternates: Vec<Alternate>,
    /// The page's images.
    pub images: Vec<Image>,
}

impl Url {
    /// Returns an entry for `loc`, an absolute URL or a path relative to the base URL.
    #[must_use]
    pub fn new(loc: impl Into<String>) -> Self {
        Self {
            loc: loc.into(),
            ..Self::default()
        }
    }

    /// Sets when the page last changed.
    #[must_use]
    pub fn last_modified(mut self, at: impl Into<Timestamp>) -> Self {
        self.last_modified = Some(at.into());
        self
    }

    /// Sets how often the page changes.
    #[must_use]
    pub const fn change_frequency(mut self, frequency: ChangeFrequency) -> Self {
        self.change_frequency = Some(frequency);
        self
    }

    /// Sets the page's priority, from 0.1 to 1.0. Other values are clamped when written.
    #[must_use]
    pub const fn priority(mut self, priority: f32) -> Self {
        self.priority = Some(priority);
        self
    }

    /// Adds a translation of the page at `url` for `locale`, an `hreflang` value such as `nl`.
    #[must_use]
    pub fn alternate(mut self, url: impl Into<String>, locale: impl Into<String>) -> Self {
        self.alternates.push(Alternate {
            locale: locale.into(),
            url: url.into(),
        });
        self
    }

    /// Adds an image on the page.
    #[must_use]
    pub fn image(mut self, image: Image) -> Self {
        self.images.push(image);
        self
    }
}

impl From<&str> for Url {
    fn from(loc: &str) -> Self {
        Self::new(loc)
    }
}

impl From<String> for Url {
    fn from(loc: String) -> Self {
        Self::new(loc)
    }
}
