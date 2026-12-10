//! Commands that read or change entries by id, for agents and scripts: `add`, `show`, `search`,
//! `start`/`park`/`done`/`todo`, `comment`, `ask`, `wait`, `propose`, `accept`/`reject`, `review`, `retire`,
//! `describe`, `rename`, `tag`, `link`, `block`, `unblock`, `archive` and `context`. Each prints a short confirmation, or with `--json`, the entry (or entries) as JSON.

mod args;
mod project;
mod show;
mod tags;
mod wait;

pub(super) use args::name_option;

use crate::api::SearchFilter;
use crate::api::text::line;
use crate::attach::Mode;
use crate::brain::{Brain, NewEntry};
use crate::model::{Author, DecisionState, Kind, RepoLink, Status, now, one_line, parse_names, parse_tags};
use crate::{projects, store};
use anyhow::{Context, Result, bail};
use args::{
    archive_command, assign_args, attach_args, await_command, block_args, comment_args, docs_links_args, first_id,
    id_and_text, import_limit_args, new_title, propose_args, replaced_id, rest_as_text, retire_args, search_args,
    typed_links,
};
use jiff::SignedDuration;
use project::{project_args, run_project};
use show::{print_all, print_entry, print_search, run_archive_rule, run_attach, run_docs_links, run_import_limit};
use std::io::Read;
use std::time::Duration;
use tags::{one_tag, rename_tag, retag, tag_changes};
use wait::{wait, wait_timeout};

/// After the context: how to act on what it lists, for agents that haven't seen the CLI before. Left
/// out in a project, whose agents have the commands in the section `init` wrote.
const CONTEXT_USAGE: &str = "\
Commands: `kb show ID` (everything about an entry), `search WORDS`, \
`add [--note|--decision] [--tag T] [--assign NAME] [--link ID] [--body TEXT|-] TITLE`, \
`comment ID [--as NAME] TEXT|-`, `assign|unassign ID NAME…`, `ask ID TEXT|-`, `wait ID`, `start|park|done|todo ID`, \
`review ID`, `retire ID [WHY]`, `link ID OTHER…` (`REPO#ID` in another repository), `block ID BY…` (a task waits for \
others: `unblock` frees it). Add `--json` for JSON.";

