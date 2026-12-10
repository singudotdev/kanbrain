//! `kb help agents [TOPIC]`: the rules for an agent that apply only now and then. The section `kb init` writes into
//! an agent's instructions file is read in every session, so it holds what applies every turn; the rest is here,
//! read when the work needs it, and `kb context` points to a topic when it applies.

use anyhow::{Result, bail};
use std::fmt::Write;

/// A topic: its name, a line saying what it is for, and its text.
struct Topic {
    /// What follows `kb help agents`.
    name: &'static str,
    /// A line for the list.
    about: &'static str,
    /// The rules.
    text: &'static str,
}

/// The topics, in the order they are listed.
const TOPICS: [Topic; 12] = [
    Topic {
        name: "workflow",
        about: "the cycle in detail, what the hooks refuse, how to write comments",
        text: "\
The cycle: `add --start TITLE` (or `start ID`) before changing anything, `comment ID TEXT` as you go, then `Done:`,
`Checked:` and `Not checked:` in one comment and `done ID`. `search WORDS` first, so you don't add what exists. Real
work gets `--body -`: **Goal** (what and why, a line or two) and **Done when** (what the user will check). Tag it
(`--tag`) like the board's other tasks (`kb help agents tags`). \"Todos\", a plan or what's pending, in any language, are
tasks, one `add` each; your own to-do list isn't on the board, so keep it for steps within the task. Several of your
tasks can run at once. A turn that changed the repository ends with that change on a task you started, commented, and
`done` if finished.

What the hooks do: a change to a file of the project, a `git` command that rewrites history, or a shell write
(`sed -i`, `>`, `>>`, `tee`) is refused while no task started by this session (`add --start`, or `start ID`, which
also takes one already in Doing that you continue) is in Doing: run one of those, then repeat it, or start the task
in the same line (`kb start 7 && git commit`). A turn you end while a task you started has no comment is held once:
`comment ID TEXT`. `kb done`, run by an agent, is refused until a comment since the task was started has `Done:`,
`Checked:` and `Not checked:` (`--no-evidence` is the user's). Each prompt carries one line with your tasks in Doing.
`kb` commands are never refused, except the ones only the user runs: `kb user delete|rename`, `kb profile NAME`,
`kb init --user`, `kb deinit`, `kb project rename|move|remove` and `done --no-evidence`; ask the user to run one, at
a terminal.

Stopping before a task is finished: `comment`, then `park ID`. Never park, finish or move a task you didn't start (the
user's, another session's, one assigned to a person). `comment ID --as NAME TEXT` relays what a named person said.
Anything you name in a comment or body that has a URL goes with its markdown link, `[title](URL)`, not the bare URL.
An entry is named plainly, `#12`, or `REPO#12` in another repository of the project, several apart (`#1, #2 and web#3`),
never joined by `/`: the board makes each a link.

In a copy of the brain (a worktree, a synced folder) `kb` refuses to write: run it from the registered folder.
`--project NAME`, anywhere on a command, runs it on another repository of the project (or `central`).",
    },
    Topic {
        name: "subagents",
        about: "splitting work between subagents",
        text: "\
Splitting work between subagents: give each part that changes the repository its own task, and run the board
yourself: `add --start` it before launching the subagent, then `comment` its result and `done` it. Subagents
only do the work; lookups and research get no task, and what they change counts under your task (the hooks see
your session). `kb` commands can run in parallel.

A subagent reports only when it has finished: its work delivered as the project's own rules say, and what it
checked, with the result. Until then it hasn't finished, and neither has the task: don't `done` it on a promise. Comment the result as
`Done:` what changed, `Checked:` what ran and what it showed, `Not checked:` what's left, and only then `done`.",
    },
    Topic {
        name: "notes",
        about: "when to write a note, and reviewing the old ones",
        text: "\
Notes: what you learned that neither the code nor the task says and the next session would otherwise rediscover
(a cause you traced, a constraint, a trap, how something really behaves). Before you finish a task, if you
learned one: `add --note --link ID --body - TITLE`, what it is and how you know. A problem someone has to fix is
a task instead, in the repository that has to change.

A note `context` marks `not reviewed since DATE`: `review ID` if it still holds, `retire ID WHY` if it no longer
does (`add --note --replaces ID` for its replacement).",
    },
    Topic {
        name: "decisions",
        about: "choosing between approaches, and looking for earlier work",
        text: "\
Choosing between approaches within your task: `search` for earlier decisions (only accepted ones are in force),
then `add --decision --link ID --body - TITLE` with Context / Decision / Consequences on stdin.

A choice you shouldn't make alone and weren't asked to (architecture, a dependency, storage, a public interface):
`propose ID --body - TITLE`, Context / Options / Recommendation on stdin; it parks the task until the user
accepts or rejects it (see `kb help agents waiting`). A proposed decision isn't in force until then. `accept` / `reject` a decision only when the user tells
you to.

Before an `add`, `search WORDS --since 30d` (or `--status todo`, or `#tag`) finds recent or related work,
archived included, so you don't duplicate it.",
    },
    Topic {
        name: "tags",
        about: "tagging what you add, like the board does",
        text: "\
Tag what you add: `--tag TAG` on `add` and `propose`, `tag ID +TAG|-TAG` later. Reuse the tags the board already
has (the `#tags` in `context`, `search #TAG`, `list --tag TAG`) rather than making a near-duplicate. Where the
board's tasks are tagged by kind of work (a feature, a bug, docs...), tag yours by its kind too, and by area where
they are. Where this repository's agent file says how to tag, follow it. `tag OLD NEW` renames a tag in every
entry: only when asked. `report --group tag` adds up the time tracked per tag.",
    },
    Topic {
        name: "documentation",
        about: "basing what you write on official documentation",
        text: "\
Always base what you do and write on official documentation: that of the language, library, tool or API, at the
version this repository pins (its manifest or lockfile), never on memory or posts elsewhere. Whatever you write
that rests on it (a description, decision, note or comment) links the page it rests on with a markdown link,
`[serde: field attributes](URL)`, not a bare URL, so the user opens it from the board and checks where it comes
from. With no official documentation for it, say so.

This rule is in the section `kb init` writes only where the brain's settings turn it on: `kb docs-links on`.",
    },
    Topic {
        name: "project",
        about: "describing the application, and work across repositories",
        text: "\
`## Project` in `context` is the application's shared context. If it isn't described, or you're asked to set up
or load the brain, describe it first, from the README and manifests: `project describe -` (what the app is, its
services and how they connect, conventions they share: the big picture, in at most five lines, without tables,
columns, function signatures, files or dependencies, which the code already says). Rewrite it when the big
picture changes (a service added, another storage), not after every change. With several repositories, this
one's role too: `project notes -`.

How to build, test and run this repository, and its code style, go in this repository's agent file (CLAUDE.md or
AGENTS.md), outside kanbrain's section: add them as you learn them. When the user corrects how to work, write it
there or as a note, not only in the chat.

`--project NAME`, anywhere on the line, runs a command on another repository's brain of the project (or
`central`). Work another repository needs is a task there, linked with `link ID NAME#ID`.",
    },
    Topic {
        name: "waiting",
        about: "waiting for the user's answer or for something outside the board",
        text: "\
After `ask` or `propose`, unless the user said they're away: if your tool can run a command in the background and
wake you when it exits, run `kb wait ID` (the task) that way and end your turn. It prints the answer, or that
there's none yet (then stop, don't wait again). Otherwise go on with other work or stop; answers come first in
`context`, under Answered: `show ID`, then pick the task up. If the user answers in the chat instead, `start` the
task (that ends the wait).

