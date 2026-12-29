// The menu where it is drawn: over a pane, at a word of its box.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Item, Text};
use flux_font::{Face, Weight};
use flux_math::{GridSize, Padding, Point, Rect, RowsTall};
use flux_mux::{Axis, Mux, Toward};
use flux_notices::Notice;
use flux_paneframe::{BoxRoom, BoxStands, PaneFrame};
use flux_testscene::{CELL, Given, given};
use flux_views::{
    BoxMenu, Context, Hit, MainArea, Menu, MenuDetail, MenuHit, MenuKind, MenuRow, MenuRows,
    MenuSearch, MenuStands, MenuTone, OpenMenu, Root, Sidebar, SidebarForm, View as _,
    input_box_height,
};

use crate::box_rows::holding;
use crate::helpers::AsContext as _;
use crate::input_box::{Kept, heads};

const ROW: f32 = 25.0;
// The room inside the card's edge.
const PAD: f32 = 5.0;
const MARGIN: f32 = 4.0;
// The bar that says where the rows in view are.
const BAR: f32 = 3.0;
// The card beside the menu: how far from it, how wide, the room inside its
// edge, and a line's height under its name.
const AWAY: f32 = 6.0;
// A line of the card's name: 13 points of Flux's own words, whatever the
// terminal's lines are set to.
const NAME_LINE: f32 = 13.0 * 1.3;
const DETAIL: f32 = 300.0;
const DETAIL_PAD: f32 = 12.0;
const FACT_ROW: f32 = 22.0;
// A box's own, over its first row, and under its one.
const HEADER: f32 = 10.0;
const FOOT: f32 = 9.0;
const LEFT: f32 = 230.0;
// Where its text starts, after the mark.
const TEXT_LEFT: f32 = LEFT + 2.0 * CELL.width;
const TOP: f32 = 34.0;

// Names of one length, so that a width is easy to say, and which of them were
// asked for.
#[derive(Clone, Debug, Default)]
struct Names {
    names: Vec<String>,
    asked: Rc<RefCell<Vec<usize>>>,
}

impl Names {
    fn of(names: &[&str]) -> Self {
        Self {
            names: names.iter().map(|&name| name.to_owned()).collect(),
            asked: Rc::default(),
        }
    }

    fn many(count: usize) -> Self {
        Self {
            names: (0..count).map(|number| format!("n{number:05}")).collect(),
            asked: Rc::default(),
        }
    }
}

impl MenuRows for Names {
    fn count(&self) -> usize {
        self.names.len()
    }

    fn row(&self, index: usize) -> Option<MenuRow> {
        self.asked.borrow_mut().push(index);
        let name = self.names.get(index)?.clone();
        Some(MenuRow {
            icon: Some(if name.ends_with('/') {
                Icon::Folder
            } else {
                Icon::File
            }),
            tone: match name.as_str() {
                "link" => MenuTone::Link,
                "main" => MenuTone::Current,
                _ if name.ends_with('/') => MenuTone::Folder,
                _ => MenuTone::Plain,
            },
            name,
            typed: 1,
            says: "File".into(),
        })
    }
}

struct Scene {
    given: Given,
    window: Rect,
    text: String,
    at: usize,
    chosen: usize,
    names: Names,
    kind: MenuKind<'static>,
    // What is said beside it of the row chosen: its facts, and who may do what.
    detail: Option<(Vec<String>, Option<&'static str>)>,
    pointer: Option<Point>,
    notice: Option<Notice>,
    // Of its text, that the box has room for.
    box_rows: f32,
    sidebar: Sidebar,
}

impl Scene {
    fn new(names: Names) -> Self {
        Self {
            given: given(),
            window: Rect::new(0.0, 0.0, 1000.0, 600.0),
            text: "ls x".to_owned(),
            at: 3,
            chosen: 0,
            names,
            kind: MenuKind::Names,
            detail: None,
            pointer: None,
            notice: None,
            box_rows: 1.0,
            sidebar: Sidebar::new(SidebarForm::Full, LEFT),
        }
    }

    // One whose pane is so tall and so wide.
    fn with_a_pane(names: Names, wide: f32, tall: f32) -> Self {
        Self {
            window: Rect::new(0.0, 0.0, LEFT + wide, TOP + tall),
            ..Self::new(names)
        }
    }

    fn seen<R>(&self, see: impl FnOnce(Root<'_>, Context<'_>) -> R) -> R {
        let mut menu = Menu::at(self.chosen);
        let in_view = self.with(&menu, |root, context| {
            root.menu_rows_in_view(self.window, context)
        });
        menu.fit(in_view.unwrap_or_default(), self.names.names.len());
        self.with(&menu, see)
    }

