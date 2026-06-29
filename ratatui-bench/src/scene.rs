//! RAINBOW PATTERN — Shared Scene Formula
//! =======================================
//! Canonical specification used by both ratatui-bench (this file) and
//! ink-bench/src/scene.ts. Both must produce bit-identical output for
//! the same (row, col, tick, width, height) inputs.
//!
//! hue(row, col, tick, width, height):
//!   = frac( (col / width) + (row / height) * ROW_WEIGHT + tick * SCROLL_SPEED )
//!   where frac(x) = x - floor(x)
//!
//! hsv_to_rgb(hue, saturation=1.0, value=1.0):
//!   Standard HSV→RGB with S=1, V=1 (pure saturated hues).
//!   h6 = hue * 6.0
//!   i  = floor(h6) mod 6
//!   f  = h6 - floor(h6)
//!   switch i:
//!     0: (1,   f,   0  )
//!     1: (1-f, 1,   0  )
//!     2: (0,   1,   f  )
//!     3: (0,   1-f, 1  )
//!     4: (f,   0,   1  )
//!     5: (1,   0,   1-f)
//!   RGB = (round(r*255), round(g*255), round(b*255))
//!
//! CONSTANTS:
//!   SCROLL_SPEED = 0.02  -- hue shift per tick
//!   ROW_WEIGHT   = 0.5   -- rows contribute 50% of columns' weight

const SCROLL_SPEED: f64 = 0.02;
const ROW_WEIGHT: f64 = 0.5;

pub fn rainbow_hue(row: usize, col: usize, tick: u64, width: usize, height: usize) -> f64 {
    let x = (col as f64 / width as f64)
        + (row as f64 / height as f64) * ROW_WEIGHT
        + tick as f64 * SCROLL_SPEED;
    x - x.floor()
}

pub fn hsv_to_rgb(hue: f64) -> (u8, u8, u8) {
    let h6 = hue * 6.0;
    let i = (h6.floor() as i32).rem_euclid(6);
    let f = h6 - h6.floor();

    let (r, g, b) = match i {
        0 => (1.0,     f,       0.0),
        1 => (1.0 - f, 1.0,     0.0),
        2 => (0.0,     1.0,     f),
        3 => (0.0,     1.0 - f, 1.0),
        4 => (f,       0.0,     1.0),
        5 => (1.0,     0.0,     1.0 - f),
        _ => (0.0,     0.0,     0.0),
    };

    (
        (r * 255.0).round() as u8,
        (g * 255.0).round() as u8,
        (b * 255.0).round() as u8,
    )
}

pub fn rainbow_cell_rgb(row: usize, col: usize, tick: u64, width: usize, height: usize) -> (u8, u8, u8) {
    hsv_to_rgb(rainbow_hue(row, col, tick, width, height))
}

/// MATRIX PATTERN — Shared Scene Formula
/// ======================================
/// Must produce bit-identical results to ink-bench/src/scene.ts.
///
/// Visual model: columns of half-width katakana + digits fall from top to
/// bottom. Characters flicker (change every tick) at every active position.
/// The head (leading cell) is white; the tail fades through green to black.
/// All rendering uses FOREGROUND color on a black background.
///
/// CHARACTER SET (66 glyphs, matches MATRIX_CHARS in scene.ts):
///   Half-width katakana ｦ-ﾝ (U+FF66-U+FF9D, 56 chars) + digits 0-9
///
/// CHARACTER at (row, col, tick):
///   idx = (row * 1013 + col * 997 + tick * 37) % 66
///   char = MATRIX_CHARS[idx]
///
/// COLUMN CLOCK:
///   active_length = height + fade_steps
///   dead_length   = max(0, round(active_length * (1 - fill_rate) / fill_rate))
///   cycle_length  = active_length + dead_length
///   phase_c       = (col * 2654435761) % cycle_length   ← Fibonacci hash, NOT linear
///   t_c           = (tick + phase_c) % cycle_length
///
/// CELL at (row, col):
///   if t_c >= active_length → dead (' ', 0, 0, 0)
///   step = t_c as i64 − row as i64
///   if step < 0 || step > fade_steps → dead
///   if step == 0 → head: char, fg (255, 255, 255)  white
///   else         → tail: char, fg (0, g, 0)  where
///                    g = max(20, round((fade_steps + 1 − step) / fade_steps * 245))
///
/// Returns (char, r, g, b) where (r,g,b)==(0,0,0) signals a dead cell.
/// Clamping: fill_rate → [0.01, 1.0], fade_steps → min 1

