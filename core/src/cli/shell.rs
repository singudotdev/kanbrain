//! A small reader of the Bash command lines an agent's hooks see (`tool_input.command` of the Bash tool, see
//! [Claude Code hooks](https://code.claude.com/docs/en/hooks) and [Codex hooks](https://developers.openai.com/codex/hooks)),
//! in the order they run: what [`super::hook`] needs to tell whether a line starts a task before it changes the
//! repository (`kb start 7 && git commit`), and whether it writes a file of the project through the shell (`sed -i`,
//! `>`, `>>`, `tee`). It is not a shell: quotes, escapes, here-documents and the operators that separate commands
//! are read; variables, substitutions and globs are not. A line it can't read well loses a refusal, never a
//! command: the hooks that use it only refuse what it finds.

/// One command of a line: its words, and the files its redirections write.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Command {
    /// The words, quotes taken out, as the shell would pass them.
    pub words: Vec<String>,
    /// The targets of `>`, `>>`, `>|`, `&>` and `<>`, which write a file (`>&2` and `2>&1` don't).
    pub writes: Vec<String>,
}

/// What a command line does that the hooks care about, in the order it happens.
#[derive(Debug, PartialEq, Eq)]
pub enum Item {
    /// `kb start ID` or `kb add --start`: the session takes a task.
    Start(Claim),
    /// A `git` subcommand that commits, pushes or otherwise rewrites history.
    Git,
    /// A file the shell writes: the path as written.
    Write(String),
}

/// The task a `kb` command starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// `kb start ID`.
    Id(u32),
    /// `kb add --start TITLE`: its id isn't known before it runs.
    New,
}

/// Words that run what follows them.
const WRAPPERS: [&str; 7] = ["sudo", "env", "command", "exec", "time", "nohup", "nice"];
/// Shells, whose `-c` argument is a command line of its own.
pub const SHELLS: [&str; 6] = ["sh", "bash", "zsh", "dash", "fish", "ksh"];

/// The commands of `line`, in order.
pub fn commands(line: &str) -> Vec<Command> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut cur = Command::default();
    let mut heredocs: Vec<String> = Vec::new();
    let mut i = 0;
    // Every step moves on by at least a character, so there are no more steps than characters.
    for _ in 0..chars.len() {
        if i >= chars.len() {
            break;
        }
        match chars[i] {
            ' ' | '\t' | '\r' => i += 1,
            '\\' if chars.get(i + 1) == Some(&'\n') => i += 2,
            '\n' => {
                out.push(std::mem::take(&mut cur));
                i += 1;
                // A here-document's body is text, not commands.
                for delimiter in heredocs.drain(..) {
                    i += heredoc_len(&chars[i..], &delimiter);
                }
            }
            ';' | '|' | '(' | ')' | '`' => {
                out.push(std::mem::take(&mut cur));
                i += 1;
            }
            '&' if chars.get(i + 1) != Some(&'>') => {
                out.push(std::mem::take(&mut cur));
                i += 1;
            }
            '#' => i += chars[i..].iter().take_while(|&&c| c != '\n').count(),
            '<' | '>' | '&' => redirect(&chars, &mut i, &mut cur, &mut heredocs),
            _ => {
                let word = read_word(&chars, &mut i);
                // `2>file`: the digits are the descriptor, not an argument.
                if matches!(chars.get(i), Some('<' | '>'))
                    && !word.is_empty()
                    && word.chars().all(|c| c.is_ascii_digit())
                {
                    continue;
                }
                cur.words.push(word);
            }
        }
    }
    out.push(cur);
    out.retain(|c| !c.words.is_empty() || !c.writes.is_empty());
    out
}

/// How many characters a here-document's body takes from `rest`: its lines up to and with the one that is `delimiter`
/// (all of them if none is).
fn heredoc_len(rest: &[char], delimiter: &str) -> usize {
    let mut taken = 0;
    for line in rest.split(|&c| c == '\n') {
        taken += line.len() + 1;
        if line.iter().collect::<String>().trim() == delimiter {
            break;
        }
    }
    taken.min(rest.len())
}

