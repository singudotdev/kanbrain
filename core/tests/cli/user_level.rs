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
