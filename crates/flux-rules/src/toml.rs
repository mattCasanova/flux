//! Just enough of TOML to read `clippy.toml` and the lint tables of
//! a manifest: tables, and `key = value` with the value kept as
//! text. Flux adds no parser for this crate to depend on.

/// One `key = value`, and the `[table]` it is under ("" for none).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) table: String,
    pub(crate) key: String,
    /// As written, on one line, comments out.
    pub(crate) value: String,
}

/// Every entry of `text`, in order. A value that opens a bracket
/// runs on to the line that closes it.
pub(crate) fn entries(text: &str) -> Vec<Entry> {
    let mut table = String::new();
    let mut out = Vec::new();
    let mut open: Option<Entry> = None;
    let text = without_long_strings(text);
    for line in text.lines() {
        let line = without_comment(line).trim();
        if let Some(entry) = &mut open {
            entry.value.push(' ');
            entry.value.push_str(line);
        } else if let Some(name) = line.strip_prefix('[') {
            table = name.trim_end_matches(']').trim().to_string();
        } else if let Some((key, value)) = line.split_once('=') {
            open = Some(Entry {
                table: table.clone(),
                key: key.trim().trim_matches(['"', '\'']).to_string(),
                value: value.trim().to_string(),
            });
        }
        if open.as_ref().is_some_and(|entry| balanced(&entry.value)) {
            out.extend(open.take());
        }
    }
    out.extend(open);
    out
}

/// The entries of one table.
pub(crate) fn table<'a>(entries: &'a [Entry], name: &str) -> Vec<&'a Entry> {
    entries.iter().filter(|entry| entry.table == name).collect()
}

/// `text` split where it is inside a string and where it is not:
/// each character with whether a string holds it. A string is
/// `"…"`, where a backslash takes the next character along, or
/// `'…'`, which has no such thing.
fn quoted(text: &str) -> impl Iterator<Item = (usize, char, bool)> + '_ {
    let mut inside: Option<char> = None;
    let mut escaped = false;
    text.char_indices().map(move |(at, c)| {
        let was = inside;
        match inside {
            Some(quote) if c == quote && !escaped => inside = None,
            None if c == '"' || c == '\'' => inside = Some(c),
            _ => {}
        }
        escaped = inside == Some('"') && !escaped && c == '\\';
        (at, c, was.is_some() && inside.is_some())
    })
}

/// `text` with every string of three quotes, which may run over
/// many lines, cut down to an empty string: nothing in one is a
/// table or a key.
fn without_long_strings(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let next = ["\"\"\"", "'''"]
            .into_iter()
            .filter_map(|quotes| Some((rest.find(quotes)?, quotes)))
            .min();
        let Some((open, quotes)) = next else {
            out.push_str(rest);
            return out;
        };
        out.push_str(rest.get(..open).unwrap_or(""));
        out.push_str("\"\"");
        let after = rest.get(open + 3..).unwrap_or("");
        let close = after.find(quotes);
        rest = close.and_then(|close| after.get(close + 3..)).unwrap_or("");
    }
}

fn without_comment(line: &str) -> &str {
    let end = quoted(line).find(|(_, c, inside)| *c == '#' && !inside);
    end.map_or(line, |(at, _, _)| line.get(..at).unwrap_or(line))
}

/// Whether every bracket opened in `value` is closed.
fn balanced(value: &str) -> bool {
    let count = |wanted: [char; 2]| {
        quoted(value)
            .filter(|(_, c, inside)| !inside && wanted.contains(c))
            .count()
    };
    count(['[', '{']) == count([']', '}'])
}

/// The strings written in `value`, without their quotes.
pub(crate) fn strings(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    for (_, c, inside) in quoted(value) {
        match (&mut current, inside) {
            (Some(text), true) => text.push(c),
            (Some(_), false) => out.extend(current.take()),
            (None, _) if c == '"' || c == '\'' => current = Some(String::new()),
            (None, _) => {}
        }
    }
    out
}

#[test]
fn entries_are_read_with_their_tables() {
    let text = "a = 1 # one\n\n[t.u]\nb = \"x # y\"\n\"c\" = { level = \"warn\", priority = -1 }\n";
    let read: Vec<(String, String, String)> = entries(text)
        .into_iter()
        .map(|entry| (entry.table, entry.key, entry.value))
        .collect();
    let expected = [
        ("", "a", "1"),
        ("t.u", "b", "\"x # y\""),
        ("t.u", "c", "{ level = \"warn\", priority = -1 }"),
    ]
    .map(|(table, key, value)| (table.to_string(), key.to_string(), value.to_string()));
    assert_eq!(read, expected);
}

#[test]
fn a_value_runs_to_the_bracket_that_closes_it() {
    let text = "list = [\n    { path = \"a::b\", reason = \"no [\" }, # why\n    \"c::d\",\n]\nnext = true\n";
    let read = entries(text);
    assert_eq!(read.len(), 2);
    assert_eq!(
        read[0].value,
        "[ { path = \"a::b\", reason = \"no [\" }, \"c::d\", ]"
    );
    assert_eq!(strings(&read[0].value), ["a::b", "no [", "c::d"]);
    assert_eq!(read[1].key, "next");
    assert_eq!(table(&read, "").len(), 2);
    assert!(table(&read, "lints").is_empty());
}

#[test]
fn an_escaped_quote_does_not_end_a_string() {
    assert_eq!(strings(r#"["a \" # b", "c"]"#), [r#"a \" # b"#, "c"]);
    assert_eq!(
        without_comment(r#"a = "x \" # y" # z"#),
        r#"a = "x \" # y" "#
    );
}

#[test]
fn a_string_in_single_quotes_is_a_string() {
    assert_eq!(strings("{ level = 'allow', priority = 1 }"), ["allow"]);
    assert_eq!(
        strings("['a \"b\" # c', \"d 'e'\"]"),
        ["a \"b\" # c", "d 'e'"]
    );
    assert_eq!(without_comment("a = 'x # y' # z"), "a = 'x # y' ");
    // No backslash escapes in single quotes.
    assert_eq!(strings("['a\\', 'b']"), ["a\\", "b"]);
}

#[test]
fn nothing_inside_a_long_string_is_read() {
    let text = "a = \"\"\"\n[lints]\nworkspace = true\n\"\"\"\nb = '''\n[x]\n'''\n[real]\nc = 1\n";
    let read: Vec<(String, String)> = entries(text)
        .into_iter()
        .map(|entry| (entry.table, entry.key))
        .collect();
    let expected = [("", "a"), ("", "b"), ("real", "c")]
        .map(|(table, key)| (table.to_string(), key.to_string()));
    assert_eq!(read, expected);
}
