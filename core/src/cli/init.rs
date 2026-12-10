//! `kb init`: makes the current folder a project. It gets its own `.brain/` with a card
//! (`project.md`: its name and what it's about), is registered in the central brain so the kanban app
//! shows it and can filter by it, and its coding agents are told how to use it, by a short section in
//! their instructions file (`CLAUDE.md`, `AGENTS.md`). Without that section an agent doesn't know the
//! brain exists until someone pastes it by hand.
//!
//! `kb deinit` undoes it, except for `.brain/` itself: its tasks, notes and decisions are the
//! repository's, often committed with it, so deleting them is left to the user.

use super::claude;
use super::hook::Agent;
use super::manage::{Step, StepKind};
use crate::model::counted;
use crate::projects;
use crate::store::{self, PROJECT_DIR, Store};
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::Path;

/// Instructions files agents read at the start of a session: Claude Code's, and the cross-agent one.
const AGENT_FILES: [&str; 2] = ["CLAUDE.md", "AGENTS.md"];
/// Created when the project has none of `AGENT_FILES`.
const DEFAULT_AGENT_FILE: &str = "CLAUDE.md";
/// What every start marker begins with. The section starts and ends with markers, so running `init` again updates it in
/// place instead of adding another, and everything around it is left alone. A marker carries the version of the `kb`
/// that wrote it, `<!-- kanbrain:start v0.9.5 -->` (see [`start_marker`]); one before 0.9.5 has none, and `kb context`
/// says so when the section is older than the `kb` running.
const START_PREFIX: &str = "<!-- kanbrain:start";
/// What ends a start marker, after its version if it has one.
const MARKER_END: &str = " -->";
/// See [`START_PREFIX`].
const END: &str = "<!-- kanbrain:end -->";
/// The running `kb`'s version, which the markers it writes carry.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// UTF-8's byte order mark, which some Windows editors start a file with.
const BOM: &str = "\u{FEFF}";

/// Codex's folder in a repository: the hooks go in it when it's there.
const CODEX_DIR: &str = ".codex";

/// The section for Claude Code (`CLAUDE.md`); [`section_text`] adapts it for the other agents. Read at the start of
/// every session, so it holds only the cycle and the limits; the rest is `kb help agents`. It has to win over the
/// agent's own habits: Claude Code, for one, has a built-in to-do list, and works through a plan without a word to the
/// board unless told the board is watched live and that hooks refuse changes with no task in Doing.
const SECTION: &str = "\
## Project memory: kanbrain

Tasks, to-dos, decisions and notes live in `.brain/`, managed only with `kb`, kanbrain's CLI; never edit its files by
hand. The user follows the board live, and hooks refuse changes made with no task of yours in Doing.
Start of session: `kb context`, unless its output is already above (a session hook adds it).

Every piece of work that changes the repository, or that the user should see (questions and lookups need no task):
1. `add --start TITLE` (or `start ID`) before changing anything; \"todos\" or a plan are tasks, one `add` each. Your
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
dependencies, archive, people); `context` points to the one that applies.";

/// What starts [`SECTION`]'s last paragraph, which the `docs-links` bullet goes before.
const POINTER: &str = "`kb help agents` has the rest";

/// What [`SECTION`] says of Claude Code's own to-do list, and what Codex's text says instead.
const CLAUDE_TODO: &str = "Your\n   built-in to-do list isn't on the board: keep it for steps within the task.";
/// See [`CLAUDE_TODO`]: no tool of Codex's is named, as the text has to hold for whatever to-do list it keeps.
const CODEX_TODO: &str = "A to-do\n   list of your own isn't on the board: keep it for steps within the task.";

/// What the section adds where the brain's settings turn `docs-links` on: a user's preference, not kanbrain's, so it
/// isn't in every repository's section. Its text is the `documentation` topic of `kb help agents`.
const DOCS_LINKS_BULLET: &str = "\
- Always base what you do and write on official documentation: that of the language, library, tool or API, at the
  version this repository pins (its manifest or lockfile), never on memory or posts elsewhere. Whatever you write
  that rests on it (a description, decision, note or comment) links the page it rests on with a markdown link,
  `[serde: field attributes](URL)`, not a bare URL, so the user opens it from the board and checks where it comes
  from. With no official documentation for it, say so.";

/// [`init_steps`], each step as its line.
#[deprecated(since = "0.6.3", note = "use `init_steps`, which says what each line is")]
pub fn init(root: &Path, name: Option<&str>, repo: Option<&str>, central: &Path) -> Result<Vec<String>> {
    super::manage::lines(init_steps(root, name, repo, central))
}

