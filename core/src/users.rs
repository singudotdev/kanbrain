//! A board's users: the people who act on it or are assigned to its tasks, listed by name, once each whatever the
//! case. The list belongs to a project (or to the central brain, as project `central`) and is kept in the central
//! brain, in `projects/NAME.users` beside the project's card: an additive file, which versions without users never
//! read, where a line in the card itself would show in the description they print.
//!
//! A name is a user when it is in the list, whatever the tasks say. Adding a user (`kb comment --as`, `kb assign`,
//! `kb user add`, the app) puts it in; deleting one only takes its entry out, so tasks, comments and activity keep the
//! name, and the name can be created again. Renaming one replaces the entry and every reference to the name, in all the
//! repositories of the project, as [`Brain::rename_person`] does in each.

use crate::api::ApiError;
use crate::brain::Brain;
use crate::model::{infallible, one_name, same_name};
use crate::projects::{self, CENTRAL};
use crate::store::{self, Store};
use anyhow::{Context, Result};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The users of `project` (`central` for the central brain), as first typed, in the order they were added; none when
/// it has no list.
pub fn list(central: &Path, project: &str) -> Vec<String> {
    let text = store::read_text(&projects::users_path(central, project)).unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for name in text.lines().filter_map(|line| line.strip_prefix("- ")).map(str::trim) {
        if !name.is_empty() && !names.iter().any(|n| same_name(n, name)) {
            names.push(name.to_string());
        }
    }
    names
}

/// Whether `project` has a list at all, even an empty one: `kb init --all` makes it once.
pub fn exists(central: &Path, project: &str) -> bool {
    projects::users_path(central, project).is_file()
}

/// Whether `name` is one of `project`'s users, whatever its case.
pub fn has(central: &Path, project: &str, name: &str) -> bool {
    list(central, project).iter().any(|user| same_name(user, name))
}

/// Writes the list of `project`.
fn save(central: &Path, project: &str, names: &[String]) -> Result<()> {
    let mut text = format!("# Users of {project}\n\n");
    for name in names {
        infallible(writeln!(text, "- {name}"));
    }
    store::write_file(&projects::users_path(central, project), &text)
}

/// The central brain's write lock, held while the list is read and written back.
fn lock(central: &Path) -> Result<store::BrainLock> {
    Store::at(central)?.lock()
}

/// Makes `name` (one name, as typed) a user of `project` if it isn't one; returns whether it was added. What
/// `--as` and `assign` do, so that whoever acts or is assigned is a user.
pub fn add(central: &Path, project: &str, name: &str) -> Result<bool> {
    let name = one_name(name).ok_or_else(|| ApiError::BadName(name.to_string()))?;
    let _lock = lock(central)?;
    let mut names = list(central, project);
    if names.iter().any(|n| same_name(n, &name)) {
        return Ok(false);
    }
    names.push(name);
    save(central, project, &names)?;
    Ok(true)
}

/// Creates the user `name` of `project`, which is refused if it already is one, whatever the case.
pub fn create(central: &Path, project: &str, name: &str) -> Result<()> {
    let name = one_name(name).ok_or_else(|| ApiError::BadName(name.to_string()))?;
    if has(central, project, &name) {
        return Err(ApiError::PersonExists(name).into());
    }
    add(central, project, &name).map(drop)
}

/// Takes the user `name` out of `project`'s list, and nothing else: whatever refers to the name stays as it is.
pub fn delete(central: &Path, project: &str, name: &str) -> Result<()> {
    let _lock = lock(central)?;
    let mut names = list(central, project);
    let before = names.len();
    names.retain(|n| !same_name(n, name));
    if names.len() == before {
        return Err(ApiError::NoUser(name.to_string()).into());
    }
    save(central, project, &names)
}

