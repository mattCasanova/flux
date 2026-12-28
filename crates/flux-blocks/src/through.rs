// How far through its column a view is, for whoever shows that as a bar.
// It is counted in lines and never in rows: nothing counts every row
// there is, and a place told so is as near as a bar a few points wide can
// show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Through {
    // Those above the line the view's top is in.
    pub above: usize,
    // As many as are above a view at rest: no fewer than `above`.
    pub at_rest: usize,
    pub lines: usize,
}
