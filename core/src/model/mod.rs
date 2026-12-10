//! Entries (tasks, notes and decisions), their links, status history, time-tracking sessions, comments and activity.
//!
//! - [`markdown`]: reading and writing the task file format.
//! - [`text`]: tags, file-name slugs and heading rules for user text.
//! - [`time`]: timestamps, ages and durations.

mod markdown;
mod text;
mod time;

pub(crate) use markdown::{MISSING_ID, ParseError};
pub use markdown::{not_a_link, parse_links};
pub(crate) use text::infallible;
pub use text::{
    check_wait_url, counted, one_line, one_name, parse_names, parse_tags, same_name, sanitize_comment,
    sanitize_description, slugify, wait_label, wait_link,
};
pub(crate) use time::parse_ts;
pub use time::{
    covered, fmt_age, fmt_clock, fmt_dur, fmt_setting_age, fmt_ts, local, local_moment, now, parse_age, today,
};

use crate::enums::named_enum;
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use std::path::PathBuf;

/// How many days a note may go without being reviewed before it counts as stale: `context` marks it, the board too.
pub const STALE_AFTER_DAYS: i32 = 90;

/// How long a task in `doing` can go with no comment and no move before `kb context` says so (see [`Task::quiet_for`]).
pub const QUIET_AFTER: SignedDuration = SignedDuration::from_hours(4);

named_enum! {
    /// Where a task stands. Declared in the order the task list shows them, so
    /// `position()` is the sort key; the names are what task files contain.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Status {
        /// Being worked on.
        Doing => "doing",
        /// Not started yet.
        Todo => "todo",
        /// Started, then set aside for now.
        Parked => "parked",
        /// Finished; hidden from the list by default.
        Done => "done",
    }
}

named_enum! {
    /// Who made a change: the user, or a coding agent working through `kb`. Comments and status changes
    /// record it, so the board tells them apart, and so a question an agent asked waits for a person.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub enum Author {
        /// The user: in the kanban app, or `kb` typed at a terminal.
        #[default]
        Human => "human",
        /// A coding agent, as `kb` finds from its environment.
        Agent => "agent",
    }
}

named_enum! {
    /// Where a decision stands. An agent records the decisions within its task as accepted, and proposes
    /// those it shouldn't take alone (architecture, dependencies, storage) for a person to accept or reject.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub enum DecisionState {
        /// In force.
        #[default]
        Accepted => "accepted",
        /// Waiting for a person to accept or reject it.
        Proposed => "proposed",
        /// Turned down: kept so the same approach isn't proposed again.
        Rejected => "rejected",
    }
}

named_enum! {
    /// What an entry is. Only tasks have a status, history and sessions; notes and decisions are
    /// documents that tasks and each other link to. Declared in the order `tab` cycles the list.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub enum Kind {
        /// Something to do.
        #[default]
        Task => "task",
        /// Something to remember: a finding, how something works, a snippet.
        Note => "note",
        /// Something decided, with its context and consequences (an ADR).
        Decision => "decision",
    }
}

/// One status change, as kept in the task's history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StatusChange {
    /// When the status changed.
    pub at: Timestamp,
    /// The status before.
    pub from: Status,
    /// The status after.
    pub to: Status,
    /// Who moved it.
    pub by: Author,
}

/// One continuous stretch of tracked work on a task.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Session {
    /// When the session started.
    pub start: Timestamp,
    /// `None` while the session is still running.
    pub end: Option<Timestamp>,
}

impl Session {
    /// How long the session lasted, or has lasted so far if it's running.
    pub fn duration(&self, now: Timestamp) -> SignedDuration {
        (self.end.unwrap_or(now) - self.start).max(SignedDuration::ZERO)
    }

    /// Part of this session that falls inside `[from, to)`.
    pub fn overlap(&self, from: Timestamp, to: Timestamp, now: Timestamp) -> SignedDuration {
        let (start, end) = self.span(from, to, now);
        (end - start).max(SignedDuration::ZERO)
    }

    /// Where this session starts and ends within `[from, to)`, a running one ending `now`; the end is
    /// before the start when it falls outside.
    pub fn span(&self, from: Timestamp, to: Timestamp, now: Timestamp) -> (Timestamp, Timestamp) {
        (self.start.max(from), self.end.unwrap_or(now).min(to))
    }
}

