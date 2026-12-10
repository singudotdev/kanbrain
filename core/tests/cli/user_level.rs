use super::*;
use serde_json::{Value, json};

fn homes(root: &Path, codex: bool) -> Homes {
    let claude = root.join(".claude");
    let codex = codex.then(|| root.join(".codex"));
    for dir in std::iter::once(&claude).chain(codex.iter()) {
        fs::create_dir_all(dir).unwrap();
    }
    Homes { claude, codex }
}

fn json_of(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn the_block_is_three_lines_between_markers_of_its_own() {
    assert!(BLOCK.lines().count() <= 4 && BLOCK.len() < 400, "{BLOCK}");
    assert!(BLOCK.contains("`.brain/`") && BLOCK.contains("`kb context`") && BLOCK.contains("ignore kanbrain"));
    // Not the project section's markers: neither finds the other.
    assert!(!START.starts_with("<!-- kanbrain:start") && !END.contains("kanbrain:end"));
}

#[test]
fn init_writes_the_block_and_the_hooks_for_claude_code_and_codex() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), true);
    let said = init(&homes).unwrap();
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(said[0].starts_with("wrote kanbrain's block in ") && said[0].ends_with("CLAUDE.md"), "{said:?}");
    assert!(said[1].starts_with("added kanbrain's hooks to ") && said[1].ends_with("settings.json"), "{said:?}");
    assert!(said[2].ends_with("AGENTS.md") && said[3].ends_with("hooks.json"), "{said:?}");
    let claude = fs::read_to_string(homes.claude.join("CLAUDE.md")).unwrap();
    assert_eq!(claude, format!("{START}\n{BLOCK}\n{END}\n"));
    let agents = fs::read_to_string(homes.codex.as_ref().unwrap().join("AGENTS.md")).unwrap();
    assert_eq!(agents, claude);
    // The workflow hooks, and no `kb context` at the session's start.
    let hooks = json_of(&homes.claude.join("settings.json"));
    let events: Vec<&str> = hooks["hooks"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(events, ["UserPromptSubmit", "Stop", "PreToolUse"]);
    let commands = |event: &str| -> Vec<String> {
        hooks["hooks"][event]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["hooks"][0]["command"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(commands("PreToolUse"), ["kb hook edit", "kb hook tool"]);
    assert_eq!(commands("Stop"), ["kb hook stop"]);
    assert_eq!(commands("UserPromptSubmit"), ["kb hook prompt"]);
    let codex = json_of(&homes.codex.as_ref().unwrap().join("hooks.json"));
    assert_eq!(codex["hooks"]["PreToolUse"][0]["matcher"], "apply_patch");
    assert_eq!(codex["hooks"]["PreToolUse"][1]["hooks"][0]["command"], "kb hook tool --codex");
    assert!(codex["hooks"].get("SessionStart").is_none());
}

#[test]
fn init_again_changes_nothing_and_keeps_everything_else() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), false);
    let md = homes.claude.join("CLAUDE.md");
    fs::write(&md, "# Mine\n\nI like tabs.\n").unwrap();
    let settings = homes.claude.join("settings.json");
    fs::write(&settings, r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"mine"}]}]}}"#)
        .unwrap();
    init(&homes).unwrap();
    let (md_once, settings_once) = (fs::read_to_string(&md).unwrap(), fs::read_to_string(&settings).unwrap());
    assert!(md_once.starts_with("# Mine\n\nI like tabs.\n\n<!-- kanbrain-user:start -->\n"), "{md_once}");
    let kept = json_of(&settings);
    assert_eq!(kept["model"], "opus");
    assert_eq!(kept["hooks"]["Stop"][0]["hooks"][0]["command"], "mine");
    assert_eq!(kept["hooks"]["Stop"][1]["hooks"][0]["command"], "kb hook stop");

    let said = init(&homes).unwrap();
    assert!(said[0].ends_with("CLAUDE.md already has kanbrain's block"), "{said:?}");
    assert!(said[1].ends_with("settings.json already has kanbrain's hooks"), "{said:?}");
    assert_eq!(fs::read_to_string(&md).unwrap(), md_once);
    assert_eq!(fs::read_to_string(&settings).unwrap(), settings_once);
    assert!(!root.path().join(".codex").exists(), "no folder made for an agent that isn't there");
}

