import React, { useState, useEffect, useRef } from "react";
import { render, Text, useApp, useInput, useStdout } from "ink";
import * as fs from "fs";
import { rainbowCellRgb, matrixCell, burstSwapCell } from "./scene.js";

// ---------------------------------------------------------------------------
// CLI parsing
// ---------------------------------------------------------------------------

interface Options {
  pattern: string;
  tickMs: number;
  durationS: number;
  logPath: string | null;
  captureRaw: string | null;
  fillRate: number;
  fadeSteps: number;
  swapInterval: number;
  swapFraction: number;
}

function parseArgs(): Options {
  const argv = process.argv.slice(2);
  const opts: Options = {
    pattern: "rainbow",
    tickMs: 33,
    durationS: 30,
    logPath: null,
    captureRaw: null,
    fillRate: 0.3,
    fadeSteps: 8,
    swapInterval: 10,
    swapFraction: 0.3,
  };

  for (let i = 0; i < argv.length; i++) {
    switch (argv[i]) {
      case "--pattern":      opts.pattern    = argv[++i] ?? opts.pattern;           break;
      case "--tick-ms":      opts.tickMs     = parseInt(argv[++i] ?? "", 10);       break;
      case "--duration-s":   opts.durationS  = parseInt(argv[++i] ?? "", 10);       break;
      case "--log-path":     opts.logPath    = argv[++i] ?? null;                   break;
      case "--capture-raw":  opts.captureRaw = argv[++i] ?? null;                   break;
      case "--fill-rate":      opts.fillRate     = parseFloat(argv[++i] ?? "");       break;
      case "--fade-steps":     opts.fadeSteps    = parseInt(argv[++i] ?? "", 10);     break;
      case "--swap-interval":  opts.swapInterval = parseInt(argv[++i] ?? "", 10);     break;
      case "--swap-fraction":  opts.swapFraction = parseFloat(argv[++i] ?? "");       break;
    }
  }

  return opts;
}

// ---------------------------------------------------------------------------
// stdout capture (--capture-raw)
// ---------------------------------------------------------------------------

function setupCapture(capturePath: string): () => void {
  const captureStream = fs.createWriteStream(capturePath);
  const origWrite = process.stdout.write.bind(process.stdout) as typeof process.stdout.write;

  (process.stdout as any).write = (
    chunk: string | Uint8Array,
    encoding?: BufferEncoding | ((err?: Error | null) => void),
    callback?: (err?: Error | null) => void,
  ): boolean => {
    if (chunk) captureStream.write(chunk as any);
    if (typeof encoding === "function") {
      return origWrite(chunk as any, encoding);
    }
    return origWrite(chunk as any, encoding as BufferEncoding, callback);
  };

  return () => {
    (process.stdout as any).write = origWrite;
    captureStream.end();
  };
}

// ---------------------------------------------------------------------------
// Frame logger (--log-path)
// ---------------------------------------------------------------------------

class FrameLogger {
  private fd: number;

  constructor(path: string) {
    this.fd = fs.openSync(path, "w");
  }

  log(frameNum: number, timestampMs: number): void {
    fs.writeSync(this.fd, `${frameNum},${timestampMs}\n`);
  }

  close(): void {
    fs.closeSync(this.fd);
  }
}

// ---------------------------------------------------------------------------
// Screen rendering — pure functions of (tick, width, height)
// ---------------------------------------------------------------------------

/**
 * Render the full terminal frame as a single string for Ink's Text component.
 *
 * Row 0: frame counter overlay (black bg / white fg), then pattern content.
 * Rows 1+: full pattern content.
 *
 * Rainbow: background-color approach (colored spaces, bg=pattern color).
 * Matrix:  foreground-color approach (katakana glyphs, fg=color, bg=black).
 */