    fn with<R>(&self, menu: &Menu, see: impl FnOnce(Root<'_>, Context<'_>) -> R) -> R {
        let root = Root {
            sidebar: &self.sidebar,
            main_area: &MainArea::new(Padding::NONE),
            window_buttons_width: 0.0,
            foot_is: flux_views::FootIs::Off,
            zoom: 1.0,
        };
        let size = GridSize {
            columns: 96,
            rows: 30,
        };
        let frame = PaneFrame::new(size, Vec::new()).with_input_box(BoxRoom {
            stands: BoxStands::Open,
            tall: RowsTall::new(input_box_height(CELL).get() + self.box_rows - 1.0),
            heads: Some(heads()),
        });
        let chosen = self.names.names.get(self.chosen);
        let detail = self.detail.as_ref().zip(chosen);
        let open = OpenMenu {
            menu,
            rows: &self.names,
            kind: self.kind,
            detail: detail.map(|((facts, mode), name)| MenuDetail {
                name,
                facts,
                mode: *mode,
            }),
        };
        let kept = Kept {
            frame: &frame,
            input_box: &holding(&self.text),
            has_keys: true,
            is_dim: false,
            menu: Some(BoxMenu {
                open,
                at: self.stands(),
            }),
        };
        let context = Context {
            frames: &kept,
            notice: self.notice.as_ref(),
            ..self.given.context(self.pointer)
        };
        see(root, context)
    }

    fn stands(&self) -> MenuStands {
        match self.kind {
            // One that hangs is the settings page's, which no pane's box has.
            MenuKind::Names | MenuKind::Hung | MenuKind::Searched { .. } => {
                MenuStands::AtTheWord(self.at)
            }
            // One of things to do, or of one thing, lies over the window:
            // `over.rs` has its tests.
            MenuKind::Titled { .. } | MenuKind::Choices { .. } | MenuKind::OfAThing => {
                MenuStands::OverTheBox
            }
        }
    }

    fn in_view(&self) -> Option<usize> {
        self.seen(|root, context| root.menu_rows_in_view(self.window, context))
    }

    fn drawn(&self) -> DrawList {
        self.seen(|root, context| {
            let mut list = DrawList::new();
            root.draw(self.window, context, &mut list);
            list
        })
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.seen(|root, context| root.hit(self.window, context, Point::new(x, y)))
    }

    fn card(&self) -> Option<Rect> {
        let list = self.drawn();
        let mut shaped = list.shaped();
        shaped.find_map(|(rect, _, outline)| outline.map(|_| rect))
    }

    // The card beside it, and what is said on it, top first.
    fn detail(&self) -> Option<(Rect, Vec<Text>)> {
        let list = self.drawn();
        let mut outlined = list
            .shaped()
            .filter_map(|(rect, _, outline)| outline.map(|_| rect));
        let frame = outlined.nth(1)?;
        let its_own = list
            .items()
            .iter()
            .skip_while(|item| !matches!(item, Item::Rect { rect, .. } if *rect == frame));
        let said = its_own.filter_map(|item| match item {
            Item::Text(text) => Some(text.clone()),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Icon { .. } | Item::CellGrid(_) => None,
        });
        Some((frame, said.collect()))
    }

    // The bar down its right edge: a round rect so wide.
    fn bar(&self) -> Option<Rect> {
        let list = self.drawn();
        let mut shaped = list.shaped();
        shaped.find_map(|(rect, _, _)| (rect.size.width.to_bits() == BAR.to_bits()).then_some(rect))
    }

