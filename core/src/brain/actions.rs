//! Changes to entries, and writing reports. Every change is written to disk immediately.

use super::{Brain, ReportView};
use crate::api::ApiError;
use crate::export;
use crate::model::{
    Asked, Author, Comment, DecisionState, Kind, RepoLink, Status, Task, now, one_line, one_name, parse_names,
    same_name, sanitize_comment, sanitize_description, today,
};
use crate::projects;
use anyhow::Result;
use jiff::SignedDuration;
use std::path::PathBuf;

/// The body a new decision starts with: the usual sections of an architecture decision record.
const DECISION_TEMPLATE: &str = "### Context\n\nWhat forces us to decide, and what we know.\n\n\
                                 ### Decision\n\nWhat we chose.\n\n\
                                 ### Consequences\n\nWhat becomes easier or harder, and what we gave up.";

/// What a new entry starts with, from the desktop app, the command line or an agent.
#[derive(Debug, Default)]
pub struct NewEntry {
    /// Task, note or decision.
    pub kind: Kind,
    /// Must not be empty.
    pub title: String,
    /// Lowercase, without `#`.
    pub tags: Vec<String>,
    /// The people it's assigned to, as typed.
    pub assigned: Vec<String>,
    /// Ids of related entries.
    pub links: Vec<u32>,
    /// Related entries in the project's other repositories.
    pub repo_links: Vec<RepoLink>,
    /// `None` leaves it empty, or for a decision, the ADR sections to fill in.
    pub description: Option<String>,
    /// Start a task right away (moving it to `doing` and starting its clock).
    pub start: bool,
}

impl Brain {
    /// The index of the task with this id; notes and decisions are refused, since only tasks have a status.
    fn task_index(&self, id: u32) -> Result<usize, ApiError> {
        let index = self.index_of(id)?;
        match self.tasks[index].kind {
            Kind::Task => Ok(index),
            kind => Err(ApiError::NotATask(id, kind)),
        }
    }

    /// The index of the note with this id; tasks and decisions are refused, since only notes go stale.
    fn note_index(&self, id: u32) -> Result<usize, ApiError> {
        let index = self.index_of(id)?;
        match self.tasks[index].kind {
            Kind::Note => Ok(index),
            kind => Err(ApiError::NotANote(id, kind)),
        }
    }

    /// Marks note `id` as checked today: it still holds, so it isn't stale for another
    /// [`STALE_AFTER_DAYS`](crate::model::STALE_AFTER_DAYS) days. Returns whether anything changed (it wasn't already
    /// reviewed today).
    pub fn review(&mut self, id: u32) -> Result<bool> {
        let index = self.note_index(id)?;
        let today = today();
        let task = &mut self.tasks[index];
        if task.reviewed == Some(today) {
            return Ok(false);
        }
        task.reviewed = Some(today);
        self.store.save(task)?;
        Ok(true)
    }

    /// Retires note `id` as of today, as no longer true, so `context` leaves it out; `replaced_by` names the note that
    /// took its place. Retiring a note again keeps its first day. Returns whether anything changed.
    pub fn retire(&mut self, id: u32, replaced_by: Option<u32>) -> Result<bool> {
        let index = self.note_index(id)?;
        let task = &mut self.tasks[index];
        let mut changed = task.retired.is_none();
        task.retired.get_or_insert_with(today);
        if replaced_by.is_some() && task.replaced_by != replaced_by {
            task.replaced_by = replaced_by;
            changed = true;
        }
        if changed {
            self.store.save(task)?;
        }
        Ok(changed)
    }

    /// Creates `new`, a note, as the replacement of note `old`: `old` is retired, says by which note, and is linked to
    /// it. Returns the new note's id. Nothing is written when `old` or `new` can't be.
    pub fn replace(&mut self, old: u32, mut new: NewEntry) -> Result<u32> {
        self.note_index(old)?;
        if new.kind != Kind::Note {
            anyhow::bail!("a note's replacement is a note");
        }
        if !new.links.contains(&old) {
            new.links.push(old);
        }
        let id = self.add(new)?;
        self.retire(old, Some(id))?;
        self.push_comment(old, &format!("Replaced by #{id}."), Said::Comment, None)?;
        Ok(id)
    }

