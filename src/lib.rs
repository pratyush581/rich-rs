//! rich-rs — Python's `rich`, rebuilt in Rust.
//!
//! The fast path: markup parsing, styling, and ANSI rendering with the GIL
//! released, plus tables, syntax highlighting, markdown, prompts, and
//! GIL-free dynamic renderables — progress bars, spinners, and live displays
//! driven by background threads.

pub mod console;
pub mod live;
pub mod markdown;
pub mod markup;
pub mod progress;
pub mod prompt;
pub mod segment;
pub mod spinner;
pub mod style;
pub mod syntax;
pub mod table;

use std::io::{self, Write};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;

/// Console — `rich_rs.Console()` with `.print(markup)`, `.print_code(code, lang)`,
/// `.print(table | markdown | progress_bar | spinner | live)`.
#[pyclass]
pub struct Console {
    inner: console::Console,
}

#[pymethods]
impl Console {
    /// Create a console writing to stdout.
    #[new]
    pub fn new() -> Self {
        Self {
            inner: console::Console::stdout(),
        }
    }

    /// Print rich markup (`console.print("[bold]hi[/]")`), a [`Table`], a
    /// [`Markdown`] document, a [`ProgressBar`], a [`Spinner`] (its next
    /// frame), or a [`Live`] display (its current frame).
    pub fn print(&mut self, obj: &Bound<'_, PyAny>) -> PyResult<()> {
        if let Ok(table) = obj.cast::<Table>() {
            let table = table.try_borrow()?;
            let segments = table.inner.render(self.inner.width);
            self.inner.write_segments(&segments);
            return Ok(());
        }
        if let Ok(md) = obj.cast::<Markdown>() {
            let md = md.try_borrow()?;
            let segments = markdown::parse(&md.source, self.inner.width);
            self.inner.write_segments(&segments);
            return Ok(());
        }
        if let Ok(bar) = obj.cast::<ProgressBar>() {
            let bar = bar.try_borrow()?;
            let bar = bar.inner.lock().unwrap_or_else(|e| e.into_inner());
            let segments = bar.render(self.inner.width);
            self.inner.write_segments(&segments);
            return Ok(());
        }
        if let Ok(spinner) = obj.cast::<Spinner>() {
            let spinner = spinner.try_borrow()?;
            let segments = spinner.inner.render_frame(spinner.next_frame());
            self.inner.write_segments(&segments);
            return Ok(());
        }
        if let Ok(live) = obj.cast::<Live>() {
            let live = live.try_borrow()?;
            let frame = {
                let inner = live.inner.lock().unwrap_or_else(|e| e.into_inner());
                inner.render_frame(None)
            };
            self.inner.print_plain(&frame);
            return Ok(());
        }
        if let Ok(text) = obj.extract::<String>() {
            self.inner.print_markup(&text);
            return Ok(());
        }
        Err(PyTypeError::new_err(
            "print expects str, Table, Markdown, ProgressBar, Spinner, or Live",
        ))
    }

    /// Print literal text (no markup parsing).
    pub fn print_plain(&mut self, text: &str) {
        self.inner.print_plain(text);
    }

    /// Syntax-highlight `code` in `language` and print it.
    ///
    /// Unknown languages fall back to plain text. Uses the embedded
    /// `base16-ocean.dark` theme.
    pub fn print_code(&mut self, code: &str, language: &str) {
        let segments = syntax::highlight(code, language);
        self.inner.write_segments(&segments);
    }

    /// Terminal width in columns.
    #[getter]
    pub fn width(&self) -> usize {
        self.inner.width
    }
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

/// Table — `rich_rs.Table()` with `.add_column(name)` / `.add_row(values)`.
#[pyclass]
pub struct Table {
    inner: table::Table,
}

#[pymethods]
impl Table {
    /// Create an empty table (the header row shows by default).
    #[new]
    pub fn new() -> Self {
        Self {
            inner: table::Table::new(),
        }
    }

    /// Add a header column.
    pub fn add_column(&mut self, name: &str) {
        self.inner.add_column(name);
    }

    /// Add a row of cell values (list or tuple of strings).
    pub fn add_row(&mut self, values: Vec<String>) {
        self.inner.add_row(values);
    }

    /// Set the title, centered above the frame.
    pub fn set_title(&mut self, title: &str) {
        self.inner.set_title(title);
    }

    /// Show or hide the header row.
    pub fn show_header(&mut self, show: bool) {
        self.inner.show_header(show);
    }

