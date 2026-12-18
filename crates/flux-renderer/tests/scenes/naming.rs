//! Scenes of a name being typed in a row of the sidebar: in a tab's
//! row and in the open group's, with the text cursor at the end and
//! inside, with nothing typed yet, with more than the field holds,
//! and in a panel narrower than the field.

use super::groups::{TWO, groups};
use super::sidebar::{look, tabs};
use crate::stage::{Camera, Stage};
use flux_renderer::{NameField, Renderer, SidebarList};

/// Three tabs, the first in front, its name being typed: `text`, the
/// cursor after `caret` characters. The panel `width` points wide.
/// (The second is the settings page, which has no name to give.)
fn naming_a_tab(renderer: &mut Renderer, stage: Stage, (text, caret): (&str, usize), width: f32) {
    let list = SidebarList {
        name_field: Some(NameField {
            row: 0,
            text: text.into(),
            caret,
        }),
        ..SidebarList::of_tabs(tabs(3))
    };
    super::sidebar::show(renderer, &list, 0, None, look(stage, width, 1.0, false));
}

pub(crate) fn naming_scenes(camera: &mut Camera) {
    camera.shot("sidebar-naming-tab", |renderer, stage| {
        naming_a_tab(renderer, stage, ("api server", 10), 240.0);
    });
    camera.shot("sidebar-naming-caret-inside", |renderer, stage| {
        naming_a_tab(renderer, stage, ("api server", 3), 240.0);
    });
    camera.shot("sidebar-naming-empty", |renderer, stage| {
        naming_a_tab(renderer, stage, ("", 0), 240.0);
    });
    // The start goes out of view; the end, where the cursor is, stays.
    camera.shot("sidebar-naming-long", |renderer, stage| {
        let long = "the api server and the workers that feed it";
        naming_a_tab(renderer, stage, (long, long.chars().count()), 240.0);
    });
    // The open group's row: its folder and mark stay.
    camera.shot("sidebar-naming-group", |renderer, stage| {
        let list = SidebarList {
            name_field: Some(NameField {
                row: 0,
                text: "flux".into(),
                caret: 4,
            }),
            ..groups(&TWO, 0)
        };
        super::sidebar::show(renderer, &list, 1, None, look(stage, 240.0, 1.0, false));
    });
    // A panel narrower than the field: it reaches out over the panes.
    camera.shot("sidebar-naming-narrow", |renderer, stage| {
        naming_a_tab(renderer, stage, ("web", 3), 110.0);
    });
}
