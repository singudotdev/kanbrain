//! The app's profile: who its user is, made by the app and kept for this user, never switched to someone else.

use super::{Board, Mode};
use crate::text::editor::LineInput;
use crate::text::event::{KeyCode, KeyEvent};
use kanbrain_core::model::{one_name, same_name};
pub use kanbrain_core::profile::Profile;
use kanbrain_core::{projects, users};

/// An extra row of the People filter's menu, after the people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonRow {
    /// Filter by the profile's name alone.
    Mine(String),
    /// Open the profile's dialog.
    Profile,
    /// Open the dialog that makes a new user.
    NewUser,
}

impl Board {
    /// The users of the board: those of each project it shows, and of the central brain, once each whatever the case.
    /// Whatever the tasks say, a name is a user only when it is in these lists.
    pub fn users(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for project in self.user_lists() {
            for name in users::list(&self.central, &project) {
                if !all.iter().any(|n| same_name(n, &name)) {
                    all.push(name);
                }
            }
        }
        all
    }

    /// The users of the lists the brains in scope are kept under, once each whatever the case.
    pub fn scope_users(&self) -> Vec<String> {
        let srcs = (0..self.sources.len()).filter(|&src| self.in_scope(src));
        merge_users(srcs.flat_map(|src| self.source_users(src)))
    }

    /// The users of the list `src`'s brain belongs to.
    pub fn source_users(&self, src: usize) -> Vec<String> {
        let list = self.sources[src].project.clone().unwrap_or_else(|| projects::CENTRAL.to_string());
        users::list(&self.central, &list)
    }

    /// The names the users' lists are kept under: each project the sources are of, and `central`'s, once each.
    fn user_lists(&self) -> Vec<String> {
        let mut lists: Vec<String> = Vec::new();
        for source in &self.sources {
            let list = source.project.clone().unwrap_or_else(|| projects::CENTRAL.to_string());
            if !lists.contains(&list) {
                lists.push(list);
            }
        }
        lists
    }

    /// Makes `name` a user in every list of the board, if it isn't there yet.
    fn add_user_everywhere(&self, name: &str) -> anyhow::Result<()> {
        self.user_lists().iter().try_for_each(|list| users::add(&self.central, list, name).map(drop))
    }

    /// Opens the profile's dialog: to make it, or to rename it, starting from the name now.
    pub fn open_profile(&mut self) {
        let name = self.profile.as_ref().map_or("", |p| p.name.as_str());
        self.mode = Mode::Profile(LineInput::new(name));
    }