    // The names in it, top first, and the line under them.
    fn said(&self) -> Vec<String> {
        let card = self.card().expect("a card");
        let list = self.drawn();
        let its_own = list
            .items()
            .iter()
            .skip_while(|item| !matches!(item, Item::Rect { rect, .. } if *rect == card));
        let mut lines: Vec<(u32, String)> = Vec::new();
        for item in its_own {
            let Item::Text(text) = item else {
                continue;
            };
            // Of one row, its middle.
            let row = (text.origin.y - card.origin.y - PAD) / ROW;
            let row = flux_math::num::whole_pixels(row.floor());
            match lines.last_mut() {
                Some((of, line)) if *of == row => line.push_str(&text.content),
                _ => lines.push((row, text.content.clone())),
            }
        }
        lines.into_iter().map(|(_, line)| line).collect()
    }
}

// Where the box's one row starts, in a window so tall.
fn row_top(window: Rect) -> f32 {
    window.bottom() - FOOT - CELL.height
}

#[test]
fn it_stands_over_the_box_with_its_edge_at_the_word_and_as_tall_as_its_rows() {
    let scene = Scene::new(Names::of(&["one", "two", "six"]));
    let card = scene.card().expect("a card");
    let bottom = row_top(scene.window) - MARGIN;
    assert_eq!(
        card.origin.x.to_bits(),
        (TEXT_LEFT + 3.0 * CELL.width).to_bits()
    );
    assert_eq!(card.bottom().to_bits(), bottom.to_bits());
    let tall = 3.0 * ROW + 2.0 * PAD;
    assert_eq!((card.size.width, card.size.height), (160.0, tall));
    assert!(
        card.origin.y < row_top(scene.window) - HEADER,
        "over its header"
    );
    assert_eq!(scene.said(), ["oneFile", "twoFile", "sixFile"]);
}

#[test]
fn near_the_panes_right_edge_it_is_moved_in_and_never_past_its_left() {
    let far = Scene {
        text: "x".repeat(90),
        at: 88,
        ..Scene::new(Names::of(&["one", "two"]))
    };
    let card = far.card().expect("a card");
    assert_eq!(card.right().to_bits(), (1000.0 - MARGIN).to_bits());
    let narrow = Scene::with_a_pane(Names::of(&["one", "two"]), 164.0, 566.0);
    let kept_in = narrow.card().expect("a card");
    assert_eq!(
        (kept_in.origin.x, kept_in.size.width),
        (LEFT + MARGIN, 156.0)
    );
}

// The word is on all three of the box's rows, and starts on the first.
#[test]
fn it_covers_no_row_from_the_words_first_to_the_carets() {
    let wrapped = Scene {
        text: format!("ls {}", "x".repeat(200)),
        box_rows: 3.0,
        ..Scene::new(Names::many(3))
    };
    let first_row = row_top(wrapped.window) - 2.0 * CELL.height;
    let card = wrapped.card().expect("a card");
    assert_eq!(card.bottom().to_bits(), (first_row - MARGIN).to_bits());
    assert_eq!(
        card.origin.x.to_bits(),
        (TEXT_LEFT + 3.0 * CELL.width).to_bits()
    );
    assert_eq!(wrapped.said(), ["n00000File", "n00001File", "n00002File"]);
    // Where the box shows the last of them alone, there is no other to cover.
    let last_alone = Scene {
        box_rows: 1.0,
        ..wrapped
    };
    let over_one = last_alone.card().expect("a card");
    let bottom = row_top(last_alone.window) - MARGIN;
    assert_eq!(over_one.bottom().to_bits(), bottom.to_bits());
}

#[test]
fn of_a_long_list_twelve_rows_are_in_view_and_a_line_says_how_many_there_are() {
    let scene = Scene {
        chosen: 13,
        ..Scene::new(Names::many(30))
    };
    assert_eq!(scene.in_view(), Some(12));
    let said = scene.said();
    assert_eq!(said.len(), 13);
    assert_eq!(
        (said[0].as_str(), said[11].as_str()),
        ("n00002File", "n00013File")
    );
    assert_eq!(said[12], "14 of 30");
}

#[test]
fn a_shorter_pane_has_fewer_rows_and_one_too_short_for_any_has_no_menu() {
    // What a pane has over its box's row, but for the rows of a menu.
    let around = HEADER + CELL.height + FOOT - HEADER + 2.0 * (PAD + MARGIN);
    let with_room_for = |rows: f32| {
        let tall = around + rows * ROW;
        Scene::with_a_pane(Names::many(30), 770.0, tall)
    };
    assert_eq!(with_room_for(5.0).in_view(), Some(4), "and the line");
    assert_eq!(
        with_room_for(5.0).said().last().map(String::as_str),
        Some("1 of 30")
    );
    assert_eq!(with_room_for(2.0).in_view(), Some(1));
    let one = with_room_for(1.0);
    assert_eq!(
        (one.in_view(), one.said()),
        (Some(1), vec!["n00000File".to_owned()])
    );
    let none = with_room_for(0.9);
    assert_eq!((none.in_view(), none.card()), (None, None));
    let whole = Scene {
        names: Names::many(5),
        ..with_room_for(5.0)
    };
    assert_eq!(whole.in_view(), Some(5), "all of them, and no line");
}

// The lower pane has room for one row over the two of its box, and the menu is drawn over
// the pane above.
#[test]
fn a_menu_with_no_room_for_a_list_in_its_pane_goes_on_over_the_pane_above() {
    let mut scene = Scene {
        box_rows: 2.0,
        ..Scene::with_a_pane(Names::many(3), 770.0, 208.0)
    };
    let room = Rect::new(LEFT, TOP, 770.0, 208.0);
    MainArea::split(Axis::Down, room, CELL, &mut scene.given.tabs)
        .unwrap_or_else(|error| panic!("{error}"));
    let lower = pane_in_focus(&scene.given.tabs, room).origin.y;
    let card = scene.card().expect("a card");
    assert_eq!(scene.in_view(), Some(3));
    assert!(card.origin.y < lower, "{card:?} {lower}");
    let on_the_other = scene.hit(card.origin.x + 20.0, card.origin.y + 8.0);
    assert_eq!(on_the_other, Some(Hit::Menu(MenuHit::Row(0))));
}

// The upper pane's box has room for one row over it, and more lies below.
#[test]
fn where_there_is_more_room_below_the_word_it_opens_there() {
    let mut scene = Scene {
        box_rows: 2.0,
        ..Scene::with_a_pane(Names::many(3), 770.0, 208.0)
    };
    let room = Rect::new(LEFT, TOP, 770.0, 208.0);
    MainArea::split(Axis::Down, room, CELL, &mut scene.given.tabs)
        .unwrap_or_else(|error| panic!("{error}"));
    assert!(scene.given.tabs.focus_toward(Toward::Up, room));
    let upper = pane_in_focus(&scene.given.tabs, room);
    let card = scene.card().expect("a card");
    assert_eq!(scene.said(), ["n00000File", "n00001File", "n00002File"]);
    let row_end = upper.bottom() - FOOT - CELL.height;
    assert_eq!(card.origin.y.to_bits(), (row_end + MARGIN).to_bits());
    assert!(card.bottom() > upper.bottom(), "{card:?} {upper:?}");
}

#[test]
fn one_with_a_title_is_as_wide_as_its_pane_over_the_whole_box_and_counts_from_the_last() {
    let titled = |names: Names, chosen: usize| Scene {
        chosen,
        kind: MenuKind::Titled {
            title: "ALL",
            keys: "keys",
            search: None,
        },
        ..Scene::new(names)
    };
    let scene = titled(Names::many(30), 28);
    let card = scene.card().expect("a card");
    let over_the_box = row_top(scene.window) - HEADER - MARGIN;
    assert_eq!(card.bottom().to_bits(), over_the_box.to_bits());
    assert_eq!(
        (card.origin.x, card.size.width),
        (LEFT + MARGIN, 770.0 - 2.0 * MARGIN)
    );
    let said = scene.said();
    assert_eq!(said.len(), 9 + 2);
    assert_eq!(said[0], "ALL \u{b7} 2 of 30");
    assert_eq!(
        (said[1].as_str(), said[9].as_str(), said[10].as_str()),
        ("n00020File", "n00028File", "keys")
    );
    let on_the_first = scene.hit(card.origin.x + 20.0, card.origin.y + PAD + ROW + 1.0);
    assert_eq!(on_the_first, Some(Hit::Menu(MenuHit::Row(20))));
    let list = scene.drawn();
    let mut labels = list.items().iter().filter_map(|item| match item {
        Item::Text(text) if text.content == "File" => Some(text.origin.x),
        Item::Text(_)
        | Item::Rect { .. }
        | Item::Shadow { .. }
        | Item::Icon { .. }
        | Item::CellGrid(_) => None,
    });
    let label = labels.next().expect("what a row says");
    assert!(label > card.right() - 60.0, "at the right: {label}");
    // With no row to show it says so.
    let none = titled(Names::of(&[]), 0);
    assert_eq!((none.in_view(), none.said().len()), (Some(0), 2));
}

// The title's line is then a field: a magnifier, what is looked for and a
// caret after it, with the title at the line's right.
#[test]
fn one_that_is_searched_says_what_for_on_a_line_of_its_own_with_a_caret() {
    let searched = |looked_for: &'static str| Scene {
        chosen: 28,
        kind: MenuKind::Titled {
            title: "ALL",
            keys: "keys",
            search: Some(MenuSearch {
                looked_for,
                placeholder: "look for one",
            }),
        },
        ..Scene::new(Names::many(30))
    };
    let scene = searched("n0");
    let card = scene.card().expect("a card");
    let said = scene.said();
    assert_eq!(
        (said.len(), said[0].as_str()),
        (9 + 2, "n0ALL \u{b7} 2 of 30")
    );
    let list = scene.drawn();
    let theme = scene.given.theme.clone();
    let field = Rect::new(
        card.origin.x + PAD,
        card.origin.y + PAD,
        card.size.width - 2.0 * PAD,
        ROW,
    );
    let grounds = rects_at(&list, field);
    assert_eq!(grounds, [(theme.background, Some(theme.ui.accent))]);
    let (_, glass, _) = list
        .icons()
        .find(|(icon, ..)| *icon == Icon::Search)
        .expect("a magnifier");
    let looked_for = list
        .texts()
        .find(|text| text.content == "n0")
        .expect("what is looked for");
    assert_eq!(looked_for.color, theme.ui.input_text);
    assert!(glass.right() < looked_for.origin.x);
    let carets: Vec<Rect> = rects_of(&list, theme.cursor)
        .filter(|rect| field.contains(rect.origin))
        .collect();
    assert_eq!(carets.len(), 1);
    assert!(
        carets[0].origin.x > looked_for.origin.x,
        "after what is typed"
    );
    // With nothing looked for yet it says what to do, after the caret.
    let empty = searched("");
    assert_eq!(empty.said()[0], "look for oneALL \u{b7} 2 of 30");
    // A row is where it was: the field is the title's line.
    let on_the_first = scene.hit(card.origin.x + 20.0, card.origin.y + PAD + ROW + 1.0);
    assert_eq!(on_the_first, Some(Hit::Menu(MenuHit::Row(20))));
}

