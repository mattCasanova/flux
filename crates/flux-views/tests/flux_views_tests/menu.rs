// The menu where it is drawn: over a pane, at a word of its box.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Item};
use flux_font::{Face, Weight};
use flux_math::{GridSize, Padding, Point, Rect, RowsTall};
use flux_mux::{Axis, Mux, Toward};
use flux_notices::Notice;
use flux_paneframe::{BoxRoom, BoxStands, PaneFrame};
use flux_testscene::{CELL, Given, given};
use flux_views::{
    BoxMenu, Context, Hit, MainArea, Menu, MenuHit, MenuKind, MenuRow, MenuRows, MenuSearch,
    MenuStands, MenuTone, OpenMenu, Root, Sidebar, SidebarForm, View as _, input_box_height,
};

use crate::box_rows::holding;
use crate::helpers::AsContext as _;
use crate::input_box::{Kept, heads};

const ROW: f32 = 25.0;
// The room inside the card's edge.
const PAD: f32 = 5.0;
const MARGIN: f32 = 4.0;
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
            icon: if name.ends_with('/') {
                Icon::Folder
            } else {
                Icon::File
            },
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
            has_foot: false,
            zoom: 1.0,
        };
        let size = GridSize {
            columns: 96,
            rows: 30,
        };
        let frame = PaneFrame::new(size, Vec::new()).with_input_box(BoxRoom {
            stands: BoxStands::Open,
            tall: RowsTall::new(input_box_height(CELL).get() + self.box_rows - 1.0),
            heads: heads(),
        });
        let open = OpenMenu {
            menu,
            rows: &self.names,
            kind: self.kind,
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
            MenuKind::Names | MenuKind::Hung => MenuStands::AtTheWord(self.at),
            MenuKind::Titled { .. } => MenuStands::OverTheBox,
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
        Item::Text(_) | Item::Rect { .. } | Item::Icon { .. } | Item::CellGrid(_) => None,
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
            Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } | Item::CellGrid(_) => None,
        })
        .collect()
}

fn rects_of(list: &DrawList, ground: Color) -> impl Iterator<Item = Rect> + '_ {
    list.items().iter().filter_map(move |item| match item {
        Item::Rect { rect, color, .. } if *color == ground => Some(*rect),
        Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } | Item::CellGrid(_) => None,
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
fn the_row_chosen_and_the_one_pointed_at_are_marked_and_what_is_typed_stands_out() {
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
    let faint = ui.popup_bg.between(ui.popup_selected_bg);
    assert_eq!(marks, [(0.0, ui.popup_selected_bg), (2.0 * ROW, faint)]);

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
        Item::Rect { .. } | Item::Icon { .. } | Item::CellGrid(_) => false,
    });
    let pill = items().position(|item| matches!(item, Item::Rect { color, .. } if *color == back));
    assert!(
        last_grid.is_some() && last_grid < card,
        "{last_grid:?} {card:?}"
    );
    assert!(names.is_some() && names < pill, "{names:?} {pill:?}");
}

#[test]
fn a_press_on_a_notice_over_a_row_is_on_no_row_and_the_pointer_marks_none() {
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
    let ui = scene.given.theme.ui.clone();
    let faint = ui.popup_bg.between(ui.popup_selected_bg);
    let marks = |of: &Scene| {
        let drawn = of.drawn();
        drawn.rects().filter(|(_, color)| *color == faint).count()
    };
    scene.chosen = 4;
    scene.pointer = Some(on_both);
    assert_eq!(marks(&scene), 0);
    scene.notice = None;
    assert!(matches!(hit(&scene), Some(Hit::Menu(MenuHit::Row(_)))));
    assert_eq!(marks(&scene), 1, "once it is gone");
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
