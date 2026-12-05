//! `kb user`, and the checks of the commands only a person runs: `kb user rename`, `kb user delete` and
//! `kb profile NAME`. They change who someone is on the board, so they run only with a terminal on stdin, and ask for
//! the name to be typed before they do anything. An agent has no terminal and is refused, told to ask the person to run
//! it. That is the guard; the agent's instructions and the Bash hook ([`super::hook`]) only remind it.
//!
//! On the same account nothing can fully tell a person from an agent that fakes a terminal: this stops mistakes and the
//! usual agent flow, not a determined one.

use crate::model::{counted, same_name};
use crate::projects::{self, CENTRAL};
use crate::{profile, users};
use anyhow::{Context, Result, bail};
use std::io::{IsTerminal, Write};
use std::path::Path;

/// What `kb user` does, as typed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UserCommand {
    /// `user`: list the users.
    List,
    /// `user add NAME`: make NAME a user.
    Add(String),
    /// `user rename OLD NEW`: rename a user, and every reference to it. Manual.
    Rename(String, String),
    /// `user delete NAME`: take a user out of the list, leaving every reference. Manual.
    Delete(String),
}

impl UserCommand {
    /// Parses the words after `user`.
    pub(super) fn parse(words: Vec<String>) -> Result<Self> {
        let mut words = words.into_iter();
        let command = match words.next().as_deref() {
            None => Self::List,
            Some("add") => Self::Add(words.next().context("user add needs a name")?),
            Some("rename") => {
                let old = words.next().context("user rename needs the user's name and the new one")?;
                Self::Rename(old, words.next().context("user rename needs the user's name and the new one")?)
            }
            Some("delete") => Self::Delete(words.next().context("user delete needs a name")?),
            Some(other) => bail!("unknown user command `{other}`: add, rename or delete, or none to list them"),
        };
        if let Some(extra) = words.next() {
            bail!("unexpected argument `{extra}`");
        }
        Ok(command)
    }

    /// Whether it changes the list of users.
    pub(super) fn writes(&self) -> bool {
        !matches!(self, Self::List)
    }
}

/// Where a person is asked: a terminal, or what stands in for one in tests.
pub trait Console {
    /// Whether stdin is a terminal, a person at a keyboard.
    fn is_terminal(&self) -> bool;
    /// Shows `prompt` and reads one line, without its line end.
    fn ask(&mut self, prompt: &str) -> Result<String>;
}

/// The terminal `kb` runs in.
pub struct Terminal;

impl Console for Terminal {
    fn is_terminal(&self) -> bool {
        std::io::stdin().is_terminal()
    }

    fn ask(&mut self, prompt: &str) -> Result<String> {
        print!("{prompt}");
        std::io::stdout().flush().context("writing the question")?;
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).context("reading the answer")?;
        Ok(line.trim_end_matches(['\r', '\n']).to_string())
    }
}

/// Refuses `command` unless a person is at a terminal: an agent runs without one.
fn need_terminal(console: &dyn Console, command: &str) -> Result<()> {
    if console.is_terminal() {
        return Ok(());
    }
    bail!(
        "`kb {command}` is for a person to run, in a terminal, and refuses without one: ask the user to run it \
         themselves. An agent never does."
    )
}

/// Asks the person to type `name` to confirm `what` (a sentence naming the change), and stops unless they do exactly.
fn confirm(console: &mut dyn Console, what: &str, name: &str) -> Result<()> {
    let answer = console.ask(&format!("{what}\nType {name} to confirm: "))?;
    if answer.trim() != name {
        bail!("not confirmed: nothing changed");
    }
    Ok(())
}

/// Runs `command` for `project` (the name `users` keeps its list under) in the central brain `central`, whose
/// refusals and questions go through `console`; returns what to print. `profile_folder` is the app's, where a renamed
/// user's profile follows its name.
pub fn run(
    command: &UserCommand,
    central: &Path,
    project: &str,
    profile_folder: Option<&Path>,
    console: &mut dyn Console,
) -> Result<String> {
    match command {
        UserCommand::List => {
            let names = users::list(central, project);
            Ok(if names.is_empty() {
                "no users yet: `kb user add NAME`, or the first `--as` or `assign`, makes one".to_string()
            } else {
                names.join("\n")
            })
        }
        UserCommand::Add(name) => {
            let name = crate::model::one_name(name).ok_or_else(|| crate::api::ApiError::BadName(name.clone()))?;
            Ok(if users::add(central, project, &name)? {
                format!("{name} is now a user")
            } else {
                format!("{name} already is a user")
            })
        }
        UserCommand::Delete(name) => {
            need_terminal(console, "user delete")?;
            if !users::has(central, project, name) {
                return Err(crate::api::ApiError::NoUser(name.clone()).into());
            }
            confirm(
                console,
                &format!("Delete the user {name}? Tasks, comments and activity keep the name; only the user goes."),
                name,
            )?;
            users::delete(central, project, name)?;
            Ok(format!("deleted the user {name}: what names them is as it was"))
        }
        UserCommand::Rename(old, new) => {
            need_terminal(console, "user rename")?;
            let new = users::check_rename(central, project, old, new)?;
            confirm(
                console,
                &format!("Rename the user {old} to {new}, and every task, comment and activity entry that names them?"),
                old,
            )?;
            let changed = users::rename(central, project, old, &new)?;
            if let Some(folder) = profile_folder.filter(|f| profile::read(f).is_some_and(|p| same_name(&p.name, old))) {
                profile::write(folder, &profile::Profile { name: new.clone() })
                    .with_context(|| format!("writing the profile in {}", folder.display()))?;
            }
            Ok(format!("renamed {old} to {new} in {} (the app's profile too, if it was {old})", entries(changed)))
        }
    }
}

/// `1 entry`, `3 entries`.
fn entries(n: usize) -> String {
    counted(n, "entry", "entries")
}

/// Sets the app's profile to `name` as `kb profile NAME` does, after the person typed it to confirm: only with a
/// terminal. `folder` is the app's state folder.
pub fn set_profile(folder: &Path, name: &str, console: &mut dyn Console) -> Result<String> {
    need_terminal(console, "profile NAME")?;
    confirm(console, &format!("Make {name} the app's profile, the person it writes comments as?"), name)?;
    profile::say(folder, Some(name))
}

/// The project whose users `kb` lists on the brain at `dir`: its project's, `central` for the central brain.
pub fn project_of(dir: &Path, central: &Path) -> Result<String> {
    projects::project_of(dir, central).with_context(|| {
        format!("{} isn't a registered project's, nor the {CENTRAL} brain: it has no users (`kb init`)", dir.display())
    })
}

#[cfg(test)]
#[path = "../../tests/cli/user.rs"]
mod tests;
