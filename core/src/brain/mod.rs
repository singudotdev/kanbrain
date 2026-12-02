//! The brain: every entry in the data folder, and the operations on them. Time is always tracked: each task in `doing`
//! has its clock running. `doing` holds one task started by a person (starting another is refused, not made room for);
//! agents', which may run one per subagent, aren't limited. Each brain (the central one, each project repository) has
//! its own, so work in different projects can run side by side. The command line and the desktop app both go through
//! it, so tracking rules, tag colors and file names behave the same everywhere. It holds no screen state; the desktop
//! app keeps its own.
//!
//! - [`actions`]: changes to entries and tags, each written to disk immediately.
//! - [`report`]: time per task or tag over a period, from the tracked sessions.
//! - [`calendar`]: each day's interactions over a period: sessions, moves, comments, new entries.

mod actions;
mod calendar;
mod report;
#[cfg(test)]
#[path = "../../tests/brain.rs"]
mod tests;

pub use actions::NewEntry;
pub use calendar::{Calendar, CalendarView, Day, Event, Show, What};
pub use report::{Group, Report, ReportRow, ReportView, Slot};

use crate::api::ApiError;
use crate::model::{Author, Kind, RepoLink, Status, Task, now};
use crate::projects::{self, ProjectInfo};
use crate::store::{self, Skipped, Store};
use crate::tags::TagColors;
use anyhow::{Context, Result};
use jiff::SignedDuration;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// A task that blocks another, as [`Brain::blockers`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Blocker {
    /// `#3` for a task of the same brain, `web#4` for one of another repository.
    pub name: String,
    /// Its title; `None` when its repository can't be read.
    pub title: Option<String>,
    /// Where it stands; `None` when its repository can't be read.
    pub status: Option<Status>,
    /// Whether it still blocks: it isn't done, or it can't be known.
    pub open: bool,
}

impl Blocker {
    /// `#3 title (doing)`; `web#4 (can't be read)` when its repository can't be read.
    pub fn said(&self) -> String {
        match (&self.title, self.status) {
            (Some(title), Some(status)) => format!("{} {title} ({})", self.name, status.as_str()),
            _ => format!("{} (can't be read)", self.name),
        }
    }

    /// `task`, named `name`; a note or decision doesn't block.
    fn new(name: String, task: &Task) -> Self {
        let open = task.is_task() && task.status != Status::Done;
        Self { name, title: Some(task.title.clone()), status: Some(task.status), open }
    }
}

/// Every entry in the data folder, with the tag colors.
#[derive(Debug)]
pub struct Brain {
    /// The data folder entries are read from and written to.
    pub store: Store,
    /// Every entry, in no particular order.
    pub tasks: Vec<Task>,
    /// Tag → color assignments, kept in `tags.md`.
    pub tag_colors: TagColors,
    /// Files skipped by the last load, with why; the desktop app shows them.
    pub warnings: Vec<String>,
    /// What a project's repository knows of its project; `None` for the central brain.
    pub project: Option<ProjectInfo>,
    /// The central brain, which lists the projects and keeps their shared cards. `None` (as from
    /// [`Brain::open`]) leaves the project's description and sibling repositories out.
    pub central: Option<PathBuf>,
    /// Who the comments and status changes made through this brain are recorded as: a person unless
    /// the command line found it runs for an agent.
    pub author: Author,
    /// The brain's automatic archiving (see [`Brain::is_archived`]): done tasks last changed longer ago than this
    /// count as archived; `None` (the default) archives none that way. Kept in the brain's `settings` file.
    pub archive_after: Option<SignedDuration>,
}

impl Brain {
    /// Loads every entry and the tag colors.
    pub fn open(store: Store) -> Result<Self> {
        Self::open_with(store, None)
    }

    /// Loads every entry and the tag colors, knowing the central brain if `central` is given. A brain in an older
    /// data format is migrated first, as it's opened to be changed (see [`crate::migrate`]).
    fn open_with(store: Store, central: Option<PathBuf>) -> Result<Self> {
        Self::open_skipping(store, central).map(|(brain, _)| brain)
    }

