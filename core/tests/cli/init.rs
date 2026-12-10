#![expect(deprecated, reason = "what the functions the `_steps` ones replace still say, word for word, is under test")]

use super::*;

/// The marker before 0.9.5, which has no version: what a section an older `kb` wrote starts with.
const START: &str = "<!-- kanbrain:start -->";

#[test]
fn creates_the_brain_and_a_claude_md_when_there_is_none() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let done = init(root.path(), None, None, central.path()).unwrap();
    assert!(root.path().join(".brain").is_dir());
    let claude = fs::read_to_string(root.path().join("CLAUDE.md")).unwrap();
    assert!(claude.starts_with(&start_marker()) && claude.contains("kb context"), "{claude}");
    // Not necessarily the last line: without `kb` on PATH, a warning about it follows.
    assert!(done.iter().any(|line| line.starts_with("created CLAUDE.md")), "{done:?}");
    assert!(!root.path().join("AGENTS.md").exists(), "only one file is created");
}

#[test]
fn adds_to_existing_agent_files_and_updates_in_place() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(root.path().join("CLAUDE.md"), "# Rules\n\nUse tabs.\n").unwrap();
    fs::write(root.path().join("AGENTS.md"), "Be brief.").unwrap();
    init(root.path(), None, None, central.path()).unwrap();
    let claude = fs::read_to_string(root.path().join("CLAUDE.md")).unwrap();
    assert!(
        claude.starts_with(&format!("# Rules\n\nUse tabs.\n\n<!-- kanbrain:start v{VERSION} -->\n## Project memory"))
    );
    assert!(fs::read_to_string(root.path().join("AGENTS.md")).unwrap().contains("## Project memory"));

    // An older section, with text after it, is replaced; the rest stays as it was.
    let old = format!("# Rules\n\n{START}\nold advice\n{END}\n\n## More rules\n");
    fs::write(root.path().join("CLAUDE.md"), old).unwrap();
    let done = init(root.path(), None, None, central.path()).unwrap();
    let claude = fs::read_to_string(root.path().join("CLAUDE.md")).unwrap();
    assert!(!claude.contains("old advice") && claude.ends_with(&format!("{END}\n\n## More rules\n")), "{claude}");
    assert_eq!(claude.matches(START_PREFIX).count(), 1);
    assert!(done.iter().any(|l| l.starts_with("updated CLAUDE.md")), "{done:?}");
    assert!(done.iter().any(|l| l == "AGENTS.md already tells agents about kanbrain"), "{done:?}");
}

#[test]
fn an_agent_file_it_cant_read_is_left_as_it_is() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Latin-1, not UTF-8: read as nothing, it was written over with the section alone.
    let latin1 = b"My notes caf\xe9\nbuild: make\n";
    fs::write(root.path().join("CLAUDE.md"), latin1).unwrap();
    let done = init(root.path(), None, None, central.path()).unwrap();
    assert!(fs::read(root.path().join("CLAUDE.md")).unwrap() == latin1, "written over");
    assert!(done.iter().any(|l| l.starts_with("left CLAUDE.md as it is")), "{done:?}");
}

#[test]
fn an_unclosed_marker_is_left_alone() {
    let text = format!("{START}\nmy notes\n");
    let once = with_section(&text, Agent::Claude, false);
    assert!(once.starts_with(text.trim_end()) && once.ends_with(&format!("{END}\n")));
    assert_eq!(with_section(&once, Agent::Claude, false), once, "and running again doesn't eat it");
}

#[test]
fn the_docs_show_the_section_as_written() {
    // On Windows, git may check the docs out with CRLF line endings.
    let docs = include_str!("../../../docs/agents.md").replace("\r\n", "\n");
    assert!(docs.contains(&format!("```markdown\n{SECTION}\n```")), "docs/agents.md quotes SECTION word for word");
}

#[test]
fn the_docs_show_what_the_codex_text_says_instead() {
    let docs = include_str!("../../../docs/agents.md").replace("\r\n", "\n");
    assert!(docs.contains(&format!("```markdown\n{CODEX_TODO}\n```")), "docs/agents.md quotes {CODEX_TODO}");
}

#[test]
fn the_docs_show_the_docs_links_bullet_as_written() {
    let docs = include_str!("../../../docs/agents.md").replace("\r\n", "\n");
    assert!(docs.contains(&format!("```markdown\n{DOCS_LINKS_BULLET}\n```")), "docs/agents.md quotes the bullet");
}

/// Squeezed to one line, as the hook and `context` print them.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_project_topic_asks_for_the_description_the_hook_and_context_ask_for() {
    // The topic wraps it to the width of its lines; the hook and `context` print it on one.
    assert!(words(super::super::agents_help::text_of("project")).contains(crate::projects::description_scope!()));
}

#[test]
fn the_notes_topic_says_when_to_write_one_and_the_section_leaves_it_to_it() {
    // Squeezed into the decisions bullet, a sentence long, no agent ever wrote one: 0 notes against 10 decisions.
    let notes = words(super::super::agents_help::text_of("notes"));
    assert!(notes.starts_with("Notes: what you learned"));
    assert!(notes.contains("Before you finish a task"), "tied to a moment agents already stop at");
    assert!(notes.contains("`add --note --link ID --body - TITLE`"));
    assert!(!SECTION.contains("--note"), "not in every session's context");
}

#[test]
fn the_section_keeps_the_cycle_and_the_limits() {
    let section = words(SECTION);
    for needle in [
        "`kb context`",
        "`add --start TITLE` (or `start ID`) before changing anything",
        "`comment ID TEXT`",
        "`Done:` what changed, `Checked:` what you ran and its result, `Not checked:` what's left",
        "`done ID`",
        "`park ID`",
        "`ask ID TEXT`, then `kb help agents waiting`; don't guess",
        "`propose ID --body - TITLE`",
        "Never park, finish or move a task you didn't start",
        "`assign` only when asked",
        "Never `kb user delete|rename`, `kb profile NAME`, `kb init --user`, `kb deinit`, `kb project rename|move|remove` or `done --no-evidence`",
        "never edit its files by hand",
        "hooks refuse changes made with no task of yours in Doing",
        "Subagents only do the work and report once it's finished; you run the board",
        "`kb help agents` has the rest",
    ] {
        assert!(section.contains(needle), "the section says {needle}");
    }
    for topic in super::super::agents_help::names() {
        assert!(section.contains(topic), "the section lists the topic {topic}");
    }
    // What it no longer says is in `kb help agents workflow`, so nothing is lost.
    let workflow = words(super::super::agents_help::text_of("workflow"));
    for moved in [
        "**Goal** (what and why, a line or two) and **Done when**",
        "`--tag`",
        "`comment ID --as NAME TEXT`",
        "never joined by `/`",
        "`[title](URL)`",
        "`kb` refuses to write",
        "`--project NAME`",
        "`--no-evidence` is the user's",
        "`kb start 7 && git commit`",
        "A turn you end while a task you started has no comment is held once: `comment ID TEXT`",
        "`kb` commands are never refused, except the ones only the user runs: `kb user delete|rename`, `kb profile NAME`, `kb init --user`, `kb deinit`, `kb project rename|move|remove` and `done --no-evidence`; ask the user to run one, at a terminal",
    ] {
        assert!(workflow.contains(moved), "the workflow topic says {moved}");
    }
    assert!(SECTION.lines().count() <= 24 && SECTION.len() < 2000, "short: it's read in every session");
    assert!(!section.contains("official documentation"), "that one is the user's to turn on");
}

