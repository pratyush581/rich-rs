//! Spinner — rich's spinner animation, in Rust, with a GIL-free thread driver.
//!
//! [`Spinner`] renders one frame (`⠋ Working`) from rich's `dots` frame set.
//! [`SpinnerThread`] drives it on a background `std::thread` that **never
//! holds the GIL** — the selling point over rich's Python timer loop: while
//! the spinner spins, Python is free. Terminal control (cursor hide/show,
//! line clear) goes through crossterm.
//!
//! ```
//! use rich_rs::spinner::Spinner;
//!
//! let spinner = Spinner::new("dots", "Working");
//! let segs = spinner.render_frame(0);
//! assert!(segs[0].text.contains('⠋'));
//! ```

use std::io::Write;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::{
    console,
    segment::Segment,
    style::{BasicColor, Color, Style},
};

/// Rich's `SPINNERS["dots"]` — the default braille frame set.
pub const DOTS: &str = "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏";

/// Rich's dots interval, in milliseconds.
pub const DOTS_INTERVAL_MS: u64 = 80;

/// `progress.spinner` — green.
fn spinner_style() -> Style {
    Style {
        fg: Some(Color::Named(BasicColor::Green)),
        ..Style::default()
    }
}

/// A spinner: a frame set plus optional label text.
#[derive(Clone, Debug)]
pub struct Spinner {
    name: String,
    frames: Vec<char>,
    text: String,
}

impl Spinner {
    /// The `dots` spinner (rich's default) with `text` as its label.
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self::with_frames(DOTS.chars(), name, text)
    }

    /// A spinner with a custom frame set.
    pub fn with_frames(
        frames: impl IntoIterator<Item = char>,
        name: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        let frames: Vec<char> = frames.into_iter().collect();
        assert!(!frames.is_empty(), "spinner needs at least one frame");
        Self {
            name: name.into(),
            frames,
            text: text.into(),
        }
    }

    /// Spinner name (rich: `Spinner.name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Label text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Frame count.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// The frame at index `i` (wraps — rich: `frames[int(frame_no) % len]`).
    pub fn frame(&self, i: usize) -> char {
        self.frames[i % self.frames.len()]
    }

    /// Render frame `i` into segments: the frame char (green), a space, and
    /// the label (rich's `Spinner.render` + `Text.assemble`).
    pub fn render_frame(&self, i: usize) -> Vec<Segment> {
        let mut segments = vec![Segment::styled(self.frame(i).to_string(), spinner_style())];
        if !self.text.is_empty() {
            segments.push(Segment::plain(format!(" {}", self.text)));
        }
        segments
    }

    /// Render frame `i` to an ANSI string.
    pub fn render(&self, i: usize) -> String {
        console::render(&self.render_frame(i))
    }
}

/// Messages from the driver thread's control channel.
enum Command {
    /// Start spinning (hide cursor, begin frames).
    Start,
    /// Stop spinning and clear the line (show cursor).
    Stop,
    /// Spin for exactly `n` frames, then stop (deterministic tests).
    SpinFrames(usize),
}

/// A background-thread spinner driver.
///
/// The thread owns the writer and the frame loop; the Python side talks to it
/// through an mpsc channel, so **no GIL is held while spinning**. `Send + Sync`
/// so it can live inside a `#[pyclass]`.
pub struct SpinnerThread {
    tx: mpsc::Sender<Command>,
    handle: Option<JoinHandle<()>>,
    running: Arc<AtomicBool>,
}

impl SpinnerThread {
    /// Spawn the driver thread writing to `out`, animating `spinner`.
    pub fn spawn(out: console::SharedOut, spinner: Spinner) -> Self {
        let (tx, rx) = mpsc::channel();
        let running = Arc::new(AtomicBool::new(false));
        let thread_running = Arc::clone(&running);
        let handle = thread::spawn(move || {
            Self::run(out, rx, thread_running, spinner);
        });
        Self {
            tx,
            handle: Some(handle),
            running,
        }
    }

    /// The thread body: waits for commands; on `Start` loops frames until
    /// `Stop` (or the frame cap from `SpinFrames`).
    fn run(
        out: console::SharedOut,
        rx: mpsc::Receiver<Command>,
        running: Arc<AtomicBool>,
        spinner: Spinner,
    ) {
        let mut writer = match out.lock() {
            Ok(w) => w,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut frame = 0usize;
        loop {
            match rx.recv() {
                Ok(Command::Start) => {
                    running.store(true, Ordering::SeqCst);
                    let _ = crossterm::queue!(&mut *writer, crossterm::cursor::Hide);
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
                        let rendered = spinner.render(frame);
                        let _ = write!(&mut *writer, "\r\x1b[2K{rendered}");
                        let _ = writer.flush();
                        frame = frame.wrapping_add(1);
                        thread::sleep(Duration::from_millis(DOTS_INTERVAL_MS));
                    }
                    let _ = crossterm::queue!(&mut *writer, crossterm::cursor::Show);
                    running.store(false, Ordering::SeqCst);
                    if stopped {
                        break;
                    }
                }
                Ok(Command::SpinFrames(n)) => {
                    running.store(true, Ordering::SeqCst);
                    let _ = crossterm::queue!(&mut *writer, crossterm::cursor::Hide);
                    for _ in 0..n {
                        let rendered = spinner.render(frame);
                        let _ = write!(&mut *writer, "\r\x1b[2K{rendered}");
                        let _ = writer.flush();
                        frame = frame.wrapping_add(1);
                        thread::sleep(Duration::from_millis(DOTS_INTERVAL_MS));
                    }
                    let _ = crossterm::queue!(&mut *writer, crossterm::cursor::Show);
                    running.store(false, Ordering::SeqCst);
                }
                Ok(Command::Stop) | Err(_) => {
                    // Clear the line and exit on Stop or channel close.
                    let _ = write!(&mut *writer, "\r\x1b[2K");
                    let _ = writer.flush();
                    break;
                }
            }
        }
    }

