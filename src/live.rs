//! Live — rich's auto-refreshing live display, in Rust.
//!
//! [`Live`] holds renderables (a [`ProgressBar`](crate::progress::ProgressBar),
//! a [`Table`](crate::table::Table), markup text, or raw segments), renders
//! them to a frame, and redraws with an ANSI diff: remember the last frame,
//! move the cursor up over it, clear below, and rewrite (crossterm commands).
//!
//! [`LiveDriver`] runs the refresh loop on a background `std::thread` that
//! **never holds the GIL** — rich's `Live` refreshes from a Python thread;
//! ours spins in Rust while Python is free.
//!
//! ```
//! use rich_rs::live::{Live, LiveRenderable};
//! use rich_rs::progress::ProgressBar;
//!
//! let mut live = Live::new(40);
//! let mut bar = ProgressBar::new(10);
//! bar.set_description("Working");
//! bar.advance(4);
//! live.add(LiveRenderable::progress(bar));
//! let frame = live.render_frame(Some(40));
//! assert!(frame.contains("Working"));
//! ```

use std::io::Write;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossterm::{
    QueueableCommand, cursor,
    terminal::{self, ClearType},
};

use crate::{
    console, markup, progress::ProgressBar, segment::Segment, spinner::Spinner, table::Table,
};

/// A shared, lockable writer — the thread and the Python side both write
/// through it, so frames never interleave mid-line.
pub use crate::console::SharedOut;

/// Anything [`Live`] can display, rendered "via segments" like rich's
/// `RenderableType`. Progress/Spinner/Table are shared (`Arc<Mutex<…>>`) so a
/// background thread can mutate them (advance, add rows) while the driver
/// renders them.
#[derive(Clone, Debug)]
pub enum LiveRenderable {
    /// A progress bar.
    Progress(Arc<Mutex<ProgressBar>>),
    /// A table.
    Table(Arc<Mutex<Table>>),
    /// A spinner (its frame comes from the live display's frame counter).
    Spinner(Arc<Mutex<Spinner>>),
    /// Rich markup text (`console.parse` at render time).
    Text(String),
    /// Pre-rendered segments.
    Segments(Vec<Segment>),
}

impl LiveRenderable {
    /// Wrap a progress bar.
    pub fn progress(bar: ProgressBar) -> Self {
        Self::Progress(Arc::new(Mutex::new(bar)))
    }

    /// Wrap a table.
    pub fn table(table: Table) -> Self {
        Self::Table(Arc::new(Mutex::new(table)))
    }

    /// Wrap a spinner.
    pub fn spinner(spinner: Spinner) -> Self {
        Self::Spinner(Arc::new(Mutex::new(spinner)))
    }

    /// Rich markup text.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// Render this item to segments at `width` columns; `frame` selects the
    /// spinner frame (other items ignore it).
    pub fn segments(&self, width: usize, frame: usize) -> Vec<Segment> {
        match self {
            Self::Progress(bar) => {
                let bar = bar.lock().unwrap_or_else(|e| e.into_inner());
                bar.render(width)
            }
            Self::Table(table) => {
                let table = table.lock().unwrap_or_else(|e| e.into_inner());
                table.render(width)
            }
            Self::Spinner(spinner) => {
                let spinner = spinner.lock().unwrap_or_else(|e| e.into_inner());
                spinner.render_frame(frame)
            }
            Self::Text(text) => markup::parse(text),
            Self::Segments(segments) => segments.clone(),
        }
    }
}

/// A live display: renderables + the last frame written (for diffing).
#[derive(Clone, Debug, Default)]
pub struct Live {
    renderables: Vec<LiveRenderable>,
    last_frame: Option<String>,
    width: usize,
    /// Frame counter — passed to [`LiveRenderable::Spinner`] each refresh, so
    /// a spinner inside a live display animates (rich's Live does the same via
    /// its own clock).
    frame: usize,
}

impl Live {
    /// An empty live display at `width` columns.
    pub fn new(width: usize) -> Self {
        Self {
            renderables: Vec::new(),
            last_frame: None,
            width,
            frame: 0,
        }
    }

    /// Add a renderable. Chainable.
    pub fn add(&mut self, renderable: LiveRenderable) -> &mut Self {
        self.renderables.push(renderable);
        self
    }

    /// Number of renderables.
    pub fn len(&self) -> usize {
        self.renderables.len()
    }

    /// True when nothing has been added.
    pub fn is_empty(&self) -> bool {
        self.renderables.is_empty()
    }

    /// The display width.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Set the display width. Chainable.
    pub fn set_width(&mut self, width: usize) -> &mut Self {
        self.width = width;
        self
    }