    /// Moves a task to `status`, recording when. `doing` starts its clock, whoever starts it and however many tasks
    /// are in `doing` already: each task keeps its own sessions. Returns whether anything changed.
    pub fn set_status(&mut self, id: u32, status: Status) -> Result<bool> {
        let index = self.task_index(id)?;
        if status == Status::Doing {
            return self.start_task(index);
        }
        if !self.tasks[index].set_status(status, now(), self.author) {
            return Ok(false);
        }
        self.store.save(&mut self.tasks[index])?;
        Ok(true)
    }

    /// Archives the done tasks `ids` by hand, written as `- archived:` in their files, which stay where they are.
    /// Nothing changes unless every one can be archived: one that doesn't exist, isn't a task or isn't done refuses
    /// them all. Returns how many changed: one already archived by hand is left as it is.
    pub fn archive(&mut self, ids: &[u32]) -> Result<usize> {
        let mut at = Vec::new();
        for &id in ids {
            let index = self.task_index(id)?;
            if self.tasks[index].status != Status::Done {
                return Err(ApiError::NotDone(id).into());
            }
            if self.tasks[index].archived.is_none() && !at.contains(&index) {
                at.push(index);
            }
        }
        let now = now();
        for &index in &at {
            self.tasks[index].archived = Some(now);
            self.store.save(&mut self.tasks[index])?;
        }
        Ok(at.len())
    }

    /// Takes back [`Brain::archive`] for `ids`, with the same all-or-nothing check: one only the automatic setting
    /// archives refuses them all, as there's nothing written to take away. Returns how many changed.
    pub fn unarchive(&mut self, ids: &[u32]) -> Result<usize> {
        let mut at = Vec::new();
        for &id in ids {
            let index = self.task_index(id)?;
            let task = &self.tasks[index];
            if task.archived.is_some() {
                if !at.contains(&index) {
                    at.push(index);
                }
            } else if self.is_archived(task) {
                return Err(ApiError::ArchivedByAge(id).into());
            }
        }
        for &index in &at {
            self.tasks[index].archived = None;
            self.store.save(&mut self.tasks[index])?;
        }
        Ok(at.len())
    }

    /// Sets the brain's automatic archiving (see [`Brain::archive_after`]), saved in its `settings` file, or turns it
    /// off with `None`. Nothing in the tasks' files changes.
    pub fn set_archive_after(&mut self, after: Option<SignedDuration>) -> Result<()> {
        let mut settings = self.store.load_settings()?;
        settings.archive_after = after;
        self.store.save_settings(&settings)?;
        self.archive_after = after;
        Ok(())
    }

    /// Moves the task at `index` to `doing` and opens a session. A task already in `doing` without a session (from
    /// an older version) starts its clock.
    fn start_task(&mut self, index: usize) -> Result<bool> {
        if self.tasks[index].is_running() {
            return Ok(false);
        }
        let now = now();
        self.tasks[index].set_status(Status::Doing, now, self.author);
        self.tasks[index].start_session(now);
        self.store.save(&mut self.tasks[index])?;
        Ok(true)
    }

    /// Replaces the project's description, on the card all its repositories share.
    pub fn set_project_description(&mut self, text: &str) -> Result<()> {
        let (Some(project), Some(central)) = (&mut self.project, &self.central) else {
            anyhow::bail!("only a project's repository has a project description");
        };
        project.description = text.trim().to_string();
        projects::write_description(central, &project.name, &project.description)
    }

    /// Replaces this repository's own notes about itself, on its `.brain/project.md`.
    pub fn set_repo_notes(&mut self, text: &str) -> Result<()> {
        let Some(project) = &mut self.project else { anyhow::bail!("the central brain isn't a project's repository") };
        project.notes = text.trim().to_string();
        let repo = projects::read_repo_card(self.store.dir()).and_then(|card| card.repo);
        let card = projects::RepoCard { project: project.name.clone(), repo, notes: project.notes.clone() };
        projects::write_repo_card(self.store.dir(), &card)
    }

