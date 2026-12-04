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
   The section sits between `<!-- kanbrain:start -->` and `<!-- kanbrain:end -->`; the rest of the file
   isn't touched, and the section is written with the file's line endings (CRLF, as git checks it out on Windows,
   or LF). Running `init` again updates the section in place, and upgrading does it in every project: the
   installer and `kb update` run `kb init --all`.

   For Claude Code (when the section goes in `CLAUDE.md`), it also adds five hooks to
   `.claude/settings.local.json`, keeping whatever else is there:

   | hook | runs | does |
   | --- | --- | --- |
   | `SessionStart` | `kb context` | when a session starts or resumes, after `/clear` and after compaction, the agent gets the brain's state without spending a tool call, and keeps it deep into a long session |
   | `UserPromptSubmit` | `kb hook prompt` | while the project isn't described (or, with several repositories, this one's role isn't), every prompt arrives with the request to write it before anything else |
   | `Stop` | `kb hook stop` | an agent ending its turn with it still missing is reminded to write it, once a turn (a reminder, not a block: the turn ends all the same). It also reminds an agent of each task it started and hasn't commented on since (a comment of yours doesn't count: it doesn't say where the agent stands), to say where it stands |
   | `PreToolUse` (`Edit`, `Write`, `MultiEdit`) | `kb hook edit` | an agent about to write a brain's file (anything in a project's `.brain/`; in the central brain, its entries, `tags.md`, `projects.md`, `last-id`, `format`, project cards and reports, not a notes vault's other notes nor a repository kept there) is refused and told to make the change with `kb`, which takes the brain's lock, numbers new entries and keeps the format; or, if no command makes it, to tell you what to change: a merge conflict in a committed `.brain/` is yours to resolve. A shell command's writes aren't seen |
   | `PreToolUse` (every tool) | `kb hook tool` | with each step (next to a tool's result) of an agent working on a task you commented on since its last comment there (from the app's **Save and tell**, or any comment), it's told to `kb show` the task and `kb comment` what it'll do about it, until it does. Context, never a block; a few milliseconds, as it only reads the brain. A hook of these you take out comes back with the next session (`kb context` brings them up to date): `kb deinit` takes them all out |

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
   | `Stop` | Codex takes no context at `Stop`, so the reminder is a `decision: "block"` whose reason Codex goes on with: the turn continues once (`stop_hook_active`) instead of ending with a note |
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

The section reads:

