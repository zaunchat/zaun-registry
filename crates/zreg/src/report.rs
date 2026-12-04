//! What a command found and printed: findings, lines for people, and fields for
//! `--format json`. Every string printed passes through [`clean`], because findings carry
//! text from the change under review: no control character, escape sequence or line break
//! reaches the terminal or a CI log, so a finding cannot forge a line of its own.

use std::io::IsTerminal;

use serde_json::{Map, Value};
use zaun_registry::{Diagnostic, Severity};

use crate::Format;

/// Exit status when every check passed.
pub const OK: u8 = 0;
/// Exit status when a check refused.
pub const REFUSED: u8 = 1;

/// What a command reports.
#[derive(Debug, Default)]
pub struct Outcome {
    /// Every finding, in order.
    pub diagnostics: Vec<Diagnostic>,
    /// Lines for people (text format), printed to standard output after the findings.
    lines: Vec<String>,
    /// Notes for people (text format), printed to standard error after the findings.
    notes: Vec<String>,
    /// Fields of the JSON object (JSON format), next to `ok` and `diagnostics`.
    data: Map<String, Value>,
}

impl Outcome {
    /// An empty outcome.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a line for people.
    pub fn line(&mut self, text: impl Into<String>) {
        self.lines.push(text.into());
    }

    /// Adds a note for people, on standard error (text format only).
    pub fn note(&mut self, text: impl Into<String>) {
        self.notes.push(text.into());
    }

    /// Adds a JSON field.
    pub fn field(&mut self, key: &str, value: impl Into<Value>) {
        self.data.insert(key.to_owned(), value.into());
    }

    /// Adds findings.
    pub fn extend(&mut self, found: impl IntoIterator<Item = Diagnostic>) {
        self.diagnostics.extend(found);
    }

    /// Whether no finding is an error.
    pub fn ok(&self) -> bool {
        !zaun_registry::validate::has_errors(&self.diagnostics)
    }

    /// Prints everything in `format` and returns the exit status.
    pub fn print(self, format: Format) -> u8 {
        let ok = self.ok();
        match format {
            Format::Text => {
                let colour = colour();
                for d in &self.diagnostics {
                    eprintln!("{}", render(d, colour));
                }
                for note in &self.notes {
                    eprintln!("{}", clean(note));
                }
                for line in &self.lines {
                    println!("{}", clean(line));
                }
            }
            Format::Json => {
                let mut map = Map::new();
                map.insert("ok".to_owned(), Value::Bool(ok));
                let found = serde_json::to_value(&self.diagnostics).unwrap_or(Value::Null);
                map.insert("diagnostics".to_owned(), found);
                map.extend(self.data);
                println!("{}", Value::Object(map));
            }
        }
        if ok { OK } else { REFUSED }
    }
}

/// Whether to colour: standard error is a terminal and `NO_COLOR` is unset or empty.
fn colour() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

/// `n` and the noun for it: `1 bot`, `2 bots`, `0 bots`. `many` is the plural (`registries`).
pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `error[E-CODE] <file>: <message>` and an indented `hint:` line.
pub fn render(d: &Diagnostic, colour: bool) -> String {
    let (level, paint) = match d.severity {
        Severity::Error => ("error", "\x1b[1;31m"),
        Severity::Warning => ("warning", "\x1b[1;33m"),
    };
    let head = if colour {
        format!("{paint}{level}[{}]\x1b[0m", d.code)
    } else {
        format!("{level}[{}]", d.code)
    };
    let file = d
        .file
        .as_deref()
        .map(|f| format!(" {}", clean(f)))
        .unwrap_or_default();
    format!(
        "{head}{file}: {}\n  hint: {}",
        clean(&d.message),
        clean(&d.hint)
    )
}

fn invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
}

/// `text` on one line with control and invisible characters (escape, carriage return, line
/// breaks, bidirectional overrides) replaced by spaces.
pub fn clean(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || invisible(c) {
                ' '
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use zaun_registry::ErrorCode;

    #[test]
    fn findings_cannot_break_lines_or_emit_escapes() {
        let d = Diagnostic::error(ErrorCode::Parse, "bad\n::error::forged\x1b[2J")
            .in_file("bots/a\r\u{202e}b");
        let shown = render(&d, false);
        assert_eq!(
            shown,
            "error[E-PARSE] bots/a  b: bad ::error::forged [2J\n  hint: Fix the file so it matches its format: https://github.com/zaunchat/zaun-registry/tree/main/schemas"
        );
        assert!(render(&d, true).starts_with("\x1b[1;31merror[E-PARSE]\x1b[0m"));
    }

    #[test]
    fn one_of_a_thing_is_singular() {
        assert_eq!(count(1, "bot", "bots"), "1 bot");
        assert_eq!(count(0, "bot", "bots"), "0 bots");
        assert_eq!(count(2, "registry", "registries"), "2 registries");
    }
}
