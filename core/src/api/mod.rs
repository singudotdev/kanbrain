//! Operations by entry id, for the command line: what an agent (or a script)
//! does without a screen. They go through the same `Brain` actions as the desktop app, so tracking
//! rules, tag colors and file names behave exactly as there.
//!
//! - [`json`]: entries as JSON, for scripts.
//! - [`text`]: entries as compact text, for agents.
//! - [`context`]: the markdown summary an agent reads at the start of a session.

mod context;
pub mod json;
pub mod text;

use crate::brain::{Brain, NewEntry};
use crate::model::{Kind, RepoLink, Status, Task, now, one_line};
use anyhow::Result;
use jiff::Timestamp;
use std::fmt;

/// Why an operation by id was refused, as the CLI prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ApiError {
    /// No entry has this id.
    NotFound(u32),
    /// Only tasks have a status; this entry is a note or decision.
    NotATask(u32, Kind),
    /// Only decisions are accepted or rejected; this entry is a task or note.
    NotADecision(u32, Kind),
    /// Only notes are reviewed, retired or replaced; this entry is a task or decision.
    NotANote(u32, Kind),
    /// A title, comment or description that is empty once trimmed.
    Empty(&'static str),
    /// A link from an entry to itself.
    SelfLink(u32),
    /// A note or decision named in `block` or `unblock`: only tasks block or are blocked.
    NotBlockable(u32, Kind),
    /// A task blocked by itself.
    SelfBlock(u32),
    /// The entry has no comment at this index (counting from 0).
    NoComment(u32, usize),
    /// A link to a repository that isn't another one of this brain's project, or can't be read.
    NoRepo(String),
    /// A link to an entry that the other repository doesn't have.
    NotFoundIn(RepoLink),
    /// A name that isn't one: none, or several, or with parentheses.
    BadName(String),
    /// No entry has this tag.
    NoTag(String),
    /// Archiving a task that isn't done: only finished work is archived.
    NotDone(u32),
    /// Unarchiving a task only the automatic setting archives, by its age: it stays so until it changes or the
    /// setting does.
    ArchivedByAge(u32),
    /// Making a user of, or renaming a user to, a name that already is one.
    PersonExists(String),
    /// A user that isn't in the list of the board's users.
    NoUser(String),
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::NotFound(id) => write!(f, "no entry #{id}"),
            ApiError::NotATask(id, kind) => write!(f, "#{id} is a {}: only tasks have a status", kind.as_str()),
            ApiError::NotADecision(id, kind) => {
                write!(f, "#{id} is a {}: only decisions are accepted or rejected", kind.as_str())
            }
            ApiError::NotANote(id, kind) => {
                write!(f, "#{id} is a {}: only notes are reviewed, retired or replaced", kind.as_str())
            }
            ApiError::Empty(what) => write!(f, "the {what} is empty"),
            ApiError::SelfLink(id) => write!(f, "#{id} can't link to itself"),
            ApiError::NotBlockable(id, kind) => {
                write!(f, "#{id} is a {}: only tasks block or are blocked", kind.as_str())
            }
            ApiError::SelfBlock(id) => write!(f, "#{id} can't be blocked by itself"),
            ApiError::NoComment(id, index) => write!(f, "#{id} has no comment {}", index + 1),
            ApiError::NoRepo(repo) => write!(f, "`{repo}` isn't another repository of this project"),
            ApiError::NotFoundIn(link) => write!(f, "no entry {link}"),
            ApiError::BadName(name) => {
                write!(f, "`{name}` isn't one name: a name has no spaces, commas or parentheses")
            }
            ApiError::PersonExists(name) => write!(f, "`{name}` is already a user of this board"),
            ApiError::NoUser(name) => write!(f, "`{name}` isn't one of this board's users (`kb user` lists them)"),
            ApiError::NoTag(tag) => write!(f, "no entry is tagged #{tag}"),
            ApiError::NotDone(id) => write!(f, "#{id} isn't done: only done tasks are archived"),
            ApiError::ArchivedByAge(id) => write!(
                f,
                "#{id} is archived by the automatic setting (`kb archive --after`), by its age: change the task, or \
                 the setting, to bring it back"
            ),
        }
    }
}

