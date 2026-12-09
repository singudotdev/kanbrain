//! `kb context`: what an agent should know when it starts working, as short markdown.
//! Titles and ids, plus the latest comment on tasks in progress so work can be picked up where it
//! stopped; `show` gives the rest. Every section is capped, so it stays cheap however big the brain gets.

use super::text::{head, state_note};
use crate::brain::Brain;
use crate::model::{
    Asked, Comment, DecisionState, Kind, Status, Task, fmt_age, fmt_clock, infallible, now, today, wait_link,
};
use crate::projects::ProjectInfo;
use std::fmt::Write;

/// Entries listed per section; the rest are counted, to keep the context short.
const SECTION_LIMIT: usize = 20;
/// Recently finished tasks listed, so an agent doesn't redo what was just done.
const DONE_LIMIT: usize = 3;
/// Decisions listed, the latest; proposed ones (the user's to answer) are listed whatever their age.
const DECISION_LIMIT: usize = 8;
/// Said under the decisions where one is proposed: what a proposed decision is.
const PROPOSED_HINT: &str = "- A proposed decision is not in force until the user accepts it.";
/// Said first in every context: the hooks that stop work skipping the board, and how to get past them.
const HOOKS_LINE: &str = "Hooks refuse file edits, history-changing git commands and shell writes while no task of this \
    session is in Doing (`kb add --start TITLE` first), refuse `kb done` without a comment with Done:/Checked:/Not \
    checked:, and hold a stop once while a task you started has no comment; `kb` commands are never refused, except \
    the user's own. `kb help agents workflow`.";
/// Longest excerpt of a latest comment, in characters.
const EXCERPT_CHARS: usize = 120;
/// Notes and decisions in force listed under a task in progress; the rest are counted.
const RELATED_LIMIT: usize = 3;

impl Brain {
    /// Active tasks by status, the latest done, then decisions and notes, newest first, each as
    /// `- #id title #tag`.
    pub fn context_markdown(&self) -> String {
        self.context_markdown_with(None)
    }

    /// [`context_markdown`](Self::context_markdown) naming `users`, the board's list, as the people to spell names
    /// after when there is one; `None` names those the entries already use.
    pub fn context_markdown_with(&self, users: Option<&[String]>) -> String {
        let mut out = String::new();
        infallible(self.write_context(&mut out, users));
        out
    }

    /// Writes the context into `out`.
    fn write_context(&self, out: &mut String, users: Option<&[String]>) -> std::fmt::Result {
        let scope = self.store.project().map_or_else(|| "central brain".to_string(), |p| format!("project {p}"));
        writeln!(out, "# kanbrain · {scope}\n")?;
        writeln!(out, "{HOOKS_LINE}\n")?;
        if let Some(project) = &self.project {
            write_project(out, project)?;
        }
        // First, since the user answered them: the work to pick up before anything new.
        let answered = self.newest(|t| matches!(t.asked(), Some(Asked::Answered(_))));
        self.section(out, "Answered: pick these up first", &answered, SECTION_LIMIT)?;
        // Then what is waiting on someone, before the rest of the backlog: the user's answer, or something outside the board.
        let open =
            self.newest(|t| t.is_task() && t.status != Status::Done && !matches!(t.asked(), Some(Asked::Answered(_))));
        let (doing, rest): (Vec<&Task>, Vec<&Task>) = open.into_iter().partition(|t| t.status == Status::Doing);
        self.section(out, "Tasks: doing", &doing, SECTION_LIMIT)?;
        let is_waiting = |t: &Task| matches!(t.asked(), Some(Asked::Waiting(_))) || t.waiting().is_some();
        let (waiting, rest): (Vec<&Task>, Vec<&Task>) = rest.into_iter().partition(|t| is_waiting(t));
        self.section(out, "Tasks: waiting for the user or something outside the board", &waiting, SECTION_LIMIT)?;
        let (parked, todo): (Vec<&Task>, Vec<&Task>) = rest.into_iter().partition(|t| t.status == Status::Parked);
        self.section(out, "Tasks: parked", &parked, SECTION_LIMIT)?;
        // Not offered as ready: what blocks them comes first.
        let (blocked, todo): (Vec<&Task>, Vec<&Task>) =
            todo.into_iter().partition(|t| !self.open_blockers(t).is_empty());
        self.section(out, "Tasks: todo", &todo, SECTION_LIMIT)?;
        self.section(out, "Tasks: blocked, not ready", &blocked, SECTION_LIMIT)?;
        let mut done = self.newest(|t| t.is_task() && t.status == Status::Done && !self.is_archived(t));
        done.sort_by_key(|t| std::cmp::Reverse(t.status_since()));
        self.section(out, "Tasks: done lately", &done, DONE_LIMIT)?;
        self.write_decisions(out)?;
        // Retired notes are no longer true: left out, so an agent doesn't act on them.
        self.section(out, "Notes", &self.newest(|t| t.kind == Kind::Note && !t.is_retired()), SECTION_LIMIT)?;
        match users {
            Some(users) => write_people(out, "Users of this board", users)?,
            None => write_people(out, "People on this board", &self.people())?,
        }
        self.write_pointers(out)
    }

