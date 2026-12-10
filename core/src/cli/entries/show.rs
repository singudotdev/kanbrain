//! Printing an entry (`show`, and each command's confirmation) and search results.

use super::{ArchiveRule, AttachArgs, LimitRule};
use crate::api::SearchFilter;
use crate::api::json::{Entry, Summary};
use crate::attach::{How, Place, Source, read_limited};
use crate::brain::Brain;
use crate::model::{RepoLink, Task, fmt_setting_age};
use crate::settings::{DEFAULT_IMPORT_LIMIT, fmt_size};
use anyhow::{Result, bail};
use serde::Serialize;
use std::io::IsTerminal;
use std::path::Path;

/// An entry's JSON as `show --json` prints it: [`Entry`], and the entries of the project's other repositories
/// linking to it, as `web#1`, which `show` lists under Related along with its own `repo_links`.
#[derive(Serialize)]
struct Shown<'a> {
    /// Its fields first, at the top level.
    #[serde(flatten)]
    entry: Entry<'a>,
    /// Left out when empty, as `Entry`'s links are.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    repo_linked_from: Vec<String>,
    /// The tasks of the project's other repositories this one blocks, as `web#1`; left out when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    repo_blocks: Vec<String>,
}

impl<'a> Shown<'a> {
    /// Reads the project's other repositories for the links to `task`.
    fn new(brain: &Brain, task: &'a Task) -> Self {
        let here = brain.project.as_ref().map(|p| RepoLink { repo: p.repo.clone(), id: task.id });
        let repo_linked_from = brain
            .repo_related(task.id)
            .into_iter()
            .filter(|(_, other)| here.as_ref().is_some_and(|here| other.repo_links.contains(here)))
            .map(|(repo, other)| RepoLink { repo, id: other.id }.to_string())
            .collect();
        let repo_blocks =
            brain.repo_blocks(task.id).into_iter().map(|(repo, other)| RepoLink { repo, id: other.id }.to_string());
        Self { entry: Entry::new(brain, task), repo_linked_from, repo_blocks: repo_blocks.collect() }
    }
}

/// Prints the entry: as one line of JSON, as compact text (`show`), or as a one-line confirmation.
/// JSON is on one line since its readers are programs, and agents pay for the indentation.
pub(super) fn print_entry(brain: &Brain, id: u32, json: bool, full: bool) -> Result<()> {
    let task = brain.entry(id)?;
    if json {
        println!("{}", serde_json::to_string(&Shown::new(brain, task))?);
    } else if full {
        print!("{}", brain.entry_text(id)?);
    } else {
        println!("{}", brain.line_of(task));
    }
    Ok(())
}

/// Prints search results, one `- #id title (state) #tag` line each, or every match as JSON.
pub(super) fn print_search(brain: &Brain, query: &str, filter: &SearchFilter, json: bool) -> Result<()> {
    if json {
        let summaries: Vec<Summary> =
            brain.search_with(query, filter).into_iter().map(|t| Summary::new(t, brain.is_archived(t))).collect();
        println!("{}", serde_json::to_string(&summaries)?);
    } else {
        print!("{}", brain.search_text_with(query, filter));
    }
    Ok(())
}

/// Prints the entries `ids`, as [`print_entry`] prints one: a line each, or one JSON array of their short shapes.
pub(super) fn print_all(brain: &Brain, ids: &[u32], json: bool) -> Result<()> {
    let tasks = ids.iter().map(|&id| brain.entry(id)).collect::<Result<Vec<_>, _>>()?;
    if json {
        let summaries: Vec<Summary> = tasks.into_iter().map(|t| Summary::new(t, brain.is_archived(t))).collect();
        println!("{}", serde_json::to_string(&summaries)?);
    } else {
        for task in tasks {
            println!("{}", brain.line_of(task));
        }
    }
    Ok(())
}

