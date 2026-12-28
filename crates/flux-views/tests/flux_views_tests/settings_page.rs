use std::borrow::Cow;
use std::path::PathBuf;
use std::time::Instant;

use flux_color::Color;
use flux_config::Config;
use flux_drawlist::{DrawList, Icon, Outline};
use flux_font::{Font, Weight};
use flux_math::{Padding, Point, Rect};
use flux_mux::{PaneId, Tab};
use flux_paneframe::PaneFrame;
use flux_settings::{Has, Part, Place, Row, SECTIONS, Setting, rows};
use flux_testscene::{Given, default_theme, given};
use flux_theme::Themes;
use flux_views::{
    BoxMenu, BoxShown, Context, FootSays, Frames, Hit, MainArea, Menu, MenuHit, MenuKind, MenuRow,
    MenuRows, MenuSearch, MenuTone, OpenMenu, PageHit, PageShown, Root, RowSays, Sidebar,
    SidebarForm, TextField, View as _,
};

use crate::helpers::AsContext as _;

const WINDOW: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);
// A padding the page is not inset by.
const ROOT: Root<'static> = Root {
    sidebar: &Sidebar::new(SidebarForm::Full, 230.0),
    main_area: &MainArea::new(Padding::new(10.0, 10.0)),
    window_buttons_width: 78.0,
    foot_is: flux_views::FootIs::Off,
    zoom: 1.0,
};
// The main area: beside the sidebar, below the title bar.
const NAV: Rect = Rect::new(230.0, 34.0, 176.0, 566.0);
const SECOND_NAME: Rect = Rect::new(240.0, 82.0, 156.0, 28.0);
// A heading's line of 20 points is 26 tall: 26 over it and 18 under.
const FIRST_ROW: Rect = Rect::new(424.0, 104.0, 558.0, 52.0);
const THIRD_ROW: Rect = Rect::new(424.0, 216.0, 558.0, 52.0);
// "Text size", the first row: its stepper against the row's right end.
const LESS: Rect = Rect::new(830.0, 117.0, 26.0, 26.0);
const NUMBER: Rect = Rect::new(856.0, 117.0, 88.0, 26.0);
const MORE: Rect = Rect::new(944.0, 117.0, 26.0, 26.0);
// "Font", the second, and "Bold", the fourth.
const FONT_LIST: Rect = Rect::new(740.0, 173.0, 230.0, 26.0);
const BOLD_TRACK: Rect = Rect::new(930.0, 343.0, 40.0, 22.0);
// The theme's, the first row of the second section: against the row's
// right end, and wider than a field.
const THEME_BOX: Rect = Rect::new(740.0, 117.0, 230.0, 26.0);
const LABEL: Font = Font::ui(13.0, Weight::Regular);
const DETAIL: Font = Font::ui(11.5, Weight::Regular);

// A section's rows in a window that runs on `config`, in Flux's own
// theme, with every built-in theme to pick from.
fn rows_of(section: usize, config: &Config) -> Vec<Row> {
    let has = Has {
        config: config.clone(),
        theme: default_theme(),
        themes: Themes::built_in().listed().into(),
        fonts: std::sync::Arc::default(),
    };
    rows(section, &has)
}

// Whoever keeps the panes, with a page in every one.
#[derive(Debug)]
struct Kept {
    place: Place,
    rows: Vec<Row>,
    typing: Option<(usize, TextField)>,
    file: Option<PathBuf>,
    // The list open under a row's control.
    list: Option<(usize, Menu, Titles)>,
    // What that list is searched for, where it is one that is searched.
    looked_for: Option<String>,
}

// What a list offers: the title of each built-in theme, the first of them
// the one in use.
#[derive(Debug)]
struct Titles(Vec<String>);

impl Titles {
    fn of_the_themes() -> Self {
        let listed = Themes::built_in().listed();
        Self(listed.into_iter().map(|theme| theme.title).collect())
    }
}

impl MenuRows for Titles {
    fn count(&self) -> usize {
        self.0.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        Some(MenuRow {
            icon: Some(Icon::Palette),
            name: self.0.get(index)?.clone(),
            typed: 0,
            says: Cow::Borrowed(""),
            tone: if index == 0 {
                MenuTone::Current
            } else {
                MenuTone::Plain
            },
        })
    }
}

impl Kept {
    fn at(place: Place) -> Self {
        Self {
            place,
            rows: rows_of(place.section(), &Config::default()),
            typing: None,
            file: None,
            list: None,
            looked_for: None,
        }
    }