#[test]
fn a_block_of_an_older_text_is_replaced_in_place() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), false);
    let md = homes.claude.join("CLAUDE.md");
    fs::write(&md, format!("top\n\n{START}\nold text\n{END}\n\nbottom\n")).unwrap();
    init(&homes).unwrap();
    assert_eq!(fs::read_to_string(&md).unwrap(), format!("top\n\n{START}\n{BLOCK}\n{END}\n\nbottom\n"));
}

#[test]
fn deinit_takes_out_exactly_what_init_wrote() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), true);
    let md = homes.claude.join("CLAUDE.md");
    fs::write(&md, "# Mine\n").unwrap();
    let settings = homes.claude.join("settings.json");
    fs::write(&settings, r#"{"model":"opus"}"#).unwrap();
    init(&homes).unwrap();
    let said = deinit(&homes).unwrap();
    assert_eq!(fs::read_to_string(&md).unwrap(), "# Mine\n");
    assert_eq!(json_of(&settings), json!({ "model": "opus" }));
    // Codex's files held only kanbrain's, so they go; the folder stays, it is Codex's.
    assert!(!homes.codex.as_ref().unwrap().join("AGENTS.md").exists());
    assert!(!homes.codex.as_ref().unwrap().join("hooks.json").exists());
    assert!(
        said.iter().any(|l| l.starts_with("removed kanbrain's block from ") && l.ends_with("CLAUDE.md")),
        "{said:?}"
    );
    assert!(said.iter().any(|l| l.starts_with("removed kanbrain's hooks from ")), "{said:?}");
    assert!(said.iter().any(|l| l.starts_with("removed ") && l.contains("AGENTS.md: it only held")), "{said:?}");
    assert!(said.iter().any(|l| l.starts_with("removed ") && l.contains("hooks.json: it only held")), "{said:?}");
    let again = deinit(&homes).unwrap();
    assert_eq!(again, ["kanbrain wasn't set up at user level: nothing to remove"]);
}

#[test]
fn deinit_leaves_a_users_own_hook_and_says_a_look_alike_stays() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), false);
    let settings = homes.claude.join("settings.json");
    fs::write(&settings, r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"env FOO=1 kb hook stop"}]}]}}"#)
        .unwrap();
    let said = init(&homes).unwrap();
    assert!(
        said.iter().any(|l| l.contains("looks like kanbrain's `kb hook stop`: kanbrain added none beside it")),
        "{said:?}"
    );
    let said = deinit(&homes).unwrap();
    assert!(said.iter().any(|l| l.contains("which looks like kanbrain's: remove it yourself")), "{said:?}");
    assert_eq!(json_of(&settings)["hooks"]["Stop"][0]["hooks"][0]["command"], "env FOO=1 kb hook stop");
}

#[test]
fn a_file_that_cant_be_read_is_not_written_over() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), false);
    fs::write(homes.claude.join("CLAUDE.md"), [0xff, 0xfe, 0x00]).unwrap();
    assert!(init(&homes).unwrap_err().to_string().contains("reading "));
    assert_eq!(fs::read(homes.claude.join("CLAUDE.md")).unwrap(), [0xff, 0xfe, 0x00]);
    assert!(deinit(&homes).is_err());
}

