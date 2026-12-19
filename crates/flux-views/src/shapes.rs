use flux_renderer::{Color, DrawList, Rect};

// Four sides that never overlap, so a half-clear color stays even.
pub(crate) fn outline(list: &mut DrawList, rect: Rect, stroke: f32, color: Color) {
    let Rect {
        x,
        y,
        width,
        height,
    } = rect;
    let side = height - 2.0 * stroke;
    list.rect(Rect::new(x, y, width, stroke), color);
    list.rect(Rect::new(x, y + height - stroke, width, stroke), color);
    list.rect(Rect::new(x, y + stroke, stroke, side), color);
    list.rect(
        Rect::new(x + width - stroke, y + stroke, stroke, side),
        color,
    );
}

#[cfg(test)]
mod tests {
    use flux_renderer::{Color, DrawList, Rect};

    use super::outline;

    #[test]
    fn an_outline_is_four_sides_inside_the_rect() {
        let mut list = DrawList::new();
        outline(
            &mut list,
            Rect::new(10.0, 20.0, 30.0, 40.0),
            2.0,
            Color::WHITE,
        );
        let sides: Vec<Rect> = list.rects().map(|(rect, _)| rect).collect();
        assert_eq!(
            sides,
            [
                Rect::new(10.0, 20.0, 30.0, 2.0),
                Rect::new(10.0, 58.0, 30.0, 2.0),
                Rect::new(10.0, 22.0, 2.0, 36.0),
                Rect::new(38.0, 22.0, 2.0, 36.0),
            ]
        );
    }
}