    // The second section, whose first row is the theme's, with its list
    // open and the keys on the row at `chosen`.
    fn listing(chosen: usize) -> Self {
        let mut place = Place::default();
        place.show_section(1);
        let titles = Titles::of_the_themes();
        let mut menu = Menu::at(chosen);
        menu.fit(12, titles.count());
        Self {
            list: Some((0, menu, titles)),
            ..Self::at(place)
        }
    }
}

impl Frames for Kept {
    fn frame(&self, _: PaneId) -> Option<&PaneFrame> {
        None
    }

    fn input_box(&self, _: PaneId) -> Option<BoxShown<'_>> {
        None
    }

    fn menu(&self, _: PaneId) -> Option<BoxMenu<'_>> {
        None
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    fn row(&self, _: &Tab) -> RowSays {
        RowSays::default()
    }

    fn foot(&self, _: PaneId) -> FootSays {
        FootSays::default()
    }

    fn page(&self, _: PaneId) -> Option<PageShown<'_>> {
        Some(PageShown {
            place: self.place,
            rows: &self.rows,
            typing: self.typing.as_ref().map(|(row, field)| (*row, field)),
            file: self.file.as_deref(),
            list: self.list.as_ref().map(|(row, menu, titles)| {
                let kind = match &self.looked_for {
                    None => MenuKind::Hung,
                    Some(looked_for) => MenuKind::Searched {
                        keys: "the keys",
                        search: MenuSearch {
                            looked_for,
                            placeholder: "type to search",
                        },
                    },
                };
                let open = OpenMenu {
                    menu,
                    rows: titles,
                    kind,
                    detail: None,
                };
                (*row, open)
            }),
        })
    }
}

fn context<'a>(given: &'a Given, kept: &'a Kept, pointer: Option<Point>) -> Context<'a> {
    Context {
        frames: kept,
        // A page's pane is no pane with the keyboard.
        has_keyboard: None,
        cursor_is_on: true,
        ..given.context(pointer)
    }
}

fn drawn_in(window: Rect, kept: &Kept, pointer: Option<Point>) -> DrawList {
    let given = given();
    let mut list = DrawList::new();
    ROOT.draw(window, context(&given, kept, pointer), &mut list);
    list
}

fn drawn(kept: &Kept) -> DrawList {
    drawn_in(WINDOW, kept, None)
}

fn hit_in(window: Rect, kept: &Kept, at: Point) -> Option<Hit> {
    let given = given();
    ROOT.hit(window, context(&given, kept, None), at)
}

fn on_the_page(kept: &Kept, x: f32, y: f32) -> PageHit {
    match hit_in(WINDOW, kept, Point::new(x, y)) {
        Some(Hit::Page(hit)) => hit,
        other => panic!("{other:?} is no place on the page"),
    }
}

fn said(list: &DrawList, font: Font) -> Vec<&str> {
    let texts = list.texts().filter(|text| text.font == font);
    texts.map(|text| text.content.as_str()).collect()
}

fn labels(section: usize) -> Vec<String> {
    let section = SECTIONS
        .get(section)
        .map_or(&[][..], |section| section.rows);
    let label = |setting: &Setting| setting.label().into_owned();
    section.iter().map(label).collect()
}

fn outlines(list: &DrawList) -> Vec<(Rect, Option<Outline>)> {
    list.shaped()
        .map(|(rect, _, outline)| (rect, outline))
        .collect()
}

fn scrolled(by: usize, fits: usize) -> Place {
    let mut place = Place::default();
    place.scroll_down(by, fits);
    place
}

fn typed_in(row: usize, text: &str) -> Kept {
    let mut field = TextField::bare("", Hit::Page(PageHit::Row(row, Part::Control)));
    let _focused = field.focus();
    let _went_in = field.insert(text);
    Kept {
        typing: Some((row, field)),
        ..Kept::at(Place::default())
    }
}

#[test]
fn the_page_has_the_whole_main_area_with_no_padding_and_no_pane_is_drawn_or_hit() {
    let kept = Kept::at(Place::default());
    let given = given();
    let list = drawn(&kept);
    assert!(
        list.rects()
            .any(|drawn| drawn == (NAV, given.theme.ui.tab_bg))
    );
    assert_eq!(list.cell_grids().count(), 0);
    // In the main area's padding, clear of the sidebar's edge, and at its
    // far corner.
    assert_eq!(on_the_page(&kept, 240.0, 35.0), PageHit::Ground);
    assert_eq!(on_the_page(&kept, 999.0, 599.0), PageHit::Ground);
    // The sidebar and the title bar are their own.
    assert!(!matches!(
        hit_in(WINDOW, &kept, Point::new(100.0, 300.0)),
        Some(Hit::Page(_))
    ));
    assert!(!matches!(
        hit_in(WINDOW, &kept, Point::new(500.0, 10.0)),
        Some(Hit::Page(_))
    ));
}