// Half-width katakana (ｦ-ﾝ, 56 chars) + digits 0-9 = 66 chars
const MATRIX_CHARS: &[char] = &[
    'ｦ','ｧ','ｨ','ｩ','ｪ','ｫ','ｬ','ｭ','ｮ','ｯ','ｰ',
    'ｱ','ｲ','ｳ','ｴ','ｵ','ｶ','ｷ','ｸ','ｹ','ｺ',
    'ｻ','ｼ','ｽ','ｾ','ｿ','ﾀ','ﾁ','ﾂ','ﾃ','ﾄ',
    'ﾅ','ﾆ','ﾇ','ﾈ','ﾉ','ﾊ','ﾋ','ﾌ','ﾍ','ﾎ',
    'ﾏ','ﾐ','ﾑ','ﾒ','ﾓ','ﾔ','ﾕ','ﾖ','ﾗ','ﾘ',
    'ﾙ','ﾚ','ﾛ','ﾜ','ﾝ',
    '0','1','2','3','4','5','6','7','8','9',
];

pub fn matrix_cell(
    row: usize,
    col: usize,
    tick: u64,
    _width: usize,
    height: usize,
    fill_rate: f64,
    fade_steps: usize,
) -> (char, u8, u8, u8) {
    let fr = fill_rate.max(0.01).min(1.0);
    let fs = fade_steps.max(1);

    let active_length = (height + fs) as u64;
    let dead_length = ((active_length as f64 * (1.0 - fr) / fr).round()).max(0.0) as u64;
    let cycle_length = active_length + dead_length;

    // Fibonacci hash: scatters columns pseudo-randomly across the cycle so
    // active columns appear independent rather than sweeping left→right.
    let phase_c = (col as u64 * 2654435761) % cycle_length;
    let tc = tick.wrapping_add(phase_c) % cycle_length;

    if tc >= active_length {
        return (' ', 0, 0, 0);
    }

    let step = tc as i64 - row as i64;
    if step < 0 || step > fs as i64 {
        return (' ', 0, 0, 0);
    }

    let char_idx =
        (row as u64 * 1013 + col as u64 * 997 + tick * 37) as usize % MATRIX_CHARS.len();
    let ch = MATRIX_CHARS[char_idx];

    if step == 0 {
        return (ch, 255, 255, 255); // head: white
    }

    // Tail: bright green → dim green over fade_steps steps
    let t = (fs as f64 + 1.0 - step as f64) / fs as f64; // 1.0 at step 1, ~0 at step fs
    let g = (t * 245.0).round().max(20.0) as u8;
    (ch, 0, g, 0)
}

/// BURST-SWAP PATTERN — Shared Scene Formula
/// ==========================================
/// Must produce bit-identical results to ink-bench/src/scene.ts.
///
/// Visual model: every cell holds a colored printable-ASCII glyph. At each
/// "swap burst" (every swap_interval ticks), a random fraction of cells
/// (swap_fraction) atomically adopt a new color + character. Cells retain
/// their value between bursts, creating a mosaic that updates in chunks.
///
/// DEFINITIONS:
///   i           = row * width + col   (linear cell index, u64)
///   swap_period = max(1, round(1 / swap_fraction))
///   si          = max(1, swap_interval)
///   last_swap   = (tick / si) * si
///
/// CELL STATE at tick: walk s = last_swap, last_swap-si, ... back to 0.
///   Cell selected at s when (i*2654435761 + s*1013) % swap_period == 0
///   selected_s = first s in that walk where cell is selected (default 0)
///
/// COLOR: hue = ((i*997 + selected_s*37) % (width*height)) / (width*height)
///        → hsv_to_rgb(hue)
/// CHAR:  ASCII 33 + ((i*1013 + selected_s*7) % 94)
///
/// All cells are always visible (no dead state); rendered fg-on-black.
pub fn burst_swap_cell(
    row: usize,
    col: usize,
    tick: u64,
    width: usize,
    height: usize,
    swap_interval: usize,
    swap_fraction: f64,
) -> (char, u8, u8, u8) {
    let i = (row * width + col) as u64;
    let sf = swap_fraction.max(0.001).min(1.0);
    let swap_period = (1.0_f64 / sf).round().max(1.0) as u64;
    let si = swap_interval.max(1) as u64;

    let last_swap_tick = (tick / si) * si;

    let mut selected_s = 0u64;
    for steps in 0u64..=swap_period {
        if steps * si > last_swap_tick {
            break;
        }
        let s = last_swap_tick - steps * si;
        if (i.wrapping_mul(2654435761).wrapping_add(s.wrapping_mul(1013))) % swap_period == 0 {
            selected_s = s;
            break;
        }
    }

    let total_cells = (width * height) as u64;
    let hue_idx = (i.wrapping_mul(997).wrapping_add(selected_s.wrapping_mul(37))) % total_cells;
    let hue = hue_idx as f64 / total_cells as f64;
    let (r, g, b) = hsv_to_rgb(hue);

    let char_offset = (i.wrapping_mul(1013).wrapping_add(selected_s.wrapping_mul(7)) % 94) as u8;
    let ch = char::from(33 + char_offset);

    (ch, r, g, b)
}