// The ground and the outline of each rectangle drawn just there.
fn rects_at(list: &DrawList, place: Rect) -> Vec<(Color, Option<Color>)> {
    let items = list.items().iter();
    items
        .filter_map(|item| match item {
            Item::Rect {
                rect,
                color,
                outline,
                ..
            } if *rect == place => Some((*color, outline.map(|edge| edge.color))),
            Item::Rect { .. }
            | Item::Shadow { .. }
            | Item::Text(_)
            | Item::Icon { .. }
            | Item::CellGrid(_) => None,
        })
        .collect()
}

fn rects_of(list: &DrawList, ground: Color) -> impl Iterator<Item = Rect> + '_ {
    list.items().iter().filter_map(move |item| match item {
        Item::Rect { rect, color, .. } if *color == ground => Some(*rect),
        Item::Rect { .. }
        | Item::Shadow { .. }
        | Item::Text(_)
        | Item::Icon { .. }
        | Item::CellGrid(_) => None,
    })
}

fn pane_in_focus(tabs: &Mux, room: Rect) -> Rect {
    let tab = tabs.current_tab().expect("a tab");
    tab.focus_place(room).expect("its place")
}

#[test]
fn a_press_is_on_the_row_that_is_drawn_there_and_what_is_beside_them_is_the_menus() {
    let scene = Scene {
        chosen: 13,
        ..Scene::new(Names::many(30))
    };
    let card = scene.card().expect("a card");
    let x = card.origin.x + 20.0;
    let first = card.origin.y + PAD;
    for (down, hit) in [
        (0.0, MenuHit::Row(2)),
        (ROW - 1.0, MenuHit::Row(2)),
        (ROW, MenuHit::Row(3)),
        (12.0 * ROW - 1.0, MenuHit::Row(13)),
        (12.0 * ROW, MenuHit::Ground),
        (-PAD, MenuHit::Ground),
    ] {
        assert_eq!(scene.hit(x, first + down), Some(Hit::Menu(hit)), "{down}");
    }
    let edge = scene.hit(card.origin.x + 1.0, first);
    assert_eq!(edge, Some(Hit::Menu(MenuHit::Ground)));
    for (across, down) in [
        (card.origin.x - 1.0, first),
        (card.right() + 1.0, first),
        (x, card.origin.y - 1.0),
        (x, card.bottom() + 1.0),
    ] {
        let hit = scene.hit(across, down);
        assert!(matches!(hit, Some(Hit::Pane(_))), "{across} {down}");
    }
}

