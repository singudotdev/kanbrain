# Keybindings

The kanban app has a button for every action, and a key for every button: hover a button and its tooltip names the
key, or press `?` for the command palette: what can be done now with its key, on the selected entry first, then on
the tab, then everywhere, filtered as you type; `enter` runs the highlighted one. Keys act on the selected card, or on the selected entry in the notes and decisions
tabs. While you type in a field, keys are just letters; `esc` or `enter` leave the field.

## Board, notes and decisions

| key | action |
| --- | --- |
| `←` `→` `↑` `↓` | move between cards and columns (up and down on the notes and decisions lists) |
| `shift+←` `shift+→` | move the selected card to the previous or next column |
| `v` | lay the board out as kanban columns or as a list (see [Kanban or list](tasks-and-tags.md#kanban-or-list)) |
| `s` | **start**: move to Doing and run its clock (others of yours can keep running) |
| `p` | **park**: move to Parked |
| `d` | **done**: move to Done |
| `t` | **back to to do**: move to To do, e.g. to reopen a done task |
| `enter` / `space` | show or hide the details |
| `n` | **new** task (on the notes or decisions tab, a note or decision) |
| `a` | **add** tasks at the top of To do, one after another (see [Quick add](tasks-and-tags.md#quick-add)) |
| `e` | **edit** title and tags |
| `m` | edit the description |
| `c` | add a **comment**; on a task waiting for your answer, **answer** the agent's question (one waiting on a proposed decision is answered with `y`, `Y` or `j`) |
| `C` | edit or delete one of its **comments**: a list of them, the latest highlighted; `enter` edits, `x` deletes (asks first) |
| `D` | open the **decision** an agent proposed, which the selected task waits on |
| `r` | **relate** to other entries: search and pick |
| `o` | **open** the file in `$EDITOR`; the board reloads when it closes |
| `x` | **delete** (asks first) |
| `y` | **accept** the selected decision, or the one the selected task waits on; it answers a question that names it (`#ID`) |
| `Y` | **accept with a comment**: the editor asks for it, and the waiting tasks get it with the verdict |
| `j` | **reject** the selected decision, or the one the selected task waits on: the editor asks why, which a rejection always says |
| `w` | go to the next task **waiting for your answer**, in every project shown |
| `M` | **move** to another project: a list of every other brain, with a search box (see [Moving to another project](tasks-and-tags.md#moving-to-another-project)) |
| `/` | **search** titles and tags, on every tab; `#tag` matches tags only (several `#tags`: entries with all of them), `@name` the people entries are assigned to; digits (`42` or `#42`) also match the entry with that id, whole, besides the text that has them (ids are per project, so with several projects shown each one's entry 42 shows) |
| `#` | **filter by tags**, on every tab: a dropdown of the tags of what the tab shows, with a search box; each pick adds or takes out `#tag` in the search box, and it stays open for several (`esc` closes) |
| `@` | **filter by people**, on every tab: a dropdown of the board's [users](tasks-and-tags.md#users) and the people the shown entries are [assigned to](tasks-and-tags.md#people), with a search box; each pick adds or takes out `@name` in the search box, and it stays open for several (`esc` closes); after the people, **Mine** keeps only your profile's name there, **New user…** makes a [user](tasks-and-tags.md#users), **Users…** manages them and **Profile…** opens the profile's dialog |
| `esc` | close the details; with them closed, clear the search (words and tags) |
| `f` | on the board, show every done task, or only the latest 20 |
| `F` | on the board, show the **archived** done tasks (see [Archiving done tasks](agents.md#archiving-done-tasks)), or leave them out again |
| `z` | on the board, **minimize** the selected card's column to a narrow strip (in the list, its section to its header); a click on the strip, or on `▸` in the header, shows it again. Cards dropped on it still move there. Remembered for next time, for you alone |
| `Z` | show every minimized column again |
| `1` `2` `3` `4` `5` / `tab` / `shift+tab` | Board, Notes, Decisions, Report, Calendar; `tab` the next, `shift+tab` the previous |
| `I` | **manage the project** shown, or with **All** or several shown of the selected card's project: description, repositories with their roles, tasks per status, what's running, this week's time; with buttons to rename, move and remove them and add a repository |
| `E` | **edit the description** of the project shown, or with **All** or several shown of the selected card's project, shared by its repositories |
| `N` | edit **the role** of the selected card's repository in its project, or of the repository shown (what it owns, exposes and consumes) |
| `A` | **add a project**: pick its code folder, then a project from the list or a new name; see [Projects](tasks-and-tags.md#projects) |
| `H` | the project's **users**: a dialog listing them under a search box that has the keys (type to filter), where `↑` `↓` choose, `enter` or `ctrl+r` **rename** the highlighted one, `ctrl+d` **delete** it (after typing its name), `ctrl+p` sets the **projects** it is in and `ctrl+n` makes a new one, all in the project in view (a chooser asks when several are shown); your own profile can't be deleted or renamed there (see [users](tasks-and-tags.md#users)) |
| `S` | your **profile**: the name comments written here are from (see [the profile](tasks-and-tags.md#the-profile)); the dialog also asks for it when the app opens without one |
| `P` | filter by projects: a dropdown of All, Central, each project and, under it, each of its repositories (`shop/api`, also when it has one); type to filter, `↑` `↓` move, `enter` shows the highlighted one too or no longer (All, every one), staying open for more; `esc` closes it |
| `u` | **undo** the last change the board made (a delete, a move, an edit…); pressed again, redo it. Refused if another program changed those files since |
| `R` | reload the files (the board also reloads by itself when they change) |
| `V` | show or hide the **previews of images linked by URL** (`![](https://…)`), on by default, remembered for you alone; images that are files of the project always show (see [Images and files in texts](#images-and-files-in-texts)) |
| `U` | **update** to the newer release the status bar offers (it asks first, and once about setting kanbrain up for all your agents at user level); not while an agent has a task in doing |
| `G` / `X` | **set up agents at user level** (`kb init --user`) / **remove the user-level setup** (`kb deinit --user`), whichever applies; also in the command palette |
| `Q` | **park** your running tasks and **quit**; agents' keep running |
| `?` | the **command palette**: what can be done now, with its key; type to filter, `↑` `↓` move, `enter` runs it, `esc` closes |
| `q` | quit; running tasks keep their clocks running |

## Report tab

`1` `2` `3` `4` `5`, `tab`, `shift+tab`, `n`, `/`, `esc`, `P`, `I`, `E`, `N`, `A`, `S`, `H`, `G`, `X`, `u`, `R`, `V`, `U`, `Q`, `?` and `q` work as above.

| key | action |
| --- | --- |
| `←` `→` | previous or next period |
| `h` `d` `w` `m` | an hour, day, week or month |
| `t` | back to the current period |
| `g` | group by task or by tag |
| `#` | **filter by tags**: a dropdown of the shown project's task tags; each pick adds or takes out `#tag` in the search box, and it stays open for several (`esc` closes) |
| `@` | **filter by people**: a dropdown of the shown project's users and the people its tasks are assigned to; each pick adds or takes out `@name` in the search box, and it stays open for several (`esc` closes); after the people, **Mine** keeps only your profile's name there, **New user…** makes a [user](tasks-and-tags.md#users), **Users…** manages them and **Profile…** opens the profile's dialog |
| `e` | export to `reports/` as markdown |

## Calendar tab

`1` `2` `3` `4` `5`, `tab`, `shift+tab`, `n`, `/`, `esc`, `P`, `I`, `E`, `N`, `A`, `S`, `H`, `G`, `X`, `u`, `R`, `V`, `U`, `Q`, `?` and `q` work as above.

| key | action |
| --- | --- |
| `←` `→` | previous or next period |
| `d` `w` `m` | a day, week or month |
| `t` | back to the current period |
| `#` | **filter by tags**: a dropdown of the shown project's tags; each pick adds or takes out `#tag` in the search box, and it stays open for several (`esc` closes) |
| `@` | **filter by people**: a dropdown of the shown project's users and the people its entries are assigned to; each pick adds or takes out `@name` in the search box, and it stays open for several (`esc` closes); after the people, **Mine** keeps only your profile's name there, **New user…** makes a [user](tasks-and-tags.md#users), **Users…** manages them and **Profile…** opens the profile's dialog |
| `i` | which interactions: all, time, moves, comments, new entries |
| `↑` `↓` | select the entries shown, in the order of their first interaction |
| `enter` / `space` | show or hide the selected entry's details |

## Images and files in texts

Descriptions, comments and the project's texts are drawn as markdown, and `![alt](dest)` draws the image
([CommonMark: images](https://spec.commonmark.org/0.31.2/#images)):

- a path in the brain's `assets/` or the repository, as [`kb attach`](data-format.md#references-images-documents-and-urls)
  writes it, shows the file; a path that leaves them or has no file shows `[alt] (why)`, not an error;
- an `https` URL shows a preview, fetched in the background and cached in the cache folder (at most 10 MB and 20 seconds
  each, 200 MB in all, PNG, JPEG, GIF, WebP and BMP only). While it loads, or when it failed, the link is shown with
  why. `http`, any other scheme, `localhost` and private addresses are never fetched, and show as links. `V` turns the
  previews off, so no URL is fetched and each shows as a link;
- a click on an image opens it at its own size with the system's program; a click on a link to a file of the project
  (`[spec](assets/documents/spec.pdf)`) opens it so, and says in the status bar why when it can't.

In the text editor (descriptions, comments, answers, a decision's reason, a project's text), `ctrl+v` (`cmd+v` on
macOS) with an **image on the clipboard** (a screenshot, or an image copied from a program, with no text with it)
imports it into the brain's `assets/images/` under a timestamp name and puts its link at the cursor; text on the
clipboard is pasted as text as before. **Files dropped on the window** while the editor is open go in the same way, one
link a line: a file under the folder that holds the project's `.brain/` is referenced where it is, any other is imported
(`assets/images/` for an image, `assets/documents/` else); the central brain has no repository, so everything there is
imported. A file over the brain's import limit (50 MB unless `kb import-limit` says another) is refused in the status
bar, saying to raise the limit or reference it. A drop with no editor open says to open one (`m` or `c`).

## Fields and dialogs

| where | keys |
| --- | --- |
| search box | type to filter; `enter` or `esc` stop typing and keep the filter |
| quick add | `enter` adds the task and keeps the field open for the next; `esc` closes it |
| users dialog (`H`, or **Users…**) | type to filter the users (case ignored); `↑` `↓` choose a user; `enter` or `ctrl+r` asks the new name (`enter` renames, `esc` goes back); `ctrl+d` asks to type the user's name (`enter` deletes it, `esc` goes back); `ctrl+p` the projects the user is in (`↑` `↓` choose, `space` or `enter` adds it to one or asks to type its name to take it out, `esc` goes back); `ctrl+n` new user (with several projects shown, a checklist asks where: `space` checks, `enter` creates, `esc` goes back); with several projects shown, rename and delete first ask which project; `esc` clears the search, then closes it |
| profile dialog (`S`, or on opening without a profile) | type a name; `enter` saves it, `esc` closes it (without one it asks again at the next start) |
| new / edit form | `tab` (`shift+tab` back) moves between project (new entries), title, tags, people, related and, for a new task, its column, selecting the field's text so typing replaces it; so do `↓` (`↑` back) where no list takes them: in the title, on the column, and in the tags with none to pick, when no tag in use and not added yet contains what's typed (`↑` also with none highlighted); `enter` saves; `esc` cancels. In **Project**: type to search, `↑` `↓` move, `enter` picks it and goes on to the title. In **Tags**: the tags in use drop down, filtered by the one typed; typing a tag's start highlights it, `↓` `↑` move, `enter` adds the highlighted one as a chip in place of what's typed, a click the one clicked, a comma or space the one typed; a chip's × takes it off; with none highlighted, `enter` saves, with the tag typed. **People** works the same, with the names already assigned in that brain, whatever the case. In **Related**: type to search, `↑` `↓` move, `enter` checks or unchecks; the Save button saves. On **Column**: `←` `→` pick it. After a save stopped over a title `kb` changed too, `ctrl+t` (**Use it**) takes that title |
| text editor (descriptions, comments, answers, a decision's reason, a project's description and notes) | `enter` new line; `esc` or `ctrl+enter` **save** (the button says what: **Answer**, **Add comment**, **Accept**, **Reject**, **Save**); **Discard changes** (`ctrl+d`) throws the edit away; a new comment shows who it is **from** under the text (your profile's name, not editable); with nothing typed, `esc` or **Close** closes it. A save over what `kb` changed meanwhile merges it line by line; lines you both changed show as conflicts: `m` yours, `t` theirs, `b` both, `tab` or `↑` `↓` move (`shift+tab` back), `enter` (**Use the result**) puts the merged text in the editor, `esc` (**Yours for the rest**) takes yours where nothing's picked, `ctrl+d` (**Discard changes**) keeps theirs |
| tell the agent? (saving a task an agent is working on) | type an optional note; `enter` saves and tells the agent, as your comment; `ctrl+enter` just saves; `esc` goes back to the form or editor |
| link picker | type to search; `↑` `↓` move; `enter` links or unlinks; `esc` closes |
| comments (`C`) | `↑` `↓` move; `enter` edits the highlighted comment; `x` deletes it, after asking; `esc` closes |
| "which project?" (quick add, or move) | type to filter; `↑` `↓` move; `enter` opens the quick-add field there, or moves the entry; `esc` closes it |
| Manage project (`I`) | `↑` `↓` highlight a repository; `r` renames it, `M` moves it to another project, `x` removes it, `N` edits its role; `R` renames the project, `E` edits its description, `A` adds a repository, `X` removes the project; `esc`, `enter`, `I` or `q` close it |
| add a project (`A`), once its folder is picked | type a new project's name, or to search the projects; `↑` `↓` move; `enter` adds the folder to the highlighted project (a new one: the name typed); `ctrl+u` checks or unchecks "Also set up kanbrain for all my agents (user level)", shown only while that isn't set up or declined, unchecked to begin with; `esc` cancels, back to Manage project if it was opened from there |
| rename and move (from Manage project) | type the name, or to search projects; `↑` `↓` move; `enter` applies; `esc` goes back |
| remove (from Manage project) | `y` or `enter` unlinks, keeping the tasks; `d` unlinks and deletes them; `n` or `esc` goes back |
| confirmation (delete, update) | `y` or `enter` goes ahead; `n` or `esc` cancels |
| the question before the first update (set up kanbrain for all your agents, user level) | `y` or `enter` sets it up; `n` or `esc` is a no, remembered, so it's not asked again; either goes on to the update's confirmation |
| right-click menu | `↑` `↓` move; `enter` or an item's own key chooses it; `esc` or a click outside closes it |
| command palette | type to filter by what it does or its key; `↑` `↓` move; `enter` runs it; `esc` closes |

Dropdowns and pickers show 8 rows at most (the form's Project, Tags, People and Related fields, 6; Add project's and Manage
project's project lists, 5; the command palette, 12) and scroll past that; a line under them says
how many more are below (`↓ 4 more · type to filter`) and above (`↑ 2 above`), and `↑` `↓` keep the highlighted row in view.

In every field and the editor, `ctrl+a` selects all, `ctrl+c` / `ctrl+x` / `ctrl+v` copy, cut and paste with the
system clipboard (`cmd` on macOS), and `shift` with the arrows, `home` or `end` selects text. Typing or pasting
replaces the selection. Text shown rather than typed into (the details, the dialogs' text, the conflicts' sides, the
status bar's message) is selected with the mouse, and `ctrl+c` copies it as shown, without the markdown, a line break
between paragraphs, list items and code lines; a field with text selected copies its own first. Cards and list rows
aren't text to select: dragging them moves them, and their title and tags are selected in the details.

## Mouse

| action | effect |
| --- | --- |
| click a card or entry | select it |
| double-click a card or entry | open its details |
| right-click a card or entry | its menu: details, the status moves, edit, description, comment or answer, the proposed decision, link, accept or reject (a decision, or a task waiting on one), move, open file, delete; each item names its key |
| drag a card onto a column | move it there; the column lights up while the card is over it |
| drag a row onto a section's header (list) | move it there; the header lights up while the row is over it |
| mouse wheel over the board | scroll the column under the pointer up and down |
| horizontal wheel, or `shift`+wheel, over the board | scroll the columns sideways, when the window is too narrow for them |
| two fingers on a touchpad over the board | scroll each way the fingers go: the column up and down, the columns sideways |
| drag a column's scrollbar, or the board's under the columns | scroll it; a press beside the thumb jumps there, and the wheel over a bar scrolls it too. Drawn only where there's more to see, and only while the pointer is over that column (or the board, for the board's), or the bar is held |
| **Kanban** / **List** next to the tabs | lay the board out as columns or as a list |
| `+` on a column, or on a list's section | the new task form, with that column picked |
| click a day in the calendar's month | show that day |
| **Project ▾**, then projects in the list | show each too, or no longer (All, every one); type in its box to filter, click outside to close |
| **×** on a project chip, beside **Project** | take just that project or repository out of the pick (none left is All), without opening the list; the dropdown (`P`) is the keyboard path |
| **Tags ▾**, then tags in the list | add or take out each as `#tag` in the search box; type in its box to filter, click outside to close |
| **People ▾**, then people in the list | add or take out each as `@name` in the search box; **Mine**, **New user…**, **Users…** and **Profile…** follow them; type in its box to filter, click outside to close |
| click an interaction in the calendar | show its entry's details |
| **Park & quit**, at the end of the projects row while a task of yours runs | park your running tasks and quit, as `Q` |
| drag the details' left edge | make them wider or narrower: never narrower than 320 px, nor so wide the board keeps less than 360 (in a window too narrow for both, the details keep their 320); remembered for the next time the app opens |
| double-click the details' left edge | put them back to 420 px |
| click an entry under "Related" | go to it |
| click a link in a description or comment | open it in the browser |
| click in text | place the cursor |
| drag, `shift`+click | select text; in text shown, across its paragraphs (all of a description, one comment), not into the next |
| double-click / triple-click in text | select a word / the line (in text shown, the paragraph); dragging on extends by words / lines |
| click outside the text shown selected | drop its selection |
| middle-click in text (Linux) | paste the primary selection (the text last selected, in any app, text shown too) |
