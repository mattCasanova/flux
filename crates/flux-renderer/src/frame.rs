use std::io;
use std::path::Path;

use crate::error::RenderError;
use crate::png;
use flux_math::num::usize_from_u32;

// Four bytes a pixel, red first, row 0 at the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Frame {
    pub(crate) fn new(width: u32, height: u32, rgba: Vec<u8>) -> Result<Self, RenderError> {
        let expected = usize_from_u32(width) * usize_from_u32(height) * 4;
        if rgba.len() != expected {
            return Err(RenderError::Readback(
                format!(
                    "a {width}x{height} frame came back as {} bytes, not {expected}",
                    rgba.len()
                )
                .into(),
            ));
        }
        Ok(Self {
            width,
            height,
            rgba,
        })
    }

    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = usize_from_u32(y) * usize_from_u32(self.width) + usize_from_u32(x);
        self.rgba.as_chunks::<4>().0.get(at).copied()
    }

    pub fn to_png(&self) -> io::Result<Vec<u8>> {
        png::encode(self.width, self.height, &self.rgba)
    }

    // Encoded first, so a frame that cannot be a PNG leaves no file.
    pub fn write_png(&self, path: &Path) -> io::Result<()> {
        let png = self.to_png()?;
        std::fs::write(path, png)
    }
}

#[cfg(test)]
mod tests {
    use super::Frame;

    #[test]
    fn pixels_are_read_row_by_row_from_the_top_left() {
        let frame = Frame::new(2, 2, (0_u8..16).collect()).expect("16 bytes is 2x2");
        assert_eq!(frame.pixel(0, 0), Some([0, 1, 2, 3]));
        assert_eq!(frame.pixel(1, 0), Some([4, 5, 6, 7]));
        assert_eq!(frame.pixel(0, 1), Some([8, 9, 10, 11]));
    }

    #[test]
    fn a_pixel_outside_the_frame_is_none() {
        let frame = Frame::new(2, 2, vec![9; 16]).expect("16 bytes is 2x2");
        assert_eq!(frame.pixel(2, 0), None);
        assert_eq!(frame.pixel(0, 2), None);
    }

    #[test]
    fn pixels_that_do_not_fill_the_frame_are_refused() {
        let refused = Frame::new(1, 1, vec![0; 3]).expect_err("3 bytes is not 1x1");
        assert_eq!(
            refused.to_string(),
            "the frame could not be read back from the GPU"
        );
    }
}
