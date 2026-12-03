//! Entries as compact text for agents: what `show`, `search` and the write commands print. Short on purpose, since
//! agents pay for every token they read: dates without seconds or offsets, empty sections left out, sessions as one
//! total, and only the latest history and changes, which go among the comments by time, one line each. The full record
//! stays in the entry's file, whose path `show` gives.

use super::{ApiError, SearchFilter};
use crate::brain::Brain;
use crate::model::{
    Author, Comment, DecisionState, Status, Task, ThreadItem, counted, fmt_age, fmt_dur, infallible, now, today,
    wait_link,
};
use jiff::Timestamp;
use std::fmt::Write;

/// Status changes `show` lists, latest last; the rest are counted.
const HISTORY_LIMIT: usize = 5;
/// Changes `show` lists among the comments, the latest; the rest are counted.
const CHANGES_LIMIT: usize = 10;
/// Results `search` lists, best first; the rest are counted.
pub const SEARCH_LIMIT: usize = 20;

/// One line naming an entry: `#4 Fix login (doing) #auth`, with the kind instead of a status for
/// notes and decisions. A question it waits on, a decision not in force and a retired note are said too:
/// `(parked, waiting for an answer)`, `(decision, proposed)`, `(note, retired)`.
pub fn line(task: &Task) -> String {
    marked(task, task.archived.is_some() && task.status == Status::Done)
}

/// [`line()`], saying `archived` too when `archived`: `#4 Fix login (done, archived)`.
fn marked(task: &Task, archived: bool) -> String {
    let mut state = if task.is_task() { task.status.as_str() } else { task.kind.as_str() }.to_string();
    if archived {
        state.push_str(", archived");
    }
    if let Some(also) = state_note(task) {
        infallible(write!(state, ", {also}"));
    }
    if task.is_retired() {
        state.push_str(", retired");
    }
    let mut line = format!("#{} {} ({state})", task.id, task.title);
    infallible(write_labels(&mut line, task));
    line
}

/// `#id title #tag… @person…`, how `context` and `list` name an entry.
pub fn head(out: &mut String, task: &Task) -> std::fmt::Result {
    write!(out, "#{} {}", task.id, task.title)?;
    write_labels(out, task)
}

/// ` #tag… @person…`: an entry's tags, then the people it's assigned to.
fn write_labels(out: &mut String, task: &Task) -> std::fmt::Result {
    task.tags.iter().try_for_each(|tag| write!(out, " #{tag}"))?;
    task.assigned.iter().try_for_each(|name| write!(out, " @{name}"))
}

/// What an entry's status alone doesn't say: that a parked task waits for an answer or got one, or that a
/// decision is proposed or rejected.
pub fn state_note(task: &Task) -> Option<&'static str> {
    if let Some(asked) = task.asked() {
        return Some(asked.label());
    }
    match task.decision {
        DecisionState::Accepted => None,
        state => Some(state.as_str()),
    }
}

/// A comment's heading in `show`: when, and who and what when it's an agent's, for a person or a question.
fn comment_heading(comment: &Comment) -> String {
    let mut heading = when(comment.created);
    if comment.author == Author::Agent {
        heading.push_str(" · agent");
    }
    if let Some(name) = &comment.by {
        infallible(write!(heading, " · as {name}"));
    }
    if comment.question {
        heading.push_str(" · question");
    }
    if let Some(edited) = comment.edited {
        infallible(write!(heading, " (edited {})", when(edited)));
    }
    heading
}

/// A time as `2026-10-08 10:40`: minutes are precise enough to act on, and the files keep the rest.
fn when(at: Timestamp) -> String {
    crate::model::local(at).strftime("%Y-%m-%d %H:%M").to_string()
}

impl Brain {
    /// [`line()`] of `task`, saying `archived` when this brain archives it, by hand or by its age.
    pub fn line_of(&self, task: &Task) -> String {
        marked(task, self.is_archived(task))
    }

    /// The entry for an agent to read: state, description, comments, related entries, the latest
    /// status changes and the time tracked.
    pub fn entry_text(&self, id: u32) -> Result<String, ApiError> {
        let task = self.entry(id)?;
        let mut out = String::new();
        infallible(self.write_entry(&mut out, task));
        Ok(out)
    }

    /// Search results as lines, best first, at most `SEARCH_LIMIT`, then how many more matched.
    pub fn search_text(&self, query: &str) -> String {
        self.search_text_with(query, &SearchFilter::default())
    }

    /// [`search_text`](Self::search_text) among the entries `filter` keeps.
    pub fn search_text_with(&self, query: &str, filter: &SearchFilter) -> String {
        let found = self.search_with(query, filter);
        if found.is_empty() {
            return "nothing found\n".to_string();
        }
        let mut out = String::new();
        for task in found.iter().take(SEARCH_LIMIT) {
            infallible(writeln!(out, "- {}", self.line_of(task)));
        }
        if let Some(more) = found.len().checked_sub(SEARCH_LIMIT).filter(|&n| n > 0) {
            infallible(writeln!(out, "- … {more} more: add words or a filter to narrow it down"));
        }
        out
    }