    /// Parks every running task a person started, when they stop for the day. Agents' keep running: they may
    /// still be at work, and each agent closes its own.
    pub fn park_people_running(&mut self) -> Result<()> {
        let now = now();
        for task in self.tasks.iter_mut().filter(|t| t.is_running() && t.started_by() == Author::Human) {
            task.set_status(Status::Parked, now, self.author);
            self.store.save(task)?;
        }
        Ok(())
    }

    /// Creates an entry with a new id and returns the id: a `todo` task, a note, or a decision
    /// that starts from the ADR sections unless it comes with a description. The caller has checked
    /// the title and links (see `Brain::add`).
    pub(crate) fn create(&mut self, new: NewEntry) -> Result<u32> {
        let mut task = Task::new(self.take_id()?, new.title, now());
        task.kind = new.kind;
        task.description = match new.description {
            Some(text) => sanitize_description(&text).0,
            None if task.kind == Kind::Decision => DECISION_TEMPLATE.to_string(),
            None => String::new(),
        };
        task.tags = new.tags;
        task.assigned = parse_names(&new.assigned.join(" "));
        self.register_users(&task.assigned)?;
        task.links = new.links;
        task.repo_links = new.repo_links;
        self.store.save(&mut task)?;
        let id = task.id;
        self.tasks.push(task);
        self.sync_tag_colors()?;
        if new.start && new.kind == Kind::Task {
            self.set_status(id, Status::Doing)?;
        }
        Ok(id)
    }

    /// Saves a new title and tags (a new title also renames the file), logging what changed.
    pub fn update(&mut self, id: u32, title: &str, tags: Vec<String>) -> Result<()> {
        let title = one_line(title);
        if title.is_empty() {
            return Err(ApiError::Empty("title").into());
        }
        let index = self.index_of(id)?;
        let (now, task) = (now(), &mut self.tasks[index]);
        task.set_title(title, now, self.author);
        task.set_tags(tags, now, self.author);
        self.store.save(task)?;
        self.sync_tag_colors()
    }

    /// Renames tag `old` to `new` in every entry that has it, logging it in each; an entry that has both just loses
    /// `old`. `new` takes `old`'s color unless it has one. Returns the ids of the entries changed, lowest first.
    pub fn rename_tag(&mut self, old: &str, new: &str) -> Result<Vec<u32>> {
        let has = |task: &Task| task.tags.iter().any(|t| t == old);
        if !self.tasks.iter().any(has) {
            return Err(ApiError::NoTag(old.to_string()).into());
        }
        let (now, mut renamed) = (now(), Vec::new());
        for task in self.tasks.iter_mut().filter(|t| has(t)) {
            let mut tags: Vec<String> = Vec::with_capacity(task.tags.len());
            for tag in task.tags.iter().map(|t| if t == old { new } else { t }) {
                if !tags.iter().any(|t| t == tag) {
                    tags.push(tag.to_string());
                }
            }
            task.set_tags(tags, now, self.author);
            self.store.save(task)?;
            renamed.push(task.id);
        }
        if self.tag_colors.rename(old, new) {
            self.store.save_tag_colors(&self.tag_colors)?;
        }
        self.sync_tag_colors()?;
        renamed.sort_unstable();
        Ok(renamed)
    }

    /// Deletes the entry's file, after removing the links other entries have to it. The links go first:
    /// if a save fails, the entry is still there and nothing points nowhere.
    pub fn delete(&mut self, id: u32) -> Result<()> {
        let index = self.index_of(id)?;
        for task in self.tasks.iter_mut().filter(|t| t.links.contains(&id) || t.blocked_by.contains(&id)) {
            task.links.retain(|&link| link != id);
            task.blocked_by.retain(|&blocker| blocker != id);
            self.store.save(task)?;
        }
        self.store.delete(&self.tasks[index])?;
        self.tasks.remove(index);
        Ok(())
    }