/// Shows or changes the brain's automatic archiving, and says what it is.
pub(super) fn run_archive_rule(brain: &mut Brain, rule: ArchiveRule, json: bool) -> Result<()> {
    match rule {
        ArchiveRule::Show => {}
        ArchiveRule::Off => brain.set_archive_after(None)?,
        ArchiveRule::After(age) => brain.set_archive_after(Some(age))?,
    }
    let after = brain.archive_after.map(fmt_setting_age);
    if json {
        println!("{}", serde_json::json!({ "archive_after": after }));
    } else {
        match after {
            Some(after) => println!("done tasks are archived once their last change is older than {after}"),
            None => println!("done tasks are archived by hand only (`kb archive --after AGE` archives them by age)"),
        }
    }
    Ok(())
}

/// Shows or changes whether the brain's agent section asks for links to official documentation, and says what it is.
pub(super) fn run_docs_links(brain: &Brain, set: Option<bool>, json: bool) -> Result<()> {
    let mut settings = brain.store.load_settings()?;
    if let Some(on) = set {
        settings.docs_links = on;
        brain.store.save_settings(&settings)?;
    }
    if json {
        println!("{}", serde_json::json!({ "docs_links": settings.docs_links }));
    } else if settings.docs_links {
        println!("the agent section asks for links to official documentation (`kb init --all` refreshes it)");
    } else {
        println!("the agent section doesn't ask for links to official documentation (`kb docs-links on` turns it on)");
    }
    Ok(())
}

/// Shows or changes the largest file `attach` imports into the brain, and says what it is.
pub(super) fn run_import_limit(brain: &Brain, rule: LimitRule, json: bool) -> Result<()> {
    let mut settings = brain.store.load_settings()?;
    match rule {
        LimitRule::Show => {}
        LimitRule::Default => settings.import_limit = None,
        LimitRule::Size(size) => settings.import_limit = Some(size),
    }
    if rule != LimitRule::Show {
        brain.store.save_settings(&settings)?;
    }
    let limit = settings.import_limit.unwrap_or(DEFAULT_IMPORT_LIMIT);
    if json {
        println!("{}", serde_json::json!({ "import_limit": limit }));
    } else {
        let custom =
            if settings.import_limit.is_some() { "" } else { " (the default; `kb import-limit SIZE` changes it)" };
        println!("`kb attach` imports files up to {}{custom}; bigger ones are referenced", fmt_size(limit));
    }
    Ok(())
}

/// `attach`: makes the reference, puts it in the entry and prints the markdown link (on stdout, alone, for scripts),
/// with what was done on stderr.
pub(super) fn run_attach(brain: &mut Brain, args: &AttachArgs, json: bool) -> Result<()> {
    let place = if args.comment { Place::Comment } else { Place::Description };
    let url = args.what.to_ascii_lowercase();
    let reference = if args.what == "-" {
        let mut stdin = std::io::stdin();
        if stdin.is_terminal() {
            bail!("`-` reads the file from stdin: pipe it in (`kb attach {} - --name shot.png < shot.png`)", args.id);
        }
        let bytes = read_limited(&mut stdin, brain.import_limit()?, "what came on stdin")?;
        brain.attach(args.id, Source::Bytes(None, &bytes), args.mode, args.name.as_deref(), place)?
    } else if url.starts_with("http://") || url.starts_with("https://") {
        brain.attach(args.id, Source::Url(&args.what), args.mode, args.name.as_deref(), place)?
    } else if args.what.contains("://") {
        bail!("`{}` isn't an http or https URL, nor a file of this machine", args.what);
    } else {
        brain.attach(args.id, Source::Path(Path::new(&args.what)), args.mode, args.name.as_deref(), place)?
    };
    if json {
        println!(
            "{}",
            serde_json::json!({
                "id": args.id, "link": reference.link, "path": reference.dest, "image": reference.image,
                "how": reference.how.as_str(), "in": if args.comment { "comment" } else { "description" },
            })
        );
        return Ok(());
    }
    let said = match reference.how {
        How::Imported => format!("imported as {}", reference.dest),
        How::Reused => format!("{} is already in the brain: reused", reference.dest),
        How::Referenced => format!("{} is in the project: referenced where it is", reference.dest),
        How::Url => "linked".to_string(),
    };
    eprintln!("#{}: {said}, in the {}", args.id, if args.comment { "new comment" } else { "description" });
    println!("{}", reference.link);
    Ok(())
}
