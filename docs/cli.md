# Command line

Reference for every `kb` command (`kanbrain` takes the same ones). For how an agent uses them, see [For coding agents](agents.md).

```
  kb list [doing|todo|parked|done|all] [notes] [decisions] [--tag TAG] [--assigned NAME] [--archived] [--json]
               print tasks as markdown, one section per status, then notes and decisions
               (default: doing, todo, parked; several can be given; notes or decisions alone
               list only those; only entries tagged TAG or assigned to NAME; done tasks that are
               archived are left out unless --archived)
  kb init [NAME] [--repo REPO] [--agent codex]
               make this folder a project: its own .brain/, registered as NAME (default: the
               folder's name) with a card for the application, and a section telling its agents
               about it in CLAUDE.md / AGENTS.md (run again to update them); in a project with
               several, the repository is named REPO (default: the folder's, made unique);
               with a .codex/ folder, or --agent codex, Codex's hooks too (.codex/hooks.json)
  kb init --user
               opt in to kanbrain for every repository: a few lines in the user-level CLAUDE.md
               (~/.claude, or $CLAUDE_CONFIG_DIR) and AGENTS.md (~/.codex, or $CODEX_HOME) saying to
               follow the project's section where there is a .brain/, and the workflow hooks, which
               do nothing elsewhere; not by agents; `init NAME` and `update` offer it once at a
               terminal, and `init --all` keeps it current once set up
  kb init --all
               bring every registered project up to this version: migrate its data (after a
               backup), rename the projects and repositories older versions named as none can
               be now, and update the agents' section and hooks (the installer and update run it)
  kb deinit [--purge]
               stop this folder (or --project NAME) being a project: unregister it, remove its
               section from CLAUDE.md / AGENTS.md, the other repositories' links to it and, with
               its last repository, the project's card; its .brain/ is kept unless --purge
  kb deinit --user
               take out what `init --user` wrote, and only that
  kb hook prompt|stop|edit|tool [--codex]
               what the Claude Code hooks `init` adds run (with --codex, Codex's): they hold an
               agent to describing an undescribed project first, to commenting on the tasks it
               started, and to `kb` for the brain's files, and tell it of your comments on its
               task with its next tool (they read the hook's JSON on stdin)
  kb status    print the running tasks, in whichever project, and how many wait for an answer
               (for status bars)
  kb report [hour|day|week|month] [--group task|tag] [--tag TAG] [--save]
               print the current period's tracked time as markdown
               (default: week, grouped by task); --save also writes it to reports/
  kb add [--note|--decision] [--tag TAG]… [--assign NAME]… [--link ID]… [--body TEXT|-] [--start] [--replaces ID] TITLE…
               create a task (or note, decision) and print its id; `-` reads the body from stdin;
               `--note --replaces ID` retires note ID, linked to the new one
  kb archive|unarchive ID…
               archive done tasks by hand (left out of list, context and the board, still found by
               search and show, marked archived), or take it back
  kb archive [--after AGE|off]
               archive done tasks automatically once their last change is older than AGE (30d, 2w,
               12h), saved in this brain's settings; off stops it; no option prints the setting
  kb docs-links [on|off]
               ask agents, in the section `init` writes, to base what they write on official
               documentation and link it, saved in this brain's settings; no option prints the setting
  kb attach ID FILE|URL|- [--import|--reference] [--name NAME] [--comment]
               link an image, a document or a URL from an entry's description (or, with --comment, a new
               comment) and print the markdown link: a file in the project is referenced where it is
               (by its path from the repository root), another is imported (copied into the brain's
               assets/images or assets/documents; same name and content reuses the copy, other content
               is named NAME-2…); `-` imports stdin (--name, or a timestamp); a URL is linked as it is
  kb import-limit [SIZE|default]
               the largest file `attach` imports, such as 50MB (the default); bigger ones are referenced;
               saved in this brain's settings; no option prints the setting
  kb show ID   print an entry compactly: state, time, description, comments, related, history
  kb search [WORDS…] [--status STATUS]… [--tag TAG] [--assigned NAME] [--since AGE|DATE]
               find entries by title, tags, description or comments (#tag: tags only, @name: people assigned), or by id (42
               or #42), best match first; only tasks in STATUS, entries tagged TAG or assigned to NAME, or changed since
               AGE (30d, 2w, 12h) or DATE (2026-11-01)
  kb start|park|done|todo ID [--no-evidence]
               change a task's status (start runs its clock; any number of tasks can be in doing);
               warns on stderr, and goes on, when the task is assigned to someone, and when `done` finds
               no comment since the task was started (`--no-evidence`, on done, silences that); a coding agent's
               `done` is refused until a comment since the start says Done:, Checked: and Not checked:,
               and `--no-evidence` is the user's alone
  kb comment ID [--as NAME] TEXT…|-
               add a comment, e.g. progress notes; --as NAME says whom it speaks for (a user of your
               forge, say), as typed
  kb assign|unassign ID NAME…
               assign an entry to people (names as typed, compared whatever their case), or take them
               off it; list, search and the board filter by them
  kb ask ID TEXT…|-
               ask the user a question on a task and park it until a person answers with a comment
  kb wait ID [--timeout MINUTES]
               block until a person answers what task ID waits on (or decision ID is accepted or
               rejected), then print the answer; gives up after 8 minutes (0: never)
  kb await ID URL|--clear
               record that a task waits on something outside the board (a pull request, a build...) at URL, which
               `context` and `show` name until it's done; kb checks nothing: whoever reads it looks at the page
  kb propose ID [--tag TAG]… [--assign NAME]… [--link ID]… [--body TEXT|-] TITLE…
               propose a decision for a task: linked to it, which asks about it and is parked
  kb accept ID [TEXT…|-]
  kb reject ID TEXT…|-
               accept or reject a decision, with why (needed to reject); answers a question that names it (#ID)
  kb review ID
               mark a note as checked today: it still holds (`context` marks a note not reviewed in 90 days)
  kb retire ID [WHY…|-]
               retire a note that is no longer true, with why as a comment; `context` leaves it out
  kb describe ID TEXT…|-
               replace the description
  kb rename ID TITLE…
               replace the title (and its file's name)
  kb tag ID +TAG|-TAG…
               add tags to an entry (+TAG) or remove them (-TAG), in order
  kb tag OLD NEW
               rename a tag in every entry that has it
  kb link ID OTHER…
               link an entry to others: an id here, or REPO#ID in another repository of the project
  kb block|unblock ID BY…
               make a task wait for others (an id here, or REPO#ID in another repository of the project)
               until they're done, or stop it waiting for them: context lists it apart while it waits
  kb project [describe|notes TEXT…|-]
               show the project's description (shared by its repositories) and this repository's role,
               or replace one
  kb project rename NAME… | repo NAME | move PROJECT… | remove [--purge]
               rename the project, or this repository in it; move this repository to another project;
               take every repository of the project out (--purge: and delete their tasks)
  kb context   what's going on: active tasks, decisions and notes, for an agent to read first
  kb help agents [TOPIC]
               the rules for coding agents that apply now and then (workflow, subagents, notes, decisions, tags,
               documentation, project, waiting, dependencies, archive, attachments, people); no topic lists them
  kb path      print the data directory in use (a project's .brain/ inside it)
  kb profile [NAME]
               print the kanban app's profile (who it writes comments as), or set it to NAME, new or an
               existing person's (a person at a terminal, who types NAME to confirm); an open app picks
               it up
  kb user [add NAME|rename OLD NEW|delete NAME]
               list the project's users, or add one (--project NAME for another project's);
               rename and delete are for a person at a terminal,
               who types the name to confirm (never an agent). Deleting only takes the name off the
               list; renaming rewrites every task, comment and activity that names it
  kb update    install the latest release over this one (and the other app, if it's beside it),
               then bring every project up to it (init --all); at a terminal, once, asks
               whether to set up kanbrain at user level (see init --user). Says each app's version
               (from, to), each project and repository (refreshed, up to date, failed and why), the
               user-level setup, a summary line and the link to what changed in the new version
  kb completions bash|zsh|fish|powershell
               print a tab completion script for the shell (commands, ids, projects, tags, people)
  kb --version print the version

--project NAME, anywhere on the line, runs a command on a registered project's brain (or `central`).
--json prints JSON instead, for list, add, show, search, start|park|done|todo, comment, ask, propose, accept,
reject, review, retire, describe, rename, tag, assign, unassign, link, block, unblock, archive and unarchive.
-- ends a text's options: every word after it is the text (`kb comment 3 -- use --json`).
Data lives in the nearest .brain/ folder here or above (see init); else in the central brain:
$KANBRAIN_DIR, else the platform data dir (e.g. ~/.local/share/kanbrain).
The kanban board, `kanbrain` without arguments, shows the same data.
```

