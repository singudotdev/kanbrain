//! A brain's settings, kept in its `settings` file and committed with it: `key: value` lines, one per setting. A
//! brain without the file has none set, and an older version never reads it, so it isn't part of the data format's
//! version. What this version doesn't read (a newer one's setting, or a value it can't understand) is kept as
//! written, so saving a setting never drops another.
//!
//! ```text
//! archive-after: 30d
//! docs-links: on
//! import-limit: 50MB
//! ```

use crate::model::{fmt_setting_age, infallible, parse_age};
use jiff::SignedDuration;
use std::fmt::Write;

/// The key `archive_after` is written under.
const ARCHIVE_AFTER: &str = "archive-after";
/// The key `docs_links` is written under.
const DOCS_LINKS: &str = "docs-links";

/// The key `import_limit` is written under.
const IMPORT_LIMIT: &str = "import-limit";

/// The largest file `kb attach --import` copies into a brain unless its settings say another size: 50 MB (see
/// [`parse_size`] for the unit).
pub const DEFAULT_IMPORT_LIMIT: u64 = 50 * MB;

/// Bytes in a `KB`, as [`parse_size`] counts.
const KB: u64 = 1024;
/// Bytes in a `MB`.
const MB: u64 = 1024 * KB;
/// Bytes in a `GB`.
const GB: u64 = 1024 * MB;

/// What a brain's `settings` file holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Settings {
    /// `archive-after`: done tasks last changed longer ago than this count as archived; `None` archives none that way.
    pub archive_after: Option<SignedDuration>,
    /// `docs-links: on`: the agent section `kb init` writes also asks agents to base what they write on official
    /// documentation and link it. Off unless set, as it is the user's preference, not kanbrain's.
    pub docs_links: bool,
    /// `import-limit`: the most bytes a file imported into the brain's `assets/` may have; `None`:
    /// [`DEFAULT_IMPORT_LIMIT`].
    pub import_limit: Option<u64>,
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
            let limit = (key == IMPORT_LIMIT).then_some(value).and_then(parse_size);
            match (key, value, age) {
                (_, _, Some(age)) => settings.archive_after = Some(age),
                _ if limit.is_some() => settings.import_limit = limit,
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
        if let Some(limit) = self.import_limit {
            infallible(writeln!(out, "{IMPORT_LIMIT}: {}", fmt_size(limit)));
        }
        for line in &self.unknown {
            infallible(writeln!(out, "{line}"));
        }
        out
    }
}

/// A size as a number of bytes: digits, then `B`, `KB`, `MB` or `GB` in any case (a space between is fine), where a KB
/// is 1024 bytes. Zero isn't a size.
pub fn parse_size(value: &str) -> Option<u64> {
    let value = value.trim();
    let digits = value.find(|c: char| !c.is_ascii_digit()).unwrap_or(value.len());
    let (number, unit) = value.split_at(digits);
    let each = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "kb" => KB,
        "mb" => MB,
        "gb" => GB,
        _ => return None,
    };
    number.parse::<u64>().ok()?.checked_mul(each).filter(|size| *size > 0)
}

/// A size as [`parse_size`] reads it, in the largest unit it's a whole number of: `50MB`, `512KB`, `1500B`.
pub fn fmt_size(size: u64) -> String {
    match size {
        s if s % GB == 0 => format!("{}GB", s / GB),
        s if s % MB == 0 => format!("{}MB", s / MB),
        s if s % KB == 0 => format!("{}KB", s / KB),
        s => format!("{s}B"),
    }
}

#[cfg(test)]
#[path = "../tests/settings.rs"]
mod tests;
