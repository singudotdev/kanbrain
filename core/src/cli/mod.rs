//! The command line: which command to run, with its options.
//!
//! - [`entries`]: commands that read or change entries by id, for agents and scripts.
//! - [`mod@init`]: a project's `.brain/`, and the section telling its agents about it; `deinit` undoes it.
//! - [`claude`]: the Claude Code hooks `init` adds, and Codex's: the context at each session start, and [`hook`]'s
//!   checks.
//! - [`hook`]: `kb hook prompt|stop|edit|tool`, which hold an agent to describing an undescribed project first, to
//!   commenting on the tasks it started, and to `kb` for the brain's files, and tell it of the user's comments.
//! - [`completions`]: `kb completions SHELL`, tab completion, and the ids, projects and tags it offers.
//! - [`update`]: `kb update` and the app's, the latest release over this one, through the installer, once no
//!   agent is working.
//!
//! What the command line parses to ([`Command`], [`EntryCommand`], their variants and parts) is `#[non_exhaustive]`,
//! so a new command, or a new option of one, isn't a breaking change of this crate's API.

mod agents_help;
mod claude;
mod completions;
mod entries;
mod hook;
mod init;
mod manage;
mod session;
mod shell;
pub mod update;
pub mod user;
pub mod user_level;

pub use entries::{
    AddArgs, ArchiveRule, AttachArgs, EntryArgs, EntryCommand, LimitRule, ProjectChange, ProjectPart, TagChange, Text,
};
#[expect(deprecated, reason = "kept for code built on kanbrain-core: the `_steps` functions replace them")]
pub use init::init;
pub use init::init_steps;
pub use manage::{
    Step, StepKind, move_repo_steps, remove_project_steps, remove_repo_steps, rename_project_steps, rename_repo_steps,
};
#[expect(deprecated, reason = "kept for code built on kanbrain-core: the `_steps` functions replace them")]
pub use manage::{move_repo, remove_project, remove_repo, rename_project, rename_repo};

use crate::api::json::Summary;
use crate::brain::{Brain, Group, ReportView};
use crate::model::{Author, Kind, Status, Task, fmt_clock, infallible, now, parse_tags};
use crate::period::{Period, Unit};
use crate::store::{self, SkipReason, Skipped, Store};
use crate::{export, platform, projects};
use anyhow::{Context, Result, anyhow, bail};
use jiff::Timestamp;
use std::fmt::Write;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};

/// The binary running the command line, named in the usage text and `--version`.
#[derive(Debug, Clone, Copy)]
pub struct Program {
    /// The command's name.
    pub name: &'static str,
}

impl Program {
    /// Parses the arguments after the program name and runs the command.
    /// A command-line error comes with the usage of the command it's about.
    pub fn main(self, args: impl IntoIterator<Item = String>) -> Result<()> {
        let (project, args) = take_project(args.into_iter().collect()).map_err(|e| self.misused(&e, None))?;
        let name = args.first().cloned();
        // `kb add --help` and `kb help add`: that command's usage, as an error after it would show.
        // Right after the command, or `project`'s subcommand, only: in a comment's words (`kb comment 2 pass -h to
        // it`), it's text.
        let help = |flag: &String| flag == "--help" || flag == "-h";
        // `kb help agents [TOPIC]`: the rules an agent reads when the work needs them.
        if let [word, agents, topic @ ..] = args.as_slice()
            && word == "help"
            && agents == "agents"
            && topic.len() <= 1
        {
            print!("{}", agents_help::help(topic.first().map(String::as_str))?);
            return Ok(());
        }
        let asked = match args.as_slice() {
            [word, command] if word == "help" => Some(command.as_str()),
            [command, flag, ..] if help(flag) => Some(command.as_str()),
            [command, _, flag, ..] if command == "project" && help(flag) => Some(command.as_str()),
            _ => None,
        };
        if let Some(command) = asked {
            let lines = self.usage_of(command);
            if lines.is_empty() {
                bail!("unknown command `{command}`\n\n`{} --help` lists every command", self.name);
            }
            println!("usage:\n{}", lines.join("\n"));
            return Ok(());
        }
        let command = Command::parse(args).map_err(|e| self.misused(&e, name.as_deref()))?;
        command.run(self, project.as_deref())
    }

    /// `error`, then the usage lines of `command` (when it's one), and where the rest is: the whole usage would bury
    /// the one line that matters.
    fn misused(self, error: &anyhow::Error, command: Option<&str>) -> anyhow::Error {
        let lines = command.map_or_default(|c| self.usage_of(c));
        let help = format!("`{} --help` lists every command", self.name);
        if lines.is_empty() {
            anyhow!("{error:#}\n\n{help}")
        } else {
            anyhow!("{error:#}\n\nusage:\n{}\n\n{help}", lines.join("\n"))
        }
    }

    /// The usage lines of `command`, from the whole usage; none for what isn't one.
    fn usage_of(self, command: &str) -> Vec<String> {
        let usage = usage(self);
        let header = format!("  {} ", self.name);
        let mut lines = Vec::new();
        let (mut inside, mut bare) = (false, false);
        for line in usage.lines() {
            if let Some(rest) = line.strip_prefix(&header) {
                let names = rest.split_whitespace().next().unwrap_or_default();
                // `accept` shares the description under `reject`'s line: a matched line with none yet, on it or
                // under it, takes the next.
                inside = names.split('|').any(|n| n == command) || bare;
                bare = inside && !bare && !rest.contains("   ");
            } else if !(inside && line.starts_with("   ")) {
                inside = false;
            } else {
                bare = false;
            }
            if inside {
                lines.push(line.to_string());
            }
        }
        lines
    }
}

