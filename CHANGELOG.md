# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.9.22] - 2026-12-10

### Added

- Items can reference images, documents and URLs: `kb attach ID FILE|URL|-` puts a markdown link in the description
  (`--comment`: in a new comment) and prints it. A file of the project is referenced where it is, by its path from the
  repository root (`--reference`); any other file is imported (`--import`), copied into the brain's `assets/images/`
  or `assets/documents/` and linked by its path from the brain, the same name with the same content reusing the copy
  and other content taking `-2`, `-3`… (nothing is overwritten); `-` imports stdin, with `--name` or a timestamp name;
  a URL is linked as it is. `kb import-limit [SIZE|default]` sets the largest file imported (50MB by default, saved in
  the brain's `settings`); a bigger one is refused, saying to reference it. A link is plain markdown, so older
  versions read these brains unchanged and the data format's version stays ([data format](docs/data-format.md#references-images-documents-and-urls)).
  `kb help agents attachments` tells agents. The core has `kanbrain_core::attach` to make and resolve these links
  (never outside the brain's `assets/` or the repository).

- The app shows what items reference. In a description, a comment or a project's text, `![alt](dest)` draws the image:
  one of the brain's `assets/` or of the repository as [`kb attach`](docs/data-format.md#references-images-documents-and-urls)
  made it, or an `https` URL fetched in the background (at most 10 MB and 20 s each, four at a time, only PNG, JPEG,
  GIF, WebP and BMP, cached in the cache folder up to 200 MB with the least recently used removed first). `http`, other
  schemes and `localhost` or private addresses (also after a redirect or a name that resolves to one) are never fetched
  and show as links, as does an image still loading or that failed, with why. A path that leaves the brain's `assets/`
  and the repository, or no such file, shows the alt text and why, not an error. `V` (command palette: Show or hide
  previews of images linked by URL) turns URL previews off and on, remembered for you alone. A click on an image opens
  it at its own size, and one on a link to a file of the project opens it, with the system's program.
- Paste and drop in the text editor: `ctrl+v` with an image on the clipboard (a screenshot) imports it into the brain's
  `assets/images/` under a timestamp name and puts its link at the cursor; files dropped on the window go in the same
  way, those under the folder holding `.brain/` referenced where they are, the others imported, as `kb attach` does,
  within the brain's import limit (a bigger file says to raise it with `kb import-limit` or reference it).

## [0.9.21] - 2026-12-10

### Changed

- `kb update`, the installers and `kb init --all` say much more. `init --all` prints each project and repository with
  its folder and what became of it (`refreshed` and what changed, `up to date`, `left as it is`, `skipped`, or
  `FAILED` and why: one failing repository no longer keeps the others from being brought up to date), the user-level
  setup (refreshed, up to date, or not set up, declined or not), and a `Summary:` line. `install.sh` and `install.ps1`
  say each app's version before and after (`kb: updated from version A to B`) and link the new version's release
  notes; a `kb` installed with cargo is told that link too. The lines `init --all` printed for a repository
  (`shop: updated CLAUDE.md: ...`) are now indented under its folder.

### Fixed

- Search finds an entry by its id: `42` or `#42` (digits only) matches the task, note or decision with that id, in any
  status, besides the text that has the digits, and `kb search` ranks it first. In the app's search box, with several
  projects shown, each project's entry with that id shows (ids are per project).

## [0.9.20] - 2026-12-10

### Changed

- `kb init --user` and `kb deinit --user` refuse an agent themselves (they were refused only by the hooks), saying the
  user runs them. `kb done --no-evidence` by an agent, and `kb done` without its evidence, now give the same recovery:
  the `kb comment` to run, then `kb done`, and `kb ask` for what couldn't be checked.
- `kb context` points to more of `kb help agents`: `dependencies` (a task blocked by others), `decisions`, `people` (a
  task assigned to someone) and `tags`, beside `notes` and `waiting`, each only where what it shows calls for it. The
  rules say the same everywhere: `kb` commands are never refused except the ones only the user runs, a stop is held
  once for a task started with no comment, and what a subagent changes counts under the parent's task. The section
  `kb init` writes sends an agent to `kb help agents waiting` after `ask`. `kb await` names no pull request in its
  usage, only something outside the board.
- Docs: `docs/agents.md` has a table of where an agent learns each step (the section, `context`, the help topics,
  what a refusal says), drops the copies of text that is printed elsewhere, and corrects the section's size; the
  user-level setup has one home (`docs/agents.md`), the data-format page lists the state file `user-level-declined`
  and no longer calls a rewritten agent section a breaking change, and each page opens with a line saying what it is.
- The upgrade check (`e2e/upgrade.sh`, `e2e/update.sh`) runs for every pull request into `main`, push to `main` and
  release branch, and the release workflow publishes nothing for a commit whose `upgrade from released versions` CI job
  didn't pass.

### Added

- A test checks that every relative link and anchor in the README files, `CONTRIBUTING.md` and `docs/` resolves.
- The user-level setup (`kb init --user`) is offered where you decide. `kb init NAME` and `kb update`, only with a
  terminal on stdin and stdout and run by a person (never an agent, pipe, CI, installer or hook), say what is written and
  where and ask `[y/N]` once; a no (or Enter) is remembered in the state folder, shared with the app, and never asked
  again; `kb init --user` still works any time. The app's Add project dialog has an unchecked "Also set up kanbrain for
  all my agents (user level)" box (`ctrl+u`), its Update asks once in a small dialog, and the Commands palette (`G`,
  `X`) has "Set up agents at user level" and "Remove user-level setup".
- Once it is set up, `kb init --all` (so `kb update`, the installers and the app's Update) refreshes the user-level block
  and hooks, leaving the rest of those files as it is; not set up, it writes nothing there. `kb deinit --user` stops
  the refresh and the offers.
- Upgrade checks from every release of the agent files its `init` wrote (the `CLAUDE.md`/`AGENTS.md` section, Claude
  Code's and Codex's hooks, with the user's own text, permissions and hooks around them, and each hook run), of the
  users lists made by `init --all`, and fixtures of every released brain format and of the app's state folder read by
  tests; `e2e/update.sh` fails unless it started from the oldest and a newest release. The rules for changing the data
  format are in `docs/data-format.md`.

## [0.9.19] - 2026-12-09

### Added

- Tasks belong to a session: the hooks' `session_id` and the Bash `kb start ID` / `kb add --start` they see are kept in
  the state folder (never the brain), and the refusal of an edit, a history-changing `git` command or a shell write
  asks for a task in Doing that *this* session started (a subagent shares its parent's session id: [Codex
  hooks](https://learn.chatgpt.com/docs/hooks); Claude Code's `SubagentStop` says its `transcript_path` is the main
  session's). Without a session id or state folder, any task in Doing counts, as before.
- The `PreToolUse` hook refuses a Bash `sed -i`, `>`, `>>`, `&>` and `tee` that write a file of the project while no
  task of the session is in Doing (not `/dev/null`, `2>&1`, files outside the project, `target/`, `node_modules/` or
  `.git/`; `kb` commands and read-only ones never).
- Every prompt (`UserPromptSubmit`, Claude Code and Codex) carries one line: the session's tasks in Doing (three at
  most) or that there is none and `kb add --start TITLE` comes first, and the next command; silent where there is no
  brain, and said once when the project's hooks and the user's both run.
- `kb done`, run by an agent, is refused unless a comment since the task was started has `Done:`, `Checked:` and
  `Not checked:`, with the `kb comment` to run; `--no-evidence` is refused for agents (and its Bash command denied by
  the hook). A person at a terminal is unchanged.
- `kb init --user` (opt-in, never run by `kb update` or `kb init --all`, refused to agents) adds a marked block of three
  lines to the user-level `CLAUDE.md` (`~/.claude`, or `$CLAUDE_CONFIG_DIR`) and `AGENTS.md` (`~/.codex`, or
  `$CODEX_HOME`, where it exists) and the workflow hooks to `settings.json` and `hooks.json`, which do nothing where
  there is no brain; `kb deinit --user` takes out exactly that. Completions, `kb --help` and the docs know both.
- `kb help agents workflow`: the cycle in detail, what the hooks refuse and how comments and links are written.
- `e2e/hooks.sh`: drives `kb hook` with recorded payloads for typical agent turns in a scratch repository and checks the
  answers (CI runs it); `e2e/hooks.sh live` also runs `claude -p` there, by hand.
- A task an agent works on that is assigned to a person is marked in purple, the color of the person's `@name` chip, not green: green now means an agent carries
  it alone. Your own running tasks stay cyan, whoever they are assigned to.

### Changed

- The section `kb init` writes is the cycle and the limits, 23 lines and 1807 bytes (from 35 and 3169): `add --start`,
  `comment`, `Done:`/`Checked:`/`Not checked:` then `done`; never touch another's task, the user-only commands, `propose`
  and `ask`; and one pointer to `kb help agents`. What it no longer says (how to write a task, links, copies of a brain,
  `--project`, `await`, the background wait) is in `kb help agents workflow` and `waiting`. The docs-links bullet, where
  the brain turns it on, ends the limits. It is generic: it no longer names pull requests, CI, checks or merging, which
  are each project's own rules to put in its agent file outside the section.
- A Bash command that starts a task before the change in the same line (`kb start 178 && git merge main`) is no longer
  denied as a whole: the hook reads the line in order. The commands only a person runs are found by the same reader, so
  a here-document that names them is no longer taken for one.

- `kb context` and `kb help agents` no longer assume pull requests or CI: the section is "waiting for the user or
  something outside the board", and the notes tagged `ci` are no longer listed first while a task awaits.

## [0.9.18] - 2026-12-09

### Changed

- The section `kb init` writes is shorter (3312 bytes, 36 lines, from 3761 and 41): the core cycle comes first, the
  pull request rule is said once, and a proposed decision is said not to be in force until the user accepts it.
- `kb context` lists first the tasks in doing, then those waiting for the user, a pull request or a CI run, then the
  rest; says the hooks' rules in one line; says under the decisions that a proposed one is not in force until the
  user accepts it; and, while a task awaits a pull request, lists the notes tagged `ci` before the others. The
  `waiting` topic says to read them before treating a failed CI run as real.
- The hooks enforce the board: `PreToolUse` denies an edit of a project's file (`Edit`, `Write`, `MultiEdit`,
  `NotebookEdit`, Codex's `apply_patch`) and a Bash `git commit|push|merge|rebase|cherry-pick|am|revert`, every time,
  while no task is in Doing, saying the `kb` command to run (`kb` commands are never denied). A task an agent started
  and never commented on holds Claude Code's `Stop` once, as Codex's already did, with the exact `kb comment`.

## [0.9.17] - 2026-12-07

### Changed

- The Bash tool hook of Claude Code and Codex denies an agent `kb deinit` and `kb project rename|move|remove`, as it
  does `kb user delete|rename` and `kb profile NAME`: they are the user's to run, at a terminal. The denial says so.

### Fixed

- In the Users dialog, `esc` from the name asked to take a user out of a project, begun in the projects checklist
  (`ctrl+p`), goes back to that checklist, on the same project, instead of to the list of users.
- A card's project name, in All, is cut with an ellipsis inside the card when it is too long, as the project chip is.

## [0.9.16] - 2026-12-07

### Changed

- The instructions `kb init` writes for agents are brought up to date: the section tells an agent to tag what it adds
  like the board's other tasks, not to silence `done`'s evidence warning with `--no-evidence`, to run `kb deinit` and
  `kb project rename|move|remove` only when asked, and that `--project NAME` reaches another repository, and its list
  of topics says when to read `decisions`. A new `kb help agents tags` topic says how to tag (reuse the board's tags,
  by kind of work where the board does) and `people` says users are per project. The Stop hook's reminder asks for the
  evidence comment before `kb done`. Run `kb update` to refresh the section in your repositories.

## [0.9.15] - 2026-12-07

### Changed

- The instructions `kb init` writes for agents are brought up to date: the section tells an agent to tag what it adds
  like the board's other tasks, not to silence `done`'s evidence warning with `--no-evidence`, to run `kb deinit` and
  `kb project rename|move|remove` only when asked, and that `--project NAME` reaches another repository, and its list
  of topics says when to read `decisions`. A new `kb help agents tags` topic says how to tag (reuse the board's tags,
  by kind of work where the board does) and `people` says users are per project. The Stop hook's reminder asks for the
  evidence comment before `kb done`. Run `kb update` to refresh the section in your repositories.
- Users are per project: a name can be a user of several projects, and the app acts on the project in view. With one
  project or repository filtered, People, Users…, New user, rename and delete show and change only that project's list
  and brains; with several or All shown, People shows the union and creating, renaming and deleting ask which project.
  Users… has a new `ctrl+p` checklist to set the projects a user is in (unchecking asks to type the name, as delete
  does). The profile stays one name and can no longer be renamed or deleted from Users…. `kb user add NAME --project
  PROJECT` adds a user to another project.

## [0.9.14] - 2026-12-07

### Changed

- Kanban app: with a single project or repository filtered, the top bar's description no longer repeats the name the
  chip already shows; for a repository, the project's line keeps the project's name and the repository's role goes
  without the repository's.

## [0.9.13] - 2026-12-06

### Added

- The app's project filter shows each project or repository picked as a chip beside the **Project** button, with a ×
  that takes just that one out without reopening the list (none left means All); the button reads **Project: All**
  with nothing picked.
- The app's **Users…** dialog has a search box at the top, focused when it opens: typing filters the users (whatever the
  case), `↑` `↓` choose among them and `enter` renames the chosen one; it says `No user matches` when none does. As
  letters now type in the box, rename, delete and new user are `ctrl+r`, `ctrl+d` and `ctrl+n` (the buttons work too), and
  `esc` clears the search before it closes the dialog.

### Changed

- Kanban app: the project's description and the repository's role in the top bar are cut again to three lines of plain
  text ending in an ellipsis, by choice, instead of whole as in 0.9.6; hovering shows the whole text, which is also in
  Manage project.

## [0.9.12] - 2026-12-06

### Added

- The app's People menu has **Users…** (and the `H` key): a dialog listing the board's users, to rename each (every task,
  comment and activity naming them is rewritten after a backup, and the app's profile follows) or delete it after typing
  its name (only the list entry goes), with the CLI's rules; the app's own profile can't be deleted there.

## [0.9.11] - 2026-12-06

### Fixed

- The edit hook also keeps agents from editing the central brain's `settings` file by hand (they use `kb docs-links` and friends).
- The app's People menu is always there, and offers the board's users, new ones with nothing assigned included
  (`nothing assigned yet`); so does the People field of the edit and new forms (`0 tasks`). A user made with **New
  user…** or `kb user add` used to show nowhere until it was assigned.
- The search boxes say they take `@person`, as `kb search` does (`@name`, `--assigned`), and its help and the docs say so;
  the hint is short (`Search, #tag, @person`) so a narrow window doesn't cut `@person` off.
- `kb completions` completes `kb profile` and `kb user` (`add`, `rename`, `delete`, then a user's name) in every shell, and
  offers the board's users with the names.
- `kb context` names the board's users when it has a list (`Users of this board: ...`) instead of the names tasks and
  comments use; a stale mention of the comment editor's "as" box is gone from the code's comments.
- Uninstalling with `--purge` (`install.sh`, and `KANBRAIN_PURGE` in `install.ps1`) left behind what kanbrain began writing
  after the lists were made: a brain's `settings` file, the projects' `NAME.users` lists, and the app's `profile` and
  `collapsed-columns`; it deletes them now, still only by what each holds, and finds the app's folder in an absolute
  `KANBRAIN_STATE_DIR` too. The docs (data format, getting started, agents, development) are corrected to match the code:
  the `.users`, profile and `settings` formats, and the claim that a person can have only one task in doing.

## [0.9.10] - 2026-12-05

### Added

- A board has an explicit list of **users**, once each whatever the case, kept in the project's `projects/NAME.users`
  beside its card, which older versions never read. `kb comment --as NAME`, `kb assign`, `kb add --assign` and the new
  `kb user add NAME` add a name that isn't there; `kb user` lists them; `kb init --all` makes the list once from the
  names tasks and comments already use. The app's People menu has **New user…**, any number of them.
- `kb user rename OLD NEW` renames a user and every task, comment author and activity entry naming it, in all the
  repositories of the project, after a backup; `kb user delete NAME` only takes the name off the list, leaving everything
  that names it, so the name can be created again.

### Changed

- `kb user rename`, `kb user delete` and `kb profile NAME` are manual: they run only with a terminal on stdin and ask
  for the name to be typed to confirm, refusing otherwise, and the agents' section and `kb help agents people` tell
  agents never to run them; the Bash tool hook of Claude Code and Codex denies them.
- The app checks a name for its profile (a rename) and a new user against the list of users, not against the people
  tasks and comments name. `Brain::rename_person` leaves that check to the caller (`users::check_rename`).

## [0.9.9] - 2026-12-05

### Added

- The kanban app has a **profile**: who you are. It asks for a name in a dialog when it opens without one (closable; it
  returns at the next start), the first time a new name or an existing person's, and keeps it for you alone in its
  state folder. Comments written in the app are from it, the editor showing who (`S`, the Commands window and the
  People menu rename it, never to another person's name on the board, and the rename rewrites the old name in every
  assignee, comment author and activity entry, in every repository, after a backup). The People filter gets a
  **Mine** shortcut.
- `kb profile [NAME]` prints the app's profile, or sets it, new or an existing person's (rewriting nothing); an open
  app picks it up.
- The app shows its version, `kanbrain 0.9.8`, at the right end of the bottom bar; in a narrow window the tip gives way
  first.

### Changed

- The app's comment editor no longer has the **as** box of 0.9.2 to type another name: a comment written in the app is
  always from its profile (`kb comment --as` is unchanged). Without a profile a comment has no name, as before 0.9.2.

## [0.9.8] - 2026-12-05

### Changed

- `kb context` is shorter: it lists the latest 8 decisions (every proposed one stays, a rejected one says `· rejected`)
  and ends with `… N more: kb list decisions lists them all`, and shows the latest 3 done tasks instead of 5.

### Added

- `kb context` ends with the people already on the board, `People on this board: ana, bob (use these spellings with kb
  assign / comment --as).`: assignees and `--as` comment authors, once each; nothing when there are none.
- `kb hook edit`: an agent about to change a file outside a brain with no task in doing is told, once a session, to
  `kb add --start` one (or that the parent holds the task when a subagent works). Context, never a block; it needs the
  hook's `session_id` (recorded in the state folder, not in a brain) and is silent in an unregistered copy.

## [0.9.7] - 2026-12-05

### Changed

- Dependencies: `anyhow` 1.0.105 and `jiff` 1.0.3 (patch updates); the CI actions `cargo-deny-action` and `install-action` pinned to their
  latest v2 commits.

## [0.9.6] - 2026-12-04

### Fixed

- Kanban app: the project's description and the repository's role in the top bar show whole, as markdown, instead of
  cut to about three lines (a list showed half of its last item); the bar grows with the text.

## [0.9.5] - 2026-12-04

### Added

- The agent section's start marker carries the version of the `kb` that wrote it, `<!-- kanbrain:start v0.9.5 -->`;
  markers without one (before 0.9.5), or with any version, are still recognized and replaced by `kb init`, `kb update`
  and `kb deinit`, and `kb init --all` rewrites a section whose version differs. `kb context` adds one line at its end
  when the project's agent file has a section older than the `kb` running (or from before the versions): "Your
  instructions in CLAUDE.md are from 0.8.0 (kb is 0.9.5): run `kb update`." It says nothing when they are current.
- The agent section says that a subagent reports only when it has finished (pushed, PR open, checks run) while the
  parent runs the board, and asks for the comment before `done` as `Done:`, `Checked:` and `Not checked:`; the
  `subagents` topic of `kb help agents` says the same.

### Changed

- `AGENTS.md` (read by Codex) gets its own text for the section: the same as `CLAUDE.md`'s without what only Claude
  Code has (its built-in to-do list, and running `kb wait` in the background to be woken when it exits).

## [0.9.4] - 2026-12-04

### Added

- `kb help agents [TOPIC]` prints the rules for coding agents that apply only now and then: `subagents`, `notes`,
  `decisions`, `documentation`, `project`, `waiting`, `dependencies`, `archive` and `people` (no topic lists them).
  `kb context` points to one only where it applies: a project not described, a note not reviewed, a task waiting for an
  answer or answered.
- `kb docs-links [on|off]` saves `docs-links: on` in the brain's `settings` file (no option says which it is).
- `kb done ID` warns on stderr, and still finishes the task, when nothing was commented on it since it was started;
  `--no-evidence` silences that. `kb start|park|done ID` warns, and goes on, when the task is assigned to someone: the
  command line acts as an agent, whose name is none of theirs. `kb context` marks a task in doing with no comment and
  no move for 4 hours or more (`· no comment for 5h`).

### Changed

- The agent section `kb init` writes (refresh it with `kb init --all`) is less than half its size, 3 KB instead of 7:
  it keeps what applies every turn (the task loop, evidence before `done`, links, asking the user, what isn't the
  agent's to touch) and points to `kb help agents` for the rest, which was moved there, not dropped.
- The rule to base what an agent writes on official documentation, with markdown links, is no longer in every
  repository's section: it's the user's preference, so it's added only where `docs-links` is on.

## [0.9.3] - 2026-12-04

### Added

- `kb` recognizes an unregistered copy of a brain (a git worktree, a synced or copied folder, a second clone: a `.brain/`
  whose card names a repository that the central registry has at another folder, while this one isn't registered).
  Reading there works and says so on stderr; every command that writes refuses, naming both folders and the two ways
  out: run it from the registered folder, or `kb init` here to register the copy as its own brain. The hooks stay
  silent in a copy.
- The agent section `kb init` writes (refresh it with `kb init --all`) says what to do with people (a task assigned to
  someone is theirs, `comment --as`, `assign` only when asked), with waits on CI or a release (`comment` what you wait
  for, `await` its page), with archived tasks (`list --archived`), where a correction of how to work goes (the agent
  file or a note), and that a copy of the brain refuses writes.

## [0.9.2] - 2026-12-04

### Added

- The kanban app writes a comment as a person, as `kb comment --as` does: a new comment's editor has an **as** box under
  the text (`ctrl+p` or a click), with the people assigned something in that brain or already spoken for in a comment
  to pick from, filtered by what's typed. Left empty, the comment is as before; editing a comment keeps its person,
  and the editor's title names them.

## [0.9.1] - 2026-12-04

### Added

- The kanban app edits people: the new and edit forms have a **People** field after the tags, with each person as a
  chip with × and the people already assigned in that brain to pick from, filtered by what's typed.
- A change of people is recorded in the entry's activity (`assigned it to @ana`, `unassigned it from @bo`), by `kb
  assign`, `kb unassign` and the app alike: it's a new `assigned` item in `## Activity` (and `"changed": "assigned"` in
  `--json`). Versions before this one keep it as an activity line they can't read, so the data format keeps its
  version, and files written by 0.9.0 and 0.8.0 read as before. `kanbrain-core` gains `Changed::Assigned`,
  `Task::set_assigned` and `Brain::set_assigned`; `Brain::assign` and `Brain::unassign` now log their change.

### Changed

- The kanban app draws a project's description and a repository's role as formatted markdown in the top bar, as it
  does task descriptions and comments (headings, lists, code, links, emphasis), clamped to about three lines; Manage
  project shows it in full, and Edit still opens the editor.

## [0.9.0] - 2026-12-03

### Added

- People on entries, to mirror a board such as GitLab's: `kb assign ID NAME…` and `kb unassign ID NAME…` (and
  `kb add --assign NAME`, repeatable) keep an `- assigned: ana, bo` line in the entry's file. Names are kept as typed
  and compared whatever their case. `kb list --assigned NAME` and `kb search --assigned NAME` filter by them (`@name`
  in a search also matches the people), `show`, `list` and `context` name them as `@ana`, `--json` has `assigned`, and
  the tab completions offer the names. Older versions keep the new line as an unknown key, so the data format keeps
  its version.
- `kb comment ID --as NAME TEXT` writes a comment for a person, as typed, beside whether a person or an agent wrote
  it: its heading in the file says `as NAME`, `show` and the board show it, and `--json` has `as`.
- The kanban app shows the people as round purple chips on the cards, the list rows, the notes and the details, shows
  who a comment speaks for, and filters by them with **People ▾** (`@`) beside **Tags ▾**, or `@name` in the search.
- A time report says, under its table, that tasks which ran at the same time each count their own time, so its task
  rows can add up to more than the total.

### Changed

- **Breaking:** a person no longer runs one task at a time per brain: `kb start` or moving a card to Doing while
  another task of yours runs simply works, and nothing is parked on load. Each task keeps its own sessions, so two
  tasks in Doing at once both count their time, and the rows of a report can add up to more than its total (which
  counts the time once, by the clock). `kanbrain-core` loses `ApiError::DoingFull` and `Brain::person_doing`, gains
  `ApiError::BadName`, the `assigned` fields of `Task`, `NewEntry` and `SearchFilter` and `by` on `Comment`, and
  `Brain::assign`, `unassign` and `add_comment_as`. The agent instructions `kb init` writes no longer say that doing
  is limited for a person; `kb init --all` (which `kb update` runs) brings them up to date. Versions before 0.9.0
  still apply the limit, so update every `kb` and the app that share a brain.

## [0.8.0] - 2026-12-02

### Added

- Dependencies between tasks: `kb block ID BY…` makes a task wait for others (ids here, or `REPO#ID` in another
  repository of the project) and `kb unblock ID BY…` frees it. It's blocked, in a `- blocked by:` line of its file,
  while any of them isn't done. `show` lists what blocks a task and what it blocks, `context` lists blocked tasks
  apart (not as ready) with what blocks them, `--json` gains `blocked_by`, and the board marks a blocked card with a
  lock and the blockers' ids. Older versions keep the line, so nothing is lost.
- `kb await ID URL` records the pull request a task waits on (`kb await ID --clear` removes it): a `- waits on:` line in
  the task's file, which `kb` never checks (no network, no `gh`). `kb context` and `kb show` name it, `waiting on
  [PR #12](URL)`, until the task is done, and `context` (which the session hook runs) tells the agent to check it with
  whatever it has and `kb done` the task once merged. `--json` has `waits_on`. Older versions keep the line as it is.
- Notes can go stale. `kb review ID` marks a note as checked today (`- reviewed: DATE`), `kb retire ID [WHY]` retires
  one that is no longer true (`- retired: DATE`, and why as a comment), and `kb add --note --replaces ID` makes the
  note that takes its place: the old one is retired (`- replaced by: ID`) and linked to it. `kb context` leaves retired
  notes out and marks a note neither created nor reviewed in the last 90 days `· not reviewed since DATE`; `kb show`
  and `--json` carry the fields, and the kanban app greys retired notes and marks the stale ones. Older versions keep
  the new lines in the file as they are.
- Archiving done tasks: `kb archive ID…` and `kb unarchive ID…` write and remove `- archived:` in the done tasks'
  files, which stay where they are. `kb archive --after 30d` (`--after off` stops it; `kb archive` alone says what
  it is) archives by age instead, saved in the brain's new `settings` file, committed with the repository: done tasks
  last changed longer ago count as archived when read, nothing rewritten. Off unless set. `kb list`, `kb context` and
  the board leave archived tasks out (`kb list --archived` and the board's "Show N archived" button, or `F`, bring
  them back); `kb search` and `kb show` still find them, saying `archived`, and `--json` gains `archived`. Older
  versions keep the new line and ignore the setting; the data format's version is unchanged.
- Codex hooks: `kb init` writes `.codex/hooks.json` ([Codex: hooks](https://developers.openai.com/codex/hooks)) when
  the repository has a `.codex/` folder, or with `kb init --agent codex`: `kb context` at the start of a session, and
  `kb hook prompt|stop|edit|tool --codex`, which read Codex's input and answer as it takes (at `Stop` a block that
  continues the turn once; an `apply_patch` of a brain's file is denied). Codex runs project hooks only once they're
  trusted in its `/hooks`, which `init` says. `kb init --all`, `kb update` and `kb deinit` handle them too.

### Changed

- Kanban app: a column is minimized by clicking its name in the header (or `z`), as it is shown again by clicking
  its strip; the `−` button is gone.

## [0.7.6] - 2026-12-02

### Changed

- Kanban app: the project filter lists each project's repositories under it also when it has only one (`kanbrain`,
  then `kanbrain/core`), so a repository can be picked by name; cards and the other lists still say just `kanbrain`.

## [0.7.5] - 2026-12-02

### Added

- `kb search` takes a filter: `--status STATUS` (again for more; tasks only), `--tag TAG` and `--since AGE|DATE`
  (`30d`, `2w`, `12h`, or a local date such as `2026-11-01`: entries changed since then). Words are optional with a
  filter, so `kb search --status done --since 7d` lists what was finished this week.
- Kanban app: a column can be minimized to a narrow strip (its color, count and name) with `−` in its header or `z`
  on a card in it, so the columns in use get the room; in the list layout its section shows only its header. A
  click on the strip, `▸`, or `Z` for every one shows it again; cards dropped on the strip still move there.
  Which columns are minimized is remembered per user in the app's state folder (`kanbrain-app/collapsed-columns`).

### Changed

- `kb search` puts the best matches first: a word found in a title weighs most, then in a tag, the description and
  a comment, added up over the words; then tasks not done, then the newest, as before. A word starting with `--`
  before `--` is now refused as an unknown option instead of searched for (`kb search -- --flag` searches it).

## [0.7.4] - 2026-11-25

### Changed

- Nothing changes for users: a maintenance release of the CI's actions and of a test that failed on slow
  machines.

## [0.7.3] - 2026-11-22

### Added

- `kb context` says what each accepted decision decided (`  decided: …`, the first line of its latest acceptance, cut
  at 120 characters), since a title like "A or B" doesn't, and lists under each task in doing the notes and decisions
  in force linked to it (`  related: …`, three at most, then how many more), so an agent finds what bears on its
  task among more than the newest twenty.

### Changed

- The section `kb init` writes in `CLAUDE.md` / `AGENTS.md` gives notes a bullet of their own, saying what is worth
  one and when to write it (before finishing a task): they were a sentence inside the decisions bullet, and no
  agent wrote any. `kb init --all` brings existing projects up to it.

### Security

- The kanban app is built with `url` 2.5.9, which fixes RUSTSEC-2026-0592 (a stack overflow on nested `blob:`
  URLs). `kb` doesn't use it.

## [0.7.2] - 2026-11-19

### Changed

- The kanban app is built on GPUI from Zed 1.29.2 (it was 1.23.2): it wraps text at the line breaks Unicode
  allows (UAX #14), and no longer pulls in the unmaintained paste crate.

## [0.7.1] - 2026-11-19

### Added

- The kanban app remembers the details' width for the next time it opens, for each person on each computer: in
  `~/.local/state/kanbrain-app` (`$XDG_STATE_HOME/kanbrain-app` if set) on Linux,
  `~/Library/Application Support/kanbrain-app` on macOS and `AppData\Local\kanbrain-app` on Windows, never in a
  brain. The installers' purge deletes it too.

## [0.7.0] - 2026-11-19

### Added

- The kanban app's details, beside the board or list, are made wider or narrower by dragging their left edge, never
  narrower than 320 px, nor so wide the board keeps less than 360; a double-click on the edge puts them back to 420
  px. The width lasts as long as the app runs.

### Changed

- `kb` and kanbrain-core need Rust 1.100 or newer to build (`cargo install kanbrain`); they needed 1.88.
- kanbrain-core 0.7.0 keeps times with jiff rather than chrono, which is unmaintained
  ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)): its public API takes and gives
  `jiff::Timestamp` for `DateTime<Local>`, `jiff::civil` dates and times for chrono's naive ones and
  `jiff::SignedDuration` for `chrono::Duration` (see `docs/decisions/0014-times-with-jiff-not-chrono.md`). Files are
  written and read as before.
- Around a DST change, a time typed by hand in the hour the clocks repeat reads as the first of the two on every
  platform (on Linux and macOS it read as the second), and a report of hours puts both in the row of the first.
- A `TZ` that names no time zone shows times in UTC, where it fell back to the system's setting; on Windows, `TZ` is
  now taken.

### Fixed

- A time typed by hand in a task file within the hour the clocks skip in spring reads, as many minutes past the
  change: the file didn't read.
- A time before standard time zones (in Madrid, before 1901) is written to the second it is: its offset, which had
  seconds, is written to the nearest minute with the time to match, where the time was kept and up to 30 seconds off.

### Security

- rustix is 1.1.6, for [RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486), and pulldown-cmark,
  which renders the app's markdown, 0.13.6, for [RUSTSEC-2026-0433](https://rustsec.org/advisories/RUSTSEC-2026-0433).

## [0.6.8] - 2026-10-30

### Changed

- The kanban app and `kb` keep their pace on a board of 10,000 entries. Measured at 10,000 tasks to do (with 2,000
  done and 2,000 notes), against 0.6.7: the board shows in a third of a second rather than 8.6; a frame (a window move,
  a hover, the clock's tick) takes 3 ms rather than 169, as with 1,000; a search key 7 ms rather than 3 s; the link
  picker 4 ms a frame rather than 877; a file another program changed is taken in within 30 ms rather than 98; `kb
  show` and `kb context` 38 ms rather than 54, `kb comment` 48 rather than 100 (on a spinning disk, most of it the
  write's flush).
- The kanban app draws only the rows in view and near it, in the board's columns, the list layout, the notes and
  decisions lists, the pickers, the form's lists, the command palette and the dropdowns, with one empty box of their
  height for each run of the others. It keeps every row's height once laid out, and the view stays on the row it shows
  as rows above it are laid out. GPUI draws the window again on each step of a move, which on Windows and X11 desktops
  (KDE's, for one) made a long board lag behind the pointer: such a step now draws only what's in view.
- The kanban app works out its columns, their counts, each entry's related entries, the tags in use and the tasks
  waiting for an answer once per change, not on every frame, and finds an entry by its id directly.
- The kanban app looks for changes on disk away from the window, and reads again only the files that changed.
- `kb` reads a brain's files side by side, and a command that changes one entry alone (`comment`, `ask`, `describe`,
  a move to a status other than doing, `wait`) reads only that entry's file. It fixes nothing else in the brain then:
  the next command that reads every entry does (see `docs/data-format.md`).

### Fixed

- The kanban app no longer saves over a file another program changed or deleted since the app read it (an editor
  writing over it in place): it says so, and shows the file as it is now.

### Security

- pulldown-cmark, which renders the app's markdown, is 0.13.5, for
  [RUSTSEC-2026-0414](https://rustsec.org/advisories/RUSTSEC-2026-0414).

## [0.6.7] - 2026-10-28

### Added

- The kanban app's project filter shows several projects at once, as the tag filter does with tags: **Project ▾**
  (`P`) stays open and each row picked is shown too, or no longer if picked again; **All** takes them all out. The
  central brain, projects and repositories mix; a project picked takes its repositories' place, and a repository its
  project's. The button names what's shown (`Projects: shop, blog`); the project's description and Manage project
  show with one project shown.

## [0.6.6] - 2026-10-23

### Changed

- The section `kb init` writes asks agents to link what they cite (official documentation, a pull request, a CI
  run) as a markdown link, `[title](URL)`, never a bare URL.
- It asks them to name several entries apart, `#1, #2 and web#3`, never joined by `/`.

### Fixed

- The kanban app draws a bare URL in a description, comment or question, `https://docs.python.org/3/`, as a link that
  opens it, as GitHub's markdown does: an agent cited its documentation that way and it couldn't be opened.
- References listed with slashes, `#1/#2/api#3`, are each a link: only the first was, the rest read as a path's. After
  `PR` or `issue` the whole list stays numbers (`PR #38/#39`).

## [0.6.5] - 2026-10-23

### Added

- The kanban app draws references to entries in descriptions, comments, questions and Manage project's texts, `#12`
  and `api#3` (an entry of the project's repository `api`; `api #3` and `shop/api #3` too, as the app names
  entries), as links that open that task, note or decision; a project's description, no one repository's, names them
  only as `api#3`. Only in prose and only to an entry that's there: in code, inside a link, in a URL, or after `PR`,
  `issue`, `MR` or pull/merge request they stay text.

### Changed

- The "Project memory" section `kb init` writes into `CLAUDE.md` and `AGENTS.md` asks agents to work from official
  documentation, at the version the repository pins, always basing what they do and write on it, to link the page a
  description, decision, note or comment rests on, and to say so where there's no official documentation; and to
  name entries plainly as `#12`, or `REPO#12` in another repository of the project, which the board makes links.
  `kb init --all`, which the installers and `kb update` run, rewrites it in every registered repository.

## [0.6.4] - 2026-10-19

### Changed

- The kanban app shows a column's scrollbar only while the pointer is over that column (its header too), and the
  board's only while it's over the board; a thumb being dragged stays until it's let go.
- The "Project memory" section `kb init` writes into `CLAUDE.md` and `AGENTS.md` asks agents to close every turn
  that changed the repository on the board: the change on a task they started (created then if they skipped it), the
  turn's work commented there, and a finished task done; a task whose work goes through a pull request stays in Doing
  until every check has passed and it's merged; and no task done without its evidence commented first (the tests or
  checks run and their result, or what shows it works); one that couldn't be checked is asked of the user (`kb ask`,
  which parks it waiting for the answer), saying what's left to check and how. `kb init --all`, which the installers and `kb update` run, rewrites it
  in every registered repository.
- `kb context` asks for a repository's role before other work, from the README and manifests, as it does for the
  project's description.

## [0.6.3] - 2026-10-19

### Added

- `kb completions powershell`: tab completion in PowerShell (5.1 and 7, on Windows, Linux and macOS), as bash, zsh
  and fish have it, each id's title as its tooltip. Load it from `$PROFILE` with
  `kb completions powershell | Out-String | Invoke-Expression`. A project with a space, or a tag or project holding a
  character PowerShell reads otherwise (`$`, quotes, the typographic ones `‘ ’ ‚ ‛ “ ” „` too, brackets, wildcards
  `* ?`, a leading dash `– — ―` it reads as `-`…), comes in single quotes, each single quote doubled. Windows
  PowerShell 5.1 completes no word starting with a single `-` (a tag to take off), which it takes for a parameter.
- `kanbrain-core`, for code built on it: `model::Comment::first_line`, `model::Task::doing_by(Author)` and
  `model::Task::waits_for_answer`; `store::Store::load_entries`, with each file skipped as a `store::Skipped` and why
  (`store::SkipReason`); `cli::Step` and `cli::StepKind`, what `cli::init_steps`, `cli::rename_project_steps`,
  `cli::rename_repo_steps`, `cli::move_repo_steps`, `cli::remove_repo_steps` and `cli::remove_project_steps` return;
  `cli::update::update_program` and `cli::update::cargo_update_command`.
- The kanban app selects the text it shows with the mouse, to copy with `ctrl+c` (`cmd+c` on macOS) and, on Linux,
  the primary selection: the details (title, tags, the question, description, comments, the thread's changes, history,
  times), Manage project's descriptions and folders, a delete's confirmation, a merge's lines and the status bar's
  message. Drag, double-click a word, triple-click a paragraph, `shift`+click to extend; a click elsewhere drops it. A
  drag runs across one text's paragraphs, list items and code lines, not into the next comment, and copies them as
  shown, without the markdown, on lines of their own. Links still open with a click, a field's selection is copied
  first, and cards and list rows still drag rather than select.
- The kanban app's board shows scrollbars where it scrolls: one beside a column whose cards don't all show, one under
  the columns when the window is too narrow for them. Drag the thumb to scroll; a press beside it jumps there.

### Changed

- The kanban app has no bar of running tasks above the columns, which take its row: the running tasks show in Doing,
  each card with its clock (`p` or a drag parks it), and "■ Idle" said what an empty Doing does; with one project
  shown, an empty Doing says that **All** shows what runs elsewhere. Today's total and, while a task of yours runs,
  **Park & quit** (`Q`) end the projects row, after **+ Add project**.
- The kanban app's new / edit form shows the tags as chips in their colors, each with × to take it off, instead of
  text: a comma or space after a tag typed, or picking one from the list, adds it as a chip.
- A Claude Code hook is kanbrain's, for `kb init`, `kb context` and `kb deinit` to update or take out, only as `init`
  writes it (`kb hook tool`) or with `kb` given by a plain path: letters (`é` too), digits and `_ . / : -`, a leading
  `~/` in bash, and in quotes also spaces and `( )` (`'/Users/John Doe/bin/kb' hook tool`). A Windows path's `\`s
  only in `'…'` for bash (`'C:\Users\John Doe\AppData\Local\Programs\kanbrain\kb.exe' hook tool`), or after `& `
  under `"shell": "powershell"`; or the exec form (`"command"` the path, `"args"` the arguments). Anything else is
  the user's. One that looks like kanbrain's (`kb` followed by the hook's words anywhere in it: variables set before
  it, another command, a `$`, other quotes) gets none of kanbrain's beside it: `init` says so, to replace it or add
  kanbrain's by hand, and `deinit` leaves it and says to remove it.

### Deprecated

- `kanbrain-core`, for code built on it: `Brain::change_status`, `Brain::comment` and `Brain::describe`, which nothing
  in kanbrain calls any more: `Brain::set_status`, `Brain::add_comment` and `Brain::set_description` do the same.
  `cli::update::update`, which always said `kb`: `cli::update::update_program` names the program running.
  `store::Store::load`, whose warnings are text: `Store::load_entries` gives each file skipped as a `Skipped`, with
  why (`SkipReason`), and says it the same way.
  `cli::init`, `cli::rename_project`, `cli::rename_repo`, `cli::move_repo`, `cli::remove_repo` and
  `cli::remove_project`, which return text: their `_steps` versions give each line as a `Step`, with what it was
  (`StepKind`: a move, links dropped, the tasks deleted…), and say it the same way.

### Fixed

- `kanbrain update`, the app's command line, names itself: `kanbrain X.Y.Z is the latest release`, and installed with
  cargo, `cargo install --locked --git https://github.com/singudotdev/kanbrain --tag vX.Y.Z kanbrain-app && kanbrain
  init --all`, the release it found. It said `kb`, and to run `cargo install kanbrain`, which installs the command
  line, not the app. The app's **Update to X.Y.Z** gives the same command, where it said to "update it the same way".
- `kb report --tag a,b` is refused with the error `kb list --tag a,b` gives: it counted only the first tag's
  tasks, without a word.
- `kb init --all`, so `kb update`, writes nothing into a repository whose `.brain/` a newer kanbrain wrote, which it
  says it leaves alone: it still rewrote that repository's `.brain/project.md` (a project or repository renamed, a
  card on an old project name), its `CLAUDE.md` / `AGENTS.md` section and its Claude Code hooks. Renaming its project
  (there or with `kb project rename`) renames it in the registry and says its card keeps the old name until
  `kb update`. `kb init` in such a repository is refused before anything is written, saying to update. A repository
  whose name `init --all` would fix keeps it, said, while another of its project is such a one: renaming it rewrote
  its card and some siblings' links, then failed on that one, and `init --all` stopped there, so `kb update` failed.
  `kb project repo`, `kb project move`, `kb project remove`, `kb deinit`, `kb init NAME` (a move) and the app's
  Manage project refuse the same way, before anything is written, when the repository's or a sibling's brain is one.
- The kanban app started from the Start Menu, Finder or a desktop's launcher, without a console (on Windows it never
  has one), says an error before the board opens in a small window titled "kanbrain couldn't open", with Copy (the
  message, for a bug report) and Close (or Enter, Esc), and exits with a failing code: running as root, a relative
  `KANBRAIN_DIR`, or a brain it can't read or a newer kanbrain wrote only went to stderr, so the app just didn't open;
  a board's window that can't open said it on stderr only and exited with 0. The error still goes to stderr too;
  `kanbrain` with arguments, the command line, is unchanged. The release smoke checks fail on that window or that
  error.
- The kanban app on Linux and FreeBSD without a display (over ssh, under `sudo -u other`, no `WAYLAND_DISPLAY` or
  `DISPLAY`) exits with a failing code and says on stderr only to run it from the desktop session: GPUI ran
  headless, the board's window unseen, and the app never ended. A display named but dead fails the same way, saying
  so: a `WAYLAND_DISPLAY` nothing answers at (or with no `XDG_RUNTIME_DIR` for it) says to unset it to use X11, a
  `DISPLAY` with no X server there says `no X server at DISPLAY=…`; GPUI panicked (exit 101), on X11 only after a
  TCP timeout of minutes. A display that refuses the app later (X authorization) exits with a failing code and
  GPUI's reason instead of a panic. The Linux smoke check runs the app with none, a dead `WAYLAND_DISPLAY` and a
  dead `DISPLAY`.
- `kb init` and `kb context` no longer add a second copy of a hook that runs `kb` at a quoted path with spaces
  beside it, and `kb deinit` takes it out with the rest. `kb deinit` (and `--purge`) takes only kanbrain's hooks out
  of a matcher group in `.claude/settings.local.json`, keeping a hook of the user's in the same `hooks` list, and the
  group unless kanbrain's were all it held: it took the whole group out, the user's hooks with it, and a hook of the
  user's that only looks like kanbrain's (`true&&/usr/bin/kb hook tool`, `kb.sh hook tool`,
  `KANBRAIN_DIR=… kb context`) too.
- In a window smaller than the kanban app's board, the mouse wheel scrolled the column under the pointer and the
  board sideways at once. The vertical wheel now scrolls only the column, a horizontal wheel or `shift`+wheel only
  the board; a touchpad scrolls each way its fingers go, a slanting swipe both.
- `KANBRAIN_DIR` set but empty counts as unset, the platform data folder: `kb` or the kanban app wrote `format` into
  whatever folder it ran in, and the command then failed (`reading …: No such file or directory`). A relative one is
  refused with an error naming it, as it named another central brain from each folder `kb` ran in, hooks included; on
  Windows `\todo` and `D:todo` are relative too. One starting with `~`, which only a shell expands (not inside quotes,
  nor in a systemd environment.d file), says so. `install.sh --purge` and `install.ps1`'s purge refuse a relative one
  the same way.
- `kb update` on Windows prints the install folder in single quotes in the PowerShell command it gives: in double
  quotes, a `$` or a backtick in the folder's name was expanded, so the update went elsewhere. A typographic single
  quote (`‘ ’ ‚ ‛`) in the folder's name, which PowerShell also reads as one, no longer breaks the app's update on
  Windows either.
- `kb init` keeps the line endings of a CRLF `CLAUDE.md` / `AGENTS.md` (git's `core.autocrlf` on Windows): it wrote
  the section with LF and left the CRLF after its end marker, so once git checked the file out again as CRLF (a
  clone, a pull touching it), `init` and `init --all` said it updated the file and rewrote it with mixed line endings
  and one more blank line. The section, and the blank line before it, now go in with the line break of the text
  around it, so a second `init` leaves the file unchanged; a section an older kanbrain wrote that way is mended to
  CRLF, its stray blank line taken out. `kb deinit` takes the section out of a CRLF file without leaving a `\r` or a
  blank line, and removes a file left holding only a byte order mark, which `init` no longer follows with two blank
  lines.
- On Windows, a `kb` command or the app no longer fails when an antivirus, the search indexer or an editor has a
  brain's file open just as it's replaced or deleted (`Access is denied`, `being used by another process`): the
  rename or delete is tried again for up to about 1.3 seconds.
- The kanban app no longer loses what `kb` changed in an open form or editor ("#1's status changed on disk"), nor a
  file it found skipped, when the save or action it read for takes over a second, on a slow disk or a busy machine:
  it's said beside that action's message for the whole key or click, not for a second.
- On Windows, `kb init` registers a repository in `projects.md` as `C:\code\api\.brain` (a share's as
  `\\server\share\…`), not the `\\?\C:\…` canonicalizing gives, which `projects.md`, `kb`'s output and the
  kanban app showed. The prefix stays where the plain path would name something else (a name ending in a dot or
  space, a device name such as `con`, `con.tar.gz`, `COM¹` or `CONIN$`, more than `MAX_PATH`). A registry an earlier
  kanbrain wrote with the prefix reads plain, and is written without it the next time `kb` writes `projects.md`
  (`init`, `deinit`, a move or rename). `kb init` refuses a folder whose path isn't valid Unicode, which
  `projects.md`, a UTF-8 file, can't hold, also when reached through a link: it used to register a garbled path,
  naming another folder.

## [0.6.2] - 2026-10-16

### Added

- The kanban app's editor merges what `kb` changed in a description, comment, project description or role while it
  was open, line by line: lines only one side changed take that change, as do changes that only touch (a line edited
  and one added after it), and the save goes on (`description saved, merged with the change made meanwhile`). Lines
  both changed stop the save and show as conflicts in the editor's place, yours beside theirs (a description's under
  who changed it and when): `m`, `t` and `b` (or a click) take yours, theirs or both, **Yours for the rest** (`esc`)
  takes yours where nothing's picked, and **Use the result** (`enter`) puts the merged text in the editor to look over
  and save. `kb` changing the text again while they're picked merges them again. It stopped at any change, for saving
  again to replace it all.
- A save that stops after **Tell the agent?** was answered asks it again with the note typed.
- The edit form shows under the title the one `kb` gave while you changed it too, who gave it and when; **Use it**
  (`ctrl+t`) takes it.

## [0.6.1] - 2026-10-16

### Fixed

- Pasting a text with line breaks into a one-line field (a title, tags, a search) joins its lines with one space, as
  `kb add` does: a blank line or a line's spaces at a break left two or more. A break at either end of the paste still
  parts it from the text beside it.
- Deleting a comment in the kanban app deletes the one it asked about, wherever it is by then: one deleted before it
  meanwhile (another window, a pull) made it delete the next. If that comment was edited or deleted meanwhile,
  nothing is deleted, and the status bar says so.
- A save that stops over what `kb` changed, right after the app said what changed on disk, says it once: what else
  that read found stays (`#1's description changed meanwhile: … · #1's status changed on disk`).
- A one-line field opened again starts at its start, not scrolled where it was left the last time.
- fish offers `--tag` only after `add`, `list` and `report`; it came after `kb tag ID -` too.
- `kb hook edit` refuses an agent's write to a central `.md` file `kb` can't read, which it reports as a broken entry,
  and reads no file of the central brain but a top-level `.md` it's asked about.

## [0.6.0] - 2026-10-16

### Added

- Entries log who changed their title, tags, related entries or description, and when, in a new `## Activity`
  section of their file (`Task::activity`, `model::Activity`, `Changed`): a title with what it was and became, tags
  and related entries as what was added and removed (`+ux -bug`, `+5 -shop-api#3`), a description as changed. A
  relation is logged on both entries; one with another repository's entry, on the entry whose file keeps the link.
  Deleting or moving an entry logs nothing.
- The kanban app's details list each change among the comments, by time: `An agent changed the title from "Fix
  login" to "Fix login 500"`, `You added the tag #prod`.
- `kb show` lists the latest 10 changes with the comments (`Comments and changes`, `(latest 10 of N changes)`);
  `--json` gives them all in `activity` (`changed`, `from`, `to`, `added`, `removed`, `author`).
- `kb tag OLD NEW` renames a tag in every entry that has it, giving the new tag the old one's color, and lists them
  (`--json`: their summaries). A tag named as an entry's id is written `#5`: `kb tag 5 ui` is refused, saying to
  write `kb tag 5 +ui` to tag entry 5 or `kb tag '#5' ui` to rename the tag.
- `e2e/update.sh`, run by CI's upgrade job: every released `kb update` installs this build, served as the latest
  release by a stand-in `curl`, and this build reads the brains it wrote.

### Changed

- **Breaking:** for `kanbrain-core`'s Rust API only, `model::Task` has an `activity` field, and `Task`, `Comment`,
  `StatusChange`, `Session`, `Unknown`, `Activity`, `Changed`, `api::ApiError` and the JSON shapes in `api::json`
  are `#[non_exhaustive]`, so a field or variant added later isn't breaking. Outside the crate, build them with
  `Task::new`, `Comment::new` and `Activity::new`, change entries with `Task::set_title`, `set_tags`,
  `set_description`, `relate` and `log` (which log), and give a `match` on `ApiError` a `_` arm. `kb`, the app and
  the data need nothing migrated: the data format stays 1, a file without `## Activity` reads as one with nothing
  logged, and every released version keeps the section, writing it back, on the same brain
  ([ADR 3](docs/decisions/0003-entries-log-their-changes-in-an-activity-section.md)).

## [0.5.2] - 2026-10-16

### Added

- Claude Code hook `kb hook tool` (`PreToolUse`, every tool; `claude::HOOKS`, `hook::tell_of_comments`): an agent
  working on a task you commented on since its last comment there is told, with each step, to `kb show` it and
  `kb comment` what it'll do about it, until it does. Context, never a block; it only reads the brain (about a
  millisecond; 6 ms with 500 entries).
- The kanban app asks **Tell the agent?** when saving the form, the description or a comment of a task an agent has
  in doing (`Mode::Tell`, `Telling`, `Board::tell_agent`): `enter` saves and adds your comment saying what changed,
  with an optional note (`Changed the title and tags: …`); `ctrl+enter` just saves; `esc` goes back. One undo takes
  both back.
- `kb context` brings a project's Claude Code hooks up to date where kanbrain's are already there
  (`claude::update_hooks`), so a release's new hook reaches every project with its next session.

### Changed

- `kb init`, `kb deinit` and `kb context` take a hook that runs `kb` by its path or with variables set before it
  (`KANBRAIN_DIR=… kb context`) as kanbrain's, instead of adding it again; one that runs `kb` after another command
  (`cd x && kb …`) is left as the user's.
- `kb hook stop` reminds an agent of a task it started and left uncommented even after the user commented on it:
  only the agent's own comments say where it stands (`hook::uncommented`).

## [0.5.1] - 2026-10-16

### Added

- The kanban app's edit form and text editor say, as soon as it happens, that `kb` changed what they edit while open:
  their title reads `· changed on disk` until closed, and the status bar says what (`#1's title and status changed on
  disk`). The form counts its entry's title, tags, related entries and status; the editor its text (a comment moved
  to its place included), the task's status and, rejecting or accepting, the decision's verdict, not new comments
  (`Board::after_load`, `Edit::changed_on_disk`, `Form::changed_on_disk`). What a read finds (this, or a file
  skipped) is said once, so the key that read for doesn't replace it: its message goes beside it (`#1 saved · #1's
  status changed on disk`; `Board::notify_found`).
- Opening the edit form, the description or a comment of a task an agent has in doing says so in the status bar
  (`#1 is being worked on by an agent`): what's saved may cross what it writes next. It only warns; a new comment, how
  to tell the agent, doesn't (`Board::say_agent_working`).

### Changed

- The section `kb init` writes in `CLAUDE.md`/`AGENTS.md` (`init::SECTION`) tells agents to give a pull request,
  issue, CI run, commit or page named in a comment or body its link (`[PR #39](URL)`, not just `PR #39`), so it opens
  from the board; `kb update` brings it to every project (`init --all`), `kb init` to one.

### Fixed

- A dialog the kanban app closes because its entry is gone names it with its repository when several are shown, and
  says it may have moved: `closed: shop/api #1 is gone, deleted or moved meanwhile` (it said `#1 was deleted
  meanwhile`, also after a `kb move`).
- The kanban app's text editor doesn't replace unseen what `kb` wrote while it was open: a description (an agent's
  `kb describe`), comment, project description or repository role that changed meanwhile stops the save, the editor
  left open with the text typed and the status bar saying so (`… changed meanwhile: save again to replace it with
  yours, ctrl+d to keep it`); saved again with nothing newer there, it replaces it (`Edit::base`). It replaced it,
  unsaid, even with nothing typed but put back. A comment isn't saved over another that a deletion meanwhile put at
  its place, though written in the same second with the same text: with the entry's other comments not as the
  editor found them (but for new ones after them), the save stops for good (`… comments changed around this one
  meanwhile`; `Edit::comments`, `Board::same_comment`), and the editor's title names the comment it opened. The edit
  form does the same for a title both changed (`… title changed meanwhile, to “…”`), which v0.5.0 replaced.
- The kanban app's reject and accept-with-a-comment editor doesn't overturn unseen a verdict `kb` gave while it was
  open: it flipped a decision an agent's `kb accept` accepted meanwhile to rejected, saying only `#N rejected`. The save
  stops and says so (`#N was accepted meanwhile: save again to reject it anyway, ctrl+d to leave it`); given the
  verdict being written, it stops for good (`… copy your reason, then ctrl+d`), where it dropped the reason or
  comment unsaid while saying `#N rejected` (`Edit::decision`).

## [0.5.0] - 2026-10-15

### Added

- `kb tag ID +TAG|-TAG…` adds tags to an entry or removes them, in order, as the kanban app's form saves them
  (`Brain::update`, tag colors included); tags already so write nothing and say `nothing changed` on stderr
  (`cli::entries::retag`). With `--json`, and tab completion of `+TAG` and `-TAG` in bash, zsh and fish. The agents'
  section names it (`init --all`).
- `kb rename ID TITLE…` replaces an entry's title, as the kanban app's form saves it (`Brain::update`: on one line,
  its file renamed after it); the same title writes nothing and says `nothing changed` on stderr
  (`cli::entries::retitle`). With `--json`, `--` before a title that starts with `--`, and tab completion of the id.
  The agents' section names it (`init --all`).

### Changed

- **Breaking:** for `kanbrain-core`'s Rust API only, what the command line parses to is `#[non_exhaustive]`:
  `cli::Command`, `cli::EntryCommand`, `cli::ProjectChange`, `cli::ProjectPart`, `cli::TagChange` and `cli::Text`
  and each of their variants, `cli::EntryArgs`, `cli::AddArgs`, `cli::ListArgs` and `cli::ReportArgs`. A new
  command, or a new option of one, is no longer a breaking change of the crate; outside it, a `match` on them needs
  `_` and `..`, and only the crate builds them. `kb`, the kanban app and the data are unchanged, and nothing needs
  migrating.

### Fixed

- Fish's tab completion goes by the command, the first word after `kb` that isn't an option, as bash's and zsh's do
  (`__kb_words`, `__kb_using` in `kb completions fish`): it went by any word on the line, so `kb project rename `,
  `kb list todo ` or `kb add Fix the show ` offered ids, `kb project describe ` the project's words again, and
  `kb --project central ` no command. `kb report ` offers the periods, which were offered as `--save`'s value.
- The kanban app's edit form saves only what was changed in it, over the entry as it is then (`Form::opened`,
  `form::merged`): a title, tags or related entries that `kb` changed while it was open (`kb rename`, `kb tag`,
  `kb link`) were written back as the form had found them, even saved untouched. Tags and related entries edited
  in it keep those added elsewhere meanwhile, without those taken out; an edited title replaces the one `kb` gave
  it.
- A lone carriage return (`\r`, as `kb add "$(printf 'a\rb')"` gives) is a line break in a title, as markdown
  reads it: it becomes a space like a line feed does, typed (`model::one_line`), pasted into the kanban app
  (`LineInput::insert`, which dropped it) or already in a file (`Task::from_markdown`). It was kept, so the file's
  `# ` line read as two lines to markdown, and `kb list` printed it raw. A project name with one is refused, as
  with a line feed (`projects::check_name`); `kb init --all`, which `kb update` runs, renames one an older version
  registered, its `\r` made a `-` (`cli::init::rename_unreachable_projects`).

## [0.4.2] - 2026-10-15

### Added

- A fourth Claude Code hook, `kb hook edit` (`PreToolUse` on `Edit|Write|MultiEdit`, `cli::claude::HOOKS`): an agent
  about to write a brain's file, anything in a project's `.brain/` or kanbrain's own in the central brain (its
  entries, `tags.md`, `projects.md`, `last-id`, `format`, `projects/`, `reports/`; not a notes vault's other notes),
  also through a link, `~` or `..`, is refused (`permissionDecision: deny`) and told to make the change with `kb`, or
  tell the user what to change (`cli::hook::refuse_brain_write`). Writing the files itself skipped the brain's lock,
  the numbering of new entries and the format. `kb update` adds it to every project (`init --all`).

### Fixed

- A one-line field of the kanban app (a title, a search box, a name) scrolls sideways to keep the cursor in view: a
  line longer than the field was typed past its edge, unseen (`caret::keep_in_view`, `widgets::FieldScrolls`).
- Pasting into or cutting from the kanban app's form's tags field highlights its list as typing does
  (`Board::retag`, `Board::tag_highlight`): a highlight left from before could be picked by enter instead of what
  was pasted.
- The kanban app's form keeps its tags list's highlight on the same tag when the list reloads (`Form::tag_sel` holds
  the tag, not its row), and a click puts the tag clicked (`Board::choose_form_tag`): a tag another program added
  ahead of it moved the rows, and enter or the click picked another one.
- The kanban app holds the lock of a brain it finds while it acts, as of every other: a project registered
  meanwhile was read, and could be written to, without it, so a `kb` run then could write over it or be written
  over. Its lock is taken after catching up, and every brain read again under the locks
  (`Board::lock_found_brains`).
- `f` acts on the kanban app's board only: on the notes or decisions it showed every done task, or only the latest,
  on the board, unseen (`keys::ACTIONS`, `Tabs::Board`; `When::OnBoard` is gone, as nothing checked it on a key).

## [0.4.1] - 2026-10-14

### Added

- The kanban app's form picks tags from a list: in the tags field, the tags in use by entries of its kind drop down
  with how many use each (`Board::form_tags`), those it holds left out, filtered by the tag being typed
  (`Form::typed_tag`) as the dropdowns filter, the first starting with it highlighted. A click, or `↓` `↑` and
  `enter`, puts one in its place (`Form::put_tag`); with none highlighted, `enter` saves; a line says when none
  matches: the tag will be a new one. It replaces the chips of the tags in use under the field.

### Changed

- The kanban app's buttons and menu entries drop the trailing ellipsis: **Rename**, **Move**, **Remove**, **Remove
  project**, **Link**, **Answer**, **Accept with a comment**, **Reject**, **Move to project**, **Delete**, **Edit or
  delete a comment**.
- The kanban app's dropdowns, pickers and right-click menu draw a line between rows, as the list view does
  (`dropdown::list`, `menu::draw`), and a dialog's list sits in a bordered box (`dialogs::list_box`): the link
  picker, comments, which project and the command palette now too.

### Fixed

- `kb init --all` (run by the installer and `kb update`) renames a registry's only project named `Central`, or one
  with `:` or `/`, instead of panicking (`rename_unreachable_projects`).
- An entry file that doesn't parse (a sync conflict's, a hand edit's) is no longer lost: saving another entry over
  its name is refused (`Store::save`), and a new entry never takes its id (`Brain::take_id` counts the files there).
- The kanban app: a ctrl+letter does nothing outside the editor, where `ctrl+d` discarded the edit and a second one
  moved the selected task to Done (`Board::key`); a dialog on an entry another program deleted closes, saying so,
  instead of taking the keys unseen (`Mode::entry`, `after_load`); a dragged card is dropped on its own brain, found
  by folder, though a reload reordered the brains meanwhile (`Board::drop_dragged`).
- `kb init`'s message and `docs/agents.md` say the `Stop` hook reminds an agent to describe the project, as it does,
  rather than holding the turn.

## [0.4.0] - 2026-10-14

### Added

- A key for every button of the kanban app: `N` edits the repository's role, `C` lists the entry's comments to edit
  or delete one, `ctrl+d` discards the editor's changes, `shift+tab` goes back a tab or a form field, and Manage
  project's buttons have keys, on the repository `↑` `↓` highlight.
- `kb show --json` lists the other repositories' entries linking to it, in `repo_linked_from`.
- `--` ends a text's options: every word after it is the text (`kb comment 3 -- use --json`).

### Changed

- The kanban app embeds its fonts, IBM Plex Sans and Lilex: bold and italic now show on Linux, and the editor and
  code are monospace on every platform.
- A tag shows in one color all over the app, though several brains color it.
- Time under a minute shows as `<1m`, not `0m`, which now means none.
- `kb list` marks a task waiting for an answer and a decision proposed or rejected, as `kb context` does.
- A command-line error is followed by that command's usage only, not every command's; `kb COMMAND --help` and
  `kb help COMMAND` print it.
- `--project` takes a name in any case when only one project or repository has it, and `central` in any case; a
  project of several repositories alone is told to name one, not that it doesn't exist.
- `kanbrain-core`, for code built on it: `model::Comment` has an `answer` field and `cli::ProjectChange::Rename` a
  second one, `true` for a name given after `--`. Build a `Comment` with `Comment::new`, then `..` for the rest.
- `kb` refuses what 0.3.5 took, saying what to type instead: `kb project rename OLD NEW` (now
  `kb project rename -- OLD NEW`), a project or repository name starting with `-`, a project called `Central` in any
  case, several tags after one `kb list --tag`, a word `kb link` can't read as a link, `kb search` without words,
  `kb reject` without why, an empty stdin for `-`, and `kb init` where the path has a line break or in the central
  brain. `kb init --all`, which `kb update` runs, renames the projects and repositories already registered under such
  names; until then, `kb init` in one of their repositories says to run it.

### Fixed

- Several `kb init`s at once all keep their repository in the list of projects; before, one could drop another's.
- `kb project` no longer can freeze with the kanban app open, each waiting for the other's write lock.
- The kanban app no longer misses a change an agent makes while it reloads, including in a repository just added.
- A command reading its text from stdin (`kb comment 3 -`) no longer holds up other `kb` commands and the app while
  it waits for the input.
- `kb wait` and `kb report` take the brain's write lock while opening it, since opening may fix files.
- Every write is flushed to disk under a temporary name of its own before taking the file's place; one a crash
  leaves behind is deleted later, and uninstalling with `--purge` deletes them too.
- A sync tool's conflict copy of an entry gets the next free id, instead of sharing the original's: commands meant
  for one reached the other, and saving the copy could overwrite the original.
- `kb update` and `--project` no longer recreate the `.brain/` folder of a repository deleted by hand:
  `--project` says to take it out with `kb --project NAME deinit`.
- `kb status` still shows the other brains when one can't be read, and a `format` file saying `0` is an error
  rather than a crash.
- Brains in the temporary folder, as tests make, leave nothing in its cache once they're gone.
- The kanban app:
  - the board scrolls sideways to the selected card's column instead of hiding the Done column under the details,
    also when the details open on it;
  - a card's question wraps within the card instead of being cut at its edge, and a long title or question is cut at
    a word's end;
  - Manage project's editors and adding a repository from it ("Add a repository to PROJECT") go back to it, on the
    repository it was on, and it keeps the highlighted repository, its top and its keys in view;
  - the status bar shows messages without backticks; an editor whose text is back to what it was no longer reads
    as changed, nor says it was saved; answering an agent says the answer was sent;
  - a note or decision of headings alone previews its first heading, and the delete dialogs say what will be removed;
  - a calendar day of several sessions spans from the first, beside their total;
  - a dialog left open follows its project when another is added or removed;
  - a button's tooltip names its key only where the key does the same;
  - the `#tag` filter matches as `kb search` does;
  - an empty `$VISUAL` falls back to `$EDITOR`;
  - running tasks keep their place in the top bar, which wraps alike on every tab;
  - the notes and decisions lists line up across brains, preview without markdown and say `1 note`;
  - an empty column says when the search hides its tasks, and saving a form without a title says so under it;
  - a move's message names the repository when several are shown, and answering an agent says the answer was sent;
  - Manage project stays open after taking one of several repositories out, and its remove dialog speaks of what it
    removes;
  - the board's list view lines its titles up across brains;
  - a shown project taken out from the command line falls back to All, not a blank scope;
  - a comment's Edit and Delete stay inside the details, the New button keeps one width so the top bar wraps alike,
    the project's line in the bar is plain text, and the link picker's highlight follows the entry it links;
  - moves, deletes and verdicts name the entry's repository when several are shown, `u` says when it redoes, and
    Unlink and delete tasks says what it deleted;
  - a renamed project stays shown, a new task that can't start says why, saving the title and tags says so, `C`
    without comments says how to add one, long lists say what's hidden above, and dialogs name the repository;
  - the calendar's month names each entry's project when several are shown;
  - quiet buttons have an outline, so they no longer look like plain text;
  - a repository renamed with `kb project repo` and a shown project renamed from the command line show under their
    new names; saving the form unchanged no longer rewrites the entry nor says it was saved;
  - long titles in the calendar's week end with an ellipsis instead of being cut mid-letter, and its moves stay in
    their column; a running task's row in the list view lines up with the others; the move dialog, the edit
    form and the comments list name the repository;
  - it redraws only when something on it changes with time, not twice a second while idle.
- `kb update` and the app's update run the latest release's installer, not the one on `main`.
- New tags get the same color whatever build of kanbrain picks it.
- `kb list --json` prints on one line, like every other command's JSON; `kb list` with nothing to show says so, gives
  a conflict copy its own id before listing it, and `kb search` asks for words rather than listing everything.
- Shell completions offer every `kb project` subcommand, `deinit --purge`, `init --repo` and `wait --timeout`, only
  the project names `--project` takes, and open tasks' ids first.
- Errors name their command once (`reject needs why`, `propose needs the decision's title`) and a bad id without the
  parser's words, `kb wait` on a note gives no status, counts say `1 session` and `1 entry`, ages say `<1m`, `kb
  update` names agents' tasks as `kb status` does, `kb init --all` says "more" only after others it listed, and moving
  or removing a repository says what happens to its notes and tasks.
- `kb --help` names every command that takes `--json`.
- A status move or a verdict that changes nothing says so on stderr.
- Moving a repository says so first, by the name it had, keeps a name of its own (or says why it can't), and when it
  was its project's last, takes the project's description to the new one if that has none (or says it's dropped),
  and removes the old card.
- `kb project remove` no longer says the card stays before removing it; a merged report names tasks `api #3`.
- `install.sh` takes `KANBRAIN_UNINSTALL`, `KANBRAIN_PURGE` and `KANBRAIN_YES` as `install.ps1` does, and cancelling
  a purge is no longer an error; `install.ps1` installs the second app at the version asked for.
- Data that could be lost no longer is:
  - on macOS and Windows, saving an entry whose file was renamed only in case deleted it;
  - a file an editor saved with a byte-order mark lost its title;
  - links to an entry whose file didn't parse, or to one a repository's older branch doesn't have, were dropped;
  - a title with line breaks made its entry unreadable; such files read again;
  - projects whose names slug alike (`my_app` and `my-app`, `Shop` and `shop`, any two in another script) shared
    one card, each overwriting the other's description;
  - `--purge` deleted files of your own named like kanbrain's (`2024-01-15.md` in a vault), followed a linked data
    folder only part way, and took `$HOME//` for a data folder.
- A `tags.md` color of other characters no longer crashes every command; the largest id no longer wraps to 0.
- An agent's `accept` or `reject` answers the task that asked about the decision; one asking something else keeps
  waiting. `kb wait` returns the answer even when the task was moved right after it, and no longer takes a task
  retitled while it waits for a deleted one.
- `describe -` and `project describe|notes -` with nothing on stdin are refused instead of wiping the text; a word
  `link` can't read is refused instead of dropped; files that don't read as entries are named on stderr.
- `-h` in a comment's words is text; `KANBRAIN_AUTHOR` is read in any case; the Stop hook no longer tells an agent to
  finish another session's task.
- `kb init NAME` moves a repository as `kb project move` does; a folder named `My App` gets a name links can hold, as
  does one named after the folder above it; a repository away during a rename follows its project; `kb init --all`
  goes on past a repository it can't update.
- `kb init` no longer writes over a `CLAUDE.md` or `AGENTS.md` it can't read (one not in UTF-8): it leaves it as it
  is and says so.
- A new repository no longer takes the name of one whose folder is gone (an unmounted disk): that one keeps it, and
  stays registered.
- A repository moved to another project keeps its name there unless that's refused, and says why.
- Crash leftovers are cleaned up only among kanbrain's own files, not other programs' hidden `.tmp` files in a
  notes vault used as the central brain.
- `kb update` says when it's already on the latest release, and ignores uninstall, purge and version variables left
  in the shell; the installers fetch every app before replacing any, and say when the app can't start. On Windows
  PowerShell 5.1, uninstalling with `--purge` under a profile with an accent (`C:\Users\José`) found no data folder
  and deleted nothing; a temporary folder with `[` `]` in its name no longer breaks installing.
- The kanban app opens with a repository that can't be read left out, says so once rather than on every agent's
  write, and shows it once it's repaired; it takes each brain's lock while opening, reads again a write an agent made
  while it was starting, and names the repository in the link picker's title. A folder added from Manage project
  joins that project though the board changed while the folder dialog was open; the form's project list keeps its
  highlighted row; a decision already rejected and an entry the form created are named with their repository.

## [0.3.5] - 2026-10-13

### Fixed

- Deleting a repository's brain with `--purge` (`kb deinit --purge`, `kb project remove --purge`, the app's Remove…)
  also deletes what the cache folder kept about it: its write lock file and its migration backups.