/// Usage lines for these commands, appended to the main usage text.
pub const USAGE: &str = "\
  add [--note|--decision] [--tag TAG]… [--assign NAME]… [--link ID]… [--body TEXT|-] [--start] [--replaces ID] TITLE…
            create a task (or note, decision) and print its id; `-` reads the body from stdin;
            `--note --replaces ID` retires note ID, linked to the new one
  archive|unarchive ID…
            archive done tasks by hand (left out of list, context and the board, still found by
            search and show, marked archived), or take it back
  archive [--after AGE|off]
            archive done tasks automatically once their last change is older than AGE (30d, 2w,
            12h), saved in this brain's settings; off stops it; no option prints the setting
  docs-links [on|off]
            ask agents, in the section `init` writes, to base what they write on official
            documentation and link it, saved in this brain's settings; no option prints the setting
  attach ID FILE|URL|- [--import|--reference] [--name NAME] [--comment]
            link an image, a document or a URL from an entry's description (or, with --comment, a new
            comment) and print the markdown link: a file in the project is referenced where it is
            (by its path from the repository root), another is imported (copied into the brain's
            assets/images or assets/documents; same name and content reuses the copy, other content
            is named NAME-2…); `-` imports stdin (--name, or a timestamp); a URL is linked as it is
  import-limit [SIZE|default]
            the largest file `attach` imports, such as 50MB (the default); bigger ones are referenced;
            saved in this brain's settings; no option prints the setting
  show ID   print an entry compactly: state, time, description, comments, related, history
  search [WORDS…] [--status STATUS]… [--tag TAG] [--assigned NAME] [--since AGE|DATE]
            find entries by title, tags, description or comments (#tag: tags only, @name: people assigned), or by id (42
            or #42), best match first; only tasks in STATUS, entries tagged TAG or assigned to NAME, or changed since
            AGE (30d, 2w, 12h) or DATE (2026-11-01)
  start|park|done|todo ID [--no-evidence]
            change a task's status (start runs its clock; any number of tasks can be in doing);
            warns on stderr, and goes on, when the task is assigned to someone, and when `done` finds
            no comment since the task was started (`--no-evidence`, on done, silences that); a coding agent's
            `done` is refused until a comment since the start says Done:, Checked: and Not checked:,
            and `--no-evidence` is the user's alone
  comment ID [--as NAME] TEXT…|-
            add a comment, e.g. progress notes; --as NAME says whom it speaks for (a user of your
            forge, say), as typed
  assign|unassign ID NAME…
            assign an entry to people (names as typed, compared whatever their case), or take them
            off it; list, search and the board filter by them
  ask ID TEXT…|-
            ask the user a question on a task and park it until a person answers with a comment
  wait ID [--timeout MINUTES]
            block until a person answers what task ID waits on (or decision ID is accepted or
            rejected), then print the answer; gives up after 8 minutes (0: never)
  await ID URL|--clear
            record that a task waits on something outside the board (a pull request, a build...) at URL, which
            `context` and `show` name until it's done; kb checks nothing: whoever reads it looks at the page
  propose ID [--tag TAG]… [--assign NAME]… [--link ID]… [--body TEXT|-] TITLE…
            propose a decision for a task: linked to it, which asks about it and is parked
  accept ID [TEXT…|-]
  reject ID TEXT…|-
            accept or reject a decision, with why (needed to reject); answers a question that names it (#ID)
  review ID
            mark a note as checked today: it still holds (`context` marks a note not reviewed in 90 days)
  retire ID [WHY…|-]
            retire a note that is no longer true, with why as a comment; `context` leaves it out
  describe ID TEXT…|-
            replace the description
  rename ID TITLE…
            replace the title (and its file's name)
  tag ID +TAG|-TAG…
            add tags to an entry (+TAG) or remove them (-TAG), in order
  tag OLD NEW
            rename a tag in every entry that has it
  link ID OTHER…
            link an entry to others: an id here, or REPO#ID in another repository of the project
  block|unblock ID BY…
            make a task wait for others (an id here, or REPO#ID in another repository of the project)
            until they're done, or stop it waiting for them: context lists it apart while it waits
  project [describe|notes TEXT…|-]
            show the project's description (shared by its repositories) and this repository's role,
            or replace one
  project rename NAME… | repo NAME | move PROJECT… | remove [--purge]
            rename the project, or this repository in it; move this repository to another project;
            take every repository of the project out (--purge: and delete their tasks)
  context   what's going on: active tasks, decisions and notes, for an agent to read first";

/// One of the entry commands, and whether to print JSON.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EntryArgs {
    /// What to do.
    pub command: EntryCommand,
    /// `--json`: print the result as JSON.
    pub json: bool,
}

/// What to do to which entry.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntryCommand {
    /// `add`: create an entry.
    #[non_exhaustive]
    Add(AddArgs),
    /// `show ID`.
    #[non_exhaustive]
    Show(u32),
    /// `search WORDS… [--status STATUS]… [--tag TAG] [--assigned NAME] [--since AGE|DATE]`.
    #[non_exhaustive]
    Search(String, SearchFilter),
    /// `start|park|done|todo ID`.
    #[non_exhaustive]
    SetStatus(u32, Status, bool),
    /// `comment ID [--as NAME] TEXT…|-`: the comment, and the person it speaks for, if any.
    #[non_exhaustive]
    Comment(u32, Text, Option<String>),
    /// `assign ID NAME…`: people the entry is assigned to.
    #[non_exhaustive]
    Assign(u32, Vec<String>),
    /// `unassign ID NAME…`.
    #[non_exhaustive]
    Unassign(u32, Vec<String>),
    /// `ask ID TEXT…|-`: a question to the user, parking the task.
    #[non_exhaustive]
    Ask(u32, Text),
    /// `wait ID [--timeout MINUTES]`: block until a person answers, or the time is up (`None`: never).
    #[non_exhaustive]
    Wait(u32, Option<Duration>),
    /// `await ID URL|--clear`: the page (a pull request) the task waits on, or none.
    #[non_exhaustive]
    Await(u32, Option<String>),
    /// `propose ID … TITLE…`: a proposed decision for the task.
    #[non_exhaustive]
    Propose(u32, AddArgs),
    /// `accept ID [TEXT…|-]` / `reject ID TEXT…|-`: a decision accepted or rejected, and why.
    #[non_exhaustive]
    Resolve(u32, DecisionState, Option<Text>),
    /// `review ID`: a note checked today.
    #[non_exhaustive]
    Review(u32),
    /// `retire ID [WHY…|-]`: a note no longer true, and why.
    #[non_exhaustive]
    Retire(u32, Option<Text>),
    /// `describe ID TEXT…|-`.
    #[non_exhaustive]
    Describe(u32, Text),
    /// `rename ID TITLE…`.
    #[non_exhaustive]
    Rename(u32, String),
    /// `tag ID +TAG|-TAG…`: tags added and removed, in order.
    #[non_exhaustive]
    Tag(u32, Vec<TagChange>),
    /// `tag OLD NEW`: a tag renamed in every entry; true when OLD was written `#OLD`, which no id is.
    #[non_exhaustive]
    RenameTag(String, String, bool),
    /// `link ID OTHER…`: ids here, and `REPO#ID` in the project's other repositories.
    #[non_exhaustive]
    Link(u32, Vec<u32>, Vec<RepoLink>),
    /// `block ID BY…`: ids here, and `REPO#ID` in the project's other repositories.
    #[non_exhaustive]
    Block(u32, Vec<u32>, Vec<RepoLink>),
    /// `unblock ID BY…`.
    #[non_exhaustive]
    Unblock(u32, Vec<u32>, Vec<RepoLink>),
    /// `archive ID…`: done tasks archived by hand.
    #[non_exhaustive]
    Archive(Vec<u32>),
    /// `unarchive ID…`: archiving by hand taken back.
    #[non_exhaustive]
    Unarchive(Vec<u32>),
    /// `archive [--after AGE|off]`: show or change the brain's automatic archiving.
    #[non_exhaustive]
    ArchiveRule(ArchiveRule),
    /// `docs-links [on|off]`: show or change whether the agent section asks for links to official documentation.
    #[non_exhaustive]
    DocsLinks(Option<bool>),
    /// `attach ID FILE|URL|-`: a link to an image, document or URL put in an entry.
    #[non_exhaustive]
    Attach(AttachArgs),
    /// `import-limit [SIZE|default]`: show or change the largest file `attach` imports.
    #[non_exhaustive]
    ImportLimit(LimitRule),
    /// `context`.
    #[non_exhaustive]
    Context,
    /// `project`: show the project's description and this repository's role, or change the project.
    #[non_exhaustive]
    Project(Option<ProjectChange>),
}

impl EntryCommand {
    /// Whether the command changes the brain: what a copy of one refuses, and reading doesn't.
    pub(crate) fn writes(&self) -> bool {
        match self {
            Self::Show(_) | Self::Search(..) | Self::Wait(..) | Self::Context | Self::Project(None) => false,
            Self::ArchiveRule(rule) => *rule != ArchiveRule::Show,
            Self::DocsLinks(set) => set.is_some(),
            Self::ImportLimit(rule) => *rule != LimitRule::Show,
            _ => true,
        }
    }
}

/// What `archive` does without ids: show the brain's automatic archiving, or change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArchiveRule {
    /// No arguments: say what it is now.
    Show,
    /// `--after off`: archive no done task by its age.
    Off,
    /// `--after AGE`: done tasks last changed longer ago than this count as archived.
    After(SignedDuration),
}

/// What `import-limit` does: show the brain's limit on imported files, or change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LimitRule {
    /// No arguments: say what it is now.
    Show,
    /// `default`: back to the default of 50 MB.
    Default,
    /// A size, in bytes.
    Size(u64),
}