#[test]
fn the_docs_links_bullet_is_in_the_section_only_where_the_brain_turns_it_on() {
    assert_eq!(section_text(Agent::Claude, false), SECTION);
    let with = section_text(Agent::Claude, true);
    assert_eq!(with.lines().count(), SECTION.lines().count() + DOCS_LINKS_BULLET.lines().count() + 1);
    assert!(with.contains(&format!("{DOCS_LINKS_BULLET}\n\n{POINTER}")), "ends the limits, before the pointer");
    assert!(!with.ends_with(DOCS_LINKS_BULLET));
    assert!(with_section("", Agent::Claude, true).contains("official documentation"));
    assert!(!with_section("", Agent::Claude, false).contains("official documentation"));
    // The same bullet is the `documentation` topic's rule.
    let topic = words(super::super::agents_help::text_of("documentation"));
    assert!(topic.contains(words(DOCS_LINKS_BULLET).trim_start_matches("- ")), "{topic}");
}

#[test]
fn init_follows_the_brains_docs_links_setting_and_init_all_refreshes_it() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    init(root.path(), None, None, central.path()).unwrap();
    let read = || fs::read_to_string(root.path().join("CLAUDE.md")).unwrap();
    assert!(!read().contains("official documentation"));

    let store = Store::at(root.path().join(".brain")).unwrap();
    let mut settings = store.load_settings().unwrap();
    settings.docs_links = true;
    store.save_settings(&settings).unwrap();
    let done = init_all(central.path()).unwrap();
    assert!(read().contains(DOCS_LINKS_BULLET) && read().ends_with(&format!("{END}\n")), "{}", read());
    assert!(done.iter().any(|l| l.contains("updated CLAUDE.md")), "{done:?}");

    settings.docs_links = false;
    store.save_settings(&settings).unwrap();
    init(root.path(), None, None, central.path()).unwrap();
    assert!(!read().contains("official documentation"), "taken out again");
}

#[test]
fn registers_the_project_and_joins_repositories_of_the_same_one() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web) = (code.path().join("api"), code.path().join("web"));
    fs::create_dir_all(&api).unwrap();
    fs::create_dir_all(&web).unwrap();
    let done = init(&api, None, None, central.path()).unwrap();
    assert!(done.iter().any(|l| l.starts_with("registered as project `api`")), "{done:?}");
    assert!(done.iter().any(|l| l.starts_with("created project `api`'s card")), "{done:?}");

    // `init shop` moves it to project shop, and the second service joins it.
    init(&api, Some("shop"), None, central.path()).unwrap();
    let done = init(&web, Some("shop"), None, central.path()).unwrap();
    assert!(
        done.iter()
            .any(|l| l == "registered as `shop/web`, a repository of project `shop` with api: they share its card"),
        "{done:?}"
    );
    let repos = projects::load(central.path()).unwrap();
    let labels: Vec<_> = repos.iter().map(|r| r.label(&repos)).collect();
    assert_eq!(labels, ["shop/api", "shop/web"]);
    let api_brain = projects::canonical(&api.join(".brain")).unwrap();
    assert_eq!(projects::read_repo_card(&api_brain).unwrap().project, "shop");
    // Running it again without a name keeps the project the card names.
    init(&web, None, None, central.path()).unwrap();
    assert_eq!(projects::load(central.path()).unwrap().len(), 2);
}

#[test]
fn a_new_repository_named_into_a_project_is_registered_beside_others_rather_than_moved() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web, docs) = (code.path().join("api"), code.path().join("web"), code.path().join("docs"));
    for root in [&api, &web, &docs] {
        fs::create_dir(root).unwrap();
    }
    init(&api, Some("shop"), None, central.path()).unwrap();
    // Another project's repository doesn't make this one a move, and shop's api, still there, isn't said to be gone.
    init(&docs, Some("wiki"), None, central.path()).unwrap();
    let done = init(&web, Some("shop"), None, central.path()).unwrap();
    assert!(done.iter().any(|l| l.starts_with("registered as `shop/web`")), "{done:?}");
    assert!(!done.iter().any(|l| l.contains("is gone")), "{done:?}");
    // Run again, it stays where it is and still brings its agent files up to date.
    fs::write(web.join("CLAUDE.md"), format!("{START}\nold advice\n{END}\n")).unwrap();
    let done = init(&web, Some("shop"), None, central.path()).unwrap();
    assert!(done.iter().any(|l| l.starts_with("updated CLAUDE.md")), "{done:?}");
    let repos = projects::load(central.path()).unwrap();
    assert_eq!(repos.iter().map(|r| r.label(&repos)).collect::<Vec<_>>(), ["shop/api", "wiki", "shop/web"]);
}

#[test]
fn running_init_again_keeps_the_name_given_to_a_repository_of_the_same_project() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = code.path().join("api");
    fs::create_dir(&api).unwrap();
    init(&api, Some("shop"), None, central.path()).unwrap();
    let dir = projects::canonical(&api.join(".brain")).unwrap();
    crate::cli::manage::rename_repo(central.path(), &dir, "backend").unwrap();
    init(&api, None, None, central.path()).unwrap();
    let repos = projects::load(central.path()).unwrap();
    assert_eq!(repos.iter().map(projects::Repo::name).collect::<Vec<_>>(), ["backend"]);
}

#[test]
fn deinit_undoes_init_and_keeps_the_brain() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(root.path().join("AGENTS.md"), "# Rules\n\nBe brief.\n").unwrap();
    init(root.path(), Some("shop"), None, central.path()).unwrap();
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    let dir = projects::canonical(&root.path().join(".brain")).unwrap();
    let done = deinit(&dir, central.path()).unwrap();
    assert_eq!(projects::load(central.path()).unwrap(), [], "{done:?}");
    assert!(projects::read_description(central.path(), "shop").is_empty(), "the last repository takes the card");
    assert_eq!(fs::read_to_string(root.path().join("AGENTS.md")).unwrap(), "# Rules\n\nBe brief.\n");
    assert!(dir.join(projects::PROJECT_FILE).is_file(), "the brain is kept");
    assert!(deinit(&dir, central.path()).is_err(), "only once");
}

#[test]
fn init_and_deinit_tell_of_a_hook_that_looks_like_kanbrains_and_leave_it_as_it_is() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let settings = root.path().join(".claude/settings.local.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let theirs = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"cd /x && '/Users/John Doe/bin/kb' hook stop"}]}]}}"#;
    fs::write(&settings, theirs).unwrap();
    let hook = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap()["hooks"]["Stop"].clone();
    let done = init(root.path(), None, None, central.path()).unwrap();
    let told = ".claude/settings.local.json: a hook for Stop runs `cd /x && '/Users/John Doe/bin/kb' hook stop`, \
                which looks like kanbrain's `kb hook stop`: kanbrain added none beside it; if it's kanbrain's, \
                replace it with `kb hook stop` so kanbrain can update and remove it, and if it isn't, add one running \
                `kb hook stop` for Stop beside it";
    assert!(done.iter().any(|line| line == told), "{done:?}");
    assert!(done.iter().any(|line| line.starts_with("added kanbrain's hooks")), "the others: {done:?}");
    assert_eq!(hook(&fs::read_to_string(&settings).unwrap()), hook(theirs), "no copy beside it");
    let done = init(root.path(), None, None, central.path()).unwrap();
    assert!(done.iter().any(|line| line == told), "told again: {done:?}");
    assert!(!done.iter().any(|line| line.contains("already has kanbrain's hooks")), "not all of them: {done:?}");

    let done = deinit(&root.path().join(".brain").canonicalize().unwrap(), central.path()).unwrap();
    let told = ".claude/settings.local.json: a hook for Stop runs `cd /x && '/Users/John Doe/bin/kb' hook stop`, \
                which looks like kanbrain's `kb hook stop`: kanbrain left it in place; if it's kanbrain's, remove it \
                yourself";
    assert!(done.iter().any(|step| step.line == told), "{done:?}");
    assert!(done.iter().any(|step| step.line.starts_with("removed kanbrain's hooks")), "the others: {done:?}");
    assert_eq!(
        fs::read_to_string(&settings).unwrap().parse::<serde_json::Value>().unwrap(),
        theirs.parse::<serde_json::Value>().unwrap()
    );
}