#[test]
fn a_tab_with_no_page_is_drawn_and_hit_as_its_panes() {
    let given = given();
    let hit = ROOT.hit(WINDOW, given.context(None), Point::new(500.0, 300.0));
    assert!(matches!(hit, Some(Hit::Pane(_))), "{hit:?}");
}

#[test]
fn each_part_of_a_row_is_where_it_is_drawn_and_is_what_a_point_there_hits() {
    let kept = Kept::at(Place::default());
    let list = drawn(&kept);
    let boxes: Vec<Rect> = list.shaped().map(|(rect, ..)| rect).collect();
    for part in [LESS, MORE, FONT_LIST, BOLD_TRACK] {
        assert!(boxes.contains(&part), "{part:?} is not among {boxes:?}");
    }
    let row = PageHit::Row;
    assert_eq!(on_the_page(&kept, 843.0, 130.0), row(0, Part::Less));
    assert_eq!(on_the_page(&kept, 900.0, 130.0), row(0, Part::Control));
    assert_eq!(on_the_page(&kept, 957.0, 130.0), row(0, Part::More));
    assert_eq!(on_the_page(&kept, 500.0, 130.0), row(0, Part::Body));
    assert_eq!(on_the_page(&kept, 885.0, 186.0), row(1, Part::Control));
    assert_eq!(on_the_page(&kept, 950.0, 354.0), row(4, Part::Control));
    // A control's own edges, and a point just off it, which is its row's.
    assert_eq!(on_the_page(&kept, 830.0, 117.0), row(0, Part::Less));
    assert_eq!(on_the_page(&kept, 829.0, 117.0), row(0, Part::Body));
    assert_eq!(on_the_page(&kept, 900.0, 116.0), row(0, Part::Body));
    // Between two rows, and beside them.
    assert_eq!(on_the_page(&kept, 500.0, 158.0), PageHit::Ground);
    assert_eq!(on_the_page(&kept, 990.0, 130.0), PageHit::Ground);
}

#[test]
fn a_number_is_in_the_middle_of_its_stepper_between_its_two_marks() {
    let list = drawn(&Kept::at(Place::default()));
    // "14" is 13 points wide in an 88-point box; a line of 13 points is
    // 16.9 tall in a box of 26.
    let number = list.texts().find(|text| text.content == "14");
    assert_eq!(
        number.map(|text| text.origin),
        Some(Point::new(NUMBER.origin.x + 37.5, NUMBER.origin.y + 4.55))
    );
    let marks = said(&list, Font::ui(15.0, Weight::Regular));
    assert_eq!(marks.iter().filter(|mark| **mark == "\u{2212}").count(), 4);
    assert_eq!(marks.iter().filter(|mark| **mark == "+").count(), 4);
}

#[test]
fn a_toggles_knob_is_at_the_far_end_when_it_is_on() {
    let given = given();
    let white = Color::new(1.0, 1.0, 1.0, 1.0);
    let knobs = |list: &DrawList| -> Vec<Rect> {
        let rects = list.rects().filter(|(_, color)| *color == white);
        rects.map(|(rect, _)| rect).collect()
    };
    let tracks = |list: &DrawList| -> Vec<(Rect, Color)> {
        let rects = list.rects();
        rects
            .filter(|(rect, _)| rect.size == BOLD_TRACK.size)
            .collect()
    };
    // Bold is off.
    let first = drawn(&Kept::at(Place::default()));
    let off = knobs(&first);
    assert!(
        off.contains(&Rect::new(933.0, 346.0, 16.0, 16.0)),
        "{off:?}"
    );
    assert!(tracks(&first).contains(&(BOLD_TRACK, given.theme.ui.divider)));
    // "Bright bold text" is on: the last in view with the page a row down.
    let down = drawn(&Kept::at(scrolled(1, 8)));
    let on = knobs(&down);
    assert!(on.contains(&Rect::new(951.0, 514.0, 16.0, 16.0)), "{on:?}");
    let lit = (Rect::new(930.0, 511.0, 40.0, 22.0), given.theme.ui.accent);
    assert!(tracks(&down).contains(&lit));
}

