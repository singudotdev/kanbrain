//! Entries as JSON, for `--json`. A separate shape from `Task`, so the file
//! format and the JSON can evolve independently, and timestamps read the same as in the files.

use crate::brain::Brain;
use crate::model::{Activity, Asked, Author, Changed, Comment, Kind, Task, fmt_ts, now, today};
use serde::Serialize;

/// An entry with everything an agent needs to act on it.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct Entry<'a> {
    /// The id to pass to other commands.
    pub id: u32,
    /// `task`, `note` or `decision`.
    pub kind: &'static str,
    /// One-line title.
    pub title: &'a str,
    /// Tasks only: `todo`, `doing`, `parked` or `done`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<&'static str>,
    /// Decisions only: `accepted`, `proposed` or `rejected`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<&'static str>,
    /// Whether the done task is archived, by hand or by its age; only present when it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// A parked task's question: `waiting for an answer` or `answered`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<&'static str>,
    /// Where a task not done waits: the URL of the pull request, as `waits_on`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waits_on: Option<&'a str>,
    /// Lowercase, without `#`.
    pub tags: &'a [String],
    /// The people it's assigned to, as typed; left out when nobody.
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub assigned: &'a [String],
    /// Notes only: the day it was last reviewed, `2026-11-20`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed: Option<String>,
    /// Notes only: the day it was retired, `2026-12-01`; `context` leaves such a note out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired: Option<String>,
    /// Notes only: the id of the note that replaced it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<u32>,
    /// Notes only: the day it was last created or reviewed, when that is over 90 days ago; only present then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stale_since: Option<String>,
    /// Ids this entry links to. Empty fields are left out, as every token counts for an agent.
    #[serde(skip_serializing_if = "<[u32]>::is_empty")]
    pub links: &'a [u32],
    /// Entries of the project's other repositories this one links to, as `shop-api#3`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub repo_links: Vec<String>,
    /// Ids of the tasks that block this one (it waits for them), as `links` is.
    #[serde(skip_serializing_if = "<[u32]>::is_empty")]
    pub blocked_by: &'a [u32],
    /// Tasks of the project's other repositories that block this one, as `shop-api#3`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub repo_blocked_by: Vec<String>,
    /// Whether the task is blocked now: some of its blockers isn't done. Only present when it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub blocked: bool,
    /// Ids of the tasks this one blocks.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<u32>,
    /// Ids of entries linking to this one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub linked_from: Vec<u32>,
    /// RFC 3339.
    pub created: String,
    /// Free text (markdown).
    #[serde(skip_serializing_if = "str::is_empty")]
    pub description: &'a str,
    /// Oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<EntryComment<'a>>,
    /// Changes to the title, tags, related entries and description, oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub activity: Vec<EntryChange<'a>>,
    /// Tracked time in minutes, if the task was ever tracked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracked_minutes: Option<i64>,
    /// Whether the task's clock is running now; only present when it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub running: bool,
    /// The markdown file, to read; a change goes through `kb`, which takes the brain's lock.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// A comment on an entry.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct EntryComment<'a> {
    /// RFC 3339.
    pub created: String,
    /// RFC 3339, if edited after posting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edited: Option<String>,
    /// The comment text (markdown).
    pub body: &'a str,
    /// `agent` for an agent's; left out for a person's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<&'static str>,
    /// The person it speaks for (`kb comment --as`), as typed; left out for none.
    #[serde(rename = "as", skip_serializing_if = "Option::is_none")]
    pub by: Option<&'a str>,
    /// Whether it's a question to the user; only present when it is.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub question: bool,
}

/// A change to an entry, as its `## Activity` keeps it.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct EntryChange<'a> {
    /// RFC 3339.
    pub at: String,
    /// `agent` for an agent's; left out for a person's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<&'static str>,
    /// `title`, `tags`, `related` or `description`.
    pub changed: &'static str,
    /// The title before; title changes only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<&'a str>,
    /// The title after; title changes only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<&'a str>,
    /// Tags, or related entries (`5`, `shop-api#3`), it got.
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub added: &'a [String],
    /// Tags, or related entries, it lost.
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub removed: &'a [String],
}