    /// [`Brain::open_with`], with the files its load skipped, which [`Brain::warnings`] says only as text.
    fn open_skipping(store: Store, central: Option<PathBuf>) -> Result<(Self, Vec<Skipped>)> {
        crate::migrate::migrate(&store)?;
        let mut brain = Self {
            store,
            tasks: Vec::new(),
            tag_colors: TagColors::default(),
            warnings: Vec::new(),
            project: None,
            central,
            author: Author::Human,
            archive_after: None,
        };
        let skipped = brain.reload_skipping()?;
        Ok((brain, skipped))
    }

    /// Loads every entry and the tag colors as the files have them, writing nothing: for reading a brain
    /// nobody is working in, such as another repository's to show links to it, or to complete a command
    /// line. [`Brain::open`] also repairs what it finds, in files that may be in another git repository.
    pub fn read_only(store: Store) -> Result<Self> {
        let (tasks, skipped) = store.load_entries()?;
        let warnings = skipped.iter().map(ToString::to_string).collect();
        let tag_colors = store.load_tag_colors()?;
        let archive_after = store.load_settings()?.archive_after;
        Ok(Self {
            store,
            tasks,
            tag_colors,
            warnings,
            project: None,
            central: None,
            author: Author::Human,
            archive_after,
        })
    }

    /// Loads every entry, knowing the central brain at `central` (see [`Brain::central`]), and so the
    /// project's other repositories, whose deleted entries' links it drops.
    pub fn open_in(store: Store, central: &Path) -> Result<Self> {
        Self::open_with(store, Some(central.to_path_buf()))
    }

    /// [`Brain::open_in`], with the files its load skipped, typed: for the command line, which says only those an
    /// entry's.
    pub(crate) fn open_in_skipping(store: Store, central: &Path) -> Result<(Self, Vec<Skipped>)> {
        Self::open_skipping(store, Some(central.to_path_buf()))
    }

    /// [`Brain::open_in_skipping`], or, for a command on entry `alone` that changes it and no other, only that entry:
    /// its file read, rather than every entry's. Only when that file is the only one named for it and reads as it:
    /// otherwise (renamed by hand, a sync conflict's copy beside it, broken) every entry is read and repaired, as the
    /// copy is given an id of its own and the broken file is said. Nothing else is repaired then: the next command
    /// reading the whole brain does.
    pub(crate) fn open_for(store: Store, central: &Path, alone: Option<u32>) -> Result<(Self, Vec<Skipped>)> {
        if let Some(id) = alone {
            crate::migrate::migrate(&store)?;
            let (tasks, skipped) = store.load_named(id)?;
            if skipped.is_empty() && matches!(tasks.as_slice(), [task] if task.id == id) {
                let archive_after = store.load_settings()?.archive_after;
                let brain = Self {
                    store,
                    tasks,
                    tag_colors: TagColors::default(),
                    warnings: Vec::new(),
                    project: None,
                    central: Some(central.to_path_buf()),
                    author: Author::Human,
                    archive_after,
                };
                return Ok((brain, skipped));
            }
        }
        Self::open_in_skipping(store, central)
    }

    /// Re-reads every file from disk.
    pub fn reload(&mut self) -> Result<()> {
        self.reload_skipping().map(drop)
    }

    /// [`Brain::reload`], returning the files it skipped, which [`Brain::warnings`] says as text.
    fn reload_skipping(&mut self) -> Result<Vec<Skipped>> {
        let (tasks, skipped) = self.store.load_entries()?;
        self.tasks = tasks;
        self.warnings = skipped.iter().map(ToString::to_string).collect();
        self.tag_colors = self.store.load_tag_colors()?;
        self.archive_after = self.store.load_settings()?.archive_after;
        self.repair()?;
        Ok(skipped)
    }

