//! `kb hook prompt|stop|edit|tool`: what Claude Code's hooks run so that an agent describes the project (and,
//! with several repositories, this one's role) before anything else, and keeps to `kb` for the brain's files.
//! Asked to in the section and in `context`, agents still skipped describing it on their first turn; these have
//! Claude Code remind them:
//!
//! - `prompt` (`UserPromptSubmit`): while something is missing, every prompt arrives with the request
//!   to write it first;
//! - `stop` (`Stop`): an agent ending its turn with it still missing is reminded to write it, as context
//!   Claude Code adds rather than a block (the turn ends all the same). Only once a turn (`stop_hook_active`).
//!
//! `stop` also catches the board falling behind: a task an agent started and hasn't commented on since
//! gets a reminder to say where it stands, as the section asks, so the person watching sees it.
//!
//! Once the project is described and the tasks the agent started commented on, they print nothing, so they cost
//! nothing.
//!
//! `tool` (`PreToolUse`, on every tool) tells an agent of the user's comment on a task it's working on, made since it
//! last commented there, until it does: a person who changed the task, or asks for something else, is heard before
//! the agent's next step rather than at the end of its turn.
//!
//! `edit` (`PreToolUse`, on the tools that write files) refuses instead: an agent about to write a brain's file is
//! sent to `kb`; one about to change any other file of the project with no task of its session in doing is denied,
//! with the `kb` command that ends it. `tool` denies the same for a Bash `git commit` or `git push` and the like, and
//! for a shell write (`sed -i`, `>`, `>>`, `tee`), reading the line in order ([`shell`]): one that starts a task first
//! (`kb start 7 && git commit`) goes through. Which tasks are the session's is [`session`]'s. `prompt` carries one line
//! with the session's tasks in doing on each prompt. A task started and never commented on holds a `Stop` once
//! (`stop_hook_active`, see [Claude Code hooks](https://code.claude.com/docs/en/hooks)). The
//! section tells it so, yet an agent seeing markdown files may edit them: that skips the brain's
//! lock (the board and other agents write there too), the numbering of new entries and the format `kb` keeps.

use super::session;
use super::shell::{self, Item};
use crate::enums::named_enum;
use crate::model::{Author, Status, Task};
use crate::projects::{self, ProjectInfo};
use crate::store::{self, Store};
use serde_json::{Value, json};
use std::fs;
use std::path::{Component, Path, PathBuf};

named_enum! {
    /// Which hook is asking, as `kb hook NAME` names it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HookEvent {
        /// `UserPromptSubmit`: a prompt is about to reach the agent.
        Prompt => "prompt",
        /// `Stop`: the agent is about to end its turn.
        Stop => "stop",
        /// `PreToolUse`: the agent is about to write a file.
        Edit => "edit",
        /// `PreToolUse`, on every tool: the agent is about to use one.
        Tool => "tool",
    }
}

/// Which agent's hooks call `kb hook`: the JSON it sends and the answers it takes differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    /// Claude Code, whose hooks run `kb hook EVENT`.
    Claude,
    /// Codex, whose hooks run `kb hook EVENT --codex`: see [Codex hooks](https://developers.openai.com/codex/hooks).
    /// Its `PreToolUse` input for a file write is `apply_patch`'s (`tool_input.command` is the patch), and its `Stop`
    /// takes context only as `decision: "block"` (plain text there is invalid), which continues the turn once.
    Codex,
}

/// What to print for `event`, given the JSON `agent` sent (`input`) and the central brain: `None` when there's
/// nothing to remind or refuse, as for `prompt` and `stop` outside a project. Malformed input reads as empty, so a
/// hook never breaks a session: `prompt`, `stop` and `tool` fall back to the folder it runs in, `here`, and let the
/// turn or the tool call go on; `edit`, with no path, refuses nothing.
pub fn respond_to(agent: Agent, event: HookEvent, input: &str, central: &Path, here: &Path) -> Option<String> {
    respond_with(agent, event, input, central, here, crate::profile::app_folder().as_deref())
}