    /// `## Decisions`: the latest [`DECISION_LIMIT`] and every proposed one; the rest are counted, with the command
    /// that lists them all (`search` can't tell a decision from a task).
    fn write_decisions(&self, out: &mut String) -> std::fmt::Result {
        let all = self.newest(|t| t.kind == Kind::Decision);
        let shown: Vec<&Task> = all
            .iter()
            .enumerate()
            .filter(|(i, t)| *i < DECISION_LIMIT || t.decision == DecisionState::Proposed)
            .map(|(_, t)| *t)
            .collect();
        let hidden = all.len() - shown.len();
        let mut notes = Vec::new();
        if shown.iter().any(|t| t.decision == DecisionState::Proposed) {
            notes.push(PROPOSED_HINT.to_string());
        }
        if hidden > 0 {
            notes.push(format!("- … {hidden} more: `kb list decisions` lists them all"));
        }
        let more = (!notes.is_empty()).then(|| notes.join("\n"));
        self.list_section(out, "Decisions", &shown, more.as_deref())
    }

    /// The people already on the board, sorted: those entries are assigned to and those whose comments speak for
    /// them (`--as`), once each whatever the case (the first spelling found, oldest entry first).
    pub fn people(&self) -> Vec<&str> {
        let mut by_id: Vec<&Task> = self.tasks.iter().collect();
        by_id.sort_by_key(|t| t.id);
        let names = by_id.iter().flat_map(|t| {
            t.assigned.iter().map(String::as_str).chain(t.comments.iter().filter_map(|c| c.by.as_deref()))
        });
        let mut people: Vec<&str> = Vec::new();
        for name in names {
            if !people.iter().any(|p| p.to_lowercase() == name.to_lowercase()) {
                people.push(name);
            }
        }
        people.sort_by_key(|p| p.to_lowercase());
        people
    }

    /// `More: ...`: where the rules for what this context shows are, only for what it shows: the section `kb init`
    /// writes leaves them out, and an agent reads them when they apply.
    fn write_pointers(&self, out: &mut String) -> std::fmt::Result {
        let today = today();
        let mut topics = Vec::new();
        if self.tasks.iter().any(|t| t.stale_since(today).is_some()) {
            topics.push("notes (an old note: review or retire it)");
        }
        if self.tasks.iter().any(|t| t.asked().is_some()) {
            topics.push("waiting (tasks waiting for an answer, or answered)");
        } else if self.tasks.iter().any(|t| t.waiting().is_some()) {
            topics.push("waiting (a task awaiting something outside the board)");
        }
        let open = |t: &&Task| t.status != Status::Done;
        if self.tasks.iter().filter(open).any(|t| !self.open_blockers(t).is_empty()) {
            topics.push("dependencies (a task blocked by others)");
        }
        if self.tasks.iter().any(|t| t.kind == Kind::Decision) {
            topics.push("decisions (earlier ones; a choice that isn't yours to make)");
        }
        if self.tasks.iter().filter(open).any(|t| !t.assigned.is_empty()) {
            topics.push("people (a task assigned to someone isn't yours)");
        }
        if self.tasks.iter().filter(open).any(|t| !t.tags.is_empty()) {
            topics.push("tags (reuse the board's)");
        }
        if topics.is_empty() {
            return Ok(());
        }
        writeln!(out, "More: `kb help agents TOPIC`: {}.", topics.join("; "))
    }

