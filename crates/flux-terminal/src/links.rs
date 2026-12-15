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

/// The URLs in `line`: each as characters `start..end`.
pub fn urls(line: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < line.len() {
        let scheme = SCHEMES.iter().find(|scheme| {
            let scheme: Vec<char> = scheme.chars().collect();
            line.len() - at >= scheme.len()
                && line[at..at + scheme.len()]
                    .iter()
                    .zip(&scheme)
                    .all(|(a, b)| a.to_ascii_lowercase() == *b)
        });
        // A scheme in the middle of a word (`xhttp://`) is not one.
        let after_a_word = at > 0 && line[at - 1].is_alphanumeric();
        let Some(scheme) = scheme.filter(|_| !after_a_word) else {
            at += 1;
            continue;
        };
        let body = at + scheme.chars().count();
        let mut end = body;
        while end < line.len() && part_of_a_url(line[end]) {
            end += 1;
        }
        // What a sentence leaves on the end is not the URL's: a full
        // stop, a comma, a closing bracket that was opened before it.
        while end > body {
            let last = line[end - 1];
            let open = match last {
                ')' => Some('('),
                ']' => Some('['),
                _ => None,
            };
            let unbalanced = open.is_some_and(|open| {
                let count = |c: char| line[at..end].iter().filter(|x| **x == c).count();
                count(open) < count(last)
            });
            if ".,;:!?'\"".contains(last) || unbalanced {
                end -= 1;
            } else {
                break;
            }
        }
        if end > body {
            found.push((at, end));
            at = end;
        } else {
            at = body;
        }
    }
    found
}

/// The path a `file://` URL names on this machine: `None` for one on
/// another host, or one that is not a path at all.
pub fn file_url_path(url: &str) -> Option<std::path::PathBuf> {
    let rest = url
        .get(..7)
        .filter(|scheme| scheme.eq_ignore_ascii_case("file://"))
        .map(|_| &url[7..])?;
    let slash = rest.find('/')?;
    let host = &rest[..slash];
    if !(host.is_empty() || host.eq_ignore_ascii_case("localhost")) {
        return None;
    }
    let path = percent_encoding::percent_decode_str(&rest[slash..])
        .decode_utf8()
        .ok()?;
    Some(std::path::PathBuf::from(path.into_owned()))
}

fn part_of_a_url(c: char) -> bool {
    !(c.is_whitespace() || c.is_control() || "<>\"`{}|^\\".contains(c) || c == '\0')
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
        assert_eq!(found("no links here: ftp://x ssh://y"), [] as [&str; 0]);
        assert_eq!(found("xhttp://not.one"), [] as [&str; 0]);
        assert_eq!(found("https:// alone"), [] as [&str; 0]);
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
}
