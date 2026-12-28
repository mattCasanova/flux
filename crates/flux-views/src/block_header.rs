use std::path::Path;
use std::time::Instant;

use flux_cells::Ansi;
use flux_color::Color;
use flux_drawlist::{DrawList, Text};
use flux_font::{Font, Measure, Slant};
use flux_math::{Point, Rect};
use flux_paneframe::{End, Headed, Run};
use flux_theme::Theme;

use crate::changed::{self, Tone};
use crate::constants::{
    HEADER_BRANCH, HEADER_DOT, HEADER_GAP, HEADER_LINE_ALPHA, HEADER_MENU_ROOM, HEADER_SMALLER,
    HEADER_TEXT_LEAST, HEADER_TEXT_MOST, HEADER_TIME, LINE,
};
use crate::fit;
use crate::hit::Hit;
use crate::one_line::{as_a_line, folder_said};
use crate::terminal_style::TerminalStyle;
use crate::took;
use crate::view::{Context, View};

// The terminal's own family and weight, a little smaller than its text
// and with it as it changes size (Matt, 2026-12-27). Upright whatever the
// terminal's slant, as the old Flux's was: it is no command. No larger
// than its strip has room for, which is one height at every size.
fn font(terminal: TerminalStyle) -> Font {
    let its = terminal.font();
    Font {
        size: (its.size - HEADER_SMALLER).clamp(HEADER_TEXT_LEAST, HEADER_TEXT_MOST),
        slant: Slant::Upright,
        ..its
    }
}

// What Flux says above a prompt, in the strip of room there, which is
// its bounds: the folder, its branch, and after them how the command typed
// there runs or ended, its time in brackets, all at the left as Warp's and
// the old Flux's heading had it (Matt, 2026-12-28). The command itself is
// not said: it stands right under. Without one, at a prompt that is open or
// that Ctrl+C left, nothing comes after the branch. The right end is the
// menu button's alone.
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

