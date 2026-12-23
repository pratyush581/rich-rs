//! rich-rs — Python's `rich`, rebuilt in Rust.
//!
//! The fast path: markup parsing, styling, and ANSI rendering with the GIL
//! released, plus tables, panels, trees, columns, syntax highlighting,
//! markdown, prompts, and GIL-free dynamic renderables — progress bars,
//! spinners, and live displays driven by background threads.

pub mod columns;
pub mod console;
pub mod live;
pub mod markdown;
pub mod markup;
pub mod panel;
pub mod progress;
pub mod prompt;
pub mod segment;
pub mod spinner;
pub mod style;
pub mod syntax;
pub mod table;
pub mod tree;

use std::io::{self, Write};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;

/// Console — `rich_rs.Console()` with `.print(markup)`, `.print_code(code, lang)`,
/// `.print(table | markdown | panel | tree | columns | progress_bar | spinner | live)`.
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
    /// [`Markdown`] document, a [`Panel`], a [`Tree`], a [`Columns`] layout, a
    /// [`ProgressBar`], a [`Spinner`] (its next frame), or a [`Live`] display
    /// (its current frame).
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
        if let Ok(panel) = obj.cast::<Panel>() {
            let panel = panel.try_borrow()?;
            let segments = panel.inner.render(self.inner.width);
            self.inner.write_segments(&segments);
            return Ok(());
        }
        if let Ok(t) = obj.cast::<Tree>() {
            let t = t.try_borrow()?;
            let segments = t.inner.render(self.inner.width);
            self.inner.write_segments(&segments);
            return Ok(());
        }
        if let Ok(cols) = obj.cast::<Columns>() {
            let cols = cols.try_borrow()?;
            let segments = cols.inner.render(self.inner.width);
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
            "print expects str, Table, Markdown, Panel, Tree, Columns, ProgressBar, Spinner, or Live",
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

    /// Set the title, centered above the frame; chainable.
    pub fn set_title<'a>(mut this: PyRefMut<'a, Self>, title: &str) -> PyRefMut<'a, Self> {
        this.inner.set_title(title);
        this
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

    /// Set the description label; chainable.
    pub fn set_description<'a>(this: PyRefMut<'a, Self>, description: &str) -> PyRefMut<'a, Self> {
        this.locked().set_description(description);
        this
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

/// Panel — `rich_rs.Panel(content)` with `.set_title(...)`, `.set_subtitle(...)`,
/// `.set_box("rounded"|"square")`, `.set_padding(vertical, horizontal)`,
/// `.set_width(n)`, and `.render(width)`.
///
/// Content goes through the markup engine. The frame is rich's rounded box by
/// default (`╭─╮ │ ╰─╯`), borders dim, title/subtitle bold, and CJK/emoji
/// measure double-width.
#[pyclass]
pub struct Panel {
    inner: panel::Panel,
}

#[pymethods]
impl Panel {
    /// A panel around `content` (markup-supported).
    #[new]
    pub fn new(content: &str) -> Self {
        Self {
            inner: panel::Panel::new(content),
        }
    }

    /// Centered title on the top border (bold); chainable.
    pub fn set_title<'a>(mut this: PyRefMut<'a, Self>, title: &str) -> PyRefMut<'a, Self> {
        this.inner = this.inner.clone().with_title(title);
        this
    }

    /// Centered subtitle on the bottom border (bold); chainable.
    pub fn set_subtitle<'a>(mut this: PyRefMut<'a, Self>, subtitle: &str) -> PyRefMut<'a, Self> {
        this.inner = this.inner.clone().with_subtitle(subtitle);
        this
    }

    /// Frame style: `"rounded"` (default) or `"square"`.
    pub fn set_box<'a>(mut this: PyRefMut<'a, Self>, style: &str) -> PyRefMut<'a, Self> {
        let box_style = if style.eq_ignore_ascii_case("square") {
            panel::BoxStyle::Square
        } else {
            panel::BoxStyle::Rounded
        };
        this.inner = this.inner.clone().with_box(box_style);
        this
    }

    /// Inner padding: `vertical` blank lines and `horizontal` blank cells.
    #[pyo3(signature = (vertical, horizontal=1))]
    pub fn set_padding<'a>(
        mut this: PyRefMut<'a, Self>,
        vertical: usize,
        horizontal: usize,
    ) -> PyRefMut<'a, Self> {
        this.inner = this.inner.clone().with_padding((vertical, horizontal));
        this
    }

    /// Force a panel width (default: fill the render width); chainable.
    pub fn set_width<'a>(mut this: PyRefMut<'a, Self>, width: usize) -> PyRefMut<'a, Self> {
        this.inner = this.inner.clone().with_width(width);
        this
    }

    /// Render to an ANSI string at `width` columns.
    pub fn render(&self, width: usize) -> String {
        console::render(&self.inner.render(width))
    }
}