    /// Render to an ANSI string at `width` columns.
    pub fn render(&self, width: usize) -> String {
        console::render(&self.inner.render(width))
    }
}

impl Default for Table {
    fn default() -> Self {
        Self::new()
    }
}

/// A shared writer for the background threads started from Python.
fn stdout_shared() -> console::SharedOut {
    Arc::new(Mutex::new(
        Box::new(io::stdout()) as Box<dyn Write + Send + Sync>
    ))
}

/// ProgressBar — `rich_rs.ProgressBar(total, description)`.
///
/// A bar with advance/advance_to, renderable standalone (`.render(width)`) or
/// inside a [`Live`]. The inner bar is shared ([`Arc<Mutex<…>>`]), so
/// advancing from Python while a live driver thread renders is visible to the
/// driver — the GIL-free animation story.
#[pyclass]
pub struct ProgressBar {
    inner: Arc<Mutex<progress::ProgressBar>>,
}

impl ProgressBar {
    fn locked(&self) -> std::sync::MutexGuard<'_, progress::ProgressBar> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[pymethods]
impl ProgressBar {
    /// A bar with `total` steps; `total=None` is a pulse bar (rich).
    #[new]
    #[pyo3(signature = (total=None, description=None))]
    pub fn new(total: Option<usize>, description: Option<String>) -> Self {
        let mut inner = match total {
            Some(total) => progress::ProgressBar::new(total),
            None => progress::ProgressBar::pulse(),
        };
        if let Some(description) = description {
            inner.set_description(description);
        }
        Self {
            inner: Arc::new(Mutex::new(inner)),
        }
    }

    /// Advance by `n` steps (clamped at total).
    #[pyo3(signature = (n=1))]
    pub fn advance(&self, n: usize) {
        self.locked().advance(n);
    }

    /// Set completion to `n` steps (clamped at total).
    pub fn advance_to(&self, n: usize) {
        self.locked().advance_to(n);
    }

    /// Set the description label.
    pub fn set_description(&self, description: &str) {
        self.locked().set_description(description);
    }

    /// Completed steps.
    #[getter]
    pub fn completed(&self) -> usize {
        self.locked().completed()
    }

    /// Total steps, if known.
    #[getter]
    pub fn total(&self) -> Option<usize> {
        self.locked().total()
    }

    /// Percentage complete in `0.0..=100.0`, if total is known.
    #[getter]
    pub fn percentage(&self) -> Option<f64> {
        self.locked().percentage()
    }

    /// True when completed >= total.
    #[getter]
    pub fn finished(&self) -> bool {
        self.locked().is_finished()
    }

    /// Render the full progress line (description, bar, percentage, time) to
    /// an ANSI string at `width` columns (default: detected terminal width).
    #[pyo3(signature = (width=None))]
    pub fn render(&self, width: Option<usize>) -> String {
        let width = width.unwrap_or_else(console::detect_width);
        console::render(&self.locked().render(width))
    }
}

/// Spinner — `rich_rs.Spinner("Working")` with `.render(frame)`, and a
/// GIL-free background thread via `.start()` / `.stop()` (or `with`).
///
/// The thread spins in Rust without holding the GIL — the selling point over
/// rich's Python timer loop: while the spinner spins, Python is free.
#[pyclass]
pub struct Spinner {
    inner: spinner::Spinner,
    /// Frame counter for `render()`/`print()` when no frame is given.
    frame: AtomicUsize,
    thread: Mutex<Option<spinner::SpinnerThread>>,
}

impl Spinner {
    /// The next frame index (advances the internal counter).
    fn next_frame(&self) -> usize {
        self.frame.fetch_add(1, Ordering::Relaxed)
    }
}

#[pymethods]
impl Spinner {
    /// The `dots` spinner (rich's default braille frames) labelled `text`.
    #[new]
    #[pyo3(signature = (text=""))]
    pub fn new(text: &str) -> Self {
        Self {
            inner: spinner::Spinner::new("dots", text),
            frame: AtomicUsize::new(0),
            thread: Mutex::new(None),
        }
    }

    /// Number of frames in the frame set.
    #[getter]
    pub fn frame_count(&self) -> usize {
        self.inner.frame_count()
    }

    /// The label text.
    #[getter]
    pub fn text(&self) -> &str {
        self.inner.text()
    }

    /// Render frame `i` to an ANSI string; `frame=None` advances an internal
    /// counter, so repeated calls animate.
    #[pyo3(signature = (frame=None))]
    pub fn render(&self, frame: Option<usize>) -> String {
        let i = frame.unwrap_or_else(|| self.frame.fetch_add(1, Ordering::Relaxed));
        console::render(&self.inner.render_frame(i))
    }

    /// Start the background thread (it spins without holding the GIL).
    pub fn start(&self) {
        let mut guard = self.thread.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_none_or(|t| t.is_finished()) {
            let thread = spinner::SpinnerThread::spawn(stdout_shared(), self.inner.clone());
            thread.start();
            *guard = Some(thread);
        }
    }

