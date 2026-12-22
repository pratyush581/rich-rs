//! Prompt — interactive questions on stdin.
//!
//! [`Prompt`] reads lines from a [`BufRead`] (stdin in production — the same
//! fd python's `sys.stdin` wraps) and writes prompts and echoed answers to a
//! [`Write`]. Mirrors rich's `Prompt` / `Confirm` (rich 15's `prompt.py`):
//!
//! - the prompt line shows `question [a/b/c] (default): ` — choices in
//!   magenta bold, the default in cyan bold
//! - empty input takes the default; EOF ends the loop with it too
//! - `choices` match case-insensitively and the canonical choice is returned
//! - `validate` re-asks until the answer passes
//! - invalid input prints rich's `prompt.invalid` (red) and re-asks
//!
//! `ask_path` adds the "file dialog" rich lacks: a leading `~` expands to
//! `$HOME` and the path must exist.
//!
//! The echoed answer is written back to the output writer so piped/captured
//! runs still show what was answered; [`Prompt::stdin`] suppresses the echo
//! on a TTY (the terminal echoes as you type).

use std::io::{self, BufRead, IsTerminal, Write};

use crate::console;
use crate::segment::Segment;
use crate::style::{BasicColor, Color, Style, attr};

/// Line-oriented input for [`Prompt`].
///
/// [`BufRead`] covers the test inputs; `io::Stdin` implements `Read` and an
/// inherent `read_line` but not `BufRead`, so it gets its own impl.
pub trait LineRead: Send + Sync {
    /// Read one line (including the newline) into `buf`; `Ok(0)` = EOF.
    fn read_line(&mut self, buf: &mut String) -> io::Result<usize>;
}

impl<B: BufRead + Send + Sync> LineRead for B {
    fn read_line(&mut self, buf: &mut String) -> io::Result<usize> {
        BufRead::read_line(self, buf)
    }
}

/// `io::Stdin` adapter — Stdin implements `Read` and an inherent
/// `read_line`, but not `BufRead` (and std may add that impl later, so a
/// newtype keeps coherence happy).
struct StdinSource(io::Stdin);

impl LineRead for StdinSource {
    fn read_line(&mut self, buf: &mut String) -> io::Result<usize> {
        self.0.read_line(buf)
    }
}

/// A styled prompt loop over an input/output pair.
pub struct Prompt {
    input: Box<dyn LineRead>,
    out: Box<dyn Write + Send + Sync>,
    echo: bool,
}

/// One line of input, or end of stream.
enum Input {
    Line(String),
    Eof,
}

impl Prompt {
    /// Prompt on stdin/stdout; echoes only when stdin is not a TTY.
    pub fn stdin() -> Self {
        Self {
            input: Box::new(StdinSource(io::stdin())),
            out: Box::new(io::stdout()),
            echo: !io::stdin().is_terminal(),
        }
    }

    /// Prompt on any input/output pair; always echoes the answer.
    pub fn with_io(input: Box<dyn LineRead>, out: Box<dyn Write + Send + Sync>) -> Self {
        Self {
            input,
            out,
            echo: true,
        }
    }

    /// Ask `question` until a valid answer arrives.
    ///
    /// `choices` restricts the answer (case-insensitive; the canonical
    /// choice is returned), `validate` is an extra predicate, and empty
    /// input (or EOF) takes `default`.
    pub fn ask(
        &mut self,
        question: &str,
        default: Option<&str>,
        choices: Option<&[String]>,
        validate: Option<&dyn Fn(&str) -> bool>,
    ) -> String {
        loop {
            self.write_prompt(question, default, choices);
            match self.read() {
                Input::Eof => return self.accept(default.unwrap_or("")),
                Input::Line(line) if line.is_empty() => match default {
                    Some(d) => return self.accept(d),
                    None => {
                        self.invalid("Please enter a valid value");
                        continue;
                    }
                },
                Input::Line(line) => {
                    if let Some(choices) = choices
                        && !choices.is_empty()
                    {
                        match choices.iter().find(|c| c.eq_ignore_ascii_case(&line)) {
                            Some(c) => return self.accept(c),
                            None => {
                                self.invalid("Please select one of the available options");
                                continue;
                            }
                        }
                    }
                    if let Some(validate) = validate
                        && !validate(&line)
                    {
                        self.invalid("Please enter a valid value");
                        continue;
                    }
                    return self.accept(&line);
                }
            }
        }
    }