#[test]
fn a_row_is_its_name_over_what_it_is() {
    let list = drawn(&Kept::at(Place::default()));
    let name = list.texts().find(|text| text.content == "Text size");
    let detail = list
        .texts()
        .find(|text| text.content == "Terminal text, in points");
    // A line of 16.9 over one of 14.95, the two in the middle of the row's
    // 52.
    let (first, second) = (13.0 * 1.3, 11.5 * 1.3);
    let top = FIRST_ROW.origin.y + (FIRST_ROW.size.height - (first + second)) / 2.0;
    assert_eq!(
        name.map(|text| (text.origin, text.font)),
        Some((Point::new(436.0, top), LABEL))
    );
    assert_eq!(
        detail.map(|text| (text.origin, text.font)),
        Some((Point::new(436.0, top + first), DETAIL))
    );
}

// Eight rows fit under the heading, of the first section's.
#[test]
fn the_rows_in_view_are_drawn_and_the_rest_are_said() {
    let all = labels(0);
    let list = drawn(&Kept::at(Place::default()));
    let names: Vec<&str> = said(&list, LABEL)
        .into_iter()
        .filter(|name| all.iter().any(|label| label == name))
        .collect();
    assert_eq!(names, all.get(..8).unwrap_or_default());
    let below = format!("{} more below", all.len() - 8);
    assert!(said(&list, DETAIL).contains(&below.as_str()));
    assert_eq!(ROOT.page_rows_that_fit(WINDOW, given().context(None)), 8);

    let kept = Kept::at(scrolled(1, 8));
    let after = drawn(&kept);
    let names_after: Vec<&str> = said(&after, LABEL)
        .into_iter()
        .filter(|name| all.iter().any(|label| label == name))
        .collect();
    assert_eq!(names_after, all.get(1..9).unwrap_or_default());
    let both = format!("1 more above \u{b7} {} more below", all.len() - 9);
    assert!(said(&after, DETAIL).contains(&both.as_str()));
    // The first in view is the section's second.
    assert_eq!(
        on_the_page(&kept, 500.0, 130.0),
        PageHit::Row(1, Part::Body)
    );
}

#[test]
fn a_short_page_says_the_rows_off_both_its_ends() {
    // Four rows' room under the heading, and a little over.
    let short = Rect::new(0.0, 0.0, 1000.0, 34.0 + 70.0 + 4.0 * 56.0 + 10.0);
    let given = given();
    assert_eq!(ROOT.page_rows_that_fit(short, given.context(None)), 4);
    let list = drawn_in(short, &Kept::at(scrolled(2, 4)), None);
    let note = format!("2 more above \u{b7} {} more below", labels(0).len() - 6);
    let drawn = list.texts().find(|text| text.content == note);
    // Its end at the column's right, level with the heading: 27 letters,
    // while fewer than ten rows are below.
    let wide = 5.75 * 27.0;
    assert_eq!(
        drawn.map(|text| text.origin),
        Some(Point::new(970.0 - wide, 60.0 + (26.0 - 14.95) / 2.0))
    );
    let names = said(&list, LABEL);
    assert!(names.contains(&"List all fonts") && names.contains(&"Italic"));
    assert!(!names.contains(&"Font") && !names.contains(&"Padding across"));
}

#[test]
fn a_page_too_short_for_a_row_still_moves_by_one() {
    let short = Rect::new(0.0, 0.0, 1000.0, 80.0);
    assert_eq!(ROOT.page_rows_that_fit(short, given().context(None)), 1);
}

#[test]
fn the_section_shown_is_marked_in_the_list_and_named_over_its_rows() {
    let mut place = Place::default();
    place.show_section(1);
    let kept = Kept::at(place);
    let given = given();
    let list = drawn(&kept);
    assert!(
        list.rects()
            .any(|drawn| drawn == (SECOND_NAME, given.theme.ui.tab_focused_bg))
    );
    let heading = list
        .texts()
        .find(|text| text.font == Font::ui(20.0, Weight::Semibold));
    assert_eq!(
        heading.map(|text| (text.content.as_str(), text.origin)),
        Some(("Theme and colors", Point::new(436.0, 60.0)))
    );
    assert_eq!(
        said(&list, Font::ui(13.0, Weight::Semibold)),
        ["Theme and colors"]
    );
    // The eight of its rows that fit, and the rest said.
    let names = said(&list, LABEL);
    for name in labels(1).iter().take(8) {
        assert!(
            names.contains(&name.as_str()),
            "{name} is not among {names:?}"
        );
    }
    assert!(!names.contains(&"Text size"));
    assert!(said(&list, DETAIL).contains(&"50 more below"));

    assert_eq!(on_the_page(&kept, 300.0, 66.0), PageHit::Section(0));
    assert_eq!(on_the_page(&kept, 300.0, 96.0), PageHit::Section(1));
    assert_eq!(on_the_page(&kept, 300.0, 126.0), PageHit::Section(2));
    assert_eq!(on_the_page(&kept, 300.0, 156.0), PageHit::Section(3));
    assert_eq!(on_the_page(&kept, 300.0, 186.0), PageHit::Section(4));
    assert_eq!(on_the_page(&kept, 300.0, 216.0), PageHit::Section(5));
    assert_eq!(on_the_page(&kept, 300.0, 246.0), PageHit::Ground);
}

