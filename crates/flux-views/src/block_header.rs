use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::time::Instant;

use flux_cells::Ansi;
use flux_color::Color;
use flux_drawlist::{DrawList, Text};
use flux_font::{Font, Measure, Weight};
use flux_math::{Point, Rect};
use flux_paneframe::{End, Headed, HiddenBytes, Run};
use flux_theme::Theme;

use crate::constants::{
    HEADER_DOT, HEADER_GAP, HEADER_LINE_ALPHA, HEADER_MENU_ROOM, HEADER_TEXT_SIZE, LINE,
};
use crate::fit;
use crate::hit::Hit;
use crate::took;
use crate::view::{Context, View};

const FONT: Font = Font::ui(HEADER_TEXT_SIZE, Weight::Regular);

// What Flux says above a prompt, in the strip of room there, which is
// its bounds: the folder at its left, and at its right how the command
// typed there runs or ended. The command itself is not said: it stands
// right under. Without one, at a prompt that is open or that Ctrl+C
// left, there is the folder alone. The old Flux's heading had it all
// at the left, in the terminal's font.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlockHeader<'a> {
    pub(crate) heads: &'a Headed,
    // When the command that runs was first seen to, by whoever reads
    // the clock.
    pub(crate) since: Option<Instant>,
}

#[derive(Clone, Debug, PartialEq)]
struct Words {
    text: String,
    at: Rect,
}

// Where each part lies. The room at the right end is a menu button's,
// which comes later.
#[derive(Clone, Debug, PartialEq)]
struct Layout {
    line: Rect,
    has_failed: bool,
    folder: Option<Words>,
    dot: Option<Rect>,
    failed: Option<Words>,
    time: Option<Words>,
}

// How the command went, as far as it is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Went {
    runs: bool,
    failed: Option<String>,
    time: Option<String>,
}

impl BlockHeader<'_> {
    fn went(self, now: Instant) -> Went {
        let Some(command) = &self.heads.command else {
            return Went::default();
        };
        match command.run() {
            Run::Running => Went {
                runs: true,
                failed: None,
                time: self
                    .since
                    .and_then(|since| took::running(now.saturating_duration_since(since))),
            },
            Run::Ended(End::Known { exit_code, ran_for }) => Went {
                runs: false,
                failed: (exit_code != 0).then(|| format!("\u{2718} {exit_code}")),
                time: ran_for.map(took::took),
            },
            Run::Ended(End::NotKnown) => Went::default(),
        }
    }

    // From the right: the time, and the code or the dot before it. Then
    // the folder has what they leave, and is cut to it. A part with no
    // room is left off, the time first where the code failed.
    fn layout(self, bounds: Rect, context: Context<'_>) -> Layout {
        let went = self.went(context.now);
        let has_failed = went.failed.is_some();
        let mut room = Room {
            left: bounds.origin.x,
            right: bounds.right() - HEADER_MENU_ROOM,
            top: middle(bounds, context.text.line_height(FONT)),
            text: context.text,
        };
        let code_wide = went
            .failed
            .as_ref()
            .map_or(0.0, |code| context.text.width(code, FONT) + HEADER_GAP);
        let time = went.time.and_then(|time| room.words(time, code_wide));
        let failed = went.failed.and_then(|code| room.words(code, 0.0));
        let dot = went
            .runs
            .then(|| room.take(HEADER_DOT, 0.0))
            .flatten()
            .map(|x| Rect::new(x, middle(bounds, HEADER_DOT), HEADER_DOT, HEADER_DOT));
        Layout {
            line: Rect::new(bounds.origin.x, bounds.origin.y, bounds.size.width, LINE),
            has_failed,
            folder: self.folder(room, context.home),
            dot,
            failed,
            time,
        }
    }

    fn folder(self, room: Room<'_>, home: Option<&Path>) -> Option<Words> {
        let folder = said(self.heads.folder.as_ref()?, home);
        let text = fit::cut_path(&folder, FONT, room.right - room.left, room.text)?;
        let wide = room.text.width(&text, FONT);
        Some(Words {
            text,
            at: Rect::new(room.left, room.top, wide, room.text.line_height(FONT)),
        })
    }
}

// What is left of a header's row for the parts not yet laid, which are
// taken from its right.
#[derive(Clone, Copy, Debug)]
struct Room<'a> {
    left: f32,
    right: f32,
    top: f32,
    text: &'a dyn Measure,
}

impl Room<'_> {
    // Where something so wide starts, where there is room for it and
    // `beside` it.
    fn take(&mut self, wide: f32, beside: f32) -> Option<f32> {
        let x = self.right - wide;
        if x - beside < self.left {
            return None;
        }
        self.right = x - HEADER_GAP;
        Some(x)
    }

    fn words(&mut self, text: String, beside: f32) -> Option<Words> {
        let wide = self.text.width(&text, FONT);
        let x = self.take(wide, beside)?;
        Some(Words {
            text,
            at: Rect::new(x, self.top, wide, self.text.line_height(FONT)),
        })
    }
}