/// Makes `root` a repository of project `name` (else the one its card names, else one named after
/// the folder), named `repo` in it (else as [`projects::repo_name`] picks): creates its `.brain/` and card,
/// registers it in `central` (joining the project's other repositories if it has some), creates the project's
/// shared card if it's new, and writes or refreshes the section in each agent file of `root` (creating
/// `CLAUDE.md` if there's none). Returns what it did, a [`Step`] a line.
///
/// A repository of another project, still there, is moved to `name` as `kb project move` moves it: the links
/// between it and its old project's repositories go, and so does that project's card if it was the last.
pub fn init_steps(root: &Path, name: Option<&str>, repo: Option<&str>, central: &Path) -> Result<Vec<Step>> {
    // Refused before anything is written: its card and agent files go with a brain this version can't read.
    crate::migrate::refuse_too_new(&root.join(PROJECT_DIR))?;
    if let Some(to) = name
        && let Ok(dir) = projects::canonical(&root.join(PROJECT_DIR))
        && projects::load(central)?.iter().any(|r| projects::same_dir(&r.dir, &dir) && r.project != to)
    {
        let mut done = super::manage::move_repo_steps(central, &dir, to)?;
        // Moved already: a name it can't take is said beside the move, not instead of it.
        if let Some(repo) = repo {
            match super::manage::rename_repo_steps(central, &dir, repo) {
                Ok(steps) => done.extend(steps),
                Err(e) => done.push(Step::other(format!("kept the name it has: {e:#}"))),
            }
        }
        return Ok(done);
    }
    join(root, name, repo, central)
}

/// What [`init_steps`] does for a folder that isn't a repository of another project: [`super::manage::move_repo`] runs
/// it once the repository has left its old project.
pub(crate) fn join(root: &Path, name: Option<&str>, repo: Option<&str>, central: &Path) -> Result<Vec<Step>> {
    let mut done: Vec<Step> = Vec::new();
    let dir = root.join(PROJECT_DIR);
    // The registry holds a path a line; one with a line break would read as a second, made-up registration.
    if root.to_string_lossy().contains(['\n', '\r']) {
        bail!("{} has a line break in its path: kanbrain can't register it", root.display());
    }
    // Nor one `projects.md`, a UTF-8 file, can't hold: written lossily, it would name another folder. The canonical
    // one, which is what's written: a link with a Unicode name can lead to a folder without one.
    if fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()).to_str().is_none() {
        bail!(
            "{} has a folder name that isn't valid Unicode, which projects.md can't hold: kanbrain can't register it; \
             rename that folder",
            root.display()
        );
    }
    // Registered, its `.brain/` would be both the central brain and a project's, and taking it out with `--purge`
    // would delete every project's registration and card.
    if projects::same_dir(&dir, central) {
        bail!("{} is the central brain, not a project's: run `kb init` in a project's folder", dir.display());
    }
    if dir.is_dir() {
        done.push(Step::new(StepKind::AlreadyExisted, format!("{} already exists", dir.display())));
    } else {
        Store::at(&dir)?;
        done.push(Step::other(format!("created {}: kanbrain uses it from here and every folder below", dir.display())));
        done.push(Step::other(
            "commit it to share tasks, notes and decisions with the project, or add it to .gitignore",
        ));
    }
    // Registered by its absolute path, so the kanban app finds it from anywhere.
    let dir = projects::canonical(&dir).with_context(|| format!("reading {}", dir.display()))?;
    let folder = root.canonicalize().ok().and_then(|r| Some(r.file_name()?.to_string_lossy().into_owned()));
    let card = projects::read_repo_card(&dir);
    // Re-run without a name, it stays in the project the registry has it in, which a rename while its folder was
    // away left its card behind on.
    let registered = projects::load(central)?.into_iter().find(|r| projects::same_dir(&r.dir, &dir)).map(|r| r.project);
    // A name a version before 0.4.0 registered, which `init --all` renames: said, rather than to pick another.
    if name.is_none()
        && let Some(old) = registered.as_deref()
        && projects::check_name(old).is_err()
    {
        bail!(
            "this repository is registered in project `{old}`, a name kanbrain no longer takes: `kb init --all` \
             renames such projects, keeping their repositories and card"
        );
    }
    let project = match (name, registered, &card, folder) {
        (Some(name), ..) => name.to_string(),
        (None, Some(registered), ..) => registered,
        (None, None, Some(card), _) => card.project.clone(),
        (None, None, None, Some(folder)) => folder,
        (None, None, None, None) => bail!("this folder has no name to give the project: `kb init NAME`"),
    };
    projects::check_name(&project)?;
    let named = projects::repo_name(central, &project, &dir, repo)?;
    // The name goes on the card before registering, which tells repositories apart by it; only when it isn't
    // the folder's, so a card stays as it was for the usual case.
    let folder_name = projects::Repo { project: project.clone(), dir: dir.clone() }.folder();
    let notes = card.as_ref().map_or_default(|card| card.notes.clone());
    let new_card =
        projects::RepoCard { project: project.clone(), repo: (named != folder_name).then_some(named), notes };
    if card.as_ref() != Some(&new_card) {
        projects::write_repo_card(&dir, &new_card)?;
    }
    projects::register(central, &project, &dir)?;
    if projects::ensure_description(central, &project)? {
        done.push(Step::other(format!(
            "created project `{project}`'s card in the central brain: describe the project with `kb project \
             describe` or from the kanban app (or let the agent do it); all its repositories share it"
        )));
    }
    let repos = projects::load(central)?;
    let here =
        repos.iter().find(|r| projects::same_dir(&r.dir, &dir)).map_or_else(|| project.clone(), |r| r.label(&repos));
    let others: Vec<String> = repos
        .iter()
        .filter(|r| r.project == project && !projects::same_dir(&r.dir, &dir))
        .map(projects::Repo::name)
        .collect();
    if others.is_empty() {
        done.push(Step::other(format!(
            "registered as project `{here}`: the kanban app shows it, and `--project {here}` reaches it"
        )));
    } else {
        done.push(Step::other(format!(
            "registered as `{here}`, a repository of project `{project}` with {}: they share its card",
            others.join(", ")
        )));
    }
    // A folder moved or renamed by hand leaves its old place registered: said, since only the user knows if
    // this is it.
    for gone in repos.iter().filter(|r| r.project == project && !r.dir.is_dir()) {
        let name = gone.name();
        // Its name kept for it, this one took another (`repo_name`): once the old place is out, it can take that one
        // back.
        done.push(Step::other(format!(
            "`{project}/{name}`'s folder is gone ({}): if this is it, moved here, take the old place out with \
             `kb --project {project}/{name} deinit`, then `kb project repo {name}` here",
            gone.dir.display()
        )));
    }
    let existing: Vec<&str> = AGENT_FILES.into_iter().filter(|name| root.join(name).is_file()).collect();
    let targets = if existing.is_empty() { vec![DEFAULT_AGENT_FILE] } else { existing };
    done.extend(write_agent_files(root, &targets)?.into_iter().map(|(_, line)| Step::other(line)));
    if !on_path(std::env::var_os("PATH"), "kb") {
        done.push(Step::other(
            "`kb` isn't on your PATH, and agents and the hooks run it: install the command line too \
             (the installer's `--app both`)",
        ));
    }
    Ok(done)
}