#[test]
fn the_row_the_keys_are_on_is_ringed_and_the_one_under_the_pointer_marked() {
    let given = given();
    let ring = Some(Outline {
        width: 1.5,
        color: given.theme.ui.accent,
    });
    let mut place = Place::default();
    // From none to the first, and two on.
    place.focus_down(1, 8);
    place.focus_down(2, 8);
    let kept = Kept::at(place);
    let at_rest = outlines(&drawn(&kept));
    assert!(at_rest.contains(&(THIRD_ROW, ring)));
    assert!(!at_rest.iter().any(|(rect, _)| *rect == FIRST_ROW));

    let over_less = Point::new(843.0, 130.0);
    let pointed = outlines(&drawn_in(WINDOW, &kept, Some(over_less)));
    assert!(pointed.contains(&(FIRST_ROW, None)));
    assert!(pointed.contains(&(THIRD_ROW, ring)));

    // A section's name under the pointer is marked, fainter than the one shown.
    let list = drawn_in(WINDOW, &kept, Some(Point::new(300.0, 96.0)));
    let ui = &given.theme.ui;
    let faint = ui.tab_bg.between(ui.tab_focused_bg);
    assert!(list.rects().any(|drawn| drawn == (SECOND_NAME, faint)));
}

#[test]
fn a_control_under_the_pointer_is_lighter_and_no_other_is() {
    let given = given();
    let ui = &given.theme.ui;
    let lighter = ui.popup_bg.between(ui.popup_selected_bg);
    let kept = Kept::at(Place::default());
    let list = drawn_in(WINDOW, &kept, Some(Point::new(843.0, 130.0)));
    let lighter_ones: Vec<Rect> = list
        .rects()
        .filter(|(_, color)| *color == lighter)
        .map(|(rect, _)| rect)
        .collect();
    assert_eq!(lighter_ones, [LESS]);
    assert!(list.rects().any(|drawn| drawn == (MORE, ui.popup_bg)));
}

#[test]
fn a_row_typed_in_shows_its_field_ringed_with_what_is_typed_and_a_caret() {
    let given = given();
    let kept = typed_in(0, "16");
    let list = drawn(&kept);
    let ring = Some(Outline {
        width: 1.5,
        color: given.theme.ui.accent,
    });
    assert!(outlines(&list).contains(&(NUMBER, ring)));
    let texts = said(&list, LABEL);
    assert!(texts.contains(&"16"));
    assert!(!texts.contains(&"14"), "the value typed over is not drawn");
    // Nine points inside the field, after two digits of 6.5.
    let typed = list.texts().find(|text| text.content == "16");
    assert_eq!(
        typed.map(|text| text.origin),
        Some(Point::new(865.0, NUMBER.origin.y + 4.55))
    );
    let caret = ROOT.caret_area(WINDOW, context(&given, &kept, None));
    let caret = caret.unwrap_or_else(|| panic!("the field has no caret"));
    assert!(caret.origin.x >= 878.0 && caret.right() <= NUMBER.right());
    assert!(caret.origin.y >= NUMBER.origin.y && caret.bottom() <= NUMBER.bottom());
}

#[test]
fn a_field_scrolled_off_the_page_has_no_caret() {
    let given = given();
    let kept = Kept {
        place: scrolled(1, 8),
        ..typed_in(0, "16")
    };
    assert_eq!(ROOT.caret_area(WINDOW, context(&given, &kept, None)), None);
    assert!(!said(&drawn(&kept), LABEL).contains(&"16"));
}

