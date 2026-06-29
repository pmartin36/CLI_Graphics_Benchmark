use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use clap::Parser;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, style::Color, Terminal};

mod scene;

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[derive(Parser, Debug)]
#[command(name = "ratatui-bench", about = "Terminal rendering benchmark — ratatui/crossterm")]
struct Cli {
    /// Pattern to render: rainbow, matrix, burst-swap
    #[arg(long, default_value = "rainbow")]
    pattern: String,

    /// Target milliseconds per frame
    #[arg(long = "tick-ms", default_value_t = 33)]
    tick_ms: u64,

    /// Total run time in seconds
    #[arg(long = "duration-s", default_value_t = 30)]
    duration_s: u64,

    /// Write per-frame log lines to this path  (<frame_number>,<unix_timestamp_ms>)
    #[arg(long = "log-path")]
    log_path: Option<String>,

    /// Also write the raw escape-sequence bytes sent to the terminal to this path
    #[arg(long = "capture-raw")]
    capture_raw: Option<String>,

    /// Fraction of columns active at once (matrix pattern only) [0.0-1.0]
    #[arg(long = "fill-rate", default_value_t = 0.3)]
    fill_rate: f64,

    /// Number of brightness steps in each trail's fade tail (matrix pattern only)
    #[arg(long = "fade-steps", default_value_t = 8)]
    fade_steps: usize,

    /// Ticks between burst-swap bursts (burst-swap pattern only)
    #[arg(long = "swap-interval", default_value_t = 10)]
    swap_interval: usize,

    /// Fraction of cells that swap each burst (burst-swap pattern only) [0.0-1.0]
    #[arg(long = "swap-fraction", default_value_t = 0.3)]
    swap_fraction: f64,
}

// ---------------------------------------------------------------------------
// TeeWriter: forwards every write to stdout AND an optional capture file.
// The capture file is BufWriter-wrapped; crossterm flushes after each draw,
// which propagates through here, so no data is lost at the end of a run.
// ---------------------------------------------------------------------------

struct TeeWriter {
    primary: io::Stdout,
    capture: Option<BufWriter<File>>,
}

impl TeeWriter {
    fn new(primary: io::Stdout, capture_path: Option<&str>) -> io::Result<Self> {
        let capture = capture_path
            .map(|p| {
                OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .open(p)
                    .map(BufWriter::new)
            })
            .transpose()?;
        Ok(TeeWriter { primary, capture })
    }
}

impl Write for TeeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(ref mut c) = self.capture {
            c.write_all(buf)?;
        }
        self.primary.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        if let Some(ref mut c) = self.capture {
            c.flush()?;
        }
        self.primary.flush()
    }
}

// ---------------------------------------------------------------------------
// Concrete terminal type alias for this benchmark
// ---------------------------------------------------------------------------

type BenchTerminal = Terminal<CrosstermBackend<TeeWriter>>;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

// ---------------------------------------------------------------------------
// Main render loop
// ---------------------------------------------------------------------------