#[test]
fn deinit_takes_out_hooks_an_older_kanbrain_took_as_its_own_by_their_path() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    init(root.path(), None, None, central.path()).unwrap();
    let settings = root.path().join(".claude/settings.local.json");
    let pathed = fs::read_to_string(&settings).unwrap().replace("\"kb ", "\"/home/josé/.local/bin/kb ");
    fs::write(&settings, pathed).unwrap();
    let done = deinit(&root.path().join(".brain").canonicalize().unwrap(), central.path()).unwrap();
    assert!(done.iter().any(|step| step.line.starts_with("removed .claude/settings.local.json")), "{done:?}");
    assert!(!settings.exists());
}

#[test]
fn a_hook_that_looks_like_kanbrains_is_said_on_one_line() {
    let hook = claude::Edited { event: "Stop", command: "date\n/usr/bin/kb hook stop\r".into(), hook: "kb hook stop" };
    let said = looks_like_kanbrains(&hook, claude::SETTINGS, "kanbrain left it in place");
    assert_eq!(
        said,
        ".claude/settings.local.json: a hook for Stop runs `date\\n/usr/bin/kb hook stop\\r`, which looks like \
         kanbrain's `kb hook stop`: kanbrain left it in place"
    );
}

#[test]
fn deinit_removes_a_claude_md_it_created_and_keeps_a_shared_card() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web) = (code.path().join("api"), code.path().join("web"));
    for root in [&api, &web] {
        fs::create_dir(root).unwrap();
        init(root, Some("shop"), None, central.path()).unwrap();
    }
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    deinit(&web.join(".brain"), central.path()).unwrap();
    assert!(!web.join("CLAUDE.md").exists(), "it only held the section");
    assert_eq!(projects::load(central.path()).unwrap().len(), 1);
    assert!(!projects::read_description(central.path(), "shop").is_empty(), "api still uses the card");
}

#[test]
fn deinit_takes_out_a_repository_whose_folder_is_gone() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = code.path().join("api");
    fs::create_dir(&root).unwrap();
    init(&root, None, None, central.path()).unwrap();
    let dir = projects::canonical(&root.join(".brain")).unwrap();
    fs::remove_dir_all(&root).unwrap();
    let done = deinit(&dir, central.path()).unwrap();
    assert!(done.last().unwrap().line.contains("is gone"), "{done:?}");
    assert_eq!(projects::load(central.path()).unwrap(), []);
}

#[test]
fn the_section_comes_out_with_its_blank_line() {
    let text = "# Rules\n\nUse tabs.\n";
    assert_eq!(without_section(&with_section(text, Agent::Claude, false)), text);
    let between = format!("# Rules\n\n{START}\nold\n{END}\n\n## More\n");
    assert_eq!(without_section(&between), "# Rules\n\n## More\n");
    assert_eq!(without_section("no section\n"), "no section\n");
}

#[test]
fn a_crlf_agent_file_keeps_its_line_endings() {
    // git's core.autocrlf checks files out with CRLF on Windows.
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let path = root.path().join("CLAUDE.md");
    fs::write(&path, "# Rules\r\n\r\nUse tabs.\r\n").unwrap();
    init(root.path(), None, None, central.path()).unwrap();
    let once = fs::read_to_string(&path).unwrap();
    assert!(
        once.starts_with(&format!("# Rules\r\n\r\nUse tabs.\r\n\r\n{}\r\n## Project memory", start_marker())),
        "{once:?}"
    );
    assert_eq!(once.matches('\n').count(), once.matches("\r\n").count(), "every line ends with CRLF");
    assert!(once.ends_with(&format!("{END}\r\n")), "{once:?}");

    let done = init(root.path(), None, None, central.path()).unwrap();
    assert!(done.iter().any(|l| l == "CLAUDE.md already tells agents about kanbrain"), "{done:?}");
    assert_eq!(fs::read_to_string(&path).unwrap(), once, "a second init changes nothing");

    // A section an older kanbrain wrote with LF into it, keeping the CRLF that ended its end marker, comes out
    // CRLF too, with the text after it as it was.
    fs::write(&path, format!("# Rules\r\n\r\n{START}\nold advice\n{END}\n\r\n\r\n## More\r\n")).unwrap();
    init(root.path(), None, None, central.path()).unwrap();
    let mended = fs::read_to_string(&path).unwrap();
    assert_eq!(mended.matches('\n').count(), mended.matches("\r\n").count(), "{mended:?}");
    assert!(mended.ends_with(&format!("{END}\r\n\r\n## More\r\n")), "{mended:?}");
}

#[test]
fn the_section_comes_out_of_a_crlf_file_cleanly() {
    let text = "# Rules\r\n\r\nUse tabs.\r\n";
    assert_eq!(without_section(&with_section(text, Agent::Claude, false)), text);
    let between = format!("# Rules\r\n\r\n{START}\r\nold\r\n{END}\r\n\r\n## More\r\n");
    assert_eq!(without_section(&between), "# Rules\r\n\r\n## More\r\n");
    let first = format!("{START}\r\nold\r\n{END}\r\n\r\n## More\r\n");
    assert_eq!(without_section(&first), "## More\r\n");
    assert_eq!(without_section(&with_section("", Agent::Claude, false)), "");
}

#[test]
fn a_section_an_older_kanbrain_wrote_with_lf_into_a_crlf_file_is_mended() {
    // It replaced the section and kept the `\r\n` after its end marker: `END\n\r\n`.
    let block = format!("{}\r\n{}\r\n{END}\r\n", start_marker(), SECTION.replace('\n', "\r\n"));
    for (damaged, mended) in [
        (format!("{START}\nold\n{END}\n\r\n\r\n## More\r\n"), format!("{block}\r\n## More\r\n")),
        (format!("# Rules\r\n\r\n{START}\nold\n{END}\n\r\n"), format!("# Rules\r\n\r\n{block}")),
        (format!("{START}\nold\n{END}\n\r\n"), block.clone()),
    ] {
        assert_eq!(with_section(&damaged, Agent::Claude, false), mended);
        assert_eq!(with_section(&mended, Agent::Claude, false), mended, "and stays as it is");
    }
}

#[test]
fn a_file_holding_only_a_byte_order_mark_counts_as_empty() {
    let once = with_section("\u{FEFF}", Agent::Claude, false);
    assert_eq!(once, format!("\u{FEFF}{}\n{SECTION}\n{END}\n", start_marker()));
    assert_eq!(without_section(&once), "", "so deinit removes the file");
    let first = format!("\u{FEFF}{START}\nold\n{END}\n\n## More\n");
    assert_eq!(without_section(&first), "\u{FEFF}## More\n");
}

#[test]
fn the_first_line_break_decides_a_mixed_file() {
    assert_eq!(line_break("a\r\nb\nc\n"), "\r\n");
    assert_eq!(line_break("a\nb\r\nc\r\n"), "\n");
    assert_eq!(line_break("no break"), "\n");
    assert_eq!(line_break(""), "\n");
}

#[test]
fn init_says_when_agents_cant_run_kb() {
    let dir = tempfile::tempdir().unwrap();
    let path = |dirs: &[&std::path::Path]| Some(std::env::join_paths(dirs).unwrap());
    assert!(!on_path(path(&[dir.path()]), "kb"));
    std::fs::write(dir.path().join(format!("kb{}", std::env::consts::EXE_SUFFIX)), "").unwrap();
    assert!(on_path(path(&[std::path::Path::new("/nowhere"), dir.path()]), "kb"));
    assert!(!on_path(None, "kb"));
}

