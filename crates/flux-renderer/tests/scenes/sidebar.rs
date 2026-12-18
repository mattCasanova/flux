//! Scenes of the sidebar: full, as a rail, and with its working bars.

use crate::stage::{Camera, Stage};
use flux_renderer::{Icon, Renderer, SidebarEntry, SidebarList, SidebarLook, Sweep, TabStatus};
use flux_types::{Scene, SidebarStrip};

const STATUSES: [TabStatus; 7] = [
    TabStatus::Idle,
    TabStatus::Running,
    TabStatus::Waiting,
    TabStatus::Finished,
    TabStatus::Failed,
    TabStatus::Bell,
    TabStatus::NeedsYou,
];

const TAB_TITLES: [(&str, &str, &str); 5] = [
    ("flux", "master · ~/src/flux", "⌘1"),
    ("pr-pilates", "feat/checkout · ~/src/sites", "⌘2"),
    ("~", "", "⌘3"),
    (
        "a-tab-with-a-title-much-too-long-for-any-panel-to-hold",
        "a second line that is also far too long to be shown whole in the panel",
        "",
    ),
    ("api", "claude · main", "⌘10"),
];

const TAB_ICONS: [Icon; 3] = [Icon::SquareTerminal, Icon::Settings, Icon::Terminal];

/// `count` tabs: every status, title length and icon in turn.
pub(super) fn tabs(count: usize) -> Vec<SidebarEntry> {
    (0..count)
        .map(|at| {
            let (title, subtitle, hint) = TAB_TITLES[at % TAB_TITLES.len()];
            SidebarEntry {
                title: title.into(),
                subtitle: subtitle.into(),
                status: STATUSES[at % STATUSES.len()],
                icon: TAB_ICONS[at % TAB_ICONS.len()],
                hint: hint.into(),
                sweep: None,
            }
        })
        .collect()
}

/// A panel `width` points wide under the titlebar.
pub(super) fn look(stage: Stage, width: f32, labels: f32, floating: bool) -> SidebarLook {
    SidebarLook {
        width: stage.px(width),
        top: stage.top(),
        labels,
        floating,
        plus_lit: false,
    }
}

/// Draw `list` as the scene's sidebar. No footer comes with it.
pub(crate) fn show(
    renderer: &mut Renderer,
    list: &SidebarList,
    focused: usize,
    hovered: Option<usize>,
    look: SidebarLook,
) {
    renderer.draw(&Scene {
        sidebar: Some(SidebarStrip {
            list: list.clone(),
            focused,
            hovered,
            look,
        }),
        ..Scene::default()
    });
}

pub(super) struct SidebarCase {
    pub(super) name: &'static str,
    pub(super) count: usize,
    pub(super) focused: usize,
    pub(super) hovered: Option<usize>,
    /// The panel's width in points, how far its words show, and
    /// whether it lies over the panes.
    pub(super) look: (f32, f32, bool),
}

pub(super) const SIDEBAR_CASES: [SidebarCase; 12] = [
    SidebarCase {
        name: "sidebar-empty",
        count: 0,
        focused: 0,
        hovered: None,
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-one",
        count: 1,
        focused: 0,
        hovered: None,
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-statuses",
        count: 7,
        focused: 2,
        hovered: None,
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-hovered",
        count: 7,
        focused: 2,
        hovered: Some(4),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-hovered-focused",
        count: 7,
        focused: 1,
        hovered: Some(1),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-hovered-long",
        count: 7,
        focused: 0,
        hovered: Some(3),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-no-focus",
        count: 7,
        focused: 99,
        hovered: None,
        look: (320.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-more-than-fit",
        count: 40,
        focused: 3,
        hovered: Some(5),
        look: (240.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-narrow",
        count: 7,
        focused: 1,
        hovered: Some(1),
        look: (96.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-too-narrow",
        count: 7,
        focused: 1,
        hovered: Some(2),
        look: (30.0, 1.0, false),
    },
    SidebarCase {
        name: "sidebar-half-open",
        count: 7,
        focused: 1,
        hovered: Some(3),
        look: (150.0, 0.5, true),
    },
    SidebarCase {
        name: "sidebar-floating",
        count: 7,
        focused: 1,
        hovered: Some(3),
        look: (240.0, 1.0, true),
    },
];

pub(crate) fn sidebar_scenes(camera: &mut Camera) {
    for case in SIDEBAR_CASES {
        camera.shot(case.name, |renderer, stage| {
            let (width, labels, floating) = case.look;
            show(
                renderer,
                &SidebarList::of_tabs(tabs(case.count)),
                case.focused,
                case.hovered,
                look(stage, width, labels, floating),
            );
        });
    }
}

/// The plus lit, as under the pointer or with its menu open: on the
/// full panel and on the rail.
pub(crate) fn sidebar_plus_scenes(camera: &mut Camera) {
    camera.shot("sidebar-plus-lit", |renderer, stage| {
        let lit = SidebarLook {
            plus_lit: true,
            ..look(stage, 240.0, 1.0, false)
        };
        show(renderer, &SidebarList::of_tabs(tabs(7)), 2, None, lit);
    });
    camera.shot("sidebar-rail-plus-lit", |renderer, stage| {
        let rail = SidebarLook {
            width: renderer.sidebar_rail_width(),
            plus_lit: true,
            ..look(stage, 0.0, 0.0, false)
        };
        show(renderer, &SidebarList::of_tabs(tabs(7)), 1, None, rail);
    });
}

/// The panel as a rail, and at the two widths either side of where
/// its words start to show.
pub(crate) fn sidebar_rail_scenes(camera: &mut Camera) {
    for (name, labels, floating) in [
        ("sidebar-rail", 0.0, false),
        ("sidebar-rail-words-hidden", 0.04, true),
        ("sidebar-rail-words-faint", 0.06, true),
    ] {
        camera.shot(name, |renderer, stage| {
            let rail = SidebarLook {
                width: renderer.sidebar_rail_width(),
                top: stage.top(),
                labels,
                floating,
                plus_lit: false,
            };
            show(renderer, &SidebarList::of_tabs(tabs(7)), 1, Some(2), rail);
        });
    }
}

const SWEEPS: [Sweep; 9] = [
    Sweep::Filled(0.0),
    Sweep::Filled(0.33),
    Sweep::Filled(1.0),
    Sweep::Filled(7.0),
    Sweep::Sliding(0.0),
    Sweep::Sliding(0.1),
    Sweep::Sliding(0.5),
    Sweep::Sliding(0.9),
    Sweep::Sliding(1.0),
];

/// The working bar in each of its kinds, in a full panel and one too
/// narrow to have a track.
pub(crate) fn sidebar_sweep_scenes(camera: &mut Camera) {
    for (name, width) in [
        ("sidebar-bars", 240.0),
        ("sidebar-bars-wide", 400.0),
        ("sidebar-bars-no-track", 30.0),
    ] {
        camera.shot(name, |renderer, stage| {
            let mut entries = tabs(SWEEPS.len());
            for (entry, sweep) in entries.iter_mut().zip(SWEEPS) {
                entry.sweep = Some(sweep);
            }
            let rows = SidebarList::of_tabs(entries);
            show(renderer, &rows, 4, Some(1), look(stage, width, 1.0, false));
        });
    }
}
