use std::path::PathBuf;

use arboard::Error;

use crate::error::{ClipboardError, Kind};
use crate::held::Held;

// The three reads the library has, each in the library's own
// words, so that what is made of them is tested with a made-up
// board and no clipboard.
pub(crate) trait Board {
    fn files(&mut self) -> Result<Vec<PathBuf>, Error>;
    fn text(&mut self) -> Result<String, Error>;
    // Read and decoded whole: the library has no cheaper question.
    fn picture(&mut self) -> Result<(), Error>;
}

// What a board holds, the old Flux's order: its files, else its
// text, else whether it holds a picture. The picture is asked for
// last, and only where there is nothing else: the system's
// clipboard reads one whole to say it is there.
//
// A read that fails ends it: the board is asked nothing more, so
// one that will not answer says so once.
pub(crate) fn held(board: &mut impl Board) -> Result<Held, ClipboardError> {
    let files = taken(Kind::Files, board.files())?;
    if let Some(files) = files.filter(|files| !files.is_empty()) {
        return Ok(Held::Files(files));
    }
    let text = taken(Kind::Text, board.text())?;
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        return Ok(Held::Text(text));
    }
    if picture_there(board.picture())? {
        return Ok(Held::Picture);
    }
    Ok(Held::Nothing)
}

// A board with nothing of a kind on it, as an empty one is, is no
// failure: the library says so as an error of its own.
//
// On X11 the same word comes back from a read that timed out: the
// library waits 4 seconds for the program that owns the clipboard
// to answer (`platform/linux/x11.rs`, `LONG_TIMEOUT_DUR`) and then
// says nothing is there. The two cannot be told apart here, so a
// clipboard whose owner hangs reads as an empty one, a read late.
fn taken<T>(kind: Kind, read: Result<T, Error>) -> Result<Option<T>, ClipboardError> {
    match read {
        Ok(found) => Ok(Some(found)),
        Err(Error::ContentNotAvailable) => {
            log::debug!("the clipboard holds no {kind}");
            Ok(None)
        }
        Err(cause) => Err(ClipboardError::NotRead {
            kind,
            cause: Box::new(cause),
        }),
    }
}