/// Renames each project an older version named as none can be now (see [`projects::check_name`]): one starting
/// with `-`, which `--project` reads as an option, `Central` in any case, which reaches the central brain (both
/// before 0.4.0), one with a lone `\r`, a line break to markdown (before 0.5.0), or one with `:` or `/` (a registry
/// edited by hand). Without it, `kb init` in its repositories is refused.
/// Returns what it did, one line each.
fn rename_unreachable_projects(central: &Path) -> Result<Vec<String>> {
    let mut names: Vec<String> = projects::load(central)?.into_iter().map(|r| r.project).collect();
    names.sort_unstable();
    names.dedup();
    let unreachable: Vec<String> = names.iter().filter(|name| projects::check_name(name).is_err()).cloned().collect();
    let mut done = Vec::new();
    for old in unreachable {
        let kept: String = old.chars().map(|c| if matches!(c, ':' | '/' | '\n' | '\r') { '-' } else { c }).collect();
        let base = match kept.trim().trim_start_matches('-').trim() {
            "" => "project",
            base => base,
        };
        // At most `base` is refused (`Central`; its `-project` forms never are) and every other project takes one: of
        // these, one more than there are projects, one is free.
        let new = (0..=names.len())
            .map(|n| match n {
                0 => base.to_string(),
                1 => format!("{base}-project"),
                n => format!("{base}-project-{n}"),
            })
            .find(|name| projects::check_name(name).is_ok() && !names.contains(name))
            .expect("more names than projects");
        // One that fails is said, as `init --all` says each repository it couldn't bring up to date.
        match super::manage::rename_project_steps(central, &old, &new) {
            Ok(steps) => done.extend(steps.into_iter().map(|step| step.line)),
            Err(e) => done.push(format!("couldn't rename project `{old}`: {e:#}")),
        }
        names.push(new);
    }
    Ok(done)
}

/// Makes the list of users (see [`crate::users`]) of each project, and of the central brain, that has none yet, of the
/// names its tasks and comments already use: once, so a user deleted afterwards stays deleted. Read from brains already
/// migrated, and not those a newer kanbrain wrote. Returns a line for each list made.
fn seed_users(central: &Path, repos: &[projects::Repo]) -> Result<Vec<String>> {
    let mut projects: Vec<&str> = repos.iter().map(|r| r.project.as_str()).collect();
    projects.sort_unstable();
    projects.dedup();
    let mut done = Vec::new();
    for project in std::iter::once(projects::CENTRAL).chain(projects) {
        if crate::users::exists(central, project) {
            continue;
        }
        // A project with a repository a newer kanbrain wrote waits: its names can't be read now, and the list is made once.
        if repos.iter().any(|r| r.project == project && r.dir.is_dir() && crate::migrate::too_new(&r.dir)) {
            continue;
        }
        let names = crate::users::names_in_use(central, project);
        if crate::users::seed(central, project, &names)? && !names.is_empty() {
            let what = if project == projects::CENTRAL { "the central brain" } else { project };
            done.push(format!("{what}: listed its users ({})", counted(names.len(), "name", "names")));
        }
    }
    Ok(done)
}

