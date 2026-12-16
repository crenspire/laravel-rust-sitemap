//! The test application.

#![allow(dead_code, reason = "each test crate uses a part of the helpers")]

use crenspire_sitemap::SitemapServiceProvider;
use laravel::foundation::ApplicationBuilder;
use laravel::storage::FakeDisk;
use laravel::testing::prelude::*;

/// An application with `provider` installed, on https://example.com.
pub fn configure(provider: SitemapServiceProvider) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_URL", "https://example.com"), ("CACHE_STORE", "memory")])
        .with_providers(move |providers| {
            providers.add(provider);
        })
}

/// Reads a file from a faked disk.
pub async fn read(disk: &FakeDisk, path: &str) -> String {
    let bytes = disk.get(path).await.expect("the file exists");
    String::from_utf8_lossy(&bytes).into_owned()
}
