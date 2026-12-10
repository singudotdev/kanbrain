//! kanbrain at the user's level (`kb init --user`), from the app: offered where the person decides, not forced.
//! The add-project dialog has a box for it, the Update asks once, and the Commands palette sets it up or removes it any
//! time. All of it is [`kanbrain_core::cli::user_level`]'s; a no is remembered in the app's state folder, which `kb`
//! reads too. Update itself refreshes it once it's set up, as `kb init --all` does, so nothing here does.

use super::{Board, Confirm, Mode};
use crate::remembered;
use crate::text::event::{KeyCode, KeyEvent};
use kanbrain_core::cli::user_level;

impl Board {
    /// Whether kanbrain is set up at user level; `None` when the agents' folders aren't known (no home folder).
    pub fn user_level_installed(&self) -> Option<bool> {
        self.user_level_homes.as_ref().map(user_level::installed)
    }

    /// Whether to offer the setup: not set up, not declined before, and the app has somewhere to remember a no.
    pub fn user_level_offered(&self) -> bool {
        self.user_level_homes
            .as_ref()
            .is_some_and(|homes| user_level::offerable(homes, remembered::folder().as_deref()))
    }

    /// Sets it up as `kb init --user` does: what it did, as one line; `None` where the folders aren't known.
    pub(super) fn user_level_setup(&self) -> anyhow::Result<Option<String>> {
        let Some(homes) = &self.user_level_homes else { return Ok(None) };
        let lines = user_level::init(homes)?;
        Ok(Some(format!("kanbrain is set up for all your agents ({})", lines.join("; "))))
    }

    /// [`Self::user_level_setup`], said in the status bar.
    pub fn set_up_user_level(&mut self) {
        match self.user_level_setup() {
            Ok(Some(said)) => self.notify(said),
            Ok(None) => {}
            Err(e) => self.notify_error(&e),
        }
    }

    /// Takes it out as `kb deinit --user` does, which also means no more offers, and says so.
    pub fn remove_user_level(&mut self) {
        let Some(homes) = &self.user_level_homes else { return };
        match user_level::remove(homes, remembered::folder().as_deref()) {
            Ok(lines) => self.notify(lines.join("; ")),
            Err(e) => self.notify_error(&e),
        }
    }

    /// Remembers the no, so nothing asks again.
    fn decline_user_level(&mut self) {
        let Some(folder) = remembered::folder() else { return };
        if let Err(e) = user_level::decline(&folder) {
            self.notify(format!("couldn't remember that: {e}"));
        }
    }

    /// The question before the update: `y` or `enter` sets it up, `esc` or `n` declines, and either goes on to the
    /// update's own confirmation.
    pub(super) fn key_user_level_question(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('y') | KeyCode::Enter => self.confirm(Confirm::UserLevel),
            KeyCode::Esc | KeyCode::Char('n') => {
                self.decline_user_level();
                self.mode = Mode::Confirm(Confirm::Update);
            }
            _ => self.mode = Mode::Confirm(Confirm::UserLevel),
        }
    }
}