/// What `attach` is given.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AttachArgs {
    /// The entry the link goes in.
    pub id: u32,
    /// A file's path, an `http(s)` URL, or `-` for the bytes on stdin.
    pub what: String,
    /// `--import` or `--reference`; the file's place decides without either.
    pub mode: Mode,
    /// `--name`: the name an imported file takes.
    pub name: Option<String>,
    /// `--comment`: the link goes in a new comment, not at the end of the description.
    pub comment: bool,
}

/// What `project` changes.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProjectChange {
    /// `describe|notes TEXT…|-`: replace one of its texts.
    #[non_exhaustive]
    Text(ProjectPart, Text),
    /// `rename NAME…`: the project's name; `true` when given after `--`, as meant whatever it starts with.
    #[non_exhaustive]
    Rename(String, bool),
    /// `repo NAME`: this repository's name in its project.
    #[non_exhaustive]
    Repo(String),
    /// `move PROJECT…`: this repository to another project, created if new.
    #[non_exhaustive]
    Move(String),
    /// `remove [--purge]`: take every repository of the project out of it; `true` also deletes their tasks.
    #[non_exhaustive]
    Remove(bool),
}

/// What `project` changes in one of its texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProjectPart {
    /// `describe`: the project's description, on the card all its repositories share.
    #[non_exhaustive]
    Description,
    /// `notes`: this repository's role among the project's, in its `.brain/project.md`.
    #[non_exhaustive]
    Notes,
}

