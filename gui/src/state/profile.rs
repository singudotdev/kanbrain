//! The app's profile: who its user is, made by the app and kept for this user, never switched to someone else.

use super::{Board, Mode, Picker};
use crate::text::editor::LineInput;
use crate::text::event::{KeyCode, KeyEvent, KeyModifiers};
use kanbrain_core::model::{counted, one_name, same_name};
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
    /// Open the dialog that lists the users to rename or delete.
    Users,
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
    fn rename_person_everywhere(&mut self, old: &str, new: &str) -> anyhow::Result<usize> {
        let mut changed = 0;
        for src in 0..self.sources.len() {
            changed += self.brain_mut(src).rename_person(old, new)?;
        }
        Ok(changed)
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
    /// dialog, the users' and the profile's.
    pub fn person_rows(&self, picker: &super::Picker) -> Vec<PersonRow> {
        if !picker.is_empty() {
            return Vec::new();
        }
        let mine = self.profile.iter().map(|p| PersonRow::Mine(p.name.clone()));
        mine.chain([PersonRow::NewUser, PersonRow::Users, PersonRow::Profile]).collect()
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
            Some(PersonRow::Users) => self.open_users(),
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

/// The users' dialog: the board's users, to rename or delete, as `kb user rename` and `kb user delete` do.
#[derive(Debug)]
pub enum Users {
    /// The list, filtered by the search, with the user the keys act on.
    List {
        /// The search box and the highlighted row, an index into [`Board::user_rows`].
        picker: Picker,
    },
    /// The new name of `user` being typed.
    Rename {
        /// The user being renamed.
        user: String,
        /// The new name typed.
        input: LineInput,
    },
    /// The name of `user` being typed to confirm deleting it.
    Delete {
        /// The user being deleted.
        user: String,
        /// What is typed.
        input: LineInput,
    },
}

impl Users {
    /// The line being typed in: the search, or the name asked.
    pub(super) fn input_mut(&mut self) -> &mut LineInput {
        match self {
            Self::List { picker } => &mut picker.search,
            Self::Rename { input, .. } | Self::Delete { input, .. } => input,
        }
    }
}

impl Board {
    /// The board's users, sorted whatever the case: the rows of the users' dialog.
    pub fn user_names(&self) -> Vec<String> {
        merge_users(self.users())
    }

    /// The users the search of the users' dialog shows, whatever the case.
    pub fn user_rows(&self, picker: &Picker) -> Vec<String> {
        self.user_names().into_iter().filter(|name| picker.matches(name)).collect()
    }

    /// Opens the users' dialog, its search empty and ready to type in.
    pub fn open_users(&mut self) {
        self.mode = Mode::Users(Users::List { picker: Picker::default() });
    }

    /// Highlights the user at row `sel` of the users' dialog, from a click on it.
    pub fn choose_user(&mut self, sel: usize) {
        if let Mode::Users(Users::List { picker }) = &mut self.mode {
            picker.sel = sel;
        }
    }

    /// Whether `name` is the app's own profile, whatever the case.
    fn is_me(&self, name: &str) -> bool {
        self.profile.as_ref().is_some_and(|p| same_name(&p.name, name))
    }

    /// The users' dialog's keys. In the list, letters type in the search box that filters it: `↑` `↓` choose, `enter`
    /// or `ctrl+r` renames, `ctrl+d` deletes, `ctrl+n` makes a new user, `esc` clears the search, then closes the
    /// dialog. Asking a name: `enter` applies it, `esc` goes back to the list.
    pub(super) fn key_users(&mut self, mut users: Users, key: KeyEvent) {
        if let Users::List { mut picker } = users {
            let names = self.user_rows(&picker);
            picker.sel = picker.sel.min(names.len().saturating_sub(1));
            let chosen = names.get(picker.sel).cloned();
            self.mode = Mode::Users(Users::List { picker });
            let Mode::Users(Users::List { picker }) = &mut self.mode else { return };
            if key.modifiers.contains(KeyModifiers::CONTROL) {
                match key.code {
                    KeyCode::Char('r') => self.ask_rename_user(chosen),
                    KeyCode::Char('d') => {
                        if let Some(user) = chosen {
                            self.ask_delete_user(user);
                        }
                    }
                    KeyCode::Char('n') => self.open_new_user(),
                    _ => {}
                }
                return;
            }
            match key.code {
                KeyCode::Enter => self.ask_rename_user(chosen),
                KeyCode::Esc if picker.search.is_empty() => self.mode = Mode::Normal,
                KeyCode::Esc => *picker = Picker::default(),
                _ => _ = picker.key(key, names.len()),
            }
            return;
        }
        match key.code {
            KeyCode::Esc => users = Users::List { picker: Picker::at(self.position_of(&users)) },
            KeyCode::Enter => {
                self.mode = Mode::Users(users);
                return self.apply_users();
            }
            _ => _ = users.input_mut().on_key(key),
        }
        self.mode = Mode::Users(users);
    }

    /// Asks the new name of `user`, if there is one, its current name selected.
    fn ask_rename_user(&mut self, user: Option<String>) {
        if let Some(user) = user {
            let input = LineInput::new(&user);
            self.mode = Mode::Users(Users::Rename { user, input });
            self.select_all();
        }
    }

    /// The row of the user `asking` is about, in the list.
    fn position_of(&self, asking: &Users) -> usize {
        let (Users::Rename { user, .. } | Users::Delete { user, .. }) = asking else { return 0 };
        self.user_names().iter().position(|n| same_name(n, user)).unwrap_or_default()
    }

    /// Asks the person to type `user`'s name to delete it, refusing for the app's own profile.
    pub fn ask_delete_user(&mut self, user: String) {
        if self.is_me(&user) {
            return self.notify(format!("{user} is you, the app's profile: it can't be deleted from here"));
        }
        self.mode = Mode::Users(Users::Delete { user, input: LineInput::new("") });
    }

    /// Does what the dialog asks: renames the user to the name typed, or deletes it if its name was typed. It stays
    /// open, saying why, when it can't; it goes back to the list when done.
    pub fn apply_users(&mut self) {
        let (renaming, user, typed) = match &self.mode {
            Mode::Users(Users::Rename { user, input }) => (true, user.clone(), input.text().to_string()),
            Mode::Users(Users::Delete { user, input }) => (false, user.clone(), input.text().to_string()),
            _ => return,
        };
        let at = self.user_names().iter().position(|n| same_name(n, &user)).unwrap_or_default();
        let done = if renaming { self.rename_user(&user, &typed) } else { self.delete_user(&user, &typed) };
        match done {
            Ok((new, said)) => {
                let names = self.user_names();
                let sel = match new {
                    Some(new) => names.iter().position(|n| same_name(n, &new)).unwrap_or_default(),
                    None => at.min(names.len().saturating_sub(1)),
                };
                self.mode = Mode::Users(Users::List { picker: Picker::at(sel) });
                self.notify(said);
            }
            Err(why) => self.notify(why),
        }
    }

    /// Renames the user `old` to `typed` in the lists, in every task, comment and activity entry of the board's brains
    /// (each after a backup), and the profile with it if it was the app's own. Returns the name now, and what to say.
    fn rename_user(&mut self, old: &str, typed: &str) -> Result<(Option<String>, String), String> {
        let lists: Vec<String> =
            self.user_lists().into_iter().filter(|list| users::has(&self.central, list, old)).collect();
        let mut new = typed.trim().to_string();
        for list in &lists {
            new = users::check_rename(&self.central, list, old, &new).map_err(|e| format!("{e:#}"))?;
        }
        if lists.is_empty() {
            return Err(format!("{old} isn't a user of this board any more"));
        }
        // Another list of the board may have the name, which check_rename only sees in the lists of `old`.
        if !same_name(old, &new) && self.users().iter().any(|n| same_name(n, &new)) {
            return Err(format!("{new} is a user of this board already: pick another"));
        }
        let changed = self.rename_person_everywhere(old, &new).map_err(|e| format!("{e:#}"))?;
        for list in &lists {
            users::replace(&self.central, list, old, &new).map_err(|e| format!("{e:#}"))?;
        }
        if self.is_me(old) {
            self.profile = Some(Profile { name: new.clone() });
        }
        let said = format!("renamed {old} to {new} in {}", counted(changed, "entry", "entries"));
        Ok((Some(new), said))
    }

    /// Takes the user `name` out of the lists, if `typed` is its name: only the entry goes, what names them stays.
    fn delete_user(&mut self, name: &str, typed: &str) -> Result<(Option<String>, String), String> {
        if self.is_me(name) {
            return Err(format!("{name} is you, the app's profile: it can't be deleted from here"));
        }
        if typed.trim() != name {
            return Err(format!("type {name} to confirm: nothing changed"));
        }
        for list in self.user_lists() {
            if users::has(&self.central, &list, name) {
                users::delete(&self.central, &list, name).map_err(|e| format!("{e:#}"))?;
            }
        }
        Ok((None, format!("deleted the user {name}: what names them is as it was")))
    }
}