/// A word from `i`: up to whitespace or an operator, with its quotes and escapes taken out.
fn read_word(chars: &[char], i: &mut usize) -> String {
    let mut word = String::new();
    while let Some(&c) = chars.get(*i) {
        match c {
            ' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' | '<' | '>' | '(' | ')' | '`' => break,
            '\'' => {
                *i += 1;
                while let Some(&q) = chars.get(*i) {
                    *i += 1;
                    if q == '\'' {
                        break;
                    }
                    word.push(q);
                }
            }
            '"' => {
                *i += 1;
                while let Some(&q) = chars.get(*i) {
                    *i += 1;
                    match q {
                        '"' => break,
                        '\\' if chars.get(*i).is_some() => {
                            word.push(chars[*i]);
                            *i += 1;
                        }
                        _ => word.push(q),
                    }
                }
            }
            '\\' if chars.get(*i + 1) == Some(&'\n') => *i += 2,
            // An escape, or the folder separator of a Windows path (`C:\Users\me\kb.exe`).
            '\\' if chars.get(*i + 1).is_some_and(|n| " \t\n;|&<>()'\"\\$`".contains(*n)) => {
                word.push(chars[*i + 1]);
                *i += 2;
            }
            _ => {
                word.push(c);
                *i += 1;
            }
        }
    }
    word
}

/// What a redirection operator does with its target.
#[derive(Clone, Copy)]
enum Op {
    /// Writes the file it names.
    Writes,
    /// Duplicates a descriptor (`2>&1`, `>&-`, `<&3`); the flag says whether a file name after it is written (`>&file`).
    Dup(bool),
    /// Starts a here-document, the target being its delimiter.
    Heredoc,
    /// Reads (`<`, `<<<`).
    Reads,
}

/// Reads the redirection at `i` (`>`, `>>`, `>|`, `>&`, `&>`, `<`, `<<`, `<<-`, `<<<`, `<&`, `<>`) and its target.
fn redirect(chars: &[char], i: &mut usize, cur: &mut Command, heredocs: &mut Vec<String>) {
    // The operator: the longest of these that starts at `i`, with what it does.
    const OPERATORS: [(&str, Op); 12] = [
        ("&>>", Op::Writes),
        ("&>", Op::Writes),
        (">>", Op::Writes),
        (">|", Op::Writes),
        (">&", Op::Dup(true)),
        (">", Op::Writes),
        ("<<<", Op::Reads),
        ("<<-", Op::Heredoc),
        ("<<", Op::Heredoc),
        ("<&", Op::Dup(false)),
        ("<>", Op::Writes),
        ("<", Op::Reads),
    ];
    let ahead: String = chars[*i..].iter().take(3).collect();
    let (operator, op) =
        OPERATORS.iter().find(|(text, _)| ahead.starts_with(text)).copied().unwrap_or(("<", Op::Reads));
    *i += operator.len();
    let blanks = chars[*i..].iter().take_while(|c| matches!(c, ' ' | '\t')).count();
    *i += blanks;
    let (writes, dup, heredoc) = match op {
        Op::Writes => (true, false, false),
        Op::Dup(writes) => (writes, true, false),
        Op::Heredoc => (false, false, true),
        Op::Reads => (false, false, false),
    };
    let target = read_word(chars, i);
    if heredoc {
        heredocs.push(target);
    } else if writes && !target.is_empty() && !(dup && (target == "-" || target.chars().all(|c| c.is_ascii_digit()))) {
        cur.writes.push(target);
    }
}

impl Command {
    /// Where the program is among the words: after environment assignments, wrappers (`sudo`, `env`...) and the
    /// options they take.
    fn at(&self) -> Option<usize> {
        self.words.iter().position(|w| !(w.contains('=') || WRAPPERS.contains(&w.as_str()) || w.starts_with('-')))
    }

    /// The program's name (no folder) and its arguments.
    pub fn program(&self) -> Option<(&str, &[String])> {
        let at = self.at()?;
        let word = self.words[at].as_str();
        Some((word.rsplit(['/', '\\']).next().unwrap_or(word), &self.words[at + 1..]))
    }
}