/// A change `tag` makes to an entry's tags.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TagChange {
    /// `+TAG`: added after its others, unless it has it.
    #[non_exhaustive]
    Add(String),
    /// `-TAG`: removed, if it has it.
    #[non_exhaustive]
    Remove(String),
}

/// Text given on the command line, or `-` to read it from stdin (for multi-line markdown).
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Text {
    /// The words after the id, joined by spaces.
    #[non_exhaustive]
    Given(String),
    /// Read stdin to the end.
    #[non_exhaustive]
    Stdin,
}

/// Options of `add`.
#[derive(Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct AddArgs {
    /// `--note` / `--decision`; a task otherwise.
    pub kind: Kind,
    /// The remaining words.
    pub title: String,
    /// `--tag`, repeatable.
    pub tags: Vec<String>,
    /// `--assign`, repeatable.
    pub assigned: Vec<String>,
    /// `--link`, repeatable: ids here.
    pub links: Vec<u32>,
    /// `--link REPO#ID`: entries of the project's other repositories.
    pub repo_links: Vec<RepoLink>,
    /// `--body`.
    pub body: Option<Text>,
    /// `--start`.
    pub start: bool,
    /// `--replaces`: the note the new one replaces, which is retired.
    pub replaces: Option<u32>,
}

impl EntryArgs {
    /// Reads the text given as `-` from stdin, if any.
    pub fn read_stdin(&mut self) -> Result<()> {
        let text = match &mut self.command {
            EntryCommand::Add(args) | EntryCommand::Propose(_, args) => args.body.as_mut(),
            EntryCommand::Comment(_, text, _)
            | EntryCommand::Ask(_, text)
            | EntryCommand::Describe(_, text)
            | EntryCommand::Project(Some(ProjectChange::Text(_, text))) => Some(text),
            EntryCommand::Resolve(_, _, reason) | EntryCommand::Retire(_, reason) => reason.as_mut(),
            EntryCommand::Show(_)
            | EntryCommand::Review(_)
            | EntryCommand::Search(..)
            | EntryCommand::SetStatus(..)
            | EntryCommand::Wait(..)
            | EntryCommand::Await(..)
            | EntryCommand::Rename(..)
            | EntryCommand::Tag(..)
            | EntryCommand::Assign(..)
            | EntryCommand::Unassign(..)
            | EntryCommand::RenameTag(..)
            | EntryCommand::Link(..)
            | EntryCommand::Block(..)
            | EntryCommand::Unblock(..)
            | EntryCommand::Archive(_)
            | EntryCommand::Unarchive(_)
            | EntryCommand::ArchiveRule(_)
            | EntryCommand::DocsLinks(_)
            | EntryCommand::Attach(_)
            | EntryCommand::ImportLimit(_)
            | EntryCommand::Context
            | EntryCommand::Project(_) => None,
        };
        text.map_or(Ok(()), Text::read_stdin)
    }