/// A timestamped comment on a task, like on a GitHub/GitLab issue.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Comment {
    /// When the comment was written.
    pub created: Timestamp,
    /// Set when the body was changed after posting.
    pub edited: Option<Timestamp>,
    /// The comment text (markdown).
    pub body: String,
    /// Who wrote it.
    pub author: Author,
    /// The person it speaks for, as typed (`kb comment ID --as ana`): a GitLab user, say, which `author` (a person at
    /// the keyboard or an agent) doesn't tell.
    pub by: Option<String>,
    /// A question to the user: the task waits for a person's answer (see [`Task::asked`]).
    pub question: bool,
    /// The answer to the question before it, whoever wrote it: a verdict on the decision it asked about, which an
    /// agent may give on the user's word.
    pub answer: bool,
    /// Words of the header's parentheses this version doesn't know, written back as they were.
    pub unknown: Vec<String>,
}

impl Comment {
    /// Its first line that isn't blank, trimmed: what a list, a card or an excerpt shows of it.
    pub fn first_line(&self) -> &str {
        self.body.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default()
    }

    /// A plain comment by `author`.
    pub fn new(created: Timestamp, body: String, author: Author) -> Self {
        Self { created, edited: None, body, author, by: None, question: false, answer: false, unknown: Vec::new() }
    }
}

/// Where a question an agent asked on a task stands, while the task is parked waiting on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked<'a> {
    /// Nobody has answered the question yet.
    Waiting(&'a Comment),
    /// A person answered (the latest answer): the task can be picked up again.
    Answered(&'a Comment),
}

impl Asked<'_> {
    /// Where it stands, as the command line's text and JSON say it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting(_) => "waiting for an answer",
            Self::Answered(_) => "answered",
        }
    }
}

/// An entry in another repository of the same project, written `shop-api#3`: ids repeat across
/// repositories, so the repository's name goes with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoLink {
    /// The repository's name in the project, as `kb init` registered it.
    pub repo: String,
    /// The entry's id there.
    pub id: u32,
}

impl std::fmt::Display for RepoLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{}", self.repo, self.id)
    }
}

/// An entry: a task, note or decision. What it is, how it's tagged and linked, and for tasks,
/// where it stands and how it got there.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Task {
    /// Unique number across all kinds, also the start of the file name.
    pub id: u32,
    /// Task, note or decision.
    pub kind: Kind,
    /// One-line title.
    pub title: String,
    /// Lowercase, without the leading `#`.
    pub tags: Vec<String>,
    /// The people the entry is assigned to, as typed (a GitLab user name, say); no two differ only in case.
    pub assigned: Vec<String>,
    /// Ids of related entries, in the order they were added. Deleting an entry removes the links to it.
    pub links: Vec<u32>,
    /// Related entries in the project's other repositories, in the order they were added. Nothing checks
    /// them once written: the other repository may be elsewhere, or the entry deleted there since.
    pub repo_links: Vec<RepoLink>,
    /// Ids of the tasks that block this one: it's blocked while any of them isn't done. Only the blocked task
    /// says so; what a task blocks is derived. Deleting an entry removes it here.
    pub blocked_by: Vec<u32>,
    /// Tasks of the project's other repositories that block this one, as `blocked_by` does.
    pub repo_blocked_by: Vec<RepoLink>,
    /// The pull request (or issue, or any page) the task waits on, as a URL; see [`Task::waiting`].
    pub waits_on: Option<String>,
    /// Where the task stands.
    pub status: Status,
    /// Decisions only: whether it's in force, proposed or rejected.
    pub decision: DecisionState,
    /// Notes only: the day someone last checked it still holds (`kb review`).
    pub reviewed: Option<Date>,
    /// Notes only: the day it stopped being true (`kb retire`); `context` leaves it out.
    pub retired: Option<Date>,
    /// Notes only: the note that took its place (`kb add --note --replaces`).
    pub replaced_by: Option<u32>,
    /// When the task was created.
    pub created: Timestamp,
    /// When it was archived by hand (`kb archive`); only a done task is archived, so moving it elsewhere clears it.
    /// Tasks older than the brain's automatic setting count as archived too, without this: see
    /// [`Task::is_archived`].
    pub archived: Option<Timestamp>,
    /// Free text describing the task.
    pub description: String,
    /// Oldest first.
    pub comments: Vec<Comment>,
    /// Every status change, oldest first.
    pub history: Vec<StatusChange>,
    /// Every change to the title, tags, related entries or description, oldest first.
    pub activity: Vec<Activity>,
    /// Tracked work, oldest first; only the last one can be open, and only while the task is `doing`.
    pub sessions: Vec<Session>,
    /// File this task was loaded from / saved to.
    pub path: Option<PathBuf>,
    /// What the file holds that this version doesn't understand, written back as it was.
    pub unknown: Unknown,
}

