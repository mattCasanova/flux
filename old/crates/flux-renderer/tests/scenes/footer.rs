//! Scenes of the footer strip along the window's foot: all three
//! chips, the folder alone, a long folder and branch in a narrow
//! strip, the changes chip hovered, a detached head, and a strip too
//! narrow for any chip.

use crate::stage::{Camera, Stage};
use flux_renderer::{Chip, ChipKind, FooterLook, FooterView, Renderer};
use flux_types::{FooterStrip, Rect, ResolvedTheme, Scene};

/// The look the app gives the strip in the default theme.
fn look() -> FooterLook {
    let theme = ResolvedTheme::default();
    FooterLook {
        folder: theme.ansi[4],
        branch: theme.foreground,
        count: theme.ansi[5],
        added: theme.ansi[2],
        removed: theme.ansi[1],
    }
}

/// A chip of `kind` saying `text`, not hovered.
fn chip(kind: ChipKind, text: &str) -> Chip {
    Chip {
        kind,
        text: text.into(),
        hovered: false,
    }
}

/// The three chips: a folder, a branch and the changes.
fn three(branch: &str) -> FooterView {
    FooterView {
        chips: vec![
            chip(ChipKind::Folder, "~/src/flux"),
            chip(ChipKind::Branch, branch),
            chip(ChipKind::Changes, "3 · +120 \u{2212}14"),
        ],
    }
}

/// Draw `view` along the window's foot, `share` of the window wide.
fn show(renderer: &mut Renderer, stage: Stage, view: &FooterView, share: f32) {
    let (width, height) = stage.window();
    let tall = renderer.footer_height();
    let rect = Rect::new(0.0, height - tall, (width * share).floor(), tall);
    renderer.draw(&Scene {
        footer: Some(FooterStrip {
            view: view.clone(),
            at: rect,
            look: look(),
        }),
        ..Scene::default()
    });
}

/// A scene: its name, the view, and the share of the window it has.
type Case = (&'static str, fn() -> FooterView, f32);

pub(crate) fn footer_scenes(camera: &mut Camera) {
    let cases: [Case; 6] = [
        ("footer-three", || three("main"), 1.0),
        (
            "footer-folder-alone",
            || FooterView {
                chips: vec![chip(ChipKind::Folder, "~/src/flux")],
            },
            1.0,
        ),
        (
            "footer-long-narrow",
            || FooterView {
                chips: vec![
                    chip(
                        ChipKind::Folder,
                        "~/src/far/down/a/folder/of/many/names/flux",
                    ),
                    chip(ChipKind::Branch, "feat/a-branch-with-a-very-long-name"),
                    chip(ChipKind::Changes, "12 · +1024 \u{2212}318"),
                ],
            },
            0.4,
        ),
        (
            "footer-changes-hovered",
            || {
                let mut view = three("main");
                if let Some(changes) = view.chips.last_mut() {
                    changes.hovered = true;
                }
                view
            },
            1.0,
        ),
        ("footer-detached", || three("1a2b3c4 (detached)"), 1.0),
        ("footer-no-room-for-chips", || three("main"), 0.03),
    ];
    for (name, made, share) in cases {
        camera.shot(name, |renderer, stage| {
            show(renderer, stage, &made(), share);
        });
    }
}
