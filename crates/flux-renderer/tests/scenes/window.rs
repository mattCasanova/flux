//! Scenes of the whole window: split panes, and everything at once.

use super::card::full_card;
use super::history::{history_rows, key_hints};
use super::input::painted;
use super::menu::{candidates, detail};
use super::overlay::plus_menu;
use super::panes::{grid_in, styled_grid, view};
use super::sidebar::{look, tabs};
use crate::stage::{Camera, Stage};
use flux_renderer::{
    CompletionMenu, GlyphStyle, HistoryPanel, INPUT_PREFIX_COLS, InputBar, MenuSide, NoticeTone,
    Renderer, SidebarList, SidebarLook, TabStatus,
};
use flux_types::{Rect, num};

/// Two panes side by side (or one over the other) with their frames,
/// the one in focus bordered.
fn split(renderer: &mut Renderer, stage: Stage, side_by_side: bool, focus_first: bool) {
    let (room, outer, gap) = stage.pane_room();
    let (first, gutter, second) = if side_by_side {
        let half = ((room.width - gap) * 0.5).floor();
        (
            Rect::new(room.x, room.y, half, room.height),
            Rect::new(room.x + half, room.y, gap, room.height),
            Rect::new(
                room.x + half + gap,
                room.y,
                room.width - half - gap,
                room.height,
            ),
        )
    } else {
        let half = ((room.height - gap) * 0.5).floor();
        (
            Rect::new(room.x, room.y, room.width, half),
            Rect::new(room.x, room.y + half, room.width, gap),
            Rect::new(
                room.x,
                room.y + half + gap,
                room.width,
                room.height - half - gap,
            ),
        )
    };
    let focused = if focus_first { first } else { second };
    renderer.set_pane_frames(&[gutter], Some(focused), room, outer);
    for (id, pane) in [(1, first), (2, second)] {
        let mut grid = styled_grid(renderer, stage);
        grid.cursor = Some((2, 3));
        let origin = [pane.x, pane.y];
        renderer.set_pane_grid(id, &grid, view(origin, false, pane == focused));
    }
}

pub(crate) fn window_scenes(camera: &mut Camera) {
    for (name, side_by_side, focus_first) in [
        ("window-split-right-focus-left", true, true),
        ("window-split-right-focus-right", true, false),
        ("window-split-down-focus-top", false, true),
        ("window-split-down-focus-bottom", false, false),
    ] {
        camera.shot(name, |renderer, stage| {
            split(renderer, stage, side_by_side, focus_first);
        });
    }
    camera.shot("window-one-pane-no-border", |renderer, stage| {
        let (width, height) = stage.window();
        let room = Rect::new(0.0, stage.top(), width, height - stage.top());
        renderer.set_pane_frames(&[], Some(room), room, room);
    });
    camera.shot("window-everything", everything);
    camera.shot("window-plus-menu", plus_menu_open);
    camera.shot("window-pane-cleared-to-its-prompt", cleared_to_its_prompt);
    font_not_installed(camera);
}

/// One pane cleared to its prompt (Cmd+K): an empty view, anchored
/// on the row above the prompt it hides, over the input bar with what
/// was typed still in it.
fn cleared_to_its_prompt(renderer: &mut Renderer, stage: Stage) {
    let (room, outer, _) = stage.pane_room();
    renderer.set_pane_frames(&[], Some(room), room, outer);
    // The room less the bar, in points: 900 by 640, less the
    // titlebar, the padding and the bar.
    let mut grid = grid_in(renderer, stage, (884.0, 528.0));
    grid.cursor = Some((0, grid.rows - 2));
    renderer.set_pane_grid(1, &grid, view([room.x, room.y], true, false));
    let typed = "git status";
    renderer.set_input_bars(&[InputBar {
        origin: [room.x, stage.window().1 - stage.px(70.0)],
        width: room.width,
        text: typed.into(),
        cursor: Some((0, typed.chars().count())),
        paint: Vec::new(),
        suggestion: None,
    }]);
}

/// Two panes beside the full sidebar, its plus lit, and the plus's
/// menu let down from the plus's foot, its first row picked.
fn plus_menu_open(renderer: &mut Renderer, stage: Stage) {
    split(renderer, stage, true, false);
    renderer.set_titlebar(stage.top(), stage.px(78.0));
    let lit = SidebarLook {
        plus_lit: true,
        ..look(stage, 200.0, 1.0, false)
    };
    super::sidebar::show(renderer, &SidebarList::of_tabs(tabs(5)), 1, None, lit);
    let plus = renderer
        .sidebar_plus_rect()
        .expect("a 200 pt panel has a plus");
    let at = (
        num::u32_from_f32(plus.x),
        num::u32_from_f32(plus.y + plus.height),
    );
    renderer.set_overlay(Some(&plus_menu(0, at)));
}

/// A window whose terminal font is not installed, as it is at
/// launch: the text in the monospace font used in its place, and
/// the notice that says so.
fn font_not_installed(camera: &mut Camera) {
    let stage = camera.stage;
    let mut renderer = camera.renderer_in("NoSuchFontXyz", GlyphStyle::Regular);
    let grid = styled_grid(&renderer, stage);
    let origin = [stage.px(8.0), stage.px(42.0)];
    renderer.set_pane_grid(1, &grid, view(origin, false, false));
    let used = renderer.terminal_family().to_string();
    renderer.set_notice(
        &format!("config: no font named \"NoSuchFontXyz\" is installed; using {used}"),
        NoticeTone::Warning,
    );
    camera.snap("window-font-not-installed", &renderer);
}

/// Every layer at once, each over the ones painted before it.
fn everything(renderer: &mut Renderer, stage: Stage) {
    let (width, height) = stage.window();
    split(renderer, stage, true, false);
    renderer.set_titlebar(stage.top(), stage.px(78.0));
    let rows = SidebarList::of_tabs(tabs(5));
    super::sidebar::show(renderer, &rows, 1, Some(2), look(stage, 200.0, 1.0, true));
    renderer.set_sidebar_card(
        Some(&full_card(TabStatus::Running)),
        stage.px(200.0),
        stage.px(90.0),
    );
    let typed = "cd crates/flux-";
    let bar_y = height - stage.px(70.0);
    renderer.set_input_bars(&[InputBar {
        origin: [stage.px(460.0), bar_y],
        width: width - stage.px(468.0),
        text: typed.into(),
        cursor: Some((0, typed.chars().count())),
        paint: painted(),
        suggestion: None,
    }]);
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &candidates(4),
        selected: 2,
        pane_x: stage.px(460.0),
        pane_w: width - stage.px(468.0),
        col: typed.chars().count() + INPUT_PREFIX_COLS,
        row_y: bar_y + renderer.cell_metrics().height,
        side: MenuSide::Above,
        count: None,
        band: (0.0, f32::MAX),
        detail: Some(&detail(
            "crates/flux-renderer/",
            &["Directory · 9 items"],
            Some("rwxr-xr-x"),
        )),
    });
    renderer.set_notice_area(stage.px(200.0), width - stage.px(200.0));
    renderer.set_notice("Close 2 tabs? Press again to confirm", NoticeTone::Warning);
    let history = HistoryPanel {
        x: stage.px(208.0),
        bottom: bar_y,
        width: stage.px(240.0),
        title: "History".into(),
        rows: history_rows(3),
        selected: Some(1),
        hints: key_hints(2),
    };
    renderer.set_history_panel(Some(&history));
}
