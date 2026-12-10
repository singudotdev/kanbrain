//! The arguments of the entry commands: ids, text words, titles and links.

use super::{AddArgs, ArchiveRule, AttachArgs, EntryCommand, LimitRule, Text};
use crate::api::SearchFilter;
use crate::attach::Mode;
use crate::model::{Kind, RepoLink, Status, not_a_link, one_name, parse_links, parse_names, parse_ts};
use anyhow::{Context, Result, anyhow, bail};
use jiff::{SignedDuration, Timestamp};

/// The words `search` looks for and its filter: `--status STATUS` (again for more), `--tag TAG`, `--assigned NAME`
/// and `--since AGE|DATE`, before the first `--`, which only ends the options: `kb search -- --` looks for `--`.
pub(super) fn search_args(words: Vec<String>, now: Timestamp) -> Result<(String, SearchFilter)> {
    let mut filter = SearchFilter::default();
    let mut found = Vec::new();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--" => found.extend(words.by_ref()),
            "--status" => {
                let value = words.next().context("--status needs a status")?;
                let status = Status::parse(&value)
                    .ok_or_else(|| anyhow!("`{value}` isn't a status: {}", Status::names(", ")))?;
                if !filter.statuses.contains(&status) {
                    filter.statuses.push(status);
                }
            }
            "--tag" => filter.tag = crate::cli::tag_option(&mut words)?,
            "--assigned" => filter.assigned = Some(name_option(words.next(), "--assigned")?),
            "--since" => {
                let value = words.next().context("--since needs an age (30d, 2w, 12h) or a date (2026-11-01)")?;
                filter.since = Some(since(&value, now)?);
            }
            other if other.starts_with("--") => bail!("unknown search option `{other}`"),
            _ => found.push(word),
        }
    }
    Ok((found.join(" "), filter))
}

/// The one name `option` takes, as typed after it.
pub(crate) fn name_option(value: Option<String>, option: &str) -> Result<String> {
    let value = value.with_context(|| format!("{option} needs a name"))?;
    one_name(&value)
        .ok_or_else(|| anyhow!("{option} takes one name, without spaces, commas or parentheses, not `{value}`"))
}

/// The moment `--since` names: an age back from `now` in hours, days or weeks (`12h`, `30d`, `2w`), or a local date
/// or time, as a time is typed in a file (`2026-11-01`, `2026-11-01 14:30`), a date from its start.
fn since(value: &str, now: Timestamp) -> Result<Timestamp> {
    let age = crate::model::parse_age(value);
    let at = match age {
        Some(age) => now.checked_sub(age).ok(),
        None => parse_ts(value).or_else(|| parse_ts(&format!("{value} 00:00"))),
    };
    at.ok_or_else(|| anyhow!("`{value}` isn't an age (30d, 2w, 12h) or a date (2026-11-01) for --since"))
}

/// Takes the first `--` out of `words`: it only says where options end (see `cli::options`), and the text is what
/// follows, a later `--` included.
fn drop_options_end(words: &mut Vec<String>) {
    if let Some(at) = words.iter().position(|w| w == "--") {
        words.remove(at);
    }
}

/// The links typed in `value`; a word that isn't one is refused rather than left out.
pub(super) fn typed_links(value: &str) -> Result<(Vec<u32>, Vec<RepoLink>)> {
    if let Some(word) = not_a_link(value) {
        bail!("`{word}` isn't an entry id (12 or #12) or another repository's entry (REPO#ID)");
    }
    Ok(parse_links(value))
}

/// The words after `rename`'s id as the title, as `add` takes its own: `--` makes every word after it the title's,
/// however it starts.
pub(super) fn new_title(words: Vec<String>) -> Result<String> {
    let mut title = Vec::new();
    let mut words = words.into_iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--" => title.extend(words.by_ref()),
            other if other.starts_with("--") => bail!("unknown rename option `{other}`"),
            _ => title.push(word),
        }
    }
    let title = title.join(" ");
    if title.trim().is_empty() {
        bail!("rename needs the new title");
    }
    Ok(title)
}

/// `await`'s arguments: an id, then the page's URL, or `--clear` for none.
pub(super) fn await_command(args: &mut Vec<String>) -> Result<super::EntryCommand> {
    let id = first_id(args)?;
    match <[String; 1]>::try_from(std::mem::take(args)) {
        Ok([flag]) if flag == "--clear" => Ok(super::EntryCommand::Await(id, None)),
        Ok([url]) => Ok(super::EntryCommand::Await(id, Some(url))),
        Err(_) => bail!("await takes an id, then the URL of the pull request or --clear"),
    }
}