    /// Ask a yes/no question (rich's `Confirm`: `y`/`n`, case-insensitive).
    pub fn confirm(&mut self, question: &str, default: bool) -> bool {
        let choices = [String::from("y"), String::from("n")];
        loop {
            self.write_prompt(
                question,
                Some(if default { "y" } else { "n" }),
                Some(&choices),
            );
            match self.read() {
                Input::Eof => return self.accept_bool(default),
                Input::Line(line) if line.is_empty() => return self.accept_bool(default),
                Input::Line(line) => match line.to_ascii_lowercase().as_str() {
                    "y" => return self.accept_bool(true),
                    "n" => return self.accept_bool(false),
                    _ => {
                        self.invalid("Please enter Y or N");
                        continue;
                    }
                },
            }
        }
    }

    /// Ask for a path: a leading `~` expands to `$HOME`; the path must
    /// exist. Returns the expanded path.
    pub fn ask_path(&mut self, question: &str, default: Option<&str>) -> String {
        loop {
            self.write_prompt(question, default, None);
            let expanded = match self.read() {
                Input::Eof => {
                    let e = expand_tilde(default.unwrap_or(""));
                    return self.accept(&e);
                }
                Input::Line(line) if line.is_empty() => match default {
                    Some(d) => expand_tilde(d),
                    None => {
                        self.invalid("Please enter a valid path");
                        continue;
                    }
                },
                Input::Line(line) => expand_tilde(&line),
            };
            if std::path::Path::new(&expanded).exists() {
                return self.accept(&expanded);
            }
            self.invalid("Please enter a valid path");
        }
    }

    /// Read one trimmed line; `Ok(0)` or an error ends the stream.
    fn read(&mut self) -> Input {
        let mut buf = String::new();
        match self.input.read_line(&mut buf) {
            Ok(0) | Err(_) => Input::Eof,
            Ok(_) => Input::Line(buf.trim().to_string()),
        }
    }

    /// Write `question [choices] (default): ` styled like rich's prompts.
    fn write_prompt(&mut self, question: &str, default: Option<&str>, choices: Option<&[String]>) {
        let mut segs = Vec::new();
        segs.push(Segment::plain(question));
        if let Some(choices) = choices
            && !choices.is_empty()
        {
            let joined = choices.join("/");
            let style = Style {
                fg: Some(Color::Named(BasicColor::Magenta)),
                attrs: attr::BOLD,
                ..Style::default()
            };
            segs.push(Segment::plain(" "));
            segs.push(Segment::styled(format!("[{joined}]"), style));
        }
        if let Some(default) = default {
            let style = Style {
                fg: Some(Color::Named(BasicColor::Cyan)),
                attrs: attr::BOLD,
                ..Style::default()
            };
            segs.push(Segment::plain(" "));
            segs.push(Segment::styled(format!("({default})"), style));
        }
        segs.push(Segment::plain(": "));
        self.write_segs(&segs);
    }

    /// Print rich's `prompt.invalid` message (red) on its own line.
    fn invalid(&mut self, message: &str) {
        let style = Style {
            fg: Some(Color::Named(BasicColor::Red)),
            ..Style::default()
        };
        self.write_segs(&[Segment::styled(message, style)]);
        let _ = self.out.write_all(b"\n");
        let _ = self.out.flush();
    }

    /// Echo the accepted answer (bold) when echoing, and return it.
    fn accept(&mut self, answer: &str) -> String {
        if self.echo && !answer.is_empty() {
            let style = Style {
                attrs: attr::BOLD,
                ..Style::default()
            };
            let _ = self
                .out
                .write_all(console::render(&[Segment::styled(answer, style)]).as_bytes());
            let _ = self.out.write_all(b"\n");
            let _ = self.out.flush();
        }
        answer.to_string()
    }

    fn accept_bool(&mut self, answer: bool) -> bool {
        self.accept(if answer { "y" } else { "n" });
        answer
    }

    fn write_segs(&mut self, segs: &[Segment]) {
        let _ = self.out.write_all(console::render(segs).as_bytes());
        let _ = self.out.flush();
    }
}