function renderFrame(opts: Options, tick: number, width: number, height: number): string {
  const label = `FRAME ${tick.toString().padStart(8, "0")} `;
  const lines: string[] = [];

  for (let row = 0; row < height; row++) {
    let line = "";
    const startCol = row === 0 ? label.length : 0;

    if (row === 0) {
      // Counter overlay: black bg + bright white text
      line += `\x1b[40m\x1b[97m${label}\x1b[0m`;
    }

    if (opts.pattern === "matrix") {
      // Black background for this row; fg-colored katakana glyphs
      line += "\x1b[40m";
      let activeFg = false;
      for (let col = startCol; col < width; col++) {
        const [ch, r, g, b] = matrixCell(row, col, tick, width, height, opts.fillRate, opts.fadeSteps);
        const dead = r === 0 && g === 0 && b === 0;
        if (dead) {
          if (activeFg) { line += "\x1b[30m"; activeFg = false; } // reset fg to black
          line += " ";
        } else if (r === 255 && g === 255 && b === 255) {
          line += `\x1b[97m${ch}`; // bright white fg
          activeFg = true;
        } else {
          line += `\x1b[38;2;${r};${g};${b}m${ch}`; // 24-bit green fg
          activeFg = true;
        }
      }
    } else if (opts.pattern === "burst-swap") {
      // Black background; every cell always has a 24-bit fg-colored ASCII glyph
      line += "\x1b[40m";
      for (let col = startCol; col < width; col++) {
        const [ch, r, g, b] = burstSwapCell(row, col, tick, width, height, opts.swapInterval, opts.swapFraction);
        line += `\x1b[38;2;${r};${g};${b}m${ch}`;
      }
    } else {
      // Rainbow: bg-colored spaces
      for (let col = startCol; col < width; col++) {
        const [r, g, b] = rainbowCellRgb(row, col, tick, width, height);
        line += `\x1b[48;2;${r};${g};${b}m `;
      }
    }

    line += "\x1b[0m";
    lines.push(line);
  }

  return lines.join("\n");
}

// ---------------------------------------------------------------------------
// React app
// ---------------------------------------------------------------------------

function App({ opts }: { opts: Options }) {
  const { stdout } = useStdout();
  const { exit } = useApp();

  const [tick, setTick] = useState(0);
  const [dims, setDims] = useState({
    width: stdout.columns || 80,
    height: stdout.rows || 24,
  });

  const loggerRef = useRef<FrameLogger | null>(null);

  // Frame logger setup
  useEffect(() => {
    if (opts.logPath) {
      loggerRef.current = new FrameLogger(opts.logPath);
    }
    return () => {
      loggerRef.current?.close();
      loggerRef.current = null;
    };
  }, []);

  // Terminal resize
  useEffect(() => {
    const handleResize = () => {
      setDims({
        width: stdout.columns || 80,
        height: stdout.rows || 24,
      });
    };
    stdout.on("resize", handleResize);
    return () => {
      stdout.off("resize", handleResize);
    };
  }, [stdout]);

  // Tick loop
  useEffect(() => {
    const endMs = Date.now() + opts.durationS * 1000;
    let frame = 0;

    // Log the initial render (frame 0)
    loggerRef.current?.log(0, Date.now());

    const id = setInterval(() => {
      frame++;
      const now = Date.now();

      loggerRef.current?.log(frame, now);
      setTick(frame);

      if (now >= endMs) {
        clearInterval(id);
        exit();
      }
    }, opts.tickMs);

    return () => clearInterval(id);
  }, []);

  // 'q' quits early
  useInput((input) => {
    if (input === "q") exit();
  });

  const content = renderFrame(opts, tick, dims.width, dims.height);
  return React.createElement(Text, null, content);
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

const opts = parseArgs();

if (!["rainbow", "matrix", "burst-swap"].includes(opts.pattern)) {
  process.stderr.write(`Unknown pattern: '${opts.pattern}'. Valid values: rainbow, matrix, burst-swap\n`);
  process.exit(1);
}

let teardownCapture: (() => void) | null = null;
if (opts.captureRaw) {
  teardownCapture = setupCapture(opts.captureRaw);
}

const { waitUntilExit } = render(React.createElement(App, { opts }));

waitUntilExit().then(() => {
  teardownCapture?.();
  process.exit(0);
});