/// What [`init_all`] did for one registered repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoStatus {
    /// Its agent instructions or other files changed: what changed, one line each, as [`init_all`] says them.
    Refreshed(Vec<String>),
    /// Already at this version: nothing changed.
    Current,
    /// None of its agent files has the section (taken out by hand): left as it is.
    NoSection,
    /// Its folder is gone: nothing written.
    Missing,
    /// Its brain was written by a newer kanbrain: left alone until this one is updated.
    TooNew,
    /// Couldn't be brought up to date: why. Whatever was refreshed before it failed is in the lines.
    Failed(String, Vec<String>),
}

/// One registered repository and what [`init_all`] did for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoReport {
    /// Its project.
    pub project: String,
    /// How lines name it: the project, with the repository's name when the project has several.
    pub label: String,
    /// The repository's folder, the one holding its `.brain/`.
    pub path: std::path::PathBuf,
    /// What was done.
    pub status: RepoStatus,
}

/// Everything [`init_all`] did, for [`InitAll::render`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitAll {
    /// What isn't one repository's agent files: data migrated, projects and repositories renamed, lists of users made.
    pub general: Vec<String>,
    /// Each registered repository, in the registry's order.
    pub repos: Vec<RepoReport>,
}

impl InitAll {
    /// The report as printed by `kb init --all`, the installers and `kb update`: what changed in the data and the
    /// registry, and each repository (project, folder, refreshed or up to date, and what changed, one indented line
    /// each). Failures are listed in their repository, and counted in [`InitAll::summary`], the last line printed.
    pub fn render(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.general.is_empty() {
            out.push("Data and registry:".to_string());
            out.extend(self.general.iter().map(|line| format!("  {line}")));
        }
        let projects: std::collections::BTreeSet<&str> = self.repos.iter().map(|r| r.project.as_str()).collect();
        if !self.repos.is_empty() {
            out.push(format!(
                "Projects ({}, {}):",
                counted(projects.len(), "project", "projects"),
                counted(self.repos.len(), "repository", "repositories")
            ));
        }
        for repo in &self.repos {
            let (state, lines): (String, &[String]) = match &repo.status {
                RepoStatus::Refreshed(lines) => ("refreshed".into(), lines),
                RepoStatus::Current => ("up to date".into(), &[]),
                RepoStatus::NoSection => ("left as it is: no agent file has the kanbrain section".into(), &[]),
                RepoStatus::Missing => ("skipped: its folder is gone".into(), &[]),
                RepoStatus::TooNew => ("skipped: written by a newer kanbrain, update kb to read it".into(), &[]),
                RepoStatus::Failed(why, lines) => (format!("FAILED: {why}"), lines),
            };
            out.push(format!("  {}  {}: {state}", repo.label, repo.path.display()));
            out.extend(lines.iter().map(|line| format!("      - {line}")));
        }
        out
    }

    /// The last line: how many repositories were refreshed, were already up to date, were left alone, and failed.
    pub fn summary(&self) -> String {
        let count = |wanted: fn(&RepoStatus) -> bool| self.repos.iter().filter(|r| wanted(&r.status)).count();
        let refreshed = count(|s| matches!(s, RepoStatus::Refreshed(_)));
        let current = count(|s| matches!(s, RepoStatus::Current));
        let failed = count(|s| matches!(s, RepoStatus::Failed(..)));
        let left = self.repos.len() - refreshed - current - failed;
        let mut line = format!(
            "Summary: {} checked: {refreshed} refreshed, {current} up to date, {left} left alone, {failed} failed",
            counted(self.repos.len(), "repository", "repositories")
        );
        if failed > 0 {
            line.push_str("; fix the ones that failed, then run `kb init --all` again");
        }
        line
    }
}

/// Brings every registered repository up to this version: its data format, migrated with the central brain's
/// (see [`crate::migrate`]), and its agent instructions, the section in each of its agent files that has one
/// and Claude Code's hooks where `CLAUDE.md` has it. A repository whose files have no section (taken out by
/// hand) keeps them as they are, and one whose folder is gone, or whose brain a newer kanbrain wrote, is left
/// alone. Returns what changed, one line each, naming the repository; [`init_all_report`] says more.
#[cfg(test)]
pub fn init_all(central: &Path) -> Result<Vec<String>> {
    Ok(run_init_all(central)?.0)
}

/// [`init_all`], with what it did for each repository.
pub fn init_all_report(central: &Path) -> Result<InitAll> {
    Ok(run_init_all(central)?.1)
}