#[test]
fn a_draw_and_a_hit_ask_for_the_rows_in_view_and_no_others() {
    let scene = Scene {
        chosen: 5_000,
        ..Scene::new(Names::many(10_000))
    };
    let _list = scene.drawn();
    let _hit = scene.hit(300.0, 500.0);
    let mut asked = scene.names.asked.take();
    asked.sort_unstable();
    asked.dedup();
    assert_eq!(asked, (4_989..=5_000).collect::<Vec<usize>>());
}

#[test]
fn only_the_row_chosen_is_marked_whatever_the_pointer_is_over_and_what_is_typed_stands_out() {
    let scene = Scene::new(Names::of(&["dir/", "link", "main", "file"]));
    let card = scene.card().expect("a card");
    let on_the_third = Point::new(card.origin.x + 20.0, card.origin.y + PAD + 2.5 * ROW);
    let scene = Scene {
        pointer: Some(on_the_third),
        ..scene
    };
    let ui = scene.given.theme.ui.clone();
    let list = scene.drawn();
    let marks: Vec<_> = list
        .rects()
        .filter(|(rect, _)| rect.size.height.to_bits() == ROW.to_bits())
        .map(|(rect, color)| (rect.origin.y - card.origin.y - PAD, color))
        .collect();
    assert_eq!(marks, [(0.0, ui.popup_selected_bg)]);

    let parts: Vec<_> = list
        .texts()
        .filter(|text| text.font.face == Face::Mono)
        .map(|text| (text.content.as_str(), text.font.weight, text.color))
        .collect();
    let (bold, plain) = (Weight::Bold, Weight::Regular);
    assert_eq!(
        parts,
        [
            ("d", bold, ui.popup_selected_text),
            ("ir/", plain, ui.popup_selected_text),
            ("l", bold, ui.popup_symlink),
            ("ink", plain, ui.popup_symlink),
            ("m", bold, ui.accent),
            ("ain", plain, ui.accent),
            ("f", bold, ui.popup_file),
            ("ile", plain, ui.popup_file),
        ]
    );
    let icons: Vec<Icon> = list
        .icons()
        .filter(|(_, rect, _)| card.contains(rect.origin))
        .map(|(icon, ..)| icon)
        .collect();
    assert_eq!(icons, [Icon::Folder, Icon::File, Icon::File, Icon::File]);
}

