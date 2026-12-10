# Project memory for coding agents

Coding agents forget everything between sessions. kanbrain gives them, and you, one place for what a project is
doing and why: **tasks** (what's being worked on), **decisions** (what was chosen and why) and **notes** (what was
learned), linked to each other, as markdown files next to the code.

## Set it up in a project

```sh
cd my-project
kb init        # creates .brain/ and tells the project's agents about it
```

`init` does three things:

1. **Creates `.brain/`**, the project's data folder. Every command run in the project (or any folder below it) now
   uses it. Commit it to share the project's memory, or add it to `.gitignore` to keep it local.
2. **Makes it a project:** registers the repository in the central brain, so the kanban app shows it among the others
   and filters by it, and creates the project's card. Its description, the application's shared context, is what
   `context` starts with, so an agent knows the project before exploring it. The agent writes it and keeps it up to
   date with `kb project describe`; until there is one, `context` asks for it (see
   [What goes where](#what-goes-where)).
3. **Tells the agents about it.** It writes a short "Project memory" section into the project's `CLAUDE.md` and
   `AGENTS.md`, whichever exist, or creates `CLAUDE.md` if there's neither. Agents read that file at the start of
   every session, so from the first one they know to run `kb context` and how to record their work.
   With nothing else in the repository, it's enough for an agent to work this way from its first session.
   The section sits between `<!-- kanbrain:start v0.9.5 -->` (the version of the `kb` that wrote it; one from before
   0.9.5 has none, and any of them is replaced) and `<!-- kanbrain:end -->`; the rest of the file
   isn't touched, and the section is written with the file's line endings (CRLF, as git checks it out on Windows,
   or LF). Running `init` again updates the section in place, and upgrading does it in every project: the
   installer and `kb update` run `kb init --all`.

   For Claude Code (when the section goes in `CLAUDE.md`), it also adds five hooks to
   `.claude/settings.local.json`, keeping whatever else is there:

   | hook | runs | does |
   | --- | --- | --- |
   | `SessionStart` | `kb context` | when a session starts or resumes, after `/clear` and after compaction, the agent gets the brain's state without spending a tool call, and keeps it deep into a long session |
   | `UserPromptSubmit` | `kb hook prompt` | every prompt arrives with one line: the session's tasks in Doing (three at most), or that there is none and `kb add --start TITLE` comes before changing anything, and the next command (`comment`, then `done`); while the project isn't described (or, with several repositories, this one's role isn't), also the request to write it before anything else. Silent where there is no brain, and said once per prompt when the project's hooks and the [user's](#kanbrain-for-every-repository) both run ([plain stdout is added as context](https://code.claude.com/docs/en/hooks#userpromptsubmit)) |
   | `Stop` | `kb hook stop` | an agent ending its turn with it still missing is reminded to write it, once a turn (a reminder, not a block: the turn ends all the same). A task an agent started and hasn't commented on since (a comment of yours doesn't count: it doesn't say where the agent stands) holds the turn once instead: `decision: "block"` with the exact `kb comment ID "..."` to run, and `stop_hook_active` ends the loop ([Claude Code: hooks](https://code.claude.com/docs/en/hooks)). Nothing is read from git, so a repository change with no task is caught by `PreToolUse`, not here |
   | `PreToolUse` (`Edit`, `Write`, `MultiEdit`, `NotebookEdit`) | `kb hook edit` | an agent about to write a brain's file (anything in a project's `.brain/`; in the central brain, its entries, `tags.md`, `projects.md`, `last-id`, `format`, and what is in `projects/` (cards, users lists) and `reports/`, not a notes vault's other notes nor a repository kept there) is refused and told to make the change with `kb`, which takes the brain's lock, numbers new entries and keeps the format; or, if no command makes it, to tell you what to change: a merge conflict in a committed `.brain/` is yours to resolve. An agent about to change any other file of the project with no task of **its session** in doing (see [Tasks belong to a session](#tasks-belong-to-a-session)) is denied, every time, with the command that ends it (`kb add --start TITLE` or `kb start ID`); files outside the project, an unregistered copy and outside a project are left alone. A shell command's writes are `tool`'s |
   | `PreToolUse` (every tool) | `kb hook tool` | with each step (next to a tool's result) of an agent working on a task you commented on since its last comment there (from the app's **Save and tell**, or any comment), it's told to `kb show` the task and `kb comment` what it'll do about it, until it does. Context, never a block, except for a Bash command only you run (`kb user delete|rename`, `kb profile NAME`, `kb deinit`, `kb project rename|move|remove`), which it denies, telling the agent to ask you to run it at a terminal, `kb done --no-evidence` and `kb init --user`, which are yours too, and a Bash `git commit|push|merge|rebase|cherry-pick|am|revert`, or a write to a file of the project (`sed -i`, `>`, `>>`, `tee`: not `/dev/null`, not `2>&1`, nothing outside the project, `target/`, `node_modules/` or `.git/`), with no task of the session in doing, which it denies with `kb add --start TITLE` (every other command, `kb` ones always, goes through, so an agent can always recover; a line that starts the task before the change, `kb start 7 && git commit`, is allowed, as the hook reads the line in order); it also records which tasks the session starts; a few milliseconds, as it only reads the brain. A hook of these you take out comes back with the next session (`kb context` brings them up to date): `kb deinit` takes them all out |

   **Codex** gets the same hooks in `.codex/hooks.json` ([Codex: hooks](https://developers.openai.com/codex/hooks)),
   written only where the repository has a `.codex/` folder or `kb init --agent codex` asks for them, so repositories
   of Claude Code users alone get no file they don't use. Codex reads `AGENTS.md` natively ([Codex:
   AGENTS.md](https://developers.openai.com/codex/guides/agents-md)), where `init` writes the section if the file
   exists (with none, it creates `CLAUDE.md`: make `AGENTS.md` first for Codex to read it). **Codex runs a project's hooks
   only once you trust them**: open `/hooks` in Codex and trust them after `init`, and again after an update that
   changes them (trust is tied to a hook's hash); until then they don't run. They run `kb context` for
   `SessionStart` (`startup`, `resume`, `clear`, `compact`, `fork`: its plain output is added as context) and
   `kb hook prompt|stop|edit|tool --codex` for the others, with these differences from Claude Code's:

   | hook | in Codex |
   | --- | --- |
   | `Stop` | Codex takes no context at `Stop`, so every reminder is a `decision: "block"` whose reason Codex goes on with: the turn continues once (`stop_hook_active`) instead of ending with a note |
   | `PreToolUse` (`apply_patch`) | Codex writes files with `apply_patch`, whose patch is `tool_input.command`; a patch that adds, updates, deletes or moves a brain's file is denied (`permissionDecision: "deny"`). The patch's `*** Add File:`, `*** Update File:`, `*** Delete File:` and `*** Move to:` lines are `apply_patch`'s own format, which the hooks page doesn't describe. A shell command's writes aren't seen |
   | `UserPromptSubmit`, `PreToolUse` (every tool) | as for Claude Code |

   `kb init --all` and `kb update` refresh them where the repository has a `.codex/` folder; `kb context` doesn't, as
   a changed hook must be trusted again. `kb deinit` takes them out. Gemini CLI has no hooks written (its docs say it
   is being replaced by Antigravity CLI): it can read `AGENTS.md` if its `context.fileName` lists it.

   `kb context` brings the hooks up to date where kanbrain's are already there, so a release that adds one reaches
   every project with its next session; it never writes them where they aren't (`kb deinit` took them out, or the
   section went only in `AGENTS.md`).

   Leave kanbrain's hooks as `init` writes them. One that runs `kb` by a plain path instead is still kanbrain's: a
   path of letters (`é` too), digits and `_ . / : -`, or in `"…"` or `'…'` also spaces and `( )`, then exactly the
   hook's arguments, as `/opt/bin/kb hook tool`, `~/.local/bin/kb hook tool` or `'/Users/John Doe/bin/kb' hook tool`;
   or the exec form (`"command"` the path, `"args"` the arguments). On Windows, a `\` path goes in `'…'`, the only
   quotes bash (Git Bash, which runs a hook without `shell`) leaves every `\` in:
   `'C:\Users\John Doe\AppData\Local\Programs\kanbrain\kb.exe' hook tool`. PowerShell runs a quoted path only after
   `& `: with `"shell": "powershell"`, write `& 'C:\Users\John Doe\AppData\Local\Programs\kanbrain\kb.exe' hook tool`.
   Only bash expands a leading `~/`. Anything more (variables set before it, another command, a `$`, any other quote)
   and it's yours, even if it runs `kb hook tool`: a shell line can't be read for sure without running it, and a hook
   of yours is never taken out for looking like kanbrain's. When it does look like one (`kb`, by its path or not,
   followed by the hook's words anywhere in it, `env kb context` and `echo kb context` alike), `init` adds none
   beside it and says so, for you to replace it with the hook as written or, if it isn't kanbrain's, add kanbrain's
   beside it; `deinit` leaves it and says so, for you to remove it. A hook of yours in the same matcher group as
   kanbrain's (the same `hooks` list) stays there when `deinit` takes kanbrain's out. One that merely resembles a hook
   (`kb.sh hook tool`, `cat ~/notes/kb/context`) is left as it is, with kanbrain's added beside it.

   Agents skipped describing the project when only the section and `context` asked them to; with these, Claude
   Code reminds them on their first turn. Once it's described and the tasks the agent started commented on,
   `prompt` and `stop` print nothing and cost nothing. An explicit
   instruction from you still wins: told to use no tools, the agent says it couldn't describe the project and stops.

`kb deinit` undoes all three, except that `.brain/` is kept: see [Command line](cli.md#kb-deinit).

The section is the task loop and the limits, 24 lines (under 2 KB, about 500 tokens) read in every session. It
reads:

```markdown
## Project memory: kanbrain

Tasks, to-dos, decisions and notes live in `.brain/`, managed only with `kb`, kanbrain's CLI; never edit its files by
hand. The user follows the board live, and hooks refuse changes made with no task of yours in Doing.
Start of session: `kb context`, unless its output is already above (a session hook adds it).

Every piece of work that changes the repository, or that the user should see (questions and lookups need no task):
1. `add --start TITLE` (or `start ID`) before changing anything; "todos" or a plan are tasks, one `add` each. Your
   built-in to-do list isn't on the board: keep it for steps within the task.
2. `comment ID TEXT` when a step is done, a cause found, and before you stop; stopping early: `comment`, `park ID`.
3. `comment ID` with `Done:` what changed, `Checked:` what you ran and its result, `Not checked:` what's left; then
   `done ID`. What you couldn't check isn't done: `ask ID TEXT` the user to check it, saying how.

Limits:
- Never park, finish or move a task you didn't start (the user's, another session's, or assigned to a person:
  commenting is fine); `assign` only when asked. Never `kb user delete|rename`, `kb profile NAME`, `kb init --user`,
  `kb deinit`, `kb project rename|move|remove` or `done --no-evidence`: the user's own.
- A choice you shouldn't make alone (architecture, a dependency, storage, a public interface): `propose ID --body -
  TITLE`. Blocked on the user (a requirement, access, a choice that's theirs): `ask ID TEXT`, then
  `kb help agents waiting`; don't guess.
- Subagents only do the work and report once it's finished; you run the board and hold the task.

`kb help agents` has the rest (workflow, subagents, notes, decisions, tags, documentation, project, waiting,
dependencies, archive, attachments, people); `context` points to the one that applies.
```

What it leaves out is on demand: `kb help agents TOPIC` prints the rules for the cases that come up now and then (the
[table below](#where-an-agent-learns-each-step) says which topic holds what), and `kb context` points to a topic only
where it applies. Each agent gets the text its tool can follow: `AGENTS.md`'s, which Codex reads, is the same except
that where `CLAUDE.md`'s says "Your built-in to-do list", it says "A to-do list of your own", so it names nothing only
Claude Code has. The section is blunt on purpose: agents have habits of their own (Claude Code keeps a built-in to-do
list and works through a plan without a word to the board), and it has to win over them.

The start marker's version lets `kb context` say, in one line at its end, "Your instructions in CLAUDE.md are from
0.8.0 (kb is 0.9.5): run `kb update`." when the project's agent file has a section older than the `kb` running (or from
before the versions); with the current one, no section or no file, it says nothing. `kb update` and `kb init --all`
rewrite the section whenever its version differs.

In `AGENTS.md` the to-do sentence reads:

```markdown
A to-do
   list of your own isn't on the board: keep it for steps within the task.
```

One rule is yours to turn on: asking agents to base what they write on official documentation, with markdown links
to the pages. It isn't kanbrain's, so it isn't in every repository's section. `kb docs-links on` saves
`docs-links: on` in the brain's `settings` file (`kb docs-links off` takes it back, `kb docs-links` says which), and
`kb init --all` refreshes the sections, which then end with:

```markdown
- Always base what you do and write on official documentation: that of the language, library, tool or API, at the
  version this repository pins (its manifest or lockfile), never on memory or posts elsewhere. Whatever you write
  that rests on it (a description, decision, note or comment) links the page it rests on with a markdown link,
  `[serde: field attributes](URL)`, not a bare URL, so the user opens it from the board and checks where it comes
  from. With no official documentation for it, say so.
```

### Tasks belong to a session

The hooks' input carries the agent's `session_id` ([Claude Code: hooks](https://code.claude.com/docs/en/hooks), common
input fields; [Codex: hooks](https://learn.chatgpt.com/docs/hooks) says a subagent's hooks report the parent's
`session_id`, and Claude Code's `SubagentStop` says its `transcript_path` is the main session's, so a subagent works
on the parent's task). `kb hook tool` sees the Bash command `kb start ID` or `kb add --start TITLE` before it runs
and records, in the state folder (`$KANBRAIN_STATE_DIR`, else `$XDG_STATE_HOME/kanbrain-app/sessions/`) and never in
the brain, that the session started it; a task started with `add --start` is matched afterwards with the task an agent
started in Doing at or after that moment. The refusals ask for a task in Doing that **this session** started, not
yours, not another session's: `kb start ID` on a task already in Doing takes it for the session. With no session id
in the input, or no state folder, any task in Doing counts, as before. The records are deleted after 30 days.

### What the hooks enforce, and what they can't

Enforced: a file of the project written with the agent's file tools, a history-changing `git` command and a
shell write (`sed -i`, `>`, `>>`, `tee`) with no task of the session in Doing; `kb done` by an agent without a comment
that has `Done:`, `Checked:` and `Not checked:` (`kb` itself refuses it, whenever it detects an agent: `KANBRAIN_AUTHOR`
or the variables agents set), and `--no-evidence` by an agent; the commands only you run. Not enforced: what a shell
does beyond those lines (a script that writes files, `cp`, `mv`, `python -c`, a variable or substitution in a path),
and an agent that runs `kb` outside its hooks; hooks only run where they are installed (and, for Codex, trusted).

### kanbrain for every repository

`kb init --user` is opt-in, for you to run (agents are refused it); `kb update` and `kb init --all` never set it up, only keep it current once you have (below). It writes, in Claude Code's folder (`~/.claude`, or `$CLAUDE_CONFIG_DIR`: [settings](https://code.claude.com/docs/en/settings))
and in Codex's if it has one (`~/.codex`, or `$CODEX_HOME`: [AGENTS.md](https://learn.chatgpt.com/docs/agent-configuration/agents-md)):

- a short block (a heading and two lines) between `<!-- kanbrain-user:start -->` and `<!-- kanbrain-user:end -->` in `CLAUDE.md` (Codex:
  `AGENTS.md`): where the repository has a `.brain/`, run `kb context` and follow its section; elsewhere, ignore kanbrain;
- the workflow hooks (`UserPromptSubmit`, `Stop`, and the two `PreToolUse`) in `settings.json` (Codex: `hooks.json`,
  [Codex: hooks](https://learn.chatgpt.com/docs/hooks)), without `SessionStart`: they print and refuse nothing in a
  folder with no brain, and where the project has its own hooks too, both run and the prompt's line is said once.

Run again it changes nothing, and everything else in those files stays. `kb deinit --user` takes out exactly what it
wrote.

It is offered where you decide, never forced:

- `kb init NAME` and `kb update`, only when stdin and stdout are a terminal and you (not an agent) run them, once it
  isn't set up and you haven't said no, print what is written and where, and ask `[y/N]`. `y` or `yes` does what
  `kb init --user` does; anything else, Enter included, is a no, remembered in the app's state folder (the file
  `user-level-declined` in `kanbrain-app` there, shared with the app, never in a brain), so it is never asked again.
  `kb init --user` still sets it up any time. Pipes, CI, the installers, hooks and agents are never asked, and nothing
  is written for them: `install.sh` and `install.ps1` run `kb init --all`, which asks nothing.
- the app's Add project dialog has an unchecked box, "Also set up kanbrain for all my agents (user level)" (`ctrl+u`
  checks it), and its Update (`U`) asks once, in a small dialog with No and Set up, before it asks to update; both only
  while it isn't set up and you haven't said no (a No there is remembered the same way). The Commands palette (`?`)
  has "Set up agents at user level" and "Remove user-level setup" any time.
- once it is set up, `kb init --all`, so `kb update` and the app's Update, refresh the block and the hooks like each
  project's section (the same text and hooks, everything else in those files kept), and say nothing when they were
  current. Not set up, they touch nothing there. `kb deinit --user` (or the palette's removal) takes it out, remembers
  you don't want it, and nothing refreshes it afterwards.
- an agent never reaches any of it: `kb init --user` and `kb deinit --user` are refused to it (by `kb`, and by the hooks before it runs), `kb update` is refused
  while an agent has a task in Doing, and none of the questions is asked of a command that an agent's variables
  (`KANBRAIN_AUTHOR`, `CLAUDECODE`, ...) say an agent runs, or without a terminal.

### Where an agent learns each step

An agent learns each step in the place it already looks: the section it reads every session, the `context` that
arrives with it, a `kb help agents` topic when the work needs one, and, when it gets one wrong, the message of the
hook or of `kb`, which always names the command that recovers. `kb context` points to a topic (`More: ...`) only where
what it shows calls for it.

| step | section | `context` | topic | when refused |
| --- | --- | --- | --- | --- |
| start a task, find an existing one | `add --start`, `start` | the board, `Tasks: doing`; "no task" in the prompt's line | `workflow` (`search` first) | edits, `git` and shell writes with no task of the session in Doing: `kb add --start TITLE` or `kb start ID` |
| comment while working | `comment` | the latest comment of a task in doing | `workflow` | `Stop` holds the turn once: `kb comment ID "..."` |
| evidence, `done` | `Done:`, `Checked:`, `Not checked:`, `done` | the hooks line | `workflow` | `kb done` without it: the `kb comment` to run, then `kb done`; `--no-evidence` is the user's |
| park, stop early | `comment`, `park` | `Tasks: parked` | `workflow` | |
| ask, blocked on the user | `ask` | `waiting for an answer`, `Answered: pick these up first` | `waiting` (`kb wait`) | |
| a choice that isn't the agent's | `propose` | `## Decisions`, proposed ones | `decisions` | |
| something outside the board | `waiting` in the topics list | `waiting on` + `kb done` once it's over | `waiting` (`await`) | |
| subagents | one line | | `subagents` | |
| people, `assign`, `--as` | limits | the users line | `people` | |
| tags | | `#tag` on entries | `tags` | |
| notes | | `## Notes`, not reviewed | `notes` | |
| dependencies | | `blocked, not ready` | `dependencies` | |
| archive | | | `archive` | |
| images, documents and URLs in an entry | | | `attachments` | |
| documentation links | the bullet, once `kb docs-links on` | | `documentation` | |
| several repositories, `--project` | | `## Project`, `Its other repositories` | `project`, `workflow` | |
| what only the user runs | the limits | | `workflow`, `people` | `kb` and the hook refuse: ask the user to run it |
| every repository (user level) | the user-level block: where there is a `.brain/`, run `kb context` | | | `kb init --user` is the user's, refused to an agent |

### What goes where

Each thing an agent should know lives in one place, the one it already reads, so nothing is paid for twice in a
session or drifts out of date in a second copy:

| where | holds | read by the agent |
| --- | --- | --- |
| the repository's `CLAUDE.md` / `AGENTS.md`, outside the section | how to work on this code: build, test and run commands, code style, its pitfalls; the agent adds them as it learns them, so a repository with nothing but kanbrain gets them too | every session, by the agent itself, with or without kanbrain |
| the project's card (`projects/NAME.md` in the central brain), `project describe` | the application's horizontal context: what it is, its services and how they connect, conventions they share (money in cents, auth, event formats) | every session, at the top of `context`, in every repository of the project |
| the repository's `.brain/project.md`, `project notes` | with several repositories, this one's role: what it owns, what it exposes and consumes from the others | every session, in `context`, only in this repository |
| tasks, decisions and notes | what's being done, what was decided and why, what was found out | titles in `context`, the rest with `show` |

A project of one repository needs only the card: there are no others to fit in with, so `.brain/project.md` holds
just the project's name.

### When the agent needs you

An agent that guesses at a requirement, or picks a database on its own, costs more than one that asks. Two commands
hand the choice to you and leave it visible on the board:

- `kb ask ID TEXT` adds the question to the task as a comment marked as one, and parks the task. Until a person
  comments on it, the board shows it as **Waiting for you** with the question, `kb status` counts it
  (`· 1 waiting`), and `context` marks it `· waiting for an answer`, so another session doesn't pick it up. Work
  the agent couldn't check comes to you the same way: no task is done without its evidence (what ran and its
  output), so it asks you to check what's left, and how.
- `kb propose ID --body - TITLE` creates a **proposed** decision linked to the task, with Context / Options /
  Recommendation, and asks about it on the task. You **accept** it, or **reject** it saying why, from its details
  in the app (`y` / `j`) or with `kb accept ID` / `kb reject ID TEXT`; the tasks waiting on it get the verdict as
  your answer. A rejected decision stays, so the same approach isn't proposed again; only accepted ones are in force.

An agent that can run a command in the background and be woken when it exits, as Claude Code does, then runs
`kb wait ID` that way and ends its turn. `wait` reads the task's file every second and exits with your answer as
soon as you give it (from the app, or `kb comment ID TEXT`): the agent picks the task up by itself, with no need to
tell it to go on. Inside Claude Code (its `!` prompt) or an editor's terminal where its extension runs, `kb` sees
`CLAUDECODE` and takes you for an agent, whose comment answers nothing: answer there with
`KANBRAIN_AUTHOR=human kb comment ID TEXT`. Waiting calls no model, so it costs nothing until you answer. Answering in the chat works too: the
agent starts the task, which ends the wait. After 8 minutes without an answer `wait` gives up and the agent stops
there: Claude Code run headless (`claude -p`) doesn't exit while a background command runs, and an answer that
late is picked up just as well by the next session.

Otherwise, or in a later session, `context` lists the task first, under **Answered: pick these up first**, with your
answer. Starting it clears the mark.

Comments and status changes record who made them: `kb` writes `agent` when a coding agent runs it, which it finds
from the environment (`AGENT`, `AI_AGENT`, `CLAUDECODE`, `CODEX_SANDBOX`, `CODEX_CI`, `CODEX_THREAD_ID`,
`GEMINI_CLI`); `KANBRAIN_AUTHOR=human` or `agent` overrides it. A person's comment answers a question, and so does
a verdict on the decision it names (`#ID`), whoever gives it; the app always writes as a person.

### Working in parallel

An agent that splits its work between subagents (Claude Code's, for one) gives each part that changes the repository
its own task and runs the board itself: it starts the task before launching the subagent, then comments the result
and finishes it. Subagents only do the work, so they need to know nothing about kanbrain. Doing isn't limited, so
the board shows every part running at once, in green (purple, like the person's `@name` chip, when the task is assigned to a person, who owns it); your own task, if one runs, stays in cyan, and
the agent never parks, finishes or moves it. Its `kb` commands can run at the same time: each takes the brain's
write lock, as the kanban app does while it acts, so none overwrites another's change.

Each task tracks its own time, but the report's totals count by the clock: four subagents working for an hour add
an hour to the day, not four (see [Reports](time-tracking.md#reports)).

### Projects with several repositories

Services of one project often live in separate repositories. Run `kb init shop` in each: every repository
keeps its own tasks, and they all share project shop's card, so the same horizontal context reaches every agent.
In `shop-web`, `context` starts like this:

```markdown
## Project shop

Online shop: catalog, cart and Stripe payments. shop-api (Rust, axum + Postgres) serves the REST API; shop-web
(React) is the store and only talks to shop-api, over `/api/v1` with a JWT. Prices are in cents everywhere.

This is its `shop-web` repository.

The store: UI only; every piece of data comes from shop-api, nothing is kept but the local cart.

Its other repositories. Work one of them needs, or a problem found in it, is a task there, not a note here: `kb --project shop/NAME add TITLE`, then `kb link ID NAME#ID` relates it to the task here. `kb --project shop/NAME search WORDS` finds its decisions and notes.

- shop-api: /home/you/code/shop-api
```

So an agent in the front end can look at the API's tasks (`kb --project shop/shop-api list`) or leave one
there when its work needs the API to change (`kb --project shop/shop-api add "Expose the cart total"`).
While a repository's role isn't written down, `context` asks for it (`project notes -`) in its place.

### Keeping it cheap

Everything an agent reads costs tokens and context, so the outputs are made for that:

- **The section** in `CLAUDE.md` / `AGENTS.md` is under 2 KB (about 500 tokens), read every session. The core
  commands are explained there, the rest on demand with `kb help agents`: `context` doesn't repeat them inside a
  project. What only matters with several repositories (their roles, tasks in a sibling) is in `context`, and only in
  those projects.
- **`context`** lists titles and ids, not contents. Each section stops at 20 entries (3 for recently done; decisions: the latest 8 and every
  proposed one, then `kb list decisions` for the rest) and says how many more there are, so it stays the same size however big the brain grows. Tasks in doing or parked also show
  their latest comment, which is usually where the work stopped. A decision that isn't in force says so (`· proposed`,
  `· rejected`), and a line names the project's [users](cli.md#kb-user) (the assignees and `--as` authors already in use, for a board with no list yet), so an
  agent spells them the same.
- **`show`** is compact text, not the file: no empty sections, dates to the minute, the time tracked as one line
  instead of every session, and only the latest 5 status changes. The file's path is there if the rest is needed.
- **Changes** (`add`, `start`, `comment`, …) answer with one line, `#4 Fix login (doing) #auth`. The agent knows
  what it wrote, so the entry isn't sent back.
- **`search`** returns one line per entry, at most 20.
- **`--json`** is for scripts: one line, without empty fields. For an agent, the text is shorter.
- **A CLI, not tools:** nothing is loaded into the agent's context until it runs a command, and the section already
  explains them.

The files hold everything (every session, the whole history), so agents should read them only to fix something by
hand.

## Archiving done tasks

Done keeps growing. An **archived** task is a done one that `kb list`, `kb context` and the kanban board leave out;
its file stays where it is, and `kb search` and `kb show` still find it, marking it `archived` (`archived: true` in
`--json`). Two ways, both opt-in:

- **By hand:** `kb archive ID…` writes `- archived: TIME` in the done tasks' files; `kb unarchive ID…` removes it.
  Moving a task out of done (or into it again) clears it.
- **Automatically:** `kb archive --after 30d` saves the setting in the brain's `settings` file (`archive-after: 30d`),
  which a repository commits with its `.brain/`, so everyone using it sees the same. Done tasks last changed (moved,
  commented, edited: see `last_change`) more than that ago count as archived when read; no file is rewritten, and a
  new comment brings one back. `kb archive --after off` stops it; `kb archive` alone says what it is. The default is
  off.

`kb list --archived` lists them too, and the board's Done column offers a "Show N archived" button (or `F`).

## Commands

Every command, with what it prints and refuses, and the `--json` output, is in the
[Command line](cli.md#commands-for-agents-and-scripts) reference; this page is how an agent uses them.
