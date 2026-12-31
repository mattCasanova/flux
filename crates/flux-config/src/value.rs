use flux_math::num::f32_from_f64;
use toml::{Table, Value};

use crate::constants::AUTO;
use crate::error::{Problem, Wanted};
use crate::setting::{Choice, Name, Number, OnOffOrAuto, OnOrOff, Setting, Text, Whole};

pub(crate) trait Reads {
    type Value;

    fn unset(&self) -> Self::Value;

    fn usable(&self, written: &Value) -> Result<Self::Value, Mistake>;
}

// What is wrong with a value as written. Which setting it is, `read`
// adds: a kind knows only itself.
#[derive(Debug)]
pub(crate) enum Mistake {
    Wrong(Wanted),
    Refused {
        value: String,
        least: String,
        most: String,
        kept: String,
    },
    NotListed {
        word: String,
        listed: Vec<&'static str>,
        kept: &'static str,
    },
}

// A setting the file does not set, or sets to what cannot be used
// (which is then named in `problems`), is what its row says it is
// when unset.
pub(crate) fn read<K: Reads>(
    table: &Table,
    row: &Setting<K>,
    problems: &mut Vec<Problem>,
) -> K::Value {
    let Some(written) = written(table, row) else {
        return row.kind.unset();
    };
    row.kind.usable(written).unwrap_or_else(|mistake| {
        problems.push(problem(row, mistake));
        row.kind.unset()
    })
}

// Whether the file sets it at all, to whatever: for a setting whose
// absence means something no value of its kind does.
pub(crate) fn is_set<K>(table: &Table, row: &Setting<K>) -> bool {
    written(table, row).is_some()
}

fn written<'a, K>(table: &'a Table, row: &Setting<K>) -> Option<&'a Value> {
    table.get(row.section)?.as_table()?.get(row.key)
}

fn problem<K>(row: &Setting<K>, mistake: Mistake) -> Problem {
    let Setting { section, key, .. } = *row;
    match mistake {
        Mistake::Wrong(wanted) => Problem::WrongType {
            section,
            key,
            wanted,
        },
        Mistake::Refused {
            value,
            least,
            most,
            kept,
        } => Problem::Refused {
            section,
            key,
            value,
            least,
            most,
            kept,
        },
        Mistake::NotListed { word, listed, kept } => Problem::NotListed {
            section,
            key,
            word,
            listed,
            kept,
        },
    }
}

impl Reads for OnOrOff {
    type Value = bool;

    fn unset(&self) -> bool {
        self.default
    }

    fn usable(&self, written: &Value) -> Result<bool, Mistake> {
        let Value::Boolean(on) = written else {
            return Err(Mistake::Wrong(Wanted::TrueOrFalse));
        };
        Ok(*on)
    }
}

impl Reads for Whole {
    type Value = u32;

    fn unset(&self) -> u32 {
        self.default
    }

    fn usable(&self, written: &Value) -> Result<u32, Mistake> {
        let Value::Integer(whole) = written else {
            return Err(Mistake::Wrong(Wanted::WholeNumber));
        };
        match u32::try_from(*whole) {
            Ok(whole) if (self.least..=self.most).contains(&whole) => Ok(whole),
            Ok(_) | Err(_) => Err(Mistake::Refused {
                value: whole.to_string(),
                least: self.least.to_string(),
                most: self.most.to_string(),
                kept: self.default.to_string(),
            }),
        }
    }
}

impl Reads for Number {
    type Value = f32;

    fn unset(&self) -> f32 {
        self.default
    }

    // Whole or not, as in the old Flux's file (`width = 230`).
    fn usable(&self, written: &Value) -> Result<f32, Mistake> {
        let (number, as_written) = match written {
            // One too big for an i32 is far past any most, so refused.
            Value::Integer(whole) => (
                i32::try_from(*whole).map_or(f64::INFINITY, f64::from),
                whole.to_string(),
            ),
            Value::Float(number) => (*number, number.to_string()),
            Value::String(_)
            | Value::Boolean(_)
            | Value::Datetime(_)
            | Value::Array(_)
            | Value::Table(_) => return Err(Mistake::Wrong(Wanted::Number)),
        };
        // NaN fails both, so it is refused too.
        if number >= f64::from(self.least) && number <= f64::from(self.most) {
            return Ok(f32_from_f64(number));
        }
        Err(Mistake::Refused {
            value: as_written,
            least: self.least.to_string(),
            most: self.most.to_string(),
            kept: self.default.to_string(),
        })
    }
}

impl Reads for Text {
    type Value = String;

    fn unset(&self) -> String {
        self.default.to_owned()
    }

    fn usable(&self, written: &Value) -> Result<String, Mistake> {
        let Value::String(text) = written else {
            return Err(Mistake::Wrong(Wanted::Text));
        };
        Ok(text.clone())
    }
}

impl Reads for Name {
    type Value = Option<String>;

    fn unset(&self) -> Option<String> {
        None
    }

    fn usable(&self, written: &Value) -> Result<Option<String>, Mistake> {
        let Value::String(name) = written else {
            return Err(Mistake::Wrong(Wanted::Text));
        };
        Ok(Some(name.clone()))
    }
}

// None for "auto".
impl Reads for OnOffOrAuto {
    type Value = Option<bool>;

    fn unset(&self) -> Option<bool> {
        None
    }

    fn usable(&self, written: &Value) -> Result<Option<bool>, Mistake> {
        match written {
            Value::Boolean(on) => Ok(Some(*on)),
            Value::String(word) if word == AUTO => Ok(None),
            Value::String(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Datetime(_)
            | Value::Array(_)
            | Value::Table(_) => Err(Mistake::Wrong(Wanted::OnOffOrAuto)),
        }
    }
}

impl<T: Copy> Reads for Choice<T> {
    type Value = T;

    fn unset(&self) -> T {
        self.default.1
    }

    // Whatever its capitals, as the old Flux read `weight = "Bold"`.
    fn usable(&self, written: &Value) -> Result<T, Mistake> {
        let Value::String(word) = written else {
            return Err(Mistake::Wrong(Wanted::Text));
        };
        self.pairs()
            .find(|(listed, _)| listed.eq_ignore_ascii_case(word))
            .map(|(_, value)| value)
            .ok_or_else(|| Mistake::NotListed {
                word: word.clone(),
                listed: self.words(),
                kept: self.default.0,
            })
    }
}
