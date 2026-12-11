# Data format

Everything kanbrain knows is stored in folders of plain markdown files: the central brain, and one `.brain/`
per project repository. You can read them, edit them, grep them and version them.

```
~/.local/share/kanbrain/       ← the central brain
├── 0001-feature-export-csv.md     ← one file per task, note or decision
├── 0002-fix-login-500.md
├── tags.md                        ← tag colors
├── last-id                        ← the highest id given so far
├── format                         ← the data format's version (a brain made before 0.4.0 gets it once migrated)
├── settings                       ← the brain's settings, once one is set
├── assets/                        ← the files `kb attach` imported, once one is (see References)
│   ├── images/
│   └── documents/
├── projects.md                    ← the registered repositories, by project
├── projects/
│   ├── shop.md                    ← project shop's card, shared by its repositories (named after the project:
│   │                                a name other than its own slug adds a hash of itself, `acme-corp-1a2b3c4d.md`
│   │                                for Acme Corp, so names that slug alike don't share one)
│   └── shop.users                 ← project shop's users, named as its card (`central.users` for the central brain)
└── reports/                       ← markdown report exports (never read back)

~/code/shop-api/.brain/            ← a repository of project shop, made by `kb init shop`
├── 0001-rate-limit-login.md       ← its own entries, numbered from 1
├── tags.md
├── last-id
├── format
├── settings                       ← once one is set
├── assets/                        ← imported images and documents, once there are some (see References)
├── project.md                     ← which project it belongs to, and this repository's role in it
└── reports/                       ← `kb report --save` run in the repository (committed with `.brain/` unless
                                     ignored)
```

## Projects

The central brain's `projects.md` lists the repositories `init` registered: the project's name, then the path of
the repository's `.brain/`. Several lines with the same name are one project's repositories. On Windows the path is
written without the `\\?\` prefix canonicalizing adds, unless the plain path would name another folder; one written
with it (by an earlier kanbrain, or by hand) reads the same.

```markdown
# Projects

- shop: /home/you/code/shop-api/.brain
- shop: /home/you/code/shop-web/.brain
- blog: /home/you/code/blog/.brain
```

A project's card, `projects/<name>.md` in the central brain, holds the application's horizontal context: what it is,
its services and how they connect, the conventions they share. A name that isn't its own slug (`My_App`, `日記`) adds
a hash of itself (`projects/my-app-1a2b3c4d.md`), so names that slug alike keep a card each; its `# name` title says
whose it is. Every repository of the project shares it:

```markdown
# shop

Online shop: catalog, cart and Stripe payments. shop-api (Rust, axum + Postgres) serves the REST API; shop-web
(React) is the store and only talks to shop-api, over `/api/v1` with a JWT. Prices are in cents everywhere.
```

