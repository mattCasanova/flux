//! The strip's layout on a plain screen with cells 10 by 20 pixels: a
//! strip 46 high, chips 36 high, each 39 pixels and its words wide,
//! 10 in from each end of the strip and 8 apart.

use super::*;

/// A strip `width` pixels wide at (100, 50), as high as a strip is.
fn layout(width: f32) -> Layout {
    Layout::new(Rect::new(100.0, 50.0, width, 46.0), 1.0, (10.0, 20.0), 13.0)
}

/// A folder of 10 cells whose last name is 4, a branch of 17, and
/// changes of 12: 139, 209 and 159 pixels, 523 with the gaps.
fn three() -> Vec<Wants> {
    [
        (ChipKind::Folder, "~/src/flux"),
        (ChipKind::Branch, "feat/footer-strip"),
        (ChipKind::Changes, "3 · +120 \u{2212}14"),
    ]
    .map(|(kind, text)| {
        Wants::of(&Chip {
            kind,
            text: text.into(),
            hovered: false,
        })
    })
    .to_vec()
}

/// The cells each chip keeps in a strip `width` wide.
fn cells(width: f32) -> Vec<Option<usize>> {
    let strip = layout(width);
    strip
        .places(&three())
        .iter()
        .map(|place| place.map(|place| place.cells))
        .collect()
}

#[test]
fn a_chip_asks_for_its_words_and_a_folder_keeps_its_last_name() {
    let wants = three();
    assert_eq!(
        wants
            .iter()
            .map(|want| (want.cells, want.least))
            .collect::<Vec<_>>(),
        [(10, 5), (17, 17), (12, 12)]
    );
}

#[test]
fn chips_that_fit_are_whole_left_to_right() {
    let places = layout(543.0).places(&three());
    let rects: Vec<Rect> = places.iter().flatten().map(|place| place.rect).collect();
    assert_eq!(
        rects,
        [
            Rect::new(110.0, 55.0, 139.0, 36.0),
            Rect::new(257.0, 55.0, 209.0, 36.0),
            Rect::new(474.0, 55.0, 159.0, 36.0),
        ],
        "the last ends 10 short of the strip's end, 643"
    );
    assert_eq!(cells(543.0), [Some(10), Some(17), Some(12)]);
}

#[test]
fn the_folder_gives_way_first_then_the_branch() {
    for (width, want, why) in [
        (
            542.0,
            [Some(9), Some(17), Some(12)],
            "a pixel short: a cell of the folder",
        ),
        (513.0, [Some(7), Some(17), Some(12)], "30 short"),
        (
            493.0,
            [Some(5), Some(17), Some(12)],
            "the folder down to its last name",
        ),
        (463.0, [Some(5), Some(14), Some(12)], "then the branch"),
        (
            363.0,
            [Some(5), Some(4), Some(12)],
            "the branch down to its fewest",
        ),
    ] {
        assert_eq!(cells(width), want, "{width}: {why}");
    }
}

#[test]
fn a_chip_left_off_gives_its_room_back() {
    assert_eq!(
        cells(362.0),
        [Some(10), None, Some(12)],
        "the branch is off, and the folder whole again in its room"
    );
    assert_eq!(
        cells(276.0),
        [Some(5), None, Some(12)],
        "the folder at its last name"
    );
    assert_eq!(cells(275.0), [Some(4), None, Some(12)], "then past it");
    assert_eq!(cells(265.0), [None, None, Some(12)], "then off");
    assert_eq!(
        cells(179.0),
        [None, None, Some(12)],
        "the changes alone, whole"
    );
    assert_eq!(
        cells(178.0),
        [Some(10), None, None],
        "the changes are never cut: with no room for them, the folder has it"
    );
    assert_eq!(cells(20.0), [None, None, None], "room for none");
}

#[test]
fn a_strip_too_short_for_the_words_has_no_chips() {
    let short = |height: f32| {
        Layout::new(Rect::new(0.0, 0.0, 600.0, height), 1.0, (10.0, 20.0), 13.0)
            .places(&three())
            .iter()
            .flatten()
            .count()
    };
    assert_eq!(short(20.0), 3, "a chip as high as a line");
    assert_eq!(short(19.5), 0, "less");
}

/// At every width, every chip kept lies inside the strip, after the
/// one before it, and a changes chip is whole.
#[test]
fn every_chip_is_inside_the_strip_at_every_width() {
    let wants = three();
    for width in 0..700u16 {
        let strip = layout(f32::from(width));
        let mut end = strip.rect.x;
        for (want, place) in wants.iter().zip(strip.places(&wants)) {
            let Some(ChipPlace { rect, cells }) = place else {
                continue;
            };
            assert!(rect.x >= end, "{width}: {want:?} starts after the last");
            end = rect.x + rect.width;
            assert!(
                end <= strip.rect.x + strip.rect.width,
                "{width}: {want:?} ends inside"
            );
            assert!(
                rect.y >= strip.rect.y && rect.y + rect.height <= strip.rect.y + strip.rect.height
            );
            if want.kind == ChipKind::Changes {
                assert_eq!(cells, want.cells, "{width}: the changes whole");
            }
        }
    }
}