/// [`respond_to`] with the state folder (see [`session`]) given: where the sessions' claims on tasks are kept, none
/// when there is no folder to keep them in.
pub fn respond_with(
    agent: Agent,
    event: HookEvent,
    input: &str,
    central: &Path,
    here: &Path,
    state: Option<&Path>,
) -> Option<String> {
    let input: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let cwd = input["cwd"].as_str().map_or_else(|| here.to_path_buf(), PathBuf::from);
    // A subagent's hooks carry its parent's: the task the parent started is the subagent's too.
    let session = input["session_id"].as_str().filter(|id| !id.is_empty());
    let who = Who { state, session };
    // Before the copy check: a person's commands are refused wherever the agent runs them.
    if event == HookEvent::Tool
        && let Some(refused) = refuse_manual_command(&input)
    {
        return Some(refused);
    }
    // In an unregistered copy of a brain, `kb` writes nothing (see `Command::run`): reminding of what can't be
    // answered there would only loop.
    let in_copy = || store::find_project(&cwd).is_some_and(|dir| projects::unregistered_copy(&dir, central).is_some());
    if event != HookEvent::Edit && in_copy() {
        return None;
    }
    match (event, agent) {
        (HookEvent::Edit, Agent::Claude) => {
            let path =
                input["tool_input"]["file_path"].as_str().or_else(|| input["tool_input"]["notebook_path"].as_str())?;
            let file = written(path, &cwd);
            refuse_brain_write(&file, central).or_else(|| deny_without_task(&[file], &cwd, in_copy(), &who))
        }
        (HookEvent::Edit, Agent::Codex) => {
            let files: Vec<PathBuf> =
                patched_files(input["tool_input"]["command"].as_str()?).map(|file| written(file, &cwd)).collect();
            let refused = files.iter().find_map(|file| refuse_brain_write(file, central));
            refused.or_else(|| deny_without_task(&files, &cwd, in_copy(), &who))
        }
        (HookEvent::Tool, _) => gate_bash(&input, &cwd, &who).or_else(|| tell_of_comments(&cwd)),
        (HookEvent::Prompt | HookEvent::Stop, _) => remind(event, agent, &input, &cwd, central, &who),
    }
}

/// `tool`'s answer to the Bash tool about to run a command only a person runs: `kb user delete`, `kb user rename`,
/// `kb profile NAME`, `kb deinit` or `kb project rename|move|remove`. Those that ask for the name refuse without a
/// terminal anyway; this is the refusal, before any of them runs.
fn refuse_manual_command(input: &Value) -> Option<String> {
    if input["tool_name"].as_str() != Some("Bash") {
        return None;
    }
    let manual = manual_command(input["tool_input"]["command"].as_str()?)?;
    Some(deny(&if manual == "done --no-evidence" {
        "kanbrain: `kb done --no-evidence` is for the user: an agent comments its `Done:`, `Checked:` and `Not \
         checked:` on the task, then runs `kb done ID`. What it couldn't check isn't done: `kb ask ID TEXT` the \
         user to check it."
            .to_string()
    } else {
        format!(
            "kanbrain: `kb {manual}` changes who the board's users are, which projects exist or how agents are \
             set up, and is for the user to run, at a terminal. Never run it; ask the user to run it themselves."
        )
    }))
}

/// The `kb` command in `shell`, a Bash command line, that only a person runs, as `user delete`, `user rename`,
/// `profile NAME`, `deinit`, `init --user`, `done ... --no-evidence` or `project rename|move|remove`; `None` for any
/// other line. Looks at each command of the line ([`shell::commands`]: split at the operators, a here-document's body
/// left out) that starts with `kb` (or `kanbrain`), after environment assignments and `sudo`-like wrappers, and in what
/// a shell is told to run with `-c`. `--project NAME` and `--json` may stand anywhere.
fn manual_command(shell: &str) -> Option<&'static str> {
    for command in shell::commands(shell) {
        let Some((name, args)) = command.program() else { continue };
        if shell::SHELLS.contains(&name) {
            // What follows the shell's name is read as a command line of its own: its flags (`-c`) are skipped there.
            let inner: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
            if let Some(found) = manual_command(&inner.join(" ")) {
                return Some(found);
            }
        } else if shell::is_kb(name) {
            let mut kept = Vec::new();
            let mut rest = args.iter();
            while let Some(word) = rest.next() {
                match word.as_str() {
                    "--project" => drop(rest.next()),
                    "--json" => {}
                    other => kept.push(other),
                }
            }
            return match kept.as_slice() {
                ["user", "delete", ..] => Some("user delete"),
                ["user", "rename", ..] => Some("user rename"),
                ["profile", _, ..] => Some("profile NAME"),
                ["deinit", ..] => Some("deinit"),
                ["init", rest @ ..] if rest.contains(&"--user") => Some("init --user"),
                ["done", rest @ ..] if rest.contains(&"--no-evidence") => Some("done --no-evidence"),
                ["project", "rename", ..] => Some("project rename"),
                ["project", "move", ..] => Some("project move"),
                ["project", "remove", ..] => Some("project remove"),
                _ => continue,
            };
        }
    }
    None
}

