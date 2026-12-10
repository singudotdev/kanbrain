use super::*;
use crate::model::now;

fn parse(args: &[&str]) -> Result<Command> {
    Command::parse(args.iter().map(|s| (*s).to_string()))
}

#[test]
fn commands() {
    assert_eq!(parse(&[]).unwrap(), Command::Help);
    assert!(parse(&["--track"]).is_err());
    assert_eq!(parse(&["path"]).unwrap(), Command::Path);
    assert_eq!(parse(&["status"]).unwrap(), Command::Status);
    assert_eq!(parse(&["init"]).unwrap(), Command::Init(None, None, false));
    assert_eq!(parse(&["init", "api"]).unwrap(), Command::Init(Some("api".into()), None, false));
    assert_eq!(parse(&["init", "--all"]).unwrap(), Command::InitAll);
    assert_eq!(parse(&["init", "--user"]).unwrap(), Command::InitUser);
    assert_eq!(parse(&["deinit", "--user"]).unwrap(), Command::DeinitUser);
    for bad in [
        &["init", "--user", "api"][..],
        &["init", "api", "--user"],
        &["deinit", "--user", "--purge"],
        &["deinit", "--purge", "--user"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
    assert_eq!(parse(&["init", "api"]).unwrap(), Command::Init(Some("api".into()), None, false));
    for bad in [&["deinit", "nope"][..], &["deinit", "--purges"]] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
    assert_eq!(parse(&["deinit"]).unwrap(), Command::Deinit(false));
    assert_eq!(parse(&["deinit", "--purge"]).unwrap(), Command::Deinit(true));
    assert_eq!(
        parse(&["init", "--repo", "web", "shop"]).unwrap(),
        Command::Init(Some("shop".into()), Some("web".into()), false)
    );
    assert_eq!(parse(&["hook", "stop"]).unwrap(), Command::Hook(hook::HookEvent::Stop, hook::Agent::Claude));
    assert_eq!(parse(&["hook", "stop", "--codex"]).unwrap(), Command::Hook(hook::HookEvent::Stop, hook::Agent::Codex));
    assert!(parse(&["hook", "stop", "--other"]).is_err());
    assert_eq!(parse(&["init", "--agent", "codex"]).unwrap(), Command::Init(None, None, true));
    assert_eq!(parse(&["init", "api", "--agent", "codex"]).unwrap(), Command::Init(Some("api".into()), None, true));
    assert!(parse(&["init", "--agent", "claude"]).is_err());
    assert!(parse(&["init", "--agent"]).is_err());
    assert!(parse(&["hook", "nope"]).is_err());
    let (project, rest) = take_project(["list", "--project", "api", "done"].map(String::from).to_vec()).unwrap();
    assert_eq!((project.as_deref(), rest), (Some("api"), vec!["list".to_string(), "done".to_string()]));
    assert!(take_project(vec!["list".into(), "--project".into()]).is_err());
    assert_eq!(parse(&["--version"]).unwrap(), Command::Version);
    assert!(parse(&["nope"]).is_err());
    assert!(parse(&["path", "extra"]).is_err());
}

#[test]
fn usage_names_the_program_only_on_command_lines() {
    let text = usage(Program { name: "kanbrain" });
    let named: Vec<_> = text.lines().filter_map(|l| l.strip_prefix("  kanbrain ")).collect();
    assert!(
        named.contains(&"show ID   print an entry compactly: state, time, description, comments, related, history")
    );
    assert!(!named.iter().any(|l| l.starts_with("create") || l.starts_with("(all")), "{text}");
    // Every description starts in the same column, the agent commands' included.
    let at: Vec<_> = ["print the running tasks", "create a task", "print an entry"]
        .iter()
        .filter_map(|d| text.lines().find_map(|l| l.find(d)))
        .collect();
    assert!(at.len() == 3 && at.iter().all(|&c| c == at[0]), "descriptions line up: {at:?}\n{text}");
}

#[test]
fn list_options() {
    let list = |args: &[&str]| match parse(args).unwrap() {
        Command::List(args) => args,
        other => panic!("expected a list command, got {other:?}"),
    };
    assert_eq!(list(&["list"]).statuses, [Status::Doing, Status::Todo, Status::Parked]);
    assert_eq!(
        list(&["list", "done", "doing", "--tag", "#Prod", "done"]),
        ListArgs {
            statuses: vec![Status::Doing, Status::Done],
            kinds: vec![],
            tag: Some("prod".into()),
            assigned: None,
            archived: false,
            json: false
        }
    );
    let docs = list(&["list", "decisions", "notes", "note", "--json"]);
    assert_eq!((docs.statuses, docs.kinds, docs.json), (vec![], vec![Kind::Note, Kind::Decision], true));
    assert_eq!(list(&["list", "doing", "notes"]).statuses, [Status::Doing], "statuses and kinds combine");
    assert_eq!(list(&["list", "all"]).statuses, Status::ALL);
    assert!(parse(&["list", "paused"]).is_err());
    assert!(parse(&["list", "--tag"]).is_err());
    assert!(parse(&["list", "--tag", "a b"]).is_err(), "one tag, not the first of several");
    assert_eq!(list(&["list", "--assigned", "@Ana"]).assigned.as_deref(), Some("Ana"), "as typed, without the @");
    assert!(parse(&["list", "--assigned"]).is_err());
    assert!(parse(&["list", "--assigned", "ana bo"]).is_err(), "one name, not the first of several");
}

#[test]
fn list_shows_and_filters_by_the_people_assigned() {
    let mut fix = Task::new(1, "Fix login".into(), now());
    fix.tags = vec!["prod".into()];
    fix.assigned = vec!["Ana".into(), "bo".into()];
    let mut note = Task::new(2, "Token TTL".into(), now());
    note.kind = Kind::Note;
    note.assigned = vec!["ana".into()];
    let docs = Task::new(3, "Write docs".into(), now());
    let tasks = [fix, note, docs];
    let all = ListArgs {
        statuses: Status::ALL.to_vec(),
        kinds: vec![Kind::Note],
        tag: None,
        assigned: None,
        archived: false,
        json: false,
    };
    assert_eq!(
        list_markdown(&tasks, &all, |_| false),
        "## todo\n\n- #3 Write docs\n- #1 Fix login #prod @Ana @bo\n\n## notes\n\n- #2 Token TTL @ana\n"
    );
    let bo = ListArgs { assigned: Some("BO".into()), ..all };
    assert_eq!(list_markdown(&tasks, &bo, |_| false), "## todo\n\n- #1 Fix login #prod @Ana @bo\n");
    let ana = ListArgs { assigned: Some("ANA".into()), ..bo };
    assert_eq!(
        list_markdown(&tasks, &ana, |_| false),
        "## todo\n\n- #1 Fix login #prod @Ana @bo\n\n## notes\n\n- #2 Token TTL @ana\n"
    );
    let json: serde_json::Value = serde_json::from_str(&list_json(&tasks, &ana, |_| false).unwrap()).unwrap();
    assert_eq!(json[0]["assigned"], serde_json::json!(["Ana", "bo"]));
    assert_eq!(json[1]["assigned"], serde_json::json!(["ana"]));
}

#[test]
fn list_output() {
    let mut fix = Task::new(1, "Fix login".into(), now());
    fix.tags = vec!["prod".into(), "support".into()];
    fix.set_status(Status::Doing, now(), Author::Human);
    let docs = Task::new(2, "Write docs".into(), now());
    let mut old = Task::new(3, "Old thing".into(), now());
    old.set_status(Status::Done, now(), Author::Human);
    let tasks = [fix, docs, old];

    let all = ListArgs {
        statuses: Status::ALL.to_vec(),
        kinds: vec![],
        tag: None,
        assigned: None,
        archived: false,
        json: false,
    };
    assert_eq!(
        list_markdown(&tasks, &all, |_| false),
        "## doing\n\n- #1 Fix login #prod #support\n\n## todo\n\n- #2 Write docs\n\n## done\n\n- #3 Old thing\n"
    );
    let prod = ListArgs { tag: Some("prod".into()), ..all };
    assert_eq!(list_markdown(&tasks, &prod, |_| false), "## doing\n\n- #1 Fix login #prod #support\n");
}

#[test]
fn list_leaves_archived_tasks_out_unless_asked() {
    let mut done = Task::new(1, "Shipped".into(), now());
    done.set_status(Status::Done, now(), Author::Human);
    let mut old = Task::new(2, "Shipped long ago".into(), now());
    old.set_status(Status::Done, now(), Author::Human);
    let tasks = [done, old];
    let archived = |t: &Task| t.id == 2;
    let all = ListArgs {
        statuses: Status::ALL.to_vec(),
        kinds: vec![],
        tag: None,
        assigned: None,
        archived: false,
        json: false,
    };
    assert_eq!(list_markdown(&tasks, &all, archived), "## done\n\n- #1 Shipped\n");
    let with = ListArgs { archived: true, ..all };
    assert_eq!(list_markdown(&tasks, &with, archived), "## done\n\n- #2 Shipped long ago\n- #1 Shipped\n");
    let json: serde_json::Value = serde_json::from_str(&list_json(&tasks, &with, archived).unwrap()).unwrap();
    assert_eq!((json[0]["id"].as_u64(), json[0]["archived"].as_bool()), (Some(2), Some(true)));
    assert_eq!((json[1]["id"].as_u64(), json[1].get("archived")), (Some(1), None), "left out when it isn't");
    assert!(matches!(parse(&["list", "--archived"]).unwrap(), Command::List(a) if a.archived));
    assert!(matches!(parse(&["list", "done"]).unwrap(), Command::List(a) if !a.archived));
}

#[test]
fn list_notes_and_decisions() {
    let task = Task::new(1, "Fix login".into(), now());
    let mut note = Task::new(2, "Token TTL".into(), now());
    note.kind = Kind::Note;
    note.tags = vec!["auth".into()];
    let mut decision = Task::new(3, "Refresh server-side".into(), now());
    decision.kind = Kind::Decision;
    let mut rejected = Task::new(4, "Refresh client-side".into(), now());
    rejected.kind = Kind::Decision;
    rejected.decision = crate::model::DecisionState::Rejected;
    let tasks = [task, note, decision, rejected];
    let docs = ListArgs {
        statuses: vec![],
        kinds: vec![Kind::Note, Kind::Decision],
        tag: None,
        assigned: None,
        archived: false,
        json: false,
    };
    assert_eq!(
        list_markdown(&tasks, &docs, |_| false),
        "## notes\n\n- #2 Token TTL #auth\n\n## decisions\n\n- #4 Refresh client-side · rejected\n- #3 Refresh server-side\n"
    );
    let line = list_json(&tasks, &docs, |_| false).unwrap();
    assert_eq!(line.lines().count(), 1, "{line}");
    let json: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(json[0]["kind"], "note");
    assert_eq!((&json[1]["id"], &json[1]["decision"]), (&4.into(), &"rejected".into()));
}

#[test]
fn report_options() {
    let Command::Report(args) = parse(&["report", "month", "--group", "tag", "--tag", "#Prod", "--save"]).unwrap()
    else {
        panic!("expected a report command");
    };
    assert_eq!(args, ReportArgs { unit: Unit::Month, group: Group::Tag, tag: Some("prod".into()), save: true });

    let Command::Report(defaults) = parse(&["report"]).unwrap() else { panic!("expected a report command") };
    assert_eq!((defaults.unit, defaults.group, defaults.save), (Unit::Week, Group::Task, false));

    assert!(parse(&["report", "--group", "both"]).is_err());
    assert!(parse(&["report", "--tag"]).is_err());
}

#[test]
fn list_and_report_refuse_several_tags_alike() {
    // `report` kept the first without a word, counting only its tasks; `list` refused.
    for command in ["list", "report"] {
        let error = parse(&[command, "--tag", "ops,ui"]).unwrap_err().to_string();
        assert_eq!(error, "--tag takes one tag, not `ops,ui`", "{command}");
        assert!(parse(&[command, "--tag", "#ops"]).is_ok(), "{command}");
    }
}

#[test]
fn the_usage_names_init_all_for_the_installers() {
    // install.sh and install.ps1 run `init --all` only when `--help` names it: an older version would take
    // `--all` for a project's name. Rewording this line would silently stop upgrades refreshing projects.
    assert!(usage(Program { name: "kb" }).contains("init --all"));
}

#[test]
fn the_usage_gives_the_attribution_notice_requires() {
    // NOTICE's first additional term has works based on kanbrain keep this in their `--help`.
    let usage = usage(Program { name: "kb" });
    assert!(usage.contains("kanbrain by singudotdev (https://github.com/singudotdev/kanbrain)"));
    assert!(usage.contains("AGPL-3.0-only with the additional terms in\nNOTICE"));
}

#[test]
fn the_status_line_names_running_tasks_and_skips_a_brain_it_cant_read() {
    use crate::brain::NewEntry;
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let [api, blog] = ["api", "blog"].map(|name| code.path().join(name).join(store::PROJECT_DIR));
    for (dir, project) in [(&api, "shop"), (&blog, "blog")] {
        projects::register(central.path(), project, dir).unwrap();
    }
    assert_eq!(status_line(central.path(), now()).unwrap(), "idle");
    let mut brain = Brain::open(Store::at(&api).unwrap()).unwrap();
    let id = brain.add(NewEntry { title: "Fix login".into(), ..NewEntry::default() }).unwrap();
    brain.set_status(id, Status::Doing).unwrap();
    assert!(status_line(central.path(), now()).unwrap().starts_with("shop #1 Fix login 00:00:"));
    // Questions waiting are counted across every brain.
    let asked = brain.add(NewEntry { title: "Pick a region".into(), ..NewEntry::default() }).unwrap();
    brain.ask(asked, "Which region?").unwrap();
    let mut here = Brain::open(Store::at(central.path()).unwrap()).unwrap();
    let asked = here.add(NewEntry { title: "Renew passport".into(), ..NewEntry::default() }).unwrap();
    here.ask(asked, "Which office?").unwrap();
    assert!(status_line(central.path(), now()).unwrap().ends_with(" · 2 waiting"));
    Store::at(&blog).unwrap();
    std::fs::write(blog.join(crate::migrate::FORMAT_FILE), "99\n").unwrap();
    assert!(status_line(central.path(), now()).unwrap().starts_with("shop #1 Fix login"), "blog is newer");
}

#[test]
fn an_agents_own_variable_makes_it_the_author_unless_kanbrain_author_says() {
    let env =
        |vars: &'static [(&str, &str)]| move |name: &str| vars.iter().find(|(n, _)| *n == name).map(|(_, v)| v.into());
    assert_eq!(author(env(&[])).unwrap(), Author::Human);
    assert_eq!(author(env(&[("CLAUDECODE", "1")])).unwrap(), Author::Agent);
    assert_eq!(author(env(&[("CLAUDECODE", "")])).unwrap(), Author::Human, "an empty one doesn't count");
    assert_eq!(author(env(&[("CLAUDECODE", "1"), ("KANBRAIN_AUTHOR", "human")])).unwrap(), Author::Human);
    assert!(author(env(&[("KANBRAIN_AUTHOR", "robot")])).is_err());
    assert_eq!(author(env(&[("KANBRAIN_AUTHOR", "Agent")])).unwrap(), Author::Agent, "in any case");
    let unset = env(&[("CLAUDECODE", "1"), ("KANBRAIN_AUTHOR", "")]);
    assert_eq!(author(unset).unwrap(), Author::Agent, "an empty one is unset, as the agents' are");
}

#[test]
fn the_docs_name_every_variable_that_marks_an_agent() {
    for (doc, text) in
        [("cli.md", include_str!("../../docs/cli.md")), ("agents.md", include_str!("../../docs/agents.md"))]
    {
        for name in AGENT_VARIABLES {
            assert!(text.contains(&format!("`{name}`")), "docs/{doc} names {name}");
        }
    }
}

#[test]
fn the_reference_shows_the_usage_as_printed() {
    // On Windows, git may check the docs out with CRLF line endings.
    let docs = include_str!("../../docs/cli.md").replace("\r\n", "\n");
    // The first fenced block, with a language tag or without.
    let block = docs.lines().skip_while(|line| !line.starts_with("```")).skip(1);
    let shown: String = block.take_while(|line| *line != "```").flat_map(|line| [line, "\n"]).collect();
    assert!(!shown.is_empty(), "docs/cli.md starts with the usage, in a fenced block");
    let usage = usage(Program { name: "kb" });
    // What follows `usage:`, up to the license.
    let printed = usage.split_once("usage:\n").and_then(|(_, rest)| rest.split_once("\n\nkanbrain by")).map(|(u, _)| u);
    let printed = format!("{}\n", printed.expect("usage: and the license"));
    assert!(shown == printed, "docs/cli.md's usage is\n{shown}\nbut `kb --help` prints\n{printed}");
}

#[test]
fn the_decisions_index_lists_every_decision() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/decisions");
    let index = std::fs::read_to_string(folder.join("README.md")).unwrap();
    for file in std::fs::read_dir(&folder).unwrap() {
        let name = file.unwrap().file_name().into_string().unwrap();
        let listed = name == "README.md" || index.contains(&format!("({name})"));
        assert!(listed, "docs/decisions/README.md lists {name}: add a line for it");
    }
}

#[test]
fn only_the_commands_that_change_a_brain_write() {
    let reads = [
        "list",
        "list all --json",
        "status",
        "path",
        "report",
        "show 1",
        "search login",
        "wait 1",
        "context",
        "project",
        "archive",
        "docs-links",
        "import-limit",
        "user",
    ];
    for line in reads {
        let args: Vec<&str> = line.split(' ').collect();
        assert!(!parse(&args).unwrap().writes(), "{line}");
    }
    let writes = [
        "report --save",
        "add Fix",
        "start 1",
        "done 1",
        "comment 1 text",
        "assign 1 ana",
        "unassign 1 ana",
        "user add ana",
        "user rename ana bo",
        "user delete ana",
        "ask 1 why",
        "await 1 --clear",
        "propose 1 Title",
        "accept 1",
        "reject 1 no",
        "review 1",
        "retire 1",
        "describe 1 text",
        "rename 1 Title",
        "tag 1 +a",
        "tag old new",
        "link 1 2",
        "block 1 2",
        "unblock 1 2",
        "archive 1",
        "archive --after 30d",
        "archive --after off",
        "unarchive 1",
        "docs-links on",
        "docs-links off",
        "import-limit 10MB",
        "attach 1 shot.png",
        "project describe text",
        "project notes text",
        "project rename Shop",
        "project repo web",
        "project move shop",
        "project remove",
    ];
    for line in writes {
        let args: Vec<&str> = line.split(' ').collect();
        assert!(parse(&args).unwrap().writes(), "{line}");
    }
    assert!(parse(&["context"]).unwrap().is_context());
    assert!(!parse(&["list"]).unwrap().is_context());
}

/// A registered repository `api` of project `shop` and a copy of its `.brain/` in `copy`, as a worktree or a synced folder
/// has one: the central brain, the registered `.brain/` and the copy's.
fn copied() -> (tempfile::TempDir, tempfile::TempDir, PathBuf, PathBuf) {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let card = projects::RepoCard { project: "shop".into(), repo: None, notes: "The API.".into() };
    let mut dirs = Vec::new();
    for folder in ["api", "copy"] {
        let dir = code.path().join(folder).join(".brain");
        std::fs::create_dir_all(&dir).unwrap();
        projects::write_repo_card(&dir, &card).unwrap();
        dirs.push(dir);
    }
    projects::register(central.path(), "shop", &dirs[0]).unwrap();
    (central, code, dirs[0].clone(), dirs[1].clone())
}

#[test]
fn a_copy_of_a_brain_is_read_with_a_note_and_never_written() {
    let (central, _code, registered, copy) = copied();
    assert_eq!(copy_note(&registered, central.path(), true).unwrap(), None, "the registered one is as ever");
    let note = copy_note(&copy, central.path(), false).unwrap().expect("a note");
    let (here, there) = (copy.parent().unwrap().display(), registered.parent().unwrap().display());
    assert_eq!(
        note,
        format!(
            "kb: {here} holds an unregistered copy of the brain at {there}: reading works, writing is refused \
             (`kb init` here registers it as its own)"
        )
    );
    let refused = format!("{:#}", copy_note(&copy, central.path(), true).unwrap_err());
    assert_eq!(
        refused,
        format!(
            "{here} holds an unregistered copy of the brain at {there}, so kb won't write to it: run this from the \
             registered folder (`cd {there}`), or `kb init` here to register this copy as its own brain"
        )
    );
}

#[test]
fn a_brain_that_isnt_a_copy_is_left_alone() {
    let (central, _code, _registered, copy) = copied();
    // No card.
    std::fs::remove_file(copy.join(projects::PROJECT_FILE)).unwrap();
    assert_eq!(copy_note(&copy, central.path(), true).unwrap(), None);
    // Another repository's card, or another project's.
    let card = |project: &str, repo: Option<&str>| projects::RepoCard {
        project: project.into(),
        repo: repo.map(Into::into),
        notes: String::new(),
    };
    for other in [card("shop", Some("web")), card("blog", None)] {
        projects::write_repo_card(&copy, &other).unwrap();
        assert_eq!(copy_note(&copy, central.path(), true).unwrap(), None);
    }
    // Registered itself: then it is its own.
    projects::write_repo_card(&copy, &card("shop", None)).unwrap();
    assert!(copy_note(&copy, central.path(), true).is_err());
    projects::register(central.path(), "shop", &copy).unwrap();
    assert_eq!(copy_note(&copy, central.path(), true).unwrap(), None);
}

#[test]
fn help_agents_prints_a_topic_or_lists_them_and_refuses_the_rest() {
    let run = |args: &[&str]| Program { name: "kb" }.main(args.iter().map(|s| (*s).to_string()));
    run(&["help", "agents"]).unwrap();
    run(&["help", "agents", "notes"]).unwrap();
    run(&["--project", "x", "help", "agents", "people"]).unwrap();
    let error = run(&["help", "agents", "cooking"]).unwrap_err().to_string();
    assert!(error.starts_with("unknown topic `cooking`") && error.contains("subagents"), "{error}");
    assert!(run(&["help", "agents", "notes", "extra"]).is_err(), "one topic at a time");
    assert!(run(&["help", "agent"]).is_err(), "not a command");
    assert!(run(&["agents", "notes"]).is_err(), "only after help");
}

#[test]
fn user_and_profile_parse_to_their_commands() {
    use crate::cli::user::UserCommand;
    assert_eq!(parse(&["user"]).unwrap(), Command::User(UserCommand::List));
    assert_eq!(parse(&["user", "add", "ana"]).unwrap(), Command::User(UserCommand::Add("ana".into())));
    assert_eq!(
        parse(&["user", "rename", "ana", "bo"]).unwrap(),
        Command::User(UserCommand::Rename("ana".into(), "bo".into()))
    );
    assert_eq!(parse(&["user", "delete", "ana"]).unwrap(), Command::User(UserCommand::Delete("ana".into())));
    assert!(parse(&["user", "delete"]).is_err() && parse(&["user", "wipe", "ana"]).is_err());
    assert_eq!(parse(&["profile"]).unwrap(), Command::Profile(None));
    assert_eq!(parse(&["profile", "ana"]).unwrap(), Command::Profile(Some("ana".into())));
    assert!(usage(Program { name: "kb" }).contains("kb user [add NAME|rename OLD NEW|delete NAME]"));
}

#[test]
fn the_user_level_setup_is_refused_to_an_agent_with_the_way_for_the_user() {
    assert!(refuse_agent(true, Author::Human).is_ok());
    assert!(refuse_agent(false, Author::Human).is_ok());
    let init = refuse_agent(true, Author::Agent).unwrap_err().to_string();
    assert!(init.contains("`kb init --user` is for the user to run, never an agent"), "{init}");
    assert!(init.contains("KANBRAIN_AUTHOR=human kb init --user"), "{init}");
    let deinit = refuse_agent(false, Author::Agent).unwrap_err().to_string();
    assert!(deinit.contains("`kb deinit --user` is for the user to run, never an agent"), "{deinit}");
    assert!(deinit.contains("KANBRAIN_AUTHOR=human kb deinit --user"), "{deinit}");
}

/// The headings' anchors of a markdown page, as GitHub makes them: lower case, spaces as hyphens, only letters,
/// digits, `-` and `_` kept, a repeated one numbered.
fn anchors(page: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in page.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        let Some(title) = line.strip_prefix('#').map(|t| t.trim_start_matches('#')).filter(|_| !fenced) else {
            continue;
        };
        let Some(title) = title.strip_prefix(' ') else { continue };
        let slug: String = title
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let mut unique = slug.clone();
        for n in 1.. {
            if !found.contains(&unique) {
                break;
            }
            unique = format!("{slug}-{n}");
        }
        found.push(unique);
    }
    found
}

