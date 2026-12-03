//! The "as" field of a new comment, which makes it speak for a person (`kb comment --as`): which people it suggests
//! and what its keys do.

use super::{Board, Edit, Mode};
use crate::text::editor::LineInput;
use crate::text::event::{KeyCode, KeyEvent, KeyModifiers};
use kanbrain_core::model::same_name;
use std::collections::BTreeMap;

/// How many people the field suggests at most.
const SUGGESTED: usize = 8;

impl Board {
    /// The people the "as" field suggests for a comment on `edit`'s entry: those assigned something and those a
    /// comment already speaks for, in its brain, each as first seen, by name, filtered by what's typed (whatever the
    /// case).
    pub fn comment_people(&self, edit: &Edit) -> Vec<String> {
        let (Some(key), Some(by)) = (edit.target.key(), &edit.by) else { return Vec::new() };
        let typed = by.input.text().trim().trim_start_matches('@').to_lowercase();
        let mut people = BTreeMap::new();
        for task in &self.brain(key.src).tasks {
            let spoken = task.comments.iter().filter_map(|c| c.by.as_ref());
            for name in task.assigned.iter().chain(spoken) {
                people.entry(name.to_lowercase()).or_insert(name);
            }
        }
        let matching = people.into_iter().filter(|(lower, _)| lower.contains(&typed));
        matching.map(|(_, name)| name.clone()).take(SUGGESTED).collect()
    }

    /// Gives the "as" field the keys, or the comment's text back.
    pub fn focus_comment_as(&mut self, typing: bool) {
        if let Mode::Edit(Edit { by: Some(by), .. }) = &mut self.mode {
            by.typing = typing;
        }
    }

    /// Puts `name`, clicked among the suggestions, in the "as" field, the text getting the keys back. By name, as
    /// the form's lists: a click may arrive after the list changed.
    pub fn choose_comment_as(&mut self, name: &str) {
        let Mode::Edit(edit) = &self.mode else { return };
        if !self.comment_people(edit).iter().any(|listed| same_name(listed, name)) {
            return;
        }
        let Mode::Edit(Edit { by: Some(by), .. }) = &mut self.mode else { return };
        by.input = LineInput::new(name);
        (by.typing, by.sel) = (false, None);
    }

    /// What a key does in a new comment's editor, if the "as" field is its business: `ctrl+p` moves the keys between
    /// the text and the field; in the field `↓` `↑` move over the suggestions, `enter` or `tab` take the highlighted
    /// one, and `esc`, `enter` or `tab` give the keys back to the text. Whether the key was taken.
    pub(super) fn key_comment_as(&self, edit: &mut Edit, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let people = self.comment_people(edit);
        let Some(by) = &mut edit.by else { return false };
        match key.code {
            KeyCode::Char('p') if ctrl => by.typing = !by.typing,
            _ if !by.typing || (ctrl && key.code == KeyCode::Enter) => return false,
            KeyCode::Down => by.sel = Some(by.sel.map_or(0, |sel| sel + 1).min(people.len().saturating_sub(1))),
            KeyCode::Up => by.sel = by.sel.and_then(|sel| sel.checked_sub(1)),
            KeyCode::Esc => (by.typing, by.sel) = (false, None),
            KeyCode::Enter | KeyCode::Tab => {
                if let Some(name) = by.sel.and_then(|sel| people.get(sel)) {
                    by.input = LineInput::new(name);
                }
                (by.typing, by.sel) = (false, None);
            }
            _ => {
                by.input.on_key(key);
                by.sel = None;
            }
        }
        true
    }

    /// The person the comment on `edit` speaks for, if it is to be saved: `Ok(None)` for none. What is typed not
    /// being one name is said, and gives the "as" field the keys, for `Err`.
    pub(super) fn comment_by(&mut self, edit: &mut Edit) -> Result<Option<String>, ()> {
        match edit.by_name() {
            Ok(by) => Ok(by),
            Err(why) => {
                self.notify(why);
                edit.by.iter_mut().for_each(|by| by.typing = true);
                Err(())
            }
        }
    }
}