    /// Parses `name` and the arguments after it, if `name` is one of these commands.
    pub fn parse(name: &str, args: impl Iterator<Item = String>) -> Result<Option<Self>> {
        // `--json` may go anywhere before a `--` (see `cli::options`).
        let mut json = false;
        let mut rest = Vec::new();
        let mut text = false;
        for arg in args {
            text |= arg == "--";
            if arg == "--json" && !text {
                json = true;
            } else {
                rest.push(arg);
            }
        }
        let command = match (name, moves_to(name)) {
            (_, Some(status)) => {
                // Only a finished task is checked for evidence, so only `done` takes the flag.
                let silenced = name == "done" && rest.iter().any(|a| a == NO_EVIDENCE);
                rest.retain(|a| !(silenced && a == NO_EVIDENCE));
                EntryCommand::SetStatus(first_id(&mut rest)?, status, silenced)
            }
            ("add", None) => EntryCommand::Add(AddArgs::parse(rest.drain(..), "add needs a title")?),
            ("show", None) => EntryCommand::Show(first_id(&mut rest)?),
            ("search", None) => {
                match search_args(std::mem::take(&mut rest), now())? {
                    // Every entry would match: `list` is for that.
                    (words, filter) if words.trim().is_empty() && filter.is_empty() => {
                        bail!("search needs words to look for, a #tag or a filter; `kb list` lists them all")
                    }
                    (words, filter) => EntryCommand::Search(words, filter),
                }
            }
            ("comment", None) => comment_args(&mut rest)?,
            ("assign" | "unassign", None) => assign_args(name, std::mem::take(&mut rest))?,
            ("ask", None) => {
                let (id, text) = id_and_text(&mut rest, "ask needs the question")?;
                EntryCommand::Ask(id, text)
            }
            ("wait", None) => {
                let id = first_id(&mut rest)?;
                EntryCommand::Wait(id, wait_timeout(&mut rest)?)
            }
            ("await", None) => await_command(&mut rest)?,
            ("propose", None) => propose_args(&mut rest)?,
            ("accept", None) => {
                let id = first_id(&mut rest)?;
                let reason =
                    if rest.is_empty() { None } else { Some(rest_as_text(&mut rest, "accept needs its comment")?) };
                EntryCommand::Resolve(id, DecisionState::Accepted, reason)
            }
            ("reject", None) => {
                let id = first_id(&mut rest)?;
                let reason = rest_as_text(&mut rest, "reject needs why")?;
                EntryCommand::Resolve(id, DecisionState::Rejected, Some(reason))
            }
            ("review", None) => EntryCommand::Review(first_id(&mut rest)?),
            ("retire", None) => retire_args(&mut rest)?,
            ("describe", None) => {
                let (id, text) = id_and_text(&mut rest, "describe needs the description")?;
                EntryCommand::Describe(id, text)
            }
            ("rename", None) => {
                let id = first_id(&mut rest)?;
                EntryCommand::Rename(id, new_title(std::mem::take(&mut rest))?)
            }
            ("tag", None) => match std::mem::take(&mut rest).as_slice() {
                // A word after the first that isn't a change names the tag's new name.
                words @ [old, new] if !new.starts_with(['+', '-']) => {
                    let (old, new) = (one_tag(old)?, one_tag(new)?);
                    if old == new {
                        bail!("#{old} is already its name");
                    }
                    EntryCommand::RenameTag(old, new, words[0].starts_with('#'))
                }
                words => {
                    let mut words = words.to_vec();
                    let id = first_id(&mut words)?;
                    EntryCommand::Tag(id, tag_changes(words)?)
                }
            },
            ("link", None) => {
                let id = first_id(&mut rest)?;
                let (others, repo_links) = typed_links(&std::mem::take(&mut rest).join(" "))?;
                if others.is_empty() && repo_links.is_empty() {
                    bail!("link needs the ids to link to");
                }
                EntryCommand::Link(id, others, repo_links)
            }
            ("block" | "unblock", None) => block_args(name, std::mem::take(&mut rest))?,
            ("archive" | "unarchive", None) => archive_command(name, &mut rest)?,
            ("docs-links", None) => EntryCommand::DocsLinks(docs_links_args(&mut rest)?),
            ("attach", None) => attach_args(&mut rest)?,
            ("import-limit", None) => EntryCommand::ImportLimit(import_limit_args(&mut rest)?),
            ("context", None) => EntryCommand::Context,
            ("project", None) => EntryCommand::Project(project_args(&mut rest)?),
            _ => return Ok(None),
        };
        if let Some(extra) = rest.first() {
            bail!("unexpected argument `{extra}`");
        }
        Ok(Some(Self { command, json }))
    }

    /// The entry the command reads and changes alone, if it does: a comment, a question, a description, a move to a
    /// status other than doing (which looks for room among the others), or waiting on it. Said as a line, never as JSON,
    /// which names the entries linked to it. Only for commands that touch nothing else of the brain: the one it
    /// opens holds no tag colors nor project ([`Brain::open_for`]), which a command saving them would wipe.
    pub(crate) fn alone(&self) -> Option<u32> {
        match self.command {
            _ if self.json => None,
            EntryCommand::Comment(id, ..)
            | EntryCommand::Ask(id, _)
            | EntryCommand::Describe(id, _)
            | EntryCommand::Review(id)
            | EntryCommand::Retire(id, _)
            | EntryCommand::Wait(id, _)
            | EntryCommand::Await(id, _) => Some(id),
            EntryCommand::SetStatus(id, status, _) if status != Status::Doing => Some(id),
            _ => None,
        }
    }