/// What `line` does, in order, as [`Item`]s: each command's own (a `kb` start, a history-changing `git`, a file
/// written by `sed -i` or `tee`), then its redirections'. A shell run with `-c` is read through. `kb` commands never
/// write anything here: they are never refused.
pub fn items(line: &str) -> Vec<Item> {
    let mut found = Vec::new();
    // Where `cd` has moved to, as written: the paths after it are relative to it.
    let mut moved: Option<String> = None;
    let at = |moved: &Option<String>, path: &str| match moved {
        Some(dir) if !path.starts_with(['/', '~']) => format!("{dir}/{path}"),
        _ => path.to_string(),
    };
    for command in commands(line) {
        match command.program() {
            Some((name, args)) if SHELLS.contains(&name) => {
                let inner: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with('-')).collect();
                found.extend(items(&inner.join(" ")));
            }
            Some((name, args)) if is_kb(name) => {
                found.extend(claim(args).map(Item::Start));
                continue;
            }
            Some(("cd", args)) => {
                if let Some(dir) = args.iter().find(|a| !a.starts_with('-')) {
                    moved = Some(at(&moved, dir));
                }
            }
            Some(("git", args)) => {
                if changes_history(args) {
                    found.push(Item::Git);
                }
            }
            Some(("sed", args)) => found.extend(sed_targets(args).into_iter().map(|f| Item::Write(at(&moved, &f)))),
            Some(("tee", args)) => {
                found.extend(args.iter().filter(|a| !a.starts_with('-')).map(|f| Item::Write(at(&moved, f))));
            }
            _ => {}
        }
        found.extend(command.writes.iter().map(|f| Item::Write(at(&moved, f))));
    }
    found
}

/// Whether `name`, a program's name without its folder, is `kb`'s.
pub fn is_kb(name: &str) -> bool {
    matches!(name, "kb" | "kb.exe" | "kanbrain" | "kanbrain.exe")
}

/// The `kb` arguments `args` as a start: `start ID` or `add ... --start`. Not one aimed at another repository of the
/// project (`--project`), whose board isn't this one's.
fn claim(args: &[String]) -> Option<Claim> {
    if args.iter().any(|a| a == "--project") {
        return None;
    }
    let args: Vec<&str> = args.iter().map(String::as_str).filter(|a| *a != "--json").collect();
    match args.as_slice() {
        ["start", id, ..] => id.trim_start_matches('#').parse().ok().map(Claim::Id),
        ["add", rest @ ..] if rest.contains(&"--start") => Some(Claim::New),
        _ => None,
    }
}

/// Whether `git`'s `args` run a subcommand that changes the repository's history.
fn changes_history(args: &[String]) -> bool {
    const SUBCOMMANDS: [&str; 7] = ["commit", "push", "merge", "rebase", "cherry-pick", "am", "revert"];
    let mut rest = args.iter();
    // `git -C DIR -c k=v commit`: options before the subcommand are skipped, with their values.
    while let Some(word) = rest.next() {
        match word.as_str() {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => drop(rest.next()),
            w if w.starts_with('-') => {}
            w => return SUBCOMMANDS.contains(&w),
        }
    }
    false
}

/// The letters of a short-option word (`-ni`: `ni`), up to its first non-letter, which starts an option's attached value.
fn short_flags(arg: &str) -> Option<String> {
    let rest = arg.strip_prefix('-')?;
    Some(rest.chars().take_while(char::is_ascii_alphabetic).collect())
}

/// The files `sed`'s `args` edit in place (`-i`, `-i.bak`, `-ni`, `--in-place`): its operands, except the script when
/// no `-e`, `-f` or `--expression` gave it.
fn sed_targets(args: &[String]) -> Vec<String> {
    let in_place =
        args.iter().any(|a| a.starts_with("--in-place") || short_flags(a).is_some_and(|flags| flags.contains('i')));
    if !in_place {
        return Vec::new();
    }
    let (mut operands, mut scripted) = (Vec::new(), false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let takes_script = match arg.as_str() {
            "--expression" | "--file" => {
                let _ = rest.next();
                true
            }
            a if a.starts_with("--expression=") || a.starts_with("--file=") => true,
            a => {
                // `-e SCRIPT` and `-f FILE`, alone or after other letters (`-ne`), name the next word; with the script
                // attached (`-es/a/b/`) they've taken it already.
                let flags = short_flags(a);
                let ends = flags.as_deref().is_some_and(|f| f.ends_with(['e', 'f']));
                if ends && a.len() == flags.map_or(0, |f| f.len()) + 1 {
                    let _ = rest.next();
                }
                ends
            }
        };
        scripted |= takes_script;
        if !takes_script && (!arg.starts_with('-') || arg.len() == 1) {
            operands.push(arg.clone());
        }
    }
    if !scripted && !operands.is_empty() {
        operands.remove(0);
    }
    operands
}

#[cfg(test)]
#[path = "../../tests/cli/shell.rs"]
mod tests;