#[test]
fn the_block_goes_in_and_comes_out_with_the_text_around_it_whole() {
    assert_eq!(with_block(""), format!("{START}\n{BLOCK}\n{END}\n"));
    assert_eq!(with_block("a\n\n\n"), format!("a\n\n{START}\n{BLOCK}\n{END}\n"));
    let with = with_block("a");
    assert_eq!(without_block(&with), "a\n");
    assert_eq!(without_block(&format!("{START}\nx\n{END}\n")), "");
    assert_eq!(without_block(&format!("{START}\nx\n{END}\nafter\n")), "after\n");
    assert_eq!(without_block(&format!("before\n\n{START}\nx\n{END}\nafter\n")), "before\n\nafter\n");
    assert_eq!(without_block("nothing\n"), "nothing\n");
    // An end marker with nothing after it, and a start with no end (left alone).
    assert_eq!(without_block(&format!("a\n{START}\nx\n{END}")), "a\n");
    assert_eq!(without_block(&format!("{START}\nunclosed\n")), format!("{START}\nunclosed\n"));
    assert_eq!(locate(&format!("{START}\nx\n{END}\nz")), Some((0, START.len() + 3 + END.len() + 1)));
}

#[test]
fn the_folders_follow_the_environment_variables_and_the_home() {
    let (home, claude, codex) =
        (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let from = |home: &Path, vars: &[(&str, &Path)]| {
        Homes::resolve(Some(home), |name| vars.iter().find(|(n, _)| *n == name).map(|(_, p)| p.as_os_str().to_owned()))
    };
    let plain = from(home.path(), &[]).unwrap();
    assert_eq!(plain.claude, home.path().join(".claude"));
    assert_eq!(plain.codex, None, "no ~/.codex: none made");
    fs::create_dir(home.path().join(".codex")).unwrap();
    assert_eq!(from(home.path(), &[]).unwrap().codex, Some(home.path().join(".codex")));
    let set = from(home.path(), &[("CLAUDE_CONFIG_DIR", claude.path()), ("CODEX_HOME", codex.path())]).unwrap();
    assert_eq!((set.claude, set.codex), (claude.path().to_path_buf(), Some(codex.path().to_path_buf())));
    // A relative one is not taken.
    let relative =
        Homes::resolve(Some(home.path()), |name| (name == "CLAUDE_CONFIG_DIR").then(|| "relative/dir".into())).unwrap();
    assert_eq!(relative.claude, home.path().join(".claude"));
    assert!(Homes::resolve(None, |_| None).is_err(), "no home, and no variable");
}

/// A console that answers from a list and notes what it was asked.
struct Asked {
    terminal: bool,
    answers: Vec<&'static str>,
    prompts: Vec<String>,
}

impl Asked {
    fn with(answers: &[&'static str]) -> Self {
        Self { terminal: true, answers: answers.to_vec(), prompts: Vec::new() }
    }
}

impl Console for Asked {
    fn is_terminal(&self) -> bool {
        self.terminal
    }

    fn ask(&mut self, prompt: &str) -> Result<String> {
        self.prompts.push(prompt.to_string());
        Ok(self.answers.remove(0).to_string())
    }
}

#[test]
fn installed_is_the_block_in_either_agents_file() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), true);
    assert!(!installed(&homes));
    // Hooks and other text alone are not it.
    fs::write(homes.claude.join("CLAUDE.md"), "my notes\n").unwrap();
    assert!(!installed(&homes));
    let codex = homes.codex.clone().unwrap();
    fs::write(codex.join("AGENTS.md"), with_block("")).unwrap();
    assert!(installed(&homes), "Codex's alone");
    fs::remove_file(codex.join("AGENTS.md")).unwrap();
    fs::write(homes.claude.join("CLAUDE.md"), with_block("my notes\n")).unwrap();
    assert!(installed(&homes), "Claude Code's alone");
    let without_codex = Homes { codex: None, ..homes };
    assert!(installed(&without_codex));
    deinit(&without_codex).unwrap();
    assert!(!installed(&without_codex));
}