    /// Runs the command against `brain` and prints the result.
    pub fn run(self, mut brain: Brain) -> Result<()> {
        let json = self.json;
        let show = matches!(self.command, EntryCommand::Show(_));
        let id = match self.command {
            EntryCommand::Add(args) => match args.replaces {
                Some(old) => brain.replace(old, args.into_new_entry()?)?,
                None => brain.add(args.into_new_entry()?)?,
            },
            EntryCommand::Show(id) => {
                brain.entry(id)?;
                id
            }
            EntryCommand::Search(query, filter) => return print_search(&brain, &query, &filter, json),
            EntryCommand::SetStatus(id, status, no_evidence) => {
                warn_before_moving(&brain, id, status, no_evidence)?;
                unchanged(brain.set_status(id, status)?, &format!("#{id} was already {}", status.as_str()));
                id
            }
            EntryCommand::Comment(id, text, by) => comment(&mut brain, id, text, by.as_deref())?,
            EntryCommand::Assign(id, names) => assign(&mut brain, id, &names, true)?,
            EntryCommand::Unassign(id, names) => assign(&mut brain, id, &names, false)?,
            EntryCommand::Ask(id, text) => {
                brain.ask(id, &text.read()?)?;
                id
            }
            EntryCommand::Wait(..) if json => bail!("wait prints the answer as text only"),
            EntryCommand::Wait(id, timeout) => return wait(&brain, id, timeout),
            EntryCommand::Await(id, url) => {
                unchanged(brain.set_waits_on(id, url.as_deref())?, &format!("#{id} was already so"));
                id
            }
            EntryCommand::Propose(task, args) => {
                let decision = brain.propose(task, args.into_new_entry()?)?;
                if !json {
                    println!("{} · {}", line(brain.entry(decision)?), line(brain.entry(task)?));
                    return Ok(());
                }
                decision
            }
            EntryCommand::Resolve(id, state, reason) => {
                let reason = reason.map(Text::read).transpose()?.unwrap_or_default();
                if !brain.resolve(id, state, &reason)? {
                    eprintln!("#{id} was already {}: nothing changed", state.as_str());
                }
                id
            }
            EntryCommand::Review(id) => {
                unchanged(brain.review(id)?, &format!("#{id} was already reviewed today"));
                id
            }
            EntryCommand::Retire(id, why) => {
                retire(&mut brain, id, why)?;
                id
            }
            EntryCommand::Describe(id, text) => {
                brain.set_description(id, &text.read()?)?;
                id
            }
            EntryCommand::Rename(id, title) => {
                unchanged(retitle(&mut brain, id, &title)?, &format!("#{id} already had that title"));
                id
            }
            EntryCommand::Tag(id, changes) => {
                unchanged(retag(&mut brain, id, &changes)?, &format!("#{id}'s tags were already so"));
                id
            }
            EntryCommand::RenameTag(old, new, hashed) => return rename_tag(&mut brain, &old, &new, hashed, json),
            EntryCommand::Link(id, others, repo_links) => {
                brain.link(id, &others, &repo_links)?;
                id
            }
            EntryCommand::Block(id, by, repo_by) => {
                unchanged(brain.block(id, &by, &repo_by)?, &format!("#{id} was already blocked by them"));
                id
            }
            EntryCommand::Unblock(id, by, repo_by) => {
                unchanged(brain.unblock(id, &by, &repo_by)?, &format!("#{id} wasn't blocked by them"));
                id
            }
            EntryCommand::Archive(ids) => {
                brain.archive(&ids)?;
                return print_all(&brain, &ids, json);
            }
            EntryCommand::Unarchive(ids) => {
                brain.unarchive(&ids)?;
                return print_all(&brain, &ids, json);
            }
            EntryCommand::ArchiveRule(rule) => return run_archive_rule(&mut brain, rule, json),
            EntryCommand::DocsLinks(set) => return run_docs_links(&brain, set, json),
            EntryCommand::ImportLimit(rule) => return run_import_limit(&brain, rule, json),
            EntryCommand::Attach(args) => return run_attach(&mut brain, &args, json),
            EntryCommand::Context if json => bail!("context is markdown only; use search or show with --json"),
            EntryCommand::Project(_) if json => bail!("project is markdown only"),
            EntryCommand::Project(change) => return run_project(&mut brain, change),
            EntryCommand::Context => {
                println!("{}", context_text(&brain));
                return Ok(());
            }
        };
        print_entry(&brain, id, json, show)
    }
}