impl std::error::Error for ApiError {}

impl Brain {
    /// The entry with this id, or `NotFound`.
    pub fn entry(&self, id: u32) -> Result<&Task, ApiError> {
        self.task(id).ok_or(ApiError::NotFound(id))
    }

    /// Creates an entry and returns its id. Links must point at existing entries.
    pub fn add(&mut self, new: NewEntry) -> Result<u32> {
        if new.title.trim().is_empty() {
            return Err(ApiError::Empty("title").into());
        }
        for &link in &new.links {
            self.entry(link)?;
        }
        self.check_repo_links(&new.repo_links)?;
        let new = NewEntry { title: one_line(&new.title), ..new };
        self.create(new)
    }

    /// Moves a task to `status`; `doing` starts its clock.
    #[deprecated(since = "0.6.3", note = "use `Brain::set_status`, which also says whether the status changed")]
    pub fn change_status(&mut self, id: u32, status: Status) -> Result<()> {
        self.set_status(id, status).map(drop)
    }

    /// Adds a timestamped comment, e.g. progress notes from an agent.
    #[deprecated(since = "0.6.3", note = "use `Brain::add_comment`")]
    pub fn comment(&mut self, id: u32, text: &str) -> Result<()> {
        self.add_comment(id, text).map(drop)
    }

    /// Replaces the description.
    #[deprecated(since = "0.6.3", note = "use `Brain::set_description`")]
    pub fn describe(&mut self, id: u32, text: &str) -> Result<()> {
        self.set_description(id, text).map(drop)
    }

    /// Adds links from `id` to each of `others` and of `repo_links` (entries of the project's other
    /// repositories), skipping ones it already has. Each entry of this brain it wasn't related to logs it on both
    /// sides; each link to another repository's entry that it didn't have, here only, as that file isn't written.
    pub fn link(&mut self, id: u32, others: &[u32], repo_links: &[RepoLink]) -> Result<()> {
        for &other in others {
            if other == id {
                return Err(ApiError::SelfLink(id).into());
            }
            self.entry(other)?;
        }
        self.check_repo_links(repo_links)?;
        let index = self.index_of(id)?;
        let mut new: Vec<u32> = Vec::new();
        for &other in others {
            if !self.are_related(id, other) && !new.contains(&other) {
                new.push(other);
            }
        }
        let now = now();
        let task = &mut self.tasks[index];
        let mut added: Vec<String> = new.iter().map(u32::to_string).collect();
        for &other in others {
            if !task.links.contains(&other) {
                task.links.push(other);
            }
        }
        for link in repo_links {
            if !task.repo_links.contains(link) {
                task.repo_links.push(link.clone());
                added.push(link.to_string());
            }
        }
        task.relate(now, self.author, &added, &[]);
        self.store.save(task)?;
        // After the entry that keeps the links: a save that fails before leaves no side saying they're related.
        for &other in &new {
            let back = self.index_of(other)?;
            self.tasks[back].relate(now, self.author, &[id.to_string()], &[]);
            self.store.save(&mut self.tasks[back])?;
        }
        Ok(())
    }

    /// Makes task `id` blocked by each of the tasks `by` and of `repo_by` (tasks of the project's other repositories),
    /// skipping ones it already is blocked by. It stays blocked while any of its blockers isn't done. Returns whether
    /// anything was added. Only `id` is written: what a task blocks is derived.
    pub fn block(&mut self, id: u32, by: &[u32], repo_by: &[RepoLink]) -> Result<bool> {
        let index = self.index_of(id)?;
        self.check_blockable(id)?;
        for &blocker in by {
            if blocker == id {
                return Err(ApiError::SelfBlock(id).into());
            }
            self.check_blockable(blocker)?;
        }
        self.check_repo_links(repo_by)?;
        let task = &mut self.tasks[index];
        let before = (task.blocked_by.len(), task.repo_blocked_by.len());
        for &blocker in by {
            if !task.blocked_by.contains(&blocker) {
                task.blocked_by.push(blocker);
            }
        }
        for blocker in repo_by {
            if !task.repo_blocked_by.contains(blocker) {
                task.repo_blocked_by.push(blocker.clone());
            }
        }
        let changed = before != (task.blocked_by.len(), task.repo_blocked_by.len());
        if changed {
            self.store.save(task)?;
        }
        Ok(changed)
    }