/// The targets of a page's inline links `[text](target)`, outside code blocks and code spans.
fn link_targets(page: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut fenced = false;
    for line in page.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        }
        if fenced {
            continue;
        }
        let text: String = line.split('`').enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, part)| part).collect();
        let mut rest = text.as_str();
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            let Some(end) = rest.find(')') else { break };
            targets.push(rest[..end].split_whitespace().next().unwrap_or_default().to_string());
        }
    }
    targets
}

#[test]
fn every_relative_link_and_anchor_in_the_docs_resolves() {
    fn pages(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pages(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap();
    let mut found = vec![root.join("README.md"), root.join("cli/README.md"), root.join("CONTRIBUTING.md")];
    pages(&root.join("docs"), &mut found);
    assert!(found.len() > 20, "the docs were found: {found:?}");
    let mut broken = Vec::new();
    for page in &found {
        let text = std::fs::read_to_string(page).unwrap();
        for target in link_targets(&text) {
            // Placeholders in prose (`(URL)`) and absolute addresses aren't files here.
            if target == "URL" || target.contains("://") || target.starts_with("mailto:") {
                continue;
            }
            let (path, anchor) = target.split_once('#').unwrap_or((&target, ""));
            let file = if path.is_empty() { page.clone() } else { page.parent().unwrap().join(path) };
            let Ok(file) = file.canonicalize() else {
                broken.push(format!("{}: {target} leads nowhere", page.display()));
                continue;
            };
            if !anchor.is_empty() && file.extension().is_some_and(|e| e == "md") {
                let has = anchors(&std::fs::read_to_string(&file).unwrap()).iter().any(|a| a == anchor);
                if !has {
                    broken.push(format!("{}: {target} has no such heading", page.display()));
                }
            }
        }
    }
    assert!(broken.is_empty(), "broken links:\n{}", broken.join("\n"));
}

#[test]
fn the_anchors_of_headings_follow_githubs_rules() {
    let page = "# Tasks, tags & search\n\n## `kb init --user`\n\n```\n# not a heading\n```\n\n## Same\n\n## Same\n\n#hashtag\n";
    assert_eq!(anchors(page), ["tasks-tags--search", "kb-init---user", "same", "same-1"]);
    let links = "See [a](x.md#y) and `[b](no.md)` and [c](https://e.org/(1)).\n```\n[d](no.md)\n```\n";
    assert_eq!(link_targets(links), ["x.md#y", "https://e.org/(1"]);
}