    /// Re-reads only `files`, of this brain's folder, that another program changed, added or deleted since they were
    /// read, and repairs what [`Brain::reload`] does: an agent's write costs reading the file it wrote, where a reload
    /// reads every entry. Any other file of the folder (the tag colors, the project's) reads the brain again whole.
    pub fn reload_files(&mut self, files: &[PathBuf]) -> Result<()> {
        let dir = self.store.dir();
        if files.iter().any(|file| file.parent() != Some(dir) || !store::is_task_file(file)) {
            return self.reload();
        }
        // As every read: a brain a newer kanbrain wrote is refused before anything misreads it.
        crate::migrate::check(dir)?;
        // By their names, all in this folder: a path spelled otherwise (`dir/./x.md`) or given twice would leave the
        // entry read before beside the one read again, two of one id.
        let mut names: Vec<&OsStr> = files.iter().filter_map(|file| file.file_name()).collect();
        names.sort_unstable();
        names.dedup();
        let gone = |path: &PathBuf| path.file_name().is_some_and(|name| names.binary_search(&name).is_ok());
        self.tasks.retain(|task| task.path.as_ref().is_none_or(|path| !gone(path)));
        // Said as `file: why` (see `Skipped`), the warnings of the files read again go before they're read.
        let said = |warning: &String| {
            names.iter().any(|name| warning.strip_prefix(&*name.to_string_lossy()).is_some_and(|w| w.starts_with(": ")))
        };
        self.warnings.retain(|warning| !said(warning));
        let files: Vec<PathBuf> = names.iter().map(|name| dir.join(name)).collect();
        let (tasks, skipped) = self.store.load_files(&files);
        self.tasks.extend(tasks);
        self.warnings.extend(skipped.iter().map(ToString::to_string));
        self.repair()
    }

    /// What every read of the files mends, in the files too: ids shared, several tasks doing, links to entries gone.
    fn repair(&mut self) -> Result<()> {
        self.renumber_shared_ids()?;
        self.keep_one_person_doing()?;
        self.drop_dangling_links()?;
        self.remember_highest_id()?;
        self.project = projects::info(self.store.dir(), self.central.as_deref());
        self.drop_dangling_repo_links()?;
        self.sync_tag_colors()
    }

    /// The entry with this id.
    pub fn task(&self, id: u32) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// Index into `tasks` of the entry with this id.
    pub(crate) fn find(&self, id: u32) -> Option<usize> {
        self.tasks.iter().position(|t| t.id == id)
    }

    /// Index into `tasks` of the entry with this id, or `NotFound`: for actions on an entry by its id.
    pub(crate) fn index_of(&self, id: u32) -> Result<usize, ApiError> {
        self.find(id).ok_or(ApiError::NotFound(id))
    }