    /// Stop the background thread and join it.
    pub fn stop(&self) {
        let mut guard = self.thread.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut thread) = guard.take() {
            thread.stop();
        }
    }

    /// True while the background thread is spinning.
    #[getter]
    pub fn running(&self) -> bool {
        self.thread
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|t| t.is_running())
    }

    /// `with rich_rs.Spinner("Working") as spinner:` — start/stop around a block.
    pub fn __enter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf.start();
        slf
    }

    /// Ends the block: stop the thread.
    pub fn __exit__(
        &self,
        _exc_type: &Bound<'_, PyAny>,
        _exc_value: &Bound<'_, PyAny>,
        _exc_tb: &Bound<'_, PyAny>,
    ) {
        self.stop();
    }
}

/// Live — `rich_rs.Live(width)` holding renderables, with an ANSI-diff
/// refresh and a GIL-free background refresh thread.
///
/// Add [`ProgressBar`]s (shared — advances from Python are visible to the
/// driver), [`Spinner`]s, [`Table`]s (snapshots), or markup text.
#[pyclass]
pub struct Live {
    inner: Arc<Mutex<live::Live>>,
    driver: Mutex<Option<live::LiveDriver>>,
}

#[pymethods]
impl Live {
    /// An empty live display at `width` columns (default: detected).
    #[new]
    #[pyo3(signature = (width=None))]
    pub fn new(width: Option<usize>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(live::Live::new(
                width.unwrap_or_else(console::detect_width),
            ))),
            driver: Mutex::new(None),
        }
    }

    /// Add a renderable: ProgressBar (shared), Spinner, Table (snapshot),
    /// or rich markup text.
    pub fn add(&self, obj: &Bound<'_, PyAny>) -> PyResult<()> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(bar) = obj.cast::<ProgressBar>() {
            let bar = bar.try_borrow()?;
            inner.add(live::LiveRenderable::Progress(Arc::clone(&bar.inner)));
            return Ok(());
        }
        if let Ok(spinner) = obj.cast::<Spinner>() {
            let spinner = spinner.try_borrow()?;
            inner.add(live::LiveRenderable::spinner(spinner.inner.clone()));
            return Ok(());
        }
        if let Ok(table) = obj.cast::<Table>() {
            let table = table.try_borrow()?;
            inner.add(live::LiveRenderable::table(table.inner.clone()));
            return Ok(());
        }
        if let Ok(text) = obj.extract::<String>() {
            inner.add(live::LiveRenderable::text(text));
            return Ok(());
        }
        Err(PyTypeError::new_err(
            "add expects ProgressBar, Spinner, Table, or str",
        ))
    }

    /// Render the current frame (no diff codes, no write).
    #[pyo3(signature = (width=None))]
    pub fn render(&self, width: Option<usize>) -> String {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.render_frame(width)
    }

    /// The diffed frame: cursor-home, clear-below, rewrite — exactly what
    /// [`refresh`] and the driver thread write.
    #[pyo3(signature = (width=None))]
    pub fn diff(&self, width: Option<usize>) -> String {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.diff_string(width)
    }

    /// Refresh: write the diffed frame to stdout (rich's `live.refresh()`).
    pub fn refresh(&self) -> PyResult<()> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let frame = inner.diff_string(None);
        let mut out = io::stdout();
        out.write_all(frame.as_bytes())?;
        out.flush()?;
        Ok(())
    }

    /// Start the background refresh thread (GIL-free) at
    /// `refresh_per_second` (rich's default: 4).
    #[pyo3(signature = (refresh_per_second=None))]
    pub fn start(&self, refresh_per_second: Option<f64>) {
        let mut guard = self.driver.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_none_or(|d| d.is_finished()) {
            let driver = live::LiveDriver::spawn(Arc::clone(&self.inner), stdout_shared());
            driver.start(refresh_per_second);
            *guard = Some(driver);
        }
    }

    /// Stop the refresh thread and join it.
    pub fn stop(&self) {
        let mut guard = self.driver.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(mut driver) = guard.take() {
            driver.stop();
        }
    }

    /// True while the refresh thread is running.
    #[getter]
    pub fn running(&self) -> bool {
        self.driver
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|d| d.is_running())
    }

    /// `with rich_rs.Live() as live:` — start/stop the driver around a block.
    pub fn __enter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf.start(None);
        slf
    }

    /// Ends the block: stop the driver.
    pub fn __exit__(
        &self,
        _exc_type: &Bound<'_, PyAny>,
        _exc_value: &Bound<'_, PyAny>,
        _exc_tb: &Bound<'_, PyAny>,
    ) {
        self.stop();
    }
}