#[test]
fn the_foot_of_the_list_says_where_the_settings_are_saved_or_that_they_are_not() {
    // 136 points for it: 23 letters of 5.75.
    let at_the_foot = Point::new(250.0, 600.0 - 14.95 - 14.0);
    let foot = |file: Option<&str>| {
        let kept = Kept {
            file: file.map(PathBuf::from),
            ..Kept::at(Place::default())
        };
        let list = drawn(&kept);
        let said = list.texts().find(|text| text.origin == at_the_foot);
        said.map(|text| text.content.clone())
    };
    assert_eq!(
        foot(Some("/Users/someone/.config/flux/config.toml")).as_deref(),
        Some("\u{2026}/flux/config.toml")
    );
    assert_eq!(
        foot(Some("/Users/someone/flux.toml")).as_deref(),
        Some("~/flux.toml"),
        "from home"
    );
    assert_eq!(
        foot(Some("/etc/flux.toml")).as_deref(),
        Some("/etc/flux.toml")
    );
    assert_eq!(foot(None).as_deref(), Some("No settings file"));
}

#[test]
fn a_page_narrower_than_its_controls_draws_nothing_outside_itself() {
    let narrow = Rect::new(0.0, 0.0, 420.0, 600.0);
    let main = Rect::new(230.0, 34.0, 190.0, 566.0);
    let list = drawn_in(narrow, &Kept::at(Place::default()), None);
    let nav = Rect::new(230.0, 34.0, 76.0, 566.0);
    assert!(
        list.rects().any(|(rect, _)| rect == nav),
        "two fifths of it"
    );
    for (item, clip) in list.clipped() {
        let is_the_pages =
            matches!(item, flux_drawlist::Item::Text(text) if text.content == "Text size");
        if is_the_pages {
            assert_eq!(clip, Some(main));
        }
    }
}

// Its folder is nothing the page is about, so the row names the page.
#[test]
fn the_row_of_a_tab_that_holds_the_page_says_settings_beside_its_own_icon() {
    let list = drawn(&Kept::at(Place::default()));
    let in_the_sidebar = |x: f32| x < NAV.origin.x;
    let icons: Vec<Icon> = list
        .icons()
        .filter(|(_, rect, _)| in_the_sidebar(rect.origin.x) && rect.origin.y > 68.0)
        .map(|(icon, _, _)| icon)
        .collect();
    assert_eq!(icons.len(), given().tabs.tabs().len(), "one a tab");
    assert!(
        icons.iter().all(|icon| *icon == Icon::Settings),
        "{icons:?}"
    );
    let names: Vec<&str> = list
        .texts()
        .filter(|text| in_the_sidebar(text.origin.x) && text.origin.y > 68.0)
        .map(|text| text.content.as_str())
        .collect();
    assert_eq!(names.len(), icons.len(), "a name a row and no second line");
    assert!(names.iter().all(|name| *name == "Settings"), "{names:?}");
}

#[test]
fn a_row_with_a_list_says_what_is_chosen_in_a_box_with_a_mark_at_its_right() {
    let mut place = Place::default();
    place.show_section(1);
    let kept = Kept::at(place);
    let given = given();
    let list = drawn(&kept);
    let edge = Some(Outline {
        width: 1.0,
        color: given.theme.ui.divider,
    });
    assert!(outlines(&list).contains(&(THEME_BOX, edge)));
    // 9 in from the box's left, as a field's words are.
    let chosen = list
        .texts()
        .find(|text| text.content == "Tokyo Night Storm");
    assert_eq!(
        chosen.map(|text| (text.origin.x, text.font)),
        Some((749.0, LABEL))
    );
    // 14 across, 9 in from the box's right, in the middle of its height.
    let mark = Rect::new(947.0, 123.0, 14.0, 14.0);
    let marks: Vec<Rect> = list
        .icons()
        .filter(|(icon, ..)| *icon == Icon::ChevronDown)
        .map(|(_, drawn_at, _)| drawn_at)
        .collect();
    assert_eq!(marks, [mark]);

    let pressed = PageHit::Row(0, Part::Control);
    assert_eq!(on_the_page(&kept, 801.0, 118.0), pressed);
    assert_eq!(on_the_page(&kept, 969.0, 142.0), pressed, "the mark too");
    assert_eq!(
        on_the_page(&kept, 700.0, 130.0),
        PageHit::Row(0, Part::Body)
    );
}