fn run(cli: &Cli, terminal: &mut BenchTerminal) -> io::Result<()> {
    // Open log file
    let mut log_writer: Option<BufWriter<File>> = cli
        .log_path
        .as_deref()
        .map(|p| {
            OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(p)
                .map(BufWriter::new)
        })
        .transpose()?;

    let tick_duration = Duration::from_millis(cli.tick_ms);
    let total_duration = Duration::from_secs(cli.duration_s);
    let start = Instant::now();
    let mut tick: u64 = 0;

    loop {
        let frame_start = Instant::now();

        // Log before draw so the timestamp is as close to render time as possible
        if let Some(ref mut w) = log_writer {
            writeln!(w, "{},{}", tick, unix_ms())?;
        }

        // Draw frame
        terminal.draw(|frame| {
            let area = frame.area();
            let buf = frame.buffer_mut();
            let w = area.width as usize;
            let h = area.height as usize;

            // Fill with the selected pattern
            for r in 0..area.height {
                for c in 0..area.width {
                    if cli.pattern == "matrix" {
                        // Foreground-colored katakana on black background
                        let (ch, red, grn, blu) = scene::matrix_cell(
                            r as usize, c as usize, tick, w, h,
                            cli.fill_rate, cli.fade_steps,
                        );
                        let dead = red == 0 && grn == 0 && blu == 0;
                        if let Some(cell) = buf.cell_mut((c, r)) {
                            if dead {
                                cell.set_char(' ')
                                    .set_fg(Color::Black)
                                    .set_bg(Color::Black);
                            } else {
                                cell.set_char(ch)
                                    .set_fg(Color::Rgb(red, grn, blu))
                                    .set_bg(Color::Black);
                            }
                        }
                    } else if cli.pattern == "burst-swap" {
                        // Colored ASCII glyph on black background; every cell always visible
                        let (ch, red, grn, blu) = scene::burst_swap_cell(
                            r as usize, c as usize, tick, w, h,
                            cli.swap_interval, cli.swap_fraction,
                        );
                        if let Some(cell) = buf.cell_mut((c, r)) {
                            cell.set_char(ch)
                                .set_fg(Color::Rgb(red, grn, blu))
                                .set_bg(Color::Black);
                        }
                    } else {
                        // Rainbow: background-colored spaces
                        let (red, grn, blu) =
                            scene::rainbow_cell_rgb(r as usize, c as usize, tick, w, h);
                        if let Some(cell) = buf.cell_mut((c, r)) {
                            cell.set_char(' ').set_bg(Color::Rgb(red, grn, blu));
                        }
                    }
                }
            }

            // Frame counter overlay — top-left, black bg / white fg
            let label = format!("FRAME {:08} ", tick);
            for (i, ch) in label.chars().enumerate() {
                if i >= w {
                    break;
                }
                if let Some(cell) = buf.cell_mut((i as u16, 0)) {
                    cell.set_char(ch)
                        .set_fg(Color::White)
                        .set_bg(Color::Black);
                }
            }
        })?;

        tick += 1;

        // Duration check
        if start.elapsed() >= total_duration {
            break;
        }

        // Drain pending events (non-blocking)
        while event::poll(Duration::ZERO)? {
            match event::read()? {
                Event::Key(k) => {
                    let ctrl_c = k.code == KeyCode::Char('c')
                        && k.modifiers.contains(KeyModifiers::CONTROL);
                    if ctrl_c || k.code == KeyCode::Char('q') {
                        return Ok(());
                    }
                }
                // ratatui auto-sizes the buffer on the next draw; nothing else needed
                Event::Resize(_, _) => {}
                _ => {}
            }
        }

        // Sleep for the remainder of this tick
        let elapsed = frame_start.elapsed();
        if elapsed < tick_duration {
            std::thread::sleep(tick_duration - elapsed);
        }
    }

    if let Some(mut w) = log_writer {
        w.flush()?;
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() {
    let cli = Cli::parse();

    if !matches!(cli.pattern.as_str(), "rainbow" | "matrix" | "burst-swap") {
        eprintln!(
            "Unknown pattern: '{}'. Valid values: rainbow, matrix, burst-swap",
            cli.pattern
        );
        std::process::exit(1);
    }

    // Enable raw mode before creating the terminal
    if let Err(e) = terminal::enable_raw_mode() {
        eprintln!("Failed to enable raw mode: {e}");
        std::process::exit(1);
    }

    // Enter alternate screen before creating TeeWriter so setup bytes aren't
    // mixed into the capture file (the capture is for frame content only).
    if let Err(e) = execute!(io::stdout(), EnterAlternateScreen, cursor::Hide) {
        let _ = terminal::disable_raw_mode();
        eprintln!("Terminal setup failed: {e}");
        std::process::exit(1);
    }

    // Build TeeWriter, backend, and terminal
    let tee = match TeeWriter::new(io::stdout(), cli.capture_raw.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            let _ = execute!(io::stdout(), LeaveAlternateScreen, cursor::Show);
            let _ = terminal::disable_raw_mode();
            eprintln!("Failed to open capture file: {e}");
            std::process::exit(1);
        }
    };

    let backend = CrosstermBackend::new(tee);
    let mut terminal = match Terminal::new(backend) {
        Ok(t) => t,
        Err(e) => {
            let _ = execute!(io::stdout(), LeaveAlternateScreen, cursor::Show);
            let _ = terminal::disable_raw_mode();
            eprintln!("Failed to create terminal: {e}");
            std::process::exit(1);
        }
    };

    let result = run(&cli, &mut terminal);

    // Drop terminal first so TeeWriter flushes its BufWriter to the capture file
    // before we write teardown bytes to the same fd.
    drop(terminal);

    // Cleanup — always runs regardless of whether run() succeeded
    let _ = execute!(io::stdout(), LeaveAlternateScreen, cursor::Show);
    let _ = terminal::disable_raw_mode();

    if let Err(e) = result {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