/// Highlight `code` in `language`, returning the ANSI-styled string.
///
/// Standalone alternative to [`Console::print_code`]: highlight with the
/// embedded `base16-ocean.dark` theme, render, and hand back the string so
/// callers can embed it anywhere.
#[pyfunction]
pub fn highlight(code: &str, language: &str) -> String {
    syntax::highlight_to_ansi(code, language)
}

/// Markdown — `rich_rs.Markdown(source)` with `.render(width)`.
///
/// Parses with comrak and renders through the engine, mirroring rich's
/// `Markdown`: headings, emphasis, lists, quotes, links, code fences, GFM
/// tables. [`Console::print`] accepts a `Markdown` directly.
#[pyclass]
pub struct Markdown {
    source: String,
}

#[pymethods]
impl Markdown {
    /// Create a markdown document from `source`.
    #[new]
    pub fn new(source: &str) -> Self {
        Self {
            source: source.to_string(),
        }
    }

    /// Render to an ANSI string at `width` columns.
    pub fn render(&self, width: usize) -> String {
        console::render(&markdown::parse(&self.source, width))
    }
}

impl Default for Markdown {
    fn default() -> Self {
        Self::new("")
    }
}

/// Prompt — `rich_rs.Prompt()` with `.ask()`, `.confirm()`, `.ask_path()`.
///
/// Reads stdin (the same fd `sys.stdin` wraps) and writes prompts and echoed
/// answers to stdout. Mirrors rich's `Prompt` / `Confirm`; `ask_path` adds
/// `~` expansion and exists-validation.
#[pyclass]
pub struct Prompt {
    inner: prompt::Prompt,
}

#[pymethods]
impl Prompt {
    /// Create a prompt reading stdin and writing stdout.
    #[new]
    pub fn new() -> Self {
        Self {
            inner: prompt::Prompt::stdin(),
        }
    }

    /// Ask `question` and return the answer.
    ///
    /// `default` answers empty input; `choices` restricts the answer
    /// (case-insensitive — the canonical choice is returned); `validate` is
    /// a callable taking the answer and returning truthy when valid.
    #[pyo3(signature = (question, default=None, choices=None, validate=None))]
    pub fn ask(
        &mut self,
        question: &str,
        default: Option<String>,
        choices: Option<Vec<String>>,
        validate: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<String> {
        match validate {
            Some(callable) => {
                let check = |answer: &str| -> bool {
                    callable
                        .call1((answer,))
                        .map(|result| result.is_truthy().unwrap_or(false))
                        .unwrap_or(false)
                };
                Ok(self.inner.ask(
                    question,
                    default.as_deref(),
                    choices.as_deref(),
                    Some(&check),
                ))
            }
            None => Ok(self
                .inner
                .ask(question, default.as_deref(), choices.as_deref(), None)),
        }
    }

    /// Ask a yes/no question (rich's `Confirm`): `y`/`n`, case-insensitive.
    #[pyo3(signature = (question, default=true))]
    pub fn confirm(&mut self, question: &str, default: bool) -> bool {
        self.inner.confirm(question, default)
    }

    /// Ask for a path: a leading `~` expands to `$HOME`; the path must
    /// exist. Returns the expanded path.
    #[pyo3(signature = (question, default=None))]
    pub fn ask_path(&mut self, question: &str, default: Option<String>) -> String {
        self.inner.ask_path(question, default.as_deref())
    }
}

impl Default for Prompt {
    fn default() -> Self {
        Self::new()
    }
}

/// Render `source` markdown to an ANSI string at `width` columns.
///
/// Standalone alternative to [`Console::print`]: parse with comrak, render
/// through the engine, and hand back the string.
#[pyfunction]
#[pyo3(signature = (source, width = 80))]
pub fn render_markdown(source: &str, width: usize) -> String {
    console::render(&markdown::parse(source, width))
}

/// The `rich_rs` module.
#[pymodule]
pub fn rich_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Console>()?;
    m.add_class::<Table>()?;
    m.add_class::<ProgressBar>()?;
    m.add_class::<Spinner>()?;
    m.add_class::<Live>()?;
    m.add_class::<Markdown>()?;
    m.add_class::<Prompt>()?;
    m.add_function(wrap_pyfunction!(highlight, m)?)?;
    m.add_function(wrap_pyfunction!(render_markdown, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pyo3 surface compiles and the rust core works end to end.
    #[test]
    fn console_renders_markup() {
        let out = console::render(&markup::parse("[bold red]hello[/] world"));
        assert!(out.contains("hello"));
        assert!(out.contains("world"));
        assert!(out.contains("\x1b[1;31m"));
    }
}