/// [`init_all`]'s lines, and the report [`init_all_report`] gives.
fn run_init_all(central: &Path) -> Result<(Vec<String>, InitAll)> {
    // Migrated first: a brain a newer kanbrain wrote stops it before anything is written.
    let mut notes = std::collections::HashMap::new();
    let mut done = migrate_all(central, &projects::load(central)?, &mut notes)?;
    done.extend(rename_unreachable_projects(central)?);
    let repos = projects::load(central)?;
    done.extend(seed_users(central, &repos)?);
    let mut report = InitAll { general: done.clone(), repos: Vec::new() };
    let mut current = 0;
    for repo in &repos {
        let label = repo.label(&repos);
        let path = repo.dir.parent().map_or_else(|| repo.dir.clone(), Path::to_path_buf);
        let mut status = |status| {
            report.repos.push(RepoReport {
                project: repo.project.clone(),
                label: label.clone(),
                path: path.clone(),
                status,
            });
        };
        if !repo.dir.is_dir() {
            status(RepoStatus::Missing);
            continue;
        }
        // One a newer kanbrain wrote, said by `migrate_all`, gets nothing written: not even its card or agent files.
        if crate::migrate::too_new(&repo.dir) {
            status(RepoStatus::TooNew);
            continue;
        }
        let mut mine = Vec::new();
        let outcome = refresh_repo(central, &repos, repo, &mut mine, &mut current);
        let prefixed = |(own, line): &(bool, String)| if *own { format!("{label}: {line}") } else { line.clone() };
        done.extend(mine.iter().map(prefixed));
        let lines: Vec<String> = mine.into_iter().map(|(_, line)| line).collect();
        let migration = notes.remove(&repo.dir);
        if let Err(e) = &outcome {
            done.push(format!("{label}: not brought up to date: {e:#}; fix it, then run `kb init --all` again"));
        }
        match (outcome, migration) {
            (Err(e), _) => status(RepoStatus::Failed(format!("{e:#}"), lines)),
            (Ok(()), Some(why)) => status(RepoStatus::Failed(why, lines)),
            (Ok(()), None) if !lines.is_empty() => status(RepoStatus::Refreshed(lines)),
            (Ok(()), None) if repo_has_section(&path) => status(RepoStatus::Current),
            (Ok(()), None) => status(RepoStatus::NoSection),
        }
    }
    // "More" only after the ones listed: alone, it reads as if some were left out.
    match (current, done.is_empty()) {
        (0, _) => {}
        (_, true) => done.push(format!(
            "{} already had this version's instructions",
            counted(current, "repository", "repositories")
        )),
        (_, false) => done.push(format!("{current} more already had this version's instructions")),
    }
    Ok((done, report))
}

/// Whether any agent file in `root` has kanbrain's section.
fn repo_has_section(root: &Path) -> bool {
    AGENT_FILES.into_iter().any(|name| fs::read_to_string(root.join(name)).is_ok_and(|text| section(&text).is_some()))
}

/// One repository's share of [`init_all`]: its name and card fixed where an older version left them wrong, then
/// its agent files. What changed is pushed to `lines`, each with whether `init_all` names the repository in it, and
/// `current` counts the ones that already had this version's instructions.
fn refresh_repo(
    central: &Path,
    repos: &[projects::Repo],
    repo: &projects::Repo,
    lines: &mut Vec<(bool, String)>,
    current: &mut usize,
) -> Result<()> {
    // Named after a folder whose name links can't hold (`My App`), by a version before 0.4.0: renamed.
    let name = repo.name();
    if projects::check_repo_name(&name).is_err() {
        // Its siblings' links to it change with it, and one a newer kanbrain wrote can't be.
        let left =
            repos.iter().find(|r| r.project == repo.project && r.dir.is_dir() && crate::migrate::too_new(&r.dir));
        if let Some(left) = left {
            lines.push((
                true,
                format!(
                    "keeps the name `{name}`, which links can't hold, until `kb update`: `{}`'s links to it can't \
                     be rewritten",
                    left.name()
                ),
            ));
        } else {
            let fixed = projects::repo_name(central, &repo.project, &repo.dir, None)?;
            lines.extend(
                super::manage::rename_repo_steps(central, &repo.dir, &fixed)?
                    .into_iter()
                    .map(|step| (false, step.line)),
            );
        }
    }
    // A card left on a project's old name, renamed while this folder was away.
    if let Some(card) = projects::read_repo_card(&repo.dir).filter(|card| card.project != repo.project) {
        let old = card.project.clone();
        projects::write_repo_card(&repo.dir, &projects::RepoCard { project: repo.project.clone(), ..card })?;
        lines.push((true, format!("its card named project `{old}`, now `{}`: fixed", repo.project)));
    }
    let Some(root) = repo.dir.parent() else { return Ok(()) };
    let targets: Vec<&str> = AGENT_FILES
        .into_iter()
        .filter(|name| fs::read_to_string(root.join(name)).is_ok_and(|text| section(&text).is_some()))
        .collect();
    if targets.is_empty() {
        return Ok(());
    }
    let changes: Vec<String> =
        write_agent_files(root, &targets)?.into_iter().filter(|(changed, _)| *changed).map(|(_, line)| line).collect();
    if changes.is_empty() {
        *current += 1;
    }
    lines.extend(changes.into_iter().map(|line| (true, line)));
    Ok(())
}