- A brain in the system's temporary folder keeps its write lock and backups there (`<tmp>/kanbrain-cache/`), not in
  the user's cache folder, so tests and throwaway brains leave nothing behind.
- Uninstalling with `--purge` (`KANBRAIN_PURGE` on Windows) also clears kanbrain's cache folder: the write locks and
  the backups taken before migrations, which hold copies of the data. Only those two go.

## [0.3.4] - 2026-10-13

### Added

- Deciding on an agent's proposal from the task that waits on it: **Accept** (`y`), **Accept with a comment…** (`Y`,
  new, also on the decision) or **Reject…** (`j`, which always asks why), in its details, the palette and the
  right-click menu; such a task no longer offers a plain **Answer**.
- Keys in the kanban app for what only the mouse did: `E` edits the description of the project shown (the bar's
  **Edit**), `D` opens the decision an agent proposed that the selected task waits on. On a task waiting for your
  answer, the palette and the right-click menu offer **Answer** (`c`) instead of a comment.

### Changed

- The kanban app's **Project info** button is now **Manage project**, drawn as a button: renaming, moving and
  removing projects and repositories is there, with the project's description and time (`I`, as before).

### Fixed

- On the calendar, the buttons of an entry's details (**Edit**, **Link…**, **Add**, **Accept**, **Delete…**…) act on
  the entry: they pressed keys the calendar takes for itself, so the description's **Edit** showed a month instead.