A repository's `.brain/project.md` names its project as its title and, in a project of several repositories, says
what this one's role is among them (how to build or run it belongs in its `CLAUDE.md`). Right under the title, a
`- repo:` line gives the repository's name in the project when it isn't its folder's (see
[`kb init`](cli.md#kb-init)):

```markdown
# shop
- repo: web

The store: UI only; every piece of data comes from shop-api, nothing is kept but the local cart.
```

The registry, the cards and the project files can be edited by hand, from the kanban app, or with
`kb project describe` / `project notes`. A registered folder that's gone is skipped, and a new repository can take its
name.

### Users

A project's **users** (see [People](tasks-and-tags.md#people)) are listed beside its card, in `projects/<name>.users`
(the card's file name with `.users`; `central.users` for the central brain, a name no project can take). It is a
separate file so that versions without users never read it (a line in the card would show in the description). Every
repository of the project shares it, and no other project reads it: the same name may be in several projects' lists, each its own. A `# Users of shop` title, then one `- name` line per user, as typed and once each
whatever the case; blank lines and any other line are ignored:

```markdown
# Users of shop

- ana
- Bo
```

A name is a user when it is in the list; deleting one only takes its line out, and the tasks keep the name. The file
is absent until a user is made (`kb user add`, `--as`, `assign`, the app) or `kb init --all` makes it, once, from the
names tasks and comments already use.

## Task files

Named `NNNN-slug.md`: the task id, zero-padded, plus a slug of the title. Renaming a task renames its file.

```markdown
# Fix login 500

- id: 2
- status: doing
- tags: prod, support
- created: 2026-09-24T10:12:00+02:00

## Description

Customer X reported it at 10:05.
- check nginx logs
- rollback candidate: v1.4.2

## Comments

### 2026-09-24T10:30:00+02:00 (agent, question)

Is a 30s timeout fine for the SSO provider, or should it fail faster?

### 2026-09-24T10:40:00+02:00 (edited 2026-09-24T10:52:00+02:00)

Found it: nginx timeout is 5s. Root cause confirmed.

### 2026-09-24T11:30:00+02:00

Raised to 30s, monitoring.

## Activity

- 2026-09-24T10:35:00+02:00 title (agent)
  - from: Fix login
  - to: Fix login 500
- 2026-09-24T10:36:00+02:00 tags: +prod +support -bug
- 2026-09-24T10:41:00+02:00 related (agent): +5 -shop-api#3
- 2026-09-24T10:50:00+02:00 description

## History

- 2026-09-24T10:15:00+02:00 todo -> doing (agent)
- 2026-09-24T18:00:00+02:00 doing -> parked
- 2026-09-25T09:30:00+02:00 parked -> doing

## Sessions

- 2026-09-24T10:15:00+02:00 -> 2026-09-24T18:00:00+02:00 (7h 45m)
- 2026-09-25T09:30:00+02:00 -> running
```

| part | meaning |
| --- | --- |
| `# title` | first level-1 heading |
| `- id:` | **required**, unique number. New entries get one more than the highest ever given in the folder (see `last-id`), so a deleted entry's number is never reused |
| `- status:` | `todo`, `doing`, `parked` or `done` |
| `- kind:` | `note` or `decision`; tasks have no `kind` line. Notes and decisions have no `status`, `History` or `Sessions` |
| `- decision:` | decisions only: `proposed` (waiting for a person to accept or reject it) or `rejected`. Without it a decision is accepted, in force |
| `- reviewed:` | notes only: the day someone last checked the note still holds, `2026-11-20` (`kb review`). A note neither created nor reviewed in the last 90 days is marked stale. Only written once set |
| `- retired:` | notes only: the day the note stopped being true, `2026-12-01` (`kb retire`). `kb context` leaves it out. Only written once set |
| `- replaced by:` | notes only: the id of the note that took its place (`kb add --note --replaces`). Only written once set |
| `- archived:` | done tasks only: when `kb archive` archived it by hand; written between `status` and `tags`, only when it is, and cleared when the task moves out of done. Older versions keep it as an unknown line. Tasks that the brain's `archive-after` setting archives by their age have no such line (see [`settings`](#settings)) |
| `- tags:` | comma or space separated, may be empty |
| `- assigned:` | the people the entry is assigned to, comma or space separated, as typed (`ana, bo`: a user name of your forge, say), written after `tags` and only when there is someone. Names are compared whatever their case and never repeat in a line; a leading `@` isn't part of one. Added in 0.9.0 without a new format version: older versions keep the line as an unknown key and write it back. See [People](tasks-and-tags.md#people) |
| `- blocked by:` | ids of the tasks this one waits for, e.g. `3, web#4` (`web#4` is task 4 of the project's `web` repository); only written when there are any, and only on the blocked task: what a task blocks is worked out from the others. The task is blocked while any of them isn't done. Older versions keep the line as an unknown key and write it back |
| `- waits on:` | tasks only: the URL of the page (a pull request, a build...) the task waits on, set by `kb await`; only written while it waits. Shown as `waiting on [PR #12](URL)` until the task is done; nothing checks it |
| `- links:` | ids of related entries, e.g. `3, 12`; only written when there are links. Ids are shared by tasks, notes and decisions. `shop-api#3` is entry 3 of the project's `shop-api` repository |
| `- created:` | creation time |
| `## Description` | free text about the task, kept as is. Edit it with `m` in the kanban app |
| `## Comments` | one `### <created>` heading per comment, then the comment's text, oldest first. After the time, in parentheses and separated by commas: `agent` when an agent wrote it, `question` when it's a question to the user, `as NAME` when it speaks for a person (`kb comment --as`; first, as typed, one word; older versions keep it as an unknown word and write it back), `answer` when it's a verdict on the decision a question asked about (which an agent may give on the user's word), `edited <time>` if it was changed later. A person's plain comment has none. A parked task whose latest question has no person's comment, nor an answer, after it waits for an answer |
| `## Activity` | one item per change to the title, tags, people, related entries or description, oldest first: `- TIME WHAT`, with ` (agent)` when an agent made it. A title says what it was and became on the two lines under it, as a title may say anything; tags, people and related entries, what was added (`+`) and removed (`-`), people as typed and related entries as `- links:` writes them (`- TIME assigned: +ana -bo`); a description, only that it changed. Notes and decisions have it too. Only written once there's a change; kanbrain 0.6.0 and later write it, and older versions keep it as it is. A kind of change a version doesn't know (`assigned`, to 0.9.0 and earlier) is one of the items it can't read, kept as written, as below |
| `## History` | one line per status change: `- TIME FROM -> TO`, with ` (agent)` when an agent made it. Oldest first. The latest `-> doing` line says who runs the task: the board shows a person's in cyan, an agent's in green, or in purple (the color of a person's chip) when the agent's task is assigned to a person, and any number can be in doing at once |
| `## Sessions` | tracked time, one line per session: `- START -> END (duration)`, or `- START -> running` for the open one. Only written once the task has been in doing; the duration is informational |

Headings inside the description must be `###` or deeper, and inside comments `####` or deeper. A `##` line starts a new
section, and inside Comments a `### <timestamp>` line starts a new comment. The kanban app's editor adjusts headings for
you. When editing by hand, a `### ` line that isn't a timestamp is kept as part of the comment.

Times are stored as RFC 3339 with your UTC offset, so files stay correct across time zones and DST changes.

## Editing by hand

Press `o` on a task (or **Open file**) to open its file in `$EDITOR`. The board reloads when you close the editor,
and also by itself whenever files in the folder change, so edits from anywhere else show up within a second.

When typing times by hand, all of these are accepted:

```
2026-09-24T10:12:00+02:00      (RFC 3339)
2026-09-24 10:12:00
2026-09-24 10:12
2026-09-24T10:12:00
2026-09-24T10:12
```

Times without an offset are read as your local time: in the hour a DST change repeats, the first of the two; in the
hour it skips, as many minutes past the change. On the next save they're rewritten in the full format.

### Fixing mistakes

**Moved a task to done too early, or forgot to.** Move it back on the board; each change adds a history line.
To correct the date of a change, open the task with `o` and edit the time on its `## History` line:

```markdown
- 2026-09-25T09:12:00+02:00 doing -> done     ← before
- 2026-09-24 18:30 doing -> done              ← after
```

History lines are sorted by time when read, so the line order doesn't matter.
The `- status:` line decides where the task stands; the history is only the record of how it got there.

### What kanbrain fixes for you

| situation | what happens on load |
| --- | --- |
| missing `status` | `todo` |
| a `running` session that isn't the last one | closed at the start of the next session |
| a `running` session on a task that isn't `doing` | closed at the task's latest status change |
| `- links:` to an entry that no longer exists (e.g. its file was deleted by hand) | removed |
| `- blocked by:` a task that no longer exists (here, or in another repository that can be read) | removed, as links are |
| `- links:` to another repository's entry that no longer exists (e.g. its file was deleted by hand) | removed. Only once that repository can be read: while its folder is missing (an unmounted disk, say) links to it are kept, and `show` and the app leave them out |
| missing `created` | the time of the first history line, or now |
| other `- key:` lines, `- links:` words or `##` sections (e.g. written by a newer version, or by you) | kept and written back as they are; other sections move to the end of the file |
| an `## Activity` item that doesn't read as one (another kind of change, a time that isn't one) | kept and written back as it is, after the others |
| two entries with one id (a sync tool's conflict copy, or one added on two machines at once) | all but one get the next free ids: the one under its own file name keeps it, else the oldest |
| a title on several lines (as versions before 0.4.0 wrote a title typed with line breaks) | read as one line, the lines right under it joined to it |
| a byte-order mark at the start of a file (some Windows editors write one) | skipped |
| a file that can't be read (e.g. no `id`, or a history line it can't parse) | skipped, with a warning in the status bar. **The file is not touched** |

These fixes are made by whatever works in the folder: the app, which shows every brain, and `kb` run in it or
with `--project`. Reading another repository's entries to show or check a link to them, or completing a command
line, writes nothing there. A `kb` command that changes one entry alone (`comment`, `ask`, `describe`, a move to a
status other than `doing`) reads only that entry's file, so it fixes nothing else; the next command that reads every
entry (`list`, `context`, `show`, `start`, `add`, or any command with `--json`) does. When no file is named for the
entry's number (renamed by hand), another shares it (a conflict copy), or that file can't be read or holds another
id, it reads every entry too.

Other `.md` files in the folder that aren't tasks (such as a README) are reported as skipped and otherwise ignored.
`last-id` holds the highest id given so far, so ids aren't reused; without it (a folder from an older version),
the highest id among the entries is used.

## Format versions and migrations

Every brain (the central one, each repository's `.brain/`) is in a numbered data format, written in its `format`
file, written when the brain is made; a brain without one is format 1. A kanbrain version that changes the format
brings older brains to it with a **migration**:

- it runs when a brain is opened to be changed (a `kb` command, the kanban app), and for every registered brain on
  `kb update` (through `kb init --all`), under the brain's write lock;
- before it, the whole brain is copied to your cache folder, `<cache>/kanbrain/backups/<key>/<time>-format-<from>-to-<to>/`
  (`~/.cache` on Linux, `~/Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows; for a brain in the system's
  temporary folder, `<tmp>/kanbrain-cache/`, beside its write lock, both deleted once the brain is gone), so a
  migration can be undone by copying it back. Deleting a brain with `--purge` deletes its backups and lock there too;
- each step writes the new format when it's done, so an interrupted migration resumes where it stopped.

A brain in a format **newer** than your kanbrain knows (a teammate's `.brain/` from git, written by a newer version)
is refused entirely, neither read nor written, since an older version would misread what it doesn't know and
rewriting it would lose it: commands on it fail and the kanban app leaves it out, both saying to update with
`kb update`. Nor is anything written around it: `kb init` there is refused, and `kb init --all` (so `kb update`) says
it and leaves its `.brain/project.md`, agent files and hooks as they are. Renaming, moving or removing a repository of
its project, which rewrites the links on both sides, is refused too.

The release notes say when a version changes the format.

### Rules for changing the format

Updating from any earlier version, however old, to the latest must always work and lose nothing: `kb update` runs
`kb init --all`, and CI (`e2e/upgrade.sh`, `e2e/update.sh`, the fixtures in `e2e/fixtures/`) runs it from every release
before a release can be published. So:

- **Changes are additive.** A new field is a new `- key:` line, a new section a new `##` heading, a new file a new
  name beside the others (`settings`, `projects/NAME.users`): ones an older version doesn't read and keeps as it
  found them.
- **Readers tolerate what they don't know.** An unknown `- key:` line, `- links:` word or `##` section is kept and
  written back; an unknown line in `settings` is kept as written; an unknown file in a brain is left alone; a
  state-folder file is read if it can be and ignored if not (an app of an older version leaves a newer one's
  alone).
- **Anything else is a breaking change** (a field whose absence means something else, a file moved or renamed, a
  meaning changed): it comes with a migration, a new data format, done by
  `kb init --all`, with the backup above first, and a test: a brain in the old format migrated to what the new one
  expects. The format fixtures (`e2e/fixtures/brains/`) keep every format that was released: one that stops being
  read fails `core/tests/cli/fixtures.rs`. Never edit or delete a fixture to make a change pass; add the migration.
- **What `init --all` writes outside the brains** (agent sections, hooks) is brought to the version's own and leaves
  the user's text, permissions and hooks around it as they were (`e2e/upgrade.sh` checks it from every release).
- **The state folder's files** (below) are read as every earlier version wrote them, by a test of
  `e2e/fixtures/state/`.

## References: images, documents and URLs

A description or a comment can point to an image, a document or a URL with a plain markdown link
([CommonMark: links](https://spec.commonmark.org/0.31.2/#links) and
[images](https://spec.commonmark.org/0.31.2/#images)). Nothing is added to the entry's file but that text: no field,
no section, so **the data format's version doesn't change**. An older `kb` reads and writes such an entry as the text
it is (the link stays as written, `show` and `search` print it as it is), and a brain written by an older version
reads unchanged in this one. There are three kinds, and `kb attach` makes each:

| what | the link | where the file is |
| --- | --- | --- |
| a file already in the project, **referenced** where it is | `[spec](docs/spec.pdf)`, `![](docs/ui.png)` | the path is relative to the **repository root**, the folder holding `.brain/`; nothing is copied. The central brain has no repository, so it references no file |
| a file with no place in the project, **imported** | `![shot.png](assets/images/shot.png)`, `[spec.pdf](assets/documents/spec.pdf)` | copied into the brain's `assets/images/` (an image: `png`, `jpg`, `jpeg`, `gif`, `webp`, `bmp`, `svg`, `avif`) or `assets/documents/` (any other file); the path is relative to the **brain**. The central brain and each project's `.brain/` both have them |
| a **URL** | `[report.pdf](https://example.com/report.pdf)`, `![](https://example.com/x.png)` | nowhere: it is only linked, `http` or `https` |

A reader tells an imported file from a referenced one by its path: one under `assets/images/` or `assets/documents/`
is looked for in the brain first, then from the repository root; any other path from the root only.
A destination never leaves them: `..`, an absolute path and a link that leads out of the brain's `assets/` or the
repository are refused. A name with a space or a parenthesis in a referenced path is written with
[percent-encoding](https://www.rfc-editor.org/rfc/rfc3986#section-2.1) (`docs/My%20spec.pdf`), which is
read back.

The app draws these links (see [keybindings](keybindings.md#images-and-files-in-texts)) and keeps the previews it
fetches of `https` image URLs in the user's cache folder (`kanbrain/previews/` there, 10 MB an image and 200 MB in all,
the least recently used removed first), never in a brain: a brain holds only the link, and the cache can be deleted at
any time.

Imported files are named by `kb`, in a safe name: letters, digits, `.`, `_` and `-` (anything else becomes `-`), no
leading dot, an extension in lowercase. A file of that name with the same content is reused, with other content the
new one is named `NAME-2.EXT`, `NAME-3.EXT`…: a file is never overwritten, and none is renamed. What has no name
(stdin, a pasted screenshot) is named `image-20261210-101502.png` (`file-…` for other files) from the local time and
the extension its first bytes show. A file over the brain's `import-limit` (50 MB unless its `settings` say another) is
refused: it is referenced instead, or the limit is raised. The files are committed with the brain, which grows by
them; `kb` never deletes one, not even when no text links to it any more.

## `settings`

A brain's settings, beside its entries and committed with them: a text file of `key: value` lines, written only once a
setting is set (taking the last one away deletes the file). Older versions never read it, so it doesn't change the
data format's version, and a line this version doesn't read (a newer version's setting) is kept as written when
another is saved.

```
archive-after: 30d
docs-links: on
import-limit: 50MB
```

| key | meaning |
| --- | --- |
| `archive-after` | an age in hours, days or weeks (`12h`, `30d`, `2w`): done tasks whose last change is older than that count as archived when read, nothing rewritten. Set with `kb archive --after`; without it, none are archived by their age |
| `import-limit` | the largest file `kb attach` imports into the brain's `assets/` (see [References](#references-images-documents-and-urls)): a number of bytes, then `B`, `KB`, `MB` or `GB` (a KB is 1024 bytes): `50MB`. Set with `kb import-limit SIZE`, back to the default by `default`; without it, 50MB |
| `docs-links` | `on`: the agent section `kb init` writes also asks agents to base what they write on official documentation and link it. Set with `kb docs-links on`, taken out by `off`; without it, off |

## `tags.md`

Tag colors, one per line:

```markdown
# Tag colors

Edit freely. Colors: red, orange, gold, …, or #rrggbb.

- prod: red
- support: #33aaff
```

New tags are added automatically. See [tag colors](tasks-and-tags.md#tag-colors).

## What the kanban app remembers

Apart from the brains, which are shared, the app keeps what is yours alone in a `kanbrain-app` folder of your state
folder (`$XDG_STATE_HOME`, else `~/.local/state` on Linux; `~/Library/Application Support` on macOS; `%LOCALAPPDATA%`
on Windows; an absolute `$KANBRAIN_STATE_DIR` replaces that folder, for tests). One small text file per value, each
written through a temporary file renamed over the last:

| file | holds |
| --- | --- |
| `profile` | who you are in the app: your name, as one name, on the first line (blank lines and what follows the name are ignored). No file, no profile: the app asks for one when it opens. `kb profile` prints it, and `kb profile NAME` sets it |
| `drawer-width` | the details' width, in pixels, as a number; one that isn't finite and positive is ignored |
| `collapsed-columns` | the minimized columns, one status name (`todo`, `doing`, `parked`, `done`) a line |
| `url-previews` | `on` or `off`: whether the app fetches and draws previews of `https` image URLs (the `V` key; see [Images and files in texts](keybindings.md#images-and-files-in-texts)). No file, or anything but `off`, is on |
| `sessions/SESSION` | what the agent hooks know of one coding-agent session (`session_id` of the hooks' input, in a safe file name): a line `BRAIN-FOLDER TAB ID` for each `kb start ID`, `BRAIN-FOLDER TAB new TAB SECONDS` for each `kb add --start` the session ran (SECONDS since 1970; the task it made is the agent-started one in Doing from that second on), so the hooks ask for a task *this session* started. Written by `kb hook tool` as it sees those commands, never by the app and never in a brain; files nobody wrote in 30 days are deleted. `sessions/SESSION.p-PROMPT` is an empty marker that says the hook already answered that prompt (two hooks, the project's and the user's, run for one), kept for the latest prompt of the session. See [Tasks belong to a session](agents.md#tasks-belong-to-a-session) |
| `user-level-declined` | a line of text, only that the file exists counts: it is there once you answered no to the offer to set kanbrain up for all your agents ([user level](agents.md#kanbrain-for-every-repository)), or ran `kb deinit --user`, so it isn't asked again; `kb init --user` still sets it up any time |

```
ana
```

## Writes are atomic

Task files are written to a temporary file (`.NNNN-slug.md.PID-N.tmp`), flushed to disk, and then renamed into
place, so a crash or power loss never leaves a half-written task file. A temporary file a crash leaves behind is
deleted once it's an hour old, the next time a `kb` command or the app writes to that brain.
On Windows, a file another program has open for a moment (an antivirus, the search indexer, an editor) can't be
replaced or deleted: the rename, or the delete, is tried again for up to about 1.3 seconds before it fails.
