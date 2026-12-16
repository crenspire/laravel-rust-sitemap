//! The rules of `robots.txt` that apply to the crawler.

/// The Allow and Disallow rules of the `robots.txt` group that applies to the crawler.
#[derive(Debug, Default)]
pub(crate) struct Robots {
    rules: Vec<(bool, String)>,
}

impl Robots {
    /// Reads the rules for `agent`: those of each group whose `User-agent` appears in `agent`, or
    /// of the `*` group when none does.
    pub(crate) fn parse(body: &str, agent: &str) -> Self {
        let agent = agent.to_ascii_lowercase();
        let mut groups: Vec<(Vec<String>, Vec<(bool, String)>)> = Vec::new();
        let mut in_agents = false;
        for line in body.lines() {
            let line = line.split('#').next().unwrap_or_default();
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let (key, value) = (key.trim().to_ascii_lowercase(), value.trim());
            match key.as_str() {
                "user-agent" => {
                    if !in_agents {
                        groups.push((Vec::new(), Vec::new()));
                        in_agents = true;
                    }
                    if let Some(group) = groups.last_mut() {
                        group.0.push(value.to_ascii_lowercase());
                    }
                }
                "allow" | "disallow" => {
                    in_agents = false;
                    if let Some(group) = groups.last_mut()
                        && !value.is_empty()
                    {
                        group.1.push((key == "allow", value.to_owned()));
                    }
                }
                _ => in_agents = false,
            }
        }

        let (mut specific, mut wildcard) = (None::<Vec<_>>, Vec::new());
        for (agents, rules) in groups {
            for name in agents {
                if name == "*" {
                    wildcard.extend(rules.iter().cloned());
                } else if !name.is_empty() && agent.contains(&name) {
                    specific.get_or_insert_default().extend(rules.iter().cloned());
                }
            }
        }
        Self {
            rules: specific.unwrap_or(wildcard),
        }
    }

    /// Whether the crawler may fetch `path` (with its query): the longest matching rule wins, and
    /// Allow wins a tie.
    pub(crate) fn allowed(&self, path: &str) -> bool {
        let mut best: Option<(usize, bool)> = None;
        for (allow, pattern) in &self.rules {
            if !matches(pattern, path) {
                continue;
            }
            let length = pattern.len();
            if best.is_none_or(|(longest, allowed)| length > longest || (length == longest && *allow && !allowed)) {
                best = Some((length, *allow));
            }
        }
        best.is_none_or(|(_, allow)| allow)
    }
}

/// Whether `path` matches a robots.txt pattern, where `*` matches anything and a trailing `$`
/// anchors the end.
fn matches(pattern: &str, path: &str) -> bool {
    let (pattern, anchored) = match pattern.strip_suffix('$') {
        Some(pattern) => (pattern, true),
        None => (pattern, false),
    };
    let pieces: Vec<&str> = pattern.split('*').collect();
    let Some(mut rest) = path.strip_prefix(pieces[0]) else {
        return false;
    };
    if pieces.len() == 1 {
        return !anchored || rest.is_empty();
    }
    for (index, piece) in pieces[1..].iter().enumerate() {
        if anchored && index == pieces.len() - 2 {
            return rest.ends_with(piece);
        }
        let Some(found) = rest.find(piece) else {
            return false;
        };
        rest = &rest[found + piece.len()..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::Robots;

    #[test]
    fn the_longest_rule_wins() {
        let robots = Robots::parse(
            "User-agent: *\nDisallow: /admin\nAllow: /admin/public\nDisallow: /*.pdf$\n\nUser-agent: other\nDisallow: /",
            "crenspire-sitemap",
        );
        assert!(robots.allowed("/"));
        assert!(!robots.allowed("/admin/users"));
        assert!(robots.allowed("/admin/public/page"));
        assert!(!robots.allowed("/files/report.pdf"));
        assert!(robots.allowed("/files/report.pdf?x=1"));
    }

    #[test]
    fn a_group_for_the_crawler_replaces_the_wildcard_group() {
        let robots = Robots::parse(
            "User-agent: *\nDisallow: /\n\nUser-agent: crenspire\nDisallow: /private",
            "crenspire-sitemap",
        );
        assert!(robots.allowed("/about"));
        assert!(!robots.allowed("/private"));
    }
}
