//! `kb init --user` and `kb deinit --user`: kanbrain at the user's level, once for every repository, which is
//! opt-in: it is only ever set up when the person asks (`kb init --user`), or says yes when `kb init` or `kb update` at a
//! terminal, or the app, offer it ([`offer`]; a no is remembered, [`decline`]). Once set up, `kb init --all`, and so
//! `kb update` and the app's update, refresh it ([`refresh`]); never set up, they write nothing here. It writes, in
//! each agent's own folder,
//!
//! - a marked block of a few lines in the user-level instructions file (Claude Code's `CLAUDE.md` in `~/.claude`, or
//!   `$CLAUDE_CONFIG_DIR` ([settings](https://code.claude.com/docs/en/settings)); Codex's `AGENTS.md` in `~/.codex`, or
//!   `$CODEX_HOME` ([AGENTS.md](https://learn.chatgpt.com/docs/agent-configuration/agents-md))) that says to run `kb context`
//!   where the repository has a `.brain/`, and to ignore kanbrain otherwise;
//! - the workflow hooks, in `settings.json` ([hooks](https://code.claude.com/docs/en/hooks)) and `hooks.json`
//!   ([Codex hooks](https://learn.chatgpt.com/docs/hooks)). They print and refuse nothing in a folder with no brain,
//!   and where the project has its own hooks too, the prompt's line is said once ([`super::session`]).
//!
//! Run again it changes nothing; everything else in those files is left as it is, and `deinit --user` takes out only
//! what was added.

use super::claude;
use super::user::Console;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// The file in the app's state folder ([`crate::profile::app_folder`]) that says the person declined the offer: shared by
/// `kb` and the app, so neither asks again. Nothing in it is read, only that it is there.
const DECLINED: &str = "user-level-declined";

/// Starts the block.
const START: &str = "<!-- kanbrain-user:start -->";
/// Ends the block.
const END: &str = "<!-- kanbrain-user:end -->";
/// The block's text between the markers.
const BLOCK: &str = "\
## Project memory: kanbrain

If the repository has a `.brain/` folder, run `kb context` and follow the \"Project memory: kanbrain\" section of its
CLAUDE.md or AGENTS.md: its work goes through `kb` tasks. In any other repository, ignore kanbrain.";

/// The folders of the agents' user-level files: Claude Code's, and Codex's if it has one.
#[derive(Debug, Clone)]
pub struct Homes {
    /// `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
    pub claude: PathBuf,
    /// `$CODEX_HOME`, else `~/.codex`; `None` where it doesn't exist, so a machine without Codex gets no folder.
    pub codex: Option<PathBuf>,
}

impl Homes {
    /// The folders as the environment names them.
    pub fn from_env() -> Result<Self> {
        Self::resolve(dirs::home_dir().as_deref(), |name| std::env::var_os(name))
    }

