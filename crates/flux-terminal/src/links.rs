//! Links in what the terminal shows: where a URL starts and ends in a
//! line of text.
//!
//! Text in, ranges out. A URL is found by its scheme (`https://` and
//! the few others below), runs to the next blank or bracket-like
//! sign, and loses the punctuation a sentence leaves on its end.
//! Links a program marks itself (OSC 8) need none of this: the
//! terminal has their target on each cell.

/// The schemes Flux will find in plain text, and open.
pub const SCHEMES: [&str; 4] = ["https://", "http://", "file://", "mailto:"];

/// True if `target` starts with a scheme Flux opens. Asked again at
/// the moment of opening: a link a program marked can point anywhere.
pub fn opens(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    SCHEMES.iter().any(|scheme| lower.starts_with(scheme)) && !target.chars().any(char::is_control)
}

/// Where the scheme that ends at the colon `line[colon]` starts, if
/// one of [`SCHEMES`] does end there.
fn scheme_ending_at(line: &[char], colon: usize) -> Option<usize> {
    let slashes = line.get(colon + 1) == Some(&'/') && line.get(colon + 2) == Some(&'/');
    SCHEMES.iter().find_map(|scheme| {
        let name = scheme.trim_end_matches('/').trim_end_matches(':');
        if scheme.ends_with("//") != slashes && scheme.ends_with("//") {
            return None;
        }
        let start = colon.checked_sub(name.len())?;
        let matches = line
            .get(start..colon)?
            .iter()
            .zip(name.chars())
            .all(|(a, b)| a.to_ascii_lowercase() == b);
        // A scheme in the middle of a word (`xhttp://`) is not one.
        let after_a_word = start
            .checked_sub(1)
            .and_then(|before| line.get(before))
            .is_some_and(|c| c.is_alphanumeric());
        (matches && !after_a_word).then_some(start)
    })
}

/// The URLs in `line`: each as characters `start..end`.
///
/// One pass, and nothing is looked at twice: this runs on every line
/// on screen each time a pane is drawn, and most lines have colons
/// (times, `ls -l`) and no URL.
#[must_use]
pub fn urls(line: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut from = 0;
    let mut colon = 0;
    while let Some(&c) = line.get(colon) {
        if c != ':' {
            colon += 1;
            continue;
        }
        let Some(start) = scheme_ending_at(line, colon).filter(|start| *start >= from) else {
            colon += 1;
            continue;
        };
        // Past `//` where the scheme has it. `mailto:` has none: one
        // slash after it is the first character of what it names.
        let slashes = line.get(colon + 1) == Some(&'/') && line.get(colon + 2) == Some(&'/');
        let body = colon + if slashes { 3 } else { 1 };
        // To the next blank or bracket-like sign — or the next URL,
        // when two stand with nothing between them.
        let mut end = body;
        let (mut round, mut square) = (0i32, 0i32);
        while let Some(&c) = line.get(end).filter(|c| part_of_a_url(**c)) {
            if c == ':' && end > body && scheme_ending_at(line, end).is_some() {
                // Back to before that scheme's name (and a comma).
                end = scheme_ending_at(line, end).unwrap_or(end);
                break;
            }
            match c {
                '(' => round += 1,
                ')' => round -= 1,
                '[' => square += 1,
                ']' => square -= 1,
                _ => {}
            }
            end += 1;
        }
        // What a sentence leaves on the end is not the URL's: a full
        // stop, a comma, emphasis marks, a closing bracket that was
        // opened before the URL began.
        while end > body {
            match line.get(end - 1) {
                Some(')') if round < 0 => round += 1,
                Some(']') if square < 0 => square += 1,
                Some(c) if ".,;:!?'\"*_~…。、".contains(*c) => {}
                _ => break,
            }
            end -= 1;
        }
        if end > body {
            found.push((start, end));
            from = end;
        }
        colon = end.max(colon + 1);
    }
    found
}