/// Fields, link forms and sections a newer version wrote, kept as written: otherwise an older `kb` or app
/// saving the entry, for a comment or a status change, would drop them from the file.
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct Unknown {
    /// `- key: value` lines before the first section, in file order.
    pub meta: Vec<String>,
    /// Words of `- links:` that are neither an id nor `REPO#ID`.
    pub links: Vec<String>,
    /// Words of `- blocked by:` that are neither an id nor `REPO#ID`.
    pub blocked_by: Vec<String>,
    /// Other `##` sections, each from its heading line, in file order.
    pub sections: Vec<String>,
    /// `## Activity` items this version can't read (a newer version's kind of change), each with its lines.
    pub activity: Vec<String>,
}

/// One change to an entry's title, tags, related entries or description, as kept in its activity: the thread shows
/// them among the comments, like an issue's on GitHub or GitLab.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Activity {
    /// When it was made.
    pub at: Timestamp,
    /// Who made it.
    pub by: Author,
    /// What it changed.
    pub change: Changed,
}

impl Activity {
    /// A change `by` someone `at` a time.
    pub fn new(at: Timestamp, by: Author, change: Changed) -> Self {
        Self { at, by, change }
    }
}

/// What a change to an entry changed. Lists say what was added and removed rather than what was there before and
/// after, so a change reads the same on each side of a relation, and a tag renamed in every entry says so in each.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Changed {
    /// The title.
    Title {
        /// What it was.
        from: String,
        /// What it became.
        to: String,
    },
    /// The tags.
    Tags {
        /// Tags it got.
        added: Vec<String>,
        /// Tags it lost.
        removed: Vec<String>,
    },
    /// The related entries, whichever side keeps the link: `5` names an entry of the same brain, `shop-api#3` one of
    /// the project's other repositories, as `- links:` writes them.
    Related {
        /// Entries it was related to.
        added: Vec<String>,
        /// Entries it was unrelated from.
        removed: Vec<String>,
    },
    /// The description: only that it changed, since one can be long.
    Description,
    /// The people it's assigned to, as typed (see [`Task::assigned`]).
    Assigned {
        /// People it was assigned to.
        added: Vec<String>,
        /// People it was taken off.
        removed: Vec<String>,
    },
}

impl Changed {
    /// What it did, said after who did it: `changed the title from "A" to "B"`, `added the tag #ux and removed the
    /// tag #bug`, `related it to #5 and unrelated it from shop-api#3`, `assigned it to @ana and unassigned it from @bo`, `changed the
    /// description`.
    pub fn said(&self) -> String {
        type Name = fn(&String) -> String;
        let (added, removed, verbs, name): (&[String], &[String], _, Name) = match self {
            Self::Title { from, to } => return format!("changed the title from \"{from}\" to \"{to}\""),
            Self::Description => return "changed the description".to_string(),
            Self::Tags { added, removed } => (added, removed, ["added", "removed"], |tag| format!("#{tag}")),
            // An entry of this brain is `#5`, one of another repository `shop-api#3`, as links are typed.
            Self::Assigned { added, removed } => {
                (added, removed, ["assigned it to", "unassigned it from"], |name| format!("@{name}"))
            }
            Self::Related { added, removed } => (added, removed, ["related it to", "unrelated it from"], |word| {
                if word.contains('#') { word.clone() } else { format!("#{word}") }
            }),
        };
        let noun = |words: &[String]| match self {
            Self::Tags { .. } if words.len() == 1 => " the tag",
            Self::Tags { .. } => " the tags",
            _ => "",
        };
        [(verbs[0], added), (verbs[1], removed)]
            .into_iter()
            .filter(|(_, words)| !words.is_empty())
            .map(|(verb, words)| {
                format!("{verb}{} {}", noun(words), words.iter().map(name).collect::<Vec<_>>().join(", "))
            })
            .collect::<Vec<_>>()
            .join(" and ")
    }