    /// Moves the entry to `to`, another brain (another project or repository, or the central one), and
    /// returns its id there: a new one, since each brain numbers its own. Everything else comes
    /// along (status, history, sessions, description, comments, tags, assignees) except its links, which name it by
    /// its id here, so they're dropped on both sides (links to other repositories too). A running task keeps
    /// its clock.
    ///
    /// The entry is saved in `to` before it's deleted here: if something fails in between, it's in both
    /// brains rather than in neither.
    pub fn move_to(&mut self, id: u32, to: &mut Brain) -> Result<u32> {
        let index = self.index_of(id)?;
        if projects::same_dir(self.store.dir(), to.store.dir()) {
            anyhow::bail!("#{id} is already there");
        }
        let mut entry = Task {
            id: to.take_id()?,
            links: Vec::new(),
            repo_links: Vec::new(),
            blocked_by: Vec::new(),
            repo_blocked_by: Vec::new(),
            path: None,
            ..self.tasks[index].clone()
        };
        entry.unknown.links.clear();
        entry.unknown.blocked_by.clear();
        // Its ids are this brain's: the note that replaced it stays here.
        entry.replaced_by = None;
        to.store.save(&mut entry)?;
        let new_id = entry.id;
        to.tasks.push(entry);
        to.sync_tag_colors()?;
        self.delete(id)?;
        Ok(new_id)
    }

    /// Removes every link to `link`, an entry of another repository of the project that's gone.
    pub fn drop_repo_links_to(&mut self, link: &RepoLink) -> Result<()> {
        for task in self.tasks.iter_mut().filter(|t| t.repo_links.contains(link) || t.repo_blocked_by.contains(link)) {
            task.repo_links.retain(|l| l != link);
            task.repo_blocked_by.retain(|l| l != link);
            self.store.save(task)?;
        }
        Ok(())
    }

    /// Relates entry `id` to entry `other_id` of `other`, another repository of this brain's project, or
    /// unrelates them if they already are: the link is added here, and removed from whichever side stores
    /// it. Returns whether they are related now.
    pub fn toggle_repo_link(&mut self, id: u32, other: &mut Brain, other_id: u32) -> Result<bool> {
        let (Some(here), Some(there)) = (&self.project, &other.project) else {
            return Err(ApiError::NoRepo(other.store.dir().display().to_string()).into());
        };
        if here.name != there.name || here.repo == there.repo {
            return Err(ApiError::NoRepo(there.repo.clone()).into());
        }
        let to = RepoLink { repo: there.repo.clone(), id: other_id };
        let back = RepoLink { repo: here.repo.clone(), id };
        let index = self.index_of(id)?;
        let other_index = other.find(other_id).ok_or_else(|| ApiError::NotFoundIn(to.clone()))?;
        let related = self.tasks[index].repo_links.contains(&to) || other.tasks[other_index].repo_links.contains(&back);
        let (now, by) = (now(), self.author);
        // Each side logs what its own `- links:` line gained or lost: like the link, a log of it in the other
        // repository's files would be one more file of another repository written.
        if !related {
            let task = &mut self.tasks[index];
            task.relate(now, by, &[to.to_string()], &[]);
            task.repo_links.push(to);
            self.store.save(task)?;
            return Ok(true);
        }
        for (brain, index, link) in [(&mut *self, index, &to), (&mut *other, other_index, &back)] {
            let task = &mut brain.tasks[index];
            if task.repo_links.contains(link) {
                task.repo_links.retain(|l| l != link);
                task.relate(now, by, &[], &[link.to_string()]);
                brain.store.save(task)?;
            }
        }
        Ok(false)
    }

