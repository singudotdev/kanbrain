//! A brain's settings, kept in its `settings` file and committed with it: `key: value` lines, one per setting. A
//! brain without the file has none set, and an older version never reads it, so it isn't part of the data format's
//! version. What this version doesn't read (a newer one's setting, or a value it can't understand) is kept as
//! written, so saving a setting never drops another.
//!
//! ```text
//! archive-after: 30d
//! docs-links: on
//! ```

use crate::model::{fmt_setting_age, infallible, parse_age};
use jiff::SignedDuration;
use std::fmt::Write;

/// The key `archive_after` is written under.
const ARCHIVE_AFTER: &str = "archive-after";
/// The key `docs_links` is written under.
const DOCS_LINKS: &str = "docs-links";

/// What a brain's `settings` file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Settings {
    /// `archive-after`: done tasks last changed longer ago than this count as archived; `None` archives none that way.
    pub archive_after: Option<SignedDuration>,
    /// `docs-links: on`: the agent section `kb init` writes also asks agents to base what they write on official
    /// documentation and link it. Off unless set, as it is the user's preference, not kanbrain's.
    pub docs_links: bool,
    /// The lines this version doesn't read, in file order, written back after the others.
    unknown: Vec<String>,
}

impl Settings {
    /// Reads a `settings` file's text.
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let (key, value) = line.split_once(':').map_or((line, ""), |(key, value)| (key.trim(), value.trim()));
            let age = (key == ARCHIVE_AFTER).then_some(value).and_then(parse_age).filter(|a| *a > SignedDuration::ZERO);
            match (key, value, age) {
                (_, _, Some(age)) => settings.archive_after = Some(age),
                (DOCS_LINKS, "on", _) => settings.docs_links = true,
                (DOCS_LINKS, "off", _) => {}
                _ => settings.unknown.push(line.to_string()),
            }
        }
        settings
    }

    /// The file's text: empty when nothing is set.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        if let Some(after) = self.archive_after {
            infallible(writeln!(out, "{ARCHIVE_AFTER}: {}", fmt_setting_age(after)));
        }
        if self.docs_links {
            infallible(writeln!(out, "{DOCS_LINKS}: on"));
        }
        for line in &self.unknown {
            infallible(writeln!(out, "{line}"));
        }
        out
    }
}

#[cfg(test)]
#[path = "../tests/settings.rs"]
mod tests;