    /// The folders for the home folder `home` and the variables `var` reads: an absolute `CLAUDE_CONFIG_DIR` or
    /// `CODEX_HOME` wins over the folder in the home.
    fn resolve(home: Option<&Path>, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Result<Self> {
        let pick = |name: &str, folder: &str| match var(name).map(PathBuf::from).filter(|p| p.is_absolute()) {
            Some(dir) => Ok(dir),
            None => home.map(|home| home.join(folder)).context("no home folder: set HOME"),
        };
        let claude = pick("CLAUDE_CONFIG_DIR", ".claude")?;
        let codex = pick("CODEX_HOME", ".codex")?;
        Ok(Self { claude, codex: codex.is_dir().then_some(codex) })
    }
}

/// One thing `init` did, or found done: whether it changed a file, and the line that says it.
struct Line {
    /// Whether a file was written.
    changed: bool,
    /// What to say.
    text: String,
}

/// Writes the block and the hooks in each agent's folder, and says what it did and what it found done.
fn apply(homes: &Homes) -> Result<Vec<Line>> {
    let mut done = Vec::new();
    let mut targets = vec![(&homes.claude, "CLAUDE.md", &claude::USER_CLAUDE)];
    targets.extend(homes.codex.iter().map(|dir| (dir, "AGENTS.md", &claude::USER_CODEX)));
    for (dir, file, target) in targets {
        let path = dir.join(file);
        let before = read(&path)?;
        let after = with_block(&before);
        if after == before {
            done.push(Line { changed: false, text: format!("{} already has kanbrain's block", path.display()) });
        } else {
            crate::store::write_file(&path, &after)?;
            done.push(Line { changed: true, text: format!("wrote kanbrain's block in {}", path.display()) });
        }
        let (change, edited) = claude::add_to(dir, target)?;
        let settings = dir.join(target.settings);
        let written = change == claude::Change::Written;
        let text = if written {
            format!("added kanbrain's hooks to {}", settings.display())
        } else {
            format!("{} already has kanbrain's hooks", settings.display())
        };
        done.push(Line { changed: written, text });
        done.extend(edited.iter().map(|hook| Line {
            changed: false,
            text: format!(
                "{}: a hook for {} runs `{}`, which looks like kanbrain's `{}`: kanbrain added none beside it",
                settings.display(),
                hook.event,
                hook.command,
                hook.hook
            ),
        }));
    }
    Ok(done)
}

/// `kb init --user`: the block and the hooks in each agent's folder. Returns what it did, one line each.
pub fn init(homes: &Homes) -> Result<Vec<String>> {
    Ok(apply(homes)?.into_iter().map(|line| line.text).collect())
}

/// Whether kanbrain is set up at user level: the block is in the user-level `CLAUDE.md`, or in Codex's `AGENTS.md`.
/// A file that can't be read counts as without it.
pub fn installed(homes: &Homes) -> bool {
    let has = |dir: &Path, file: &str| read(&dir.join(file)).is_ok_and(|text| locate(&text).is_some());
    has(&homes.claude, "CLAUDE.md") || homes.codex.as_deref().is_some_and(|dir| has(dir, "AGENTS.md"))
}

/// What `kb init --all` and so `kb update`, and the app's update, do at user level: once it is set up ([`installed`]),
/// brings the block and the hooks up to this version, as [`init`] writes them, and says what changed (nothing, if
/// they already were); where it isn't, nothing is read or written beyond that check.
pub fn refresh(homes: &Homes) -> Result<Vec<String>> {
    if !installed(homes) {
        return Ok(Vec::new());
    }
    Ok(apply(homes)?.into_iter().filter(|line| line.changed).map(|line| line.text).collect())
}

/// [`refresh`], as the lines `kb init --all` prints for the user-level setup, which always say what became of it:
/// not set up (and whether the person declined it, in the state `folder`), already up to date, or refreshed with
/// what changed, one indented line each.
pub fn refresh_report(homes: &Homes, folder: Option<&Path>) -> Result<Vec<String>> {
    if !installed(homes) {
        let why = if folder.is_some_and(declined) { "you declined it" } else { "not asked yet" };
        return Ok(vec![format!(
            "User-level setup: not set up ({why}); `kb init --user` sets it up for every repository"
        )]);
    }
    let changed = refresh(homes)?;
    if changed.is_empty() {
        return Ok(vec!["User-level setup: already up to date".to_string()]);
    }
    let mut lines = vec!["User-level setup: refreshed".to_string()];
    lines.extend(changed.into_iter().map(|line| format!("  - {line}")));
    Ok(lines)
}

/// Whether the person said no to [`offer`], in the state `folder`.
pub fn declined(folder: &Path) -> bool {
    folder.join(DECLINED).is_file()
}

/// Remembers in the state `folder`, made if missing, that the person declined: nothing asks again. `kb init --user`
/// and the app's commands still set it up any time.
pub fn decline(folder: &Path) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(folder.join(DECLINED), "declined: kb init --user sets up kanbrain at user level any time\n")
}

/// Whether to offer the setup: not set up, not declined before, and a `folder` to remember a no in (without one the
/// question would come back every time).
pub fn offerable(homes: &Homes, folder: Option<&Path>) -> bool {
    folder.is_some_and(|folder| !declined(folder) && !installed(homes))
}

/// What the question says, which the command line and the app both give: what is written, where, and how to undo it.
pub const EXPLANATION: &str = "\
Also set up kanbrain for all your agents (user level)? It writes a 3-line block in ~/.claude/CLAUDE.md (or \
$CLAUDE_CONFIG_DIR) and, if you use Codex, ~/.codex/AGENTS.md (or $CODEX_HOME), plus the workflow hooks in \
~/.claude/settings.json and ~/.codex/hooks.json, so every repository with a .brain/ follows kanbrain; they do nothing \
elsewhere. Undo with `kb deinit --user`; `kb update` keeps them current.";

/// What [`offer`] came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Offered {
    /// Not asked: no person at a terminal, already set up or declined, or nowhere to remember a no.
    Skipped,
    /// The person said yes, and it was set up: what it did, as [`init`] says it.
    Accepted(Vec<String>),
    /// The person said no (or nothing), remembered.
    Declined,
}