`kb --help` prints it (so do `kb -h`, `kb help` and `kb` alone); `kb COMMAND --help` or `kb help COMMAND` prints
only that command's lines, as a mistake in its use does. `-V` is short for `--version`.

The entry commands, `add` to `context`, are for agents and scripts: what each prints, its refusals and its `--json`
are in [Commands for agents and scripts](#commands-for-agents-and-scripts) and [JSON](#json). Ids
may be written `12` or `#12`, and `-` in place of a text reads it from stdin.

All commands read and write the same folder as the kanban app (see
[where your data lives](getting-started.md#where-your-data-lives)), so you can run them while it's open: the board
follows within a second.

## Which brain

A command works on one brain, the first of:

1. the project given with `--project NAME` (`central` for the central brain). A project with several repositories
   names one as `PROJECT/REPO`, e.g. `shop/shop-web`. Case doesn't matter unless two names differ only in it;
2. the nearest `.brain/` in the current folder or above it, like git finds `.git`. If that `.brain/` is an
   **unregistered copy** (a git worktree, a synced or copied folder, a second clone: its card, `project.md`, names a
   project and repository that another registered folder, still with its `.brain/`, has, while this folder isn't
   registered), commands that read work and say on stderr `kb: … holds an unregistered copy of the brain at /registered/path`
   (`kb context` says it on stdout, where a session start adds it), and every command that writes refuses, naming both
   folders: run it from the registered folder (`cd /registered/path`), or `kb init` here to register the copy as its
   own brain, after which nothing is refused. `kb init` is never refused, and the hooks stay silent in a copy;
3. the central brain: `$KANBRAIN_DIR`, else the platform data folder (see
   [where your data lives](getting-started.md#where-your-data-lives)).

```sh
kb --project shop/shop-api list doing   # the API's tasks in doing, from anywhere
kb add --project central "Renew passport"
```

## `kb init`

Makes the current folder a repository of project `NAME` (default: the folder's name):

- creates `.brain/`, the repository's own data folder, and `.brain/project.md`, which names its project and, with
  several repositories, holds this one's role among them (`project notes`);
- registers it in the central brain's `projects.md`. Another repository already in project `NAME` makes it a
  multi-repository project: each keeps its own tasks, labelled `NAME/REPO` (`shop/shop-web`);
- creates the project's card in the central brain, `projects/NAME.md` (`shop.md`; another name adds a hash: `acme-corp-1a2b3c4d.md`), if it's
  new: the application's shared context (what it is, its services and how they connect, conventions they share),
  written with `project describe`. `context` starts with it, then this repository's role and where the other
  repositories are, so an agent knows the project without exploring it;
- writes the "Project memory" section into `CLAUDE.md` / `AGENTS.md` and, with `CLAUDE.md`, Claude Code hooks into
  `.claude/settings.local.json`: the context at the start of each session, and `kb hook prompt|stop|edit|tool`, which
  hold an agent to describing an undescribed project first, to commenting on the tasks it started and to `kb` for the
  brain's files, and tell it of your comments on its task (see [For coding agents](agents.md));
- writes the same hooks for Codex into `.codex/hooks.json` when the repository has a `.codex/` folder, or `--agent
  codex` asks for them (it creates the folder). Codex runs a project's hooks only once you trust them: open `/hooks`
  in Codex after `init` (and after an update that changes them) and trust them.

Running it again is safe: it updates the agent section and the hooks, and `init NAME` moves the repository to project
`NAME`. In a repository whose `.brain/` a newer kanbrain wrote, it's refused before anything is written, saying to
update with `kb update`.

Within a project, each repository has a name of its own: its folder's, unless that's taken by another of the project's
repositories (two folders named `app` in different places), when the folder above goes before it (`backend-app`), or
a number. `--repo REPO` names it yourself. A name other than the folder's is kept in its `.brain/project.md`, so links
to it (`REPO#3`) read the same on every machine. `kb project repo NAME` renames it later.

### Managing a project

Run inside one of the project's repositories (or with `--project`):

| command | does |
| --- | --- |
| `kb project rename NAME…` | renames the project: the registry, its card and each repository's `.brain/project.md`, except one a newer kanbrain wrote (it keeps the old name until `kb update`). A new name that starts with the old one and a space (`rename shop store`) is refused as a mistyped `rename OLD NEW`; `rename -- shop v2` takes it |
| `kb project repo NAME` | renames this repository in its project, and rewrites the other repositories' links to it |
| `kb project move PROJECT…` | moves this repository to another project, created if new; its links to the old project's repositories are dropped, on both sides |
| `kb project remove [--purge]` | takes every repository of the project out, as `deinit` does each; `--purge` deletes their `.brain/` too |

The kanban app does the same from **Manage project** (`I`). Renaming, moving or removing a repository rewrites its
siblings' links to it, so when its `.brain/` or another repository's of the project was written by a newer kanbrain,
it's refused before anything is written, saying to update with `kb update`; so are `kb deinit` and `kb init NAME`
(a move) there.

### `kb init --all`

Brings every registered repository up to this version. First its data: the central brain and every repository's
`.brain/` are migrated to this version's format when it changed, after a backup (see [Format versions and
migrations](data-format.md#format-versions-and-migrations)). A central brain a newer kanbrain wrote stops the
command before anything is written; a repository's is said and left alone, nothing written in it (neither its
`.brain/` and `.brain/project.md` nor its agent files and hooks; renaming its project renames it in the registry
only), and one that can't be migrated is said, without stopping the others. Then the names: a project an older
version named as none can be now (such as one starting with `-`, or `central` in any case) is renamed, so is a
repository named after a folder its links can't hold (`My App`) unless another of its project is one a newer
kanbrain wrote (said: their links to it would change), and a repository's `.brain/project.md` left on its project's
old name is fixed. Last, its agent instructions: the section in each agent file that already has it, and the Claude
Code hooks where `CLAUDE.md` has it, and Codex's where the repository has a `.codex/` folder. A repository whose section you took out by hand gets everything but the
section, and in one whose folder is gone nothing is written.

It prints a report, the same from the installers and `kb update`: what changed in the data and the registry; then
each repository, as `PROJECT/REPOSITORY  FOLDER: STATE` (the project alone when it has one repository) with the
state `refreshed` (and, indented under it, each file or hook that changed), `up to date`, `left as it is` (no agent
file has the section), `skipped` (its folder is gone, or a newer kanbrain wrote its brain) or `FAILED: WHY`; then
whether the user-level setup (`kb init --user`) was refreshed, was already up to date or is not set up (and whether
you declined it); and a last line, `Summary: N repositories checked: A refreshed, B up to date, C left alone, D
failed`. A repository that fails doesn't keep the others from being brought up to date, and is listed with its
reason (the command still exits 0, so an install isn't reported as failed for it): fix it, then run it again.

```text
Projects (2 projects, 3 repositories):
  shop/api  /home/you/shop-api: refreshed
      - updated CLAUDE.md: the "Project memory" section tells agents how to use the brain
  shop/web  /home/you/shop-web: up to date
  blog  /home/you/blog: up to date
User-level setup: already up to date
Summary: 3 repositories checked: 1 refreshed, 2 up to date, 0 left alone, 0 failed
```

The installer runs it after installing, and so does `kb update`, so upgrading updates every project. Run it
yourself after installing another way, such as building from source.

### `kb init --user`

Opt-in kanbrain for every repository: a short block in the user-level `CLAUDE.md` (and Codex's `AGENTS.md`) and the
workflow hooks, which do nothing where there is no brain. For you to run, at a terminal: `kb` refuses it, and
`kb deinit --user`, to an agent (run inside an agent's terminal, `KANBRAIN_AUTHOR=human kb init --user`). Run again it
changes nothing. `kb deinit --user` takes out exactly what it wrote. What is written and where, when `kb init NAME` and
`kb update` offer it (once, at a terminal, a no is remembered), and how `kb init --all` keeps it current are in
[For coding agents](agents.md#kanbrain-for-every-repository).

## `kb deinit`

Undoes `init` for the repository of the current folder, or for the one `--project NAME` names from anywhere
(`--project shop/shop-web deinit`):

- takes it out of the central brain's `projects.md`, so the kanban app no longer shows it and `--project` no longer
  reaches it;
- deletes the project's card, `projects/NAME.md`, if this was the project's last repository. Other repositories of
  the project keep it;
- removes the "Project memory" section from `CLAUDE.md` / `AGENTS.md`, and deletes a file left empty, which is
  the one `init` created; the same for the hooks in `.claude/settings.local.json`.

It also drops the links the project's other repositories have to it, since it's no longer one of them.

**`.brain/` is kept**, with its tasks, notes and decisions: commands run in the folder still use it. `--purge` deletes
it too, with what your cache folder kept about it (its write lock, its migration backups); otherwise run `init` again
to register it again. A repository whose folder is already gone can still be taken
out with `--project`.

## `kb list`

Prints tasks as a markdown list, one `## status` section per status, the task moved there most recently first.
Sections without tasks are left out. An entry its section doesn't say everything about ends in ` · ` and the rest, as
in `kb context`: a parked task `· waiting for an answer` or `· answered`, a decision `· proposed` or `· rejected`. What `context` caps and adds is in [For coding agents](agents.md#keeping-it-cheap).

```
$ kb list
## doing

- #2 Fix login 500 #prod #support

## todo

- #4 Review Ana's PR #support
- #1 Feature: export CSV #feature #backend
```

| option | meaning | default |
| --- | --- | --- |
| `doing` / `todo` / `parked` / `done` | only these statuses; give several to combine them | all but `done` |
| `all` | every status, done included | |
| `notes` / `decisions` | also list notes and/or decisions after the tasks, newest first; given alone, only those | |
| `--json` | a JSON array of `{ id, kind, title, status, decision, archived, asked, retired, tags }` in the same order, on one line: `status` only on tasks, `decision` only on decisions, `archived` only on an archived task, `asked` only on a task an agent asked about, `retired` only on a retired note | markdown |
| `--tag TAG` | only entries with this tag (`prod` or `#prod`; one, `a,b` is refused): tasks, and the notes and decisions listed | all |
| `--archived` | also list the done tasks that are [archived](agents.md#archiving-done-tasks), which are left out otherwise | left out |

Examples:

```sh
kb list                     # everything not done yet
kb list done --tag client-a # what's finished for one client
kb list all | wl-copy       # copy to the clipboard (Wayland); xclip, pbcopy or clip elsewhere
kb list doing | grep -c '^- '   # how many tasks are in progress
```

## `kb status`

Prints one line:

```
$ kb status
#2 Fix login 500 00:42:17
$ kb status          # nothing running
idle
```

It looks in every brain, wherever it's run from. A project's task starts with its label, and when several run
(anyone can run several per brain) they're joined on the line: `shop/shop-web #3 Checkout page 00:42:17 · blog #1 First post 00:05:10`.
Tasks an agent asked you about, in any brain, are counted at the end: `idle · 2 waiting`.

The time is the length of the **current session**, not the task's total. See [Integrations](integrations.md) for status bar setups.

## `kb report`

Prints a markdown report for the **current** period to stdout, of the brain the command works on. **Export .md** on
the report tab writes the same report of what the app shows: with several brains in its scope, all of them, each
task named with its repository.

| option | meaning | default |
| --- | --- | --- |
| `hour` / `day` / `week` / `month` | period, the one containing now | `week` |
| `--group task` | one row per task, with its tags | ✓ |
| `--group tag` | one row per tag | |
| `--tag TAG` | only tasks with this tag (`prod` or `#prod`; one, `a,b` is refused) | all |
| `--save` | also write the file to `<data folder>/reports/` and print its path to stderr | off |

Examples:

```sh
kb report                              # this week, by task
kb report day                          # today, with timeline
kb report month --group tag            # this month per tag
kb report week --tag client-a --save   # timesheet for one client, saved
```

To copy it to the clipboard, on Linux with Wayland:

```sh
kb report | wl-copy
```

On Linux with X11:

```sh
kb report | xclip -selection clipboard
```

On macOS:

```sh
kb report | pbcopy
```

On Windows:

```sh
kb report | clip
```

Save a report every Friday evening, on Linux or macOS with cron (`crontab -e`):

```cron
0 18 * * 5  $HOME/.local/bin/kb report week --save >/dev/null 2>&1
```

Cron runs from your home folder with a minimal `PATH`, so name `kb` in full (`$HOME/.local/bin/kb` is where the
installer puts it; `command -v kb` says where yours is), and the report goes to the central brain, the folder having
no `.brain/` ([which brain](#which-brain)). The command line runs in `sh`, so `$HOME` expands; a `%` in it would be special
([crontab(5)](https://man7.org/linux/man-pages/man5/crontab.5.html)).

On Windows, with the Task Scheduler (PowerShell):

```powershell
Register-ScheduledTask -TaskName "kanbrain report" -Trigger (New-ScheduledTaskTrigger -Weekly -DaysOfWeek Friday -At 18:00) -Action (New-ScheduledTaskAction -Execute "kb" -Argument "report week --save")
```

## `kb path`

Prints the folder of the brain in use: the project's `.brain/` inside a project, else the central brain, e.g.
`/home/you/.local/share/kanbrain`. `kb --project central path` always names the central brain.
Handy for scripts: `cd "$(kb path)"` (in PowerShell, `cd (kb path)`).

## `kb profile`

`kb profile` prints the kanban app's profile: the name its comments are written as, or says there is none (what the
profile is and how the app uses it: [the profile](tasks-and-tags.md#the-profile)). Given a name, it sets the profile,
whether the name is new or an existing person's, and an open app picks it up within a second; it rewrites nothing in
the brains (only renaming the profile in the app does). It is the way to change who the app is when the app can't: a
wrong first choice, another computer, a board an agent sets up.

Setting it is **manual**: it runs only with a terminal on stdin, and asks you to type the name to
confirm; without a terminal (an agent's shell) it refuses, telling the agent to ask you to run it. Printing it
is open to everyone. The profile is kept per user in the app's state folder, not in a brain, so
it is not shared between computers or projects, and `kb comment --as` stays free for comments written by an agent.

## `kb user`

A project's **users** are the people who act on it or are assigned to its tasks: an explicit list of names, once each
whatever the case, kept for the project in the central brain (`projects/NAME.users`, beside its card; `central.users` for
the central brain, which counts as a project of its own), so versions without users never read it. A name is a user of
a project when it is in its list. **Users are per project**: the same name can be in any number of projects, and each
list, with what a rename or a delete does, is the project's alone. Making one is open to agents: `kb user add NAME`,
and also the first `kb comment ID --as NAME`, `kb assign ID NAME` or `kb add --assign NAME` for a name that isn't a user
of the brain's project yet, and **New user…** in the app's People menu. Every `kb` command acts on the brain's project;
`--project NAME` (or `--project central`) picks another project, so `kb user add NAME --project blog` makes NAME a user
of blog too. The app's **Users…** dialog (People menu, or `H`) renames and deletes users, and sets the projects each is in,
with these same rules, in the project in view: see [users](tasks-and-tags.md#users).

- `kb user` lists the project's users, one a line (`no users yet` otherwise). Open to everyone.
- `kb user add NAME` makes NAME a user of the project if it isn't; being a user of another project doesn't matter.
  Open to everyone.
- `kb user delete NAME` takes NAME out of the project's list, and nothing else: tasks stay assigned, comments keep their
  author and the activity isn't touched, and the same name in other projects' lists is untouched. The name can be created
  again afterwards, by anyone who can create users, even though old entries still carry it: they refer to a name, not to
  the entry. With `--project NAME` it is how a user leaves one project and stays in the others.
- `kb user rename OLD NEW` replaces OLD with NEW in the project's list and in every task's people, comment's author (not
  marked as edited) and activity entry naming it, in all the repositories of the project and no other project, after a
  backup of each brain it changes (in the cache folder, `backups/`). NEW must not be a user of the project, so a rename
  can't merge two people there. If the app's profile is OLD, it follows.

`delete` and `rename` are **manual**: they run only with a terminal on stdin and ask you to type the name to confirm; with
none (an agent's shell, a pipe) they refuse with a message asking the user to run them. Agents are told never to run
`kb user delete|rename` or `kb profile NAME`, and the Bash tool hook of Claude Code and Codex denies them, as it does
`kb deinit` and `kb project rename|move|remove` (the user's to run, at a terminal). On one operating
system account nothing can fully tell a person from an agent that fakes a terminal: this stops mistakes and the usual
agent flow, not a determined one. For the same reason, a deleted name can be created again, so seeing a name is not
proof it is the same person as before.

`kb init --all` makes the list once, of the names tasks and comments already use, after its backup, for a project that
has none; a user deleted afterwards stays deleted.

## `kb update`

Refused while an agent has a task in doing, in any project: updating rewrites the agents' instructions, and may
migrate their data, under them. Already on the latest release, it says so and installs nothing. Once they're done
or parked (park a stale one yourself), it runs the installer for the latest release, into the folder `kb` is in. It
checks the download's checksum and replaces `kb`, and `kanbrain` too when it's installed beside it, then updates
every project (`kb init --all`): its agent instructions, and its data, migrated to the new version's format when it
changed, after a backup (see [Format versions and migrations](data-format.md#format-versions-and-migrations)). What it
prints is the installer's: for each app, the version it was and is now (`kb: updated from version 0.9.20 to
0.9.21`), then [`kb init --all`'s report](#kb-init---all) of every project and repository, and the link to what
changed in the new version, its [release page](https://github.com/singudotdev/kanbrain/releases) (`…/releases/tag/vX.Y.Z`,
whose notes are the version's section of the [changelog](../CHANGELOG.md)). On
Windows, where a running program can't be replaced, it prints the PowerShell command to run once the app is closed.
Installed with `cargo install`, it doesn't replace anything behind cargo's back: it prints
`cargo install kanbrain && kb init --all`; `kanbrain update`, the app's, prints
`cargo install --locked --git https://github.com/singudotdev/kanbrain --tag vX.Y.Z kanbrain-app && kanbrain init --all`
(the release it found), as the app isn't on crates.io. When GitHub can't be reached to find the release, the command
has no `--tag` and installs from `main`, which is the latest release.
The installer only writes inside your home folder, so a `kb` elsewhere (`/usr/local/bin`, a build's `target/`) is
refused with "install folder must be inside your home folder": reinstall it there instead.

## `kb completions`

Prints a script that completes `kb` in your shell: the commands and their options, entries' ids (open tasks
first; fish and PowerShell also show each title), project names after `--project`, tags after `--tag`, and people (the project's users, and the names
entries use) after `--assign`, `--assigned`, `--as`, `assign`, `unassign`, `profile` and `user rename|delete`. Ids,
tags and people come from the brain the command line names, so `kb --project blog done <tab>` offers blog's. Load it from your
shell's startup:

| shell | add |
| --- | --- |
| bash, in `~/.bashrc` | `source <(kb completions bash)` |
| zsh, in `~/.zshrc` | `source <(kb completions zsh)` |
| fish | `kb completions fish > ~/.config/fish/completions/kb.fish` |
| PowerShell (Windows, or `pwsh` anywhere), in `$PROFILE` | `kb completions powershell \| Out-String \| Invoke-Expression` |

Windows PowerShell (5.1) and PowerShell 7 each have their own `$PROFILE`: add the line to the one you use, or both.
Windows PowerShell doesn't run a profile until scripts are allowed, e.g. with
`Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`, and doesn't complete a word starting with a single `-` (a tag
to take off, `kb tag 1 -bu`): it takes it for a parameter and never asks a program's completer. PowerShell 7 does.

`kanbrain completions SHELL` prints the same for `kanbrain`, which takes the same commands.

## Commands for agents and scripts

| command | does |
| --- | --- |
| `context` | markdown summary: the project's description, answered tasks (with the answer), tasks in doing (with their latest comment, and the notes and decisions in force linked to them), parked (with the question they wait on) and todo; the latest done (archived ones are left out); decisions (an accepted one with what it decided, proposed and rejected ones marked); notes in force (one neither created nor reviewed in the last 90 days is marked `· not reviewed since DATE`; retired ones are left out); tasks in doing with no comment or move for 4 hours or more are marked `· no comment for 5h`; outside a project, also how to use the commands |
| `add [--note\|--decision] [--tag TAG]… [--assign NAME]… [--link ID]… [--body TEXT\|-] [--start] [--replaces ID] TITLE…` | creates an entry, prints `#id title (state)`; `--assign` names a person it's assigned to (see [People](tasks-and-tags.md#people)); `--note --replaces ID` makes a note that takes note `ID`'s place: `ID` is retired, says which note replaced it, and is linked to it |
| `archive\|unarchive ID…` | `archive` archives done tasks by hand (`- archived:` in their files, which stay where they are); all or none: a task that isn't done refuses them all. Prints each as a line. `unarchive` takes it back, refused for a task only the automatic setting archives. See [Archiving done tasks](agents.md#archiving-done-tasks) |
| `archive [--after AGE\|off]` | the brain's automatic archiving: with `--after`, done tasks last changed more than `AGE` ago (`30d`, `2w`, `12h`) count as archived; `off` stops it; without options, says what it is |
| `docs-links [on\|off]` | whether the agent section `init` writes asks for links to official documentation (`docs-links: on` in the brain's `settings` file): with `on` or `off`, changes it; without options, says what it is |
| `attach ID FILE\|URL\|- [--import\|--reference] [--name NAME] [--comment]` | puts a markdown link to an image, a document or a URL at the end of the entry's description (`--comment`: in a new comment) and prints it, with what was done on stderr; `--json` has `link`, `path`, `image`, `how` (`referenced`, `imported`, `reused`, `url`) and `in`. Without a flag, a file in the project (under the folder holding `.brain/`) is **referenced**: linked where it is by its path from there, nothing copied (`--reference` insists, and refuses a file outside); any other file is **imported**: copied into the brain's `assets/images/` (an image) or `assets/documents/` (`--import` does it for a file in the project too), linked by its path from the brain. A name already taken by the same content is reused, by other content the copy is `NAME-2`, `NAME-3`…, never overwritten; `--name` names the copy. `-` imports what comes on stdin (`--name shot.png`, else a timestamp name and the extension its bytes show). A URL (`http`, `https`) is linked as it is, an image's as `![](URL)`. A file over the import limit is refused, saying to reference it. Works in a project's brain and in the central one (which has no repository to reference in). See [References](data-format.md#references-images-documents-and-urls) |
| `import-limit [SIZE\|default]` | the largest file `attach` imports (`50MB` unless set; `B`, `KB`, `MB`, `GB`, a KB being 1024 bytes), saved as `import-limit` in the brain's `settings` file: with a size or `default`, changes it; without options, says what it is |
| `show ID` | the entry as compact text: state, time tracked, description, comments with the latest changes to the title, tags, related entries and description among them, related entries, latest status changes, file path |
| `list notes decisions` | every note and decision (add statuses such as `doing` to include tasks) |
| `search [WORDS…] [--status STATUS]… [--tag TAG] [--assigned NAME] [--since AGE\|DATE]` | entries whose title, tags, description or comments contain every word, one line each, at most 20, best match first (a word in a title weighs most, then in a tag, the description, a comment); `#tag` matches tags only, `@name` people assigned (a name that starts so); a word of digits, with or without the `#` (`42`, `#42`), also matches the entry with that id (whole, any kind and status, archived too) and ranks it first, then the entries whose text has the digits (ids are per project: `kb` searches one project); archived tasks are found too, their line saying `(done, archived)`; `--status` keeps tasks in that status (notes and decisions have none), `--tag` entries with that tag, `--assigned` entries assigned to that person (whatever the case), `--since` entries changed since an age (`30d`, `2w`, `12h`) or a local date (`2026-11-01`) |
| `start\|park\|done\|todo ID [--no-evidence]` | changes a task's status, warning on stderr (and going on) when it is assigned to someone, and, for `done`, when nothing was commented since it was started (`--no-evidence` silences that); `start` runs its clock, whoever starts it and however many tasks are in doing already ([time tracking](time-tracking.md#how-it-works)) |
| `comment ID [--as NAME] TEXT…\|-` | adds a timestamped comment; `--as NAME` (right after the id) says which person it speaks for, such as a user of your forge, as typed: `show` marks it `as NAME`, and `--json` has `as` |
| `assign\|unassign ID NAME…` | assigns an entry to people, or takes them off it (see [People](tasks-and-tags.md#people)); names are compared whatever their case and kept as typed; `show`, `list`, `context` and `search` say them as `@name`, `--json` has `assigned` |
| `ask ID TEXT…\|-` | asks the user a question on a task and parks it until a person comments |
| `wait ID [--timeout MINUTES]` | blocks until task `ID` no longer waits for an answer (or decision `ID` is accepted or rejected), reading the files every second; prints the answer, or that the task waits on nothing (never asked, or picked up since). Fails after 8 minutes without one (`--timeout`, or `KANBRAIN_WAIT_TIMEOUT`, in minutes; 0: never). No `--json` |
| `await ID URL\|--clear` | records that a task waits on something outside the board (a pull request, a build...) at `URL` (`- waits on:` in its file), or with `--clear` that it no longer does; nothing is fetched. `context` and `show` name it (`waiting on [PR #12](URL)`) until the task is done, and `context` tells the agent to check it with whatever it has and `kb done` the task once it's over; `--json` has `waits_on` |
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
| `project rename NAME… \| repo NAME \| move PROJECT… \| remove [--purge]` | renames the project or this repository, moves this repository to another project, or takes the project out (see [Managing a project](#managing-a-project)); only when the user asks |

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
the tasks it blocks; `show --json` adds `repo_blocks` for other repositories'). Fields without a value are left out:
`status` for notes and decisions, the links and blockers, `blocked`, `archived` unless the done task is archived, `waits_on` unless a task waits on something outside the board,
`description`, `comments` and `activity` when empty, `tracked_minutes` for tasks never in doing, `running` unless the
clock runs, and `edited` on comments never edited. Decisions have `decision` (`accepted`, `proposed` or `rejected`); notes have `reviewed` and `retired` (dates, `2026-11-20`) and `replaced_by` (an id) once they have them, and `stale_since` (the day it was last created or reviewed) when it was over 90 days ago; a parked task with a
question has `asked` (`waiting for an answer` or `answered`); a comment has `"author": "agent"` when an agent wrote
it, `"as": "ana"` when it speaks for a person (`kb comment --as`) and `"question": true` when it's one; an entry assigned to people has `assigned` (`["ana", "bo"]`), left out when it has none. A change in `activity` says what it `changed` (`title`, `tags`, `assigned`, `related` or
`description`), with `from` and `to` for a title and what was `added` and `removed` for the others (people as
typed, related entries as `- links:` writes them, strings: `"5"`, `"web#1"`), and
`"author": "agent"` when an agent made it. `search --json`, `list --json` and `tag OLD NEW --json` print every match (every entry renamed) as
`{ id, kind, title, status, decision, archived, asked, retired, tags }`, all on one line.

## Environment variables

| variable | purpose |
| --- | --- |
| `KANBRAIN_DIR` | the central brain's folder, instead of the platform default; a project's `.brain/` still takes precedence inside it. An absolute path (`/home/me/todo`, `D:\notes\todo`, `\\server\share\todo`): a relative one is refused, as it would name another folder from each folder `kb` runs in. Set but empty counts as unset |
| `KANBRAIN_WAIT_TIMEOUT` | minutes `kb wait` waits for an answer without `--timeout` (default 8; `0`: no limit) |
| `KANBRAIN_AUTHOR` | `human` or `agent`: who the comments and status changes `kb` makes are recorded as. Without it, `kb` writes `agent` when a coding agent's own variable is set (`AGENT`, `AI_AGENT`, `CLAUDECODE`, `CODEX_SANDBOX`, `CODEX_CI`, `CODEX_THREAD_ID`, `GEMINI_CLI`), else `human` |
| `KANBRAIN_STATE_DIR` | an absolute path that replaces the folder where the kanban app remembers your profile, the details' width and the minimized columns ([what the app remembers](data-format.md#what-the-kanban-app-remembers)); for tests and throwaway runs |
| `KANBRAIN_NO_UPDATE_CHECK` | set (to any value, even `0`) to keep the kanban app from asking GitHub whether a newer release is out |
| `KANBRAIN_ALLOW_ROOT` | set to `1` to allow running as root. kanbrain is per-user and refuses root by default; only use this where root is the only user, e.g. containers |
| `VISUAL`, `EDITOR` | editor for **Open file** (`o`) in the kanban app, checked in that order. It may include arguments, e.g. `code -w`. The fallback is `vi`, or `notepad` on Windows |

## Exit codes

`0` on success. Non-zero if an error occurred (for example an unreadable data folder or an unknown option), with a
message on stderr.