/// Makes the list of `project` from `names` (as typed, once each whatever the case) if it has none; returns whether it
/// did. What `kb init --all` does with the names tasks and comments already use, the one time.
pub fn seed(central: &Path, project: &str, names: &[String]) -> Result<bool> {
    let _lock = lock(central)?;
    if exists(central, project) {
        return Ok(false);
    }
    let mut once: Vec<String> = Vec::new();
    for name in names {
        if !once.iter().any(|n| same_name(n, name)) {
            once.push(name.clone());
        }
    }
    save(central, project, &once)?;
    Ok(true)
}

/// Whether `old` can be renamed `new` in `project`: `old` is a user, `new` is one name that is no user's (`old`'s own
/// name in another case is fine). Returns `new` as it will be written.
pub fn check_rename(central: &Path, project: &str, old: &str, new: &str) -> Result<String> {
    let new = one_name(new).ok_or_else(|| ApiError::BadName(new.to_string()))?;
    let names = list(central, project);
    if !names.iter().any(|n| same_name(n, old)) {
        return Err(ApiError::NoUser(old.to_string()).into());
    }
    if !same_name(old, &new) && names.iter().any(|n| same_name(n, &new)) {
        return Err(ApiError::PersonExists(new).into());
    }
    Ok(new)
}

/// Renames `old` to `new` in the list of `project`, where the name is: nothing happens to the list without it. The new
/// name must be no one else's in it. Returns whether the list changed.
pub fn replace(central: &Path, project: &str, old: &str, new: &str) -> Result<bool> {
    let new = one_name(new).ok_or_else(|| ApiError::BadName(new.to_string()))?;
    let _lock = lock(central)?;
    let mut names = list(central, project);
    let Some(at) = names.iter().position(|n| same_name(n, old)) else { return Ok(false) };
    if !same_name(old, &new) && names.iter().any(|n| same_name(n, &new)) {
        return Err(ApiError::PersonExists(new).into());
    }
    if names[at] == new {
        return Ok(false);
    }
    names[at] = new;
    save(central, project, &names)?;
    Ok(true)
}

/// The brains of `project`'s repositories whose folders are there (the central brain for `central`).
fn brains_of(central: &Path, project: &str) -> Result<Vec<PathBuf>> {
    if project == CENTRAL {
        return Ok(vec![central.to_path_buf()]);
    }
    Ok(projects::load(central)?.into_iter().filter(|r| r.project == project && r.dir.is_dir()).map(|r| r.dir).collect())
}

/// Renames the user `old` to `new`: the new name replaces the old in every task's people, every comment's author and
/// the activity naming them, in all the repositories of `project`, each after a backup of what it changes (see
/// [`Brain::rename_person`]), then in the list. `new` is checked first ([`check_rename`]). The list goes last, so a
/// rename that stops halfway is run again as it was. Returns how many entries changed.
pub fn rename(central: &Path, project: &str, old: &str, new: &str) -> Result<usize> {
    let new = check_rename(central, project, old, new)?;
    let mut changed = 0;
    for dir in brains_of(central, project)? {
        let store = Store::at(&dir)?;
        let _lock = store.lock()?;
        let mut brain = Brain::open(store).with_context(|| format!("opening {}", dir.display()))?;
        changed += brain.rename_person(old, &new).with_context(|| format!("renaming in {}", dir.display()))?;
    }
    replace(central, project, old, &new)?;
    Ok(changed)
}

/// The names the tasks and comments of `project`'s repositories use, once each whatever the case, as
/// [`Brain::all_names`] says them: what `kb init --all` makes the first list of. A brain that can't be read adds none.
pub fn names_in_use(central: &Path, project: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for dir in brains_of(central, project).unwrap_or_default() {
        let Ok(brain) = Store::at(&dir).and_then(Brain::read_only) else { continue };
        for name in brain.all_names() {
            if !names.iter().any(|n| same_name(n, &name)) {
                names.push(name);
            }
        }
    }
    names
}

#[cfg(test)]
#[path = "../tests/users.rs"]
mod tests;