/// Expand a leading `~` to `$HOME` (mirrors `os.path.expanduser`; rich has
/// no path prompt, so this is rich-rs's own addition).
fn expand_tilde(path: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if path == "~" {
        home
    } else if let Some(rest) = path.strip_prefix("~/") {
        format!("{home}/{rest}")
    } else {
        path.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[derive(Clone)]
    struct Collector(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl Write for Collector {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// Run one prompt loop over `input`, returning (answer, output).
    fn run(input: &str, ask: impl Fn(&mut Prompt) -> String) -> (String, String) {
        let collector = Collector(std::sync::Arc::new(std::sync::Mutex::new(Vec::new())));
        let mut prompt = Prompt::with_io(
            Box::new(Cursor::new(input.as_bytes().to_vec())),
            Box::new(collector.clone()),
        );
        let answer = ask(&mut prompt);
        let bytes = collector.0.lock().unwrap().clone();
        (answer, String::from_utf8(bytes).unwrap())
    }

    #[test]
    fn ask_returns_typed_value() {
        let (answer, out) = run("alice\n", |p| p.ask("Name?", None, None, None));
        assert_eq!(answer, "alice");
        assert!(out.contains("Name?"));
        assert!(out.contains("alice")); // echoed
    }

    #[test]
    fn ask_default_on_empty_input() {
        let (answer, _) = run("\n", |p| p.ask("Name?", Some("bob"), None, None));
        assert_eq!(answer, "bob");
    }

    #[test]
    fn ask_choices_canonicalize_case() {
        let (answer, out) = run("APPLE\n", |p| {
            p.ask(
                "Fruit?",
                None,
                Some(&["apple".to_string(), "pear".to_string()]),
                None,
            )
        });
        assert_eq!(answer, "apple");
        assert!(out.contains("[apple/pear]"));
        assert!(out.contains("\x1b[1;35m")); // choices magenta bold
    }

    #[test]
    fn ask_choices_invalid_reaks() {
        let (answer, out) = run("banana\napple\n", |p| {
            p.ask("Fruit?", None, Some(&["apple".to_string()]), None)
        });
        assert_eq!(answer, "apple");
        assert!(out.contains("Please select one of the available options"));
        assert!(out.contains("\x1b[31m")); // invalid red
    }

    #[test]
    fn ask_validate_reaks() {
        let (answer, _) = run("12\nabc\n", |p| {
            p.ask("Word?", None, None, Some(&|s: &str| s.chars().count() >= 3))
        });
        assert_eq!(answer, "abc");
    }

    #[test]
    fn ask_eof_uses_default() {
        let (answer, _) = run("", |p| p.ask("Name?", Some("bob"), None, None));
        assert_eq!(answer, "bob");
    }

    #[test]
    fn confirm_accepts_yn() {
        let confirm_with = |default: bool| {
            move |p: &mut Prompt| {
                if p.confirm("Sure?", default) {
                    "y".to_string()
                } else {
                    "n".to_string()
                }
            }
        };
        let (yes, _) = run("y\n", confirm_with(true));
        let (no, out) = run("N\n", confirm_with(false));
        assert_eq!(yes, "y");
        assert_eq!(no, "n");
        assert!(out.contains("(n)")); // default rendered
        assert!(out.contains("\x1b[1;36m")); // cyan bold default
    }

    #[test]
    fn confirm_invalid_reaks() {
        let (answer, out) = run("maybe\ny\n", |p| {
            if p.confirm("Sure?", false) {
                "y".to_string()
            } else {
                "n".to_string()
            }
        });
        assert_eq!(answer, "y");
        assert!(out.contains("Please enter Y or N"));
    }

    #[test]
    fn ask_path_expands_tilde() {
        let home = std::env::var("HOME").unwrap_or_default();
        let (answer, _) = run("~\n", |p| p.ask_path("File?", None));
        assert_eq!(answer, home);
    }

    #[test]
    fn ask_path_missing_reaks() {
        let dir = std::env::temp_dir();
        let existing = dir.display().to_string();
        let missing = dir.join("rich-rs-no-such-file").display().to_string();
        let (answer, out) = run(&format!("{missing}\n{existing}\n"), |p| {
            p.ask_path("File?", None)
        });
        assert_eq!(answer, existing);
        assert!(out.contains("Please enter a valid path"));
    }
}