Waiting on something outside the board (a build, a release, a review): `comment` what you wait for and `await ID URL` the page. The
next session's `context` reminds you to check it; once it's done, `done ID`. `await ID --clear` forgets it.

How a failure there is handled is the project's own rule: read the board's notes and the project's agent file.",
    },
    Topic {
        name: "dependencies",
        about: "tasks that wait for other tasks",
        text: "\
`block ID BY…` makes a task wait until the entries BY (ids here, or `REPO#ID` in another repository of the
project) are done; `context` lists it apart as not ready while it waits. `unblock ID BY…` frees it.
`link ID OTHER…` only relates entries, with no waiting.",
    },
    Topic {
        name: "archive",
        about: "archived tasks, and what hides them",
        text: "\
An archived task is a done one that `list`, `context` and the board leave out; `search` and `show` still find it.
When `list` shows nothing but you expect something, `list --archived`. `archive ID…` archives done tasks by hand,
`unarchive ID…` takes it back; `archive --after AGE|off` sets the brain's automatic archiving, and `archive`
alone says what it is.",
    },
    Topic {
        name: "attachments",
        about: "linking images, documents and URLs from an entry",
        text: "\
`attach ID FILE|URL` puts a markdown link in the entry's description (`--comment`: in a new comment) and prints it:
a file of the repository is linked where it is, by its path from the repository root; any other file is imported,
copied into the brain's `assets/` (`--import` or `--reference` to choose), `-` imports stdin (`--name shot.png`).
A URL is linked as it is. Embed the printed link in your own text instead of pasting a path. Files over the
brain's `kb import-limit` (50MB) are refused: reference them.",
    },
    Topic {
        name: "people",
        about: "tasks assigned to people, and what they said",
        text: "\
A task assigned to a person is theirs: don't start, move or park it unless asked (commenting is fine).
`assign ID NAME…` and `unassign ID NAME…` only when asked. `comment ID --as NAME TEXT` relays what a named person
said in the chat. A name given to `--as` or `assign` becomes a user of this project (`kb user` lists them,
`kb user add NAME` makes one; the same name can be a user of other projects: `--project NAME` reaches theirs).
Never run `kb user delete NAME`, `kb user rename OLD NEW` or `kb profile NAME`: they change who someone is, run only
with a terminal and the name typed to confirm, and are the user's to run; if one is needed, ask the user to run it.",
    },
];

/// What `kb help agents [TOPIC]` prints: the topic's text, or with none, the topics. An unknown one is an error that
/// lists them.
pub fn help(topic: Option<&str>) -> Result<String> {
    let Some(asked) = topic else { return Ok(topics()) };
    match TOPICS.iter().find(|t| t.name == asked) {
        Some(topic) => Ok(format!("{}\n", topic.text)),
        None => bail!("unknown topic `{asked}`\n\n{}", topics()),
    }
}

/// The topics, a line each, with how to read one.
fn topics() -> String {
    let mut out = String::from("kb help agents TOPIC, one of:\n");
    for topic in &TOPICS {
        crate::model::infallible(writeln!(out, "  {:<13} {}", topic.name, topic.about));
    }
    out
}

/// The topics' names, for the section that points to them.
#[cfg(test)]
pub(crate) fn names() -> Vec<&'static str> {
    TOPICS.iter().map(|t| t.name).collect()
}

/// The text of the topic `name`, for tests that check what the rules say.
#[cfg(test)]
pub(crate) fn text_of(name: &str) -> &'static str {
    TOPICS.iter().find(|t| t.name == name).expect("a topic of that name").text
}

#[cfg(test)]
#[path = "../../tests/cli/agents_help.rs"]
mod tests;