/// The first argument as an entry id (`12` or `#12`).
pub(super) fn first_id(args: &mut Vec<String>) -> Result<u32> {
    if args.is_empty() {
        bail!("an entry id is needed");
    }
    let arg = args.remove(0);
    // The parser's own words ("invalid digit found in string") say nothing more to whoever typed it.
    arg.trim_start_matches('#').parse().map_err(|_| anyhow!("`{arg}` isn't an entry id"))
}

/// An id, then the text: the remaining words, or `-` alone for stdin; `needs` says what's missing without it.
pub(super) fn id_and_text(args: &mut Vec<String>, needs: &str) -> Result<(u32, Text)> {
    let id = first_id(args)?;
    Ok((id, rest_as_text(args, needs)?))
}

/// The remaining words as one text, or `-` alone for stdin; `needs` says what's missing without them.
pub(super) fn rest_as_text(args: &mut Vec<String>, needs: &str) -> Result<Text> {
    let mut words = std::mem::take(args);
    drop_options_end(&mut words);
    match words.as_slice() {
        [] => bail!("{needs}: TEXT, or - to read it from stdin"),
        [dash] if dash == "-" => Ok(Text::Stdin),
        _ => Ok(Text::Given(words.join(" "))),
    }
}

/// `comment`'s arguments after its name: the id, `--as NAME` if the person the comment speaks for is named, then
/// the text.
pub(super) fn comment_args(args: &mut Vec<String>) -> Result<EntryCommand> {
    let id = first_id(args)?;
    let by = if args.first().is_some_and(|word| word == "--as") {
        args.remove(0);
        Some(name_option((!args.is_empty()).then(|| args.remove(0)), "--as")?)
    } else {
        None
    };
    Ok(EntryCommand::Comment(id, rest_as_text(args, "comment needs its text")?, by))
}

/// `assign ID NAME…` or `unassign ID NAME…` (`name` says which): the entry's id, then the people.
pub(super) fn assign_args(name: &str, mut words: Vec<String>) -> Result<EntryCommand> {
    let id = first_id(&mut words)?;
    let names = parse_names(&words.join(" "));
    if names.is_empty() {
        bail!("{name} needs the names of the people");
    }
    Ok(if name == "assign" { EntryCommand::Assign(id, names) } else { EntryCommand::Unassign(id, names) })
}

/// `block ID BY…` or `unblock ID BY…` (`name` says which): the task's id, then the blockers' ids here and
/// `REPO#ID` in the project's other repositories.
pub(super) fn block_args(name: &str, mut words: Vec<String>) -> Result<EntryCommand> {
    let id = first_id(&mut words)?;
    let (by, repo_by) = typed_links(&words.join(" "))?;
    if by.is_empty() && repo_by.is_empty() {
        bail!("{name} needs the ids of the tasks that block it");
    }
    Ok(if name == "block" { EntryCommand::Block(id, by, repo_by) } else { EntryCommand::Unblock(id, by, repo_by) })
}

/// `retire`'s arguments after its name: the note's id, then why, if given.
pub(super) fn retire_args(args: &mut Vec<String>) -> Result<EntryCommand> {
    let id = first_id(args)?;
    let why = if args.is_empty() { None } else { Some(rest_as_text(args, "retire needs why")?) };
    Ok(EntryCommand::Retire(id, why))
}

/// The id `--replaces` takes, if one was typed after it.
pub(super) fn replaced_id(word: Option<String>) -> Result<u32> {
    first_id(&mut vec![word.context("--replaces needs the id of the note it replaces")?])
}

/// `propose`'s arguments after its name: the task's id, then the decision's options and title.
pub(super) fn propose_args(args: &mut Vec<String>) -> Result<EntryCommand> {
    let id = first_id(args)?;
    let decision = AddArgs::parse(args.drain(..), "propose needs the decision's title")?;
    if decision.kind != Kind::Task || decision.start {
        bail!("propose makes a decision: leave out --note, --decision, --start and --replaces");
    }
    Ok(EntryCommand::Propose(id, decision))
}

