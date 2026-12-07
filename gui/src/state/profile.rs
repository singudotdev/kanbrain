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
    /// The users of every project of the board and of the central brain, once each whatever the case: the names the
    /// profile can't take from someone else. What the app shows and changes follows the scope instead
    /// ([`Board::scope_users`]). Whatever the tasks say, a name is a user only when it is in these lists.
    pub fn users(&self) -> Vec<String> {
        let all = self.user_lists().into_iter().flat_map(|list| users::list(&self.central, &list));
        let mut names: Vec<String> = Vec::new();
        for name in all {
            if !names.iter().any(|n| same_name(n, &name)) {
                names.push(name);
            }
        }
        names
    }

    /// The users of the lists the brains in scope are kept under: those of the project or projects shown (the union
    /// when several are), once each whatever the case.
    pub fn scope_users(&self) -> Vec<String> {
        merge_users(self.scope_lists().iter().flat_map(|list| users::list(&self.central, list)))
    }

    /// The users of the list `src`'s brain belongs to.
    pub fn source_users(&self, src: usize) -> Vec<String> {
        users::list(&self.central, &self.list_of(src))
    }

    /// The name the users' list of the brain at `src` is kept under: its project's, `central` for the central brain.
    fn list_of(&self, src: usize) -> String {
        self.sources[src].project.clone().unwrap_or_else(|| projects::CENTRAL.to_string())
    }

    /// The names of the users' lists the scope shows, once each: one for a project (or a repository of it) shown
    /// alone, the central brain's for it.
    pub fn scope_lists(&self) -> Vec<String> {
        let mut lists: Vec<String> = Vec::new();
        for list in (0..self.sources.len()).filter(|&src| self.in_scope(src)).map(|src| self.list_of(src)) {
            if !lists.contains(&list) {
                lists.push(list);
            }
        }
        lists
    }

    /// The names the users' lists are kept under: each project the sources are of, and `central`'s, once each.
    pub fn user_lists(&self) -> Vec<String> {
        let mut lists: Vec<String> = Vec::new();
        for list in (0..self.sources.len()).map(|src| self.list_of(src)) {
            if !lists.contains(&list) {
                lists.push(list);
            }
        }
        lists
    }

    /// Makes `name` a user of each of `lists`, if it isn't there yet.
    fn add_user_to(&self, lists: &[String], name: &str) -> anyhow::Result<()> {
        lists.iter().try_for_each(|list| users::add(&self.central, list, name).map(drop))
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
        // The name is a user from now on: the old one's entry becomes it, in every list that has it, and it is a user
        // of the projects in view.
        let listed = || -> anyhow::Result<()> {
            for list in self.user_lists() {
                if let Some(old) = &old {
                    users::replace(&self.central, &list, old, &name)?;
                }
            }
            self.add_user_to(&self.scope_lists(), &name)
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

    /// Makes the name typed a user of the project in view and closes the dialog; with several projects in view it goes
    /// on to ask which. It stays open, saying why, for a name that isn't one name, or is a user there already
    /// (whatever the case).
    pub fn save_new_user(&mut self) {
        let Mode::NewUser(input) = &self.mode else { return };
        let typed = input.text().trim().to_string();
        if typed.is_empty() {
            return self.notify("type the new user's name");
        }
        let Some(name) = one_name(&typed) else { return self.notify(format!("\"{typed}\" isn't one name, as ana")) };
        match self.scope_lists().as_slice() {
            [list] => {
                if let Err(why) = self.create_in(&name, std::slice::from_ref(list)) {
                    return self.notify(why);
                }
                self.mode = Mode::Normal;
                self.notify(format!("{name} is a user of {list} now"));
            }
            _ => self.mode = Mode::Users(Users::Create { name, picks: Vec::new(), sel: 0 }),
        }
    }

    /// Makes `name` a user of each of `lists`, refused (nothing changes) if it is one of any already.
    fn create_in(&self, name: &str, lists: &[String]) -> Result<(), String> {
        if let Some(list) = lists.iter().find(|list| users::has(&self.central, list, name)) {
            return Err(format!("{name} is a user of {list} already"));
        }
        self.add_user_to(lists, name).map_err(|e| format!("{e:#}"))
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

/// The users' dialog: the users of the project in view (the union of those in view), to rename, delete or set the
/// projects of, as `kb user rename`, `kb user delete` and `kb user add --project` do.
#[derive(Debug)]
pub enum Users {
    /// The list, filtered by the search, with the user the keys act on.
    List {
        /// The search box and the highlighted row, an index into [`Board::user_rows`].
        picker: Picker,
    },
    /// The new name of `user`, in the list of project `list`, being typed.
    Rename {
        /// The user being renamed.
        user: String,
        /// The project (or `central`) whose list, and brains, it is renamed in.
        list: String,
        /// The new name typed.
        input: LineInput,
    },
    /// The name of `user` being typed to confirm taking it out of the list of project `list`.
    Delete {
        /// The user being deleted.
        user: String,
        /// The project (or `central`) whose list it goes out of.
        list: String,
        /// What is typed.
        input: LineInput,
        /// The highlighted row of the projects' checklist it was asked from, which `esc` goes back to; none when
        /// asked from the list of users.
        back: Option<usize>,
    },
    /// Which of the projects in view, those `user` is in, to rename it in or delete it from.
    Choose {
        /// The user the keys act on.
        user: String,
        /// Whether it is deleted (else renamed).
        delete: bool,
        /// The highlighted project, an index into [`Board::lists_with`].
        sel: usize,
    },
    /// The projects `user` is in, checked: a space or `enter` adds it to the highlighted one, or asks to delete it from it.
    Projects {
        /// The user whose projects are set.
        user: String,
        /// The highlighted project, an index into [`Board::user_lists`].
        sel: usize,
    },
    /// The projects the new user `name` is made in, checked.
    Create {
        /// The new user's name.
        name: String,
        /// The projects checked.
        picks: Vec<String>,
        /// The highlighted project, an index into [`Board::user_lists`].
        sel: usize,
    },
}

impl Users {
    /// The line being typed in: the search, or the name asked; none in the lists of projects.
    pub(super) fn input_mut(&mut self) -> Option<&mut LineInput> {
        match self {
            Self::List { picker } => Some(&mut picker.search),
            Self::Rename { input, .. } | Self::Delete { input, .. } => Some(input),
            Self::Choose { .. } | Self::Projects { .. } | Self::Create { .. } => None,
        }
    }
}

impl Board {
    /// The users of the project or projects in view, sorted whatever the case: the rows of the users' dialog.
    pub fn user_names(&self) -> Vec<String> {
        self.scope_users()
    }

    /// The users the search of the users' dialog shows, whatever the case.
    pub fn user_rows(&self, picker: &Picker) -> Vec<String> {
        self.user_names().into_iter().filter(|name| picker.matches(name)).collect()
    }

    /// The projects in view (`central` for the central brain) whose list has `user`.
    pub fn lists_with(&self, user: &str) -> Vec<String> {
        self.scope_lists().into_iter().filter(|list| users::has(&self.central, list, user)).collect()
    }

    /// Whether `user` is in the list of project `list`.
    pub fn is_listed(&self, list: &str, user: &str) -> bool {
        users::has(&self.central, list, user)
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

    /// Runs the row at `index` of a list of projects, from a click on it: checks or unchecks it, or picks it.
    pub fn pick_users_row(&mut self, index: usize) {
        let Mode::Users(users) = std::mem::replace(&mut self.mode, Mode::Normal) else { return };
        let users = match users {
            Users::Choose { user, delete, .. } => Users::Choose { user, delete, sel: index },
            Users::Projects { user, .. } => Users::Projects { user, sel: index },
            Users::Create { name, picks, .. } => Users::Create { name, picks, sel: index },
            other => return self.mode = Mode::Users(other),
        };
        let key = if matches!(users, Users::Create { .. }) { KeyCode::Char(' ') } else { KeyCode::Enter };
        self.key_users(users, KeyEvent::new(key, KeyModifiers::NONE));
    }

    /// Whether `name` is the app's own profile, whatever the case.
    fn is_me(&self, name: &str) -> bool {
        self.profile.as_ref().is_some_and(|p| same_name(&p.name, name))
    }

    /// The row of `user` in the list, the first if it isn't there.
    fn row_of(&self, user: &str) -> usize {
        self.user_names().iter().position(|n| same_name(n, user)).unwrap_or_default()
    }

    /// Goes back to the list, on `user`'s row.
    fn back_to_users(&mut self, user: &str) {
        self.mode = Mode::Users(Users::List { picker: Picker::at(self.row_of(user)) });
    }

    /// The users' dialog's keys. In the list, letters type in the search box that filters it: `↑` `↓` choose, `enter`
    /// or `ctrl+r` renames, `ctrl+d` deletes, `ctrl+p` sets the projects, `ctrl+n` makes a new user, `esc` clears the
    /// search, then closes the dialog. Asking a name: `enter` applies it, `esc` goes back to the list. In a list of
    /// projects: `↑` `↓` choose, `space` (or `enter`) checks or unchecks, `esc` goes back.
    pub(super) fn key_users(&mut self, users: Users, key: KeyEvent) {
        match users {
            Users::List { picker } => self.key_user_list(picker, key),
            Users::Choose { user, delete, sel } => self.key_choose(user, delete, sel, key),
            Users::Projects { user, sel } => self.key_projects(user, sel, key),
            Users::Create { name, picks, sel } => self.key_create(name, picks, sel, key),
            asking => self.key_asking(asking, key),
        }
    }

    /// The keys of the list of users.
    fn key_user_list(&mut self, mut picker: Picker, key: KeyEvent) {
        let names = self.user_rows(&picker);
        picker.sel = picker.sel.min(names.len().saturating_sub(1));
        let chosen = names.get(picker.sel).cloned();
        self.mode = Mode::Users(Users::List { picker });
        let Mode::Users(Users::List { picker }) = &mut self.mode else { return };
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('r') => self.ask_user(chosen, false),
                KeyCode::Char('d') => self.ask_user(chosen, true),
                KeyCode::Char('p') => {
                    if let Some(user) = chosen {
                        self.mode = Mode::Users(Users::Projects { user, sel: 0 });
                    }
                }
                KeyCode::Char('n') => self.open_new_user(),
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Enter => self.ask_user(chosen, false),
            KeyCode::Esc if picker.search.is_empty() => self.mode = Mode::Normal,
            KeyCode::Esc => *picker = Picker::default(),
            _ => _ = picker.key(key, names.len()),
        }
    }

    /// The keys of the choice of the project to rename `user` in, or delete it from.
    fn key_choose(&mut self, user: String, delete: bool, mut sel: usize, key: KeyEvent) {
        let lists = self.lists_with(&user);
        sel = sel.min(lists.len().saturating_sub(1));
        match (key.code, lists.get(sel)) {
            (KeyCode::Esc, _) | (KeyCode::Enter, None) => self.back_to_users(&user),
            (KeyCode::Enter, Some(list)) => self.ask_in(user, list.clone(), delete, None),
            _ => {
                step(&mut sel, lists.len(), key);
                self.mode = Mode::Users(Users::Choose { user, delete, sel });
            }
        }
    }

    /// The keys of the projects `user` is in: a space or `enter` adds it to the highlighted one if it isn't there, or
    /// asks to delete it from there.
    fn key_projects(&mut self, user: String, mut sel: usize, key: KeyEvent) {
        let lists = self.user_lists();
        sel = sel.min(lists.len().saturating_sub(1));
        match key.code {
            KeyCode::Esc => self.back_to_users(&user),
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.mode = Mode::Users(Users::Projects { user: user.clone(), sel });
                if let Some(list) = lists.get(sel) {
                    self.toggle_membership(user, list.clone(), sel);
                }
            }
            _ => {
                step(&mut sel, lists.len(), key);
                self.mode = Mode::Users(Users::Projects { user, sel });
            }
        }
    }

    /// Makes `user` a user of project `list` if it isn't; if it is, asks to type its name to take it out.
    fn toggle_membership(&mut self, user: String, list: String, sel: usize) {
        if !self.is_listed(&list, &user) {
            return match users::add(&self.central, &list, &user) {
                Ok(_) => self.notify(format!("{user} is a user of {list} now")),
                Err(why) => self.notify_error(&why),
            };
        }
        if self.is_me(&user) {
            return self.notify(format!("{user} is you, the app's profile: it can't be deleted from here"));
        }
        self.ask_in(user, list, true, Some(sel));
    }

    /// The keys of the projects a new user is made in: `space` checks, `enter` makes it, `esc` goes back to the name.
    fn key_create(&mut self, name: String, mut picks: Vec<String>, mut sel: usize, key: KeyEvent) {
        let lists = self.user_lists();
        sel = sel.min(lists.len().saturating_sub(1));
        match key.code {
            KeyCode::Esc => return self.mode = Mode::NewUser(LineInput::new(&name)),
            KeyCode::Char(' ') => {
                if let Some(list) = lists.get(sel) {
                    match picks.iter().position(|p| p == list) {
                        Some(at) => _ = picks.remove(at),
                        None => picks.push(list.clone()),
                    }
                }
            }
            KeyCode::Enter => {
                let made = if picks.is_empty() {
                    Err("pick the projects to make it a user of".to_string())
                } else {
                    self.create_in(&name, &picks)
                };
                match made {
                    Ok(()) => {
                        self.mode = Mode::Normal;
                        return self.notify(format!("{name} is a user of {} now", picks.join(", ")));
                    }
                    Err(why) => self.notify(why),
                }
            }
            _ => _ = step(&mut sel, lists.len(), key),
        }
        self.mode = Mode::Users(Users::Create { name, picks, sel });
    }

    /// The keys of a name asked (a new name, or the one to confirm a delete): `enter` applies it, `esc` goes back to
    /// the list.
    fn key_asking(&mut self, mut asking: Users, key: KeyEvent) {
        let back = match &asking {
            Users::Delete { back, .. } => *back,
            Users::Rename { .. } => None,
            _ => return,
        };
        match key.code {
            KeyCode::Esc => {
                let (Users::Rename { user, .. } | Users::Delete { user, .. }) = asking else { return };
                self.mode = match back {
                    Some(sel) => Mode::Users(Users::Projects { user, sel }),
                    None => return self.back_to_users(&user),
                };
                return;
            }
            KeyCode::Enter => {
                self.mode = Mode::Users(asking);
                return self.apply_users();
            }
            _ => _ = asking.input_mut().map(|input| input.on_key(key)),
        }
        self.mode = Mode::Users(asking);
    }

    /// Asks what renaming `user`, or deleting it, needs, if there is one: its name, in the one project in view it is
    /// in, else which project first. Refused for the app's own profile.
    pub fn ask_user(&mut self, user: Option<String>, delete: bool) {
        let Some(user) = user else { return };
        if self.is_me(&user) {
            let how = if delete { "it can't be deleted from here" } else { "rename it in your profile" };
            return self.notify(format!("{user} is you, the app's profile: {how}"));
        }
        match self.lists_with(&user).as_slice() {
            [] => {}
            [list] => self.ask_in(user, list.clone(), delete, None),
            _ => self.mode = Mode::Users(Users::Choose { user, delete, sel: 0 }),
        }
    }

    /// Asks the new name of `user` in `list`, its current name selected, or the name to confirm deleting it from there (`back`: see [`Users::Delete`]).
    fn ask_in(&mut self, user: String, list: String, delete: bool, back: Option<usize>) {
        if delete {
            return self.mode = Mode::Users(Users::Delete { user, list, input: LineInput::new(""), back });
        }
        let input = LineInput::new(&user);
        self.mode = Mode::Users(Users::Rename { user, list, input });
        self.select_all();
    }

    /// Does what the dialog asks: renames the user to the name typed, or deletes it if its name was typed, in the
    /// project asked. It stays open, saying why, when it can't; it goes back to the list when done.
    pub fn apply_users(&mut self) {
        let (list, user, typed, renaming) = match &self.mode {
            Mode::Users(Users::Rename { user, list, input }) => {
                (list.clone(), user.clone(), input.text().to_string(), true)
            }
            Mode::Users(Users::Delete { user, list, input, .. }) => {
                (list.clone(), user.clone(), input.text().to_string(), false)
            }
            _ => return,
        };
        let at = self.row_of(&user);
        let done =
            if renaming { self.rename_user(&list, &user, &typed) } else { self.delete_user(&list, &user, &typed) };
        match done {
            Ok((new, said)) => {
                let names = self.user_names();
                let sel = match new {
                    Some(new) => self.row_of(&new),
                    None => at.min(names.len().saturating_sub(1)),
                };
                self.mode = Mode::Users(Users::List { picker: Picker::at(sel) });
                self.notify(said);
            }
            Err(why) => self.notify(why),
        }
    }

    /// Renames the user `old` to `typed` in the list of project `list`, and in every task, comment and activity entry
    /// of that project's brains (each after a backup); the same name in other projects stays. Returns the name now,
    /// and what to say. Refused for the app's own profile, which is one name for every project.
    fn rename_user(&mut self, list: &str, old: &str, typed: &str) -> Result<(Option<String>, String), String> {
        if self.is_me(old) {
            return Err(format!("{old} is you, the app's profile: rename it in your profile"));
        }
        let new = users::check_rename(&self.central, list, old, typed.trim()).map_err(|e| format!("{e:#}"))?;
        let mut changed = 0;
        let srcs: Vec<usize> = (0..self.sources.len()).filter(|&src| self.list_of(src) == list).collect();
        for src in srcs {
            changed += self.brain_mut(src).rename_person(old, &new).map_err(|e| format!("{e:#}"))?;
        }
        users::replace(&self.central, list, old, &new).map_err(|e| format!("{e:#}"))?;
        let said = format!("renamed {old} to {new} in {list}: {}", counted(changed, "entry", "entries"));
        Ok((Some(new), said))
    }

    /// Takes the user `name` out of the list of project `list`, if `typed` is its name: only the entry goes, what
    /// names them stays, as does the same name in other projects.
    fn delete_user(&mut self, list: &str, name: &str, typed: &str) -> Result<(Option<String>, String), String> {
        if self.is_me(name) {
            return Err(format!("{name} is you, the app's profile: it can't be deleted from here"));
        }
        if typed.trim() != name {
            return Err(format!("type {name} to confirm: nothing changed"));
        }
        users::delete(&self.central, list, name).map_err(|e| format!("{e:#}"))?;
        Ok((None, format!("deleted the user {name} from {list}: what names them is as it was")))
    }
}

/// Moves `sel` a row by `↑` or `↓` within `len` rows; whether `key` was one of them.
fn step(sel: &mut usize, len: usize, key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Up => *sel = sel.saturating_sub(1),
        KeyCode::Down => *sel = (*sel + 1).min(len.saturating_sub(1)),
        _ => return false,
    }
    true
}
