//! Which agent session started which task, so that the hooks ask for a task of the session that is working, not any
//! task that happens to be in Doing (another session's, or the user's own).
//!
//! The hooks' input carries `session_id` ([Claude Code hooks](https://code.claude.com/docs/en/hooks), common input
//! fields; [Codex hooks](https://developers.openai.com/codex/hooks) say a subagent's hooks report the parent's
//! `session_id`, and Claude Code's `SubagentStop` says its `transcript_path` is the main session's). The `PreToolUse`
//! hook sees the Bash command `kb start ID` or `kb add --start TITLE` before it runs and records it here, in the
//! state folder (`$KANBRAIN_STATE_DIR`, see [`crate::profile::app_folder`]) and never in the brain, which only `kb`
//! writes. A file a session, a line a claim: `DIR TAB ID` for `kb start ID`, `DIR TAB new TAB SECONDS` for a task
//! `add --start` is about to make, whose id isn't known yet; it is matched later with the agent-started tasks in Doing
//! whose start is not before it.
//!
//! Without a session id, or a state folder, every task in Doing counts, as before: the refusal is lost, never a tool
//! call.

use super::shell::Claim;
use crate::model::{Author, Status, Task};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// The folder, inside the state folder, that holds a file for each session.
const FOLDER: &str = "sessions";
/// How long a session's file is kept after it was last written.
const KEEP: Duration = Duration::from_hours(30 * 24);

/// The session id as a file name: letters, digits, `-` and `_`, the rest `_`, at most 100 characters.
fn file_name(session: &str) -> String {
    session
        .chars()
        .take(100)
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' })
        .collect()
}

/// `dir` as the claims name it.
fn key(dir: &Path) -> String {
    dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf()).display().to_string()
}

/// Records that `session` started the task `claim` names in the brain `dir`, at `now` (seconds since 1970). Best
/// effort: a state folder that can't be written only loses the claim.
pub fn record(state: &Path, session: &str, dir: &Path, claim: Claim, now: i64) {
    let folder = state.join(FOLDER);
    if fs::create_dir_all(&folder).is_err() {
        return;
    }
    prune(&folder);
    let line = match claim {
        Claim::Id(id) => format!("{}\t{id}\n", key(dir)),
        Claim::New => format!("{}\tnew\t{now}\n", key(dir)),
    };
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(folder.join(file_name(session))) {
        let _ = file.write_all(line.as_bytes());
    }
}

/// Takes out the files nobody wrote in [`KEEP`].
fn prune(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        if entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| expired(t, SystemTime::now())) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Whether a file last written at `written` is past [`KEEP`] at `now` (exactly [`KEEP`] old is not).
fn expired(written: SystemTime, now: SystemTime) -> bool {
    now.duration_since(written).is_ok_and(|age| age > KEEP)
}

/// Whether `session` has a task of the brain `dir` in Doing: one it started, by `kb start ID` or `add --start`.
/// With no session or state folder, whether any task is in Doing.
pub fn has_doing(state: Option<&Path>, session: Option<&str>, dir: &Path, tasks: &[Task]) -> bool {
    !doing(state, session, dir, tasks).is_empty()
}

/// The tasks in Doing that count for `session` (see [`has_doing`]), by id.
pub fn doing<'a>(state: Option<&Path>, session: Option<&str>, dir: &Path, tasks: &'a [Task]) -> Vec<&'a Task> {
    let in_doing = tasks.iter().filter(|t| t.is_task() && t.status == Status::Doing);
    let mut found: Vec<&Task> = match (state, session) {
        (Some(state), Some(session)) => {
            let claimed = lines(state, session, dir);
            in_doing
                .filter(|task| {
                    claimed.iter().any(|&(claim, at)| match claim {
                        Claim::Id(id) => task.id == id,
                        Claim::New => pending(task, at),
                    })
                })
                .collect()
        }
        _ => in_doing.collect(),
    };
    // The files are read in the order the file system lists them.
    found.sort_by_key(|task| task.id);
    found
}

/// Whether `task` was started by an agent at or after `since`, the time of a pending `add --start`.
fn pending(task: &Task, since: i64) -> bool {
    task.history.last().is_some_and(|c| c.to == Status::Doing && c.by == Author::Agent && c.at.as_second() >= since)
}

/// What the file of `session` holds for `dir`: each claim, with the time of a new task's.
fn lines(state: &Path, session: &str, dir: &Path) -> Vec<(Claim, i64)> {
    let Ok(text) = fs::read_to_string(state.join(FOLDER).join(file_name(session))) else { return Vec::new() };
    let key = key(dir);
    text.lines()
        .filter_map(|line| {
            let mut parts = line.rsplitn(3, '\t');
            let last = parts.next()?;
            let middle = parts.next();
            match (middle, parts.next()) {
                // `DIR TAB new TAB SECONDS`
                (Some("new"), Some(path)) => (path == key).then(|| last.parse().ok().map(|t| (Claim::New, t)))?,
                // `DIR TAB ID`
                (Some(path), None) => (path == key).then(|| last.parse().ok().map(|id| (Claim::Id(id), 0)))?,
                _ => None,
            }
        })
        .collect()
}

/// Says the prompt `prompt` of `session` was answered by a hook, and whether that was the first: two hooks that run
/// for it (the project's and the user's) say it once. Without a state folder, always the first.
pub fn first_for_prompt(state: Option<&Path>, session: &str, prompt: &str) -> bool {
    let Some(state) = state else { return true };
    let folder = state.join(FOLDER);
    if fs::create_dir_all(&folder).is_err() {
        return true;
    }
    let base = file_name(session);
    let marker: PathBuf = folder.join(format!("{base}.p-{}", file_name(prompt)));
    // Created or not is the answer, decided by the file system when two hooks race.
    let created = fs::OpenOptions::new().write(true).create_new(true).open(&marker).is_ok();
    if created {
        // The earlier prompts' markers of this session aren't needed.
        let prefix = format!("{base}.p-");
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(&prefix) && entry.path() != marker {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    created || !marker.exists()
}

#[cfg(test)]
#[path = "../../tests/cli/session.rs"]
mod tests;
