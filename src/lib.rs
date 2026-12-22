//! rich-rs — Python's `rich`, rebuilt in Rust.
//!
//! The fast path: markup parsing, styling, and ANSI rendering with the GIL
//! released, plus tables and syntax highlighting.

pub mod console;
pub mod markdown;
pub mod markup;
pub mod prompt;
pub mod segment;
pub mod style;
pub mod syntax;
pub mod table;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;

/// Console — `rich_rs.Console()` with `.print(markup)`, `.print_code(code, lang)`,
/// and `.print(table)`.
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

    /// Print rich markup (`console.print("[bold]hi[/]")`), a [`Table`], or
    /// a [`Markdown`] document.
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
        if let Ok(text) = obj.extract::<String>() {
            self.inner.print_markup(&text);
            return Ok(());
        }
        Err(PyTypeError::new_err(
            "print expects str, Table, or Markdown",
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