    /// `  related: #12 title · #94 title · +2 more`: the notes and decisions in force linked to `task`, which is
    /// what it has to know, so an agent doesn't have to guess which of the newest twenty bear on it.
    fn write_related(&self, out: &mut String, task: &Task) -> std::fmt::Result {
        let related: Vec<&Task> = self
            .related(task.id)
            .into_iter()
            .filter(|t| {
                (t.kind == Kind::Note && !t.is_retired())
                    || (t.kind == Kind::Decision && t.decision == DecisionState::Accepted)
            })
            .collect();
        if related.is_empty() {
            return Ok(());
        }
        out.push_str("  related: ");
        for (i, entry) in related.iter().take(RELATED_LIMIT).enumerate() {
            if i > 0 {
                out.push_str(" · ");
            }
            head(out, entry)?;
        }
        if let Some(more) = related.len().checked_sub(RELATED_LIMIT).filter(|&n| n > 0) {
            write!(out, " · +{more} more")?;
        }
        out.push('\n');
        Ok(())
    }

    /// `  blocked by: #3 title (doing) · web#4 title (todo)`: what keeps `task` from being done, if anything.
    fn write_blockers(&self, out: &mut String, task: &Task) -> std::fmt::Result {
        let blockers = self.open_blockers(task);
        if blockers.is_empty() {
            return Ok(());
        }
        out.push_str("  blocked by: ");
        for (i, blocker) in blockers.iter().enumerate() {
            if i > 0 {
                out.push_str(" · ");
            }
            write!(out, "{}", blocker.said())?;
        }
        out.push('\n');
        Ok(())
    }

    /// Entries matching `keep`, newest first.
    fn newest(&self, keep: impl Fn(&Task) -> bool) -> Vec<&Task> {
        let mut tasks: Vec<&Task> = self.tasks.iter().filter(|t| keep(t)).collect();
        tasks.sort_by_key(|t| std::cmp::Reverse(t.id));
        tasks
    }
}

impl Brain {
    /// A `## title` section listing up to `limit` entries; empty sections are left out. Tasks in doing
    /// or parked also show their latest comment, which usually says where the work stopped, or the
    /// question they wait on, or its answer; those in doing, the notes and decisions in force linked to them; an
    /// accepted decision, what it decided.
    fn section(&self, out: &mut String, title: &str, tasks: &[&Task], limit: usize) -> std::fmt::Result {
        let hidden = tasks.len().saturating_sub(limit);
        let more = (hidden > 0).then(|| format!("- … {hidden} more: `kb search` finds them"));
        self.list_section(out, title, &tasks[..tasks.len().min(limit)], more.as_deref())
    }

    /// [`section`](Self::section) of `tasks`, all listed, then the `more` line that says what isn't.
    fn list_section(&self, out: &mut String, title: &str, tasks: &[&Task], more: Option<&str>) -> std::fmt::Result {
        if tasks.is_empty() {
            return Ok(());
        }
        writeln!(out, "## {title}\n")?;
        let now = now();
        let today = today();
        for task in tasks {
            out.push_str("- ");
            head(out, task)?;
            if let Some(running) = task.running_for(now) {
                write!(out, " · running {}", fmt_clock(running))?;
            }
            if let Some(quiet) = task.quiet_for(now) {
                write!(out, " · no comment for {}", fmt_age(quiet))?;
            }
            if let Some(note) = state_note(task) {
                write!(out, " · {note}")?;
            }
            if let Some(since) = task.stale_since(today) {
                write!(out, " · not reviewed since {since}")?;
            }
            out.push('\n');
            if let Some(url) = task.waiting() {
                writeln!(
                    out,
                    "  waiting on {}: check it with whatever you have; once it's over, \
                     `kb done {}`",
                    wait_link(url),
                    task.id
                )?;
            }
            match task.asked() {
                Some(Asked::Waiting(question)) => excerpt(out, "question", question, now)?,
                Some(Asked::Answered(answer)) => excerpt(out, "answer", answer, now)?,
                None if matches!(task.status, Status::Doing | Status::Parked) && task.is_task() => {
                    if let Some(comment) = task.comments.last() {
                        excerpt(out, "last comment", comment, now)?;
                    }
                }
                None => {}
            }
            self.write_blockers(out, task)?;
            if task.is_task() && task.status == Status::Doing {
                self.write_related(out, task)?;
            }
            if let Some(decided) = decided(task) {
                writeln!(out, "  decided: {decided}")?;
            }
        }
        if let Some(more) = more {
            writeln!(out, "{more}")?;
        }
        out.push('\n');
        Ok(())
    }
}