#[test]
fn a_long_name_is_cut_and_in_a_narrow_pane_what_it_is_goes_before_the_name_does() {
    let long = "x".repeat(200);
    let names = || Names::of(&[&long]);
    let wide = Scene::new(names()).said();
    assert!(wide[0].ends_with("\u{2026}File"), "{wide:?}");
    assert!(wide[0].chars().count() < 66, "{wide:?}");
    let narrow = Scene::with_a_pane(names(), 140.0, 566.0).said();
    assert!(narrow[0].ends_with("x\u{2026}"), "{narrow:?}");
    let no_room = Scene::with_a_pane(names(), 60.0, 566.0);
    assert_eq!(no_room.card(), None);
}

// A name is not to pass for another, nor for Flux's own words.
#[test]
fn a_character_that_would_not_show_is_a_mark() {
    let scene = Scene::new(Names::of(&["a\u{202e}b"]));
    assert_eq!(scene.said(), ["a\u{fffd}bFile"]);
}

fn a_warning() -> Notice {
    Notice::warning("no room for another pane beside this one".to_owned())
}

// So low a window that the menu reaches up under the notice.
fn under_a_notice() -> Scene {
    Scene {
        notice: Some(a_warning()),
        text: "x".repeat(50),
        at: 40,
        ..Scene::with_a_pane(Names::many(5), 770.0, 180.0)
    }
}

#[test]
fn it_is_drawn_over_the_panes_and_under_a_notice() {
    let scene = under_a_notice();
    let list = scene.drawn();
    let back = scene.given.theme.ui.notice_bg;
    let items = || list.items().iter();
    let last_grid = items().rposition(|item| matches!(item, Item::CellGrid(_)));
    let card = items().position(|item| {
        matches!(
            item,
            Item::Rect {
                outline: Some(_),
                ..
            }
        )
    });
    let names = items().rposition(|item| match item {
        Item::Text(text) => text.content.contains("00004"),
        Item::Rect { .. } | Item::Shadow { .. } | Item::Icon { .. } | Item::CellGrid(_) => false,
    });
    let pill = items().position(|item| matches!(item, Item::Rect { color, .. } if *color == back));
    assert!(
        last_grid.is_some() && last_grid < card,
        "{last_grid:?} {card:?}"
    );
    assert!(names.is_some() && names < pill, "{names:?} {pill:?}");
}

#[test]
fn a_press_on_a_notice_over_a_row_is_on_no_row() {
    let mut scene = under_a_notice();
    let back = scene.given.theme.ui.notice_bg;
    let list = scene.drawn();
    let mut backs = list.rects().filter(|(_, color)| *color == back);
    let (pill, _) = backs.next().expect("a notice");
    let card = scene.card().expect("a card");
    let second = card.origin.y + PAD + 1.5 * ROW;
    let on_both = Point::new(card.origin.x + 20.0, pill.bottom() - 2.0);
    assert!(
        card.contains(on_both) && pill.contains(on_both),
        "{card:?} {pill:?}"
    );
    let hit = |of: &Scene| of.hit(on_both.x, on_both.y);
    assert_eq!(hit(&scene), Some(Hit::Menu(MenuHit::Ground)));
    let below = scene.hit(on_both.x, second);
    assert_eq!(
        below,
        Some(Hit::Menu(MenuHit::Row(1))),
        "a row it leaves free"
    );
    scene.notice = None;
    assert!(
        matches!(hit(&scene), Some(Hit::Menu(MenuHit::Row(_)))),
        "once it is gone"
    );
}