// Where each part lies. The room at the right end is a menu button's
// (`pane/blocks.rs`).
#[derive(Clone, Debug, PartialEq)]
struct Layout {
    line: Rect,
    font: Font,
    has_failed: bool,
    folder: Option<Words>,
    branch: Option<Words>,
    // The count of what was changed, run by run. None is no run.
    changes: Vec<(Tone, Words)>,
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
            Run::Ended(end @ End::Known { exit_code, ran_for }) => Went {
                runs: false,
                failed: end.has_failed().then(|| format!("\u{2718} {exit_code}")),
                time: ran_for.map(took::took),
            },
            Run::Ended(End::NotKnown) => Went::default(),
        }
    }

    // Room is taken from the right: for the time, and the code or the dot
    // before it. What they leave is the folder's last name's, then the
    // branch's, then the rest of the folder's. A part with no room is left
    // off, the time first where the code failed. Then how it went is
    // brought back to stand right after the words at the left.
    fn layout(self, bounds: Rect, context: Context<'_>) -> Layout {
        let went = self.went(context.now);
        let has_failed = went.failed.is_some();
        let font = font(context.terminal);
        let mut room = Room {
            left: bounds.origin.x,
            right: bounds.right() - HEADER_MENU_ROOM,
            top: middle(bounds, context.text.line_height(font)),
            font,
            text: context.text,
        };
        let code_wide = went
            .failed
            .as_ref()
            .map_or(0.0, |code| context.text.width(code, font) + HEADER_GAP);
        let time = went.time.map(|time| HEADER_TIME.join(&time));
        let time = time.and_then(|time| room.words(time, code_wide));
        let failed = went.failed.and_then(|code| room.words(code, 0.0));
        let dot = went
            .runs
            .then(|| room.take(HEADER_DOT, 0.0))
            .flatten()
            .map(|x| Rect::new(x, middle(bounds, HEADER_DOT), HEADER_DOT, HEADER_DOT));
        let (folder, branch, changes) = self.place(room, context.home);
        let count = changes.last().map(|(_, words)| words);
        let said = count.or(branch.as_ref()).or(folder.as_ref());
        let after = said.map_or(bounds.origin.x, |last| last.at.right() + HEADER_GAP);
        let back = room.right + HEADER_GAP - after;
        let brought = |words: Words| Words {
            at: Rect {
                origin: Point::new(words.at.origin.x - back, words.at.origin.y),
                ..words.at
            },
            ..words
        };
        let dot = dot.map(|dot| Rect {
            origin: Point::new(dot.origin.x - back, dot.origin.y),
            ..dot
        });
        let (failed, time) = (failed.map(brought), time.map(brought));
        Layout {
            line: Rect::new(bounds.origin.x, bounds.origin.y, bounds.size.width, LINE),
            font,
            has_failed,
            folder,
            branch,
            changes,
            dot,
            failed,
            time,
        }
    }

    // Where the prompt was drawn: the folder, the branch after it, and
    // then what was changed there as the command began. The count is whole
    // or left off, as half a number is another number: it is kept while it
    // fits beside the folder's last name, as on the strip at the window's
    // foot.
    fn place(self, room: Room<'_>, home: Option<&Path>) -> Placed {
        let Some(folder) = &self.heads.prompt.folder else {
            return (None, None, Vec::new());
        };
        let folder = folder_said(folder, home);
        let (measure, font) = (room.text, room.font);
        let least = measure.width(&fit::last_name(&folder), font);
        let count = self.heads.prompt.changes.and_then(changed::said);
        let wide_of = |runs: &[(Tone, String)]| {
            let widths = runs.iter().map(|(_, words)| measure.width(words, font));
            HEADER_GAP + widths.sum::<f32>()
        };
        let whole = room.right - room.left;
        let count = count.filter(|runs| least + wide_of(runs) <= whole);
        let all = whole - count.as_deref().map_or(0.0, wide_of);
        let branch = self.heads.prompt.branch.as_ref().and_then(|branch| {
            let left = all - least - HEADER_GAP;
            let name = as_a_line(branch);
            fit::cut_between(&name, HEADER_BRANCH, font, left, measure)
        });
        let taken = branch
            .as_ref()
            .map_or(0.0, |branch| HEADER_GAP + measure.width(branch, font));
        let folder = fit::cut_path(&folder, font, all - taken, measure)
            .map(|folder| room.at(room.left, folder));
        let after = |words: Option<&Words>, from: f32| {
            words.map_or(from, |words| words.at.right() + HEADER_GAP)
        };
        let branch = branch.map(|branch| room.at(after(folder.as_ref(), room.left), branch));
        let mut left = after(branch.as_ref(), after(folder.as_ref(), room.left));
        let runs = count.unwrap_or_default().into_iter().map(|(tone, words)| {
            let words = room.at(left, words);
            left = words.at.right();
            (tone, words)
        });
        (folder, branch, runs.collect())
    }
}

type Placed = (Option<Words>, Option<Words>, Vec<(Tone, Words)>);

// What is left of a header's row for the parts not yet laid, which are
// taken from its right.
#[derive(Clone, Copy, Debug)]
struct Room<'a> {
    left: f32,
    right: f32,
    top: f32,
    font: Font,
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
        let x = self.take(self.text.width(&text, self.font), beside)?;
        Some(self.at(x, text))
    }

    fn at(self, x: f32, text: String) -> Words {
        let wide = self.text.width(&text, self.font);
        let at = Rect::new(x, self.top, wide, self.text.line_height(self.font));
        Words { text, at }
    }
}

fn middle(bounds: Rect, tall: f32) -> f32 {
    bounds.origin.y + (bounds.size.height - tall) / 2.0
}

// The old Flux's colors, by the theme's names for what has one and else
// by the terminal colors it took them from.
struct Colors {
    folder: Color,
    branch: Color,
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
            branch: theme.foreground,
            time: ansi(Ansi::Cyan),
            dot: theme.ui.sidebar_running,
            failed: theme.ui.sidebar_failed,
            line: ansi(Ansi::BrightBlue).with_alpha(HEADER_LINE_ALPHA),
        }
    }
}