    /// The "Blocked by" and "Blocks" sections of `write_entry`, when there is something in them.
    fn write_blocks(&self, out: &mut String, task: &Task) -> std::fmt::Result {
        let blockers = self.blockers(task);
        if !blockers.is_empty() {
            writeln!(out, "\n## Blocked by\n")?;
            for blocker in blockers {
                writeln!(out, "- {}", blocker.said())?;
            }
        }
        let (blocks, elsewhere) = (self.blocks(task.id), self.repo_blocks(task.id));
        if !blocks.is_empty() || !elsewhere.is_empty() {
            writeln!(out, "\n## Blocks\n")?;
            for other in blocks {
                writeln!(out, "- {}", line(other))?;
            }
            for (repo, other) in &elsewhere {
                writeln!(out, "- {repo}{}", line(other))?;
            }
        }
        Ok(())
    }

    /// Writes `task` for `entry_text`.
    fn write_entry(&self, out: &mut String, task: &Task) -> std::fmt::Result {
        let now = now();
        writeln!(out, "# {}", self.line_of(task))?;
        let mut facts = vec![format!("created {}", when(task.created))];
        if task.is_task() && !task.history.is_empty() {
            facts.push(format!("{} for {}", task.status.as_str(), fmt_age(now - task.status_since())));
        }
        if !task.sessions.is_empty() {
            let running = task.running_for(now).map_or_default(|r| format!(", running for {}", fmt_dur(r)));
            let sessions = counted(task.sessions.len(), "session", "sessions");
            facts.push(format!("tracked {} in {sessions}{running}", fmt_dur(task.total(now))));
        }
        if let Some(reviewed) = task.reviewed {
            facts.push(format!("reviewed {reviewed}"));
        }
        if let Some(retired) = task.retired {
            facts.push(format!("retired {retired}"));
        }
        if let Some(replaced_by) = task.replaced_by {
            facts.push(format!("replaced by #{replaced_by}"));
        }
        if let Some(since) = task.stale_since(today()) {
            facts.push(format!("not reviewed since {since}"));
        }
        writeln!(out, "{}", facts.join(" · "))?;
        if let Some(path) = &task.path {
            writeln!(out, "file: {}", path.display())?;
        }
        if let Some(url) = task.waiting() {
            writeln!(out, "waiting on {}", wait_link(url))?;
        }
        if !task.description.trim().is_empty() {
            writeln!(out, "\n## Description\n\n{}", task.description.trim())?;
        }
        let heading = match (task.comments.is_empty(), task.activity.is_empty()) {
            (true, true) => None,
            (false, true) => Some("Comments"),
            (true, false) => Some("Changes"),
            (false, false) => Some("Comments and changes"),
        };
        if let Some(heading) = heading {
            let skipped = task.activity.len().saturating_sub(CHANGES_LIMIT);
            match skipped {
                0 => writeln!(out, "\n## {heading}")?,
                _ => writeln!(out, "\n## {heading} (latest {CHANGES_LIMIT} of {} changes)", task.activity.len())?,
            }
            let mut listing = false;
            let mut changes = 0;
            for item in task.thread() {
                if let ThreadItem::Change(_) = item {
                    changes += 1;
                    if changes <= skipped {
                        continue;
                    }
                }
                match item {
                    ThreadItem::Comment(_, comment) => {
                        writeln!(out, "\n### {}\n\n{}", comment_heading(comment), comment.body.trim())?;
                        listing = false;
                    }
                    // A run of changes is one list, as History's lines are.
                    ThreadItem::Change(change) => {
                        if !std::mem::replace(&mut listing, true) {
                            writeln!(out)?;
                        }
                        let by = if change.by == Author::Agent { " (agent)" } else { "" };
                        writeln!(out, "- {} {}{by}", when(change.at), change.change.said())?;
                    }
                }
            }
        }
        let related = self.related(task.id);
        let elsewhere = self.repo_related(task.id);
        if !related.is_empty() || !elsewhere.is_empty() {
            writeln!(out, "\n## Related\n")?;
            for other in related {
                writeln!(out, "- {}", self.line_of(other))?;
            }
            for (repo, other) in &elsewhere {
                writeln!(out, "- {repo}{}", line(other))?;
            }
        }
        self.write_blocks(out, task)?;
        if !task.history.is_empty() {
            let skipped = task.history.len().saturating_sub(HISTORY_LIMIT);
            let heading = if skipped > 0 {
                format!("History (latest {HISTORY_LIMIT} of {})", task.history.len())
            } else {
                "History".to_string()
            };
            writeln!(out, "\n## {heading}\n")?;
            for change in &task.history[skipped..] {
                let by = if change.by == Author::Agent { " (agent)" } else { "" };
                writeln!(out, "- {} {} -> {}{by}", when(change.at), change.from.as_str(), change.to.as_str())?;
            }
        }
        Ok(())
    }
}