// The menu starts right of a closed rail, and so over one that is open.
#[test]
fn a_rail_open_under_it_marks_no_row_of_its_own() {
    let mut rail = Sidebar::new(SidebarForm::Rail, LEFT).with_animate(false);
    let _opened = rail.aim(true, Instant::now());
    let mut scene = Scene {
        sidebar: rail,
        ..Scene::with_a_pane(Names::many(5), 770.0, 180.0)
    };
    let marked = |of: &Scene| {
        let ui = &of.given.theme.ui;
        let faint = ui.tab_bg.between(ui.tab_focused_bg);
        let list = of.drawn();
        list.rects().filter(|(_, color)| *color == faint).count()
    };
    let _second = scene.given.tabs.new_tab();
    let card = scene.card().expect("a card");
    // The first tab's row, which is not the one in front.
    let on_a_row = Point::new(card.origin.x + 20.0, 110.0);
    assert!(card.contains(on_a_row) && on_a_row.x < LEFT, "{card:?}");
    scene.pointer = Some(on_a_row);
    assert_eq!(marked(&scene), 0);
    scene.pointer = Some(Point::new(card.origin.x - 5.0, on_a_row.y));
    assert_eq!(marked(&scene), 1, "beside the menu");
}

fn a_file() -> (Vec<String>, Option<&'static str>) {
    let facts = ["File \u{b7} 4 bytes", "Changed just now"];
    (facts.map(str::to_owned).to_vec(), Some("rw-r--r--"))
}

// The name is a line of 16.9; under it a gap of four and three lines of 22:
// 111, on a whole point, with the room inside its edge.
#[test]
fn what_is_known_of_the_row_chosen_is_on_a_card_right_of_the_menu_that_ends_where_it_does() {
    let scene = Scene {
        chosen: 1,
        detail: Some(a_file()),
        ..Scene::new(Names::of(&["one", "two", "six"]))
    };
    let card = scene.card().expect("a card");
    let (frame, said) = scene.detail().expect("a card beside it");
    assert_eq!(
        frame,
        Rect::new(card.right() + AWAY, card.bottom() - 111.0, DETAIL, 111.0)
    );
    let words: Vec<&str> = said.iter().map(|text| text.content.as_str()).collect();
    assert_eq!(
        words,
        [
            "two",
            "File \u{b7} 4 bytes",
            "Changed just now",
            "rw-r--r--"
        ]
    );
    let faces: Vec<(Face, f32)> = said
        .iter()
        .map(|text| (text.font.face, text.font.size))
        .collect();
    assert_eq!(
        faces,
        [
            (Face::Mono, 13.0),
            (Face::Ui, 11.5),
            (Face::Ui, 11.5),
            (Face::Mono, 11.5)
        ]
    );
    let ui = &scene.given.theme.ui;
    let colors: Vec<Color> = said.iter().map(|text| text.color).collect();
    assert_eq!(
        colors,
        [ui.input_text, ui.input_dim, ui.input_dim, ui.input_dim]
    );
    assert!(
        said.iter()
            .all(|text| text.origin.x.to_bits() == (frame.origin.x + DETAIL_PAD).to_bits())
    );
}

#[test]
fn beside_a_tall_menu_the_card_is_level_with_the_row_chosen() {
    let scene = Scene {
        chosen: 2,
        detail: Some(a_file()),
        ..Scene::new(Names::many(10))
    };
    let card = scene.card().expect("a card");
    let (frame, _) = scene.detail().expect("a card beside it");
    assert_eq!(
        frame.origin.y.to_bits(),
        (card.origin.y + 2.0 * ROW).to_bits()
    );
}

#[test]
fn a_row_of_which_nothing_is_known_has_no_card_beside_it() {
    let scene = Scene::new(Names::of(&["one", "two"]));
    assert!(scene.detail().is_none());
}

#[test]
fn where_the_left_has_more_room_the_card_is_left_of_the_menu() {
    let far = Scene {
        text: "x".repeat(90),
        at: 88,
        detail: Some(a_file()),
        ..Scene::new(Names::of(&["one", "two"]))
    };
    let card = far.card().expect("a card");
    let (frame, _) = far.detail().expect("a card beside it");
    assert_eq!(frame.right().to_bits(), (card.origin.x - AWAY).to_bits());
    assert_eq!(frame.size.width.to_bits(), DETAIL.to_bits());
}

// A pane 500 wide leaves the card 500 less the menu's 160, its four from the
// pane's edge and three gaps of six: 318 at most, and 300 is taken. One of 320
// leaves 138, under the least it is shown at.
#[test]
fn it_is_no_wider_than_the_room_beside_the_menu_and_not_there_where_that_is_too_little() {
    let with_a_pane = |wide: f32| Scene {
        text: String::new(),
        at: 0,
        detail: Some(a_file()),
        ..Scene::with_a_pane(Names::of(&["one", "two"]), wide, 566.0)
    };
    let narrower = with_a_pane(420.0);
    let card = narrower.card().expect("a card");
    let (frame, _) = narrower.detail().expect("a card beside it");
    let room = LEFT + 420.0 - AWAY - (card.right() + AWAY);
    assert!(room < DETAIL, "less than it would have: {room}");
    assert_eq!(frame.size.width.to_bits(), room.round().to_bits());
    assert!(with_a_pane(320.0).detail().is_none());
}