    /// Render the current frame (no diff, no writer) — rich's `Live` renderable.
    pub fn render_frame(&self, width: Option<usize>) -> String {
        let width = width.unwrap_or(self.width);
        let mut out = String::new();
        for (i, renderable) in self.renderables.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&console::render(&renderable.segments(width, self.frame)));
        }
        out
    }

    /// The ANSI diff + frame for a refresh: if a previous frame was written,
    /// move up over it, return to column 0, clear below, then append the new
    /// frame (rich's `LiveRefresh` control sequence). Updates the remembered
    /// frame and advances the frame counter; does not write.
    pub fn diff_string(&mut self, width: Option<usize>) -> String {
        let frame = self.render_frame(width);
        self.frame = self.frame.wrapping_add(1);
        // String implements fmt::Write but NOT io::Write, and crossterm's
        // QueueableCommand blanket-impls over io::Write — so the commands
        // queue onto a Vec<u8> (which implements io::Write).
        let mut buf: Vec<u8> = Vec::new();
        if let Some(prev) = &self.last_frame {
            let lines = prev.lines().count().max(1);
            // MoveUp over the old frame, column 0, erase from cursor down.
            let _ = buf
                .queue(cursor::MoveUp(lines as u16))
                .and_then(|buf| buf.queue(cursor::MoveToColumn(0)))
                .and_then(|buf| buf.queue(terminal::Clear(ClearType::FromCursorDown)));
        }
        buf.extend_from_slice(frame.as_bytes());
        self.last_frame = Some(frame);
        String::from_utf8(buf).unwrap_or_default()
    }

    /// Refresh: compute the diff string and write it to `out`.
    pub fn refresh(&mut self, out: &mut dyn Write, width: Option<usize>) {
        let buf = self.diff_string(width);
        let _ = out.write_all(buf.as_bytes());
        let _ = out.flush();
    }

    /// Forget the last frame (next refresh writes without the cursor-up diff).
    pub fn clear_last_frame(&mut self) {
        self.last_frame = None;
    }
}

/// Messages for the driver thread.
enum Command {
    /// Start the refresh loop at `refresh_per_second` (rich's default: 4).
    Start(f64),
    /// Stop the loop; the thread exits (and `stop` joins it).
    Stop,
}

/// Default refresh rate — rich's `Live(refresh_per_second=4)`.
pub const DEFAULT_REFRESH_PER_SECOND: f64 = 4.0;

/// A background-thread driver for [`Live`].
///
/// The thread owns the loop: lock the live display, render the diff, write,
/// sleep — all **without the GIL**. `Send + Sync` (channel + handle + flag),
/// so a `#[pyclass]` can hold it.
pub struct LiveDriver {
    tx: mpsc::Sender<Command>,
    handle: Option<JoinHandle<()>>,
    running: Arc<AtomicBool>,
}

impl LiveDriver {
    /// Spawn the driver thread over a shared [`Live`] and writer.
    pub fn spawn(live: Arc<Mutex<Live>>, out: SharedOut) -> Self {
        let (tx, rx) = mpsc::channel();
        let running = Arc::new(AtomicBool::new(false));
        let thread_running = Arc::clone(&running);
        let handle = thread::spawn(move || Self::run(live, out, rx, thread_running));
        Self {
            tx,
            handle: Some(handle),
            running,
        }
    }

    /// The thread body: on `Start(hz)`, refresh until `Stop` or channel close.
    fn run(
        live: Arc<Mutex<Live>>,
        out: SharedOut,
        rx: mpsc::Receiver<Command>,
        running: Arc<AtomicBool>,
    ) {
        while let Ok(Command::Start(hz)) = rx.recv() {
            let hz = if hz > 0.0 {
                hz
            } else {
                DEFAULT_REFRESH_PER_SECOND
            };
            let interval = Duration::from_secs_f64(1.0 / hz);
            running.store(true, Ordering::SeqCst);
            let mut stopped = false;
            loop {
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                // A `Stop` queued while we were starting or sleeping
                // must not strand the thread (join would hang).
                if matches!(rx.try_recv(), Ok(Command::Stop)) {
                    stopped = true;
                    break;
                }
                // Lock per frame so the Python side can interleave
                // add()/advance() between refreshes.
                let mut live_guard = match live.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                let mut out_guard = match out.lock() {
                    Ok(g) => g,
                    Err(p) => p.into_inner(),
                };
                live_guard.refresh(&mut **out_guard, None);
                drop(out_guard);
                drop(live_guard);
                thread::sleep(interval);
            }
            running.store(false, Ordering::SeqCst);
            if stopped {
                break;
            }
        }
    }

    /// Start the refresh loop (returns immediately).
    pub fn start(&self, refresh_per_second: Option<f64>) {
        let hz = refresh_per_second.unwrap_or(DEFAULT_REFRESH_PER_SECOND);
        let _ = self.tx.send(Command::Start(hz));
    }

    /// Stop the loop and join the thread.
    pub fn stop(&mut self) {
        // Clear the flag first: the refresh loop checks it every frame, so a
        // `Stop` sitting in the channel can't strand the thread.
        self.running.store(false, Ordering::SeqCst);
        let _ = self.tx.send(Command::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }

    /// True while the thread is refreshing.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// True when the thread has finished (or `stop` took the handle) — a
    /// fresh `start` respawns in that case.
    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(|h| h.is_finished())
    }
}