/// Brings the central brain and every registered repository's to this version's data format (see
/// [`crate::migrate`]), as `kb update` runs it. A repository a newer kanbrain wrote is said and left alone; one
/// that fails (a damaged `format` file, a step that can't write) is said too, rather than keep every other
/// repository from being brought up to date.
fn migrate_all(
    central: &Path,
    repos: &[projects::Repo],
    failed: &mut std::collections::HashMap<std::path::PathBuf, String>,
) -> Result<Vec<String>> {
    let mut done = crate::migrate::migrate(&Store::at(central)?)?;
    for repo in repos.iter().filter(|r| r.dir.is_dir()) {
        match Store::at(&repo.dir).and_then(|store| crate::migrate::migrate(&store)) {
            Ok(lines) => done.extend(lines),
            Err(e) if e.is::<crate::migrate::TooNew>() => {
                done.push(format!("{}: left alone: {e}", repo.label(repos)));
            }
            Err(e) => {
                failed.insert(repo.dir.clone(), format!("{e:#}"));
                done.push(format!(
                    "{}: not brought up to date: {e:#}; fix it, then run `kb init --all` again",
                    repo.label(repos)
                ));
            }
        }
    }
    Ok(done)
}

/// Writes or updates the section in each of `targets`, agent files of `root`, and Claude Code's hooks when
/// `CLAUDE.md` is one of them. Returns what it did, one line each, and whether that changed anything.
fn write_agent_files(root: &Path, targets: &[&str]) -> Result<Vec<(bool, String)>> {
    let mut done = Vec::new();
    // Claude Code's hooks go with its file; agents that read only AGENTS.md have no use for them.
    if targets.contains(&"CLAUDE.md") {
        done.extend(hook_lines(
            root,
            &claude::CLAUDE,
            "Claude Code",
            "Claude Code reads `kb context` when a session starts and after compaction, reminds an agent with every \
             prompt and at the end of its turn to describe the project while it isn't, sends it to `kb` when it \
             would write the brain's files itself, and tells it of your comments on a task it's working on with its \
             next tool",
        ));
    }
    // Codex's go with its `.codex/` folder, which `init --agent codex` creates.
    if root.join(CODEX_DIR).is_dir() {
        done.extend(codex_lines(root));
    }
    // Read from the brain beside the files: one that can't be read leaves the section as every repository's.
    let docs_links = Store::at(root.join(PROJECT_DIR)).and_then(|s| s.load_settings()).is_ok_and(|s| s.docs_links);
    for &name in targets {
        let path = root.join(name);
        // Only a missing file is empty: one it can't read (not UTF-8) would be written over with the section alone.
        let before = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                done.push((false, format!("left {name} as it is: can't read it ({e}); add the section by hand")));
                continue;
            }
        };
        let after = with_section(&before, agent_of(name), docs_links);
        if after == before {
            done.push((false, format!("{name} already tells agents about kanbrain")));
            continue;
        }
        store::write_file(&path, &after)?;
        let what = if before.is_empty() {
            "created"
        } else if section(&before).is_some() {
            "updated"
        } else {
            "added to"
        };
        done.push((true, format!("{what} {name}: the \"Project memory\" section tells agents how to use the brain")));
    }
    Ok(done)
}

/// Adds Codex's hooks to `root`, whether or not it has a `.codex/` folder yet: what `init --agent codex` runs.
/// Returns what it did, one line each, as [`write_agent_files`] does.
pub(crate) fn codex_lines(root: &Path) -> Vec<(bool, String)> {
    let mut done = hook_lines(
        root,
        &claude::CODEX,
        "Codex",
        "Codex reads `kb context` when a session starts, reminds an agent with every prompt to describe the project \
         while it isn't, asks it at the end of its turn to describe the project or comment on the tasks it started, \
         sends it to `kb` when it would patch the brain's files itself, and tells it of your comments on a task it's \
         working on with its next tool",
    );
    // Codex runs a project's hooks only once trusted, a changed one only once trusted again.
    if done.iter().any(|(changed, _)| *changed) {
        done.push((
            true,
            format!(
                "Codex skips {} until you trust its hooks: open `/hooks` in Codex and trust them",
                claude::CODEX_SETTINGS
            ),
        ));
    }
    done
}

/// Adds `target`'s hooks to `root`: one line, whether it changed anything and what it says, for the file written, one
/// for each hook of the user's that looks like kanbrain's, or the reason it couldn't.
fn hook_lines(root: &Path, target: &claude::Target, agent: &str, what: &str) -> Vec<(bool, String)> {
    let mut done = Vec::new();
    match claude::add_to(root, target) {
        Ok((change, edited)) => {
            if change == claude::Change::Written {
                done.push((true, format!("added kanbrain's hooks to {}: {what}", target.settings)));
            } else if edited.is_empty() {
                done.push((false, format!("{} already has kanbrain's hooks", target.settings)));
            }
            done.extend(edited.iter().map(|hook| {
                let todo = format!(
                    "kanbrain added none beside it; if it's kanbrain's, replace it with `{0}` so kanbrain can \
                     update and remove it, and if it isn't, add one running `{0}` for {1} beside it",
                    hook.hook, hook.event
                );
                (false, looks_like_kanbrains(hook, target.settings, &todo))
            }));
        }
        // The section still works without them, so a settings file it can't read doesn't stop init.
        Err(e) => done.push((false, format!("left out the {agent} hooks: {e:#}"))),
    }
    done
}