/// The path a `file://` URL names on this machine: `None` for one on
/// another host, or one that is not a path at all.
#[must_use]
pub fn file_url_path(url: &str) -> Option<std::path::PathBuf> {
    let (scheme, rest) = url.split_at_checked(7)?;
    if !scheme.eq_ignore_ascii_case("file://") {
        return None;
    }
    let (host, path) = rest.split_at_checked(rest.find('/')?)?;
    if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
        return None;
    }
    let path = percent_encoding::percent_decode_str(path)
        .decode_utf8()
        .ok()?;
    Some(std::path::PathBuf::from(path.into_owned()))
}

fn part_of_a_url(c: char) -> bool {
    !(c.is_whitespace() || c.is_control() || "<>\"`{}|^\\".contains(c) || c == '\0' || unseen(c))
}

/// A character that draws nothing or reorders its neighbors: no part
/// of a URL anyone meant, and not to be shown in one.
#[must_use]
pub const fn unseen(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
    )
}

/// The host a web URL leads to: what stands between `//` (and any
/// `user@`) and the first `/`, `?` or `#`, port left off. `None` for
/// a URL with no host (`mailto:`).
#[must_use]
pub fn host(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    // An IPv6 address keeps its brackets and loses only a port after.
    let host = match host.rfind(']') {
        Some(close) => host.get(..=close)?,
        None => host.split(':').next()?,
    };
    (!host.is_empty()).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(line: &str) -> Vec<String> {
        let chars: Vec<char> = line.chars().collect();
        urls(&chars)
            .into_iter()
            .map(|(start, end)| chars[start..end].iter().collect())
            .collect()
    }

    #[test]
    fn urls_are_found_by_their_scheme() {
        assert_eq!(
            found("see https://example.com/a?b=1#c and http://localhost:3000"),
            ["https://example.com/a?b=1#c", "http://localhost:3000"]
        );
        assert_eq!(found("HTTPS://Example.com"), ["HTTPS://Example.com"]);
        assert_eq!(
            found("mailto:me@example.com now"),
            ["mailto:me@example.com"]
        );
        assert_eq!(found("file:///tmp/a.txt"), ["file:///tmp/a.txt"]);
        assert_eq!(found("no links here: ftp://x ssh://y"), [""; 0]);
        assert_eq!(found("xhttp://not.one"), [""; 0]);
        assert_eq!(found("https:// alone"), [""; 0]);
    }

    #[test]
    fn what_a_sentence_leaves_on_the_end_is_left_off() {
        assert_eq!(found("Go to https://example.com."), ["https://example.com"]);
        assert_eq!(found("(https://example.com/a)"), ["https://example.com/a"]);
        assert_eq!(found("\"https://example.com\","), ["https://example.com"]);
        assert_eq!(found("<https://example.com>"), ["https://example.com"]);
        // A bracket the URL opened is the URL's.
        assert_eq!(
            found("https://en.wikipedia.org/wiki/Rust_(language)."),
            ["https://en.wikipedia.org/wiki/Rust_(language)"]
        );
        assert_eq!(found("[docs](https://a.b/c)!"), ["https://a.b/c"]);
    }

    #[test]
    fn urls_that_stand_together_or_in_emphasis() {
        assert_eq!(
            found("https://a.b/x,https://c.d/y"),
            ["https://a.b/x", "https://c.d/y"]
        );
        assert_eq!(found("**https://a.b/c**"), ["https://a.b/c"]);
        assert_eq!(
            found("_https://a.b/c_ and https://a.b/d…"),
            ["https://a.b/c", "https://a.b/d"]
        );
        assert_eq!(found("http://[::1]:8080/x"), ["http://[::1]:8080/x"]);
        assert_eq!(found("https://a.b/c\u{200b}d"), ["https://a.b/c"]);
        // Times and paths with colons are not links.
        assert_eq!(found("12:34:56 drwxr-xr-x a:b file: x"), [""; 0]);
    }

    /// A screenful of closing brackets after a URL, or of colons with
    /// no URL, is read in one pass.
    #[test]
    fn hostile_lines_are_read_quickly() {
        let mut line: Vec<char> = "https://a".chars().collect();
        line.extend(std::iter::repeat_n(')', 30_000));
        let began = std::time::Instant::now();
        assert_eq!(urls(&line), [(0, 9)]);
        let colons: Vec<char> = "12:34:56 ".chars().cycle().take(30_000).collect();
        assert!(urls(&colons).is_empty());
        assert!(
            began.elapsed() < std::time::Duration::from_millis(250),
            "{:?}",
            began.elapsed()
        );
    }

    #[test]
    fn the_host_is_where_a_url_leads() {
        assert_eq!(host("https://example.com/a"), Some("example.com"));
        assert_eq!(host("https://example.com:8443?x"), Some("example.com"));
        assert_eq!(
            host("https://accounts.example.com.a.a@evil.example/x"),
            Some("evil.example")
        );
        assert_eq!(host("http://[::1]:8080/"), Some("[::1]"));
        assert_eq!(host("mailto:a@b.c"), None);
        assert_eq!(host("https:///x"), None);
    }

    #[test]
    fn a_file_url_is_a_path_on_this_machine_or_nothing() {
        let path = |url| file_url_path(url).map(|p| p.display().to_string());
        assert_eq!(
            path("file:///tmp/a%20b.txt").as_deref(),
            Some("/tmp/a b.txt")
        );
        assert_eq!(
            path("file://localhost/etc/hosts").as_deref(),
            Some("/etc/hosts")
        );
        assert_eq!(path("FILE:///x").as_deref(), Some("/x"));
        assert_eq!(path("file://other.host/etc/hosts"), None);
        assert_eq!(path("file://nopath"), None);
        assert_eq!(path("https://example.com/a"), None);
    }

    #[test]
    fn only_some_schemes_are_opened() {
        assert!(opens("https://example.com"));
        assert!(opens("HTTP://example.com"));
        assert!(opens("mailto:a@b.c"));
        for target in [
            "javascript:alert(1)",
            "ssh://host",
            "x-apple-shortcut://run",
            "",
            "https://a\nb",
            " https://example.com",
        ] {
            assert!(!opens(target), "{target:?}");
        }
    }

    /// `https:` wants both of its slashes: one, or one out of place,
    /// is not a link.
    #[test]
    fn a_scheme_short_of_its_slashes_is_not_a_link() {
        for line in ["https:/a.b/c", "https:x/y", "see http:/x and file:a/b"] {
            assert_eq!(found(line), [""; 0], "{line:?}");
        }
    }

    /// `mailto:` has no slashes of its own: what follows the colon
    /// is the link's body from its first character, a slash or not.
    #[test]
    fn a_mailto_body_starts_right_after_the_colon() {
        for (line, url) in [
            ("mailto:/x", "mailto:/x"),
            ("mailto:/ab c", "mailto:/ab"),
            ("mailto:a", "mailto:a"),
            ("mailto://x.", "mailto://x"),
        ] {
            assert_eq!(found(line), [url], "{line:?}");
        }
        assert_eq!(found("mailto:// then"), [""; 0]);
    }

    /// A closing bracket belongs to the URL only if the URL opened
    /// it; each one opened before the URL takes one off the end.
    #[test]
    fn brackets_are_counted_round_and_square() {
        for (line, url) in [
            ("[https://a.b/c]", "https://a.b/c"),
            ("http://[::1]", "http://[::1]"),
            ("(see https://a.b/(c))", "https://a.b/(c)"),
            ("[see https://a.b/[c]]", "https://a.b/[c]"),
            ("[[https://a.b/c]]", "https://a.b/c"),
            ("https://a.b/[[c]]", "https://a.b/[[c]]"),
        ] {
            assert_eq!(found(line), [url], "{line:?}");
        }
    }
}
