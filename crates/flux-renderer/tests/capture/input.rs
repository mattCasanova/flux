//! Input bars: their text painted as told, and drawn again at a new
//! font size.

use super::pixels::{WIDTH, bounds_of, has_ink, menlo, renderer};
use flux_renderer::{InputBar, Renderer};
use flux_types::{Color, Rect, ResolvedTheme, num};

/// The input bar draws each character in the color it is handed, on
/// the right line of a text of several, and only in the bar being
/// typed in.
#[test]
fn the_input_bar_paints_its_text_as_told() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let red = Color::new(1.0, 0.0, 0.0, 1.0);
    let cell = renderer.cell_metrics();
    let bar = |cursor| InputBar {
        origin: [0.0, 100.0],
        width: num::f32_from_u32(WIDTH),
        text: "MM\nMMMM".into(),
        cursor,
        // The second and third M of the second line.
        paint: vec![flux_renderer::InputPaint {
            start: 4,
            end: 6,
            color: Some(red),
            underline: false,
        }],
        suggestion: None,
    };
    renderer.set_input_bars(&[bar(Some((0, 0)))]);
    let frame = renderer.capture().unwrap();
    let (left, top, right, bottom) = bounds_of(&frame, red).expect("red text");
    let second_line = 100.0 + renderer.input_bar_measure().line_top(1);
    assert!(
        num::f32_from_u32(top) >= second_line
            && num::f32_from_u32(bottom) < second_line + cell.height,
        "on the second line: {top}..{bottom}"
    );
    assert!(
        num::f32_from_u32(left) >= 3.0 * cell.width
            && num::f32_from_u32(right) < 5.0 * cell.width + 1.0,
        "its second and third characters: {left}..{right}"
    );

    // A bar nobody is typing in is drawn dim, whatever paint it has.
    renderer.set_input_bars(&[bar(None)]);
    let frame = renderer.capture().unwrap();
    assert_eq!(bounds_of(&frame, red), None);
}

/// The text-size keys and monitor changes rebuild the glyph atlas in
/// place. Text drawn afterwards must come from the new atlas: right
/// size, real glyphs, and nothing where the smaller text stopped.
#[test]
fn text_is_redrawn_at_the_new_size_after_a_font_rebuild() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let theme = ResolvedTheme::default();
    let draw = |renderer: &mut Renderer| {
        renderer.set_input_bars(&[InputBar {
            origin: [0.0, 100.0],
            width: num::f32_from_u32(WIDTH),
            text: "MMMM".into(),
            cursor: None,
            paint: Vec::new(),
            suggestion: None,
        }]);
        renderer.capture().unwrap()
    };

    let small = renderer.cell_metrics();
    let before = draw(&mut renderer);
    // Prompt is 2 cells; the four Ms fill cells 2..6 of the bar's
    // line, under its top rule.
    let text_y = 100.0 + renderer.input_bar_measure().line_top(0);
    let typed = Rect::new(2.0 * small.width, text_y, 4.0 * small.width, small.height);
    assert!(has_ink(&before, typed, theme.background));

    renderer.rebuild_font(menlo(40.0)).unwrap();
    let big = renderer.cell_metrics();
    assert!(
        big.width > small.width * 1.8 && big.height > small.height * 1.8,
        "20px → 40px should about double the cell"
    );
    let after = draw(&mut renderer);
    let text_y = 100.0 + renderer.input_bar_measure().line_top(0);
    // The last M now sits well right of where the small text ended.
    let last = Rect::new(5.0 * big.width, text_y, big.width, big.height);
    assert!(has_ink(&after, last, theme.background));
    // And past the text there is nothing — no garbage quads from
    // regions that pointed into the old atlas.
    let past = Rect::new(
        7.0 * big.width,
        text_y + 2.0,
        num::f32_from_u32(WIDTH) - 8.0 * big.width,
        big.height - 4.0,
    );
    assert!(!has_ink(&after, past, theme.background));

    // Many rebuilds in a row (a held key) keep working.
    for size in [22.0, 24.0, 26.0, 28.0, 30.0, 20.0] {
        renderer.rebuild_font(menlo(size)).unwrap();
    }
    let back = renderer.cell_metrics();
    assert_eq!((back.width, back.height), (small.width, small.height));
    assert_eq!(draw(&mut renderer), before, "same size, same pixels");

    assert!(renderer.rebuild_font(menlo(0.0)).is_err());
    assert!(renderer.rebuild_font(menlo(f32::NAN)).is_err());
}