    /// Start spinning (returns immediately; the thread does the work).
    pub fn start(&self) {
        let _ = self.tx.send(Command::Start);
    }

    /// Spin for exactly `n` frames, then stop (deterministic — for tests).
    pub fn spin_frames(&self, n: usize) {
        let _ = self.tx.send(Command::SpinFrames(n));
    }

    /// Stop spinning and clear the line; waits for the thread to finish.
    pub fn stop(&mut self) {
        // Clear the flag first: `SpinFrames` checks nothing but the frame
        // count, and a queued `Stop` must not strand a spinning thread.
        self.running.store(false, Ordering::SeqCst);
        let _ = self.tx.send(Command::Stop);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }

    /// True while the thread is spinning.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// True when the thread has finished (or `stop` took the handle) — a
    /// fresh `start` respawns in that case.
    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(|h| h.is_finished())
    }
}

impl Drop for SpinnerThread {
    fn drop(&mut self) {
        // Closing the channel ends the thread even if stop() was never called.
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
    use std::sync::Mutex;

    /// A `SharedOut` whose bytes stay readable: writes go to the returned Vec
    /// (the thread writes through the boxed `dyn Write`, erasing the Vec).
    fn shared_vec() -> (console::SharedOut, Arc<Mutex<Vec<u8>>>) {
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

    #[test]
    fn dots_frames_match_rich() {
        let spinner = Spinner::new("dots", "Working");
        assert_eq!(spinner.frame(0), '⠋');
        assert_eq!(spinner.frame(9), '⠏');
        assert_eq!(spinner.frame(10), '⠋'); // wraps
        assert_eq!(spinner.frame_count(), 10);
    }

    #[test]
    fn render_frame_has_frame_and_label() {
        let spinner = Spinner::new("dots", "Working");
        let rendered = spinner.render(0);
        assert!(rendered.contains('⠋'));
        assert!(rendered.contains("Working"));
        assert!(rendered.contains("\x1b[32m")); // green
    }

    #[test]
    fn render_frame_without_text() {
        let spinner = Spinner::new("dots", "");
        let segs = spinner.render_frame(3);
        assert_eq!(segs.len(), 1);
        // Frame 3 of rich's dots set: ⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏.
        assert_eq!(segs[0].text, "⠸");
    }

    #[test]
    fn custom_frames() {
        let spinner = Spinner::with_frames(['a', 'b'], "x", "y");
        assert_eq!(spinner.frame(2), 'a');
        assert_eq!(spinner.frame(3), 'b');
    }

    #[test]
    #[should_panic(expected = "at least one frame")]
    fn empty_frames_panics() {
        let _ = Spinner::with_frames(Vec::<char>::new(), "x", "y");
    }

    #[test]
    fn thread_driver_spins_and_stops() {
        let (out, vec) = shared_vec();
        let mut thread = SpinnerThread::spawn(Arc::clone(&out), Spinner::new("dots", "Working"));
        thread.spin_frames(3);
        // spin_frames blocks the thread until done, but send() returns at once;
        // give it a moment, then stop (which joins).
        thread.stop();
        let written = String::from_utf8_lossy(&vec.lock().unwrap()).into_owned();
        assert!(written.contains('⠋'));
        assert!(written.contains('⠙'));
        assert!(written.contains('⠹'));
        assert!(written.contains("Working"));
        assert!(written.contains("\x1b[?25l")); // cursor hide
        assert!(written.contains("\x1b[?25h")); // cursor show
    }

    #[test]
    fn thread_driver_start_stop() {
        let (out, vec) = shared_vec();
        let mut thread = SpinnerThread::spawn(Arc::clone(&out), Spinner::new("dots", "Working"));
        thread.start();
        // Wait until the thread reports running, let a few frames pass.
        for _ in 0..100 {
            if thread.is_running() {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(200));
        thread.stop();
        assert!(!thread.is_running());
        let written = String::from_utf8_lossy(&vec.lock().unwrap()).into_owned();
        assert!(written.contains("\r"));
        assert!(written.contains("\x1b[2K")); // line clear
    }
}