fn draw_words(layout: Layout, colors: &Colors, theme: &Theme, list: &mut DrawList) {
    if let Some(dot) = layout.dot {
        list.rounded(dot, HEADER_DOT / 2.0, colors.dot);
    }
    let count = layout.changes.into_iter();
    let count = count.map(|(tone, words)| (Some(words), changed::color_of(tone, theme)));
    let left = [
        (layout.folder, colors.folder),
        (layout.branch, colors.branch),
    ];
    let right = [(layout.failed, colors.failed), (layout.time, colors.time)];
    for (words, color) in left.into_iter().chain(count).chain(right) {
        if let Some(Words { text, at }) = words {
            list.text(Text {
                content: text,
                origin: Point::new(at.origin.x, at.origin.y),
                font: layout.font,
                color,
            });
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
        draw_words(layout, &colors, context.theme, list);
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
    use flux_font::{Face, Font, Slant, Weight};
    use flux_math::{Point, Rect, RowsTall};
    use flux_paneframe::{BranchTold, Changed, ChangesTold, CommandLine, End, Headed};
    use flux_testscene::{Given, given};

    use super::BlockHeader;
    use crate::terminal_style::TerminalStyle;
    use crate::view::tests::AsContext as _;
    use crate::view::{Context, View as _};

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
        headed_on(folder, None, went)
    }

    fn headed_on(folder: &str, branch: Option<&[u8]>, went: Went) -> Headed {
        headed_with(folder, branch, None, went)
    }

    fn headed_with(
        folder: &str,
        branch: Option<&[u8]>,
        changes: Option<Changed>,
        went: Went,
    ) -> Headed {
        let mut kept = Scrollback::new(9);
        kept.start_prompt(0, Some(folder.as_bytes().to_vec().into()));
        let prompt = kept.newest_prompt().expect("a prompt").block;
        let _counted = kept.changes_are(ChangesTold {
            prompt,
            folder: folder.as_bytes().to_vec().into(),
            changes,
        });
        let _changed = kept.branch_is(BranchTold {
            prompt,
            folder: folder.as_bytes().to_vec().into(),
            branch: branch.map(|name| name.to_vec().into()),
        });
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
        // In the middle of the strip: a line of the terminal's is a cell's 16.
        let top = list.texts().next().expect("the folder").origin.y;
        assert!((top - 103.0).abs() < 0.001, "{top}");
    }

    // The terminal's family and weight, upright, two points under its
    // size, and no larger than the strip has room for.
    #[test]
    fn its_words_are_in_the_terminals_font_a_little_smaller_and_upright() {
        let given = given();
        let font_at = |size: f32| {
            let terminal = Font {
                face: Face::Mono,
                size,
                weight: Weight::Bold,
                slant: Slant::Italic,
            };
            let context = Context {
                terminal: TerminalStyle::new(terminal),
                ..given.context(None)
            };
            let mut list = DrawList::new();
            BlockHeader {
                heads: &headed(FOLDER, ended(1, 420)),
                since: None,
            }
            .draw(STRIP, context, &mut list);
            let fonts: Vec<Font> = list.texts().map(|text| text.font).collect();
            assert_eq!(fonts.len(), 3, "the folder, the code and the time");
            assert!(fonts.iter().all(|font| *font == fonts[0]), "{fonts:?}");
            fonts[0]
        };
        let header = |size: f32| Font {
            face: Face::Mono,
            size,
            weight: Weight::Bold,
            slant: Slant::Upright,
        };
        assert_eq!(font_at(14.0), header(12.0));
        assert_eq!(font_at(17.0), header(15.0));
        assert_eq!(font_at(6.0), header(8.0), "no smaller");
        assert_eq!(font_at(40.0), header(18.0), "no larger than fits");
    }

    #[test]
    fn one_that_ended_says_how_long_it_took_in_brackets_after_its_folder() {
        let given = given();
        let list = drawn(&given, FOLDER, ended(0, 420), 0, STRIP);
        assert_eq!(
            said(&list),
            [
                ("~/src/flux", 0.0, given.theme.ansi[4]),
                ("(0.4s)", 60.0 + 8.0, given.theme.ansi[6])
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
                ("\u{2718} 101", 60.0 + 8.0, red),
                ("(3s)", 68.0 + 30.0 + 8.0, given.theme.ansi[6])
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
        assert_eq!(dot(0), (60.0 + 8.0, 6.0));
        assert_eq!(at(FOLDER, Went::Runs, 0, STRIP).len(), 1);
        assert_eq!(dot(72), (60.0 + 8.0, 6.0));
        assert_eq!(
            at(FOLDER, Went::Runs, 72, STRIP)[1],
            ("(1m 12s)".to_owned(), 68.0 + 6.0 + 8.0)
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
        // 160 less the room at the end, the time, the code and two gaps: 68.
        assert_eq!(
            at(long, ended(1, 3_000), 0, narrow),
            words([
                ("\u{2026}/is/flux", 0.0),
                ("\u{2718} 1", 62.0),
                ("(3s)", 88.0)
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
        assert_eq!(at(84.0), ["\u{2718} 1", "(3s)"]);
        assert_eq!(at(60.0), ["\u{2718} 1"]);
        assert_eq!(at(52.0), ["\u{2718} 1"]);
        assert_eq!(at(40.0), [""; 0]);
    }

    // The code of one that failed, or its time.
    fn is_how_it_went(text: &str) -> bool {
        text.ends_with('1') || text.starts_with('(')
    }

    // What a strip so wide says of a branch, after a command that failed.
    fn on_a_branch(folder: &str, branch: &[u8], wide: f32) -> Vec<(String, f32)> {
        let given = given();
        let mut list = DrawList::new();
        BlockHeader {
            heads: &headed_on(folder, Some(branch), ended(1, 3_000)),
            since: None,
        }
        .draw(
            Rect::new(240.0, 100.0, wide, 22.0),
            given.context(None),
            &mut list,
        );
        let said = said(&list).into_iter();
        said.map(|(text, x, _)| (text.to_owned(), x)).collect()
    }

    #[test]
    fn the_branch_is_after_the_folder_in_the_texts_color() {
        let given = given();
        let mut list = DrawList::new();
        BlockHeader {
            heads: &headed_on(FOLDER, Some(b"main"), Went::NotRun),
            since: None,
        }
        .draw(STRIP, given.context(None), &mut list);
        assert_eq!(
            said(&list),
            [
                ("~/src/flux", 0.0, given.theme.ansi[4]),
                ("git:(main)", 60.0 + 8.0, given.theme.foreground)
            ]
        );
    }

    // How it went and the button's room take 92 of each: the room, the
    // time, the code and their gaps.
    #[test]
    fn as_it_narrows_the_folder_goes_down_to_its_last_name_then_the_branch_and_then_the_folder() {
        let words = |wide: f32| -> Vec<String> {
            let said = on_a_branch(FOLDER, b"a-branch", wide);
            let words = said.into_iter().map(|(text, _)| text);
            words.filter(|text| !is_how_it_went(text)).collect()
        };
        for (left, folder, branch) in [
            (152.0, "~/src/flux", Some("git:(a-branch)")),
            (151.0, "\u{2026}/flux", Some("git:(a-branch)")),
            (128.0, "\u{2026}/flux", Some("git:(a-branch)")),
            (127.0, "\u{2026}/flux", Some("git:(a-bran\u{2026})")),
            (92.0, "\u{2026}/flux", Some("git:(a\u{2026})")),
            (91.0, "~/src/flux", None),
            (59.0, "\u{2026}/flux", None),
            (35.0, "\u{2026}flux", None),
        ] {
            let expected: Vec<&str> = [Some(folder), branch].into_iter().flatten().collect();
            assert_eq!(words(92.0 + left), expected, "{left} left");
        }
    }

    #[test]
    fn a_branch_whose_name_is_no_text_breaks_nothing() {
        let said = on_a_branch("/a", b"b\xff\x1b[31m\n", 400.0);
        assert_eq!(said[1].0, "git:(b\u{fffd}\u{fffd}[31m\u{fffd})");
    }

    #[test]
    fn a_folder_is_said_from_home_and_a_name_that_is_no_text_breaks_nothing() {
        for (folder, said) in [
            ("/Users/someone", "~"),
            ("/Users/someone/a b", "~/a b"),
            ("/Users/someone-else", "/Users/someone-else"),
            ("/", "/"),
            ("/tmp/a\nb", "/tmp/a\u{fffd}b"),
            ("/tmp/a\u{202e}b", "/tmp/a\u{fffd}b"),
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

    const fn changed(files: usize, added: usize, removed: usize) -> Changed {
        Changed {
            files,
            added,
            removed,
            and_more: false,
        }
    }

    fn with_a_count(changes: Changed, went: Went, wide: f32) -> DrawList {
        let given = given();
        let mut list = DrawList::new();
        BlockHeader {
            heads: &headed_with(FOLDER, Some(b"a-branch"), Some(changes), went),
            since: None,
        }
        .draw(
            Rect::new(240.0, 100.0, wide, 22.0),
            given.context(None),
            &mut list,
        );
        list
    }

    // The old Flux's heading: `~/workspace git:(main) 3 · +58 −9`.
    #[test]
    fn what_was_changed_is_after_the_branch_each_number_in_its_color() {
        let theme = given().theme;
        let list = with_a_count(changed(3, 58, 9), Went::NotRun, 400.0);
        let [red, green, magenta] = [theme.ansi[1], theme.ansi[2], theme.ansi[5]];
        assert_eq!(
            said(&list)[2..],
            [
                ("3 \u{b7} ", 60.0 + 8.0 + 84.0 + 8.0, magenta),
                ("+58 ", 184.0, green),
                ("\u{2212}9", 208.0, red)
            ]
        );
    }

    #[test]
    fn nothing_changed_is_no_count_and_more_than_was_read_is_said_as_more() {
        let texts = |changes: Changed| {
            let list = with_a_count(changes, Went::NotRun, 400.0);
            let said = said(&list).into_iter();
            said.map(|(text, ..)| text.to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(texts(changed(0, 0, 0)), ["~/src/flux", "git:(a-branch)"]);
        let more = Changed {
            and_more: true,
            ..changed(12, 0, 4)
        };
        assert_eq!(texts(more)[2..], ["12+ \u{b7} ", "+0 ", "\u{2212}4"]);
    }

    // How it went and the button's room take 92, and the count 60 and its
    // gap. Half a number is another number: the count is whole, or left off.
    #[test]
    fn as_it_narrows_the_count_outlasts_the_branch_and_goes_whole_before_the_folders_last_name() {
        let words = |left: f32| -> String {
            let list = with_a_count(changed(3, 58, 9), ended(1, 3_000), 92.0 + left);
            let words = said(&list).into_iter().map(|(text, ..)| text.to_owned());
            let words: Vec<String> = words.filter(|text| !is_how_it_went(text)).collect();
            words.join("|")
        };
        let count = "3 \u{b7} |+58 |\u{2212}9";
        for (left, before) in [
            (220.0, "~/src/flux|git:(a-branch)"),
            (219.0, "\u{2026}/flux|git:(a-branch)"),
            (196.0, "\u{2026}/flux|git:(a-branch)"),
            (195.0, "\u{2026}/flux|git:(a-bran\u{2026})"),
            (160.0, "\u{2026}/flux|git:(a\u{2026})"),
            (159.0, "~/src/flux"),
            (128.0, "~/src/flux"),
            (127.0, "\u{2026}/flux"),
            (104.0, "\u{2026}/flux"),
        ] {
            assert_eq!(words(left), format!("{before}|{count}"), "{left} left");
        }
        assert_eq!(
            words(103.0),
            "\u{2026}/flux|git:(a-\u{2026})",
            "the count goes"
        );
    }
}