#[test]
fn init_all_updates_every_registered_repository_that_has_the_section() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let [api, web, gone] = ["api", "web", "gone"].map(|name| code.path().join(name));
    for root in [&api, &web, &gone] {
        fs::create_dir_all(root).unwrap();
        init(root, Some("shop"), None, central.path()).unwrap();
    }
    // api has an older section; web had it taken out by hand; gone was deleted.
    let old = format!("# Rules\n\n{START}\nold advice\n{END}\n");
    fs::write(api.join("CLAUDE.md"), &old).unwrap();
    fs::write(web.join("CLAUDE.md"), "# Rules\n").unwrap();
    fs::remove_dir_all(&gone).unwrap();

    let done = init_all(central.path()).unwrap();
    assert_eq!(done, ["shop/api: updated CLAUDE.md: the \"Project memory\" section tells agents how to use the brain"]);
    assert!(fs::read_to_string(api.join("CLAUDE.md")).unwrap().contains("## Project memory: kanbrain"));
    assert_eq!(fs::read_to_string(web.join("CLAUDE.md")).unwrap(), "# Rules\n", "left without the section");
    assert_eq!(init_all(central.path()).unwrap(), ["1 repository already had this version's instructions"]);
}

#[test]
fn one_repository_that_cant_be_brought_up_to_date_doesnt_stop_the_others() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let [api, web] = ["api", "web"].map(|name| code.path().join(name));
    for root in [&api, &web] {
        fs::create_dir_all(root).unwrap();
        init(root, Some("shop"), None, central.path()).unwrap();
    }
    fs::write(api.join(".brain").join(crate::migrate::FORMAT_FILE), "abc\n").unwrap();
    let old = format!("# Rules\n\n{START}\nold advice\n{END}\n");
    fs::write(web.join("CLAUDE.md"), &old).unwrap();
    let done = init_all(central.path()).unwrap();
    assert!(done.iter().any(|l| l.starts_with("shop/api: not brought up to date")), "{done:?}");
    assert!(fs::read_to_string(web.join("CLAUDE.md")).unwrap().contains("## Project memory: kanbrain"), "{done:?}");
}

#[test]
fn folders_with_the_same_name_get_distinct_repository_names() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let folder = |path: &str| {
        let root = code.path().join(path);
        fs::create_dir_all(&root).unwrap();
        root
    };
    let labels = || {
        let repos = projects::load(central.path()).unwrap();
        repos.iter().map(|r| r.label(&repos)).collect::<Vec<_>>()
    };
    init(&folder("front/app"), Some("shop"), None, central.path()).unwrap();
    let back = folder("back/app");
    init(&back, Some("shop"), None, central.path()).unwrap();
    assert_eq!(labels(), ["shop/app", "shop/back-app"], "the folder above makes it unique");
    let card = projects::read_repo_card(&back.join(".brain")).unwrap();
    assert_eq!(card.repo.as_deref(), Some("back-app"), "kept on its card");
    let third = folder("other/back/app");
    let refused = init(&third, Some("shop"), Some("app"), central.path()).unwrap_err().to_string();
    assert!(refused.contains("already has a repository named `app`"), "{refused}");
    init(&third, Some("shop"), Some("worker"), central.path()).unwrap();
    assert_eq!(labels(), ["shop/app", "shop/back-app", "shop/worker"]);
    // A folder above whose name links can't hold is made one they can, as the repository's own folder is.
    init(&folder("My Work/app"), Some("shop"), None, central.path()).unwrap();
    assert_eq!(labels().last().unwrap(), "shop/My-Work-app");
}

#[test]
fn init_all_renames_a_project_a_version_before_0_4_0_named_as_no_project_can_be_now() {
    use std::fmt::Write;
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let folders = ["api", "notes", "web", "wiki"].map(|name| code.path().join(name));
    for root in &folders {
        fs::create_dir(root).unwrap();
        init(root, None, None, central.path()).unwrap();
    }
    // Written as those versions did: names starting with `-`, `Central` beside the central brain, and one project's
    // repositories apart.
    let names = ["-shop", "--shop", "Central", "-shop"];
    let mut registry = String::from("# Projects\n\n");
    for (root, name) in folders.iter().zip(names) {
        let dir = projects::canonical(&root.join(".brain")).unwrap();
        writeln!(registry, "- {name}: {}", dir.display()).unwrap();
        let card = projects::read_repo_card(&dir).unwrap();
        projects::write_repo_card(&dir, &projects::RepoCard { project: name.into(), ..card }).unwrap();
    }
    fs::write(central.path().join(projects::REGISTRY_FILE), registry).unwrap();
    for root in [&folders[0], &folders[2]] {
        let refused = init(root, None, None, central.path()).unwrap_err().to_string();
        assert!(refused.contains("`kb init --all` renames such projects"), "kb init says how: {refused}");
    }
    let typed = init(&folders[0], Some("-shop"), None, central.path()).unwrap_err().to_string();
    assert!(typed.starts_with("`-shop` can't be a project name"), "a name typed is refused as typed: {typed}");

    let done = init_all(central.path()).unwrap();
    assert!(
        done.contains(&"renamed project `-shop` to `shop-project`; its repositories and card follow".into()),
        "{done:?}"
    );
    let repos = projects::load(central.path()).unwrap();
    let projects: Vec<_> = repos.iter().map(|r| r.project.as_str()).collect();
    assert_eq!(projects, ["shop-project", "shop", "Central-project", "shop-project"], "{done:?}");
    assert_eq!(projects::read_repo_card(&folders[2].join(".brain")).unwrap().project, "Central-project");
    assert!(!init_all(central.path()).unwrap().iter().any(|l| l.starts_with("renamed")), "once");
    init(&folders[0], None, None, central.path()).expect("and kb init takes it again");
}

#[test]
fn init_all_renames_a_lone_central_project_and_one_with_a_slash() {
    use std::fmt::Write;
    // A lone `\r`: before 0.5.0 a name could have one (`kb init "$(printf 'shop\rapi')"`).
    for name in ["Central", "shop/web", ":", "shop\rapi"] {
        let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let root = code.path().join("api");
        fs::create_dir(&root).unwrap();
        init(&root, None, None, central.path()).unwrap();
        let dir = projects::canonical(&root.join(".brain")).unwrap();
        let mut registry = String::from("# Projects\n\n");
        writeln!(registry, "- {name}: {}", dir.display()).unwrap();
        fs::write(central.path().join(projects::REGISTRY_FILE), registry).unwrap();
        let card = projects::read_repo_card(&dir).unwrap();
        projects::write_repo_card(&dir, &projects::RepoCard { project: name.into(), ..card }).unwrap();

        let done = init_all(central.path()).expect("the only project's name refused is no panic");
        let renamed = &projects::load(central.path()).unwrap()[0].project;
        projects::check_name(renamed).unwrap_or_else(|e| panic!("{name} became {renamed}: {e}, {done:?}"));
    }
}

#[test]
fn a_repository_whose_folder_is_gone_keeps_its_name_from_a_new_one() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (front, back) = (code.path().join("front/app"), code.path().join("back/app"));
    for root in [&front, &back] {
        fs::create_dir_all(root).unwrap();
    }
    init(&front, Some("shop"), None, central.path()).unwrap();
    // On a disk that isn't mounted: it may come back, still registered and named.
    let away = code.path().join("away");
    fs::rename(code.path().join("front"), &away).unwrap();
    let done = init(&back, Some("shop"), None, central.path()).unwrap();
    let repos = projects::load(central.path()).unwrap();
    assert_eq!(repos.iter().map(|r| r.label(&repos)).collect::<Vec<_>>(), ["shop/app", "shop/back-app"]);
    let gone = done.iter().find(|l| l.starts_with("`shop/app`'s folder is gone")).expect("said");
    // Moved here by hand, it takes its name back once the old place is out.
    assert!(gone.contains("then `kb project repo app` here"), "{gone}");
}

