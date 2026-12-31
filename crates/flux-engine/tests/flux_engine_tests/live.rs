use flux_color::Color;
use flux_config::{Config, Footer, Sidebar};
use flux_drawlist::Item;
use flux_engine::{FaceNamed, Live, News, PaneRules, Router, SettingsRead};
use flux_font::{Font, Weight};
use flux_keys::Action;
use flux_math::{GridSize, Padding};
use flux_mux::PaneId;
use flux_testscene::{HalfItsSize, TERMINAL_FONT, default_theme};
use flux_theme::Theme;
use flux_views::TerminalStyle;

use crate::drive::{Drive as _, LINES_KEPT, WINDOW, at_any_moment, every_pane, flux, noting, said};
use crate::fakes::ShellsRecord;

const APPLIED: &str = "settings applied";

// What every router of these tests starts with (`start_with`).
pub(crate) fn at_the_start() -> Live {
    Live {
        sidebar: Config::default().sidebar,
        padding: Padding::NONE,
        terminal: TerminalStyle::new(TERMINAL_FONT),
        scrollback_lines: LINES_KEPT,
        rules: PaneRules::of(&Config::default()),
        footer: Footer {
            show: false,
            muted: false,
        },
        keeps_tabs: true,
    }
}

fn read(live: Live, theme: Theme) -> News {
    News::Settings(SettingsRead::Taken {
        live,
        theme: Box::new(theme),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed::of(&Config::default()),
    })
}

fn hears(router: &mut Router, news: News) -> bool {
    router.hear(news, at_any_moment(&HalfItsSize))
}

const fn grid(columns: u16, rows: u16) -> GridSize {
    GridSize { columns, rows }
}

// The cells the shell of a pane was last told it has.
fn told(record: &ShellsRecord, pane: PaneId) -> Option<GridSize> {
    record.told_last(pane).map(|size| size.grid)
}

fn says(router: &Router, words: &str) -> bool {
    said(router).iter().any(|text| text == words)
}

#[test]
fn a_file_that_says_what_the_window_has_changes_nothing_and_says_nothing() {
    let mut router = flux();
    assert!(!hears(&mut router, read(at_the_start(), default_theme())));
    assert!(!says(&router, APPLIED));
}

// The main area is 770 by 566: 96 cells by 35. The strip takes 46 points, and
// a padding of 16 by 8 takes two columns and a row.
#[test]
fn a_change_to_the_room_of_the_panes_is_told_to_the_shell_that_runs() {
    let (mut router, record) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    assert_eq!(record.made()[0].size.grid, grid(96, 35));
    let with_the_strip = Live {
        footer: Footer {
            show: true,
            muted: false,
        },
        ..at_the_start()
    };
    assert!(hears(&mut router, read(with_the_strip, default_theme())));
    assert_eq!(told(&record, pane), Some(grid(96, 32)));
    assert!(says(&router, APPLIED));

    let padded = Live {
        padding: Padding::new(8.0, 8.0),
        ..at_the_start()
    };
    assert!(hears(&mut router, read(padded, default_theme())));
    assert_eq!(told(&record, pane), Some(grid(94, 34)));
    assert_eq!(record.made().len(), 1, "no shell is started again");
}

#[test]
fn the_terminals_font_and_the_theme_are_drawn_as_the_file_says_now() {
    let mut router = flux();
    let larger = Font {
        size: 20.0,
        weight: Weight::Bold,
        ..TERMINAL_FONT
    };
    let live = Live {
        terminal: TerminalStyle::new(larger),
        ..at_the_start()
    };
    let theme = Theme {
        background: Color::new(0.1, 0.2, 0.3, 1.0),
        ..default_theme()
    };
    assert!(hears(&mut router, read(live, theme.clone())));
    assert_eq!(router.theme(), &theme);
    let sizes: Vec<f32> = router
        .drawn()
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::CellGrid(grid) => Some(grid.size),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect();
    assert!(!sizes.is_empty(), "a pane draws its rows");
    assert!(
        sizes.iter().all(|size| (size - 20.0).abs() < f32::EPSILON),
        "{sizes:?}"
    );
}

// A sidebar closed with its key stays closed while another setting changes:
// only what the file says now and did not say before is taken.
#[test]
fn the_sidebar_is_as_the_file_says_once_the_file_says_another_thing_of_it() {
    let mut router = flux();
    router.act(Action::ToggleSidebar);
    assert!(!router.sidebar().shown());
    let with_the_strip = Live {
        footer: Footer {
            show: true,
            muted: false,
        },
        ..at_the_start()
    };
    assert!(hears(&mut router, read(with_the_strip, default_theme())));
    assert!(!router.sidebar().shown(), "the file says nothing new of it");

    let as_a_rail = Live {
        sidebar: Sidebar {
            rail: true,
            width: 300.0,
            ..Config::default().sidebar
        },
        ..with_the_strip
    };
    assert!(hears(&mut router, read(as_a_rail, default_theme())));
    assert!(router.sidebar().shown());
    assert!((router.sidebar().width() - 300.0).abs() < f32::EPSILON);
    assert!(
        !hears(&mut router, read(as_a_rail, default_theme())),
        "a width saved from the window is read back, and is no change"
    );
}

#[test]
fn a_file_that_cannot_be_read_changes_nothing_and_a_notice_says_why() {
    let mut router = flux();
    let why = "settings file: line 3 is not a setting";
    let refused = News::Settings(SettingsRead::Refused(why.to_owned()));
    assert!(hears(&mut router, refused));
    assert!(says(&router, why));
    assert_eq!(router.theme(), &default_theme());
}

#[test]
fn a_value_the_file_has_wrong_is_said_and_the_rest_is_taken() {
    let (mut router, record) = noting(WINDOW, Config::default().sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    let problem = "[font] size is 100000, and can be 200 at most";
    let news = News::Settings(SettingsRead::Taken {
        live: Live {
            footer: Footer {
                show: true,
                muted: false,
            },
            ..at_the_start()
        },
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: vec![problem.to_owned()],
        face: FaceNamed::of(&Config::default()),
    });
    assert!(hears(&mut router, news));
    assert!(says(&router, problem));
    assert_eq!(told(&record, pane), Some(grid(96, 32)));
}
