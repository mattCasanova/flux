use flux_renderer::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub background: Color,
    pub sidebar: Color,
    pub icon: Color,
    pub tab: Color,
    pub tab_text: Color,
}

#[cfg(test)]
pub(crate) mod tests {
    use flux_renderer::Color;

    use super::Theme;

    // Every color apart, so a test can tell what drew a pixel.
    pub(crate) const THEME: Theme = Theme {
        background: Color::new(0.1, 0.1, 0.1, 1.0),
        sidebar: Color::new(0.2, 0.2, 0.2, 1.0),
        icon: Color::new(0.9, 0.9, 0.9, 1.0),
        tab: Color::new(0.3, 0.3, 0.3, 1.0),
        tab_text: Color::new(0.5, 0.6, 1.0, 1.0),
    };
}
