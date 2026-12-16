//! Where sources add their entries: a [`Sink`] splits them into sitemap files as they arrive.

use laravel::storage::Disk;

use crate::Url;
use crate::xml::Splitter;

/// Receives a sitemap's entries from its [`Source`](crate::Source)s and splits them into files
/// of at most 50,000 entries and 50 MiB. A source that adds many entries (like
/// [`Models`](crate::Models)) calls [`flush`](Self::flush) now and then, so finished files are
/// written out rather than kept in memory.
#[derive(Debug)]
pub struct Sink {
    split: Splitter,
    output: Output,
    chunk_size: u64,
}

/// Where the finished files go.
#[derive(Debug)]
pub(crate) enum Output {
    /// Each file is written to the disk beside `path` (`sitemap-1.xml`, ...), except that a
    /// sitemap of one file is held back to be written at `path` itself.
    Disk {
        disk: Disk,
        path: String,
        first: Option<String>,
        files: Vec<String>,
    },
    /// Each file is kept in memory.
    Memory(Vec<String>),
}

impl Sink {
    pub(crate) fn new(split: Splitter, output: Output, chunk_size: u64) -> Self {
        Self {
            split,
            output,
            chunk_size,
        }
    }

    /// Adds an entry.
    ///
    /// # Errors
    ///
    /// Fails when the entry's `loc` is empty, or the entry alone is too large for a file.
    pub fn add(&mut self, url: impl Into<Url>) -> laravel::Result<()> {
        Ok(self.split.add(&url.into())?)
    }

    /// Writes out the files finished so far.
    ///
    /// # Errors
    ///
    /// Fails when a file can't be written to the disk.
    pub async fn flush(&mut self) -> laravel::Result<()> {
        for (number, body) in self.split.take_finished() {
            self.output.write(number, body).await?;
        }
        Ok(())
    }

    /// How many rows a source that reads a table should read per query: `SITEMAP_CHUNK_SIZE`.
    #[must_use]
    pub const fn chunk_size(&self) -> u64 {
        self.chunk_size
    }

    /// Finishes the last file and writes everything out, returning the entry count, the file
    /// count, and the output.
    pub(crate) async fn finish(mut self) -> laravel::Result<(usize, usize, Output)> {
        self.split.close();
        self.flush().await?;
        Ok((self.split.total(), self.split.parts(), self.output))
    }
}

/// Where the nth file of a split sitemap at `path` goes: `sitemap.xml` becomes `sitemap-1.xml`.
pub(crate) fn part_path(path: &str, number: usize) -> String {
    match path.rsplit_once('.') {
        Some((stem, extension)) if !extension.contains('/') => format!("{stem}-{number}.{extension}"),
        _ => format!("{path}-{number}"),
    }
}

impl Output {
    async fn write(&mut self, number: usize, body: String) -> laravel::Result<()> {
        match self {
            Self::Memory(parts) => parts.push(body),
            Self::Disk {
                disk,
                path,
                first,
                files,
            } => {
                if number == 1 {
                    *first = Some(body);
                    return Ok(());
                }
                if let Some(held) = first.take() {
                    let one = part_path(path, 1);
                    disk.put(&one, held).await?;
                    files.push(one);
                }
                let file = part_path(path, number);
                disk.put(&file, body).await?;
                files.push(file);
            }
        }
        Ok(())
    }
}