/// Takes `--project NAME` out of the arguments, wherever it is before a `--` (see [`options`]): it picks the brain for
/// any command.
fn take_project(mut args: Vec<String>) -> Result<(Option<String>, Vec<String>)> {
    let Some(at) = options(&args).iter().position(|a| a == "--project") else { return Ok((None, args)) };
    if at + 1 >= args.len() {
        bail!("--project needs a project name (or `{}`)", projects::CENTRAL);
    }
    let name = args.remove(at + 1);
    args.remove(at);
    Ok((Some(name), args))
}

/// The arguments that may be options: those before a `--`, after which every word is text (`kb comment 3 -- use
/// --json`), as most command lines have it.
pub(crate) fn options(args: &[String]) -> &[String] {
    args.iter().position(|a| a == "--").map_or(args, |at| &args[..at])
}

/// Printed by `--help` and after a command-line error. The status, period and group names come
/// from `Status`, `Unit` and `Group`, so they're only written there.
pub fn usage(program: Program) -> String {
    let name = program.name;
    let pad = " ".repeat(name.len());
    format!(
        "{name} — project memory for you and your coding agents: tasks, notes and decisions in markdown files

usage:
  {name} list [{statuses}|all] [notes] [decisions] [--tag TAG] [--assigned NAME] [--archived] [--json]
  {pad}           print tasks as markdown, one section per status, then notes and decisions
  {pad}           (default: {default}; several can be given; notes or decisions alone
  {pad}           list only those; only entries tagged TAG or assigned to NAME; done tasks that are
  {pad}           archived are left out unless --archived)
  {name} init [NAME] [--repo REPO] [--agent codex]
  {pad}           make this folder a project: its own .brain/, registered as NAME (default: the
  {pad}           folder's name) with a card for the application, and a section telling its agents
  {pad}           about it in CLAUDE.md / AGENTS.md (run again to update them); in a project with
  {pad}           several, the repository is named REPO (default: the folder's, made unique);
  {pad}           with a .codex/ folder, or --agent codex, Codex's hooks too (.codex/hooks.json)
  {name} init --user
  {pad}           opt in to kanbrain for every repository: a few lines in the user-level CLAUDE.md
  {pad}           (~/.claude, or $CLAUDE_CONFIG_DIR) and AGENTS.md (~/.codex, or $CODEX_HOME) saying to
  {pad}           follow the project's section where there is a .brain/, and the workflow hooks, which
  {pad}           do nothing elsewhere; not by agents; `init NAME` and `update` offer it once at a
  {pad}           terminal, and `init --all` keeps it current once set up
  {name} init --all
  {pad}           bring every registered project up to this version: migrate its data (after a
  {pad}           backup), rename the projects and repositories older versions named as none can
  {pad}           be now, and update the agents' section and hooks (the installer and update run it)
  {name} deinit [--purge]
  {pad}           stop this folder (or --project NAME) being a project: unregister it, remove its
  {pad}           section from CLAUDE.md / AGENTS.md, the other repositories' links to it and, with
  {pad}           its last repository, the project's card; its .brain/ is kept unless --purge
  {name} deinit --user
  {pad}           take out what `init --user` wrote, and only that
  {name} hook prompt|stop|edit|tool [--codex]
  {pad}           what the Claude Code hooks `init` adds run (with --codex, Codex's): they hold an
  {pad}           agent to describing an undescribed project first, to commenting on the tasks it
  {pad}           started, and to `kb` for the brain's files, and tell it of your comments on its
  {pad}           task with its next tool (they read the hook's JSON on stdin)
  {name} status    print the running tasks, in whichever project, and how many wait for an answer
  {pad}           (for status bars)
  {name} report [{units}] [--group {groups}] [--tag TAG] [--save]
  {pad}           print the current period's tracked time as markdown
  {pad}           (default: {unit}, grouped by {group}); --save also writes it to reports/
{entries}
  {name} help agents [TOPIC]
  {pad}           the rules for coding agents that apply now and then (workflow, subagents, notes, decisions, tags,
  {pad}           documentation, project, waiting, dependencies, archive, attachments, people); no topic lists them
  {name} path      print the data directory in use (a project's .brain/ inside it)
  {name} profile [NAME]
  {pad}           print the kanban app's profile (who it writes comments as), or set it to NAME, new or an
  {pad}           existing person's (a person at a terminal, who types NAME to confirm); an open app picks
  {pad}           it up
  {name} user [add NAME|rename OLD NEW|delete NAME]
  {pad}           list the project's users, or add one (--project NAME for another project's);
  {pad}           rename and delete are for a person at a terminal,
  {pad}           who types the name to confirm (never an agent). Deleting only takes the name off the
  {pad}           list; renaming rewrites every task, comment and activity that names it
  {name} update    install the latest release over this one (and the other app, if it's beside it),
  {pad}           then bring every project up to it (init --all); at a terminal, once, asks
  {pad}           whether to set up kanbrain at user level (see init --user). Says each app's version
  {pad}           (from, to), each project and repository (refreshed, up to date, failed and why), the
  {pad}           user-level setup, a summary line and the link to what changed in the new version
  {name} completions bash|zsh|fish|powershell
  {pad}           print a tab completion script for the shell (commands, ids, projects, tags, people)
  {name} --version print the version

--project NAME, anywhere on the line, runs a command on a registered project's brain (or `central`).
--json prints JSON instead, for list, add, show, search, start|park|done|todo, comment, ask, propose, accept,
reject, review, retire, describe, rename, tag, assign, unassign, link, block, unblock, archive and unarchive.
-- ends a text's options: every word after it is the text (`{name} comment 3 -- use --json`).
Data lives in the nearest .brain/ folder here or above (see init); else in the central brain:
$KANBRAIN_DIR, else the platform data dir (e.g. ~/.local/share/kanbrain).
The kanban board, `kanbrain` without arguments, shows the same data.

kanbrain by singudotdev (https://github.com/singudotdev/kanbrain). AGPL-3.0-only with the additional terms in
NOTICE; no warranty.",
        statuses = Status::names("|"),
        default = DEFAULT_LIST.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
        units = Unit::names("|"),
        groups = Group::names("|"),
        unit = DEFAULT_REPORT_UNIT.as_str(),
        group = Group::default().as_str(),
        entries = entries::USAGE
            .lines()
            .map(|line| {
                // Commands start at the margin and get the program's name; descriptions under them are
                // indented further and get blanks instead, so they stay aligned.
                let rest = line.strip_prefix("  ").unwrap_or(line);
                format!("  {} {rest}", if rest.starts_with(' ') { &pad } else { name })
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// What `kb list` shows unless statuses are given: everything that isn't done.
const DEFAULT_LIST: &[Status] = &[Status::Doing, Status::Todo, Status::Parked];

/// The period `kb report` shows unless another one is given.
const DEFAULT_REPORT_UNIT: Unit = Unit::Week;

/// What to do, as chosen on the command line.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Command {
    /// `list`: print tasks as markdown.
    #[non_exhaustive]
    List(ListArgs),
    /// `init [NAME] [--repo REPO] [--agent codex]`: make the current directory a project, named `NAME` or after the
    /// folder, and the repository `REPO` in it; the last field is whether Codex's hooks are asked for.
    #[non_exhaustive]
    Init(Option<String>, Option<String>, bool),
    /// `init --user`: kanbrain at the user's level (see [`user_level`]).
    #[non_exhaustive]
    InitUser,
    /// `deinit --user`: take out what `init --user` wrote.
    #[non_exhaustive]
    DeinitUser,
    /// `init --all`: bring every registered brain up to this version: its data migrated (after a backup), the
    /// projects and repositories older versions named as none can be now renamed, each repository's card fixed,
    /// then its agent instructions updated.
    #[non_exhaustive]
    InitAll,
    /// `deinit [--purge]`: undo `init` for the current directory's project, or the one `--project` names;
    /// `true` also deletes its `.brain/`.
    #[non_exhaustive]
    Deinit(bool),
    /// `hook prompt|stop|edit|tool [--codex]`: what Claude Code's, or Codex's, hooks run (see [`hook`]).
    #[non_exhaustive]
    Hook(hook::HookEvent, hook::Agent),
    /// `status`: print the running tasks for status bars.
    #[non_exhaustive]
    Status,
    /// `report`: print a time report as markdown.
    #[non_exhaustive]
    Report(ReportArgs),
    /// `add`, `show`, `search`, `start`, `comment`, …: entries by id, for agents and scripts.
    #[non_exhaustive]
    Entries(EntryArgs),
    /// `path`: print the data folder.
    #[non_exhaustive]
    Path,
    /// `update`: install the latest release.
    #[non_exhaustive]
    Update,
    /// `profile [NAME]`: print the app's profile, or set it (see [`crate::profile`]).
    #[non_exhaustive]
    Profile(Option<String>),
    /// `user [add NAME|rename OLD NEW|delete NAME]`: the project's users (see [`user`]).
    #[non_exhaustive]
    User(user::UserCommand),
    /// `completions SHELL`: print a tab completion script.
    #[non_exhaustive]
    Completions(completions::Shell),
    /// `complete ids|projects|tags …`: what the completion scripts offer, one per line. The words after
    /// it are the command line being completed, ignored but for its `--project`.
    #[non_exhaustive]
    Complete(completions::Candidates),
    /// `--version` / `-V`.
    #[non_exhaustive]
    Version,
    /// `--help` / `-h`.
    #[non_exhaustive]
    Help,
}

/// Options of `kb list`.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ListArgs {
    /// Task statuses to show, in list order.
    pub statuses: Vec<Status>,
    /// Notes and/or decisions to show after the tasks, in that order.
    pub kinds: Vec<Kind>,
    /// Only entries with this tag.
    pub tag: Option<String>,
    /// Only entries assigned to this person.
    pub assigned: Option<String>,
    /// `--archived`: also list the done tasks that are archived, which are left out otherwise.
    pub archived: bool,
    /// Print a JSON array instead of markdown.
    pub json: bool,
}

/// Options of `kb report`.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReportArgs {
    /// Period length; the current one is reported.
    pub unit: Unit,
    /// Rows per task or per tag.
    pub group: Group,
    /// Only count tasks with this tag.
    pub tag: Option<String>,
    /// Also write the report to `reports/`.
    pub save: bool,
}

impl Command {
    /// Parses the arguments after the program name.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self> {
        let mut args = args.into_iter();
        let command = match args.next().as_deref() {
            Some("list") => Command::List(ListArgs::parse(args.by_ref())?),
            Some("init") => {
                let words: Vec<String> = args.by_ref().collect();
                match words.as_slice() {
                    [all] if all == "--all" => Command::InitAll,
                    [user] if user == "--user" => Command::InitUser,
                    _ => init_args(words)?,
                }
            }
            Some("deinit") => Command::Deinit(match args.next() {
                None => false,
                Some(purge) if purge == "--purge" => true,
                Some(user) if user == "--user" => {
                    if let Some(other) = args.next() {
                        bail!("unexpected argument `{other}`");
                    }
                    return Ok(Command::DeinitUser);
                }
                Some(other) => bail!("unexpected argument `{other}`"),
            }),
            Some("hook") => {
                let name =
                    args.next().with_context(|| format!("hook needs one of {}", hook::HookEvent::names(", ")))?;
                let event = hook::HookEvent::parse(&name)
                    .with_context(|| format!("unknown hook `{name}`: {}", hook::HookEvent::names(", ")))?;
                // Codex's hooks say so, for its input and output differ from Claude Code's.
                let agent = match args.next().as_deref() {
                    None => hook::Agent::Claude,
                    Some("--codex") => hook::Agent::Codex,
                    Some(other) => bail!("unexpected argument `{other}`"),
                };
                Command::Hook(event, agent)
            }
            Some("status") => Command::Status,
            Some("report") => Command::Report(ReportArgs::parse(args.by_ref())?),
            Some("path") => Command::Path,
            Some("update") => Command::Update,
            Some("profile") => Command::Profile(args.next()),
            Some("user") => Command::User(user::UserCommand::parse(args.by_ref().collect())?),
            Some("completions") => {
                let name = args
                    .next()
                    .with_context(|| format!("completions needs one of {}", completions::Shell::names(", ")))?;
                Command::Completions(
                    completions::Shell::parse(&name)
                        .with_context(|| format!("unknown shell `{name}`: {}", completions::Shell::names(", ")))?,
                )
            }
            Some("complete") => {
                let name = args
                    .next()
                    .with_context(|| format!("complete needs one of {}", completions::Candidates::names(", ")))?;
                let what = completions::Candidates::parse(&name).with_context(|| {
                    format!("unknown candidates `{name}`: {}", completions::Candidates::names(", "))
                })?;
                args.by_ref().for_each(drop);
                Command::Complete(what)
            }
            Some("-V" | "--version") => Command::Version,
            None | Some("-h" | "--help" | "help") => Command::Help,
            Some(other) => match EntryArgs::parse(other, args.by_ref())? {
                Some(entries) => Command::Entries(entries),
                None => bail!("unknown command `{other}`"),
            },
        };
        if let Some(extra) = args.next() {
            bail!("unexpected argument `{extra}`");
        }
        Ok(command)
    }

    /// Runs the command on the brain of `project` (by name), else the one found from here.
    /// Everything except `--version` and `--help` refuses to run as root.
    pub fn run(self, program: Program, project: Option<&str>) -> Result<()> {
        match self {
            Command::Version => {
                println!("{} {}", program.name, env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Command::Help => {
                println!("{}", usage(program));
                return Ok(());
            }
            Command::Completions(shell) => {
                print!("{}", completions::script(shell, program.name));
                return Ok(());
            }
            Command::Profile(name) => {
                platform::ensure_not_root()?;
                return run_profile(name.as_deref(), &mut user::Terminal);
            }
            Command::Update => {
                platform::ensure_not_root()?;
                // Before the offer: an agent's task in Doing refuses the update, and so never reaches the question.
                update::check_no_agent_working(&projects::central_dir()?)?;
                offer_user_level();
                return update::update_program(&projects::central_dir()?, program);
            }
            Command::Init(name, repo, codex) => return run_init(name.as_deref(), repo.as_deref(), codex, project),
            Command::InitAll => {
                platform::ensure_not_root()?;
                let report = init::init_all_report(&projects::central_dir()?)?;
                report.render().iter().for_each(|line| println!("{line}"));
                refresh_user_level()?;
                println!("{}", report.summary());
                return Ok(());
            }
            Command::InitUser | Command::DeinitUser => return run_user_level(self == Command::InitUser, project),
            Command::Hook(event, agent) => return run_hook(agent, event),
            Command::Deinit(purge) => {
                platform::ensure_not_root()?;
                let central = projects::central_dir()?;
                let dir = deinit_dir(&central, project)?;
                manage::remove_repo_steps(&central, &dir, purge)?.iter().for_each(|step| println!("{step}"));
                return Ok(());
            }
            _ => platform::ensure_not_root()?,
        }
        let store = Store::open_named(project)?;
        let central = self.check_copy(store.dir())?;
        match self {
            Command::List(args) => {
                // Opened as the entry commands open it, repairs and all, so the ids it lists are the ones they take:
                // a sync conflict copy listed under its original's id would be ambiguous.
                let _lock = store.lock()?;
                let (brain, skipped) = Brain::open_in_skipping(store, &central)?;
                say_skipped(&skipped);
                let tasks = &brain.tasks;
                let (after, now) = (brain.archive_after, now());
                let archived = |t: &Task| t.is_archived(after, now);
                if args.json {
                    println!("{}", list_json(tasks, &args, archived)?);
                } else {
                    match list_markdown(tasks, &args, archived) {
                        // As `search` says it, rather than nothing a reader could take for a failure.
                        empty if empty.is_empty() => println!("nothing to list"),
                        listed => print!("{listed}"),
                    }
                }
                Ok(())
            }
            Command::Status => {
                println!("{}", status_line(&central, now())?);
                Ok(())
            }
            Command::Entries(args) => run_entries(store, &central, args),
            Command::User(command) => run_user(&command, store.dir(), &central),
            Command::Report(args) => print_report(store, &args),
            Command::Path => {
                println!("{}", store.dir().display());
                Ok(())
            }
            Command::Complete(what) => {
                completions::candidates(what, store, &central)?.iter().for_each(|line| println!("{line}"));
                Ok(())
            }
            // Handled above, before touching the data folder.
            Command::Version
            | Command::Help
            | Command::Completions(_)
            | Command::Update
            | Command::Profile(_)
            | Command::Init(..)
            | Command::InitAll
            | Command::InitUser
            | Command::DeinitUser
            | Command::Deinit(_)
            | Command::Hook(..) => Ok(()),
        }
    }
}

impl Command {
    /// Whether the command changes the brain it runs on.
    fn writes(&self) -> bool {
        match self {
            Self::List(_) | Self::Status | Self::Path | Self::Complete(_) => false,
            Self::Report(args) => args.save,
            Self::User(command) => command.writes(),
            Self::Entries(args) => args.command.writes(),
            _ => true,
        }
    }

    /// Refuses a command that writes to an unregistered copy of a brain, and says so of one that reads (see
    /// [`copy_note`]); `context` is what a session start adds to the agent's, so its note goes where it reads it.
    /// Returns the central brain's folder, which it looks in.
    fn check_copy(&self, dir: &Path) -> Result<PathBuf> {
        let central = projects::central_dir()?;
        match copy_note(dir, &central, self.writes())? {
            Some(note) if self.is_context() => println!("{note}"),
            Some(note) => eprintln!("{note}"),
            None => {}
        }
        Ok(central)
    }

    /// Whether it is `context`.
    fn is_context(&self) -> bool {
        matches!(self, Self::Entries(args) if args.command == EntryCommand::Context)
    }
}

/// Runs `kb user …` on the brain in `dir`, as the person or agent at this terminal.
fn run_user(command: &user::UserCommand, dir: &Path, central: &Path) -> Result<()> {
    let project = user::project_of(dir, central)?;
    let folder = crate::profile::app_folder();
    println!("{}", user::run(command, central, &project, folder.as_deref(), &mut user::Terminal)?);
    Ok(())
}

/// Runs `kb profile [NAME]`: prints the app's profile, or, with a name, sets it as the person at `console` confirms.
fn run_profile(name: Option<&str>, console: &mut dyn user::Console) -> Result<()> {
    let Some(name) = name else { return crate::profile::run(None) };
    let folder = crate::profile::app_folder().context("no state folder to keep the profile in")?;
    println!("{}", user::set_profile(&folder, name, console)?);
    Ok(())
}

/// Runs `kb init --user` (`init`) or `kb deinit --user`: kanbrain at the user's level, in the agents' own folders.
fn run_user_level(init: bool, project: Option<&str>) -> Result<()> {
    platform::ensure_not_root()?;
    refuse_agent(init, author(|name| std::env::var_os(name))?)?;
    if project.is_some() {
        bail!("--user is not for one project: leave out --project");
    }
    let homes = user_level::Homes::from_env()?;
    let lines = if init {
        user_level::init(&homes)?
    } else {
        user_level::remove(&homes, crate::profile::app_folder().as_deref())?
    };
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

/// Refuses `kb init --user` (`init`) or `kb deinit --user` to an agent: they change how every agent on this account is
/// set up, which the user decides. The user running them inside an agent's terminal sets `KANBRAIN_AUTHOR=human`.
fn refuse_agent(init: bool, who: Author) -> Result<()> {
    if who == Author::Agent {
        let command = if init { "init" } else { "deinit" };
        bail!(
            "`kb {command} --user` is for the user to run, never an agent: ask the user to run it themselves (from a \
             terminal an agent's variables mark, with `KANBRAIN_AUTHOR=human kb {command} --user`)"
        );
    }
    Ok(())
}

/// Runs `kb init [NAME]` here, then offers the user-level setup.
fn run_init(name: Option<&str>, repo: Option<&str>, codex: bool, project: Option<&str>) -> Result<()> {
    platform::ensure_not_root()?;
    if project.is_some() {
        bail!("init works on the current directory; leave out --project");
    }
    let root = std::env::current_dir().context("reading the current directory")?;
    let mut steps = init::init_steps(&root, name, repo, &projects::central_dir()?)?;
    if codex {
        steps.extend(init::codex_lines(&root).into_iter().map(|(_, line)| manage::Step::other(line)));
    }
    for line in &steps {
        println!("{line}");
    }
    offer_user_level();
    Ok(())
}

/// Where `kb init --user` was run (or accepted), brings it up to this version as `kb init --all` does for each
/// project's section, and prints what changed; a machine with no home folder, or without it set up, has nothing to do.
fn refresh_user_level() -> Result<()> {
    if let Ok(homes) = user_level::Homes::from_env() {
        let folder = crate::profile::app_folder();
        user_level::refresh_report(&homes, folder.as_deref())?.iter().for_each(|line| println!("{line}"));
    }
    Ok(())
}

/// The offer of the user-level setup that `kb init` and `kb update` make (see [`user_level::offer`]): only to a person
/// at a terminal, on stdin and stdout, and never to an agent. A failure is said, not raised: the command it comes with
/// has done its work.
fn offer_user_level() {
    let person = author(|name| std::env::var_os(name)).is_ok_and(|who| who == Author::Human);
    let mut console = user::Terminal;
    let interactive = user_level::interactive(&console, std::io::stdout().is_terminal(), person);
    let offered = user_level::Homes::from_env().and_then(|homes| {
        user_level::offer(&homes, crate::profile::app_folder().as_deref(), &mut console, interactive)
    });
    match offered {
        Ok(user_level::Offered::Accepted(lines)) => lines.iter().for_each(|line| println!("{line}")),
        Ok(user_level::Offered::Declined) => println!("ok, not set up: `kb init --user` does it any time"),
        Ok(user_level::Offered::Skipped) => {}
        Err(e) => eprintln!("kb: user-level setup: {e:#}"),
    }
}

/// Runs `kb hook EVENT`: answers the agent's hook call on stdout.
fn run_hook(agent: hook::Agent, event: hook::HookEvent) -> Result<()> {
    // Claude Code sends the event as JSON on stdin; typed at a terminal, there's none to wait for.
    let mut input = String::new();
    if !std::io::stdin().is_terminal() {
        std::io::stdin().read_to_string(&mut input).context("reading the hook's input")?;
    }
    let here = std::env::current_dir().context("reading the current directory")?;
    if let Some(out) = hook::respond_to(agent, event, &input, &projects::central_dir()?, &here) {
        println!("{out}");
    }
    Ok(())
}

/// What to say of the brain in `dir` when it is an unregistered copy of another (see [`projects::unregistered_copy`]):
/// the note a command that only reads prints, or the refusal of one that `writes`; `None` for any other brain.
fn copy_note(dir: &Path, central: &Path, writes: bool) -> Result<Option<String>> {
    let Some(registered) = projects::unregistered_copy(dir, central) else { return Ok(None) };
    let folder = |brain: &Path| brain.parent().unwrap_or(brain).display().to_string();
    let (here, there) = (folder(dir), folder(&registered));
    if writes {
        bail!(
            "{here} holds an unregistered copy of the brain at {there}, so kb won't write to it: run this from the \
             registered folder (`cd {there}`), or `kb init` here to register this copy as its own brain"
        );
    }
    Ok(Some(format!(
        "kb: {here} holds an unregistered copy of the brain at {there}: reading works, writing is refused \
         (`kb init` here registers it as its own)"
    )))
}

impl ListArgs {
    /// Parses the options after `list`.
    fn parse(args: &mut impl Iterator<Item = String>) -> Result<Self> {
        let mut statuses = Vec::new();
        let mut kinds = Vec::new();
        let mut tag = None;
        let mut assigned = None;
        let mut archived = false;
        let mut json = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--json" => json = true,
                "--archived" => archived = true,
                "notes" | "note" => kinds.push(Kind::Note),
                "decisions" | "decision" => kinds.push(Kind::Decision),
                "--tag" => tag = tag_option(args)?,
                "--assigned" => assigned = Some(entries::name_option(args.next(), "--assigned")?),
                "all" => statuses.extend(Status::ALL),
                // Anything else must be a status name.
                other => match Status::parse(other) {
                    Some(status) => statuses.push(status),
                    None => bail!("unknown list option `{other}`"),
                },
            }
        }
        // Asking only for notes or decisions lists only those.
        if statuses.is_empty() && kinds.is_empty() {
            statuses.extend(DEFAULT_LIST);
        }
        // List order, without repeats.
        statuses.sort_by_key(|s| s.position());
        statuses.dedup();
        kinds.sort_by_key(|k| k.position());
        kinds.dedup();
        Ok(Self { statuses, kinds, tag, assigned, archived, json })
    }
}

impl ReportArgs {
    /// Parses the options after `report`.
    fn parse(args: &mut impl Iterator<Item = String>) -> Result<Self> {
        let mut report = ReportArgs { unit: DEFAULT_REPORT_UNIT, group: Group::default(), tag: None, save: false };
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--group" => {
                    let groups = Group::names(" or ");
                    let value = args.next().with_context(|| format!("--group needs {groups}"))?;
                    report.group = Group::parse(&value).with_context(|| format!("--group must be {groups}"))?;
                }
                "--tag" => report.tag = tag_option(args)?,
                "--save" => report.save = true,
                // Anything else must be a period name.
                other => match Unit::parse(other) {
                    Some(unit) => report.unit = unit,
                    None => bail!("unknown report option `{other}`"),
                },
            }
        }
        Ok(report)
    }
}

/// The value of `list`'s or `report`'s `--tag`, next in `args`: one tag, or none for a value naming none (`#`).
fn tag_option(args: &mut impl Iterator<Item = String>) -> Result<Option<String>> {
    let value = args.next().context("--tag needs a value")?;
    // One tag: a second would be dropped without a word.
    let mut tags = parse_tags(&value).into_iter();
    let tag = tags.next();
    if tags.next().is_some() {
        bail!("--tag takes one tag, not `{value}`");
    }
    Ok(tag)
}

/// Environment variables coding agents set in the commands they run, so `kb` can tell them from a
/// person at a terminal: the generic `AGENT` and `AI_AGENT`, then Claude Code's, Codex's and Gemini CLI's.
const AGENT_VARIABLES: &[&str] =
    &["AGENT", "AI_AGENT", "CLAUDECODE", "CODEX_SANDBOX", "CODEX_CI", "CODEX_THREAD_ID", "GEMINI_CLI"];

/// `init`'s arguments: an optional project name, and `--repo REPO` anywhere.
fn init_args(words: Vec<String>) -> Result<Command> {
    let mut words = words.into_iter();
    let (mut name, mut repo, mut codex) = (None, None, false);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--repo" => repo = Some(words.next().context("--repo needs the repository's name")?),
            "--agent" => match words.next().as_deref() {
                Some("codex") => codex = true,
                other => bail!(
                    "--agent takes `codex` (Claude Code's hooks are written with CLAUDE.md), not `{}`",
                    other.unwrap_or("")
                ),
            },
            other if other.starts_with("--") => bail!("unknown init option `{other}`"),
            _ if name.is_none() => name = Some(word),
            _ => bail!("unexpected argument `{word}`"),
        }
    }
    Ok(Command::Init(name, repo, codex))
}

/// Who this command runs for, recorded on the comments and status changes it makes: `KANBRAIN_AUTHOR`
/// (`human` or `agent`, in any case) if set and not empty, as the agents' variables are read, else an agent if one
/// of [`AGENT_VARIABLES`] is set, else a person. `var` reads a variable, as `std::env::var_os` does for the command
/// line.
fn author(var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<Author> {
    if let Some(value) = var("KANBRAIN_AUTHOR").filter(|v| !v.is_empty()) {
        let value = value.to_string_lossy();
        return Author::parse(&value)
            .with_context(|| format!("KANBRAIN_AUTHOR must be {}, not `{value}`", Author::names(" or ")));
    }
    let agent = AGENT_VARIABLES.iter().any(|name| var(name).is_some_and(|v| !v.is_empty()));
    Ok(if agent { Author::Agent } else { Author::Human })
}

/// One line for status bars: `#id title HH:MM:SS` for each running session, or `idle`, then how many tasks wait for an
/// answer, if any. Looks in every brain, wherever it's run from, since each runs its own tasks; a project's task says
/// which project, and several are joined: `shop/api #3 Fix login 00:42:17 · blog #1 Post 00:05:00 · 2 waiting`. A brain
/// it can't read (one a newer kanbrain wrote, say) is left out rather than the whole line lost.
fn status_line(central: &Path, now: Timestamp) -> Result<String> {
    let mut running = Vec::new();
    let mut waiting = 0;
    for (project, tasks) in every_brain(central)? {
        for (task, clock) in tasks.iter().filter_map(|t| Some((t, t.running_for(now)?))) {
            running.push(format!("{project}#{} {} {}", task.id, task.title, fmt_clock(clock)));
        }
        waiting += tasks.iter().filter(|t| t.waits_for_answer()).count();
    }
    if running.is_empty() {
        running.push("idle".to_string());
    }
    if waiting > 0 {
        running.push(format!("{waiting} waiting"));
    }
    Ok(running.join(" · "))
}

/// The entries of the central brain, then of every registered repository, each brain's with what `kb status` names it
/// by before an id: nothing for the central brain, `shop/api ` for a repository. A brain that can't be read (one a
/// newer kanbrain wrote, say) is left out, as is a deleted repository's: its folder isn't there to read, and opening
/// its store would make it again.
pub(crate) fn every_brain(central: &Path) -> Result<Vec<(String, Vec<Task>)>> {
    let repos = projects::load(central)?;
    let brains = std::iter::once((String::new(), central.to_path_buf()))
        .chain(repos.iter().map(|repo| (format!("{} ", repo.label(&repos)), repo.dir.clone())));
    Ok(brains
        .filter(|(_, dir)| dir.is_dir())
        .filter_map(|(label, dir)| Some((label, Store::at(dir).and_then(|store| store.load_entries()).ok()?.0)))
        .collect())
}

/// The `.brain/` `deinit` takes out: `project`'s, else the one here. Not through `Store::open_named`, which refuses a
/// deleted repository: this is how it's taken out.
fn deinit_dir(central: &Path, project: Option<&str>) -> Result<PathBuf> {
    let central_refused = || anyhow!("the central brain isn't a project: there's nothing to deinit");
    match project {
        Some(projects::CENTRAL) => Err(central_refused()),
        Some(label) => match projects::find(central, label) {
            Ok(repo) => Ok(repo.dir),
            Err(_) if label.eq_ignore_ascii_case(projects::CENTRAL) => Err(central_refused()),
            Err(e) => Err(e),
        },
        None => {
            let here = std::env::current_dir().context("reading the current directory")?;
            store::find_project(&here)
                .context("no .brain/ here or above: run deinit inside a project, or name one with --project")
        }
    }
}

/// Runs one of the entry commands on the brain in `store`.
fn run_entries(store: Store, central: &Path, mut args: EntryArgs) -> Result<()> {
    let author = author(|name| std::env::var_os(name))?;
    // Before the lock: `-` waits for stdin, maybe for someone typing, and every other `kb` and the app would wait
    // meanwhile.
    args.read_stdin()?;
    // A project change writes the central brain's registry or cards too, under its lock: taken first, in the order
    // the app takes them, or this and the app could each hold one lock and wait forever for the other's.
    let _central = match args.command {
        EntryCommand::Project(Some(_)) => Some(Store::at(central)?.lock()?),
        _ => None,
    };
    // Held from reading the files to writing them, so parallel commands each see the others' changes; opening may
    // write too, as it repairs. `wait` lets go once open, not to hold it while it waits.
    let lock = store.lock()?;
    let (brain, skipped) = Brain::open_for(store, central, args.alone())?;
    let brain = Brain { author, ..brain };
    say_skipped(&skipped);
    let _lock = (!matches!(args.command, EntryCommand::Wait(..))).then_some(lock);
    args.run(brain)
}

/// Says on stderr which entries' files couldn't be read: left out silently, an agent told `no entry #7` would add
/// the task again, though its file is there. A file is an entry's when it's broken as only one is (a bad history
/// line, say), or named as one (`0007-title.md`); markdown of other names, or dated (`2024-01-15.md`), with no id is
/// left unsaid: a central brain kept in a notes vault holds many.
fn say_skipped(skipped: &[Skipped]) {
    let entry_file = |file: &&Skipped| store::entry_named(&file.file) || file.why != SkipReason::NoId;
    for file in skipped.iter().filter(entry_file) {
        eprintln!("kb: skipped {file}; fix the file or remove it");
    }
}

/// Prints the current period's report as markdown, and saves it with `--save`.
fn print_report(store: Store, args: &ReportArgs) -> Result<()> {
    // Opening may repair files, and `--save` writes one.
    let _lock = store.lock()?;
    let brain = Brain::open(store)?;
    let view = ReportView { group: args.group, tag: args.tag.clone(), ..ReportView::new(Period::current(args.unit)) };
    print!("{}", export::to_markdown(&brain.report(&view), &view, now()));
    if args.save {
        eprintln!("saved {}", brain.export_report(&view)?.display());
    }
    Ok(())
}

/// What `list` prints, in order: one section per status (tasks only), then notes, then decisions,
/// each entry carrying `args.tag` and assigned to `args.assigned` if given, and not `archived` unless `args.archived`.
fn list_sections<'a>(
    tasks: &'a [Task],
    args: &ListArgs,
    archived: impl Fn(&Task) -> bool,
) -> Vec<(&'static str, Vec<&'a Task>)> {
    let tagged = |t: &&Task| {
        args.tag.as_ref().is_none_or(|tag| t.tags.contains(tag))
            && args.assigned.as_ref().is_none_or(|name| t.is_assigned_to(name))
            && (args.archived || !archived(t))
    };
    let mut sections = Vec::new();
    for &status in &args.statuses {
        let matching = crate::brain::column(tasks, status).into_iter().filter(tagged).collect();
        sections.push((status.as_str(), matching));
    }
    for &kind in &args.kinds {
        let mut matching: Vec<&Task> = tasks.iter().filter(|t| t.kind == kind).filter(tagged).collect();
        matching.sort_by_key(|t| std::cmp::Reverse(t.id));
        sections.push((kind_heading(kind), matching));
    }
    sections.retain(|(_, entries)| !entries.is_empty());
    sections
}

/// The `list` word and section heading for notes and decisions.
fn kind_heading(kind: Kind) -> &'static str {
    match kind {
        Kind::Task => "tasks",
        Kind::Note => "notes",
        Kind::Decision => "decisions",
    }
}

/// One `## heading` section per non-empty section, each entry as `- #id title #tag @person …`, then ` · ` what its section
/// doesn't say (`waiting for an answer`, `proposed`…).
fn list_markdown(tasks: &[Task], args: &ListArgs, archived: impl Fn(&Task) -> bool) -> String {
    let mut out = String::new();
    for (heading, entries) in list_sections(tasks, args, archived) {
        if !out.is_empty() {
            out.push('\n');
        }
        infallible(writeln!(out, "## {heading}\n"));
        for task in entries {
            out.push_str("- ");
            infallible(crate::api::text::head(&mut out, task));
            // As `context` says it: a parked task's question, a decision not in force.
            if let Some(note) = crate::api::text::state_note(task) {
                infallible(write!(out, " · {note}"));
            }
            out.push('\n');
        }
    }
    out
}

/// The same entries as `list_markdown`, in the same order, as a JSON array of summaries on one line, as every
/// command's JSON is.
fn list_json(tasks: &[Task], args: &ListArgs, archived: impl Fn(&Task) -> bool + Copy) -> Result<String> {
    let entries: Vec<Summary> = list_sections(tasks, args, archived)
        .into_iter()
        .flat_map(|(_, e)| e)
        .map(|t| Summary::new(t, archived(t)))
        .collect();
    Ok(serde_json::to_string(&entries)?)
}

#[cfg(test)]
#[path = "../../tests/cli.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/cli/fixtures.rs"]
mod fixtures;