#[test]
fn init_all_renames_nothing_in_a_central_brain_a_newer_kanbrain_wrote() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = code.path().join("api");
    fs::create_dir(&api).unwrap();
    init(&api, None, None, central.path()).unwrap();
    let registry = central.path().join(projects::REGISTRY_FILE);
    let old = format!("# Projects\n\n- -shop: {}\n", projects::canonical(&api.join(".brain")).unwrap().display());
    fs::write(&registry, &old).unwrap();
    let newer = crate::migrate::FORMAT + 1;
    fs::write(central.path().join(crate::migrate::FORMAT_FILE), format!("{newer}\n")).unwrap();
    assert!(init_all(central.path()).is_err());
    assert_eq!(fs::read_to_string(&registry).unwrap(), old, "left as that kanbrain wrote it");
}

/// Every file under `root` and what it holds, to tell whether anything in it was written.
fn files_under(root: &Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut files = std::collections::BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                files.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// Makes the brain of the repository at `root` one a newer kanbrain wrote.
fn written_by_a_newer_kanbrain(root: &Path) {
    let newer = crate::migrate::FORMAT + 1;
    fs::write(root.join(PROJECT_DIR).join(crate::migrate::FORMAT_FILE), format!("{newer}\n")).unwrap();
}

#[test]
fn init_all_writes_nothing_into_a_repository_a_newer_kanbrain_wrote() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let [api, web] = ["api", "web"].map(|name| code.path().join(name));
    for root in [&api, &web] {
        fs::create_dir(root).unwrap();
        init(root, Some("shop"), None, central.path()).unwrap();
    }
    // Everything `init --all` would otherwise fix in it: a project named as before 0.4.0 (renamed, with its
    // repositories' cards), a repository name links can't hold, a card on another project's name, an older section
    // in both agent files and hooks to add back.
    let dir = |root: &Path| projects::canonical(&root.join(PROJECT_DIR)).unwrap();
    let registry = format!("# Projects\n\n- -shop: {}\n- -shop: {}\n", dir(&api).display(), dir(&web).display());
    fs::write(central.path().join(projects::REGISTRY_FILE), registry).unwrap();
    let card = |project: &str, repo: Option<&str>| projects::RepoCard {
        project: project.into(),
        repo: repo.map(str::to_string),
        notes: String::new(),
    };
    projects::write_repo_card(&dir(&api), &card("old", Some("My Work-api"))).unwrap();
    projects::write_repo_card(&dir(&web), &card("-shop", None)).unwrap();
    let old = format!("# Rules\n\n{START}\nold advice\n{END}\n");
    for file in ["CLAUDE.md", "AGENTS.md"] {
        fs::write(api.join(file), &old).unwrap();
    }
    fs::write(web.join("CLAUDE.md"), &old).unwrap();
    fs::remove_file(api.join(claude::SETTINGS)).unwrap();
    written_by_a_newer_kanbrain(&api);
    let before = files_under(&api);

    let done = init_all(central.path()).unwrap();
    assert_eq!(files_under(&api), before, "nothing written in it: {done:?}");
    let said: Vec<&String> = done.iter().filter(|l| l.contains("newer kanbrain")).collect();
    assert_eq!(said.len(), 1, "said once: {done:?}");
    assert!(said[0].contains(": left alone: ") && said[0].contains("`kb update`"), "{done:?}");
    let renamed = "renamed project `-shop` to `shop`; its repositories and card follow, but `My Work-api`'s \
                   .brain/project.md, left alone, keeps `-shop` until `kb update`";
    assert!(done.iter().any(|l| l == renamed), "{done:?}");
    // The others are brought up to date, and the project stays one: the registry is the central brain's.
    assert!(fs::read_to_string(web.join("CLAUDE.md")).unwrap().contains("## Project memory: kanbrain"), "{done:?}");
    assert_eq!(projects::read_repo_card(&dir(&web)).unwrap().project, "shop");
    let repos = projects::load(central.path()).unwrap();
    assert!(repos.iter().all(|r| r.project == "shop"), "{repos:?}");
}

#[test]
fn init_all_renames_no_repository_whose_sibling_a_newer_kanbrain_wrote() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let [api, web, docs] = ["api", "web", "docs"].map(|name| code.path().join(name));
    for root in [&api, &web, &docs] {
        fs::create_dir(root).unwrap();
        init(root, Some("shop"), None, central.path()).unwrap();
    }
    // api's name, as a version before 0.4.0 gave it, would be renamed, and web's links to it rewritten.
    let dir = projects::canonical(&api.join(PROJECT_DIR)).unwrap();
    let card = projects::read_repo_card(&dir).unwrap();
    projects::write_repo_card(&dir, &projects::RepoCard { repo: Some("My Api".into()), ..card }).unwrap();
    let old = format!("# Rules\n\n{START}\nold advice\n{END}\n");
    for root in [&api, &web, &docs] {
        fs::write(root.join("CLAUDE.md"), &old).unwrap();
    }
    written_by_a_newer_kanbrain(&web);
    let (before, card) = (files_under(&web), fs::read(dir.join(projects::PROJECT_FILE)).unwrap());

    let done = init_all(central.path()).unwrap();
    assert_eq!(files_under(&web), before, "{done:?}");
    assert_eq!(fs::read(dir.join(projects::PROJECT_FILE)).unwrap(), card, "api keeps its name: {done:?}");
    assert_eq!(done.iter().filter(|l| l.contains("newer kanbrain")).count(), 1, "said once: {done:?}");
    let kept = "shop/My Api: keeps the name `My Api`, which links can't hold, until `kb update`: `web`'s links to it \
                can't be rewritten";
    assert!(done.iter().any(|l| l == kept), "{done:?}");
    for root in [&api, &docs] {
        assert!(fs::read_to_string(root.join("CLAUDE.md")).unwrap().contains("## Project memory"), "{done:?}");
    }
}

#[test]
fn init_refuses_a_repository_a_newer_kanbrain_wrote() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = code.path().join("api");
    fs::create_dir(&api).unwrap();
    init(&api, Some("shop"), None, central.path()).unwrap();
    fs::write(api.join("CLAUDE.md"), format!("# Rules\n\n{START}\nold advice\n{END}\n")).unwrap();
    written_by_a_newer_kanbrain(&api);
    let (before, registry) = (files_under(&api), files_under(central.path()));
    // Again as it is, into another project (a move), and registered in another central brain.
    for name in [None, Some("blog")] {
        let error = init(&api, name, None, central.path()).unwrap_err();
        assert!(error.downcast_ref::<crate::migrate::TooNew>().is_some(), "{error:#}");
        assert_eq!(files_under(&api), before, "{name:?}");
        assert_eq!(files_under(central.path()), registry, "{name:?}");
    }
    let other = tempfile::tempdir().unwrap();
    assert!(init(&api, None, None, other.path()).is_err());
    assert_eq!(files_under(&api), before);
    assert!(projects::load(other.path()).unwrap().is_empty(), "not registered");
}

#[test]
fn init_all_renames_a_repository_whose_card_keeps_a_name_links_cant_hold() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = code.path().join("app");
    fs::create_dir(&root).unwrap();
    init(&root, Some("shop"), None, central.path()).unwrap();
    // As versions before 0.4.0 named it after the folder above, `My Work`, or as a name may start with `-`.
    for (kept, fixed) in [("My Work-app", "My-Work-app"), ("-app", "app")] {
        let dir = root.join(".brain");
        let card = projects::read_repo_card(&dir).unwrap();
        projects::write_repo_card(&dir, &projects::RepoCard { repo: Some(kept.into()), ..card }).unwrap();
        let done = init_all(central.path()).unwrap();
        assert!(done.iter().any(|l| l.contains(&format!("to `{fixed}`"))), "{done:?}");
        let repos = projects::load(central.path()).unwrap();
        assert_eq!(repos.iter().map(projects::Repo::name).collect::<Vec<_>>(), [fixed]);
        let again = init_all(central.path()).unwrap();
        assert!(!again.iter().any(|l| l.contains("rename") || l.contains("name")), "once: {again:?}");
    }
}

