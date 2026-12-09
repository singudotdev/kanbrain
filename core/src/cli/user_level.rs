//! `kb init --user` and `kb deinit --user`: kanbrain at the user's level, once for every repository, which is
//! opt-in and never part of `kb update` or `kb init --all`. It writes, in each agent's own folder,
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
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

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

/// `kb init --user`: the block and the hooks in each agent's folder. Returns what it did, one line each.
pub fn init(homes: &Homes) -> Result<Vec<String>> {
    let mut done = Vec::new();
    let mut targets = vec![(&homes.claude, "CLAUDE.md", &claude::USER_CLAUDE)];
    targets.extend(homes.codex.iter().map(|dir| (dir, "AGENTS.md", &claude::USER_CODEX)));
    for (dir, file, target) in targets {
        let path = dir.join(file);
        let before = read(&path)?;
        let after = with_block(&before);
        if after == before {
            done.push(format!("{} already has kanbrain's block", path.display()));
        } else {
            crate::store::write_file(&path, &after)?;
            done.push(format!("wrote kanbrain's block in {}", path.display()));
        }
        let (change, edited) = claude::add_to(dir, target)?;
        let settings = dir.join(target.settings);
        done.push(match change {
            claude::Change::Written => format!("added kanbrain's hooks to {}", settings.display()),
            _ => format!("{} already has kanbrain's hooks", settings.display()),
        });
        done.extend(edited.iter().map(|hook| {
            format!(
                "{}: a hook for {} runs `{}`, which looks like kanbrain's `{}`: kanbrain added none beside it",
                settings.display(),
                hook.event,
                hook.command,
                hook.hook
            )
        }));
    }
    Ok(done)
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
