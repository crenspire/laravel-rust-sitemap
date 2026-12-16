//! A small scanner for the start tags of an HTML page, enough for the crawler.

/// The start tags in `html`, each with its lowercase name and its attributes (lowercase names,
/// values with the common character references decoded). Comments, `<script>`, and `<style>`
/// contents are skipped.
pub(crate) fn tags(html: &str) -> Vec<(String, Vec<(String, String)>)> {
    let bytes = html.as_bytes();
    let mut tags = Vec::new();
    let mut at = 0;
    while let Some(offset) = html[at..].find('<') {
        at += offset + 1;
        if html[at..].starts_with("!--") {
            at = html[at..].find("-->").map_or(html.len(), |end| at + end + 3);
            continue;
        }
        let start = at;
        while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'-') {
            at += 1;
        }
        if at == start {
            continue;
        }
        let name = html[start..at].to_ascii_lowercase();
        let (attributes, end) = attributes(html, at);
        at = end;
        if name == "script" || name == "style" {
            let close = format!("</{name}");
            at = html[at..]
                .to_ascii_lowercase()
                .find(&close)
                .map_or(html.len(), |found| at + found);
            // Their contents aren't markup, and the crawler has no use for the tags themselves.
            continue;
        }
        tags.push((name, attributes));
    }
    tags
}

/// Reads the attributes from `at` up to the tag's `>`, returning them and the position after it.
fn attributes(html: &str, mut at: usize) -> (Vec<(String, String)>, usize) {
    let bytes = html.as_bytes();
    let mut attributes = Vec::new();
    loop {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b'/') {
            at += 1;
        }
        if at >= bytes.len() {
            return (attributes, at);
        }
        if bytes[at] == b'>' {
            return (attributes, at + 1);
        }
        let start = at;
        while at < bytes.len() && !bytes[at].is_ascii_whitespace() && !matches!(bytes[at], b'=' | b'>' | b'/') {
            at += 1;
        }
        let name = html[start..at].to_ascii_lowercase();
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut value = String::new();
        if at < bytes.len() && bytes[at] == b'=' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            if at < bytes.len() && matches!(bytes[at], b'"' | b'\'') {
                let quote = bytes[at];
                let begin = at + 1;
                let end = html[begin..]
                    .find(char::from(quote))
                    .map_or(html.len(), |found| begin + found);
                value = decode(&html[begin..end]);
                at = (end + 1).min(html.len());
            } else {
                let begin = at;
                while at < bytes.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b'>' {
                    at += 1;
                }
                value = decode(&html[begin..at]);
            }
        }
        if !name.is_empty() {
            attributes.push((name, value));
        } else if at < bytes.len() && bytes[at] != b'>' {
            at += 1;
        }
    }
}

fn decode(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::tags;

    #[test]
    fn it_reads_start_tags_and_attributes() {
        let found = tags(
            r#"<!-- <a href="/hidden"> --><A HREF='/a?x=1&amp;y=2' rel=nofollow>A</A><script>"<a href=/no>"</script><meta name="robots" content="noindex"/>"#,
        );
        let names: Vec<_> = found.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["a", "meta"]);
        assert_eq!(
            found[0].1,
            [
                ("href".to_owned(), "/a?x=1&y=2".to_owned()),
                ("rel".to_owned(), "nofollow".to_owned())
            ]
        );
    }
}