#[test]
fn the_central_brain_and_paths_with_line_breaks_are_never_registered() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // The central brain kept in a folder's `.brain/`, as KANBRAIN_DIR=~/x/.brain makes it.
    let own = code.path().join("x");
    fs::create_dir_all(own.join(PROJECT_DIR)).unwrap();
    let error = init(&own, Some("x"), None, &own.join(PROJECT_DIR)).unwrap_err().to_string();
    assert!(error.contains("is the central brain"), "{error}");

    // Windows refuses line breaks in names, so only elsewhere can a folder have one.
    if cfg!(unix) {
        let odd = code.path().join("x\n- evil: /tmp");
        fs::create_dir_all(&odd).unwrap();
        let error = init(&odd, Some("odd"), None, central.path()).unwrap_err().to_string();
        assert!(error.contains("line break"), "{error}");
        assert!(projects::load(central.path()).unwrap().is_empty(), "nothing registered");
        assert!(!odd.join(PROJECT_DIR).exists(), "nor created");
    }
}

// macOS's file systems (APFS) refuse a name that isn't UTF-8, so no such path exists there; Windows' are UTF-16.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn a_path_that_isnt_unicode_is_never_registered() {
    use std::os::unix::ffi::OsStrExt;
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Latin-1 `café`, which `projects.md`, a UTF-8 file, can't hold.
    let odd = code.path().join(std::ffi::OsStr::from_bytes(b"caf\xe9"));
    fs::create_dir_all(&odd).unwrap();
    // Reached by a link whose own name is Unicode, the path written is still the folder's.
    let link = code.path().join("cafe");
    std::os::unix::fs::symlink(&odd, &link).unwrap();
    for root in [&odd, &link] {
        let error = init(root, Some("odd"), None, central.path()).unwrap_err().to_string();
        assert!(error.contains("isn't valid Unicode"), "{error}");
        assert!(projects::load(central.path()).unwrap().is_empty(), "nothing registered");
        assert!(!odd.join(PROJECT_DIR).exists(), "nor created");
    }
}