    /// The tasks whose clock is running: those in `doing`.
    pub fn running(&self) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(|t| t.is_running())
    }

    /// The task in `doing` that a person started, if any: there's one at most.
    pub fn person_doing(&self) -> Option<u32> {
        self.tasks.iter().find(|t| t.doing_by(Author::Human)).map(|t| t.id)
    }

    /// Whether `task` is archived: a done task archived by hand, or last changed longer ago than the brain's
    /// automatic setting ([`Brain::archive_after`]). Archived tasks stay in their files, found by `search` and `show`;
    /// the lists, the context and the board leave them out.
    pub fn is_archived(&self, task: &Task) -> bool {
        task.is_archived(self.archive_after, now())
    }

    /// Tasks with `status`, most recently moved there first.
    pub fn column(&self, status: Status) -> Vec<&Task> {
        column(&self.tasks, status)
    }

    /// Entries that link to the one with this id, oldest first.
    pub fn backlinks(&self, id: u32) -> Vec<&Task> {
        let mut from: Vec<&Task> = self.tasks.iter().filter(|t| t.links.contains(&id)).collect();
        from.sort_by_key(|t| t.id);
        from
    }

    /// Entries related to the one with this id, whichever side stores the link: notes, then
    /// decisions, then tasks, newest first within each.
    pub fn related(&self, id: u32) -> Vec<&Task> {
        let links = self.task(id).map_or(&[][..], |t| t.links.as_slice());
        let mut related: Vec<&Task> =
            self.tasks.iter().filter(|t| t.id != id && (links.contains(&t.id) || t.links.contains(&id))).collect();
        related.sort_by_key(|t| (related_rank(t.kind), std::cmp::Reverse(t.id)));
        related
    }

    /// The tasks blocking `task`, those of the project's other repositories too, as `block` set them: each with
    /// whether it still blocks. A blocker deleted since is left out; one in a repository that can't be read is
    /// listed with nothing known of it, and blocks.
    pub fn blockers(&self, task: &Task) -> Vec<Blocker> {
        let mut found: Vec<Blocker> = task
            .blocked_by
            .iter()
            .filter_map(|&id| self.task(id))
            .map(|t| Blocker::new(format!("#{}", t.id), t))
            .collect();
        let mut siblings: Vec<(&str, Option<Brain>)> = Vec::new();
        for link in &task.repo_blocked_by {
            if !siblings.iter().any(|(repo, _)| *repo == link.repo) {
                siblings.push((&link.repo, self.sibling(&link.repo)));
            }
            match siblings.iter().find(|(repo, _)| *repo == link.repo).and_then(|(_, brain)| brain.as_ref()) {
                Some(other) => found.extend(other.task(link.id).map(|t| Blocker::new(link.to_string(), t))),
                None => found.push(Blocker { name: link.to_string(), title: None, status: None, open: true }),
            }
        }
        found
    }

    /// The blockers of `task` that still block it: none for a task that is done, as there's nothing left to wait for.
    pub fn open_blockers(&self, task: &Task) -> Vec<Blocker> {
        if !task.is_task() || task.status == Status::Done {
            return Vec::new();
        }
        self.blockers(task).into_iter().filter(|b| b.open).collect()
    }

    /// The tasks of this brain that `id` blocks (it's among their blockers, done or not), lowest id first.
    pub fn blocks(&self, id: u32) -> Vec<&Task> {
        let mut blocked: Vec<&Task> = self.tasks.iter().filter(|t| t.blocked_by.contains(&id)).collect();
        blocked.sort_by_key(|t| t.id);
        blocked
    }

    /// The tasks of the project's other repositories that the one with this id blocks, as `(repository, task)`, by
    /// repository, then lowest id first. A repository that can't be read is left out.
    pub fn repo_blocks(&self, id: u32) -> Vec<(String, Task)> {
        let Some(project) = &self.project else { return Vec::new() };
        let here = RepoLink { repo: project.repo.clone(), id };
        let mut blocked = Vec::new();
        for (name, _) in &project.siblings {
            let Some(other) = self.sibling(name) else { continue };
            let mut found: Vec<Task> = other.tasks.into_iter().filter(|t| t.repo_blocked_by.contains(&here)).collect();
            found.sort_by_key(|t| t.id);
            blocked.extend(found.into_iter().map(|t| (name.clone(), t)));
        }
        blocked
    }

    /// Whether the two entries are related, whichever side stores the link.
    pub fn are_related(&self, a: u32, b: u32) -> bool {
        let links = |x: u32, y: u32| self.task(x).is_some_and(|t| t.links.contains(&y));
        links(a, b) || links(b, a)
    }

    /// The brain of the project's repository named `repo`, read from disk without changing it, to check or
    /// show links to its entries. `None` when this brain isn't in a project, the project has no such other
    /// repository, or its folder is gone: it's never created here.
    pub fn sibling(&self, repo: &str) -> Option<Brain> {
        let (_, dir) = self.project.as_ref()?.siblings.iter().find(|(name, _)| name == repo)?;
        if !dir.is_dir() {
            return None;
        }
        Brain::read_only(Store::at(dir).ok()?).ok()
    }

    /// Entries of the project's other repositories related to the one with this id, whichever side
    /// stores the link, as `(repository, entry)`: by repository, then as [`Brain::related`] orders them.
    /// A repository that can't be read, or an entry deleted there since, is left out.
    pub fn repo_related(&self, id: u32) -> Vec<(String, Task)> {
        let Some(project) = &self.project else { return Vec::new() };
        let links = self.task(id).map_or(&[][..], |t| t.repo_links.as_slice());
        let here = RepoLink { repo: project.repo.clone(), id };
        let mut related = Vec::new();
        for (name, _) in &project.siblings {
            let Some(other) = self.sibling(name) else { continue };
            let mut found: Vec<Task> = other
                .tasks
                .into_iter()
                .filter(|t| links.contains(&RepoLink { repo: name.clone(), id: t.id }) || t.repo_links.contains(&here))
                .collect();
            found.sort_by_key(|t| (related_rank(t.kind), std::cmp::Reverse(t.id)));
            related.extend(found.into_iter().map(|t| (name.clone(), t)));
        }
        related
    }

    /// All tags in use, sorted.
    pub fn all_tags(&self) -> Vec<String> {
        let mut tags: Vec<String> = self.tasks.iter().flat_map(|t| t.tags.iter().cloned()).collect();
        tags.sort();
        tags.dedup();
        tags
    }

    /// Takes the id for a new entry: one more than the highest ever given, by `last-id`, the entries in memory or
    /// the entry files there are (one that doesn't parse holds its id too), whichever is higher, since another
    /// program may have added one since this brain loaded.
    /// It's recorded before the entry is written, so a failure in between leaves a gap, never a reused id.
    fn take_id(&self) -> Result<u32> {
        let highest = self.tasks.iter().map(|t| t.id).chain(self.store.file_ids()).max().unwrap_or(0);
        // A hand-edited `- id:` or `last-id` can be the largest id there is; wrapping to 0 would hand it out again
        // and again, each new entry over the last's file.
        let id = highest.max(self.store.last_id()).checked_add(1).context("no ids left: the highest id is taken")?;
        self.store.save_last_id(id)?;
        Ok(id)
    }

    /// Links to entries of the project's other repositories that were deleted there (by hand, or by an
    /// older version) are removed, as deleting in the app does. Only where that repository can be read:
    /// one whose folder is missing for now, an unmounted disk say, keeps the links to it. So does an entry whose
    /// file is there but doesn't parse, and one newer than the repository's `last-id`, as on a branch checked out
    /// from before it was added: neither was deleted.
    fn drop_dangling_repo_links(&mut self) -> Result<()> {
        let mut repos: Vec<&str> = self.tasks.iter().flat_map(Task::repo_ties).map(|l| l.repo.as_str()).collect();
        repos.sort_unstable();
        repos.dedup();
        let mut gone: Vec<RepoLink> = Vec::new();
        for repo in repos {
            let Some(other) = self.sibling(repo) else { continue };
            // An older brain may have no `last-id`: the highest id of its files stands in.
            let files = other.store.file_ids();
            let last = other.store.last_id().max(files.iter().copied().max().unwrap_or(0));
            for link in self.tasks.iter().flat_map(Task::repo_ties).filter(|l| l.repo == repo) {
                let deleted = other.task(link.id).is_none() && !files.contains(&link.id) && link.id <= last;
                if deleted && !gone.contains(link) {
                    gone.push(link.clone());
                }
            }
        }
        for link in &gone {
            self.drop_repo_links_to(link)?;
        }
        Ok(())
    }

    /// Two entries with one id, a sync tool's conflict copy (`0005-title (conflicted copy).md`) or one added on
    /// two machines at once, would each take commands meant for the other, and saving one could overwrite the
    /// other's file: all but one get new ids. The one kept is under its own name, else the oldest.
    fn renumber_shared_ids(&mut self) -> Result<()> {
        // Most reads share none: telling which to keep names every entry's file, a while for a long brain.
        let mut ids = std::collections::HashSet::with_capacity(self.tasks.len());
        if self.tasks.iter().all(|t| ids.insert(t.id)) {
            return Ok(());
        }
        let own_name =
            |t: &Task| t.path.as_ref().and_then(|p| p.file_name()).is_some_and(|n| *n == *store::file_name(t));
        let mut order: Vec<usize> = (0..self.tasks.len()).collect();
        let key = |i: usize| {
            let t = &self.tasks[i];
            (t.id, !own_name(t), t.created, t.path.as_ref())
        };
        order.sort_by(|&a, &b| key(a).cmp(&key(b)));
        let mut seen = std::collections::HashSet::new();
        for i in order {
            if !seen.insert(self.tasks[i].id) {
                let id = self.take_id()?;
                let task = &mut self.tasks[i];
                task.id = id;
                self.store.save(task)?;
            }
        }
        Ok(())
    }

    /// Records the highest id among the entries when `last-id` is behind it (a folder from an older
    /// version, or entries copied in), so deleting the newest entry can't free its id.
    fn remember_highest_id(&self) -> Result<()> {
        let highest = self.tasks.iter().map(|t| t.id).max().unwrap_or(0);
        if highest > self.store.last_id() {
            self.store.save_last_id(highest)?;
        }
        Ok(())
    }

    /// `doing` holds one task started by a person: data from older versions, hand edits or a sync conflict
    /// can leave several there, and all but the most recently started are parked. Agents' tasks are left
    /// alone.
    fn keep_one_person_doing(&mut self) -> Result<()> {
        let doing = |t: &&mut Task| t.doing_by(Author::Human);
        let Some(latest) = self.tasks.iter_mut().filter(doing).map(|t| (t.status_since(), t.id)).max() else {
            return Ok(());
        };
        let now = now();
        for task in self.tasks.iter_mut().filter(doing) {
            if (task.status_since(), task.id) != latest {
                task.set_status(Status::Parked, now, self.author);
                self.store.save(task)?;
            }
        }
        Ok(())
    }

    /// Entries deleted outside kanbrain (by hand, `rm`, a sync) leave links to them behind; they're
    /// removed so nothing points at an entry that's gone. One whose file is there but doesn't parse isn't gone.
    fn drop_dangling_links(&mut self) -> Result<()> {
        let mut ids = self.store.file_ids();
        ids.extend(self.tasks.iter().map(|t| t.id));
        for task in &mut self.tasks {
            let before = task.links.len();
            task.links.retain(|link| ids.contains(link));
            let blockers = task.blocked_by.len();
            task.blocked_by.retain(|blocker| ids.contains(blocker));
            if task.links.len() != before || task.blocked_by.len() != blockers {
                self.store.save(task)?;
            }
        }
        Ok(())
    }

    /// Colors any new tags, oldest entries first so earlier tags claim colors first.
    fn sync_tag_colors(&mut self) -> Result<()> {
        // Most reads find none new: ordering every entry by age for them took a while in a long brain.
        if self.tasks.iter().flat_map(|t| &t.tags).all(|tag| self.tag_colors.get(tag).is_some()) {
            return Ok(());
        }
        let mut by_age: Vec<&Task> = self.tasks.iter().collect();
        by_age.sort_by_key(|t| t.id);
        if self.tag_colors.assign(by_age.iter().flat_map(|t| &t.tags)) {
            self.store.save_tag_colors(&self.tag_colors)?;
        }
        Ok(())
    }
}

/// [`Brain::column`] of `tasks`, for `list`, which reads them without a `Brain`'s other parts.
pub(crate) fn column(tasks: &[Task], status: Status) -> Vec<&Task> {
    let mut column: Vec<&Task> = tasks.iter().filter(|t| t.is_task() && t.status == status).collect();
    column.sort_by(|a, b| b.status_since().cmp(&a.status_since()).then(b.id.cmp(&a.id)));
    column
}

/// Where a kind's related entries are listed: notes and decisions (what a task needs to know) before tasks.
fn related_rank(kind: Kind) -> u8 {
    match kind {
        Kind::Note => 0,
        Kind::Decision => 1,
        Kind::Task => 2,
    }
}