/// The status `start`, `park`, `done` or `todo` (`name`) moves a task to.
fn moves_to(name: &str) -> Option<Status> {
    match name {
        "start" => Some(Status::Doing),
        "park" => Some(Status::Parked),
        "done" => Some(Status::Done),
        "todo" => Some(Status::Todo),
        _ => None,
    }
}

impl AddArgs {
    /// Parses the options and title words after `add` or `propose ID`; `no_title` is the error without a title.
    fn parse(mut args: impl Iterator<Item = String>, no_title: &str) -> Result<Self> {
        let mut add = Self::default();
        let mut title = Vec::new();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--note" => add.kind = Kind::Note,
                "--decision" => add.kind = Kind::Decision,
                "--start" => add.start = true,
                "--replaces" => add.replaces = Some(replaced_id(args.next())?),
                "--tag" => add.tags.extend(parse_tags(&args.next().context("--tag needs a value")?)),
                "--assign" => add.assigned.extend(parse_names(&args.next().context("--assign needs a name")?)),
                "--link" => {
                    let (links, repo_links) = typed_links(&args.next().context("--link needs an id")?)?;
                    add.links.extend(links);
                    add.repo_links.extend(repo_links);
                }
                "--body" => {
                    let body = args.next().context("--body needs text, or - to read stdin")?;
                    add.body = Some(if body == "-" { Text::Stdin } else { Text::Given(body) });
                }
                // Every word after it is the title's, however it starts.
                "--" => title.extend(args.by_ref()),
                other if other.starts_with("--") => bail!("unknown add option `{other}`"),
                _ => title.push(arg),
            }
        }
        add.title = title.join(" ");
        if add.title.trim().is_empty() {
            bail!("{no_title}");
        }
        if add.start && add.kind != Kind::Task {
            bail!("only tasks can be started");
        }
        if add.replaces.is_some() && add.kind != Kind::Note {
            bail!("only a note replaces a note: add --note");
        }
        Ok(add)
    }

    /// The entry to create, reading the body from stdin if asked to.
    fn into_new_entry(self) -> Result<NewEntry> {
        Ok(NewEntry {
            kind: self.kind,
            title: self.title,
            tags: self.tags,
            assigned: self.assigned,
            links: self.links,
            repo_links: self.repo_links,
            description: self.body.map(Text::read).transpose()?,
            start: self.start,
        })
    }
}

impl Text {
    /// Reads stdin to the end for `-`, so the text is given from then on.
    fn read_stdin(&mut self) -> Result<()> {
        if *self == Text::Stdin {
            *self = Text::Given(stdin_text()?);
        }
        Ok(())
    }

    /// The text, reading stdin to the end for `-`.
    fn read(self) -> Result<String> {
        match self {
            Text::Given(text) => Ok(text),
            Text::Stdin => stdin_text(),
        }
    }
}

/// Everything on stdin, for a `-`. Nothing there is refused: it's a heredoc left out (an agent's shell tool gives an
/// empty stdin) far more often than a wish to clear the text, and `describe` would save it over the description.
fn stdin_text() -> Result<String> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).context("reading stdin")?;
    if text.trim().is_empty() {
        bail!("nothing came on stdin for `-`: give the text there, e.g. with a heredoc (<<'EOF' … EOF)");
    }
    Ok(text)
}

/// Says on stderr, so stdout stays the entry's line for scripts, that a command left an entry as it was, and what it was already.
/// Retires note `id`, and comments why, if it was said.
fn retire(brain: &mut Brain, id: u32, why: Option<Text>) -> Result<()> {
    let why = why.map(Text::read).transpose()?;
    unchanged(brain.retire(id, None)?, &format!("#{id} was already retired"));
    if let Some(why) = why {
        brain.add_comment(id, &why)?;
    }
    Ok(())
}

/// Comments on entry `id`, for the person `by` if there is one; returns `id`.
fn comment(brain: &mut Brain, id: u32, text: Text, by: Option<&str>) -> Result<u32> {
    match by {
        Some(name) => brain.add_comment_as(id, &text.read()?, name)?,
        None => brain.add_comment(id, &text.read()?)?,
    };
    Ok(id)
}