/// What a denied `PreToolUse` says, for Claude Code and Codex alike: see
/// [Claude Code hooks](https://code.claude.com/docs/en/hooks) (`permissionDecision: "deny"`) and
/// [Codex hooks](https://developers.openai.com/codex/hooks).
fn deny(reason: &str) -> String {
    json!({ "hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": reason,
    } })
    .to_string()
}

/// Who asks: the session (`session_id` of the hook's input) and where the sessions' claims are kept.
struct Who<'a> {
    /// The state folder, if there is one.
    state: Option<&'a Path>,
    /// The session's id, if the input has one.
    session: Option<&'a str>,
}

/// What an agent is told when it changes the repository with no task of its session in doing: one `kb` command ends
/// the refusal.
const NO_TASK: &str = "kanbrain: no task of this session is in Doing, so the board shows nothing of this work. Run \
    `kb add --start TITLE` (or `kb start ID` for an existing task, also one already in Doing that you continue), \
    then repeat this; `kb` commands are never refused, except the user's own.";

/// Whether the project at `dir` has a task in doing for the session: one it started (see [`session`]), or, without a
/// session to tell by, any. A brain that can't be read counts as having one, so it only loses the refusal, never the
/// tool call.
fn has_task_in_doing(dir: &Path, who: &Who) -> bool {
    Store::at(dir)
        .and_then(|s| s.load_entries())
        .map_or(true, |(tasks, _)| session::has_doing(who.state, who.session, dir, &tasks))
}

/// `edit`'s refusal of an agent about to change one of `files` in the project it works in while no task of its session
/// is in doing (always, not once: the board has to show the work). A file outside the project is the agent's own
/// business, and there's no refusal in an unregistered copy of a brain (`in_copy`: `kb` writes nothing there) or
/// outside a project.
fn deny_without_task(files: &[PathBuf], cwd: &Path, in_copy: bool, who: &Who) -> Option<String> {
    if in_copy || files.is_empty() {
        return None;
    }
    let dir = store::find_project(cwd)?;
    let root = dir.parent()?;
    if !files.iter().any(|f| f.starts_with(root)) || has_task_in_doing(&dir, who) {
        return None;
    }
    Some(deny(NO_TASK))
}

/// `tool`'s answer to the Bash tool about to run a command line: records the tasks it starts for the session, and
/// refuses it, with no task of the session in doing, when it commits, pushes or otherwise rewrites history, or writes
/// a file of the project through the shell (`sed -i`, `>`, `>>`, `tee`), unless a `kb start` or `kb add --start`
/// comes before that in the line itself (`kb start 7 && git commit`: the hook reads the line before any of it runs).
/// Other commands, `kb` ones included, are never refused, so the agent can always recover.
fn gate_bash(input: &Value, cwd: &Path, who: &Who) -> Option<String> {
    if input["tool_name"].as_str() != Some("Bash") {
        return None;
    }
    let items = shell::items(input["tool_input"]["command"].as_str()?);
    let dir = store::find_project(cwd)?;
    let root = dir.parent()?;
    let mut started = false;
    let mut task = None;
    for item in &items {
        let changes = match item {
            Item::Start(claim) => {
                if let (Some(state), Some(session)) = (who.state, who.session) {
                    session::record(state, session, &dir, *claim, jiff::Timestamp::now().as_second());
                }
                started = true;
                false
            }
            Item::Git => true,
            Item::Write(path) => writes_project_file(&written(path, cwd), root),
        };
        if changes && !started && !*task.get_or_insert_with(|| has_task_in_doing(&dir, who)) {
            return Some(deny(NO_TASK));
        }
    }
    None
}