- Closing the kanban app's answer editor without writing anything no longer looks like answering: until something's
  typed its button is **Close**, then **Answer** (**Add comment**, **Reject**, **Save** elsewhere), and the status bar
  says "nothing answered: the question still waits". A blank comment, answer or reason for rejecting isn't saved.
- The command palette (`?`) offers only what works now, in sections: the selected entry's actions (no Start for a
  started task, Accept and Reject only on a decision, Move to project only with another one), the tab's, then
  every tab's (Manage project only with a project shown, Update only with a newer release); `esc` is there when it
  closes the details or clears the search, and the notes and decisions tabs say their arrows move up and down.
- A task's details name their buttons as the right-click menu does (**Edit title and tags**, **Move to
  project…**, **Delete…**, **Answer…**), from the same table, so the two can't drift apart.
- Closing a task's details in the kanban app with ✕ no longer opens a new task in Done: closing them widens the
  board and brought the last column's **+** under the pointer. Each column's **+** now sits beside its count.

## [0.3.3] - 2026-10-13

### Removed

- The kanban app's "What's next?" dialog: stopping your running task (Park, Done, To do, deleting it) asks nothing;
  the board shows what's parked and to do.

### Changed

- The agent section `kb init` writes in `CLAUDE.md` / `AGENTS.md` has its two long lines wrapped like the rest; the
  words are the same. Updating rewrites it in every project.