/// Assigns entry `id` to `names`, or with `add` false takes them off it, saying on stderr when nothing changed;
/// returns `id`.
fn assign(brain: &mut Brain, id: u32, names: &[String], add: bool) -> Result<u32> {
    if add {
        unchanged(brain.assign(id, names)?, &format!("#{id} was already assigned to them"));
    } else {
        unchanged(brain.unassign(id, names)?, &format!("#{id} wasn't assigned to them"));
    }
    Ok(id)
}

/// What `done` takes to say there is no evidence to wait for.
const NO_EVIDENCE: &str = "--no-evidence";

/// What an agent does to finish task `id`: the evidence in a comment, then `done`; and what it couldn't check.
fn how_to_finish(id: u32) -> String {
    format!(
        "Run `kb comment {id} \"Done: what changed. Checked: what you ran and its result. Not checked: what's \
         left\"`, then `kb done {id}`; what you couldn't check isn't done: `kb ask {id} TEXT` the user to check it, \
         saying how"
    )
}

/// Warns on stderr of what `start`, `park` or `done` on task `id` may be getting wrong: the task is someone else's, or
/// (for `done`, unless `no_evidence`) nothing was said on it since it was started. For an agent, `done` is refused
/// unless a comment since the task was started says `Done:`, `Checked:` and `Not checked:`, and `--no-evidence` is:
/// the flag is for the person who knows nothing needs saying.
fn warn_before_moving(brain: &Brain, id: u32, status: Status, no_evidence: bool) -> Result<()> {
    let Ok(task) = brain.entry(id) else { return Ok(()) };
    if !task.is_task() {
        return Ok(());
    }
    if let Some(warning) = task.assignee_warning(status) {
        eprintln!("{warning}");
    }
    if status != Status::Done {
        return Ok(());
    }
    if brain.author == Author::Agent {
        if no_evidence {
            bail!("{NO_EVIDENCE} is for the user. {}", how_to_finish(id));
        }
        if task.lacks_done_comment() {
            bail!(
                "#{id} can't be done yet: no comment since it was started has `Done:`, `Checked:` and `Not checked:`. {}",
                how_to_finish(id)
            );
        }
    } else if !no_evidence && task.lacks_evidence() {
        eprintln!(
            "warning: #{id} has no comment since it was started: `kb comment {id}` what was checked (tests run, \
             output, a link) before `done`; `--no-evidence` silences this"
        );
    }
    Ok(())
}

/// The context to print, after updating the hooks of the project it is in.
fn context_text(brain: &Brain) -> String {
    // A release that adds a hook reaches the project with its next session. Never in the context's way: a session
    // starts all the same without it.
    let dir = brain.store.dir();
    let mut older = String::new();
    if let Some(root) = dir.parent().filter(|_| dir.file_name() == Some(store::PROJECT_DIR.as_ref())) {
        let _ = super::claude::update_to(root, &super::claude::CLAUDE);
        // Said once per file, only where its section is older than this `kb`: nothing otherwise.
        for line in super::init::outdated_instructions(dir) {
            older.push_str(&line);
            older.push('\n');
        }
    }
    let usage = if brain.project.is_some() { "" } else { CONTEXT_USAGE };
    // The board's users when it has a list, as `kb user` prints them; else the names its entries already use.
    let users = projects::central_dir().ok().and_then(|central| {
        let project = projects::project_of(dir, &central)?;
        crate::users::exists(&central, &project).then(|| crate::users::list(&central, &project))
    });
    format!("{}{usage}{older}", brain.context_markdown_with(users.as_deref()))
}

/// Says on stderr, so stdout stays the entry's line for scripts, that a command left an entry as it was, and what it was already.
fn unchanged(changed: bool, what: &str) {
    if !changed {
        eprintln!("{what}: nothing changed");
    }
}

/// Saves `title`, on one line, as entry `id`'s, as the kanban app's form does (its file is renamed after it); returns
/// whether it changed, as nothing is written when it didn't.
fn retitle(brain: &mut Brain, id: u32, title: &str) -> Result<bool> {
    let entry = brain.entry(id)?;
    let title = one_line(title);
    if title == entry.title {
        return Ok(false);
    }
    let tags = entry.tags.clone();
    brain.update(id, &title, tags)?;
    Ok(true)
}

#[cfg(test)]
#[path = "../../../tests/cli/entries.rs"]
mod tests;