    /// Stops task `id` being blocked by each of `by` and `repo_by`, whether or not they still exist. Returns whether
    /// anything was removed.
    pub fn unblock(&mut self, id: u32, by: &[u32], repo_by: &[RepoLink]) -> Result<bool> {
        let index = self.index_of(id)?;
        self.check_blockable(id)?;
        let task = &mut self.tasks[index];
        let before = (task.blocked_by.len(), task.repo_blocked_by.len());
        task.blocked_by.retain(|b| !by.contains(b));
        task.repo_blocked_by.retain(|b| !repo_by.contains(b));
        let changed = before != (task.blocked_by.len(), task.repo_blocked_by.len());
        if changed {
            self.store.save(task)?;
        }
        Ok(changed)
    }

    /// `NotFound` for an id nothing has, `NotBlockable` for a note or decision.
    fn check_blockable(&self, id: u32) -> Result<(), ApiError> {
        match self.entry(id)?.kind {
            Kind::Task => Ok(()),
            kind => Err(ApiError::NotBlockable(id, kind)),
        }
    }

    /// Checks that each link names another repository of this project, and an entry it has.
    fn check_repo_links(&self, links: &[RepoLink]) -> Result<(), ApiError> {
        for link in links {
            let other = self.sibling(&link.repo).ok_or_else(|| ApiError::NoRepo(link.repo.clone()))?;
            other.task(link.id).ok_or_else(|| ApiError::NotFoundIn(link.clone()))?;
        }
        Ok(())
    }

    /// Entries matching every whitespace-separated term in their title, tags, description or comments
    /// (`#term` matches a tag prefix only), case-insensitive: [`search_with`](Self::search_with) without a filter.
    pub fn search(&self, query: &str) -> Vec<&Task> {
        self.search_with(query, &SearchFilter::default())
    }

    /// [`search`](Self::search) among the entries `filter` keeps, best match first: the most found in titles, then
    /// tags, descriptions and comments; then tasks not done; then newest first. No term at all keeps every entry the
    /// filter does.
    pub fn search_with(&self, query: &str, filter: &SearchFilter) -> Vec<&Task> {
        let terms: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let mut found: Vec<(u32, &Task)> = self
            .tasks
            .iter()
            .filter(|t| filter.keeps(t))
            .filter_map(|t| {
                let mut weights = terms.iter().map(|term| t.term_weight(term));
                weights.try_fold(0, |sum, weight| (weight > 0).then_some(sum + weight)).map(|score| (score, t))
            })
            .collect();
        found.sort_by_key(|&(score, t)| {
            (std::cmp::Reverse(score), t.is_task() && t.status == Status::Done, std::cmp::Reverse(t.id))
        });
        found.into_iter().map(|(_, t)| t).collect()
    }
}

/// Which entries a search looks among: every condition given must hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SearchFilter {
    /// Tasks in one of these statuses (notes and decisions have none, so they're left out); empty: any entry.
    pub statuses: Vec<Status>,
    /// Entries with this tag, lowercase and without `#`.
    pub tag: Option<String>,
    /// Entries assigned to this person, whatever the case.
    pub assigned: Option<String>,
    /// Entries changed at or after this moment (see [`Task::last_change`]).
    pub since: Option<Timestamp>,
}

impl SearchFilter {
    /// Whether `task` is among those searched.
    fn keeps(&self, task: &Task) -> bool {
        (self.statuses.is_empty() || task.is_task() && self.statuses.contains(&task.status))
            && self.tag.as_ref().is_none_or(|tag| task.tags.contains(tag))
            && self.assigned.as_ref().is_none_or(|name| task.is_assigned_to(name))
            && self.since.is_none_or(|since| task.last_change() >= since)
    }

    /// Whether it keeps every entry.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[cfg(test)]
#[path = "../../tests/api.rs"]
mod tests;