    /// Relates two entries, or unrelates them if they already are: the link is added to `id`, and
    /// removed from whichever side stores it. Both log it. Returns whether they are related now.
    pub fn toggle_link(&mut self, id: u32, other: u32) -> Result<bool> {
        if id == other {
            return Err(ApiError::SelfLink(id).into());
        }
        let sides = [(self.index_of(id)?, other), (self.index_of(other)?, id)];
        let related = self.are_related(id, other);
        let now = now();
        for (index, to) in sides {
            let task = &mut self.tasks[index];
            let word = [to.to_string()];
            if related {
                task.links.retain(|&l| l != to);
                task.relate(now, self.author, &[], &word);
            } else {
                if task.id == id {
                    task.links.push(to);
                }
                task.relate(now, self.author, &word, &[]);
            }
            self.store.save(task)?;
        }
        Ok(!related)
    }

    /// Records that task `id` waits on the page at `url` (a pull request, usually), or with `None` that it no longer
    /// does. Nothing is fetched: whoever reads it checks the page. Returns whether anything changed.
    pub fn set_waits_on(&mut self, id: u32, url: Option<&str>) -> Result<bool> {
        let index = self.task_index(id)?;
        if let Some(url) = url {
            crate::model::check_wait_url(url).map_err(anyhow::Error::msg)?;
        }
        let url = url.map(str::to_string);
        if self.tasks[index].waits_on == url {
            return Ok(false);
        }
        self.tasks[index].waits_on = url;
        self.store.save(&mut self.tasks[index])?;
        Ok(true)
    }

    /// Replaces the description, logging that it changed. Returns whether `##` headings had to become `###`.
    pub fn set_description(&mut self, id: u32, text: &str) -> Result<bool> {
        let index = self.index_of(id)?;
        let (text, demoted) = sanitize_description(text);
        self.tasks[index].set_description(text, now(), self.author);
        self.store.save(&mut self.tasks[index])?;
        Ok(demoted)
    }

    /// Adds a timestamped comment. Returns whether headings had to become `####`.
    pub fn add_comment(&mut self, id: u32, text: &str) -> Result<bool> {
        self.push_comment(id, text, Said::Comment, None)
    }

    /// Adds a comment as the person `name` (one name, as typed), whom the author (a person at the keyboard or an
    /// agent) speaks for. Returns whether headings had to become `####`.
    pub fn add_comment_as(&mut self, id: u32, text: &str, name: &str) -> Result<bool> {
        let name = one_name(name).ok_or_else(|| ApiError::BadName(name.to_string()))?;
        self.index_of(id)?;
        self.register_users(std::slice::from_ref(&name))?;
        self.push_comment(id, text, Said::Comment, Some(name))
    }

    /// Makes each of `names` a user of the board (see [`crate::users`]) if it isn't, as everyone who acts or is
    /// assigned is. Nothing for a brain that doesn't know the central brain, or isn't a project's or the central one.
    fn register_users(&self, names: &[String]) -> Result<()> {
        let Some(central) = &self.central else { return Ok(()) };
        let Some(project) = projects::project_of(self.store.dir(), central) else { return Ok(()) };
        names.iter().try_for_each(|name| crate::users::add(central, &project, name).map(drop))
    }

    /// Assigns entry `id` to each of `names` (as typed), after the people it has, skipping those it has already,
    /// whatever their case, and logs it. Returns whether anyone was added.
    pub fn assign(&mut self, id: u32, names: &[String]) -> Result<bool> {
        let index = self.index_of(id)?;
        let mut people = self.tasks[index].assigned.clone();
        let wanted = parse_names(&names.join(" "));
        self.register_users(&wanted)?;
        for name in wanted {
            if !people.iter().any(|p| same_name(p, &name)) {
                people.push(name);
            }
        }
        self.save_assigned(index, &people)
    }

    /// Takes each of `names` off entry `id`, whatever their case, and logs it. Returns whether anyone was removed.
    pub fn unassign(&mut self, id: u32, names: &[String]) -> Result<bool> {
        let index = self.index_of(id)?;
        let gone = parse_names(&names.join(" "));
        let mut people = self.tasks[index].assigned.clone();
        people.retain(|name| !gone.iter().any(|g| same_name(g, name)));
        self.save_assigned(index, &people)
    }

