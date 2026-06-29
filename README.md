# Rendering Benchmark — Phase 3: Burst-Swap

Two matched CLI programs (`ink-bench` and `ratatui-bench`) render the same
deterministic full-screen rainbow gradient so their output can be compared
side-by-side for correctness and stability.

---

## Quick-start

### ink-bench (TypeScript / Ink)

**With Bun:**
```sh
cd ink-bench
bun install
bun src/index.tsx --pattern rainbow --tick-ms 33 --duration-s 30
```

**With Node (via tsx):**
```sh
cd ink-bench
npm install
npx tsx src/index.tsx --pattern rainbow --tick-ms 33 --duration-s 30
```

### ratatui-bench (Rust / ratatui + crossterm)

```sh
cd ratatui-bench
cargo run --release -- --pattern rainbow --tick-ms 33 --duration-s 30
```

> **Cargo.toml note:** if `cargo build` fails on version resolution, bump
> `ratatui` and `crossterm` in `Cargo.toml` to the latest compatible pair
> (check `cargo search ratatui`).

---

## CLI flags (identical for both binaries)

| Flag | Default | Description |
|------|---------|-------------|
| `--pattern <name>` | `rainbow` | Pattern to render: `rainbow`, `matrix`, or `burst-swap`. |
| `--tick-ms <int>` | `33` | Target milliseconds per frame (~30 fps). |
| `--duration-s <int>` | `30` | Total run time in seconds. |
| `--log-path <path>` | _(none)_ | Write one log line per frame: `<frame_number>,<unix_timestamp_ms>` |
| `--capture-raw <path>` | _(none)_ | Also write the raw bytes sent to the terminal (the literal escape-sequence stream) to this file. |
| `--fill-rate <float>` | `0.3` | _(matrix only)_ Fraction of columns active at once. `1.0` = all columns always trickle; `0.1` = sparse. |
| `--fade-steps <int>` | `8` | _(matrix only)_ Number of brightness steps in each trail's fade tail. `1` = head only (no tail); `16` = long tail. |
| `--swap-interval <int>` | `10` | _(burst-swap only)_ Ticks between swap bursts. Lower = faster churn. |
| `--swap-fraction <float>` | `0.3` | _(burst-swap only)_ Fraction of cells that swap each burst. `1.0` = all cells swap every burst; `0.05` = slow trickle. |

---

## Running side-by-side for comparison

Open two terminal windows of the **same size**, then run with matching flags.

**Rainbow:**
```sh
# Window 1
bun src/index.tsx --pattern rainbow --tick-ms 50 --duration-s 60 \
  --log-path /tmp/ink.log --capture-raw /tmp/ink.raw

# Window 2
cargo run --release -- --pattern rainbow --tick-ms 50 --duration-s 60 \
  --log-path /tmp/ratatui.log --capture-raw /tmp/ratatui.raw
```

**Matrix:**
```sh
# Window 1
bun src/index.tsx --pattern matrix --fill-rate 0.3 --fade-steps 8 \
  --tick-ms 50 --duration-s 60 --log-path /tmp/ink.log

# Window 2
cargo run --release -- --pattern matrix --fill-rate 0.3 --fade-steps 8 \
  --tick-ms 50 --duration-s 60 --log-path /tmp/ratatui.log
```

**Burst-swap:**
```sh
# Window 1
bun src/index.tsx --pattern burst-swap --swap-interval 10 --swap-fraction 0.3 \
  --tick-ms 50 --duration-s 60 --log-path /tmp/ink.log

# Window 2
cargo run --release -- --pattern burst-swap --swap-interval 10 --swap-fraction 0.3 \
  --tick-ms 50 --duration-s 60 --log-path /tmp/ratatui.log
```

Both programs compute color using the same formula (see
[`ink-bench/src/scene.ts`](ink-bench/src/scene.ts) and
[`ratatui-bench/src/scene.rs`](ratatui-bench/src/scene.rs)), so at the same
tick number the displayed colors should be visually identical.

---

## Resize test

Both programs handle `SIGWINCH` / resize events without crashing. To trigger
the resize test while a run is in progress:

1. Start a run in a terminal window.
2. While it is running, **drag the window corner** to resize it (or use your
   terminal's keyboard shortcut to change the window size).
3. The rainbow should immediately reflow to the new dimensions on the next
   tick. A crash or frozen frame counter is a failure.

The frame counter in the top-left corner (`FRAME 00000001`) is the objective
tripwire: if it stops incrementing or shows garbled digits, a frame was
dropped or corrupted.

---

## Early exit

Press **`q`** in either program to quit before `--duration-s` expires.

---

## Shared scene formula

```
hue(row, col, tick, width, height)
  = frac( col/width  +  (row/height) * 0.5  +  tick * 0.02 )

HSV → RGB (S=1, V=1):
  h6 = hue * 6;  i = floor(h6) % 6;  f = h6 - floor(h6)
  i=0 → (1, f, 0)    i=1 → (1-f, 1, 0)  i=2 → (0, 1, f)
  i=3 → (0, 1-f, 1)  i=4 → (f, 0, 1)    i=5 → (1, 0, 1-f)
  RGB = round(each * 255)

Constants: SCROLL_SPEED=0.02, ROW_WEIGHT=0.5
```

Both implementations follow this spec exactly so ground-truth frames can be
independently recomputed for later verification (phase 6).