// A line of the name's face holds 34 cells in the card's 276 points.
#[test]
fn a_long_name_is_on_three_lines_at_most_each_broken_after_a_slash() {
    let long = "alpha/".repeat(30);
    let scene = Scene {
        detail: Some((Vec::new(), None)),
        ..Scene::new(Names::of(&[&long]))
    };
    let (frame, said) = scene.detail().expect("a card beside it");
    let lines: Vec<&str> = said.iter().map(|text| text.content.as_str()).collect();
    let whole = "alpha/".repeat(5);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[..2], [whole.as_str(), whole.as_str()]);
    assert!(
        lines[2].ends_with('\u{2026}'),
        "the last is cut with a mark"
    );
    assert!(
        (30..=34).contains(&lines[2].chars().count()),
        "{}",
        lines[2]
    );
    let tall = 3.0_f32.mul_add(NAME_LINE, 2.0 * DETAIL_PAD).round();
    assert_eq!(frame.size.height.to_bits(), tall.to_bits());
}

#[test]
fn a_press_on_the_card_beside_it_is_the_menus_and_no_panes() {
    let scene = Scene {
        detail: Some(a_file()),
        ..Scene::new(Names::of(&["one", "two", "six"]))
    };
    let (frame, _) = scene.detail().expect("a card beside it");
    let on_it = (frame.origin.x + 20.0, frame.origin.y + FACT_ROW);
    assert_eq!(
        scene.hit(on_it.0, on_it.1),
        Some(Hit::Menu(MenuHit::Ground))
    );
    let plain = Scene::new(Names::of(&["one", "two", "six"]));
    assert_ne!(
        plain.hit(on_it.0, on_it.1),
        Some(Hit::Menu(MenuHit::Ground))
    );
}

// Twelve of thirty are in view, so the bar is two fifths of their 300 points.
#[test]
fn a_list_longer_than_its_view_has_a_bar_down_its_right_edge_where_its_rows_are() {
    let at = |chosen: usize| Scene {
        chosen,
        ..Scene::new(Names::many(30))
    };
    let first = at(0);
    let card = first.card().expect("a card");
    let rows_top = card.origin.y + PAD;
    let bar = first.bar().expect("a bar");
    assert_eq!(
        bar,
        Rect::new(card.right() - 1.0 - BAR, rows_top, BAR, 120.0)
    );
    let last = at(29).bar().expect("a bar");
    assert_eq!(last.bottom().to_bits(), (rows_top + 12.0 * ROW).to_bits());
    let middle = at(20).bar().expect("a bar");
    assert!(bar.origin.y < middle.origin.y && middle.origin.y < last.origin.y);
}

#[test]
fn a_list_all_in_view_has_no_bar() {
    assert_eq!(Scene::new(Names::of(&["one", "two", "six"])).bar(), None);
}

// Each before either ground: a shadow drawn after a card would darken it.
#[test]
fn the_menu_and_the_card_beside_it_cast_their_shadows_under_them_both() {
    let scene = Scene {
        chosen: 1,
        detail: Some(a_file()),
        ..Scene::new(Names::of(&["one", "two", "six"]))
    };
    let list = scene.drawn();
    let card = scene.card().expect("a card");
    let (beside, _) = scene.detail().expect("a card beside it");
    let cast: Vec<Rect> = list.shadows().map(|(rect, ..)| rect).collect();
    assert_eq!(cast, [card, beside]);
    let is_a_shadow = |item: &Item| matches!(item, Item::Shadow { .. });
    let last_shadow = list.items().iter().rposition(is_a_shadow);
    let first_ground = list
        .items()
        .iter()
        .position(|item| matches!(item, Item::Rect { rect, .. } if *rect == card));
    assert!(
        last_shadow < first_ground,
        "{last_shadow:?} {first_ground:?}"
    );
    let alone = Scene::new(Names::of(&["one", "two"]));
    assert_eq!(alone.drawn().shadows().count(), 1);
}

#[test]
fn a_row_pointed_at_is_the_one_chosen_and_the_keys_go_on_from_it() {
    let mut menu = Menu::default();
    menu.fit(4, 4);
    assert!(menu.point_at(2, 4));
    assert_eq!(menu.chosen(), 2);
    assert!(!menu.point_at(2, 4), "it is chosen already");
    assert!(!menu.point_at(4, 4), "there is no such row");
    assert_eq!(menu.chosen(), 2);
    let down = flux_testscene::named(flux_input::NamedKey::ArrowDown);
    let _moved = menu.key(&down, flux_input::Modifiers::default(), 4);
    assert_eq!(menu.chosen(), 3);
}