/// Whether writing `file` changes the project at `root`: it's inside it, and not what a build or Git keeps there.
fn writes_project_file(file: &Path, root: &Path) -> bool {
    file.strip_prefix(root).is_ok_and(|rel| {
        !rel.starts_with("target")
            && !rel.starts_with("node_modules")
            && !rel.starts_with(".git")
            && !rel.as_os_str().is_empty()
    })
}

/// The files an `apply_patch` patch writes, from its `*** Add File:`, `*** Update File:`, `*** Delete File:` and
/// `*** Move to:` lines. Those headers are `apply_patch`'s own format, which
/// [Codex hooks](https://developers.openai.com/codex/hooks) doesn't describe: it says only that `tool_input.command`
/// holds the patch.
fn patched_files(patch: &str) -> impl Iterator<Item = &str> {
    const HEADERS: [&str; 4] = ["*** Add File: ", "*** Update File: ", "*** Delete File: ", "*** Move to: "];
    patch.lines().filter_map(|line| HEADERS.iter().find_map(|h| line.strip_prefix(h))).map(str::trim)
}

/// `edit`'s answer to an agent about to write `file`: refused, and sent to `kb`, when it's in a brain's folder.
fn refuse_brain_write(file: &Path, central: &Path) -> Option<String> {
    in_brain(file, central).then(|| {
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": "kanbrain: a brain's files are written only through `kb`, which takes \
                    the brain's lock (the board and other agents write there too), numbers new entries and keeps \
                    their format. Make this change with `kb` (`kb --help` lists the commands); if none makes it, \
                    tell the user what to change instead of editing the file.",
            },
        })
        .to_string()
    })
}

/// Whether `file` is one of a brain's: anything in a project's `.brain/`, or what kanbrain keeps in the central
/// brain ([`central_owned`]). The central brain may be a notes vault, or hold repositories: its other files are the
/// agent's to write. A link to either counts, through the nearest of `file`'s folders that exists (a file being
/// created doesn't yet).
fn in_brain(file: &Path, central: &Path) -> bool {
    let canonical = central.canonicalize().ok();
    let centrals = [Some(central), canonical.as_deref()];
    let owned = |path: &Path| {
        path.ancestors().any(|dir| dir.file_name().is_some_and(|name| name == store::PROJECT_DIR))
            || centrals.into_iter().flatten().any(|c| path.strip_prefix(c).is_ok_and(|rel| central_owned(c, rel)))
    };
    owned(file) || real_path(file).is_some_and(|real| owned(&real))
}

/// Whether `rel`, a path inside the central brain `central`, is kanbrain's: `tags.md`, `projects.md`, `last-id`,
/// `format`, `settings`, an entry, or anything in the project cards' or reports' folders. An entry is a file at the top named as
/// one (`0007-title.md`), or one `Store::load_entries` reads as an entry or reports broken: the vault's other notes,
/// there too, aren't.
fn central_owned(central: &Path, rel: &Path) -> bool {
    let mut parts = rel.components();
    let Some(first) = parts.next().map(Component::as_os_str) else { return false };
    if parts.next().is_some() {
        return first == projects::CARDS_DIR || first == store::REPORTS_DIR;
    }
    let kanbrains = [
        store::TAGS_FILE,
        projects::REGISTRY_FILE,
        store::LAST_ID_FILE,
        crate::migrate::FORMAT_FILE,
        store::SETTINGS_FILE,
    ];
    let name = first.to_string_lossy();
    if kanbrains.contains(&&*name) {
        return true;
    }
    if !name.ends_with(".md") {
        return false;
    }
    if store::entry_named(&name) {
        return true;
    }
    let path = central.join(rel);
    // As `Store::load_entries` reads it and `kb` reports it (`say_skipped`): an entry, or a broken one, unreadable
    // included.
    let entry = |text: String| !matches!(Task::parse(&text), Err(crate::model::ParseError::MissingId));
    // Only a file is read: a pipe, or a link to a device, would hold the hook.
    fs::metadata(&path).ok().filter(fs::Metadata::is_file).is_some_and(|_| store::read_text(&path).map_or(true, entry))
}