    /// The name `typed` as the profile's, if it can be: one name and, for a rename (a first profile may take an
    /// existing person's), not another person's on the board, whatever the case; the profile's own name now may
    /// change its case. `Err` says why not.
    fn profile_name(&self, typed: &str) -> Result<String, String> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Err("type the name you go by".to_string());
        }
        let Some(name) = one_name(typed) else { return Err(format!("\"{typed}\" isn't one name, as ana")) };
        let Some(profile) = &self.profile else { return Ok(name) };
        let taken = self.users().iter().any(|p| same_name(p, &name) && !same_name(p, &profile.name));
        if taken {
            return Err(format!("{name} is someone else's name on this board: pick another"));
        }
        Ok(name)
    }

    /// The profile dialog's keys: `enter` makes or renames the profile, `esc` closes it (without a profile it comes
    /// back at the next start), the rest types the name.
    pub(super) fn key_profile(&mut self, mut input: LineInput, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => {
                self.mode = Mode::Profile(input);
                self.save_profile();
            }
            _ => {
                input.on_key(key);
                self.mode = Mode::Profile(input);
            }
        }
    }

    /// Makes the name typed the profile's, renaming the old one in every entry, and closes the dialog; the dialog
    /// stays open, saying why, for a name it can't be.
    pub fn save_profile(&mut self) {
        let Mode::Profile(input) = &self.mode else { return };
        let name = match self.profile_name(input.text()) {
            Ok(name) => name,
            Err(why) => return self.notify(why),
        };
        // A rename takes the new name to every entry that has the old one, in every brain.
        let old = self.profile.as_ref().map(|p| p.name.clone()).filter(|old| *old != name);
        if let Some(Err(why)) = old.as_ref().map(|old| self.rename_person_everywhere(old, &name)) {
            return self.notify_error(&why);
        }
        // The name is a user from now on: the old one's entry becomes it, in every list that has it.
        let listed = || -> anyhow::Result<()> {
            for list in self.user_lists() {
                if let Some(old) = &old {
                    users::replace(&self.central, &list, old, &name)?;
                }
            }
            self.add_user_everywhere(&name)
        };
        if let Err(why) = listed() {
            return self.notify_error(&why);
        }
        self.profile = Some(Profile { name });
        self.mode = Mode::Normal;
    }

    /// Renames the person `old` to `new` in each brain, as `Brain::rename_person` does in one. Each brain is
    /// written under the locks the board holds for its inputs. Stops at the first that fails, saying which.
    fn rename_person_everywhere(&mut self, old: &str, new: &str) -> anyhow::Result<()> {
        for src in 0..self.sources.len() {
            self.brain_mut(src).rename_person(old, new)?;
        }
        Ok(())
    }

    /// Opens the dialog that makes a new user.
    pub fn open_new_user(&mut self) {
        self.mode = Mode::NewUser(LineInput::new(""));
    }

    /// The new user's dialog keys: `enter` makes the user, `esc` closes it, the rest types the name.
    pub(super) fn key_new_user(&mut self, mut input: LineInput, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => {
                self.mode = Mode::NewUser(input);
                self.save_new_user();
            }
            _ => {
                input.on_key(key);
                self.mode = Mode::NewUser(input);
            }
        }
    }

    /// Makes the name typed a user, in every list of the board, and closes the dialog; it stays open, saying why, for a
    /// name that isn't one name, or is a user already (whatever the case).
    pub fn save_new_user(&mut self) {
        let Mode::NewUser(input) = &self.mode else { return };
        let typed = input.text().trim().to_string();
        if typed.is_empty() {
            return self.notify("type the new user's name");
        }
        let Some(name) = one_name(&typed) else { return self.notify(format!("\"{typed}\" isn't one name, as ana")) };
        if self.users().iter().any(|user| same_name(user, &name)) {
            return self.notify(format!("{name} is a user of this board already"));
        }
        if let Err(why) = self.add_user_everywhere(&name) {
            return self.notify_error(&why);
        }
        self.mode = Mode::Normal;
        self.notify(format!("{name} is a user now"));
    }

    /// The extra rows of the People menu: with nothing searched, "Mine" (once there is a profile), the new user's
    /// dialog and the profile's.
    pub fn person_rows(&self, picker: &super::Picker) -> Vec<PersonRow> {
        if !picker.is_empty() {
            return Vec::new();
        }
        let mine = self.profile.iter().map(|p| PersonRow::Mine(p.name.clone()));
        mine.chain([PersonRow::NewUser, PersonRow::Profile]).collect()
    }

    /// Runs a row of the People menu after the people: "Mine" filters by the profile's name alone.
    pub(super) fn choose_person_row(&mut self, row: Option<PersonRow>) {
        match row {
            Some(PersonRow::Mine(name)) => {
                self.toggle_in_search('@', None);
                self.toggle_in_search('@', Some(name));
            }
            Some(PersonRow::Profile) => self.open_profile(),
            Some(PersonRow::NewUser) => self.open_new_user(),
            None => {}
        }
    }
}

/// `names` once each whatever the case, as first typed, sorted whatever the case.
pub(super) fn merge_users(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for name in names {
        if !all.iter().any(|n| same_name(n, &name)) {
            all.push(name);
        }
    }
    all.sort_by_key(|n| n.to_lowercase());
    all
}