    /// Makes entry `id` assigned to exactly `names` (as typed, in that order), as the app's form saves them, and logs
    /// who it got and lost. Returns whether anything changed.
    pub fn set_assigned(&mut self, id: u32, names: &[String]) -> Result<bool> {
        let index = self.index_of(id)?;
        self.register_users(&parse_names(&names.join(" ")))?;
        self.save_assigned(index, names)
    }

    /// Gives the entry at `index` the people `names`, saving it if they changed; returns whether they did.
    fn save_assigned(&mut self, index: usize, names: &[String]) -> Result<bool> {
        let (now, task) = (now(), &mut self.tasks[index]);
        let changed = task.set_assigned(names, now, self.author);
        if changed {
            self.store.save(task)?;
        }
        Ok(changed)
    }

    /// Renames the person `old` to `new` in every entry: the people it is assigned to, the author of each comment
    /// (left as written otherwise: not marked as edited) and the activity that names them, whatever the case of
    /// `old`. Each entry that changes is written, after a backup of the whole brain in the cache. Returns how many
    /// entries changed. `new` must be one name; that it is no user's is for the caller to check
    /// ([`crate::users::check_rename`]), as a name only old entries still carry, of a user deleted, is free to take.
    pub fn rename_person(&mut self, old: &str, new: &str) -> Result<usize> {
        let Some(new) = one_name(new) else { return Err(ApiError::BadName(new.to_string()).into()) };
        let renamed: Vec<usize> =
            (0..self.tasks.len()).filter(|&index| self.tasks[index].names_person(old, &new)).collect();
        if renamed.is_empty() {
            return Ok(0);
        }
        crate::migrate::back_up_as(self.store.dir(), "rename-person")?;
        for &index in &renamed {
            let task = &mut self.tasks[index];
            task.rename_person(old, &new);
            self.store.save(task)?;
        }
        Ok(renamed.len())
    }

    /// Asks the user a question on a task and parks it, until a person answers with a comment (see
    /// [`Task::asked`]). Returns whether headings had to become `####`.
    pub fn ask(&mut self, id: u32, question: &str) -> Result<bool> {
        let index = self.task_index(id)?;
        let demoted = self.push_comment(id, question, Said::Question, None)?;
        if self.tasks[index].set_status(Status::Parked, now(), self.author) {
            self.store.save(&mut self.tasks[index])?;
        }
        Ok(demoted)
    }

    /// Proposes a decision for task `id`, which waits for a person to accept or reject it: the decision
    /// is created as proposed, linked to the task, and the task asks about it and is parked. Returns
    /// the decision's id.
    pub fn propose(&mut self, id: u32, decision: NewEntry) -> Result<u32> {
        self.task_index(id)?;
        let mut links = decision.links;
        if !links.contains(&id) {
            links.insert(0, id);
        }
        let title = one_line(&decision.title);
        let new = NewEntry { kind: Kind::Decision, title: title.clone(), links, start: false, ..decision };
        let decision = self.add(new)?;
        let index = self.index_of(decision)?;
        self.tasks[index].decision = DecisionState::Proposed;
        self.store.save(&mut self.tasks[index])?;
        self.ask(id, &format!("Proposed decision #{decision}, {title}: accept or reject it."))?;
        Ok(decision)
    }