/// The offer `kb init` and `kb update` make at a terminal: once, if [`offerable`], and only when `interactive`, which
/// the caller says is true for a person at a terminal on stdin and stdout, and for no one else (pipes, CI, installers,
/// hooks, agents). `y` or `yes` (any case) sets it up as `kb init --user` does; anything else, Enter included,
/// remembers the no in `folder`, and `kb init --user` still sets it up. Without `interactive` nothing is asked and
/// nothing written.
pub fn offer(homes: &Homes, folder: Option<&Path>, console: &mut dyn Console, interactive: bool) -> Result<Offered> {
    let Some(folder) = folder.filter(|folder| interactive && offerable(homes, Some(folder))) else {
        return Ok(Offered::Skipped);
    };
    let answer = console.ask(&format!("{EXPLANATION} [y/N] "))?;
    if matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        return Ok(Offered::Accepted(init(homes)?));
    }
    decline(folder).context("remembering that you declined")?;
    Ok(Offered::Declined)
}

/// Whether the offer may be made: stdin and stdout are a terminal and a person, not an agent, runs the command.
pub fn interactive(console: &dyn Console, stdout_terminal: bool, person: bool) -> bool {
    console.is_terminal() && stdout_terminal && person
}

/// `kb deinit --user`: takes out the block and the hooks `init` wrote, and nothing else. Returns what it did.
pub fn deinit(homes: &Homes) -> Result<Vec<String>> {
    let mut done = Vec::new();
    let mut targets = vec![(&homes.claude, "CLAUDE.md", &claude::USER_CLAUDE)];
    targets.extend(homes.codex.iter().map(|dir| (dir, "AGENTS.md", &claude::USER_CODEX)));
    for (dir, file, target) in targets {
        let path = dir.join(file);
        let before = read(&path)?;
        let after = without_block(&before);
        if after != before {
            if after.trim().is_empty() {
                crate::store::remove_file(&path)?;
                done.push(format!("removed {}: it only held kanbrain's block", path.display()));
            } else {
                crate::store::write_file(&path, &after)?;
                done.push(format!("removed kanbrain's block from {}", path.display()));
            }
        }
        let (change, edited) = claude::remove_from(dir, target)?;
        let settings = dir.join(target.settings);
        match change {
            claude::Change::Written => done.push(format!("removed kanbrain's hooks from {}", settings.display())),
            claude::Change::Removed => {
                done.push(format!("removed {}: it only held kanbrain's hooks", settings.display()));
            }
            claude::Change::Unchanged => {}
        }
        done.extend(edited.iter().map(|hook| {
            format!(
                "{}: a hook for {} runs `{}`, which looks like kanbrain's: remove it yourself",
                settings.display(),
                hook.event,
                hook.command
            )
        }));
    }
    if done.is_empty() {
        done.push("kanbrain wasn't set up at user level: nothing to remove".to_string());
    }
    Ok(done)
}

/// `kb deinit --user` as a person runs it, with the app's state `folder` (if any): [`deinit`], and then remembers a
/// no ([`decline`]), since someone who took it out doesn't want to be offered it again at the next `kb init`.
pub fn remove(homes: &Homes, folder: Option<&Path>) -> Result<Vec<String>> {
    let done = deinit(homes)?;
    if let Some(folder) = folder {
        decline(folder).context("remembering that you took it out")?;
    }
    Ok(done)
}

/// The text of `path`; empty if there is no file. A file it can't read is an error: it would be written over.
fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// `text` with the block: updated where it is, else added at the end after a blank line.
fn with_block(text: &str) -> String {
    let block = format!("{START}\n{BLOCK}\n{END}\n");
    if let Some((start, end)) = locate(text) {
        return format!("{}{block}{}", &text[..start], &text[end..]);
    }
    match text.trim_end_matches('\n') {
        "" => block,
        rest => format!("{rest}\n\n{block}"),
    }
}

/// `text` without the block, and the blank line before it.
fn without_block(text: &str) -> String {
    let Some((start, end)) = locate(text) else { return text.to_string() };
    let before = text[..start].trim_end_matches('\n');
    let after = &text[end..];
    match (before.is_empty(), after.trim().is_empty()) {
        (true, true) => String::new(),
        (true, false) => after.to_string(),
        (false, true) => format!("{before}\n"),
        (false, false) => format!("{before}\n\n{after}"),
    }
}

/// Where the block is in `text`: from its start marker to the line after its end marker.
fn locate(text: &str) -> Option<(usize, usize)> {
    let start = text.find(START)?;
    let end = start + text[start..].find(END)? + END.len();
    let end = if text[end..].starts_with('\n') { end + 1 } else { end };
    Some((start, end))
}

#[cfg(test)]
#[path = "../../tests/cli/user_level.rs"]
mod tests;