/// `People on this board: ana, bob (…)` (or `Users of this board`), so an agent spells a name as the others did;
/// nothing without people.
fn write_people<S: AsRef<str>>(out: &mut String, label: &str, people: &[S]) -> std::fmt::Result {
    if people.is_empty() {
        return Ok(());
    }
    let people: Vec<&str> = people.iter().map(AsRef::as_ref).collect();
    writeln!(
        out,
        "{label}: {} (use these spellings with kb assign / comment --as).
",
        people.join(", ")
    )
}

/// What the latest acceptance of an accepted decision said, as an excerpt: the title often names the options, and
/// this says which. `resolve` writes it as a comment, `Accepted: REASON`; one with no reason says nothing more.
fn decided(task: &Task) -> Option<String> {
    if task.kind != Kind::Decision || task.decision != DecisionState::Accepted {
        return None;
    }
    // The latest acceptance decides, even a bare `Accepted.`: an older one's reason was of a verdict since reversed.
    task.comments
        .iter()
        .rev()
        .find_map(|c| match c.body.trim() {
            "Accepted." => Some(None),
            body => body.strip_prefix("Accepted: ").map(|reason| Some(cut(reason))),
        })
        .flatten()
}

/// `first line…`: a text's first line that isn't blank, cut to [`EXCERPT_CHARS`], with `…` when more follows.
fn cut(text: &str) -> String {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    let mut cut: String = first.chars().take(EXCERPT_CHARS).collect();
    if cut.len() < first.len() || text.trim() != first {
        cut.push('…');
    }
    cut
}

/// `  last comment (2h ago): first line…`, under a task, for `comment` and what it is.
fn excerpt(out: &mut String, what: &str, comment: &Comment, now: jiff::Timestamp) -> std::fmt::Result {
    writeln!(out, "  {what} ({} ago): {}", fmt_age(now - comment.created), cut(&comment.body))
}

/// What the application is about (or that it isn't described yet) and, for one of several repositories, this one's role
/// (or that it isn't described yet) and where the others are: an agent knows the project without exploring it, and can
/// reach the other services' tasks with `--project`.
fn write_project(out: &mut String, project: &ProjectInfo) -> std::fmt::Result {
    writeln!(out, "## Project {}\n", project.name)?;
    // Every session starts from the description, so an agent that finds none is told, in one line, to
    // write it before anything else: asked only to "keep it up to date", agents left it empty.
    if project.description.is_empty() {
        writeln!(
            out,
            concat!(
                "Not described yet. Before other work, describe the application from the README and manifests: \
                 `kb project describe -` (",
                crate::projects::description_scope!(),
                "). More: `kb help agents project`.\n"
            )
        )?;
    } else {
        writeln!(out, "{}\n", project.description)?;
    }
    if project.siblings.is_empty() {
        if !project.notes.is_empty() {
            writeln!(out, "{}\n", project.notes)?;
        }
        return Ok(());
    }
    writeln!(out, "This is its `{}` repository.", project.repo)?;
    // Only a project of several repositories has roles to tell apart, and work that crosses between them:
    // said here rather than in the section every repository's agents read.
    if project.notes.is_empty() {
        writeln!(
            out,
            "\nIts role isn't described yet. Before other work, describe it from the README and manifests: \
             `kb project notes -` (what it owns, exposes and consumes)."
        )?;
    } else {
        writeln!(out, "\n{}", project.notes)?;
    }
    writeln!(
        out,
        "\nIts other repositories. Work one of them needs, or a problem found in it, is a task there, not a note \
         here: `kb --project {0}/NAME add TITLE`, then `kb link ID NAME#ID` relates it to the task here. \
         `kb --project {0}/NAME search WORDS` finds its decisions and notes.\n",
        project.name
    )?;
    for (name, dir) in &project.siblings {
        let root = dir.parent().unwrap_or(dir);
        writeln!(out, "- {name}: {}", root.display())?;
    }
    out.push('\n');
    Ok(())
}