    /// Accepts or rejects decision `id`, with `reason` (needed to reject), and answers the tasks that wait
    /// on it. A decision can be reconsidered: an accepted one rejected later, and back. Returns false if it
    /// already was in `state`.
    pub fn resolve(&mut self, id: u32, state: DecisionState, reason: &str) -> Result<bool> {
        let index = self.index_of(id)?;
        let decision = &self.tasks[index];
        if decision.kind != Kind::Decision {
            return Err(ApiError::NotADecision(id, decision.kind).into());
        }
        if decision.decision == state {
            return Ok(false);
        }
        if state == DecisionState::Rejected && reason.trim().is_empty() {
            return Err(ApiError::Empty("reason").into());
        }
        let title = decision.title.clone();
        let verdict = match state {
            DecisionState::Accepted => "Accepted",
            DecisionState::Rejected => "Rejected",
            DecisionState::Proposed => "Proposed again",
        };
        let said = |what: &str| match reason.trim() {
            "" => format!("{what}."),
            reason => format!("{what}: {reason}"),
        };
        self.tasks[index].decision = state;
        self.store.save(&mut self.tasks[index])?;
        self.push_comment(id, &said(verdict), Said::Comment, None)?;
        // The tasks whose question is about this decision, as `propose` asks it ("Proposed decision #5, …"): a task
        // that only links it waits on something else.
        let about = format!("#{id}");
        let waiting: Vec<u32> = self
            .tasks
            .iter()
            .filter(|t| match t.asked() {
                Some(Asked::Waiting(question)) => {
                    self.are_related(t.id, id)
                        // Words as a link is written, so `web#6`, another repository's entry, isn't `#6`.
                        && question
                            .body
                            .split(|c: char| !(c.is_alphanumeric() || matches!(c, '#' | '-' | '_')))
                            .any(|w| w == about)
                }
                _ => false,
            })
            .map(|t| t.id)
            .collect();
        for task in waiting {
            self.push_comment(task, &said(&format!("{verdict} decision #{id}, {title}")), Said::Answer, None)?;
        }
        Ok(true)
    }

    /// Adds a comment by this brain's author, for the person `by` if there is one, saying what `said` says it is.
    /// Returns whether headings had to become `####`.
    fn push_comment(&mut self, id: u32, text: &str, said: Said, by: Option<String>) -> Result<bool> {
        let index = self.index_of(id)?;
        let (body, demoted) = sanitize_comment(text);
        if body.is_empty() {
            return Err(ApiError::Empty(if said == Said::Question { "question" } else { "comment" }).into());
        }
        let (question, answer) = (said == Said::Question, said == Said::Answer);
        let comment = Comment { by, question, answer, ..Comment::new(now(), body, self.author) };
        self.tasks[index].comments.push(comment);
        self.store.save(&mut self.tasks[index])?;
        Ok(demoted)
    }

    /// Changes a comment's text and marks it edited, unless the text is unchanged.
    /// Returns whether headings had to become `####`.
    pub fn update_comment(&mut self, id: u32, comment: usize, text: &str) -> Result<bool> {
        let index = self.index_of(id)?;
        let (body, demoted) = sanitize_comment(text);
        if body.is_empty() {
            return Err(ApiError::Empty("comment").into());
        }
        let task = &mut self.tasks[index];
        let Some(existing) = task.comments.get_mut(comment) else {
            return Err(ApiError::NoComment(id, comment).into());
        };
        if existing.body != body {
            existing.body = body;
            existing.edited = Some(now());
            self.store.save(task)?;
        }
        Ok(demoted)
    }

    /// Deletes a comment.
    pub fn delete_comment(&mut self, id: u32, comment: usize) -> Result<()> {
        let index = self.index_of(id)?;
        let task = &mut self.tasks[index];
        if comment >= task.comments.len() {
            return Err(ApiError::NoComment(id, comment).into());
        }
        task.comments.remove(comment);
        self.store.save(task)
    }

    /// Where the markdown export of `view` goes: `<data dir>/reports/<name>.md`.
    pub fn report_path(&self, view: &ReportView) -> PathBuf {
        self.store.reports_dir().join(export::file_name(view))
    }

    /// Writes the report as markdown and returns the path.
    pub fn export_report(&self, view: &ReportView) -> Result<PathBuf> {
        self.write_report(&self.report(view), view)
    }

    /// Writes `report`, made for `view`, to this brain's `reports/` as markdown and returns the path;
    /// for a report computed elsewhere, such as several brains' merged.
    pub fn write_report(&self, report: &super::Report, view: &ReportView) -> Result<PathBuf> {
        let markdown = export::to_markdown(report, view, now());
        let path = self.report_path(view);
        crate::store::write_file(&path, &markdown)?;
        Ok(path)
    }
}

/// What a comment is to the task it's on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    /// Anything said.
    Comment,
    /// A question the task then waits on.
    Question,
    /// The answer to the question it waits on.
    Answer,
}
