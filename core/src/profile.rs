//! The app's profile: who the person using the kanban app is. Kept per user in the app's state folder, not in a
//! brain, where both the app (which makes and renames it) and `kb profile` (which prints and sets it) reach it.

use crate::model::{one_name, same_name};
use anyhow::{Context, Result, bail};
use std::io;
use std::path::{Path, PathBuf};

/// The file in the app's folder: the name on the first line, then the names it had before, one a line.
const FILE: &str = "profile";

/// The name the app's user goes by, and the names it had before: those stay in what was written, so the app doesn't
/// let anyone else take them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The name now.
    pub name: String,
    /// The names it had, which a rename in the app can't take again.
    pub before: Vec<String>,
}

impl Profile {
    /// The profile after it is renamed to `name`: the name it had joins those before, unless it is the same name in
    /// another case, and `name` is no longer one of them.
    #[must_use]
    pub fn renamed(self, name: &str) -> Self {
        let mut before = self.before;
        before.push(self.name);
        before.retain(|old| !same_name(old, name));
        before.dedup_by(|a, b| same_name(a, b));
        Self { name: name.to_string(), before }
    }
}

/// `kanbrain-app` in the state folder (`$XDG_STATE_HOME`, `~/.local/state`), else in the local data folder (macOS
/// and Windows have no state folder). Not `kanbrain`: on macOS the local data folder is the data folder, whose
/// `kanbrain` is the central brain. The app keeps what it remembers there, the profile among it.
#[cfg(not(test))]
pub fn app_folder() -> Option<PathBuf> {
    dirs::state_dir().or_else(dirs::data_local_dir).map(|dir| dir.join("kanbrain-app"))
}

/// In this crate's tests, none, so nothing is read or written in the real one: they name their own folder.
#[cfg(test)]
pub fn app_folder() -> Option<PathBuf> {
    None
}

/// The profile in `folder`: none without a name on its first line.
pub fn read(folder: &Path) -> Option<Profile> {
    let text = std::fs::read_to_string(folder.join(FILE)).ok()?;
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let name = lines.next()?.to_string();
    Some(Profile { name, before: lines.map(str::to_string).collect() })
}

/// Writes the `profile` in `folder`, made if missing, through a temporary file renamed over the last: a program
/// stopped mid-write leaves the last profile whole.
pub fn write(folder: &Path, profile: &Profile) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let names = std::iter::once(&profile.name).chain(&profile.before);
    let text = names.fold(String::new(), |text, name| text + name + "\n");
    let temporary = folder.join(format!(".{FILE}.tmp"));
    std::fs::write(&temporary, text)?;
    std::fs::rename(temporary, folder.join(FILE))
}

/// What `kb profile [NAME]` says, in `folder`: without a name, the profile now, or that there is none; with one,
/// sets it, whether it is new or an existing person's (the app, which can't switch to one, picks it up while open).
pub fn say(folder: &Path, name: Option<&str>) -> Result<String> {
    let Some(typed) = name else {
        return Ok(match read(folder) {
            Some(Profile { name, before }) if before.is_empty() => format!("The app's profile is {name}."),
            Some(Profile { name, before }) => {
                format!("The app's profile is {name} (before: {}).", before.join(", "))
            }
            None => "The app has no profile yet: it asks for one when it opens, or `kb profile NAME` sets it.".into(),
        });
    };
    let Some(name) = one_name(typed) else { bail!("`{typed}` isn't one name, as ana") };
    let set = match read(folder) {
        Some(profile) if profile.name == name => return Ok(format!("The app's profile is already {name}.")),
        Some(profile) => profile.renamed(&name),
        None => Profile { name: name.clone(), before: Vec::new() },
    };
    write(folder, &set).with_context(|| format!("writing the profile in {}", folder.display()))?;
    Ok(format!("The app's profile is now {name}; an open app picks it up in a second."))
}

/// Runs `kb profile [NAME]`: prints what [`say`] says, in the app's folder.
pub fn run(name: Option<&str>) -> Result<()> {
    let folder = app_folder().context("no state folder to keep the profile in")?;
    println!("{}", say(&folder, name)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(name: &str, before: &[&str]) -> Profile {
        Profile { name: name.into(), before: before.iter().map(ToString::to_string).collect() }
    }

    #[test]
    fn the_profile_written_is_read_back_with_the_names_it_had() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("state/kanbrain-app");
        assert_eq!(read(&folder), None, "nothing written yet");
        let ana = profile("Ana", &["anita", "ani"]);
        write(&folder, &ana).unwrap();
        assert_eq!(std::fs::read_to_string(folder.join("profile")).unwrap(), "Ana\nanita\nani\n");
        assert_eq!(read(&folder), Some(ana));
        std::fs::write(folder.join("profile"), "\n bob \n\n").unwrap();
        assert_eq!(read(&folder), Some(profile("bob", &[])), "as written by hand");
        std::fs::write(folder.join("profile"), "\n\n").unwrap();
        assert_eq!(read(&folder), None, "no name");
        let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect();
        assert_eq!(files, ["profile"], "no temporary file is left");
    }

    #[test]
    fn a_rename_keeps_the_old_name_unless_it_is_the_same_in_another_case() {
        assert_eq!(profile("Cy", &[]).renamed("Dee"), profile("Dee", &["Cy"]));
        assert_eq!(profile("Dee", &["Cy"]).renamed("Eve"), profile("Eve", &["Cy", "Dee"]));
        assert_eq!(profile("Cy", &[]).renamed("CY"), profile("CY", &[]), "the same person");
        assert_eq!(profile("Dee", &["Cy"]).renamed("cy"), profile("cy", &["Dee"]), "back to an earlier one");
        assert_eq!(profile("Dee", &["Cy", "cy"]).renamed("Eve"), profile("Eve", &["Cy", "Dee"]), "once each");
    }

    #[test]
    fn kb_profile_prints_and_sets_the_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path();
        assert!(say(folder, None).unwrap().contains("no profile yet"));
        assert!(say(folder, Some("ana")).unwrap().contains("now ana"));
        assert_eq!(say(folder, None).unwrap(), "The app's profile is ana.");
        assert!(say(folder, Some("ana")).unwrap().contains("already ana"));
        assert!(say(folder, Some("bo")).unwrap().contains("now bo"), "an existing person's too");
        assert_eq!(say(folder, None).unwrap(), "The app's profile is bo (before: ana).");
        let err = say(folder, Some("ana bo")).unwrap_err().to_string();
        assert_eq!(err, "`ana bo` isn't one name, as ana");
        assert_eq!(read(folder), Some(profile("bo", &["ana"])), "a refused name changes nothing");
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_said() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("file");
        std::fs::write(&file, "").unwrap();
        let err = say(&file.join("under"), Some("ana")).unwrap_err().to_string();
        assert!(err.starts_with("writing the profile in "), "{err}");
    }

    #[test]
    fn in_tests_there_is_no_app_folder() {
        assert_eq!(app_folder(), None);
        assert!(run(None).is_err());
    }
}