/// What's said of a hook that looks like kanbrain's but isn't (see [`claude::Edited`]): what it runs, then `todo`,
/// what kanbrain did with it and what's left to the user.
fn looks_like_kanbrains(hook: &claude::Edited, settings: &str, todo: &str) -> String {
    // Its line breaks and other control characters escaped, so that it's said on one line.
    let shown: String = hook
        .command
        .chars()
        .map(|c| if c.is_control() { c.escape_default().to_string() } else { c.to_string() })
        .collect();
    format!(
        "{}: a hook for {} runs `{shown}`, which looks like kanbrain's `{}`: {todo}",
        settings, hook.event, hook.hook
    )
}

/// Whether a program named `name` is in one of the folders of `path`, a `PATH` value.
fn on_path(path: Option<std::ffi::OsString>, name: &str) -> bool {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    path.is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(&file).is_file()))
}

/// Takes the repository whose `.brain/` is `dir` out of the project registry, deleting the project's
/// card if it was its last repository, and takes the section out of each agent file of the repository
/// (deleting a file left empty, which `init` created). `.brain/` is left as it is: whether it goes is
/// [`super::manage::remove_repo`]'s. Returns what it did, one line each.
pub fn deinit(dir: &Path, central: &Path) -> Result<Vec<Step>> {
    let Some(repo) = projects::unregister(central, dir)? else {
        bail!("{} isn't a registered project: there's nothing to deinit", dir.display());
    };
    let mut done: Vec<Step> =
        vec![Step::other(format!("unregistered {}: the kanban app no longer shows it", repo.dir.display()))];
    let others: Vec<String> =
        projects::load(central)?.iter().filter(|r| r.project == repo.project).map(projects::Repo::name).collect();
    if !others.is_empty() {
        let line =
            format!("project `{}` keeps its card for its other repositories: {}", repo.project, others.join(", "));
        done.push(Step::new(StepKind::KeptCard, line));
    } else if projects::remove_description(central, &repo.project)? {
        done.push(Step::other(format!("removed project `{}`'s card from the central brain", repo.project)));
    }
    let Some(root) = repo.dir.parent().filter(|_| repo.dir.is_dir()) else {
        done.push(Step::other(format!("{} is gone, so there was nothing else to undo", repo.dir.display())));
        return Ok(done);
    };
    for (target, agent) in [(&claude::CLAUDE, "Claude Code"), (&claude::CODEX, "Codex")] {
        match claude::remove_from(root, target) {
            Ok((change, edited)) => {
                match change {
                    claude::Change::Unchanged => {}
                    claude::Change::Written => {
                        done.push(Step::other(format!("removed kanbrain's hooks from {}", target.settings)));
                    }
                    claude::Change::Removed => {
                        done.push(Step::other(format!("removed {}: it only held the hooks", target.settings)));
                    }
                }
                let todo = "kanbrain left it in place; if it's kanbrain's, remove it yourself";
                done.extend(edited.iter().map(|hook| Step::other(looks_like_kanbrains(hook, target.settings, todo))));
            }
            Err(e) => done.push(Step::other(format!("left the {agent} hooks in place: {e:#}"))),
        }
    }
    for name in AGENT_FILES {
        let path = root.join(name);
        let Ok(before) = fs::read_to_string(&path) else { continue };
        let after = without_section(&before);
        if after == before {
            continue;
        }
        if after.trim().is_empty() {
            store::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
            done.push(Step::other(format!("removed {name}: it only held the \"Project memory\" section")));
        } else {
            store::write_file(&path, &after)?;
            done.push(Step::other(format!("removed the \"Project memory\" section from {name}")));
        }
    }
    Ok(done)
}

/// Where the section is in `text`, with the line break after its end marker. It's the last start
/// marker before the first end marker, so a stray unclosed start marker above it is never taken for
/// the start and the text after it is kept.
fn section(text: &str) -> Option<(usize, usize)> {
    locate(text).map(|(start, end, _)| (start, end))
}

/// [`section`], and the version its start marker carries, if it does.
fn locate(text: &str) -> Option<(usize, usize, Option<&str>)> {
    let end = text.find(END)? + END.len();
    let (start, version) =
        text[..end].rmatch_indices(START_PREFIX).find_map(|(at, _)| Some((at, parse_start(&text[at..])?.1)))?;
    // `\n\r\n` is what an older kanbrain left in a CRLF file: its section ended with `\n`, and the `\r\n`
    // after the end marker it found there stayed, so both go, or the blank line they make would stay for good.
    let eol = ["\n\r\n", "\r\n", "\n"].into_iter().find(|eol| text[end..].starts_with(eol)).unwrap_or("");
    Some((start, end + eol.len(), version))
}

/// The line break `text` uses, `\r\n` or `\n`, for the section and the blank lines around it: git's
/// `core.autocrlf` checks agent files out with CRLF on Windows, and a section written with LF into one
/// would never equal what's there, so every `init` would rewrite it. It's the first line break of the
/// user's text, before the section, else after it, as editors go by the first: a file with both is one
/// an older kanbrain wrote its section with LF into, and the section's own breaks are kanbrain's. A
/// file with no other text goes by its last break, which that older section left as the CRLF it found.
fn line_break(text: &str) -> &'static str {
    let outside = match section(text) {
        Some((start, end)) => [&text[..start], &text[end..]].into_iter().find(|part| part.contains('\n')),
        None => Some(text),
    };
    match outside.and_then(|part| part.find('\n').map(|at| &part[..at])) {
        Some(line) if line.ends_with('\r') => "\r\n",
        None if text.ends_with("\r\n") => "\r\n",
        Some(_) | None => "\n",
    }
}