fn middle(bounds: Rect, tall: f32) -> f32 {
    bounds.origin.y + (bounds.size.height - tall) / 2.0
}

// A folder's name may hold any byte: one that is no text, or that would
// break the line, shows as a mark in its place.
fn said(folder: &HiddenBytes, home: Option<&Path>) -> String {
    let folder = Path::new(OsStr::from_bytes(folder.as_bytes()));
    let under_home = home.and_then(|home| folder.strip_prefix(home).ok());
    let text = match under_home {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.to_string_lossy()),
        None => folder.to_string_lossy().into_owned(),
    };
    text.replace(char::is_control, "\u{fffd}")
}

// The old Flux's colors, by the theme's names for what has one and else
// by the terminal colors it took them from.
struct Colors {
    folder: Color,
    time: Color,
    dot: Color,
    failed: Color,
    line: Color,
}

impl Colors {
    fn of(theme: &Theme) -> Self {
        let ansi = |color: Ansi| theme.indexed(color.number());
        Self {
            folder: ansi(Ansi::Blue),
            time: ansi(Ansi::Cyan),
            dot: theme.ui.sidebar_running,
            failed: theme.ui.sidebar_failed,
            line: ansi(Ansi::BrightBlue).with_alpha(HEADER_LINE_ALPHA),
        }
    }
}