/// A short form for lists and search results: no description or comments.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct Summary<'a> {
    /// The id to pass to other commands.
    pub id: u32,
    /// `task`, `note` or `decision`.
    pub kind: &'static str,
    /// One-line title.
    pub title: &'a str,
    /// Tasks only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<&'static str>,
    /// Decisions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<&'static str>,
    /// Whether the done task is archived, as in [`Entry`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// A parked task's question, as in [`Entry`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<&'static str>,
    /// A note's retirement day, as in [`Entry`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retired: Option<String>,
    /// Lowercase, without `#`.
    pub tags: &'a [String],
    /// The people it's assigned to, as in [`Entry`].
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub assigned: &'a [String],
}

impl<'a> Entry<'a> {
    /// The full JSON shape of `task`, with its backlinks from `brain`.
    pub fn new(brain: &Brain, task: &'a Task) -> Self {
        let now = now();
        Self {
            id: task.id,
            kind: task.kind.as_str(),
            title: &task.title,
            status: task.is_task().then(|| task.status.as_str()),
            decision: decision(task),
            archived: brain.is_archived(task),
            asked: asked(task),
            waits_on: task.waiting(),
            tags: &task.tags,
            assigned: &task.assigned,
            reviewed: task.reviewed.map(|d| d.to_string()),
            retired: task.retired.map(|d| d.to_string()),
            replaced_by: task.replaced_by,
            stale_since: task.stale_since(today()).map(|d| d.to_string()),
            links: &task.links,
            repo_links: task.repo_links.iter().map(ToString::to_string).collect(),
            blocked_by: &task.blocked_by,
            repo_blocked_by: task.repo_blocked_by.iter().map(ToString::to_string).collect(),
            blocked: !brain.open_blockers(task).is_empty(),
            blocks: brain.blocks(task.id).iter().map(|t| t.id).collect(),
            linked_from: brain.backlinks(task.id).iter().map(|t| t.id).collect(),
            created: fmt_ts(task.created),
            description: &task.description,
            comments: task.comments.iter().map(EntryComment::new).collect(),
            activity: task.activity.iter().map(EntryChange::new).collect(),
            tracked_minutes: (!task.sessions.is_empty()).then(|| task.total(now).as_mins()),
            running: task.is_running(),
            path: task.path.as_ref().map(|p| p.display().to_string()),
        }
    }
}

impl<'a> EntryComment<'a> {
    /// The JSON shape of `comment`.
    fn new(comment: &'a Comment) -> Self {
        Self {
            created: fmt_ts(comment.created),
            edited: comment.edited.map(fmt_ts),
            body: &comment.body,
            author: (comment.author != Author::Human).then(|| comment.author.as_str()),
            by: comment.by.as_deref(),
            question: comment.question,
        }
    }
}

impl<'a> EntryChange<'a> {
    /// The JSON shape of `activity`.
    fn new(activity: &'a Activity) -> Self {
        let none: &[String] = &[];
        let (changed, from, to, added, removed) = match &activity.change {
            Changed::Title { from, to } => ("title", Some(from.as_str()), Some(to.as_str()), none, none),
            Changed::Tags { added, removed } => ("tags", None, None, added.as_slice(), removed.as_slice()),
            Changed::Related { added, removed } => ("related", None, None, added.as_slice(), removed.as_slice()),
            Changed::Assigned { added, removed } => ("assigned", None, None, added.as_slice(), removed.as_slice()),
            Changed::Description => ("description", None, None, none, none),
        };
        Self {
            at: fmt_ts(activity.at),
            author: (activity.by != Author::Human).then(|| activity.by.as_str()),
            changed,
            from,
            to,
            added,
            removed,
        }
    }
}

impl<'a> Summary<'a> {
    /// The short JSON shape of `task`, which `archived` says is archived.
    pub fn new(task: &'a Task, archived: bool) -> Self {
        Self {
            id: task.id,
            kind: task.kind.as_str(),
            title: &task.title,
            status: task.is_task().then(|| task.status.as_str()),
            decision: decision(task),
            archived,
            asked: asked(task),
            retired: task.retired.map(|d| d.to_string()),
            tags: &task.tags,
            assigned: &task.assigned,
        }
    }
}

/// A decision's state; `None` for tasks and notes.
fn decision(task: &Task) -> Option<&'static str> {
    (task.kind == Kind::Decision).then(|| task.decision.as_str())
}

/// Where a parked task's question stands; `None` without one.
fn asked(task: &Task) -> Option<&'static str> {
    task.asked().map(Asked::label)
}
