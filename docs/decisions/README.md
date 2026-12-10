# Decisions

Why things are as they are, one file each, named `NNNN-title.md` and numbered in the order they were taken. Each has
a Context, the Decision and its Consequences, and a status line; a later decision that replaces or changes an
earlier one says so in its own status line, and the earlier one points to it. These files are written by hand in this
repository (they aren't exported by `kb`: a project's own decisions, which `kb add --decision` records, live in its
`.brain/`). A test keeps this list complete: a file added here without a line below fails it.

1. [kanbrain-core follows Cargo's SemVer, and the command line's types are non-exhaustive](0001-kanbrain-core-follows-cargo-semver.md)
2. [Agents hear the user's comments mid-work through a hook, with no new comment kind](0002-agents-hear-the-users-comments-through-a-hook.md)
3. [Entries log their changes in an `## Activity` section, as additions and removals](0003-entries-log-their-changes-in-an-activity-section.md)
4. [The edit hook takes for an entry what `kb` reads as one](0004-the-edit-hook-takes-for-an-entry-what-kb-reads-as-one.md)
5. [CI runs a job for what a change touches, and none for a tree already checked](0005-ci-runs-a-job-for-what-a-change-touches-and-none-for-a-tree-already-checked.md)
6. [Changes and releases are squashed, and `main` holds one commit per release](0006-changes-and-releases-are-squashed-and-main-holds-one-commit-per-release.md)
7. [The editor merges what `kb` changed, and asks only about lines both changed](0007-the-editor-merges-what-kb-changed-and-asks-only-about-lines-both-changed.md)
8. [Long lists draw only the rows near the view](0008-long-lists-draw-only-the-rows-near-the-view.md): superseded in part by [9](0009-one-box-per-run-of-rows-heights-kept-and-the-scroll-anchored.md)
9. [One box per run of rows, heights kept, and the scroll anchored](0009-one-box-per-run-of-rows-heights-kept-and-the-scroll-anchored.md): supersedes part of [8](0008-long-lists-draw-only-the-rows-near-the-view.md)
10. [Cards and columns lay out as blocks, spaced by margins](0010-cards-and-columns-lay-out-as-blocks.md)
11. [The app reloads the files that changed, and saves over none it didn't read](0011-the-app-reloads-the-files-that-changed-and-saves-over-none-it-didnt-read.md)
12. [kb reads a brain side by side, and one entry's file alone](0012-kb-reads-a-brain-side-by-side-and-one-entrys-file-alone.md)
13. [Rows above the view are laid out out of sight first](0013-rows-above-the-view-are-laid-out-out-of-sight-first.md): amends [9](0009-one-box-per-run-of-rows-heights-kept-and-the-scroll-anchored.md)
14. [Times with jiff, not chrono](0014-times-with-jiff-not-chrono.md)
15. [The app remembers in the state folder, not in a brain](0015-the-app-remembers-in-the-state-folder.md)
16. [The app never runs headless, and says a failed connection as an error](0016-the-app-never-runs-headless-and-says-a-failed-connection.md)
17. [`kb context` says what a decision decided, and what bears on the task in progress](0017-context-says-what-was-decided-and-what-bears-on-the-task.md)
18. [The app draws its decorations where the window system draws none](0018-the-app-draws-its-decorations-where-the-window-system-draws-none.md)
