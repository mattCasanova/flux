use std::path::PathBuf;

use flux_math::num::{f32_from_f64, f64_from_f32};
use flux_mux::{Axis, Layout, NodeLayout, TabLayout};
use toml::{Table, Value};

use crate::constants::{
    A_KIND, A_LIST_OF_TABLES, A_NUMBER_WITH_A_POINT, A_TABLE, A_WHOLE_NUMBER, ACROSS, AN_AXIS,
    AXIS, CURRENT, DOWN, FIRST, FOCUS, FOLDER, KIND, MOST_BYTES, PANE, RATIO, ROOT, SECOND, SPLIT,
    TABS, TEXT, VERSION, VERSION_KEY,
};
use crate::error::{Holder, Unread, Unwritten};

// The layout as the text of a TOML file, ported from the old Flux's,
// which had a library write it. Refused where `from_text` would not
// read it back: a layout past the limits is an error here, at the save,
// and not a lost session at the next start.
pub fn to_text(layout: &Layout) -> Result<String, Unwritten> {
    layout.check()?;
    let mut file = Table::new();
    file.insert(VERSION_KEY.to_owned(), Value::Integer(VERSION));
    file.insert(CURRENT.to_owned(), whole(layout.current)?);
    let tabs: Result<Vec<Value>, Unwritten> = layout.tabs.iter().map(tab_as_table).collect();
    file.insert(TABS.to_owned(), Value::Array(tabs?));
    let text = file.to_string();
    if text.len() > MOST_BYTES {
        return Err(Unwritten::TooLong { bytes: text.len() });
    }
    Ok(text)
}

fn whole(count: usize) -> Result<Value, Unwritten> {
    Ok(Value::Integer(i64::try_from(count)?))
}

fn tab_as_table(tab: &TabLayout) -> Result<Value, Unwritten> {
    let mut table = Table::new();
    table.insert(FOCUS.to_owned(), whole(tab.focus)?);
    table.insert(ROOT.to_owned(), Value::Table(node_as_table(&tab.root)));
    Ok(Value::Table(table))
}

fn node_as_table(node: &NodeLayout) -> Table {
    let mut table = Table::new();
    match node {
        NodeLayout::Pane { folder } => {
            table.insert(KIND.to_owned(), Value::String(PANE.to_owned()));
            match folder.as_deref().map(|folder| (folder, folder.to_str())) {
                Some((_, Some(folder))) => {
                    table.insert(FOLDER.to_owned(), Value::String(folder.to_owned()));
                }
                // A TOML file is text. The pane opens where a new one does.
                Some((_, None)) => {
                    log::warn!("a pane's folder has a name that is not text: it is not saved");
                }
                None => {}
            }
        }
        NodeLayout::Split {
            axis,
            ratio,
            first,
            second,
        } => {
            let axis = match axis {
                Axis::Across => ACROSS,
                Axis::Down => DOWN,
            };
            table.insert(KIND.to_owned(), Value::String(SPLIT.to_owned()));
            table.insert(AXIS.to_owned(), Value::String(axis.to_owned()));
            table.insert(RATIO.to_owned(), Value::Float(f64_from_f32(*ratio)));
            table.insert(FIRST.to_owned(), Value::Table(node_as_table(first)));
            table.insert(SECOND.to_owned(), Value::Table(node_as_table(second)));
        }
    }
    table
}

// A layout from the text of a file, checked: one this gives can be
// built. Every line must be one this Flux knows, so a file a newer
// Flux wrote is refused whole and never half read.
pub fn from_text(text: &str) -> Result<Layout, Unread> {
    if text.len() > MOST_BYTES {
        return Err(Unread::TooLong { bytes: text.len() });
    }
    let file: Table = text.parse().map_err(|error: toml::de::Error| {
        let line = error.span().map(|span| line_of(text, span.start));
        Unread::NotToml { line }
    })?;
    only(&file, &[VERSION_KEY, CURRENT, TABS], Holder::File)?;
    let found = integer(&file, VERSION_KEY, Holder::File)?;
    if found != VERSION {
        return Err(Unread::Version { found });
    }
    let tabs = match file.get(TABS) {
        Some(Value::Array(tabs)) => tabs,
        Some(_) => return Err(wrong(Holder::File, TABS, A_LIST_OF_TABLES)),
        None => return Err(missing(Holder::File, TABS)),
    };
    let layout = Layout {
        current: count(&file, CURRENT, Holder::File)?,
        tabs: tabs.iter().map(tab_of).collect::<Result<_, _>>()?,
    };
    layout.check()?;
    Ok(layout)
}