/// The file an edit of `path` writes, as Claude Code finds it: `~` is the home folder, a relative path is in the
/// session's folder `cwd` (Claude Code gives it absolute), and `..` is resolved as text ([`lexical`]).
fn written(path: &str, cwd: &Path) -> PathBuf {
    let home = |rest: &str| dirs::home_dir().map(|home| home.join(rest));
    let path = match path.strip_prefix("~/").or_else(|| (path == "~").then_some("")) {
        Some(rest) => home(rest).unwrap_or_else(|| cwd.join(path)),
        None => cwd.join(path),
    };
    lexical(&path)
}

/// `path` with its `..` resolved as text, as Claude Code resolves the path it writes: through the folder named, which
/// needn't exist, rather than where a link in it leads. (`components` already drops a `.` inside the path.)
fn lexical(path: &Path) -> PathBuf {
    let mut resolved = PathBuf::new();
    for part in path.components() {
        if part == Component::ParentDir {
            resolved.pop();
        } else {
            resolved.push(part);
        }
    }
    resolved
}

/// `file` with its links resolved: its nearest folder that exists, canonical, then the rest of the path.
fn real_path(file: &Path) -> Option<PathBuf> {
    file.ancestors().find_map(|dir| Some(dir.canonicalize().ok()?.join(file.strip_prefix(dir).ok()?)))
}

/// `prompt`'s and `stop`'s reminders, for the project the session runs in (`cwd`).
fn remind(event: HookEvent, agent: Agent, input: &Value, cwd: &Path, central: &Path, who: &Who) -> Option<String> {
    let dir = store::find_project(cwd)?;
    let project = projects::info(&dir, Some(central))?;
    let missing = missing(&project).join("; and ");
    if event == HookEvent::Prompt {
        let mut lines = Vec::new();
        if !missing.is_empty() {
            lines.push(format!(
                "kanbrain: this project isn't described yet. Before anything else in this turn, read the README \
                 and manifests and write {missing}. Then go on with the request."
            ));
        }
        lines.extend(state_line(&dir, who));
        // The project's hooks and the user's both run for a prompt: the second says nothing.
        let prompt = input["prompt_id"].as_str().or_else(|| input["turn_id"].as_str()).filter(|id| !id.is_empty());
        let repeated = match (who.session, prompt) {
            (Some(session), Some(prompt)) => !session::first_for_prompt(who.state, session, prompt),
            _ => false,
        };
        return (!lines.is_empty() && !repeated).then(|| lines.join("\n"));
    }
    if input["stop_hook_active"].as_bool() == Some(true) {
        return None;
    }
    let mut reminders = Vec::new();
    let mut blocking = false;
    if !missing.is_empty() {
        reminders.push(format!(
            "kanbrain: the project still isn't described. Before ending this turn, read the README and \
             manifests and write {missing}."
        ));
    }
    // A brain that can't be read only loses the reminder, never the turn.
    let tasks = Store::at(&dir).and_then(|s| s.load_entries()).map_or_default(|(tasks, _)| tasks);
    // Each one: with subagents, an agent may have several running.
    let uncommented: Vec<&Task> = tasks.iter().filter(|t| uncommented(t)).collect();
    blocking |= !uncommented.is_empty();
    reminders.extend(uncommented.into_iter().map(|task| {
        // Which session started it isn't known, so the agent of another, or one that crashed, is told
        // apart by the agent reading this: never told to finish a task it didn't start.
        format!(
            "kanbrain: #{0} {1} is in doing with no comment since an agent started it. If you started it, run \
             `kb comment {0} \"what changed, what's next\"` before ending this turn, or, if it's finished, comment \
             its `Done:`, `Checked:` and `Not checked:`, then `kb done {0}`; if you didn't start it, leave it alone \
             and end the turn (this stops you only once).",
            task.id, task.title
        )
    }));
    // As additional context rather than `decision: "block"`: the turn goes on all the same, but
    // Claude Code shows it as a reminder instead of a hook error.
    // Codex takes no context at `Stop`, only `decision: "block"`, whose reason it gives the agent to go on with.
    (!reminders.is_empty()).then(|| {
        let reminders = reminders.join("\n");
        match agent {
            // A task started and never commented on holds the turn once (`stop_hook_active` above ends the loop): see
            // [Claude Code hooks](https://code.claude.com/docs/en/hooks), `Stop` decision control.
            Agent::Claude if blocking => json!({ "decision": "block", "reason": reminders }),
            Agent::Claude => {
                json!({ "hookSpecificOutput": { "hookEventName": "Stop", "additionalContext": reminders } })
            }
            Agent::Codex => json!({ "decision": "block", "reason": reminders }),
        }
        .to_string()
    })
}

