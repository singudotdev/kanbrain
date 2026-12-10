//! References in the texts the app shows and edits: where the images and files a text links are
//! ([`Board::images`]), whether URLs are previewed ([`Board::toggle_url_previews`]), and a file pasted or dropped into
//! the text editor ([`Board::attach_into_editor`]), imported or referenced as `kb attach` does.

use super::{Board, Mode, Target};
use crate::previews::Images;
use kanbrain_core::attach::{Mode as How, Source};
use std::path::PathBuf;

impl Board {
    /// What the images and links of a text written in the brain at `src` point to.
    pub fn images(&self, src: usize) -> Images {
        let brain = self.sources[src].brain();
        Images {
            brain: brain.store.dir().to_path_buf(),
            root: brain.repo_root(),
            previews: self.previews.clone(),
            enabled: self.url_previews,
        }
    }

    /// Turns the previews of images linked by URL on or off. Turned back on, the ones that failed are tried again.
    pub fn toggle_url_previews(&mut self) {
        self.url_previews = !self.url_previews;
        if self.url_previews {
            self.previews.retry_failed();
        }
        self.notify(if self.url_previews { "Previews of image URLs on" } else { "Previews of image URLs off" });
    }

    /// The brain the text being edited belongs to.
    fn editing_in(&self) -> Option<usize> {
        let Mode::Edit(edit) = &self.mode else { return None };
        match edit.target {
            Target::Project(src) | Target::RepoNotes(src) => Some(src),
            target => target.key().map(|key| key.src),
        }
    }

    /// Puts a reference to each of `sources` in the text being edited, at the cursor, one to a line, as `kb attach` makes
    /// them: a file of the project (under the folder that holds `.brain/`) is linked where it is, any other file or
    /// bytes (an image pasted from the clipboard) is copied into the brain's `assets/`, within its import limit.
    /// A source that fails is said in the status bar, the rest still go in. With no text being edited, says to open one.
    pub fn attach_into_editor(&mut self, sources: &[Source<'_>]) {
        let Some(src) = self.editing_in() else {
            self.notify("Open a description or a comment to drop a file or paste an image into it");
            return;
        };
        if matches!(&self.mode, Mode::Edit(edit) if edit.merge.is_some()) {
            self.notify("Settle the conflicts first: nothing can be added to the text meanwhile");
            return;
        }
        let mut links = Vec::new();
        let mut failed = Vec::new();
        for source in sources {
            match self.sources[src].brain().reference(*source, How::Auto, None) {
                Ok(reference) => links.push(reference.link),
                Err(e) => failed.push(format!("{e:#}")),
            }
        }
        if !links.is_empty() {
            self.paste(&links.join("\n"));
        }
        if !failed.is_empty() {
            self.notify(failed.join("; "));
        }
    }

    /// [`attach_into_editor`](Self::attach_into_editor) for files dropped on the window.
    pub fn drop_files(&mut self, files: &[PathBuf]) {
        let sources: Vec<Source<'_>> = files.iter().map(|file| Source::Path(file)).collect();
        self.attach_into_editor(&sources);
    }

    /// [`attach_into_editor`](Self::attach_into_editor) for an image pasted from the clipboard.
    pub fn paste_image(&mut self, bytes: &[u8]) {
        self.attach_into_editor(&[Source::Bytes(None, bytes)]);
    }
}