impl Drop for LiveDriver {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        let _ = self.tx.send(Command::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `SharedOut` whose bytes stay readable: writes go to the returned Vec
    /// (the driver writes through the boxed `dyn Write`, erasing the Vec).
    fn shared_vec() -> (SharedOut, Arc<Mutex<Vec<u8>>>) {
        struct VecOut(Arc<Mutex<Vec<u8>>>);
        impl Write for VecOut {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().write(bytes)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.0.lock().unwrap().flush()
            }
        }
        let vec = Arc::new(Mutex::new(Vec::new()));
        (
            Arc::new(Mutex::new(Box::new(VecOut(Arc::clone(&vec))))),
            vec,
        )
    }

    fn test_bar() -> ProgressBar {
        let mut bar = ProgressBar::new(10);
        bar.set_description("Testing");
        bar.advance(5);
        bar
    }

    #[test]
    fn live_renders_frame() {
        let mut live = Live::new(60);
        live.add(LiveRenderable::progress(test_bar()));
        let frame = live.render_frame(None);
        assert!(frame.contains("Testing"));
        assert!(frame.contains("━"));
        assert!(frame.contains("50%"));
    }

    #[test]
    fn live_renders_multiple_items() {
        let mut live = Live::new(60);
        live.add(LiveRenderable::progress(test_bar()));
        live.add(LiveRenderable::text("[bold]hi[/]"));
        let frame = live.render_frame(None);
        assert!(frame.contains("Testing"));
        assert!(frame.contains("hi"));
        assert!(frame.contains("\x1b[1m"));
    }

    #[test]
    fn live_spinner_variant_animates() {
        use crate::spinner::Spinner;
        let mut live = Live::new(60);
        live.add(LiveRenderable::spinner(Spinner::new("dots", "Working")));
        let first = live.render_frame(None);
        assert!(first.contains('⠋'));
        // A refresh advances the frame counter — the next frame is ⠙.
        let mut out: Vec<u8> = Vec::new();
        live.refresh(&mut out, None);
        live.refresh(&mut out, None);
        let written = String::from_utf8(out).unwrap();
        assert!(written.contains('⠙'));
    }

    #[test]
    fn live_shared_progress_mutates_from_another_thread() {
        // The whole point of Arc<Mutex<…>>: Python (or any thread) advances the
        // bar while the driver renders it.
        let bar = Arc::new(Mutex::new({
            let mut bar = ProgressBar::new(10);
            bar.set_description("Shared");
            bar
        }));
        let mut live = Live::new(60);
        live.add(LiveRenderable::Progress(Arc::clone(&bar)));
        let frame = live.render_frame(None);
        assert!(frame.contains("0%"));
        {
            let mut b = bar.lock().unwrap();
            b.advance(10);
        }
        let frame = live.render_frame(None);
        assert!(frame.contains("100%"));
    }

    #[test]
    fn refresh_diff_moves_cursor_and_clears() {
        let mut live = Live::new(60);
        live.add(LiveRenderable::progress(test_bar()));
        let mut out: Vec<u8> = Vec::new();

        // First refresh: no previous frame — just the frame.
        live.refresh(&mut out, None);
        let first = String::from_utf8(out.clone()).unwrap();
        assert!(!first.contains("\x1b[1A")); // no cursor-up on frame one
        assert!(first.contains("Testing"));

        // Second refresh: cursor-up + column-0 + clear-below + new frame.
        out.clear();
        live.refresh(&mut out, None);
        let second = String::from_utf8(out).unwrap();
        assert!(second.starts_with("\x1b[1A\x1b[1G\x1b[J"));
        assert!(second.ends_with("Testing") || second.contains("Testing"));
    }

    #[test]
    fn driver_spins_and_stops() {
        let live = Arc::new(Mutex::new({
            let mut live = Live::new(60);
            live.add(LiveRenderable::progress(test_bar()));
            live
        }));
        let (out, vec) = shared_vec();
        let mut driver = LiveDriver::spawn(Arc::clone(&live), Arc::clone(&out));
        driver.start(Some(50.0));
        for _ in 0..100 {
            if driver.is_running() {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        thread::sleep(Duration::from_millis(120));
        driver.stop();
        assert!(!driver.is_running());
        let written = String::from_utf8_lossy(&vec.lock().unwrap()).into_owned();
        assert!(written.contains("Testing"));
        // Multiple frames → the diff codes appear after the first.
        assert!(written.matches("Testing").count() >= 2);
    }

    #[test]
    fn driver_drop_joins() {
        let live = Arc::new(Mutex::new(Live::new(40)));
        let out: SharedOut = Arc::new(Mutex::new(Box::new(Vec::<u8>::new())));
        let driver = LiveDriver::spawn(live, out);
        driver.start(None);
        thread::sleep(Duration::from_millis(30));
        drop(driver); // must not deadlock
    }
}