#[cfg(windows)]
#[test]
fn init_registers_the_plain_path_not_the_verbatim_one() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = code.path().join("api");
    fs::create_dir(&api).unwrap();
    init(&api, Some("shop"), None, central.path()).unwrap();
    let registry = fs::read_to_string(central.path().join(projects::REGISTRY_FILE)).unwrap();
    assert!(!registry.contains(r"\\?\"), "{registry}");
    let dir = projects::load(central.path()).unwrap().remove(0).dir;
    let verbatim = api.join(".brain").canonicalize().unwrap();
    assert_eq!(dir, Path::new(verbatim.to_str().unwrap().strip_prefix(r"\\?\").unwrap()));
    init(&api, None, None, central.path()).unwrap();
    assert_eq!(projects::load(central.path()).unwrap().len(), 1, "found again, not doubled");
}

#[cfg(windows)]
#[test]
fn init_rewrites_a_verbatim_registration_a_released_version_wrote_plain() {
    let (code, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let api = code.path().join("api");
    fs::create_dir_all(api.join(".brain")).unwrap();
    let verbatim = api.join(".brain").canonicalize().unwrap();
    assert!(verbatim.to_str().unwrap().starts_with(r"\\?\"), "{}", verbatim.display());
    let registry = central.path().join(projects::REGISTRY_FILE);
    fs::write(&registry, format!("# Projects\n\n- shop: {}\n", verbatim.display())).unwrap();
    init(&api, Some("shop"), None, central.path()).unwrap();
    let text = fs::read_to_string(&registry).unwrap();
    let lines: Vec<_> = text.lines().filter(|line| line.starts_with("- ")).collect();
    assert_eq!(lines, [format!("- shop: {}", &verbatim.to_str().unwrap()[4..])], "{text}");
}

#[test]
fn codex_hooks_are_written_only_with_a_codex_folder_or_when_asked_and_said_to_need_trust() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let hooks = root.path().join(".codex/hooks.json");
    init(root.path(), Some("shop"), None, central.path()).unwrap();
    assert!(!hooks.exists(), "Claude-only repositories get no file they don't use");

    let said = codex_lines(root.path());
    assert!(hooks.is_file() && said.len() == 2);
    assert!(said.iter().all(|(changed, _)| *changed), "{said:?}");
    assert!(said[0].1.starts_with("added kanbrain's hooks to .codex/hooks.json: Codex reads `kb context`"), "{said:?}");
    assert!(said[1].1.contains("until you trust its hooks: open `/hooks` in Codex"), "{said:?}");
    let again = codex_lines(root.path());
    assert_eq!(again, [(false, ".codex/hooks.json already has kanbrain's hooks".to_string())], "no trust to ask for");

    // With the folder there, init writes them too, and `init --all` brings them back as well as the section.
    let (other, central2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::create_dir(other.path().join(".codex")).unwrap();
    let steps = init(other.path(), Some("blog"), None, central2.path()).unwrap();
    assert!(steps.iter().any(|l| l.contains("added kanbrain's hooks to .codex/hooks.json")), "{steps:?}");
    assert!(steps.iter().any(|l| l.contains("/hooks")), "{steps:?}");
    let file = other.path().join(".codex/hooks.json");
    fs::write(&file, "{}").unwrap();
    let done = init_all(central2.path()).unwrap();
    assert!(done.iter().any(|l| l.starts_with("blog: added kanbrain's hooks to .codex/hooks.json")), "{done:?}");
    assert!(fs::read_to_string(&file).unwrap().contains("kb hook stop --codex"));

    // `deinit` takes them out, and the folder they emptied.
    let dir = projects::canonical(&other.path().join(".brain")).unwrap();
    let done = deinit(&dir, central2.path()).unwrap();
    assert!(done.iter().any(|l| l.line.contains("removed .codex/hooks.json: it only held the hooks")), "{done:?}");
    assert!(!file.exists());
}

#[test]
fn a_codex_hook_that_looks_like_kanbrains_is_said_with_its_own_file() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join(".codex/hooks.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let text = r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"cd /x && kb hook stop --codex"}]}]}}"#;
    fs::write(&file, text).unwrap();
    let said = codex_lines(root.path());
    let told = ".codex/hooks.json: a hook for Stop runs `cd /x && kb hook stop --codex`";
    assert!(said.iter().any(|(_, l)| l.starts_with(told)), "{said:?}");
}

#[test]
fn the_markers_carry_the_version_and_any_marker_is_replaced() {
    assert_eq!(start_marker(), format!("<!-- kanbrain:start v{} -->", env!("CARGO_PKG_VERSION")));
    assert!(with_section("", Agent::Claude, false).starts_with(&format!("<!-- kanbrain:start v{VERSION} -->\n")));
    for old in [START, "<!-- kanbrain:start v0.8.0 -->", "<!-- kanbrain:start v99.1.2-rc.1+b3 -->"] {
        let text = format!("# Rules\n\n{old}\nold advice\n{END}\n\n## More\n");
        let new = with_section(&text, Agent::Claude, false);
        assert!(new.starts_with(&format!("# Rules\n\n{}\n## Project memory", start_marker())), "{old}: {new}");
        assert!(new.ends_with(&format!("{END}\n\n## More\n")) && !new.contains("old advice"), "{old}: {new}");
        assert_eq!(new.matches(START_PREFIX).count(), 1, "{old}");
        assert_eq!(with_section(&new, Agent::Claude, false), new, "and stays as it is");
        assert_eq!(without_section(&new), "# Rules\n\n## More\n", "{old}: taken out whatever its version");
    }
}

#[test]
fn only_a_whole_marker_starts_a_section() {
    // A marker with a space or nothing where the version goes, or no closing, is text of the user's.
    for other in [
        "<!-- kanbrain:start vx y -->",
        "<!-- kanbrain:start v -->",
        "<!-- kanbrain:start v1.0",
        "<!-- kanbrain:startled -->",
        "<!-- kanbrain:start 1.0 -->",
    ] {
        let text = format!("{other}\nmine\n{END}\n");
        assert_eq!(section(&text), None, "{other}");
    }
    assert_eq!(parse_start("<!-- kanbrain:start -->x"), Some((START.len(), None)));
    let versioned = "<!-- kanbrain:start v0.9.5 -->";
    assert_eq!(parse_start(&format!("{versioned}x")), Some((versioned.len(), Some("0.9.5"))));
    assert_eq!(parse_start("nothing"), None);
    // The last start marker before the end is the section's, whichever kind the one above it is.
    let text = format!("<!-- kanbrain:start v1.0.0 -->\nmine\n{START}\nsection\n{END}\n");
    assert_eq!(locate(&text), Some((text.find(START).unwrap(), text.len(), None)));
    let text = format!("{START}\nmine\n<!-- kanbrain:start v1.0.0 -->\nsection\n{END}\n");
    assert_eq!(locate(&text).map(|(_, _, version)| version), Some(Some("1.0.0")));
}

#[test]
fn init_all_report_lists_each_repository_with_what_became_of_it_and_a_summary() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let [api, web, docs, gone] = ["api", "web", "docs", "gone"].map(|name| code.path().join(name));
    for (root, project) in [(&api, "shop"), (&web, "shop"), (&docs, "blog"), (&gone, "old")] {
        fs::create_dir_all(root).unwrap();
        init(root, Some(project), None, central.path()).unwrap();
    }
    fs::write(api.join("CLAUDE.md"), format!("{START}\nold advice\n{END}\n")).unwrap();
    fs::write(docs.join("CLAUDE.md"), "# Rules\n").unwrap();
    fs::remove_dir_all(&gone).unwrap();

    let report = init_all_report(central.path()).unwrap();
    let status = |label: &str| report.repos.iter().find(|r| r.label == label).unwrap().status.clone();
    assert!(matches!(status("shop/api"), RepoStatus::Refreshed(lines) if lines[0].starts_with("updated CLAUDE.md")));
    assert_eq!(status("shop/web"), RepoStatus::Current);
    assert_eq!(status("blog"), RepoStatus::NoSection);
    assert_eq!(status("old"), RepoStatus::Missing);

    let text = report.render().join("\n");
    // The folders as the registry holds them (a temporary folder may be reached through a link, or be `\\?\`-prefixed).
    let at = |label: &str| report.repos.iter().find(|r| r.label == label).unwrap().path.display().to_string();
    assert!(at("shop/api").ends_with("api") && at("shop/web").ends_with("web"), "{report:?}");
    let api_line = format!("  shop/api  {}: refreshed", at("shop/api"));
    assert!(text.contains(&api_line), "{text}");
    assert!(text.contains("      - updated CLAUDE.md: the \"Project memory\" section"), "{text}");
    assert!(text.contains(&format!("  shop/web  {}: up to date", at("shop/web"))), "{text}");
    assert!(text.contains("Projects (3 projects, 4 repositories):"), "{text}");
    assert!(!text.contains("Data and registry:"), "nothing changed in the data: {text}");
    assert!(text.contains("blog  ") && text.contains("no agent file has the kanbrain section"), "{text}");
    assert!(text.contains("skipped: its folder is gone"), "{text}");
    assert_eq!(report.summary(), "Summary: 4 repositories checked: 1 refreshed, 1 up to date, 2 left alone, 0 failed");
    // The lines `init_all` returns are the same as before.
    assert_eq!(init_all(central.path()).unwrap(), ["2 repositories already had this version's instructions"]);
}

#[test]
fn init_all_report_lists_a_repository_whose_brain_cant_be_migrated_as_failed() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = code.path().join("api");
    fs::create_dir_all(&root).unwrap();
    init(&root, Some("shop"), None, central.path()).unwrap();
    fs::write(root.join(".brain/format"), "not a number\n").unwrap();
    let report = init_all_report(central.path()).unwrap();
    assert!(matches!(report.repos[0].status, RepoStatus::Failed(..)), "{:?}", report.repos);
    let text = report.render().join("\n");
    assert!(text.contains(&format!("  shop  {}: FAILED: ", report.repos[0].path.display())), "{text}");
    assert_eq!(
        report.summary(),
        "Summary: 1 repository checked: 0 refreshed, 0 up to date, 0 left alone, 1 failed; fix the ones that \
         failed, then run `kb init --all` again"
    );
    // The data's own lines come first, under their heading.
    assert_eq!(text.lines().next(), Some("Data and registry:"), "{text}");
    assert!(text.lines().nth(1).unwrap().starts_with("  shop: not brought up to date: "), "{text}");
}

#[test]
fn init_all_report_without_repositories_says_so_in_its_summary() {
    let central = tempfile::tempdir().unwrap();
    assert_eq!(
        init_all_report(central.path()).unwrap().summary(),
        "Summary: 0 repositories checked: 0 refreshed, 0 up to date, 0 left alone, 0 failed"
    );
}

#[test]
fn init_all_rewrites_a_section_whose_version_differs() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = code.path().join("api");
    fs::create_dir_all(&root).unwrap();
    init(&root, Some("shop"), None, central.path()).unwrap();
    assert!(init_all(central.path()).unwrap().iter().all(|l| l.contains("already had")));
    // The same text under another version: only the marker differs.
    let file = root.join("CLAUDE.md");
    let text = fs::read_to_string(&file).unwrap().replace(&start_marker(), "<!-- kanbrain:start v0.0.1 -->");
    fs::write(&file, text).unwrap();
    let done = init_all(central.path()).unwrap();
    assert_eq!(done.len(), 1, "{done:?}");
    assert!(done[0].starts_with("shop: updated CLAUDE.md"), "{done:?}");
    assert!(fs::read_to_string(&file).unwrap().starts_with(&start_marker()));
}

#[test]
fn each_agent_file_gets_the_text_of_its_agent() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(root.path().join("CLAUDE.md"), "# Claude\n").unwrap();
    fs::write(root.path().join("AGENTS.md"), "# Agents\n").unwrap();
    init(root.path(), None, None, central.path()).unwrap();
    let claude = fs::read_to_string(root.path().join("CLAUDE.md")).unwrap();
    let agents = fs::read_to_string(root.path().join("AGENTS.md")).unwrap();
    assert!(claude.contains(&section_text(Agent::Claude, false)) && claude.contains("built-in to-do list"));
    assert!(agents.contains(&section_text(Agent::Codex, false)) && !agents.contains("built-in"));
    assert_eq!(agent_of("CLAUDE.md"), Agent::Claude);
    assert_eq!(agent_of("AGENTS.md"), Agent::Codex);
}

#[test]
fn the_codex_text_is_the_claude_one_without_what_only_claude_code_has() {
    let (claude, codex) = (words(&section_text(Agent::Claude, false)), words(&section_text(Agent::Codex, false)));
    assert_ne!(claude, codex);
    // Claude Code's own to-do list.
    assert!(claude.contains("built-in"), "Claude Code's text says built-in");
    assert!(!codex.contains("built-in"), "Codex's doesn't");
    assert!(codex.contains("A to-do list of your own isn't on the board"), "{codex}");
    // The rest is the same, word for word: what differs is the two replacements.
    let same = |text: &str| text.replace(&words(CLAUDE_TODO), "").replace(&words(CODEX_TODO), "");
    assert_eq!(same(&claude), same(&codex));
    // Both keep the size, and the docs-links bullet goes on either.
    assert!(section_text(Agent::Codex, false).len() < 2000 && codex.len() <= claude.len());
    assert!(section_text(Agent::Codex, true).contains(DOCS_LINKS_BULLET));
}

#[test]
fn the_section_names_no_development_workflow() {
    // kanbrain is generic: pull requests, CI and merging are a project's own rules, in its own agent file.
    for text in [section_text(Agent::Claude, false), section_text(Agent::Codex, false)] {
        let lower = text.to_lowercase();
        assert!(!lower.contains("pull request"), "{text}");
        for word in lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
            assert!(!["pr", "ci", "merged", "checks"].contains(&word), "{word}: {text}");
        }
    }
}

#[test]
fn the_section_has_the_subagent_and_comment_template_lines() {
    let section = words(SECTION);
    for needle in [
        "Subagents only do the work and report once it's finished",
        "you run the board",
        "`Done:` what changed, `Checked:` what you ran and its result",
        "`Not checked:` what's left",
    ] {
        assert!(section.contains(needle), "the section says {needle}");
    }
    let topic = words(super::super::agents_help::text_of("subagents"));
    assert!(topic.contains("A subagent reports only when it has finished"), "{topic}");
    assert!(topic.contains("`Done:` what changed, `Checked:`") && topic.contains("`Not checked:`"), "{topic}");
}

#[test]
fn a_version_is_older_when_it_is_missing_or_below_the_running_kb() {
    let mut parts = VERSION.split('.').map(|p| p.parse::<u64>().unwrap());
    let (major, minor, patch) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
    assert!(is_older(None));
    assert!(!is_older(Some(VERSION)));
    assert!(is_older(Some("0.0.1")) && is_older(Some("0.8.0")));
    assert!(!is_older(Some(&format!("{major}.{minor}.{}", patch + 1))), "a newer one isn't older");
    assert!(!is_older(Some(&format!("{major}.{}.0", minor + 1))));
    assert!(!is_older(Some(&format!("{}.0.0", major + 1))));
    assert!(!is_older(Some(&format!("{VERSION}-rc.1"))), "its pre-release suffix is left out: it's the same one");
    assert!(is_older(Some("1.x")), "one that can't be read, and differs");
    if patch > 0 {
        assert!(is_older(Some(&format!("{major}.{minor}.{}", patch - 1))));
    }
    if minor > 0 {
        assert!(is_older(Some(&format!("{major}.{}.{}", minor - 1, patch + 5))));
    }
}

#[test]
fn context_says_when_the_instructions_are_older_than_kb_and_otherwise_nothing() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(root.path().join("AGENTS.md"), "# Agents\n").unwrap();
    init(root.path(), None, None, central.path()).unwrap();
    let dir = root.path().join(".brain");
    assert_eq!(outdated_instructions(&dir), Vec::<String>::new(), "current");
    let file = root.path().join("AGENTS.md");
    let current = fs::read_to_string(&file).unwrap();
    let with = |marker: &str| current.replace(&start_marker(), marker);
    // Older, with its version said.
    fs::write(&file, with("<!-- kanbrain:start v0.8.0 -->")).unwrap();
    assert_eq!(
        outdated_instructions(&dir),
        [format!("Your instructions in AGENTS.md are from 0.8.0 (kb is {VERSION}): run `kb update`.")]
    );
    // From before the version was in the markers.
    fs::write(&file, with(START)).unwrap();
    let said = outdated_instructions(&dir);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Your instructions in AGENTS.md are from") && said[0].ends_with("run `kb update`."));
    // A newer one, no section at all, or no such file: nothing.
    fs::write(&file, with("<!-- kanbrain:start v99.0.0 -->")).unwrap();
    assert_eq!(outdated_instructions(&dir), Vec::<String>::new());
    fs::write(&file, "# Agents\n").unwrap();
    assert_eq!(outdated_instructions(&dir), Vec::<String>::new());
    fs::remove_file(&file).unwrap();
    assert_eq!(outdated_instructions(&dir), Vec::<String>::new());
    assert_eq!(outdated_instructions(Path::new("/")), Vec::<String>::new(), "a folder with no parent");
    // Both files, each said by its name.
    fs::write(&file, with("<!-- kanbrain:start v0.1.0 -->")).unwrap();
    fs::write(root.path().join("CLAUDE.md"), with("<!-- kanbrain:start v0.2.0 -->")).unwrap();
    let said = outdated_instructions(&dir);
    assert!(said[0].contains("CLAUDE.md") && said[1].contains("AGENTS.md"), "{said:?}");
}

#[test]
fn init_all_lists_the_users_of_each_project_once_from_the_names_tasks_and_comments_use() {
    use crate::brain::Brain;
    use crate::store::Store;
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web, blog) = (code.path().join("api"), code.path().join("web"), code.path().join("blog"));
    for (root, project) in [(&api, "shop"), (&web, "shop"), (&blog, "blog")] {
        fs::create_dir_all(root).unwrap();
        init(root, Some(project), None, central.path()).unwrap();
    }
    // Names used before there were users: no list is made by plain brains.
    let brain = |root: &Path| Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    let mut a = brain(&api);
    a.add(crate::brain::NewEntry { title: "one".into(), ..Default::default() }).unwrap();
    a.assign(1, &["Ana".into(), "Bo".into()]).unwrap();
    let mut w = brain(&web);
    w.add(crate::brain::NewEntry { title: "two".into(), ..Default::default() }).unwrap();
    w.add_comment_as(1, "hi", "ana").unwrap();
    w.add_comment_as(1, "hi", "Cy").unwrap();
    let mut b = brain(&blog);
    b.add(crate::brain::NewEntry { title: "post".into(), ..Default::default() }).unwrap();
    b.assign(1, &["Dee".into()]).unwrap();
    assert!(!crate::users::exists(central.path(), "shop"));
    let done = init_all(central.path()).unwrap();
    assert!(done.contains(&"shop: listed its users (3 names)".to_string()), "{done:?}");
    assert!(done.contains(&"blog: listed its users (1 name)".to_string()), "{done:?}");
    assert_eq!(
        done.iter().filter(|l| l.contains("listed its users")).count(),
        2,
        "an empty central brain says nothing"
    );
    let mut shop = crate::users::list(central.path(), "shop");
    shop.sort();
    assert_eq!(shop, ["Ana", "Bo", "Cy"], "once each whatever the case, across the project's repositories");
    assert_eq!(crate::users::list(central.path(), "blog"), ["Dee"]);
    assert!(crate::users::exists(central.path(), "central"), "the central brain's too, though empty");
    // Once: a user deleted afterwards stays deleted, and names used since are left to be made as they act.
    crate::users::delete(central.path(), "shop", "Bo").unwrap();
    w.assign(1, &["Eve".into()]).unwrap();
    let again = init_all(central.path()).unwrap();
    assert!(again.iter().all(|l| !l.contains("listed")), "{again:?}");
    let mut shop = crate::users::list(central.path(), "shop");
    shop.sort();
    assert_eq!(shop, ["Ana", "Cy"]);
}

#[test]
fn init_all_waits_to_list_the_users_of_a_project_a_newer_kanbrain_wrote() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web) = (code.path().join("api"), code.path().join("web"));
    for root in [&api, &web] {
        fs::create_dir_all(root).unwrap();
        init(root, Some("shop"), None, central.path()).unwrap();
    }
    fs::write(web.join(".brain/format"), "999\n").unwrap();
    init_all(central.path()).unwrap();
    assert!(!crate::users::exists(central.path(), "shop"), "its names can't be read yet");
}