#[test]
fn refresh_touches_nothing_until_it_is_set_up_and_then_brings_it_up_to_date() {
    let root = tempfile::tempdir().unwrap();
    let homes = homes(root.path(), true);
    fs::write(homes.claude.join("CLAUDE.md"), "my notes\n").unwrap();
    assert_eq!(refresh(&homes).unwrap(), Vec::<String>::new());
    assert_eq!(fs::read_to_string(homes.claude.join("CLAUDE.md")).unwrap(), "my notes\n");
    assert!(!homes.claude.join("settings.json").exists() && !homes.codex.clone().unwrap().join("hooks.json").exists());
    init(&homes).unwrap();
    // Up to date: nothing to say.
    assert_eq!(refresh(&homes).unwrap(), Vec::<String>::new());
    // An older block and a missing hook come back, the rest stays.
    let path = homes.claude.join("CLAUDE.md");
    let old = fs::read_to_string(&path).unwrap().replace("ignore kanbrain", "ignore it");
    fs::write(&path, &old).unwrap();
    fs::write(homes.claude.join("settings.json"), r#"{"model":"opus"}"#).unwrap();
    let said = refresh(&homes).unwrap();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("wrote kanbrain's block in ") && said[1].starts_with("added kanbrain's hooks to "));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.starts_with("my notes\n\n") && text.contains("ignore kanbrain"), "{text}");
    let settings = json_of(&homes.claude.join("settings.json"));
    assert_eq!(settings["model"], "opus");
    assert!(settings["hooks"]["Stop"].is_array());
    // Taken out, nothing refreshes it.
    deinit(&homes).unwrap();
    assert_eq!(refresh(&homes).unwrap(), Vec::<String>::new());
    assert!(!path.exists() || !installed(&homes));
    assert!(
        !homes.claude.join("settings.json").exists()
            || !json_of(&homes.claude.join("settings.json"))["hooks"].is_object()
    );
}

#[test]
fn a_no_is_remembered_in_the_state_folder_and_nowhere_else() {
    let state = tempfile::tempdir().unwrap();
    let folder = state.path().join("kanbrain-app");
    assert!(!declined(&folder));
    decline(&folder).unwrap();
    assert!(declined(&folder));
    assert!(folder.join("user-level-declined").is_file());
    assert!(!declined(state.path()), "another folder");
}

#[test]
fn the_offer_is_for_what_isnt_set_up_nor_declined_and_has_somewhere_to_remember() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let homes = homes(root.path(), false);
    assert!(offerable(&homes, Some(state.path())));
    assert!(!offerable(&homes, None), "no folder to remember a no in");
    decline(state.path()).unwrap();
    assert!(!offerable(&homes, Some(state.path())), "declined");
    let other = tempfile::tempdir().unwrap();
    init(&homes).unwrap();
    assert!(!offerable(&homes, Some(other.path())), "set up");
}

#[test]
fn a_yes_sets_it_up_as_init_does_and_the_question_says_what_where_and_how_to_undo() {
    for answer in ["y", "Y", "yes", " YES "] {
        let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let homes = homes(root.path(), true);
        let mut console = Asked::with(&[answer]);
        let offered = offer(&homes, Some(state.path()), &mut console, true).unwrap();
        let Offered::Accepted(lines) = offered else { panic!("{answer}: {offered:?}") };
        assert_eq!(lines.len(), 4, "{answer}: {lines:?}");
        assert!(
            lines[0].starts_with("wrote kanbrain's block in ") && lines[1].starts_with("added kanbrain's hooks to ")
        );
        assert!(installed(&homes), "{answer}");
        assert!(!declined(state.path()), "{answer}: nothing is remembered for a yes");
        assert_eq!(console.prompts.len(), 1);
        let prompt = &console.prompts[0];
        for part in
            ["3-line block", "CLAUDE.md", "AGENTS.md", "settings.json", "hooks.json", "kb deinit --user", "[y/N] "]
        {
            assert!(prompt.contains(part), "{part}: {prompt}");
        }
    }
}