#[test]
fn a_rows_list_hangs_under_its_control_and_is_the_menus_to_hit() {
    let kept = Kept::listing(2);
    let given = given();
    let list = drawn(&kept);
    let ui = &given.theme.ui;
    // Twelve rows of 25 and the line that counts them, 5 round them, 4
    // under the box, and its right edge the box's.
    let cards: Vec<Rect> = outlines(&list)
        .into_iter()
        .filter(|(rect, outline)| outline.is_some() && rect.size.height > 100.0)
        .map(|(rect, _)| rect)
        .collect();
    let [card] = cards[..] else {
        panic!("one card, not {cards:?}");
    };
    assert_eq!((card.origin.y, card.size.height), (147.0, 335.0));
    assert!((card.right() - THEME_BOX.right()).abs() < f32::EPSILON);
    assert!(card.size.width >= THEME_BOX.size.width, "{card:?}");

    // What it offers is read, never typed: Flux's own face.
    let named = |title: &str| list.texts().find(|text| text.content == title);
    assert_eq!(named("Tokyo Night Day").map(|text| text.font), Some(LABEL));
    assert_eq!(
        named("Tokyo Night Day").map(|text| text.color),
        Some(ui.popup_selected_text),
        "the keys are on it"
    );
    assert_eq!(
        named("Tokyo Night").map(|text| text.color),
        Some(ui.popup_file)
    );
    let in_use = list
        .texts()
        .filter(|text| text.content == "Tokyo Night Storm")
        .map(|text| text.color);
    assert!(in_use.into_iter().any(|color| color == ui.accent));
    assert!(named("3 of 35").is_some());
    assert!(named("Everforest Dark").is_none(), "the thirteenth");
    assert_eq!(
        ROOT.menu_rows_in_view(WINDOW, context(&given, &kept, None)),
        Some(12)
    );

    // Its rows are 25 apart from 5 under its top.
    let at = |y: f32| hit_in(WINDOW, &kept, Point::new(card.origin.x + 20.0, y));
    assert_eq!(at(153.0), Some(Hit::Menu(MenuHit::Row(0))));
    assert_eq!(at(153.0 + 50.0), Some(Hit::Menu(MenuHit::Row(2))));
    assert_eq!(at(148.0), Some(Hit::Menu(MenuHit::Ground)), "its edge");
    assert_eq!(
        on_the_page(&kept, 801.0, 118.0),
        PageHit::Row(0, Part::Control),
        "the control it hangs from is the page's still"
    );
}

// A field's line, nine rows and the keys' line, each 25, and 5 round them.
// 320 wide, wider than the box it hangs from, whatever its rows.
#[test]
fn a_list_that_is_searched_has_a_field_over_its_rows_and_is_one_width_with_any_rows() {
    let searched = |looked_for: &str, titles: Titles| {
        let mut menu = Menu::at(0);
        menu.fit(9, titles.count());
        Kept {
            list: Some((0, menu, titles)),
            looked_for: Some(looked_for.to_owned()),
            ..Kept::listing(0)
        }
    };
    let card_of = |drawn: &DrawList| {
        let cards: Vec<Rect> = outlines(drawn)
            .into_iter()
            .filter(|(rect, outline)| outline.is_some() && rect.size.height > 50.0)
            .map(|(rect, _)| rect)
            .collect();
        let [card] = cards[..] else {
            panic!("one card, not {cards:?}");
        };
        card
    };
    let given = given();
    let all = searched("", Titles::of_the_themes());
    let every = drawn(&all);
    let card = card_of(&every);
    assert_eq!((card.size.width, card.size.height), (320.0, 285.0));
    assert!((card.right() - THEME_BOX.right()).abs() < f32::EPSILON);
    let says = |drawn: &DrawList, words: &str| drawn.texts().any(|text| text.content == words);
    assert!(says(&every, "type to search"));
    assert!(says(&every, "1 of 35"), "how many, at the field's right");
    assert!(says(&every, "the keys"));
    assert_eq!(
        ROOT.menu_rows_in_view(WINDOW, context(&given, &all, None)),
        Some(9)
    );
    // The field is the first line: the rows start under it.
    let at = |y: f32| hit_in(WINDOW, &all, Point::new(card.origin.x + 20.0, y));
    assert_eq!(at(153.0 + 25.0), Some(Hit::Menu(MenuHit::Row(0))));

    let one = searched("nord", Titles(vec!["Nord".to_owned()]));
    let found = drawn(&one);
    assert_eq!(card_of(&found).size.width, 320.0);
    assert!(says(&found, "nord") && !says(&found, "type to search"));

    let none = searched("zzz", Titles(Vec::new()));
    let nothing = drawn(&none);
    let short = card_of(&nothing);
    assert_eq!((short.size.width, short.size.height), (320.0, 60.0));
    assert!(says(&nothing, "zzz"), "the field is there with no row");
}

#[test]
fn a_list_whose_row_is_not_in_view_is_not_shown() {
    let mut kept = Kept::listing(0);
    kept.place.scroll_down(1, 8);
    let given = given();
    assert_eq!(
        ROOT.menu_rows_in_view(WINDOW, context(&given, &kept, None)),
        None,
        "the theme's row is above the first in view"
    );
    assert!(!drawn(&kept).texts().any(|text| text.content == "Nord"));
}

