use flux_renderer::Color;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub background: Color,
    pub sidebar: Color,
    pub icon: Color,
}