// A picture that could not be decoded is there all the same.
fn picture_there(read: Result<(), Error>) -> Result<bool, ClipboardError> {
    match read {
        Err(cause @ Error::ConversionFailure) => {
            log::warn!("the clipboard holds a picture that could not be read: {cause}");
            Ok(true)
        }
        other => Ok(taken(Kind::Picture, other)?.is_some()),
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;
    use std::path::PathBuf;

    use arboard::Error;
    use flux_testlog::logged;
    use log::Level;

    use super::{Board, held};
    use crate::error::{ClipboardError, Kind};
    use crate::held::Held;

    // A board that answers each read as the test says, and notes
    // which reads were made.
    struct MadeUp {
        files: Result<Vec<PathBuf>, Error>,
        text: Result<String, Error>,
        picture: Result<(), Error>,
        asked: Vec<Kind>,
    }

    // A read is made once, so each answer is taken, and one asked
    // for again is "nothing of that kind".
    fn once<T>(answer: &mut Result<T, Error>) -> Result<T, Error> {
        std::mem::replace(answer, Err(Error::ContentNotAvailable))
    }

    impl Board for MadeUp {
        fn files(&mut self) -> Result<Vec<PathBuf>, Error> {
            self.asked.push(Kind::Files);
            once(&mut self.files)
        }

        fn text(&mut self) -> Result<String, Error> {
            self.asked.push(Kind::Text);
            once(&mut self.text)
        }

        fn picture(&mut self) -> Result<(), Error> {
            self.asked.push(Kind::Picture);
            once(&mut self.picture)
        }
    }

    const NONE: Error = Error::ContentNotAvailable;

    fn empty() -> MadeUp {
        MadeUp {
            files: Err(NONE),
            text: Err(NONE),
            picture: Err(NONE),
            asked: Vec::new(),
        }
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn broken() -> Error {
        Error::Unknown {
            description: "the system said no".to_owned(),
        }
    }

    #[test]
    fn files_come_before_text_and_nothing_more_is_asked() {
        let mut board = MadeUp {
            files: Ok(paths(&["/a/one", "/b/two"])),
            text: Ok("one".to_owned()),
            picture: Ok(()),
            ..empty()
        };
        assert_eq!(
            held(&mut board).ok(),
            Some(Held::Files(paths(&["/a/one", "/b/two"])))
        );
        assert_eq!(board.asked, [Kind::Files]);
    }

    #[test]
    fn text_is_held_where_there_are_no_files_and_the_picture_is_not_asked_for() {
        for files in [Err(NONE), Ok(Vec::new())] {
            let mut board = MadeUp {
                files,
                text: Ok("echo hello".to_owned()),
                picture: Ok(()),
                ..empty()
            };
            assert_eq!(
                held(&mut board).ok(),
                Some(Held::Text("echo hello".to_owned()))
            );
            assert_eq!(board.asked, [Kind::Files, Kind::Text]);
        }
    }

    #[test]
    fn a_picture_is_held_only_where_there_are_neither_files_nor_text() {
        for text in [Err(NONE), Ok(String::new())] {
            let mut board = MadeUp {
                text,
                picture: Ok(()),
                ..empty()
            };
            assert_eq!(held(&mut board).ok(), Some(Held::Picture));
            assert_eq!(board.asked, [Kind::Files, Kind::Text, Kind::Picture]);
        }
    }

    #[test]
    fn a_board_with_none_of_the_three_holds_nothing_and_that_is_no_error() {
        let mut board = empty();
        let (read, lines) = logged(|| held(&mut board));
        assert_eq!(read.ok(), Some(Held::Nothing));
        assert_eq!(
            lines,
            [
                (Level::Debug, "the clipboard holds no files".to_owned()),
                (Level::Debug, "the clipboard holds no text".to_owned()),
                (Level::Debug, "the clipboard holds no picture".to_owned()),
            ]
        );
    }

    #[test]
    fn a_picture_that_cannot_be_decoded_is_a_picture_and_a_warning() {
        let mut board = MadeUp {
            picture: Err(Error::ConversionFailure),
            ..empty()
        };
        let (read, lines) = logged(|| held(&mut board));
        assert_eq!(read.ok(), Some(Held::Picture));
        let warnings: Vec<&String> = lines
            .iter()
            .filter(|(level, _)| *level == Level::Warn)
            .map(|(_, line)| line)
            .collect();
        assert_eq!(warnings.len(), 1, "{lines:?}");
        assert!(
            warnings[0].starts_with("the clipboard holds a picture that could not be read: "),
            "{warnings:?}"
        );
    }

    // The old Flux's: a board that will not answer is asked nothing
    // more for the same press.
    #[test]
    fn a_read_that_fails_is_an_error_naming_its_kind_and_ends_the_reading() {
        let failing_at = [
            (
                MadeUp {
                    files: Err(broken()),
                    text: Ok("text".to_owned()),
                    ..empty()
                },
                Kind::Files,
                "the clipboard's files could not be read",
                vec![Kind::Files],
            ),
            (
                MadeUp {
                    text: Err(Error::ClipboardOccupied),
                    picture: Ok(()),
                    ..empty()
                },
                Kind::Text,
                "the clipboard's text could not be read",
                vec![Kind::Files, Kind::Text],
            ),
            (
                MadeUp {
                    picture: Err(broken()),
                    ..empty()
                },
                Kind::Picture,
                "the clipboard's picture could not be read",
                vec![Kind::Files, Kind::Text, Kind::Picture],
            ),
        ];
        for (mut board, failed, words, asked) in failing_at {
            let Err(error) = held(&mut board) else {
                panic!("{failed:?} was read");
            };
            assert_eq!(error.to_string(), words);
            assert!(
                matches!(&error, ClipboardError::NotRead { kind, .. } if *kind == failed),
                "{error:?}"
            );
            assert!(error.source().is_some(), "{words}: the library's own words");
            assert_eq!(board.asked, asked, "{words}");
        }
    }

    // A decoding that failed for text is a failure: only a picture
    // is there all the same.
    #[test]
    fn text_that_cannot_be_decoded_is_an_error() {
        let mut board = MadeUp {
            text: Err(Error::ConversionFailure),
            ..empty()
        };
        assert!(matches!(
            held(&mut board),
            Err(ClipboardError::NotRead {
                kind: Kind::Text,
                ..
            })
        ));
    }

    // The library takes the line end off each path of a list of
    // copied files itself (`paths_from_uri_list`), so a return a
    // path still has is the file's own name.
    #[test]
    fn a_files_path_is_handed_on_as_the_library_gave_it() {
        let named = ["/a/one\r", "/b/two", "/c/th\rree\r\r"];
        let mut board = MadeUp {
            files: Ok(paths(&named)),
            ..empty()
        };
        assert_eq!(held(&mut board).ok(), Some(Held::Files(paths(&named))));
    }
}