impl View for BlockHeader<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let colors = Colors::of(context.theme);
        let layout = self.layout(bounds, context);
        let line = if layout.has_failed {
            colors.failed
        } else {
            colors.line
        };
        list.rect(layout.line, line);
        if let Some(dot) = layout.dot {
            list.rounded(dot, HEADER_DOT / 2.0, colors.dot);
        }
        for (words, color) in [
            (layout.folder, colors.folder),
            (layout.failed, colors.failed),
            (layout.time, colors.time),
        ] {
            if let Some(Words { text, at }) = words {
                list.text(Text {
                    content: text,
                    origin: Point::new(at.origin.x, at.origin.y),
                    font: FONT,
                    color,
                });
            }
        }
    }

    // A press on one is its pane's: there is nothing in it to press.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use flux_blocks::Scrollback;
    use flux_color::Color;
    use flux_drawlist::DrawList;
    use flux_math::{Point, Rect, RowsTall};
    use flux_paneframe::{CommandLine, End, Headed};
    use flux_testscene::{Given, given};

    use super::BlockHeader;
    use crate::view::View as _;
    use crate::view::tests::AsContext as _;

    // Of a pane 400 points wide, under other rows.
    const STRIP: Rect = Rect::new(240.0, 100.0, 400.0, 22.0);
    const FOLDER: &str = "/Users/someone/src/flux";

    #[derive(Clone, Copy)]
    enum Went {
        NotRun,
        Runs,
        Ended(End),
    }

    const fn ended(exit_code: i32, ms: u64) -> Went {
        Went::Ended(End::Known {
            exit_code,
            ran_for: Some(Duration::from_millis(ms)),
        })
    }

    fn headed(folder: &str, went: Went) -> Headed {
        let mut kept = Scrollback::new(9);
        kept.start_prompt(0, Some(folder.as_bytes().to_vec().into()));
        if !matches!(went, Went::NotRun) {
            kept.start(&[], CommandLine::NotKnown, None);
        }
        if let Went::Ended(end) = went {
            kept.end(&[], end);
        }
        let column = kept.column(&[], 80).with_strips(RowsTall::ROW);
        let (_, _, mut strips) = column
            .in_view(column.rest(RowsTall::of_rows(9)), RowsTall::of_rows(9))
            .into_parts();
        strips.remove(0).heads
    }

    // What it says, each with where it starts from the strip's left.
    // The made-up measure has a character 6 points wide.
    fn drawn(given: &Given, folder: &str, went: Went, ran: u64, bounds: Rect) -> DrawList {
        let context = given.context(None);
        let mut list = DrawList::new();
        BlockHeader {
            heads: &headed(folder, went),
            since: context.now.checked_sub(Duration::from_secs(ran)),
        }
        .draw(bounds, context, &mut list);
        list
    }

    fn said(list: &DrawList) -> Vec<(&str, f32, Color)> {
        list.texts()
            .map(|text| {
                let x = text.origin.x - STRIP.origin.x;
                (text.content.as_str(), x, text.color)
            })
            .collect()
    }

    fn at(folder: &str, went: Went, ran: u64, bounds: Rect) -> Vec<(String, f32)> {
        let given = given();
        said(&drawn(&given, folder, went, ran, bounds))
            .into_iter()
            .map(|(text, x, _)| (text.to_owned(), x))
            .collect()
    }

    fn words<const N: usize>(words: [(&str, f32); N]) -> Vec<(String, f32)> {
        words.map(|(text, x)| (text.to_owned(), x)).to_vec()
    }

    #[test]
    fn a_prompt_with_no_command_has_its_folder_alone_under_a_line_across_the_pane() {
        let given = given();
        let list = drawn(&given, FOLDER, Went::NotRun, 0, STRIP);
        let blue = given.theme.ansi[4];
        assert_eq!(said(&list), [("~/src/flux", 0.0, blue)]);
        let line = given.theme.ansi[12].with_alpha(0.5);
        let across = Rect::new(240.0, 100.0, 400.0, 1.0);
        assert_eq!(list.rects().collect::<Vec<_>>(), [(across, line)]);
        // In the middle of the strip: a line of 12-point text is 15.6.
        let top = list.texts().next().expect("the folder").origin.y;
        assert!((top - 103.2).abs() < 0.001, "{top}");
    }

    #[test]
    fn one_that_ended_says_how_long_it_took_before_the_room_at_the_right_end() {
        let given = given();
        let list = drawn(&given, FOLDER, ended(0, 420), 0, STRIP);
        assert_eq!(
            said(&list),
            [
                ("~/src/flux", 0.0, given.theme.ansi[4]),
                ("0.4s", 400.0 - 22.0 - 24.0, given.theme.ansi[6])
            ]
        );
        assert_eq!(list.rects().count(), 1);
    }

    #[test]
    fn one_that_failed_has_its_code_before_its_time_and_its_line_in_red() {
        let given = given();
        let list = drawn(&given, FOLDER, ended(101, 3_000), 0, STRIP);
        let red = given.theme.ui.sidebar_failed;
        assert_eq!(
            said(&list)[1..],
            [
                ("\u{2718} 101", 400.0 - 22.0 - 12.0 - 8.0 - 30.0, red),
                ("3s", 400.0 - 22.0 - 12.0, given.theme.ansi[6])
            ]
        );
        assert_eq!(list.rects().map(|(_, color)| color).next(), Some(red));
    }

    #[test]
    fn one_that_runs_has_a_dot_and_from_its_first_second_the_time_after_it() {
        let given = given();
        let dot = |ran| {
            let list = drawn(&given, FOLDER, Went::Runs, ran, STRIP);
            let (rect, color) = list.rects().nth(1).expect("a dot");
            assert_eq!(color, given.theme.ui.sidebar_running);
            (rect.origin.x - STRIP.origin.x, rect.size.width)
        };
        assert_eq!(dot(0), (400.0 - 22.0 - 6.0, 6.0));
        assert_eq!(at(FOLDER, Went::Runs, 0, STRIP).len(), 1);
        assert_eq!(dot(72), (400.0 - 22.0 - 36.0 - 8.0 - 6.0, 6.0));
        assert_eq!(
            at(FOLDER, Went::Runs, 72, STRIP)[1],
            ("1m 12s".to_owned(), 400.0 - 22.0 - 36.0)
        );
    }

    // How it ended was missed: what is known is said, and no more.
    #[test]
    fn one_whose_end_is_not_known_says_its_folder() {
        let went = Went::Ended(End::NotKnown);
        assert_eq!(at(FOLDER, went, 0, STRIP), words([("~/src/flux", 0.0)]));
        let no_clock = Went::Ended(End::Known {
            exit_code: 2_i32,
            ran_for: None,
        });
        assert_eq!(at(FOLDER, no_clock, 0, STRIP)[1].0, "\u{2718} 2");
    }

    #[test]
    fn a_long_folder_is_cut_from_its_start_to_what_the_rest_leaves() {
        let long = "/a/folder/with/a/very/long/way/down/to/where/it/is/flux";
        let narrow = Rect::new(240.0, 100.0, 160.0, 22.0);
        // 160 less the room at the end, the time, the code and two gaps.
        assert_eq!(
            at(long, ended(1, 3_000), 0, narrow),
            words([
                ("\u{2026}/it/is/flux", 0.0),
                ("\u{2718} 1", 100.0),
                ("3s", 126.0)
            ])
        );
    }

    #[test]
    fn what_has_no_room_is_left_off_the_folder_first_and_then_the_time() {
        let at = |wide| {
            let bounds = Rect::new(240.0, 100.0, wide, 22.0);
            let said = at(FOLDER, ended(1, 3_000), 0, bounds);
            said.into_iter().map(|(text, _)| text).collect::<Vec<_>>()
        };
        assert_eq!(at(63.0), ["\u{2718} 1", "3s"]);
        assert_eq!(at(50.0), ["\u{2718} 1"]);
        assert_eq!(at(30.0), [""; 0]);
    }

    #[test]
    fn a_folder_is_said_from_home_and_a_name_that_is_no_text_breaks_nothing() {
        for (folder, said) in [
            ("/Users/someone", "~"),
            ("/Users/someone/a b", "~/a b"),
            ("/Users/someone-else", "/Users/someone-else"),
            ("/", "/"),
            ("/tmp/a\nb", "/tmp/a\u{fffd}b"),
        ] {
            assert_eq!(at(folder, Went::NotRun, 0, STRIP)[0].0, said);
        }
    }

    #[test]
    fn a_press_on_it_is_not_its_own() {
        let given = given();
        let header = BlockHeader {
            heads: &headed(FOLDER, Went::NotRun),
            since: Some(Instant::now()),
        };
        let on_it = Point::new(250.0, 110.0);
        assert_eq!(header.hit(STRIP, given.context(None), on_it), None);
    }
}
