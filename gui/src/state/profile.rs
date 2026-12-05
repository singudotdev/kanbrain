//! The app's profile: who its user is, made by the app and kept for this user, never switched to someone else.

use super::{Board, Mode};
use crate::text::editor::LineInput;
use crate::text::event::{KeyCode, KeyEvent};
use kanbrain_core::model::{one_name, same_name};
pub use kanbrain_core::profile::Profile;

/// An extra row of the People filter's menu, after the people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonRow {
    /// Filter by the profile's name alone.
    Mine(String),
    /// Open the profile's dialog.
    Profile,
}

impl Board {
    /// The people on the board, those `kb context` lists in each brain (assigned, or a comment speaks for them), once
    /// each whatever the case.
    pub fn board_people(&self) -> Vec<String> {
        let mut people: Vec<String> = Vec::new();
        for source in &self.sources {
            for name in source.brain().people() {
                if !people.iter().any(|p| same_name(p, name)) {
                    people.push(name.to_string());
                }
            }
        }
        people
    }

    /// Opens the profile's dialog: to make it, or to rename it, starting from the name now.
    pub fn open_profile(&mut self) {
        let name = self.profile.as_ref().map_or("", |p| p.name.as_str());
        self.mode = Mode::Profile(LineInput::new(name));
    }

    /// The name `typed` as the profile's, if it can be: one name and, for a rename (a first profile may take an
    /// existing person's), not another person's on the board nor one the profile had before, whatever the case; the
    /// profile's own name now may change its case. `Err` says why not.
    fn profile_name(&self, typed: &str) -> Result<String, String> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Err("type the name you go by".to_string());
        }
        let Some(name) = one_name(typed) else { return Err(format!("\"{typed}\" isn't one name, as ana")) };
        let Some(profile) = &self.profile else { return Ok(name) };
        let own = Some(profile.name.as_str());
        let before = profile.before.iter();
        let people = self.board_people();
        let others = people.iter().filter(|p| !own.is_some_and(|own| same_name(own, p))).chain(before);
        if others.into_iter().any(|other| same_name(other, &name)) {
            return Err(format!("{name} is someone else's name on this board (or one you had): pick another"));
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

    /// Makes the name typed the profile's, keeping the old one among the names it had, and closes the dialog; the
    /// dialog stays open, saying why, for a name it can't be.
    pub fn save_profile(&mut self) {
        let Mode::Profile(input) = &self.mode else { return };
        let name = match self.profile_name(input.text()) {
            Ok(name) => name,
            Err(why) => return self.notify(why),
        };
        self.profile = Some(match self.profile.take() {
            Some(old) => old.renamed(&name),
            None => Profile { name, before: Vec::new() },
        });
        self.mode = Mode::Normal;
    }

    /// The extra rows of the People menu: with nothing searched, "Mine" (once there is a profile) and the profile's
    /// dialog.
    pub fn person_rows(&self, picker: &super::Picker) -> Vec<PersonRow> {
        if !picker.is_empty() {
            return Vec::new();
        }
        let mine = self.profile.iter().map(|p| PersonRow::Mine(p.name.clone()));
        mine.chain([PersonRow::Profile]).collect()
    }

    /// Runs a row of the People menu after the people: "Mine" filters by the profile's name alone.
    pub(super) fn choose_person_row(&mut self, row: Option<PersonRow>) {
        match row {
            Some(PersonRow::Mine(name)) => {
                self.toggle_in_search('@', None);
                self.toggle_in_search('@', Some(name));
            }
            Some(PersonRow::Profile) => self.open_profile(),
            None => {}
        }
    }
}
