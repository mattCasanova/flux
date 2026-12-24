use crate::ruled::{Block, Eighths};

// The first block element, `▀`. The 32 from it (U+2580 to U+259F)
// are drawn by rule, and no character before it is: a letter is
// told from them by this one number.
pub(crate) const FIRST_BLOCK: u32 = 0x2580;
// How many equal pieces a cell is cut into, across and down: every
// block element is a rect of them.
pub(crate) const BLOCK_PIECES: u32 = 8;
// How much of the text's color a shade is: the rest is what is
// behind its cell.
const LIGHT_SHADE: f32 = 0.25;
const MEDIUM_SHADE: f32 = 0.5;
const DARK_SHADE: f32 = 0.75;
const WHOLE: Eighths = [0, 8, 0, 8];
const UPPER_HALF: Eighths = [0, 8, 0, 4];
const LEFT_HALF: Eighths = [0, 4, 0, 8];
const RIGHT_HALF: Eighths = [4, 8, 0, 8];
const UPPER_LEFT: Eighths = [0, 4, 0, 4];
const UPPER_RIGHT: Eighths = [4, 8, 0, 4];
const LOWER_LEFT: Eighths = [0, 4, 4, 8];
const LOWER_RIGHT: Eighths = [4, 8, 4, 8];
// The old Flux's: every block element in order from `▀`, each the
// rects it fills.
pub(crate) const BLOCKS: [Block; 32] = [
    Block::ink(&[UPPER_HALF]),              // ▀
    Block::ink(&[[0, 8, 7, 8]]),            // ▁
    Block::ink(&[[0, 8, 6, 8]]),            // ▂
    Block::ink(&[[0, 8, 5, 8]]),            // ▃
    Block::ink(&[[0, 8, 4, 8]]),            // ▄
    Block::ink(&[[0, 8, 3, 8]]),            // ▅
    Block::ink(&[[0, 8, 2, 8]]),            // ▆
    Block::ink(&[[0, 8, 1, 8]]),            // ▇
    Block::ink(&[WHOLE]),                   // █
    Block::ink(&[[0, 7, 0, 8]]),            // ▉
    Block::ink(&[[0, 6, 0, 8]]),            // ▊
    Block::ink(&[[0, 5, 0, 8]]),            // ▋
    Block::ink(&[LEFT_HALF]),               // ▌
    Block::ink(&[[0, 3, 0, 8]]),            // ▍
    Block::ink(&[[0, 2, 0, 8]]),            // ▎
    Block::ink(&[[0, 1, 0, 8]]),            // ▏
    Block::ink(&[RIGHT_HALF]),              // ▐
    Block::shade(&[WHOLE], LIGHT_SHADE),    // ░
    Block::shade(&[WHOLE], MEDIUM_SHADE),   // ▒
    Block::shade(&[WHOLE], DARK_SHADE),     // ▓
    Block::ink(&[[0, 8, 0, 1]]),            // ▔
    Block::ink(&[[7, 8, 0, 8]]),            // ▕
    Block::ink(&[LOWER_LEFT]),              // ▖
    Block::ink(&[LOWER_RIGHT]),             // ▗
    Block::ink(&[UPPER_LEFT]),              // ▘
    Block::ink(&[LEFT_HALF, LOWER_RIGHT]),  // ▙
    Block::ink(&[UPPER_LEFT, LOWER_RIGHT]), // ▚
    Block::ink(&[UPPER_HALF, LOWER_LEFT]),  // ▛
    Block::ink(&[UPPER_HALF, LOWER_RIGHT]), // ▜
    Block::ink(&[UPPER_RIGHT]),             // ▝
    Block::ink(&[UPPER_RIGHT, LOWER_LEFT]), // ▞
    Block::ink(&[RIGHT_HALF, LOWER_LEFT]),  // ▟
];