## [0.3.2] - 2026-10-13

### Added

- Data format versions and migrations: each brain records its format in a `format` file. A version that changes it
  migrates older brains when they're opened to be changed and on `kb update`, after copying them to the cache
  folder; a brain written by a newer version is refused, read or written, rather than misread.
- Updating from the kanban app: it checks for a newer release when it opens and daily (`KANBRAIN_NO_UPDATE_CHECK=1`
  turns that off) and offers it in the status bar; **Update** (`U`) installs it like `kb update` and opens it.

### Changed

- `kb update`, and the app's, wait until no agent has a task in doing, so their instructions and data don't change
  mid-session.

## [0.3.1] - 2026-10-13

### Fixed

- Moving a repository to another project (Project info's **Move…**, `kb project move`, `kb init NAME`) no longer
  leaves it listed in its old project too on macOS and Windows.

## [0.3.0] - 2026-10-13

### Added

- Managing projects: rename a project or one of its repositories, move a repository to another project, and remove a
  repository or a whole project, keeping its tasks or deleting them. In the kanban app from **Project info** (`I`),
  which also adds a repository to the project; from the command line with `kb project rename|repo|move|remove` and
  `kb deinit --purge`.

### Changed

- `kb deinit` also drops the links the project's other repositories have to the repository it takes out.

### Fixed

- Adding two folders with the same name to one project (from the app or `kb init`) no longer fails: the second gets
  a name of its own (`backend-app`), kept in its `.brain/project.md`; `kb init --repo REPO` names it yourself.

## [0.2.0] - 2026-10-13

### Changed

- **Breaking:** a person runs one task at a time per brain, and starting another while one runs is refused instead
  of parking it. Agents aren't limited: one splitting its work between subagents runs a task per subagent, and the
  agents' section says how. Running tasks show in cyan when a person started them, in green when an agent did.
- Report totals, tag rows, the calendar's days and the app's Today count by the clock: time several tasks ran at
  once counts once. Task rows keep each task's own time.
- **Park & quit** parks the tasks you started; agents' keep running. "What's next?" asks once yours stops, whatever
  agents run there.
- The `Stop` hook reminds an agent of each task it started without commenting since, not only the first.

### Fixed

- `kb` commands run at the same time, as an agent's parallel calls do, no longer overwrite each other's changes or
  give two entries the same id: each takes the brain's write lock. The kanban app takes it too while it acts on
  input, so a change made on the board and one an agent makes at that moment don't overwrite each other.

## [0.1.0] - 2026-10-11

### Added

- `kb`, the command line for agents and scripts: `init` connects a repository to its agents (`.brain/`, the project
  registry, the agent instructions and Claude Code hooks), and commands add, move, comment on, link, search, list and
  report on tasks, notes and decisions, with `--json` output.
- `kanbrain`, the kanban app: board or list, notes, decisions, report and calendar tabs, project and tag filters,
  undo, a command palette, and adding a project from a folder. It shows other programs' changes within a second.
- Agents ask instead of guessing: `kb ask` parks a task with a question and `kb propose` proposes a decision; the
  board shows them as waiting for you until you answer or accept or reject. `kb wait`, run in the background,
  wakes the agent with your answer; otherwise its next `context` lists the answered ones first. Comments and moves
  record whether a person or an agent made them.
- Projects of several repositories sharing one card, with entries linked across them.
- Time tracking with one running task per brain, and reports by task or tag.
- Installers for Linux, macOS and Windows, with checksums, the kanban app's launcher and icon, and `kb update`.
- Release archives with SHA-256 checksums and signed build provenance, and the licenses of everything compiled into
  each program (`THIRD-PARTY-LICENSES.txt`).
- The command line on crates.io: `cargo install kanbrain` installs `kb`.
- Licensed AGPL-3.0-only with additional terms in `NOTICE`: attribution, no presenting kanbrain as one's own work,
  modified versions marked as such, and no rights to the kanbrain name or logo.

[Unreleased]: https://github.com/singudotdev/kanbrain/compare/v0.9.22...HEAD
[0.9.22]: https://github.com/singudotdev/kanbrain/compare/v0.9.21...v0.9.22
[0.9.21]: https://github.com/singudotdev/kanbrain/compare/v0.9.20...v0.9.21
[0.9.20]: https://github.com/singudotdev/kanbrain/compare/v0.9.19...v0.9.20
[0.9.19]: https://github.com/singudotdev/kanbrain/compare/v0.9.18...v0.9.19
[0.9.18]: https://github.com/singudotdev/kanbrain/compare/v0.9.17...v0.9.18
[0.9.17]: https://github.com/singudotdev/kanbrain/compare/v0.9.16...v0.9.17
[0.9.16]: https://github.com/singudotdev/kanbrain/compare/v0.9.15...v0.9.16
[0.9.15]: https://github.com/singudotdev/kanbrain/compare/v0.9.14...v0.9.15
[0.9.14]: https://github.com/singudotdev/kanbrain/compare/v0.9.13...v0.9.14
[0.9.13]: https://github.com/singudotdev/kanbrain/compare/v0.9.12...v0.9.13
[0.9.12]: https://github.com/singudotdev/kanbrain/compare/v0.9.11...v0.9.12
[0.9.11]: https://github.com/singudotdev/kanbrain/compare/v0.9.10...v0.9.11
[0.9.10]: https://github.com/singudotdev/kanbrain/compare/v0.9.9...v0.9.10
[0.9.9]: https://github.com/singudotdev/kanbrain/compare/v0.9.8...v0.9.9
[0.9.8]: https://github.com/singudotdev/kanbrain/compare/v0.9.7...v0.9.8
[0.9.7]: https://github.com/singudotdev/kanbrain/compare/v0.9.6...v0.9.7
[0.9.6]: https://github.com/singudotdev/kanbrain/compare/v0.9.5...v0.9.6
[0.9.5]: https://github.com/singudotdev/kanbrain/compare/v0.9.4...v0.9.5
[0.9.4]: https://github.com/singudotdev/kanbrain/compare/v0.9.3...v0.9.4
[0.9.3]: https://github.com/singudotdev/kanbrain/compare/v0.9.2...v0.9.3
[0.9.2]: https://github.com/singudotdev/kanbrain/compare/v0.9.1...v0.9.2
[0.9.1]: https://github.com/singudotdev/kanbrain/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/singudotdev/kanbrain/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/singudotdev/kanbrain/compare/v0.7.6...v0.8.0
[0.7.6]: https://github.com/singudotdev/kanbrain/compare/v0.7.5...v0.7.6
[0.7.5]: https://github.com/singudotdev/kanbrain/compare/v0.7.4...v0.7.5
[0.7.4]: https://github.com/singudotdev/kanbrain/compare/v0.7.3...v0.7.4
[0.7.3]: https://github.com/singudotdev/kanbrain/compare/v0.7.2...v0.7.3
[0.7.2]: https://github.com/singudotdev/kanbrain/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/singudotdev/kanbrain/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/singudotdev/kanbrain/compare/v0.6.8...v0.7.0
[0.6.8]: https://github.com/singudotdev/kanbrain/compare/v0.6.7...v0.6.8
[0.6.7]: https://github.com/singudotdev/kanbrain/compare/v0.6.6...v0.6.7
[0.6.6]: https://github.com/singudotdev/kanbrain/compare/v0.6.5...v0.6.6
[0.6.5]: https://github.com/singudotdev/kanbrain/compare/v0.6.4...v0.6.5
[0.6.4]: https://github.com/singudotdev/kanbrain/compare/v0.6.3...v0.6.4
[0.6.3]: https://github.com/singudotdev/kanbrain/compare/v0.6.2...v0.6.3
[0.6.2]: https://github.com/singudotdev/kanbrain/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/singudotdev/kanbrain/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/singudotdev/kanbrain/compare/v0.5.2...v0.6.0
[0.5.2]: https://github.com/singudotdev/kanbrain/compare/v0.5.1...v0.5.2
[0.5.1]: https://github.com/singudotdev/kanbrain/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/singudotdev/kanbrain/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/singudotdev/kanbrain/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/singudotdev/kanbrain/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/singudotdev/kanbrain/compare/v0.3.5...v0.4.0
[0.3.5]: https://github.com/singudotdev/kanbrain/compare/v0.3.4...v0.3.5
[0.3.4]: https://github.com/singudotdev/kanbrain/compare/v0.3.3...v0.3.4
[0.3.3]: https://github.com/singudotdev/kanbrain/compare/v0.3.2...v0.3.3
[0.3.2]: https://github.com/singudotdev/kanbrain/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/singudotdev/kanbrain/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/singudotdev/kanbrain/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/singudotdev/kanbrain/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/singudotdev/kanbrain/releases/tag/v0.1.0
