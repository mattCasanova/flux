mod blocks;
mod lines;

pub(crate) use self::blocks::{BLOCK_PIECES, BLOCKS, FIRST_BLOCK};
pub(crate) use self::lines::{FIRST_LINE, LIGHT_LINES_TO_A_CELL, LINES};

pub(crate) const POWER_PREFERENCE: wgpu::PowerPreference = wgpu::PowerPreference::HighPerformance;
pub(crate) const PRESENT_MODE: wgpu::PresentMode = wgpu::PresentMode::Fifo;
pub(crate) const MAX_FRAME_LATENCY: u32 = 2;
pub(crate) const DEVICE_LABEL: &str = "flux device";
// wgpu's leave to write a buffer where the GPU reads it (`gpu.rs`).
pub(crate) const WRITTEN_IN_PLACE: wgpu::Features = wgpu::Features::MAPPABLE_PRIMARY_BUFFERS;
pub(crate) const FRAME_LABEL: &str = "flux frame";
pub(crate) const CAPTURE_LABEL: &str = "flux capture";
// No window to match: RGBA in the order a PNG wants, and not sRGB, for
// the same reason as the window's format.
pub(crate) const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(crate) const QUADS_LABEL: &str = "flux quads";
pub(crate) const QUAD_VERTEX_ENTRY: &str = "vs_main";
pub(crate) const QUAD_FRAGMENT_ENTRY: &str = "fs_main";
// Rects the buffer holds before it first grows.
pub(crate) const MIN_QUADS: u64 = 64;
// Glyphs rasterized so far, on the GPU: 16 MB, four bytes a pixel.
pub(crate) const ATLAS_SIZE: u16 = 2048;
pub(crate) const ATLAS_LABEL: &str = "flux glyph atlas";
pub(crate) const BYTES_PER_PIXEL: u32 = 4;
// Clear pixels kept around each glyph, so sampling one never reads its
// neighbor.
pub(crate) const GLYPH_PADDING: i32 = 1;
// macOS's own interface font, as the font list names it.
pub(crate) const MAC_UI_FAMILY: &str = ".SF NS";
// The old Flux's: monospace families tried in this order when the one
// the settings name is not installed: the Mac's, then the three most
// Linux systems have one of, then two older ones.
pub(crate) const KNOWN_MONOSPACE: [&str; 6] = [
    "Menlo",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Monaco",
    "Courier New",
];
// The old Flux's: the letter whose advance is the cell's width. Every
// letter of a monospace font has the one advance.
pub(crate) const MEASURED_LETTER: &str = "M";
// How the name of a family the system keeps for itself begins.
pub(crate) const HIDDEN_FAMILY: char = '.';
// The size, in pixels, of the letter shaped to see whether a family has
// a weight of its own: any that a font is drawn at.
pub(crate) const PROBE_SIZE: f32 = 16.0;
// The old Flux's: a cell's width as a share of the text's size where
// no font gives an advance, about what monospace fonts have.
pub(crate) const FALLBACK_ADVANCE: f32 = 0.6;
// How many sizes of cell are kept measured. A frame asks of two, and
// a zoom or a second screen of another scale adds a third for a
// moment.
pub(crate) const CELLS_KEPT: usize = 4;
// How far above the letters' feet a line through the text is, as a
// share of the font's size: the middle of the small letters, which
// are about half the font's size tall and a little more.
pub(crate) const THROUGH_ABOVE_THE_BASELINE: f32 = 0.28;
// How tall a wavy line under text is from its crest's top to its
// trough's foot, in thicknesses of its line: the line's own, and one
// up and one down. Taller, and at one pixel to a point it would not
// fit under Menlo's letters; flatter, and it reads as a straight
// line there.
pub(crate) const WAVE_IN_LINES_TALL: f32 = 3.0;
// The most parts one character drawn by rule is made of: `╬`, two
// strokes on each of its four arms.
pub(crate) const MOST_RULED_PARTS: usize = 8;
