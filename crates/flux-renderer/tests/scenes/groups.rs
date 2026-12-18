//! Scenes of the sidebar with groups: the open group boxed with its
//! tabs, closed groups a row each, their marks, a name too long to
//! hold, a narrow panel, the rail, and the settings row outside the
//! box.

use super::sidebar::{look, tabs};
use crate::stage::{Camera, Stage};
use flux_renderer::{GroupRow, Icon, SidebarList, SidebarLook, SidebarRow, TabStatus};

/// A group's row.
fn group(name: &str, count: usize, mark: TabStatus, hint: &str) -> SidebarRow {
    SidebarRow::Group(GroupRow {
        name: name.into(),
        count,
        mark,
        hint: hint.into(),
    })
}

/// `groups` in turn, as (name, mark, its tabs). The group at `open`
/// heads the box, with its tabs under it; each other group is its row
/// alone. Each group's key is its place.
pub(super) fn groups(rows: &[(&str, TabStatus, usize)], open: usize) -> SidebarList {
    let mut list = SidebarList::of_tabs(Vec::new());
    for (at, (name, mark, count)) in rows.iter().enumerate() {
        let hint = format!("⇧⌘{}", at + 1);
        list.rows.push(group(name, *count, *mark, &hint));
        if at == open {
            let start = list.rows.len() - 1;
            list.rows.extend(group_tabs(*count));
            list.open_box = Some(start..list.rows.len());
        }
    }
    list
}

/// `count` tabs of a group: the sidebar scenes' tabs, each with a
/// terminal's icon. A page is never in a group, and the settings
/// page's gear in the box would show one there.
fn group_tabs(count: usize) -> impl Iterator<Item = SidebarRow> {
    tabs(count).into_iter().map(|mut entry| {
        if matches!(entry.icon, Icon::Settings) {
            entry.icon = Icon::Terminal;
        }
        SidebarRow::Tab(entry)
    })
}

/// Two groups: flux, of three tabs, and sites, of two.
pub(super) const TWO: [(&str, TabStatus, usize); 2] = [
    ("flux", TabStatus::Running, 3),
    ("sites", TabStatus::Idle, 2),
];

/// The settings row: a tab's row, after the groups.
fn settings() -> SidebarRow {
    let mut entry = tabs(1).remove(0);
    entry.title = "Settings".into();
    entry.subtitle = String::new();
    entry.icon = Icon::Settings;
    entry.status = TabStatus::Idle;
    entry.hint = "⌘,".into();
    SidebarRow::Tab(entry)
}

/// The rail, as wide as its icons.
fn rail(renderer: &flux_renderer::Renderer, stage: Stage) -> SidebarLook {
    SidebarLook {
        width: renderer.sidebar_rail_width(),
        top: stage.top(),
        labels: 0.0,
        floating: false,
        plus_lit: false,
    }
}

pub(crate) fn group_scenes(camera: &mut Camera) {
    // The first open, a tab in it in front, the pointer on the second
    // group's row (no close button).
    camera.shot("sidebar-groups-first-open", |renderer, stage| {
        let list = groups(&TWO, 0);
        super::sidebar::show(renderer, &list, 2, Some(4), look(stage, 240.0, 1.0, false));
    });
    // The second open, the pointer on a tab in its box (its close
    // button inside the box).
    camera.shot("sidebar-groups-second-open", |renderer, stage| {
        let list = groups(&TWO, 1);
        super::sidebar::show(renderer, &list, 3, Some(2), look(stage, 240.0, 1.0, false));
    });
    camera.shot("sidebar-group-marks", |renderer, stage| {
        let list = groups(
            &[
                ("flux", TabStatus::Idle, 2),
                ("bells", TabStatus::Bell, 4),
                ("builds", TabStatus::Running, 3),
                ("asks", TabStatus::NeedsYou, 1),
            ],
            0,
        );
        super::sidebar::show(renderer, &list, 1, None, look(stage, 240.0, 1.0, false));
    });
    // Longer and longer names: all three parts, then the count gone,
    // then the key, then the name cut.
    camera.shot("sidebar-group-long-name", |renderer, stage| {
        let list = groups(
            &[
                ("api", TabStatus::Idle, 1),
                ("infrastructure", TabStatus::Idle, 12),
                ("infrastructure-and-deploys", TabStatus::Idle, 12),
                ("infrastructure-and-deploy-scr", TabStatus::Idle, 12),
                (
                    "a-group-with-a-name-much-too-long-for-any-panel",
                    TabStatus::Bell,
                    12,
                ),
            ],
            0,
        );
        super::sidebar::show(renderer, &list, 1, None, look(stage, 240.0, 1.0, false));
    });
    camera.shot("sidebar-groups-narrow", |renderer, stage| {
        let list = groups(&TWO, 0);
        super::sidebar::show(renderer, &list, 2, Some(4), look(stage, 110.0, 1.0, false));
    });
    camera.shot("sidebar-groups-rail", |renderer, stage| {
        let list = groups(&TWO, 0);
        super::sidebar::show(renderer, &list, 2, Some(4), rail(renderer, stage));
    });
    camera.shot("sidebar-group-one-named", |renderer, stage| {
        let list = groups(&[("flux", TabStatus::Finished, 3)], 0);
        super::sidebar::show(renderer, &list, 1, None, look(stage, 240.0, 1.0, false));
    });
    // The settings page in front: its row is a tab's, under the box.
    camera.shot("sidebar-groups-settings", |renderer, stage| {
        let mut list = groups(&TWO, 0);
        list.rows.push(settings());
        let front = list.rows.len() - 1;
        super::sidebar::show(renderer, &list, front, None, look(stage, 240.0, 1.0, false));
    });
}