```markdown
## Project memory: kanbrain

This project's tasks, to-dos, decisions and notes live in `.brain/`, managed only with `kb`, kanbrain's CLI.
The user follows them live on a kanban board: keep it showing what you're doing as you go, not at the end.

- Start of session: `kb context`, unless its output is already above (a session hook adds it).
- Work that changes the repository, or that the user should see, gets a task; questions and lookups don't. Find it
  (`search WORDS`) or create it (`add TITLE`), then `start ID` (`add --start TITLE` does both). "Todos", a plan or
  what's pending, in any language, are tasks here, one `add` each; your built-in to-do list isn't on the board, so
  keep it for steps within the task you've started. A task with real work gets a body, `add --body - TITLE`:
  **Goal** (what and why, a line or two) and **Done when** (what the user will check).
- While working: `comment ID TEXT` when a step is done, when you find a cause, and before you stop (one or two
  lines: what changed, what's next); `done ID` as soon as one is finished. Stopping before it is: `comment`, then
  `park ID`. Doing isn't limited: several of your tasks can run at once. Never park, finish or move a task
  you didn't start (the user's, or another session's). A pull request, issue, CI run, commit or page named in a
  comment or body goes with its markdown link, `[PR #39](URL)`, not just `PR #39` or the bare URL: the user opens it
  from the board. An entry is named plainly, `#12`, or `REPO#12` in another repository of the project, several apart
  (`#1, #2 and web#3`), never joined by `/`: the board makes each a link.
- Before ending a turn in which you changed the repository: that change is on a task you started (create it now if
  you skipped it), the turn's work is commented there, and a finished task is `done`. Work that goes through a pull
  request is finished once every check has passed and it's merged; until then its task stays in Doing, with
  `await ID URL` naming the PR (the next session's `context` reminds you to check it and `done` it). Nothing is
  `done` without its evidence commented first: the tests or checks run and their result, or what shows it works (a
  CI run's link, the output, a screenshot). What you couldn't check isn't done: `ask ID TEXT` the user to check it,
  saying what's left and how.
- Splitting work between subagents: give each part that changes the repository its own task, and run the board
  yourself: `add --start` it before launching the subagent, then `comment` its result and `done` it. Subagents
  only do the work; lookups and research get no task. `kb` commands can run in parallel.
- Blocked on the user (a requirement, access, a choice that's theirs): `ask ID TEXT` parks the task with the
  question; don't guess. A choice you shouldn't make alone and weren't asked to (architecture, a dependency,
  storage, a public interface): `propose ID --body - TITLE`, Context / Options / Recommendation on stdin; it parks
  the task until the user accepts or rejects it. Then, unless the user said they're away, if your tool can run a
  command in the background and wake you when it exits, run `kb wait ID` (the task) that way and end your turn: it
  prints the answer, or that there's none yet (then stop, don't wait again). Otherwise go on with other work or
  stop; answers come first in `context`, under Answered: `show ID`, then pick the task up. If the user answers in
  the chat instead, `start` the task (that ends the wait). `accept`/`reject` a decision only when the user tells
  you to.
- Choosing between approaches within your task: `search` for earlier decisions (only accepted ones are in force),
  then `add --decision --link ID --body - TITLE` with Context / Decision / Consequences on stdin.
- Notes: what you learned that neither the code nor the task says and the next session would otherwise rediscover
  (a cause you traced, a constraint, a trap, how something really behaves). Before you finish a task, if you
  learned one: `add --note --link ID --body - TITLE`, what it is and how you know. A problem someone has to fix is
  a task instead, in the repository that has to change. A note `context` marks `not reviewed since DATE`: `review ID`
  if it still holds, `retire ID WHY` if it no longer does (`add --note --replaces ID` for its replacement).
- Always base what you do and write on official documentation: that of the language, library, tool or API, at the
  version this repository pins (its manifest or lockfile), never on memory or posts elsewhere. Whatever you write
  that rests on it (a description, decision, note or comment) links the page it rests on with a markdown link,
  `[serde: field attributes](URL)`, not a bare URL, so the user opens it from the board and checks where it comes
  from. With no official documentation for it, say so.
- `## Project` in `context` is the application's shared context. If it isn't described, or you're asked to set up
  or load the brain, describe it first, from the README and manifests: `project describe -` (what the app is, its
  services and how they connect, conventions they share: the big picture, in at most five lines, without tables,
  columns, function signatures, files or dependencies, which the code already says). Rewrite it when the big
  picture changes (a service added, another storage), not after every change. With several repositories, this
  one's role too: `project notes -`. How to build, test and run this repository, and its code style, go in this
  file, outside this section: add them as you learn them.
- People: a task assigned to a person is theirs: don't start, move or park it unless asked (commenting is fine).
  `assign` and `unassign` only when asked. `comment ID --as NAME TEXT` relays what a named person said in the chat.
- Waiting on a CI run or a release: `comment` what you wait for and `await ID URL` the run's page.
- `list` hides archived tasks: when it shows nothing but you expect something, `list --archived`.
- Before an `add`, `search WORDS --since 30d` (or `--status todo`, or `#tag`) finds recent or related work, archived
  included, so you don't duplicate it. `--project NAME`, anywhere on the line, runs a command on another repository's
  brain of the project (or `central`). `todo ID` puts a task you started back in the backlog.
- When the user corrects how to work, write it in this repository's agent file (build, test, style) or as a note,
  not only in the chat.
- In a copy of the brain (a worktree, a synced folder) `kb` refuses to write: run it from the registered folder.
- Also: `show ID` (one entry in full), `describe ID TEXT`, `rename ID TITLE`, `tag ID +TAG -TAG` (add or remove
  tags), `link ID OTHER…` (an id here, or `REPO#ID` in another repository of the project), `block ID BY…` (the
  task waits until they're done, and `context` lists it apart; `unblock` frees it); `-` reads text from stdin.
  Never edit the files in `.brain/` by hand: `kb` keeps them consistent.
```

It's read every session, so it's short, yet it's the whole CLI an agent needs; `context` gives the state. It's
also blunt on purpose: agents have habits of their own. Claude Code keeps a built-in to-do list, and works through
a plan without a word to the board, unless it's told that the board is watched live and that "make the todos" means
kanbrain tasks.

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
  the agent couldn't check comes to you the same way: no task is done without its evidence (tests run, a CI run, the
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
the board shows every part running at once, in green; your own task, if one runs, stays in cyan, and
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

- **The section** in `CLAUDE.md` / `AGENTS.md` is about 1,200 tokens, read every session. It's the one place the
  commands are explained: `context` doesn't repeat them inside a project. What only matters with several
  repositories (their roles, tasks in a sibling) is in `context`, and only in those projects.
- **`context`** lists titles and ids, not contents. Each section stops at 20 entries (5 for recently done) and says
  how many more there are, so it stays the same size however big the brain grows. Tasks in doing or parked also show
  their latest comment, which is usually where the work stopped.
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

## Commands for agents and scripts

| command | does |
| --- | --- |
| `context` | markdown summary: the project's description, answered tasks (with the answer), tasks in doing (with their latest comment, and the notes and decisions in force linked to them), parked (with the question they wait on) and todo; the latest done (archived ones are left out); decisions (an accepted one with what it decided, proposed and rejected ones marked); notes in force (one neither created nor reviewed in the last 90 days is marked `· not reviewed since DATE`; retired ones are left out); tasks in doing with no comment or move for 4 hours or more are marked `· no comment for 5h`; outside a project, also how to use the commands |
| `add [--note\|--decision] [--tag TAG]… [--assign NAME]… [--link ID]… [--body TEXT\|-] [--start] [--replaces ID] TITLE…` | creates an entry, prints `#id title (state)`; `--assign` names a person it's assigned to (see [People](tasks-and-tags.md#people)); `--note --replaces ID` makes a note that takes note `ID`'s place: `ID` is retired, says which note replaced it, and is linked to it |
| `archive\|unarchive ID…` | `archive` archives done tasks by hand (`- archived:` in their files, which stay where they are); all or none: a task that isn't done refuses them all. Prints each as a line. `unarchive` takes it back, refused for a task only the automatic setting archives. See [Archiving done tasks](#archiving-done-tasks) |
| `archive [--after AGE\|off]` | the brain's automatic archiving: with `--after`, done tasks last changed more than `AGE` ago (`30d`, `2w`, `12h`) count as archived; `off` stops it; without options, says what it is |
| `show ID` | the entry as compact text: state, time tracked, description, comments with the latest changes to the title, tags, related entries and description among them, related entries, latest status changes, file path |
| `list notes decisions` | every note and decision (add statuses such as `doing` to include tasks) |
| `search [WORDS…] [--status STATUS]… [--tag TAG] [--assigned NAME] [--since AGE\|DATE]` | entries whose title, tags, description or comments contain every word, one line each, at most 20, best match first (a word in a title weighs most, then in a tag, the description, a comment); `#tag` matches tags only; archived tasks are found too, their line saying `(done, archived)`; `--status` keeps tasks in that status (notes and decisions have none), `--tag` entries with that tag, `--assigned` entries assigned to that person (whatever the case), `--since` entries changed since an age (`30d`, `2w`, `12h`) or a local date (`2026-11-01`) |
| `start\|park\|done\|todo ID [--no-evidence]` | changes a task's status, warning on stderr (and going on) when it is assigned to someone, and, for `done`, when nothing was commented since it was started (`--no-evidence` silences that); `start` runs its clock, whoever starts it and however many tasks are in doing already ([time tracking](time-tracking.md#how-it-works)) |
| `comment ID [--as NAME] TEXT…\|-` | adds a timestamped comment; `--as NAME` (right after the id) says which person it speaks for, such as a user of your forge, as typed: `show` marks it `as NAME`, and `--json` has `as` |
| `assign\|unassign ID NAME…` | assigns an entry to people, or takes them off it (see [People](tasks-and-tags.md#people)); names are compared whatever their case and kept as typed; `show`, `list`, `context` and `search` say them as `@name`, `--json` has `assigned` |
| `ask ID TEXT…\|-` | asks the user a question on a task and parks it until a person comments |
| `wait ID [--timeout MINUTES]` | blocks until task `ID` no longer waits for an answer (or decision `ID` is accepted or rejected), reading the files every second; prints the answer, or that the task waits on nothing (never asked, or picked up since). Fails after 8 minutes without one (`--timeout`, or `KANBRAIN_WAIT_TIMEOUT`, in minutes; 0: never). No `--json` |
| `await ID URL\|--clear` | records that a task waits on a pull request (or issue) at `URL` (`- waits on:` in its file), or with `--clear` that it no longer does; nothing is fetched. `context` and `show` name it (`waiting on [PR #12](URL)`) until the task is done, and `context` tells the agent to check it with whatever it has and `kb done` the task once merged; `--json` has `waits_on` |
| `propose ID [--tag TAG]… [--assign NAME]… [--link ID]… [--body TEXT\|-] TITLE…` | creates a proposed decision linked to task `ID`, which asks about it and is parked; prints both |
| `accept ID [TEXT…\|-]` | accepts a decision, with why if given, and answers a question that names it (`#ID`) |
| `reject ID TEXT…\|-` | rejects a decision, with why (needed), and answers a question that names it (`#ID`) |
| `review ID` | marks note `ID` as checked today: it still holds, so `context` stops marking it `· not reviewed since DATE` for another 90 days |
| `retire ID [WHY…\|-]` | retires note `ID` as no longer true, with why as a comment: `context` leaves it out, and `show`, `search` and `--json` say it is retired |
| `describe ID TEXT…\|-` | replaces the description |
| `rename ID TITLE…` | replaces the title, and renames the entry's file after it |
| `tag ID +TAG\|-TAG…` | adds tags to an entry (`+TAG`) or removes them (`-TAG`), in order; a word may name several (`+ui,bug`) |
| `tag OLD NEW` | renames a tag in every entry that has it, and lists them; a tag named as an entry's id is written `#5` |
| `link ID OTHER…` | links an entry to others: an id here, or `REPO#ID` in another repository of the project |
| `block\|unblock ID BY…` | makes a task wait for others (an id here, or `REPO#ID` in another repository of the project) until they're done, or stops it waiting for them; `show` lists what blocks it and what it blocks, and `context` lists it under Tasks: blocked, not ready, with what blocks it |
| `project [describe\|notes TEXT…\|-]` | shows the project's description (shared by its repositories) and this repository's role, or replaces one |
| `project rename NAME… \| repo NAME \| move PROJECT… \| remove [--purge]` | renames the project or this repository, moves this repository to another project, or takes the project out (see [Managing a project](cli.md#managing-a-project)); only when the user asks |

`-` reads the text from stdin, for multi-line markdown; nothing there is refused rather than saved as empty. Ids may be written `12` or `#12`.

Errors go to stderr with a non-zero exit code and say what's wrong: `no entry #12`,
`#3 is a note: only tasks have a status`, `the comment is empty`, `the reason is empty`. A status move, a verdict or
tags that change nothing (`kb done 3` on a done task, `kb accept 5` on an accepted decision, `kb tag 3 +ui` on a
task tagged `ui`, a `rename` to the same title) succeed and say so on stderr, such as
`#3 was already done: nothing changed` or `#3's tags were already so: nothing changed`.

## JSON

For scripts, `show`, `add`, the status moves, `comment`, `describe`, `rename`, `tag`, `link`, `block`, `unblock`, `ask`,
`propose`, `accept`, `reject`, `review` and `retire` print the entry as one line of JSON with `--json` (shown here spread out):

```json
{
  "id": 1,
  "kind": "task",
  "title": "Fix SSO login 500",
  "status": "doing",
  "tags": ["auth"],
  "linked_from": [2],
  "created": "2026-10-07T18:14:04+02:00",
  "comments": [{ "created": "2026-10-07T18:14:04+02:00", "body": "root cause: token refresh race" }],
  "activity": [{ "at": "2026-10-07T18:20:11+02:00", "changed": "tags", "added": ["auth"] }],
  "tracked_minutes": 42,
  "running": true,
  "path": "/home/you/my-project/.brain/0001-fix-sso-login-500.md"
}
```

An entry links to `links` (ids) and to `repo_links` (entries of the project's other repositories, as `web#1`), and
`linked_from` and `repo_linked_from` link to it. A task has `blocked_by` and `repo_blocked_by` (the tasks it waits for,
as `links` and `repo_links` name entries), `"blocked": true` while any of them isn't done, and `blocks` (the ids of
the tasks it blocks; `show --json` adds `repo_blocks` for other repositories'). Fields without a value are left out: `status` for notes and
decisions, the links and blockers, `blocked`, `description`, `comments` and `activity` when empty, `tracked_minutes` for tasks never in doing, `running` unless the clock runs, and `edited` on
comments never edited. Decisions have `decision` (`accepted`, `proposed` or `rejected`); a parked task with a
`linked_from` and `repo_linked_from` link to it. Fields without a value are left out: `status` for notes and
decisions, the four links, `archived` unless the done task is archived, `description`, `comments` and `activity` when empty, `tracked_minutes` for tasks never in doing, `running` unless the clock runs, and `edited` on
comments never edited. Decisions have `decision` (`accepted`, `proposed` or `rejected`); notes have `reviewed` and `retired` (dates, `2026-11-20`) and `replaced_by` (an id) once they have them, and `stale_since` (the day it was last created or reviewed) when it was over 90 days ago; a parked task with a
question has `asked` (`waiting for an answer` or `answered`); a comment has `"author": "agent"` when an agent wrote
it, `"as": "ana"` when it speaks for a person (`kb comment --as`) and `"question": true` when it's one; an entry assigned to people has `assigned` (`["ana", "bo"]`), left out when it has none. A change in `activity` says what it `changed` (`title`, `tags`, `assigned`, `related` or
`description`), with `from` and `to` for a title and what was `added` and `removed` for the others (people as
typed, related entries as `- links:` writes them, strings: `"5"`, `"web#1"`), and
`"author": "agent"` when an agent made it. `search --json`, `list --json` and `tag OLD NEW --json` print every match (every entry renamed) as
`{ id, kind, title, status, decision, archived, asked, retired, tags }`, all on one line.
