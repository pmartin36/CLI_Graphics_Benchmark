/**
 * RAINBOW PATTERN — Shared Scene Formula
 * =======================================
 * Canonical specification used by both ink-bench (this file) and
 * ratatui-bench/src/scene.rs. Both must produce bit-identical output
 * for the same (row, col, tick, width, height) inputs.
 *
 * hue(row, col, tick, width, height):
 *   = frac( (col / width) + (row / height) * ROW_WEIGHT + tick * SCROLL_SPEED )
 *   where frac(x) = x - floor(x)
 *
 * hsv_to_rgb(hue, saturation=1.0, value=1.0):
 *   Standard HSV→RGB with S=1, V=1 (pure saturated hues).
 *   h6 = hue * 6.0
 *   i  = floor(h6) mod 6
 *   f  = h6 - floor(h6)
 *   switch i:
 *     0: (1,   f,   0  )
 *     1: (1-f, 1,   0  )
 *     2: (0,   1,   f  )
 *     3: (0,   1-f, 1  )
 *     4: (f,   0,   1  )
 *     5: (1,   0,   1-f)
 *   RGB = (round(r*255), round(g*255), round(b*255))
 *
 * CONSTANTS:
 *   SCROLL_SPEED = 0.02  -- hue shift per tick
 *   ROW_WEIGHT   = 0.5   -- rows contribute 50% of columns' weight
 */

const SCROLL_SPEED = 0.02;
const ROW_WEIGHT = 0.5;

function frac(x: number): number {
  return x - Math.floor(x);
}

export function rainbowHue(
  row: number,
  col: number,
  tick: number,
  width: number,
  height: number,
): number {
  return frac(
    col / width + (row / height) * ROW_WEIGHT + tick * SCROLL_SPEED,
  );
}

export function hsvToRgb(hue: number): [number, number, number] {
  const h6 = hue * 6.0;
  const i = Math.floor(h6) % 6;
  const f = h6 - Math.floor(h6);

  let r: number, g: number, b: number;
  switch (i) {
    case 0: r = 1;     g = f;     b = 0;     break;
    case 1: r = 1 - f; g = 1;     b = 0;     break;
    case 2: r = 0;     g = 1;     b = f;     break;
    case 3: r = 0;     g = 1 - f; b = 1;     break;
    case 4: r = f;     g = 0;     b = 1;     break;
    case 5: r = 1;     g = 0;     b = 1 - f; break;
    default: r = 0;    g = 0;     b = 0;
  }

  return [
    Math.round(r * 255),
    Math.round(g * 255),
    Math.round(b * 255),
  ];
}

export function rainbowCellRgb(
  row: number,
  col: number,
  tick: number,
  width: number,
  height: number,
): [number, number, number] {
  return hsvToRgb(rainbowHue(row, col, tick, width, height));
}

/**
 * MATRIX PATTERN — Shared Scene Formula
 * ======================================
 * Must produce bit-identical results to ratatui-bench/src/scene.rs.
 *
 * Visual model: columns of half-width katakana + digits fall from top to
 * bottom. Characters flicker (change every tick) at every active position.
 * The head (leading cell) is white; the tail fades through green to black.
 * All rendering uses FOREGROUND color on a black background.
 *
 * CHARACTER SET (66 glyphs, matches MATRIX_CHARS in scene.rs):
 *   Half-width katakana ｦ-ﾝ (U+FF66-U+FF9D, 56 chars) + digits 0-9
 *
 * CHARACTER at (row, col, tick):
 *   idx = (row * 1013 + col * 997 + tick * 37) % 66
 *   char = MATRIX_CHARS[idx]
 *
 * COLUMN CLOCK:
 *   active_length = height + fade_steps
 *   dead_length   = max(0, round(active_length * (1 - fill_rate) / fill_rate))
 *   cycle_length  = active_length + dead_length
 *   phase_c       = (col * 2654435761) % cycle_length   ← Fibonacci hash, NOT linear
 *   t_c           = (tick + phase_c) % cycle_length
 *
 * CELL at (row, col):
 *   if t_c >= active_length → dead (space, black fg)
 *   step = t_c − row
 *   if step < 0 || step > fade_steps → dead
 *   if step == 0 → head: char, fg (255, 255, 255)  white
 *   else         → tail: char, fg (0, g, 0)  where
 *                    g = max(20, round((fade_steps + 1 − step) / fade_steps * 245))
 *
 * Returns [char, r, g, b] where (r,g,b)==(0,0,0) signals a dead cell.
 * Clamping: fill_rate → [0.01, 1.0], fade_steps → min 1
 */