/// The section `agent` reads: [`SECTION`] for Claude Code, which has a built-in to-do list, and the same without what
/// only it has for Codex. With the `docs-links` bullet, ending the limits, where `docs_links` says the brain's settings
/// turn it on.
pub(super) fn section_text(agent: Agent, docs_links: bool) -> String {
    let text = match agent {
        Agent::Claude => SECTION.to_string(),
        Agent::Codex => SECTION.replace(CLAUDE_TODO, CODEX_TODO),
    };
    if docs_links { text.replacen(POINTER, &format!("{DOCS_LINKS_BULLET}\n\n{POINTER}"), 1) } else { text }
}

/// The agent that reads `file`, one of [`AGENT_FILES`]: Codex reads `AGENTS.md`, and Claude Code `CLAUDE.md`.
fn agent_of(file: &str) -> Agent {
    if file == "AGENTS.md" { Agent::Codex } else { Agent::Claude }
}

/// The marker the running `kb` starts a section with: `<!-- kanbrain:start v0.9.5 -->`.
fn start_marker() -> String {
    format!("{START_PREFIX} v{VERSION}{MARKER_END}")
}

/// The start marker at the beginning of `text`: its length and its version, none for one from before 0.9.5. Any
/// version is read, so a section a newer or older `kb` wrote is replaced as the running one's.
fn parse_start(text: &str) -> Option<(usize, Option<&str>)> {
    let rest = text.strip_prefix(START_PREFIX)?;
    if rest.starts_with(MARKER_END) {
        return Some((START_PREFIX.len() + MARKER_END.len(), None));
    }
    let versioned = rest.strip_prefix(" v")?;
    let version = &versioned[..versioned.find(MARKER_END)?];
    let valid =
        !version.is_empty() && version.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'));
    valid.then(|| (START_PREFIX.len() + 2 + version.len() + MARKER_END.len(), Some(version)))
}

/// Whether the section's version, `found`, is older than the running `kb`'s: a section with none is. A version either
/// side can't read as `X.Y.Z` is older when it differs.
fn is_older(found: Option<&str>) -> bool {
    fn numbers(version: &str) -> Option<Vec<u64>> {
        version.split(['-', '+']).next()?.split('.').map(|part| part.parse().ok()).collect()
    }
    match found {
        None => true,
        Some(found) => match (numbers(found), numbers(VERSION)) {
            (Some(found), Some(running)) => found < running,
            _ => found != VERSION,
        },
    }
}

/// What `kb context` adds, one line, for each of the project's agent files whose section is older than the running
/// `kb` (or has no version): the repository whose `.brain/` is `dir`, the files in its folder. Nothing for a file with
/// no section, or one that's current.
pub(super) fn outdated_instructions(dir: &Path) -> Vec<String> {
    let Some(root) = dir.parent() else { return Vec::new() };
    AGENT_FILES
        .into_iter()
        .filter_map(|name| {
            let text = fs::read_to_string(root.join(name)).ok()?;
            let (.., version) = locate(&text)?;
            let from = version.map_or_else(|| "a version without a number".to_string(), ToString::to_string);
            is_older(version)
                .then(|| format!("Your instructions in {name} are from {from} (kb is {VERSION}): run `kb update`."))
        })
        .collect()
}

/// `text` with the section between the markers: replaced where it already is, else appended after
/// a blank line. Written with `text`'s line breaks, for `agent`. `docs_links`: the brain turns that setting on.
fn with_section(text: &str, agent: Agent, docs_links: bool) -> String {
    let eol = line_break(text);
    let block = format!("{}\n{}\n{END}\n", start_marker(), section_text(agent, docs_links)).replace('\n', eol);
    if let Some((start, end)) = section(text) {
        return format!("{}{block}{}", &text[..start], &text[end..]);
    }
    // A byte order mark alone is an empty file to the user (`trim` keeps it: it isn't whitespace).
    match text.trim_end() {
        kept @ ("" | BOM) => format!("{kept}{block}"),
        kept => format!("{kept}{eol}{eol}{block}"),
    }
}

/// `text` without the section, and without the blank line `with_section` put before it. Empty, for the
/// file to be removed, when nothing but a byte order mark is left.
fn without_section(text: &str) -> String {
    let Some((start, end)) = section(text) else { return text.to_string() };
    let eol = line_break(text);
    let before = text[..start].trim_end();
    let after = text[end..].trim_start_matches(['\r', '\n']);
    match (before, after) {
        ("" | BOM, "") => String::new(),
        ("" | BOM, after) => format!("{before}{after}"),
        (before, "") => format!("{before}{eol}"),
        (before, after) => format!("{before}{eol}{eol}{after}"),
    }
}

#[cfg(test)]
#[path = "../../tests/cli/init.rs"]
mod tests;
