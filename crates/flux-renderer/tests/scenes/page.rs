//! Scenes of a settings page and each of its controls.

use crate::stage::{Camera, Stage};
use flux_renderer::{Control, PageHit, PageRow, PageView, RowPart};
use flux_types::{Color, Rect};

fn page_row(label: &str, detail: &str, control: Control) -> PageRow {
    PageRow {
        label: label.into(),
        detail: detail.into(),
        control,
    }
}

/// A row for each kind of control, in each of its states.
pub(super) fn control_rows() -> Vec<PageRow> {
    let text = |value: &str, editing| Control::Text {
        value: value.into(),
        editing,
    };
    let swatch = |hex: &str, editing| Control::Swatch {
        color: Color::new(0.48, 0.64, 0.97, 0.4),
        hex: hex.into(),
        editing,
    };
    vec![
        page_row(
            "Theme",
            "Colors for the whole window",
            Control::Choice("Tokyo Night".into()),
        ),
        page_row("Text size", "In points", Control::Stepper("14".into())),
        page_row("Font", "Any monospace font", text("JetBrains Mono", false)),
        page_row(
            "Font, being typed",
            "",
            text("A name far too long for its field to show", true),
        ),
        page_row(
            "Restore tabs",
            "Reopen tabs and splits on launch",
            Control::Toggle(true),
        ),
        page_row("Show sidebar", "", Control::Toggle(false)),
        page_row(
            "Accent",
            "Focused tab, prompt, headings",
            swatch("#7aa2f7", false),
        ),
        page_row("Accent, being typed", "", swatch("#7aa", true)),
        page_row(
            "Settings file",
            "Everything here is saved to it",
            Control::Button("Open".into()),
        ),
        page_row("Version", "Nothing to change on this row", Control::None),
        page_row(
            "A label much too long for the room its row has beside the control",
            "And under it a line of explanation that is longer still and is cut as well",
            Control::Choice("A choice with a very long name, cut at the field's width".into()),
        ),
    ]
}

pub(super) fn page(rows: Vec<PageRow>, focus: Option<usize>, first_row: usize) -> PageView {
    PageView {
        sections: [
            "Appearance",
            "Theme and colors",
            "Sidebar",
            "Session",
            "Keys",
        ]
        .map(String::from)
        .to_vec(),
        section: 1,
        heading: "Theme and colors".into(),
        rows,
        focus,
        footer: "~/.config/flux/config.toml".into(),
        first_row,
    }
}

/// The page's area: the window under the titlebar, right of a
/// sidebar `left` points wide.
pub(super) fn page_area(stage: Stage, left: f32) -> Rect {
    let (width, height) = stage.window();
    Rect::new(
        stage.px(left),
        stage.top(),
        width - stage.px(left),
        height - stage.top(),
    )
}

pub(crate) fn page_scenes(camera: &mut Camera) {
    let mut crowded = page(control_rows(), None, 0);
    crowded.sections = (0..40).map(|at| format!("Section {at}")).collect();
    crowded.section = 39;
    crowded.footer = String::new();
    crowded.heading =
        "A heading that is far too long for the page it stands at the top of".repeat(2);
    for (name, view, left) in [
        ("page-top", page(control_rows(), Some(1), 0), 0.0),
        ("page-scrolled", page(control_rows(), Some(4), 3), 0.0),
        (
            "page-scrolled-to-the-end",
            page(control_rows(), None, 9),
            0.0,
        ),
        (
            "page-scrolled-past-the-end",
            page(control_rows(), Some(0), 30),
            0.0,
        ),
        ("page-no-rows", page(Vec::new(), None, 0), 0.0),
        (
            "page-beside-a-sidebar",
            page(control_rows(), Some(0), 0),
            240.5,
        ),
        ("page-narrow", page(control_rows(), Some(2), 1), 520.0),
        ("page-crowded", crowded, 0.0),
    ] {
        camera.shot(name, |renderer, stage| {
            renderer.show_page(Some(&view), page_area(stage, left), None);
        });
    }
    camera.shot("page-taken-down", |renderer, stage| {
        renderer.show_page(
            Some(&page(control_rows(), None, 0)),
            page_area(stage, 0.0),
            None,
        );
        renderer.show_page(None, page_area(stage, 0.0), None);
    });
}

/// The page with the pointer on each thing that marks it.
pub(crate) fn control_scenes(camera: &mut Camera) {
    for (name, hover) in [
        ("page-hover-section", PageHit::Section(3)),
        ("page-hover-chosen-section", PageHit::Section(1)),
        ("page-hover-row", PageHit::Row(4, RowPart::Body)),
        ("page-hover-focused-row", PageHit::Row(2, RowPart::Body)),
        ("page-hover-choice", PageHit::Row(0, RowPart::Control)),
        ("page-hover-less", PageHit::Row(1, RowPart::Less)),
        ("page-hover-more", PageHit::Row(1, RowPart::More)),
        ("page-hover-field", PageHit::Row(2, RowPart::Control)),
        (
            "page-hover-field-being-typed",
            PageHit::Row(3, RowPart::Control),
        ),
        ("page-hover-toggle", PageHit::Row(5, RowPart::Control)),
        ("page-hover-swatch", PageHit::Row(6, RowPart::Control)),
        ("page-hover-page", PageHit::Page),
    ] {
        camera.shot(name, |renderer, stage| {
            let view = page(control_rows(), Some(2), 0);
            renderer.show_page(Some(&view), page_area(stage, 0.0), Some(hover));
        });
    }
    camera.shot("page-hover-button", |renderer, stage| {
        let view = page(control_rows(), None, 5);
        let hover = PageHit::Row(8, RowPart::Control);
        renderer.show_page(Some(&view), page_area(stage, 0.0), Some(hover));
    });
}

/// A stepper as it stands, and with its number being typed over:
/// all of it selected, part typed, the longest number a setting
/// holds, more than fits, and nothing.
pub(crate) fn stepper_typing_scenes(camera: &mut Camera) {
    let typing = |value: &str, selected| Control::StepperTyping {
        value: value.into(),
        selected,
    };
    let rows = vec![
        page_row(
            "Line height",
            "As it stands",
            Control::Stepper("1.2".into()),
        ),
        page_row("Line height", "Opened: all selected", typing("1.2", true)),
        page_row("Line height", "Typed over", typing("1.05", false)),
        page_row("Scrollback", "The longest", typing("10000000", false)),
        page_row(
            "Scrollback",
            "The longest, as it stands",
            Control::Stepper("10000000".into()),
        ),
        page_row(
            "Text size",
            "More than fits",
            typing("12345678901234", false),
        ),
        page_row("Padding", "Rubbed out", typing("", false)),
    ];
    camera.shot("page-stepper-being-typed", |renderer, stage| {
        let view = page(rows, Some(1), 0);
        let hover = PageHit::Row(0, RowPart::Control);
        renderer.show_page(Some(&view), page_area(stage, 0.0), Some(hover));
    });
}
