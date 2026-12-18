//! Scenes of the card beside a sidebar entry.

use super::sidebar::{look, tabs};
use crate::stage::Camera;
use flux_renderer::{CardLine, CardTone, Icon, SidebarCard, SidebarList, TabStatus};

fn card_line(icon: Option<Icon>, text: &str, tone: CardTone, keep_end: bool) -> CardLine {
    CardLine {
        icon,
        text: text.into(),
        tone,
        keep_end,
    }
}

/// A card with every kind of line.
pub(super) fn full_card(status: TabStatus) -> SidebarCard {
    SidebarCard {
        state: Some((status, "Running for 2 minutes".into())),
        lines: vec![
            card_line(None, "cargo test --workspace", CardTone::Strong, false),
            card_line(Some(Icon::Folder), "~/src/flux", CardTone::Plain, true),
            card_line(Some(Icon::GitBranch), "chore/gates", CardTone::Plain, false),
            card_line(Some(Icon::Terminal), "zsh", CardTone::Dim, false),
        ],
    }
}

/// Lines too long for the widest card: one cut at its end, one at
/// its start.
fn long_card() -> SidebarCard {
    let long = "/Users/someone/src/a/very/deep/tree/of/folders/that/goes/on/and/on/to/the/end";
    SidebarCard {
        state: Some((
            TabStatus::Failed,
            "Failed with a very long explanation of what went wrong and where it did".into(),
        )),
        lines: vec![
            card_line(Some(Icon::Folder), long, CardTone::Plain, true),
            card_line(Some(Icon::Folder), long, CardTone::Plain, false),
            card_line(None, long, CardTone::Dim, true),
            card_line(None, "short", CardTone::Strong, true),
        ],
    }
}

/// Each card with where it is asked for: its left and top in points.
pub(super) fn card_cases() -> Vec<(&'static str, SidebarCard, f32, f32)> {
    let plain = SidebarCard {
        state: None,
        lines: vec![
            card_line(None, "notes", CardTone::Strong, false),
            card_line(None, "~/Documents/notes", CardTone::Plain, true),
        ],
    };
    let chip_only = SidebarCard {
        state: Some((TabStatus::Waiting, "Waiting for you".into())),
        lines: Vec::new(),
    };
    let mut cases = vec![
        ("card-full", full_card(TabStatus::Running), 240.0, 60.0),
        ("card-no-chip", plain.clone(), 240.0, 60.0),
        ("card-chip-only", chip_only, 240.0, 60.0),
        ("card-long", long_card(), 240.0, 60.0),
        ("card-idle-chip", full_card(TabStatus::Idle), 240.0, 60.0),
        (
            "card-at-the-bottom",
            full_card(TabStatus::Bell),
            240.0,
            5000.0,
        ),
        ("card-above-the-top", plain, 240.0, -50.0),
        ("card-little-room", long_card(), 440.0, 60.0),
        ("card-no-room", full_card(TabStatus::Running), 560.0, 60.0),
        ("card-nothing-to-say", SidebarCard::default(), 240.0, 60.0),
    ];
    for (name, status) in [
        ("card-finished", TabStatus::Finished),
        ("card-needs-you", TabStatus::NeedsYou),
    ] {
        cases.push((name, full_card(status), 96.5, 120.5));
    }
    cases
}

pub(crate) fn card_scenes(camera: &mut Camera) {
    for (name, card, left, top) in card_cases() {
        camera.shot(name, |renderer, stage| {
            let rows = SidebarList::of_tabs(tabs(3));
            super::sidebar::show(renderer, &rows, 0, Some(1), look(stage, left, 1.0, false));
            renderer.set_sidebar_card(Some(&card), stage.px(left), stage.px(top));
        });
    }
}