fn line_of(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or(text);
    before.matches('\n').count() + 1
}

fn tab_of(value: &Value) -> Result<TabLayout, Unread> {
    let Value::Table(tab) = value else {
        return Err(wrong(Holder::File, TABS, A_LIST_OF_TABLES));
    };
    only(tab, &[FOCUS, ROOT], Holder::Tab)?;
    Ok(TabLayout {
        focus: count(tab, FOCUS, Holder::Tab)?,
        root: node_of(table(tab, ROOT, Holder::Tab)?, 0)?,
    })
}

// A tree deeper than a tab has panes holds more than a tab may, and is
// not followed down: the file may be anyone's.
fn node_of(node: &Table, deep: usize) -> Result<NodeLayout, Unread> {
    if deep >= TabLayout::MOST_PANES {
        return Err(Unread::TooDeep);
    }
    match words(node, KIND, Holder::Node)? {
        PANE => {
            only(node, &[KIND, FOLDER], Holder::Pane)?;
            let folder = match node.get(FOLDER) {
                Some(Value::String(folder)) => Some(PathBuf::from(folder)),
                Some(_) => return Err(wrong(Holder::Pane, FOLDER, TEXT)),
                None => None,
            };
            Ok(NodeLayout::Pane { folder })
        }
        SPLIT => {
            only(node, &[KIND, AXIS, RATIO, FIRST, SECOND], Holder::Split)?;
            let axis = match words(node, AXIS, Holder::Split)? {
                ACROSS => Axis::Across,
                DOWN => Axis::Down,
                _ => return Err(wrong(Holder::Split, AXIS, AN_AXIS)),
            };
            let ratio = match node.get(RATIO) {
                Some(Value::Float(ratio)) => f32_from_f64(*ratio),
                Some(_) => return Err(wrong(Holder::Split, RATIO, A_NUMBER_WITH_A_POINT)),
                None => return Err(missing(Holder::Split, RATIO)),
            };
            let side = |key| node_of(table(node, key, Holder::Split)?, deep + 1);
            Ok(NodeLayout::Split {
                axis,
                ratio,
                first: Box::new(side(FIRST)?),
                second: Box::new(side(SECOND)?),
            })
        }
        _ => Err(wrong(Holder::Node, KIND, A_KIND)),
    }
}

const fn missing(holder: Holder, key: &'static str) -> Unread {
    Unread::Missing { holder, key }
}

const fn wrong(holder: Holder, key: &'static str, wanted: &'static str) -> Unread {
    Unread::Wrong {
        holder,
        key,
        wanted,
    }
}

fn only(table: &Table, known: &[&str], holder: Holder) -> Result<(), Unread> {
    if table.keys().all(|key| known.contains(&key.as_str())) {
        Ok(())
    } else {
        Err(Unread::Unknown { holder })
    }
}

fn integer(table: &Table, key: &'static str, holder: Holder) -> Result<i64, Unread> {
    match table.get(key) {
        Some(Value::Integer(number)) => Ok(*number),
        Some(_) => Err(wrong(holder, key, A_WHOLE_NUMBER)),
        None => Err(missing(holder, key)),
    }
}

fn count(table: &Table, key: &'static str, holder: Holder) -> Result<usize, Unread> {
    let number = integer(table, key, holder)?;
    usize::try_from(number).map_err(|_below_none| wrong(holder, key, A_WHOLE_NUMBER))
}

fn words<'a>(table: &'a Table, key: &'static str, holder: Holder) -> Result<&'a str, Unread> {
    match table.get(key) {
        Some(Value::String(text)) => Ok(text),
        Some(_) => Err(wrong(holder, key, TEXT)),
        None => Err(missing(holder, key)),
    }
}

fn table<'a>(table: &'a Table, key: &'static str, holder: Holder) -> Result<&'a Table, Unread> {
    match table.get(key) {
        Some(Value::Table(inner)) => Ok(inner),
        Some(_) => Err(wrong(holder, key, A_TABLE)),
        None => Err(missing(holder, key)),
    }
}