// Half-width katakana (ｦ-ﾝ, 56 chars) + digits 0-9 = 66 chars
const MATRIX_CHARS = 'ｦｧｨｩｪｫｬｭｮｯｰｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜﾝ0123456789';
const MATRIX_CHAR_COUNT = MATRIX_CHARS.length; // 66

export function matrixCell(
  row: number,
  col: number,
  tick: number,
  width: number,
  height: number,
  fillRate: number,
  fadeSteps: number,
): [string, number, number, number] {
  const fr = Math.max(0.01, Math.min(1.0, fillRate));
  const fs = Math.max(1, Math.floor(fadeSteps));

  const activeLength = height + fs;
  const deadLength = Math.max(0, Math.round(activeLength * (1.0 - fr) / fr));
  const cycleLength = activeLength + deadLength;

  // Fibonacci hash: scatters columns pseudo-randomly across the cycle so
  // active columns appear independent rather than sweeping left→right.
  const phaseC = (col * 2654435761) % cycleLength;
  const tc = (tick + phaseC) % cycleLength;

  if (tc >= activeLength) return [' ', 0, 0, 0];

  const step = tc - row;
  if (step < 0 || step > fs) return [' ', 0, 0, 0];

  const ch = MATRIX_CHARS[(row * 1013 + col * 997 + tick * 37) % MATRIX_CHAR_COUNT];

  if (step === 0) return [ch, 255, 255, 255]; // head: white

  // Tail: bright green → dim green over fade_steps steps
  const t = (fs + 1 - step) / fs; // 1.0 at step 1, ~0 at step fs
  const g = Math.max(20, Math.round(t * 245));
  return [ch, 0, g, 0];
}

/**
 * BURST-SWAP PATTERN — Shared Scene Formula
 * ==========================================
 * Must produce bit-identical results to ratatui-bench/src/scene.rs.
 *
 * Visual model: every cell holds a colored printable-ASCII glyph. At each
 * "swap burst" (every swapInterval ticks), a random fraction of cells
 * (swapFraction) atomically adopt a new color + character. Cells retain
 * their value between bursts, creating a mosaic that updates in chunks.
 *
 * DEFINITIONS:
 *   i           = row * width + col   (linear cell index)
 *   swap_period = max(1, round(1 / swapFraction))
 *   si          = max(1, floor(swapInterval))
 *   last_swap   = floor(tick / si) * si
 *
 * CELL STATE at tick: walk s = last_swap, last_swap-si, ... back to 0.
 *   Cell is selected at s when (i*2654435761 + s*1013) % swap_period == 0
 *   selectedS = first s in that walk where cell is selected (default 0)
 *
 * COLOR: hue = ((i*997 + selectedS*37) % (width*height)) / (width*height)
 *        → hsvToRgb(hue)
 * CHAR:  ASCII 33 + ((i*1013 + selectedS*7) % 94)
 *
 * All cells are always visible (no dead state); rendered fg-on-black.
 */
export function burstSwapCell(
  row: number,
  col: number,
  tick: number,
  width: number,
  height: number,
  swapInterval: number,
  swapFraction: number,
): [string, number, number, number] {
  const i = row * width + col;
  const sf = Math.max(0.001, Math.min(1.0, swapFraction));
  const swapPeriod = Math.max(1, Math.round(1.0 / sf));
  const si = Math.max(1, Math.floor(swapInterval));

  const lastSwapTick = Math.floor(tick / si) * si;

  let selectedS = 0;
  for (let steps = 0; steps <= swapPeriod; steps++) {
    const s = lastSwapTick - steps * si;
    if (s < 0) break;
    if ((i * 2654435761 + s * 1013) % swapPeriod === 0) {
      selectedS = s;
      break;
    }
  }

  const totalCells = width * height;
  const hueIdx = (i * 997 + selectedS * 37) % totalCells;
  const hue = hueIdx / totalCells;
  const [r, g, b] = hsvToRgb(hue);

  const charCode = 33 + ((i * 1013 + selectedS * 7) % 94);
  const ch = String.fromCharCode(charCode);

  return [ch, r, g, b];
}