    /// Whether it changes nothing: a list with nothing added or removed, or a title back to what it was.
    fn is_empty(&self) -> bool {
        match self {
            Self::Title { from, to } => from == to,
            Self::Tags { added, removed } | Self::Related { added, removed } | Self::Assigned { added, removed } => {
                added.is_empty() && removed.is_empty()
            }
            Self::Description => false,
        }
    }

    /// Takes in `next`, a later change of the same kind, as one change; `next` back when it's another kind.
    fn absorb(&mut self, next: Changed) -> Result<(), Changed> {
        match (self, next) {
            (Self::Title { to, .. }, Self::Title { to: next, .. }) => *to = next,
            (Self::Tags { added, removed }, Self::Tags { added: more, removed: fewer })
            | (Self::Related { added, removed }, Self::Related { added: more, removed: fewer })
            | (Self::Assigned { added, removed }, Self::Assigned { added: more, removed: fewer }) => {
                combine(added, removed, more, fewer);
            }
            (Self::Description, Self::Description) => {}
            (_, next) => return Err(next),
        }
        Ok(())
    }
}

/// One item of an entry's thread, as the app and `kb show` list it: a comment, with its index among the comments, or a
/// change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThreadItem<'a> {
    /// A comment, and where it is in [`Task::comments`].
    Comment(usize, &'a Comment),
    /// A change to the title, tags, people, related entries or description.
    Change(&'a Activity),
}

/// Adds `more` and `fewer` to what was `added` and `removed`: a word added and then removed, or the other way round,
/// is neither.
fn combine(added: &mut Vec<String>, removed: &mut Vec<String>, more: Vec<String>, fewer: Vec<String>) {
    for word in more {
        match removed.iter().position(|w| *w == word) {
            Some(at) => drop(removed.remove(at)),
            None if !added.contains(&word) => added.push(word),
            None => {}
        }
    }
    for word in fewer {
        match added.iter().position(|w| *w == word) {
            Some(at) => drop(added.remove(at)),
            None if !removed.contains(&word) => removed.push(word),
            None => {}
        }
    }
}

impl Task {
    /// A new `todo` task.
    pub fn new(id: u32, title: String, now: Timestamp) -> Self {
        Self {
            id,
            kind: Kind::Task,
            title,
            tags: Vec::new(),
            assigned: Vec::new(),
            links: Vec::new(),
            repo_links: Vec::new(),
            blocked_by: Vec::new(),
            repo_blocked_by: Vec::new(),
            waits_on: None,
            unknown: Unknown::default(),
            status: Status::Todo,
            decision: DecisionState::Accepted,
            reviewed: None,
            retired: None,
            replaced_by: None,
            created: now,
            archived: None,
            description: String::new(),
            comments: Vec::new(),
            history: Vec::new(),
            activity: Vec::new(),
            sessions: Vec::new(),
            path: None,
        }
    }

    /// Records `change`, made `by` someone `at` a time, in the activity, in time order (another computer's clock
    /// may be behind). The latest change, when the same author made it in the same second to the same thing, takes it
    /// in (the app saves a form's related entries one at a time), and one that ends up changing nothing goes; any
    /// other change between them keeps them apart, so the activity still says what came first.
    pub fn log(&mut self, at: Timestamp, by: Author, change: Changed) {
        let place = self.activity.partition_point(|a| a.at <= at);
        let mut change = change;
        if let Some(latest) = place.checked_sub(1).filter(|&i| self.activity[i].at == at && self.activity[i].by == by) {
            match self.activity[latest].change.absorb(change) {
                Ok(()) => {
                    if self.activity[latest].change.is_empty() {
                        self.activity.remove(latest);
                    }
                    return;
                }
                Err(other) => change = other,
            }
        }
        if !change.is_empty() {
            self.activity.insert(place, Activity::new(at, by, change));
        }
    }

    /// Gives the entry `title`, made `by` someone `at` a time, and logs it; returns whether it changed.
    pub fn set_title(&mut self, title: String, at: Timestamp, by: Author) -> bool {
        if title == self.title {
            return false;
        }
        let from = std::mem::replace(&mut self.title, title);
        self.log(at, by, Changed::Title { from, to: self.title.clone() });
        true
    }

    /// Gives the entry `tags`, made `by` someone `at` a time, and logs which it got and lost; returns whether they
    /// changed, the order included.
    pub fn set_tags(&mut self, tags: Vec<String>, at: Timestamp, by: Author) -> bool {
        if tags == self.tags {
            return false;
        }
        let added = tags.iter().filter(|t| !self.tags.contains(t)).cloned().collect();
        let removed = self.tags.iter().filter(|t| !tags.contains(t)).cloned().collect();
        self.tags = tags;
        self.log(at, by, Changed::Tags { added, removed });
        true
    }

    /// Assigns the entry to `names` (as typed, no two the same whatever their case) in place of the people it has,
    /// made `by` someone `at` a time, and logs who it got and lost; returns whether they changed, the order included.
    pub fn set_assigned(&mut self, names: &[String], at: Timestamp, by: Author) -> bool {
        let names = parse_names(&names.join(" "));
        if names == self.assigned {
            return false;
        }
        let added = names.iter().filter(|n| !self.is_assigned_to(n)).cloned().collect();
        let removed = self.assigned.iter().filter(|a| !names.iter().any(|n| same_name(n, a))).cloned().collect();
        self.assigned = names;
        self.log(at, by, Changed::Assigned { added, removed });
        true
    }

    /// Whether [`Task::rename_person`] would change the entry: `old` is among its people, comment authors or the
    /// people its activity names, in another spelling than `new`.
    pub fn names_person(&self, old: &str, new: &str) -> bool {
        let differs = |name: &String| same_name(name, old) && name != new;
        let in_activity = self.activity.iter().any(|a| match &a.change {
            Changed::Assigned { added, removed } => added.iter().chain(removed).any(differs),
            _ => false,
        });
        self.assigned.iter().any(differs)
            || self.comments.iter().filter_map(|c| c.by.as_ref()).any(differs)
            || in_activity
    }

    /// Writes `new` for `old` (whatever its case) in the people it is assigned to, the comments' authors and the
    /// activity that names them, leaving the rest, and every comment's `edited`, as it was.
    pub fn rename_person(&mut self, old: &str, new: &str) {
        let rename = |name: &mut String| {
            if same_name(name, old) {
                new.clone_into(name);
            }
        };
        self.assigned.iter_mut().for_each(rename);
        self.comments.iter_mut().filter_map(|c| c.by.as_mut()).for_each(rename);
        for activity in &mut self.activity {
            if let Changed::Assigned { added, removed } = &mut activity.change {
                added.iter_mut().chain(removed).for_each(rename);
            }
        }
    }

    /// Whether the entry is assigned to `name`, whatever the case of either.
    pub fn is_assigned_to(&self, name: &str) -> bool {
        self.assigned.iter().any(|assigned| same_name(assigned, name))
    }

    /// Gives the entry `description`, made `by` someone `at` a time, and logs that it changed; returns whether it did.
    pub fn set_description(&mut self, description: String, at: Timestamp, by: Author) -> bool {
        if description == self.description {
            return false;
        }
        self.description = description;
        self.log(at, by, Changed::Description);
        true
    }

    /// What the task waits on, a URL, while it's a task not done: a done task waits for nothing, whatever the file
    /// still says.
    pub fn waiting(&self) -> Option<&str> {
        self.waits_on.as_deref().filter(|_| self.is_task() && self.status != Status::Done)
    }

    /// Logs that the entry was related to the entries `added` names and unrelated from those `removed` names (see
    /// [`Changed::Related`]), by someone `at` a time. Whichever side keeps the link, both entries log it.
    pub fn relate(&mut self, at: Timestamp, by: Author, added: &[String], removed: &[String]) {
        self.log(at, by, Changed::Related { added: added.to_vec(), removed: removed.to_vec() });
    }

    /// Moves the task to `status` and records the change, made `by` someone. Returns false if it already
    /// was there. Leaving `doing` closes the open session, so a clock never keeps running on a task that
    /// isn't being worked on.
    pub fn set_status(&mut self, status: Status, now: Timestamp, by: Author) -> bool {
        if self.status == status {
            return false;
        }
        if status != Status::Doing {
            self.stop_session(now);
        }
        self.history.push(StatusChange { at: now, from: self.status, to: status, by });
        self.status = status;
        // Only a done task is archived: reopened, it's back among the others, and finished again, it starts afresh.
        self.archived = None;
        true
    }

    /// What this entry names in other repositories: the entries it links to, then the tasks that block it.
    pub fn repo_ties(&self) -> impl Iterator<Item = &RepoLink> {
        self.repo_links.iter().chain(&self.repo_blocked_by)
    }

    /// Whether this is a done task kept out of the board's and the lists' way: archived by hand, or, with
    /// `after` (the brain's automatic setting), last changed more than that long before `now`. Anything else,
    /// whatever its age or what a file says, is not.
    pub fn is_archived(&self, after: Option<SignedDuration>, now: Timestamp) -> bool {
        self.is_task()
            && self.status == Status::Done
            && (self.archived.is_some() || after.is_some_and(|after| now - self.last_change() > after))
    }

    /// Whether the last session is still open.
    pub fn is_running(&self) -> bool {
        self.sessions.last().is_some_and(|s| s.end.is_none())
    }

    /// How long the open session has been running, if any.
    pub fn running_for(&self, now: Timestamp) -> Option<SignedDuration> {
        self.sessions.last().filter(|s| s.end.is_none()).map(|s| s.duration(now))
    }

    /// Opens a session now, unless one is already running. The caller moves the task to `doing`.
    pub fn start_session(&mut self, now: Timestamp) {
        if !self.is_running() {
            self.sessions.push(Session { start: now, end: None });
        }
    }

    /// Closes the open session, if any.
    pub fn stop_session(&mut self, now: Timestamp) {
        if let Some(session) = self.sessions.last_mut().filter(|s| s.end.is_none()) {
            session.end = Some(now.max(session.start));
        }
    }

    /// Time tracked in all sessions.
    pub fn total(&self, now: Timestamp) -> SignedDuration {
        self.sessions.iter().map(|s| s.duration(now)).sum()
    }

    /// Time tracked inside `[from, to)`: sessions are clipped to the range. For several tasks, see [`worked`].
    pub fn time_between(&self, from: Timestamp, to: Timestamp, now: Timestamp) -> SignedDuration {
        self.sessions.iter().map(|s| s.overlap(from, to, now)).sum()
    }

    /// Who last moved the task to `doing`: a person or an agent. A task in `doing` with no such change (from
    /// an older version, or edited by hand) counts as a person's.
    pub fn started_by(&self) -> Author {
        self.history.iter().rev().find(|c| c.to == Status::Doing).map_or(Author::Human, |c| c.by)
    }

    /// Whether this is a task in `doing` that `by` started: an update waits for an agent's.
    pub fn doing_by(&self, by: Author) -> bool {
        self.is_task() && self.status == Status::Doing && self.started_by() == by
    }

    /// When the status last changed (or the task was created, if never); used for sorting.
    pub fn status_since(&self) -> Timestamp {
        self.history.last().map_or(self.created, |c| c.at)
    }

    /// The question this parked task waits on, or its answer. A question is the latest comment marked as
    /// one; a person's comment after it answers it, as does a verdict on the decision it asked about. Starting the
    /// task after either means it was picked up, so it's neither once the task is parked again for another reason.
    pub fn asked(&self) -> Option<Asked<'_>> {
        if !self.is_task() || self.status != Status::Parked {
            return None;
        }
        let at = self.comments.iter().rposition(|c| c.question)?;
        let question = &self.comments[at];
        let answer = self.comments[at + 1..].iter().rev().find(|c| c.author == Author::Human || c.answer);
        // Strictly after: times are whole seconds, and an agent that starts a task and asks at once does
        // both in the same second, which isn't picking it up again.
        let picked_up = self.history.iter().any(|c| c.to == Status::Doing && c.at > question.created);
        match answer {
            _ if picked_up => None,
            Some(answer) => Some(Asked::Answered(answer)),
            None => Some(Asked::Waiting(question)),
        }
    }

    /// Whether this parked task waits for a person's answer to its question: [`Task::asked`] is
    /// [`Asked::Waiting`].
    pub fn waits_for_answer(&self) -> bool {
        matches!(self.asked(), Some(Asked::Waiting(_)))
    }

    /// The comments and the activity together, oldest first, each in its own order. A change and a comment in the
    /// same second go change first: the app's **Save and tell** writes the comment that tells of a change after it.
    pub fn thread(&self) -> Vec<ThreadItem<'_>> {
        let mut thread = Vec::with_capacity(self.comments.len() + self.activity.len());
        let mut changes = self.activity.iter().peekable();
        for (index, comment) in self.comments.iter().enumerate() {
            while let Some(change) = changes.next_if(|change| change.at <= comment.created) {
                thread.push(ThreadItem::Change(change));
            }
            thread.push(ThreadItem::Comment(index, comment));
        }
        thread.extend(changes.map(ThreadItem::Change));
        thread
    }

    /// Whether this is a note that was retired.
    pub fn is_retired(&self) -> bool {
        self.kind == Kind::Note && self.retired.is_some()
    }

    /// The day a note was last known to hold: when it was reviewed, or created if that's later (or it never was).
    pub fn fresh_since(&self) -> Date {
        let created = local(self.created).date();
        self.reviewed.map_or(created, |reviewed| reviewed.max(created))
    }

    /// The day a note was last known to hold, if it's stale on `today`: a note not retired, neither created nor
    /// reviewed in the last [`STALE_AFTER_DAYS`] days (on the 90th day it still holds; on the 91st it doesn't).
    pub fn stale_since(&self, today: Date) -> Option<Date> {
        let fresh = self.fresh_since();
        let stale = self.kind == Kind::Note && self.retired.is_none() && (today - fresh).get_days() > STALE_AFTER_DAYS;
        stale.then_some(fresh)
    }

    /// Whether this entry has a status, history and sessions (only tasks do).
    pub fn is_task(&self) -> bool {
        self.kind == Kind::Task
    }

    /// Search: every whitespace-separated term must match. `#term` matches a tag prefix and `@term` the name of a
    /// person it's assigned to; a term of digits only, with or without the `#` (`42`, `#42`), also matches the entry
    /// whose id it is, whole (ids are per project); anything else matches the title or a tag. Case-insensitive.
    pub fn matches(&self, query: &str) -> bool {
        query.split_whitespace().all(|term| self.has_term(&term.to_lowercase(), false))
    }

    /// Whether the entry has `term`, already lowercase: `#tag` (written as a tag is typed anywhere) a tag that
    /// starts with it, `@name` an assigned person's name that does; anything else the title or a tag, and with `everywhere`, the description or a comment too.
    pub(crate) fn has_term(&self, term: &str, everywhere: bool) -> bool {
        self.term_weight(term) >= if everywhere { IN_COMMENT } else { IN_TAG }
    }

    /// How well the entry has `term`, already lowercase, as [`has_term`](Self::has_term) reads it: the weight of the
    /// best place it's in (title, then a tag, the description, a comment), 0 where it isn't.
    pub(crate) fn term_weight(&self, term: &str) -> u32 {
        if let Some(name) = term.strip_prefix('@') {
            return if self.assigned.iter().any(|a| a.to_lowercase().starts_with(name)) { IN_TAG } else { 0 };
        }
        let digits = term.strip_prefix('#').unwrap_or(term);
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && digits.parse() == Ok(self.id) {
            return IN_ID;
        }
        match term.strip_prefix('#') {
            Some("") => IN_TAG,
            Some(tag) => match text::parse_tags(tag).first() {
                Some(tag) if self.tags.iter().any(|t| t.starts_with(tag)) => IN_TAG,
                _ => 0,
            },
            None if self.title.to_lowercase().contains(term) => IN_TITLE,
            None if self.tags.iter().any(|t| t.contains(term)) => IN_TAG,
            None if self.description.to_lowercase().contains(term) => IN_DESCRIPTION,
            None if self.comments.iter().any(|c| c.body.to_lowercase().contains(term)) => IN_COMMENT,
            None => 0,
        }
    }

    /// Whether the task has been said nothing on since it was started (the last move to `doing`, or its creation if it
    /// never was): a task not done yet that has no comment, by anyone, from then on. A task already done lacks nothing.
    pub fn lacks_evidence(&self) -> bool {
        let since = self.history.iter().rev().find(|c| c.to == Status::Doing).map_or(self.created, |c| c.at);
        self.is_task() && self.status != Status::Done && !self.comments.iter().any(|c| c.created >= since)
    }

    /// Whether the task still lacks the comment that finishes it: none since it was started (as [`Self::lacks_evidence`])
    /// says `Done:`, `Checked:` and `Not checked:`, the three an agent comments before `done`. A task already done
    /// lacks nothing.
    pub fn lacks_done_comment(&self) -> bool {
        let since = self.history.iter().rev().find(|c| c.to == Status::Doing).map_or(self.created, |c| c.at);
        self.is_task()
            && self.status != Status::Done
            && !self.comments.iter().any(|c| {
                c.created >= since && ["Done:", "Checked:", "Not checked:"].iter().all(|marker| c.body.contains(marker))
            })
    }

    /// The warning for moving the task to `status` (`doing`, `parked` or `done`; any other, or no change, has none)
    /// while it's assigned to people: the command line acts as an agent, whose name isn't any of theirs, so it names
    /// them all.
    pub fn assignee_warning(&self, status: Status) -> Option<String> {
        if self.assigned.is_empty()
            || self.status == status
            || !matches!(status, Status::Doing | Status::Parked | Status::Done)
        {
            return None;
        }
        let people = self.assigned.iter().map(|a| format!("@{a}")).collect::<Vec<_>>().join(", ");
        let verb = match status {
            Status::Doing => "starting",
            Status::Parked => "parking",
            _ => "finishing",
        };
        Some(format!(
            "warning: #{} is assigned to {people}: {verb} it takes it from them (`kb comment` to say why)",
            self.id
        ))
    }

    /// How long a task in `doing` has gone with no comment and no move, if it's [`QUIET_AFTER`] or more.
    pub fn quiet_for(&self, now: Timestamp) -> Option<SignedDuration> {
        if !self.is_task() || self.status != Status::Doing {
            return None;
        }
        let last = self.comments.iter().map(|c| c.created).fold(self.status_since(), Timestamp::max);
        Some(now - last).filter(|quiet| *quiet >= QUIET_AFTER)
    }

    /// The entry's last change: when it was created, commented (or a comment edited), moved, or its title, tags,
    /// related entries or description changed.
    pub fn last_change(&self) -> Timestamp {
        let comments = self.comments.iter().map(|c| c.edited.map_or(c.created, |e| e.max(c.created)));
        let moves = self.history.iter().map(|h| h.at);
        let edits = self.activity.iter().map(|a| a.at);
        comments.chain(moves).chain(edits).fold(self.created, Timestamp::max)
    }
}

/// What a search term found as the entry's id (`42` or `#42`, whole) weighs, best first: it ranks above a title.
const IN_ID: u32 = 5;
/// What a search term found in a title weighs: results sort by the sum of their terms' weights.
const IN_TITLE: u32 = 4;
/// In a tag.
const IN_TAG: u32 = 3;
/// In the description.
const IN_DESCRIPTION: u32 = 2;
/// In a comment.
const IN_COMMENT: u32 = 1;

/// Time worked on any of `tasks` inside `[from, to)`: time two of them ran at once counts once (see
/// [`covered`]), so agents' tasks running in parallel don't make a day longer than it was.
pub fn worked<'a>(
    tasks: impl IntoIterator<Item = &'a Task>,
    from: Timestamp,
    to: Timestamp,
    now: Timestamp,
) -> SignedDuration {
    covered(tasks.into_iter().flat_map(|t| &t.sessions).map(|s| s.span(from, to, now)))
}

#[cfg(test)]
#[path = "../../tests/model.rs"]
mod tests;