/// Tree — `rich_rs.Tree(label)` with `.add(...)`, `.with_ascii_guide(...)`,
/// and `.render(width)`.
///
/// Children connect with rich's guide characters (`├──`, `└──`, `│`) or the
/// ASCII fallback. Add a label (`tree.add("name")`) or a pre-built subtree
/// (`tree.add(rich.Tree("sub"))` — cloned at add time); labels go through the
/// markup engine and guides render dim.
#[pyclass]
pub struct Tree {
    inner: tree::Tree,
}

#[pymethods]
impl Tree {
    /// A tree rooted at `label` (markup-supported).
    #[new]
    pub fn new(label: &str) -> Self {
        Self {
            inner: tree::Tree::new(label),
        }
    }

    /// Add a child: a label, or a pre-built [`Tree`] subtree.
    pub fn add(&mut self, child: &Bound<'_, PyAny>) -> PyResult<()> {
        if let Ok(sub) = child.cast::<Tree>() {
            let sub = sub.try_borrow()?;
            self.inner.add_tree(sub.inner.clone());
            return Ok(());
        }
        if let Ok(label) = child.extract::<String>() {
            self.inner.add(label);
            return Ok(());
        }
        Err(PyTypeError::new_err("add expects str or Tree"))
    }

    /// Use ASCII guides (`` |-- ``, `` `-- ``, `| `) instead of unicode.
    pub fn with_ascii_guide(&mut self, ascii: bool) {
        self.inner = self.inner.clone().with_ascii_guide(ascii);
    }

    /// Number of children.
    #[getter]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// True when the tree has no children.
    #[getter]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Render to an ANSI string at `width` columns (default: detected).
    #[pyo3(signature = (width=None))]
    pub fn render(&self, width: Option<usize>) -> String {
        let width = width.unwrap_or_else(console::detect_width);
        console::render(&self.inner.render(width))
    }
}

/// Columns — `rich_rs.Columns(items, equal=..., column_count=..., padding=...)`
/// with `.add(item)` and `.render(width)`.
///
/// Flows items column-first into equal-width or content-width columns,
/// truncating at the render width. Items go through the markup engine.
#[pyclass]
pub struct Columns {
    inner: columns::Columns,
}

#[pymethods]
impl Columns {
    /// Columns holding `items`; `equal` forces widest-item column widths,
    /// `column_count` fixes the count (default: auto-fill the width),
    /// `padding` spaces between columns (default 1).
    #[new]
    #[pyo3(signature = (items=None, equal=false, column_count=None, padding=1))]
    pub fn new(
        items: Option<Vec<String>>,
        equal: bool,
        column_count: Option<usize>,
        padding: usize,
    ) -> Self {
        let mut inner = match items {
            Some(items) => columns::Columns::new(items),
            None => columns::Columns::default(),
        };
        inner = inner.with_padding(padding);
        if let Some(count) = column_count {
            inner = inner.with_column_count(count);
        }
        if equal {
            inner = inner.with_equal(true);
        }
        Self { inner }
    }

    /// Append an item (markup-supported).
    pub fn add(&mut self, item: &str) {
        self.inner.add(item);
    }

    /// Number of items.
    #[getter]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// True when there are no items.
    #[getter]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Render to an ANSI string at `width` columns (default: detected).
    #[pyo3(signature = (width=None))]
    pub fn render(&self, width: Option<usize>) -> String {
        let width = width.unwrap_or_else(console::detect_width);
        console::render(&self.inner.render(width))
    }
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
    m.add_class::<Panel>()?;
    m.add_class::<Tree>()?;
    m.add_class::<Columns>()?;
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
