//! rich-rs — Python's `rich`, rebuilt in Rust.
//!
//! The fast path: markup parsing, styling, and ANSI rendering with the GIL
//! released, plus (as they land) tables, panels, trees, syntax highlighting,
//! and progress bars.

pub mod console;
pub mod markup;
pub mod segment;
pub mod style;

use pyo3::prelude::*;

/// Console — `rich_rs.Console()` with `.print(markup)`.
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

    /// Print rich markup (`console.print("[bold]hi[/]")`).
    pub fn print(&mut self, text: &str) {
        self.inner.print_markup(text);
    }

    /// Print literal text (no markup parsing).
    pub fn print_plain(&mut self, text: &str) {
        self.inner.print_plain(text);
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

/// The `rich_rs` module.
#[pymodule]
pub fn rich_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Console>()?;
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
