//! Links and email addresses in a screenshot's text, for `has:link`,
//! `has:email` and opening a link straight from a shot.
//!
//! Screenshots rarely say `https://`: an address bar shows
//! `github.com/xevrion`, so a bare domain has to count. What keeps
//! `main.rs`, `README.md` and `v1.2.sh` from counting too is the ending: only
//! ones people actually see sites on, and none that are far more often a
//! file extension.

/// Bit flags stored per shot (`shots.has`), see `has`.
pub const LINK: i64 = 1;
pub const EMAIL: i64 = 2;

// Endings a bare domain may have. Left out on purpose: rs, md, py, sh, js,
// ts, go, pl, so, cc, ps, zip, mov, which screenshots of code and file
// lists are full of.
const ENDINGS: [&str; 44] = [
    "com", "org", "net", "io", "dev", "app", "ai", "co", "me", "edu", "gov", "info", "xyz", "tech",
    "site", "online", "blog", "page", "cloud", "tv", "gg", "fm", "to", "ly", "in", "uk", "us",
    "de", "fr", "es", "it", "nl", "ca", "au", "jp", "cn", "br", "ru", "ch", "se", "eu", "pk", "bd",
    "id",
];

/// What kinds of things the text holds, as the flags above.
pub fn has(text: &str) -> i64 {
    let mut flags = 0;
    for token in text.split_whitespace() {
        match kind(token) {
            Some(Found::Link(_)) => flags |= LINK,
            Some(Found::Email) => flags |= EMAIL,
            None => {}
        }
        if flags == LINK | EMAIL {
            break;
        }
    }
    flags
}

/// Every link in the text, in order, each ready to open: with `https://`
/// put in front of the ones written without a scheme. No duplicates.
pub fn links(text: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for token in text.split_whitespace() {
        if let Some(Found::Link(link)) = kind(token)
            && !found.contains(&link)
        {
            found.push(link);
        }
    }
    found
}

enum Found {
    Link(String),
    Email,
}

fn kind(token: &str) -> Option<Found> {
    // What's around a link in running text or a UI isn't part of it.
    let token = token
        .trim_start_matches(['(', '[', '<', '"', '\'', '\u{201c}', '\u{2018}'])
        .trim_end_matches([
            '.', ',', ';', ':', '!', '?', ')', ']', '>', '"', '\'', '\u{201d}', '\u{2019}',
        ]);
    let lower = token.to_ascii_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = lower.strip_prefix(scheme) {
            return domain(rest).then(|| Found::Link(token.to_string()));
        }
    }
    if let Some((name, host)) = lower.split_once('@') {
        let named = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._%+-".contains(c));
        return (named && !host.contains('/') && domain(host) && ending(host))
            .then_some(Found::Email);
    }
    (domain(&lower) && (lower.starts_with("www.") || ending(&lower)))
        .then(|| Found::Link(format!("https://{token}")))
}

/// Whether this starts with something shaped like a host: letters, digits
/// and hyphens in at least two dot-separated parts, the last one letters.
fn domain(rest: &str) -> bool {
    let host = host(rest);
    let mut parts = host.split('.');
    let Some(last) = parts.next_back() else {
        return false;
    };
    let mut others = 0;
    for part in parts {
        if part.is_empty() || !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return false;
        }
        others += 1;
    }
    others >= 1 && last.len() >= 2 && last.chars().all(|c| c.is_ascii_alphabetic())
}

/// Whether the host ends in something sites really end in.
fn ending(rest: &str) -> bool {
    host(rest)
        .rsplit('.')
        .next()
        .is_some_and(|last| ENDINGS.contains(&last))
}

/// The part before the path, query or port.
fn host(rest: &str) -> &str {
    rest.split(['/', '?', '#', ':']).next().unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_found_with_and_without_a_scheme() {
        assert_eq!(
            links("see https://example.com/a?b=1, then github.com/xevrion/gyotaku."),
            [
                "https://example.com/a?b=1",
                "https://github.com/xevrion/gyotaku"
            ]
        );
        assert_eq!(links("(www.gyotaku.app)"), ["https://www.gyotaku.app"]);
        assert_eq!(links("docs.rs/ort docs.rs/ort"), [] as [&str; 0]);
        assert_eq!(
            links("localhost:3000 and http://localhost:3000"),
            [] as [&str; 0]
        );
        assert_eq!(links("HTTP://Example.COM"), ["HTTP://Example.COM"]);
        assert_eq!(
            links("gyotaku.app gyotaku.app news.ycombinator.com"),
            ["https://gyotaku.app", "https://news.ycombinator.com"]
        );
    }

    #[test]
    fn file_names_and_versions_are_not_links() {
        for text in [
            "main.rs README.md setup.py install.sh index.js app.ts",
            "v1.2.3 0.1.8 3.14 e.g. i.e. etc.",
            "Screenshot 2026-10-06 at 3.42.10 PM.png",
            "self.index.find(query) std::fs::read",
            "hello.world foo.bar",
            "...",
        ] {
            assert_eq!(links(text), [] as [&str; 0], "{text}");
            assert_eq!(has(text), 0, "{text}");
        }
    }

    #[test]
    fn emails_are_told_from_links() {
        assert_eq!(has("write to yash@example.com."), EMAIL);
        assert_eq!(has("first.last+tag@mail.example.co.uk"), EMAIL);
        assert_eq!(has("yash@example.com or gyotaku.app"), LINK | EMAIL);
        assert_eq!(links("yash@example.com"), [] as [&str; 0]);
        // A handle, a decorator, half an address.
        assert_eq!(has("@xevrion @dataclass user@ @example.com user@host"), 0);
        // Credentials in a url are a link, not an email.
        assert_eq!(has("https://user@example.com/x"), 0);
    }
}
