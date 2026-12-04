//! The review summary as Markdown for a pull request comment. Every string that came from
//! the change is an escaped inline code span: backticks replaced, `@` neutralised, control
//! and invisible characters blanked, one line, length capped. No HTML is ever written.

use std::fmt::Write as _;

use super::ReviewSummary;
use super::release_md::release;
use crate::error::{Diagnostic, Severity};

/// Longest escaped value, characters.
const FIELD_MAX: usize = 200;
/// Most findings listed.
const FINDINGS_MAX: usize = 50;
/// Longest comment, bytes (GitHub allows 65536 characters).
const COMMENT_MAX: usize = 60_000;

fn invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
}

/// `text` as one inline code span: at most `max` characters (then `…`), backticks turned
/// into `'`, `@` into a full-width `＠` so nothing mentions anyone, and control or invisible
/// characters into spaces.
#[must_use]
pub fn escape_inline(text: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if i == max {
            out.push('…');
            break;
        }
        out.push(match c {
            '`' => '\'',
            '@' => '＠',
            c if c.is_control() || invisible(c) => ' ',
            c => c,
        });
    }
    match out.trim() {
        "" => "`-`".to_owned(),
        t => format!("`{t}`"),
    }
}

pub(super) fn code(text: &str) -> String {
    escape_inline(text, FIELD_MAX)
}

/// A world name (`zaun:bot/bot@0.2.0`) as a code span that copies correctly: only a world
/// the host supports reaches a release review, so its `@` is kept when it is exactly
/// `<package>/<world>@<version>` in plain ASCII; anything else is escaped as usual.
pub(super) fn world(text: &str) -> String {
    let plain = text.len() <= 100
        && text.matches('@').count() == 1
        && !text.starts_with('@')
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b":/@.-_".contains(&b));
    if plain {
        format!("`{text}`")
    } else {
        code(text)
    }
}

pub(super) fn list(items: &[String]) -> String {
    items.iter().map(|i| code(i)).collect::<Vec<_>>().join(", ")
}

impl ReviewSummary {
    /// The comment: the bot, each new release's permission delta (new internet hosts called
    /// out), source link, provenance, size and world, then every finding.
    #[must_use]
    pub fn to_markdown(&self, diagnostics: &[Diagnostic]) -> String {
        let mut out = String::from("## Registry review\n");
        if let Some(app_id) = &self.app_id {
            let _ = write!(out, "\nBot {}", code(app_id.as_str()));
            if let Some(p) = &self.publisher {
                let _ = write!(out, " by publisher {}", code(p));
            }
            let _ = writeln!(out, "{}", if self.new_bot { " (new bot)" } else { "" });
        }
        if self.new_publisher {
            out.push_str("\nThis change adds a publisher.\n");
        }
        if !self.publisher_files.is_empty() {
            let _ = writeln!(
                out,
                "\nPublisher files changed: {}",
                list(&self.publisher_files)
            );
        }
        if !self.ownership.is_empty() {
            out.push_str("\n### Ownership changes\n\n");
            for (handle, what, value) in &self.ownership {
                let value = match (what, value.split_once(" to ")) {
                    (super::OwnershipChange::ChangesKeyStatus, Some((id, to))) => {
                        format!("{} to {}", code(id), code(to))
                    }
                    _ => code(value),
                };
                let _ = writeln!(out, "- {} {} {value}", code(handle), what.as_str());
            }
        }
        out.push_str("\nNothing in this change was run. Values in code spans come from the change or its packages.\n");
        for r in &self.releases {
            release(&mut out, r);
        }
        let errors = diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let n = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        let _ = writeln!(
            out,
            "\n### Findings: {}, {}\n",
            n(errors, "error"),
            n(diagnostics.len() - errors, "warning")
        );
        for d in diagnostics.iter().take(FINDINGS_MAX) {
            let level = if d.severity == Severity::Error {
                "error"
            } else {
                "warning"
            };
            let _ = write!(out, "- **{}** {level}: {}", d.code, code(&d.message));
            if let Some(file) = &d.file {
                let _ = write!(out, " in {}", code(file));
            }
            out.push('\n');
        }
        if out.len() > COMMENT_MAX {
            // Cut at a line end, so no code span is left open.
            let end = (0..=COMMENT_MAX).rev().find(|i| out.is_char_boundary(*i));
            let cut = end.and_then(|e| out.get(..e)).and_then(|h| h.rfind('\n'));
            let cut = cut.unwrap_or(0);
            out.truncate(cut);
            out.push_str("\n\n(truncated)\n");
        }
        out
    }
}