/// The one line each prompt carries about the board: the session's tasks in Doing (three at most), or that there is
/// none and how to start one, and what to run next. `None` if the brain can't be read.
fn state_line(dir: &Path, who: &Who) -> Option<String> {
    let (tasks, _) = Store::at(dir).and_then(|s| s.load_entries()).ok()?;
    let mine = session::doing(who.state, who.session, dir, &tasks);
    if mine.is_empty() {
        return Some(
            "kanbrain: no task in Doing: `kb add --start TITLE` (or `kb start ID`) before changing anything."
                .to_string(),
        );
    }
    let shown: Vec<String> =
        mine.iter().take(3).map(|t| format!("#{} {}", t.id, t.title.chars().take(60).collect::<String>())).collect();
    let more = if mine.len() > 3 { format!(" (+{} more)", mine.len() - 3) } else { String::new() };
    Some(format!(
        "kanbrain: in Doing: {}{more}. `kb comment ID TEXT` as you go; finished: comment Done:/Checked:/Not \
         checked:, then `kb done ID`.",
        shown.join("; ")
    ))
}

/// `tool`'s word to an agent about to use a tool: the user commented on a task an agent is working on since the agent
/// last did, or since it started it. Said before every tool call until the agent comments, as context and never a
/// block: a person who changed the task, or asks for something else, is heard mid-work rather than at the turn's end.
fn tell_of_comments(cwd: &Path) -> Option<String> {
    let dir = store::find_project(cwd)?;
    // A brain that can't be read only loses the word, never the tool call.
    let (tasks, _) = Store::at(&dir).and_then(|s| s.load_entries()).ok()?;
    let told: Vec<String> = tasks
        .iter()
        .filter(|task| unanswered(task))
        .map(|task| {
            // Which session started it isn't known, as for `stop`'s reminder.
            format!(
                "kanbrain: the user commented on #{0} {1}, which an agent is working on, after its last comment \
                 there. If it's yours, `kb show {0}` to read it, then `kb comment {0}` what you'll do about it, \
                 before going on; if it isn't, leave it alone.",
                task.id, task.title
            )
        })
        .collect();
    (!told.is_empty()).then(|| {
        json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "additionalContext": told.join("\n") } })
            .to_string()
    })
}

/// Whether `task` runs because an agent started it, and a person commented on it after the agent last did and since
/// it started it: what the user wrote before, the agent read when it did. After, by the comments' order rather than
/// their times, which are to the second, as an agent's and the user's often are.
fn unanswered(task: &Task) -> bool {
    let Some(started) = task.history.last().filter(|c| c.to == Status::Doing && c.by == Author::Agent) else {
        return false;
    };
    let mut after_agents = task.comments.iter().rev().take_while(|c| c.author != Author::Agent);
    task.is_running() && after_agents.any(|c| c.created >= started.at)
}

/// Whether `task` runs because an agent started it, and no agent has commented on it since. A task the
/// user started isn't the agent's to report on, and the user's comment doesn't say where the agent stands.
fn uncommented(task: &Task) -> bool {
    let Some(started) = task.history.last().filter(|c| c.to == Status::Doing && c.by == Author::Agent) else {
        return false;
    };
    task.is_running() && task.comments.iter().filter(|c| c.author == Author::Agent).all(|c| c.created < started.at)
}

/// What an agent still has to write about the project: its description and, in a project of several
/// repositories, this one's role.
fn missing(project: &ProjectInfo) -> Vec<&'static str> {
    let mut missing = Vec::new();
    if project.description.is_empty() {
        missing.push(concat!(
            "its description with `kb project describe -` (",
            crate::projects::description_scope!(),
            ")"
        ));
    }
    if !project.siblings.is_empty() && project.notes.is_empty() {
        missing.push("this repository's role with `kb project notes -` (what it owns, exposes and consumes)");
    }
    missing
}

#[cfg(test)]
#[path = "../../tests/cli/hook.rs"]
mod tests;
