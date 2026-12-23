// A line's box is this many times its font's size: the old Flux's.
// The rasterizer uses the same number, so a laid-out line and a drawn
// one stay the same height.
pub const LINE_SPACING: f32 = 1.3;

// A cell is whole pixels and a room is in points. A room of whole
// cells, turned from pixels to points as a window's size is, divides
// to a hair under the count: by up to a four-thousandth of a cell,
// for nearly half the counts where the cell is 13 pixels at a scale
// of 1.5. A room this small a share of a cell short of one more
// still holds it: at most a few hundredths of a pixel.
pub(crate) const FIT_SLACK: f32 = 0.001;