/// The ids given after `archive` or `unarchive`: at least one, each `12` or `#12`.
pub(super) fn ids(args: &mut Vec<String>, command: &str) -> Result<Vec<u32>> {
    if args.is_empty() {
        bail!("{command} needs the ids of the tasks");
    }
    let mut ids = Vec::new();
    while !args.is_empty() {
        let id = first_id(args)?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

/// What `archive` or `unarchive` (`command`) does with `words`: for `archive`, the brain's automatic archiving
/// (`--after AGE|off`, or none at all, which shows it); else the ids, archived by hand or taken back.
pub(super) fn archive_command(command: &str, words: &mut Vec<String>) -> Result<EntryCommand> {
    if command == "unarchive" {
        return Ok(EntryCommand::Unarchive(ids(words, command)?));
    }
    Ok(match archive_rule(words)? {
        Some(rule) => {
            words.clear();
            EntryCommand::ArchiveRule(rule)
        }
        None => EntryCommand::Archive(ids(words, command)?),
    })
}

/// The rule `archive`'s words say, if they're about it, `None` for ids.
fn archive_rule(words: &[String]) -> Result<Option<ArchiveRule>> {
    match words {
        [] => Ok(Some(ArchiveRule::Show)),
        [flag] if flag == "--after" => bail!("--after needs an age (30d, 2w, 12h) or off"),
        [flag, value] if flag == "--after" => match value.as_str() {
            "off" => Ok(Some(ArchiveRule::Off)),
            _ => match crate::model::parse_age(value).filter(|age| *age > SignedDuration::ZERO) {
                Some(age) => Ok(Some(ArchiveRule::After(age))),
                None => bail!("`{value}` isn't an age (30d, 2w, 12h) or off for --after"),
            },
        },
        [flag, ..] if flag.starts_with("--") => bail!("unknown archive option `{flag}`"),
        _ => Ok(None),
    }
}

/// What `docs-links`'s words say: `on` or `off` to change it, none to show it.
pub(super) fn docs_links_args(words: &mut Vec<String>) -> Result<Option<bool>> {
    match std::mem::take(words).as_slice() {
        [] => Ok(None),
        [value] if value == "on" => Ok(Some(true)),
        [value] if value == "off" => Ok(Some(false)),
        [value] => bail!("`{value}` isn't on or off for docs-links"),
        [_, extra, ..] => bail!("unexpected argument `{extra}`"),
    }
}

/// `attach`'s arguments after its name: the id, then the file, URL or `-`, with `--import` or `--reference`,
/// `--name NAME` and `--comment` anywhere, up to a `--` after which a word is the file's (a name starting with `--`).
pub(super) fn attach_args(args: &mut Vec<String>) -> Result<EntryCommand> {
    let id = first_id(args)?;
    let (mut what, mut name, mut comment) = (None, None, false);
    let mut mode = None;
    let mut words = std::mem::take(args).into_iter();
    while let Some(word) = words.next() {
        let chosen = match word.as_str() {
            "--import" => Some(Mode::Import),
            "--reference" => Some(Mode::Reference),
            "--comment" => {
                comment = true;
                None
            }
            "--name" => {
                name = Some(words.next().context("--name needs the name the imported file takes")?);
                None
            }
            "--" => {
                what = what.or(words.next());
                break;
            }
            other if other.starts_with("--") => bail!("unknown attach option `{other}`"),
            _ if what.is_none() => {
                what = Some(word);
                None
            }
            _ => bail!("attach takes one file or URL, not also `{word}`"),
        };
        if let Some(chosen) = chosen {
            if mode.is_some_and(|m| m != chosen) {
                bail!("--import and --reference are different ways: give one");
            }
            mode = Some(chosen);
        }
    }
    if let Some(extra) = words.next() {
        bail!("attach takes one file or URL, not also `{extra}`");
    }
    let what = what.context("attach needs the file or URL (or - for stdin)")?;
    Ok(EntryCommand::Attach(AttachArgs { id, what, mode: mode.unwrap_or_default(), name, comment }))
}

/// What `import-limit`'s words say: a size to change it to, `default`, or none to show it.
pub(super) fn import_limit_args(words: &mut Vec<String>) -> Result<LimitRule> {
    match std::mem::take(words).as_slice() {
        [] => Ok(LimitRule::Show),
        [value] if value == "default" => Ok(LimitRule::Default),
        [value] => crate::settings::parse_size(value)
            .map(LimitRule::Size)
            .ok_or_else(|| anyhow!("`{value}` isn't a size (50MB, 512KB, 1GB) or default for import-limit")),
        [_, extra, ..] => bail!("unexpected argument `{extra}`"),
    }
}
