//! The app's profile: who the person using the kanban app is. Kept per user in the app's state folder, not in a
//! brain, where both the app (which makes and renames it) and `kb profile` (which prints and sets it) reach it.

use crate::model::one_name;
use anyhow::{Context, Result, bail};
use std::io;
use std::path::{Path, PathBuf};

/// The file in the app's folder: the name on its first line.
const FILE: &str = "profile";

/// The name the app's user goes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The name.
    pub name: String,
}

/// `kanbrain-app` in `$KANBRAIN_STATE_DIR` (an absolute path: for tests and smoke checks, which keep it off the user's
/// own), else in the state folder (`$XDG_STATE_HOME`, `~/.local/state`), else in the local data folder (macOS and
/// Windows have no state folder). Not `kanbrain`: on macOS the local data folder is the data folder, whose `kanbrain`
/// is the central brain. The app keeps what it remembers there, the profile among it.
#[cfg(not(test))]
pub fn app_folder() -> Option<PathBuf> {
    app_folder_in(std::env::var_os("KANBRAIN_STATE_DIR"), dirs::state_dir().or_else(dirs::data_local_dir))
}

/// In this crate's tests, none, so nothing is read or written in the real one: they name their own folder.
#[cfg(test)]
pub fn app_folder() -> Option<PathBuf> {
    None
}

/// [`app_folder`] for what `KANBRAIN_STATE_DIR` holds (used only as an absolute path) and the platform's folder.
fn app_folder_in(over: Option<std::ffi::OsString>, platform: Option<PathBuf>) -> Option<PathBuf> {
    let over = over.map(PathBuf::from).filter(|dir| dir.is_absolute());
    over.or(platform).map(|dir| dir.join("kanbrain-app"))
}

/// The profile in `folder`: none without a name on its first line.
pub fn read(folder: &Path) -> Option<Profile> {
    let text = std::fs::read_to_string(folder.join(FILE)).ok()?;
    let name = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    Some(Profile { name: name.to_string() })
}

/// Writes the `profile` in `folder`, made if missing, through a temporary file renamed over the last: a program
/// stopped mid-write leaves the last profile whole.
pub fn write(folder: &Path, profile: &Profile) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let temporary = folder.join(format!(".{FILE}.tmp"));
    std::fs::write(&temporary, format!("{}\n", profile.name))?;
    std::fs::rename(temporary, folder.join(FILE))
}

/// What `kb profile [NAME]` says, in `folder`: without a name, the profile now, or that there is none; with one,
/// sets it, whether it is new or an existing person's, and rewrites nothing in the brains (only the app's rename
/// does); the app, which can't switch to an existing person, picks it up while open.
pub fn say(folder: &Path, name: Option<&str>) -> Result<String> {
    let Some(typed) = name else {
        return Ok(match read(folder) {
            Some(Profile { name }) => format!("The app's profile is {name}."),
            None => "The app has no profile yet: it asks for one when it opens, or `kb profile NAME` sets it.".into(),
        });
    };
    let Some(name) = one_name(typed) else { bail!("`{typed}` isn't one name, as ana") };
    if read(folder).is_some_and(|profile| profile.name == name) {
        return Ok(format!("The app's profile is already {name}."));
    }
    write(folder, &Profile { name: name.clone() })
        .with_context(|| format!("writing the profile in {}", folder.display()))?;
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

    fn profile(name: &str) -> Profile {
        Profile { name: name.into() }
    }

    #[test]
    fn the_profile_written_is_read_back() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("state/kanbrain-app");
        assert_eq!(read(&folder), None, "nothing written yet");
        write(&folder, &profile("Ana")).unwrap();
        assert_eq!(std::fs::read_to_string(folder.join("profile")).unwrap(), "Ana\n");
        assert_eq!(read(&folder), Some(profile("Ana")));
        std::fs::write(folder.join("profile"), "\n bob \nignored\n").unwrap();
        assert_eq!(read(&folder), Some(profile("bob")), "as written by hand");
        std::fs::write(folder.join("profile"), "\n\n").unwrap();
        assert_eq!(read(&folder), None, "no name");
        write(&folder, &profile("cy")).unwrap();
        let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect();
        assert_eq!(files, ["profile"], "no temporary file is left");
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
        assert_eq!(say(folder, None).unwrap(), "The app's profile is bo.");
        let err = say(folder, Some("ana bo")).unwrap_err().to_string();
        assert_eq!(err, "`ana bo` isn't one name, as ana");
        assert_eq!(read(folder), Some(profile("bo")), "a refused name changes nothing");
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
    fn the_app_folder_is_the_override_when_absolute_else_the_platforms() {
        let (over, platform) = (tmp_path("over"), Some(tmp_path("platform")));
        let named = |over: Option<std::ffi::OsString>| app_folder_in(over, platform.clone());
        assert_eq!(named(Some(over.clone().into())), Some(over.join("kanbrain-app")));
        assert_eq!(named(None), platform.clone().map(|dir| dir.join("kanbrain-app")));
        assert_eq!(named(Some("relative".into())), named(None), "a relative one is no folder to trust");
        assert_eq!(named(Some("".into())), named(None));
        assert_eq!(app_folder_in(None, None), None, "no folder at all");
    }

    /// An absolute path on any platform.
    fn tmp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn in_tests_there_is_no_app_folder() {
        assert_eq!(app_folder(), None);
        assert!(run(None).is_err());
    }
}