// "Background", the second row of the second section: its code against
// the row's right end, and the color itself 10 to the left of that.
const CODE: Rect = Rect::new(874.0, 173.0, 96.0, 26.0);
const SWATCH: Rect = Rect::new(842.0, 175.0, 22.0, 22.0);

fn colors() -> Kept {
    let mut place = Place::default();
    place.show_section(1);
    Kept::at(place)
}

#[test]
fn a_colors_row_shows_the_color_in_a_square_beside_its_code() {
    let kept = colors();
    let given = given();
    let list = drawn(&kept);
    let edge = Some(Outline {
        width: 1.0,
        color: given.theme.ui.divider,
    });
    assert!(outlines(&list).contains(&(CODE, edge)));
    assert!(outlines(&list).contains(&(SWATCH, edge)), "ringed");
    let fills: Vec<Color> = list
        .rects()
        .filter(|(rect, _)| *rect == SWATCH)
        .map(|(_, color)| color)
        .collect();
    assert_eq!(fills, [given.theme.background]);
    let code = given.theme.background.to_hex();
    let written = list.texts().find(|text| text.content == code);
    assert_eq!(written.map(|text| text.origin.x), Some(883.0));

    // The square is pressed as the code is, and what is left of it is
    // the row's.
    let pressed = PageHit::Row(1, Part::Control);
    assert_eq!(on_the_page(&kept, 875.0, 174.0), pressed);
    assert_eq!(on_the_page(&kept, 843.0, 176.0), pressed);
    assert_eq!(
        on_the_page(&kept, 868.0, 186.0),
        PageHit::Row(1, Part::Body)
    );
    assert_eq!(
        on_the_page(&kept, 840.0, 186.0),
        PageHit::Row(1, Part::Body)
    );
}

// A theme's file may say how much of a color shows through: the square
// shows the color with nothing behind it.
#[test]
fn a_color_shown_through_is_drawn_whole_in_its_square() {
    let glass = Color::hex(0x00_80_80).with_alpha(0.5);
    let has = Has {
        config: Config::default(),
        theme: flux_theme::Theme {
            background: glass,
            ..default_theme()
        },
        themes: Themes::built_in().listed().into(),
        fonts: std::sync::Arc::default(),
    };
    let kept = Kept {
        rows: rows(1, &has),
        ..colors()
    };
    let list = drawn(&kept);
    assert!(list.texts().any(|text| text.content == "#00808080"));
    let fill = list.rects().find(|(rect, _)| *rect == SWATCH);
    assert_eq!(fill.map(|(_, color)| color), Some(Color::hex(0x00_80_80)));
}

#[test]
fn the_square_is_the_color_typed_as_soon_as_what_is_typed_is_one() {
    let swatch = |typed: &str| {
        let kept = Kept {
            typing: typed_in(1, typed).typing,
            ..colors()
        };
        let list = drawn(&kept);
        let fill = list.rects().find(|(rect, _)| *rect == SWATCH);
        fill.map(|(_, color)| color)
    };
    let had = given().theme.background;
    assert_eq!(swatch("ff88"), Some(had), "no color yet");
    assert_eq!(swatch("ff8800"), Some(Color::hex(0xff_88_00)));
    assert_eq!(swatch("#ff8800"), Some(Color::hex(0xff_88_00)));
    // Another row's field leaves it as it is.
    let other = Kept {
        typing: typed_in(2, "ff8800").typing,
        ..colors()
    };
    let fill = drawn(&other).rects().find(|(rect, _)| *rect == SWATCH);
    assert_eq!(fill.map(|(_, color)| color), Some(had));
}

// The sixteen numbered colors have one line each.
#[test]
fn a_row_with_no_second_line_has_its_name_in_the_middle() {
    let kept = colors();
    let list = drawn(&kept);
    let given = given();
    let measure = given.context(None).text;
    let tall = measure.line_height(LABEL);
    let top_of = |words: &str| {
        let found = list.texts().find(|text| text.content == words);
        found.map(|text| text.origin.y)
    };
    // "Black" is the fifth row, 4 times 56 under the first.
    let row = Rect::new(424.0, 104.0 + 224.0, 558.0, 52.0);
    assert_eq!(top_of("Black"), Some(row.origin.y + (52.0 - tall) / 2.0));
    let under = measure.line_height(DETAIL);
    assert_eq!(
        top_of("Background"),
        Some(160.0 + (52.0 - tall - under) / 2.0)
    );
    assert!(!list.texts().any(|text| text.content.is_empty()));
}