#[test]
fn anything_but_yes_declines_and_remembers_it_so_nothing_asks_again() {
    for answer in ["", "n", "N", "no", "yep", "ye", "y es", "  "] {
        let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let homes = homes(root.path(), true);
        let mut console = Asked::with(&[answer]);
        assert_eq!(offer(&homes, Some(state.path()), &mut console, true).unwrap(), Offered::Declined, "{answer:?}");
        assert!(!installed(&homes) && !homes.claude.join("settings.json").exists(), "{answer:?}: nothing written");
        assert!(declined(state.path()), "{answer:?}");
        // Asked once: the second time it asks nothing (the console would panic on a second answer).
        assert_eq!(offer(&homes, Some(state.path()), &mut console, true).unwrap(), Offered::Skipped);
        assert_eq!(console.prompts.len(), 1);
    }
}

#[test]
fn nothing_is_asked_or_written_without_a_person_at_a_terminal() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let homes = homes(root.path(), true);
    let mut console = Asked::with(&["y"]);
    assert_eq!(offer(&homes, Some(state.path()), &mut console, false).unwrap(), Offered::Skipped);
    assert_eq!(offer(&homes, None, &mut console, true).unwrap(), Offered::Skipped, "nowhere to remember");
    assert_eq!(console.prompts, Vec::<String>::new());
    assert!(!installed(&homes) && !declined(state.path()));
    assert!(!homes.claude.join("settings.json").exists() && !homes.claude.join("CLAUDE.md").exists());
    // Set up already: not asked either.
    init(&homes).unwrap();
    assert_eq!(offer(&homes, Some(state.path()), &mut console, true).unwrap(), Offered::Skipped);
    assert_eq!(console.prompts, Vec::<String>::new());
}

#[test]
fn only_a_person_on_a_terminal_in_and_out_is_interactive() {
    let terminal = Asked::with(&[]);
    let pipe = Asked { terminal: false, ..Asked::with(&[]) };
    assert!(interactive(&terminal, true, true));
    assert!(!interactive(&pipe, true, true), "stdin is a pipe");
    assert!(!interactive(&terminal, false, true), "stdout is a pipe");
    assert!(!interactive(&terminal, true, false), "an agent, even where a terminal is");
}

#[test]
fn removing_it_by_hand_is_remembered_as_a_no_and_stops_the_refresh() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let homes = homes(root.path(), false);
    init(&homes).unwrap();
    let said = remove(&homes, Some(state.path())).unwrap();
    assert!(said.iter().any(|line| line.starts_with("removed")), "{said:?}");
    assert!(declined(state.path()) && !installed(&homes));
    assert_eq!(refresh(&homes).unwrap(), Vec::<String>::new());
    assert!(!homes.claude.join("CLAUDE.md").exists());
    // No folder: taken out all the same.
    init(&homes).unwrap();
    remove(&homes, None).unwrap();
    assert!(!installed(&homes));
}

#[test]
fn the_refresh_report_says_what_became_of_the_setup_in_every_case() {
    let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let homes = homes(root.path(), true);
    let not_set_up = |why: &str| {
        vec![format!("User-level setup: not set up ({why}); `kb init --user` sets it up for every repository")]
    };
    assert_eq!(refresh_report(&homes, Some(state.path())).unwrap(), not_set_up("not asked yet"));
    assert_eq!(refresh_report(&homes, None).unwrap(), not_set_up("not asked yet"));
    decline(state.path()).unwrap();
    assert_eq!(refresh_report(&homes, Some(state.path())).unwrap(), not_set_up("you declined it"));
    init(&homes).unwrap();
    assert_eq!(refresh_report(&homes, Some(state.path())).unwrap(), ["User-level setup: already up to date"]);
    let path = homes.claude.join("CLAUDE.md");
    let old = fs::read_to_string(&path).unwrap().replace("ignore kanbrain", "ignore it");
    fs::write(&path, old).unwrap();
    let said = refresh_report(&homes, Some(state.path())).unwrap();
    assert_eq!(said[0], "User-level setup: refreshed");
    assert!(said[1].starts_with("  - wrote kanbrain's block in "), "{said:?}");
}
