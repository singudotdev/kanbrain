//! Data format versions and migrations. A brain's files (entries, `tags.md`, `last-id`, a project's cards and
//! registry) follow a format numbered in its `format` file, [`FORMAT`] for those this version writes. Formats
//! change only with a migration, which brings a brain from the one before: when a brain is opened to be changed,
//! and for every registered brain on `kb update`, the migrations it lacks run in order, under its write lock,
//! after a copy of it goes to the user's cache. A brain in a newer format than this version knows is refused
//! entirely, read or written: an older `kb` reading a teammate's `.brain/` from git would misread what it doesn't
//! know, and rewriting it would lose it.
//!
//! To change the format: add the step to [`MIGRATIONS`], bump [`FORMAT`], add a fixture of the old format to the
//! tests, and say so in the release notes. A step is never removed, since a brain may skip versions, and works on
//! the files' text rather than today's types, which later formats change.

use crate::store::{self, Store};
use anyhow::{Context, Result};
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The data format this version reads and writes.
pub const FORMAT: u32 = 1;

/// The file beside a brain's entries holding its format. A brain without one is format 1: from before formats
/// were numbered, which the first format is.
pub const FORMAT_FILE: &str = "format";

/// One step from a format to the next.
pub struct Migration {
    /// The format it brings a brain to, from the one before.
    pub to: u32,
    /// What it changes, as `kb update` reports it.
    pub what: &'static str,
    /// Changes the brain's files. It runs under the brain's write lock, once: the format is written after it.
    pub run: fn(&Store) -> Result<()>,
}

/// Every step, in order: `MIGRATIONS[i]` brings a brain from format `i + 1` to `i + 2`.
pub const MIGRATIONS: &[Migration] = &[];

// One step for each format after the first, each to the format after its index's: `migrate` takes the steps up to
// FORMAT by slicing, so a bumped FORMAT without its step (or a step without the bump) fails the build here rather
// than panic on a user's brain.
const _: () = {
    assert!(MIGRATIONS.len() == (FORMAT - 1) as usize, "MIGRATIONS needs one step per format after the first");
    let mut i = 0;
    while i < MIGRATIONS.len() {
        assert!(MIGRATIONS[i].to as usize == i + 2, "MIGRATIONS[i] brings a brain to format i + 2");
        i += 1;
    }
};

/// A brain in a format newer than [`FORMAT`]: written by a newer kanbrain, so this one leaves it alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooNew {
    /// The brain's folder.
    pub dir: PathBuf,
    /// Its format.
    pub format: u32,
}

impl fmt::Display for TooNew {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} was written by a newer kanbrain (data format {}; this one knows up to {FORMAT}): update it with \
             `kb update`",
            self.dir.display(),
            self.format
        )
    }
}

impl std::error::Error for TooNew {}

/// The format of the brain in `dir`.
pub fn format_of(dir: &Path) -> Result<u32> {
    let path = dir.join(FORMAT_FILE);
    match store::read_text(&path) {
        // Formats count from 1: a 0 would have migrations start before the first.
        Ok(text) => text
            .trim()
            .parse()
            .ok()
            .filter(|&format| format >= 1)
            .with_context(|| format!("{} isn't a format number", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(1),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Refuses, with [`TooNew`], a brain in a format newer than [`FORMAT`].
pub fn check(dir: &Path) -> Result<()> {
    match format_of(dir)? {
        format if format > FORMAT => Err(TooNew { dir: dir.to_path_buf(), format }.into()),
        _ => Ok(()),
    }
}

/// Refuses, with [`TooNew`], a brain a newer kanbrain wrote, which nothing may be written for: not its entries, nor
/// its card, the repository's agent files around it or its links to the project's other repositories. Only that: a
/// brain whose format can't be read (a damaged `format` file) is left to what opens it to say.
pub(crate) fn refuse_too_new(dir: &Path) -> Result<()> {
    match check(dir) {
        Err(e) if e.is::<TooNew>() => Err(e),
        _ => Ok(()),
    }
}

/// Whether [`refuse_too_new`] refuses the brain in `dir`.
pub(crate) fn too_new(dir: &Path) -> bool {
    refuse_too_new(dir).is_err()
}

/// Brings the brain in `store` to [`FORMAT`], and returns what it did, one line each; nothing for a brain already
/// there.
pub fn migrate(store: &Store) -> Result<Vec<String>> {
    migrate_with(store, MIGRATIONS, FORMAT)
}

/// [`migrate`], with the steps and the format they lead to given, so tests can run steps of their own.
fn migrate_with(store: &Store, migrations: &[Migration], target: u32) -> Result<Vec<String>> {
    let dir = store.dir();
    let behind = |format: u32| -> Result<bool> {
        if format > target {
            return Err(TooNew { dir: dir.to_path_buf(), format }.into());
        }
        Ok(format < target)
    };
    if !behind(format_of(dir)?)? {
        return Ok(Vec::new());
    }
    let _lock = store.lock()?;
    // Again under the lock: another `kb` may have migrated it meanwhile.
    let from = format_of(dir)?;
    if !behind(from)? {
        return Ok(Vec::new());
    }
    let backup = back_up(dir, from, target)?;
    let mut done = vec![format!("backed up {} to {} before migrating it", dir.display(), backup.display())];
    for step in &migrations[(from - 1) as usize..(target - 1) as usize] {
        (step.run)(store).with_context(|| format!("migrating {} to format {}", dir.display(), step.to))?;
        store::write_file(&dir.join(FORMAT_FILE), &format!("{}\n", step.to))?;
        done.push(format!("migrated {} to data format {}: {}", dir.display(), step.to, step.what));
    }
    Ok(done)
}

/// Copies the brain in `dir`, every file and folder in it, to `<cache>/kanbrain/backups/<key>/<time>-<from>-<to>`,
/// and returns where.
fn back_up(dir: &Path, from: u32, to: u32) -> Result<PathBuf> {
    back_up_as(dir, &format!("format-{from}-to-{to}"))
}

/// [`back_up`] under `<time>-<label>`: what a change that rewrites many entries keeps first.
pub(crate) fn back_up_as(dir: &Path, label: &str) -> Result<PathBuf> {
    let at = crate::model::local(crate::model::now()).strftime("%Y%m%dT%H%M%S");
    let backup = store::cache_dir_of(dir, "backups")?.join(format!("{at}-{label}"));
    copy_dir(dir, &backup)?;
    Ok(backup)
}

/// Copies `from` into `to`, created, recursively.
fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    for entry in fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target).with_context(|| format!("copying {}", entry.path().display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/migrate.rs"]
mod tests;
