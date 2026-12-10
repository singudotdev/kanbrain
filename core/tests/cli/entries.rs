use super::args::search_args;
use super::project::project_text;
use super::show::{run_archive_rule, run_attach, run_docs_links, run_import_limit};
use super::wait::{Watch, minutes, read_for, settled};
use super::*;
use crate::api::ApiError;
use crate::model::parse_ts;
use crate::model::{Author, Changed};
use crate::projects::ProjectInfo;

fn parse(args: &[&str]) -> Result<EntryArgs> {
    let (name, rest) = args.split_first().unwrap();
    Ok(EntryArgs::parse(name, rest.iter().map(|s| (*s).to_string()))?.expect("an entry command"))
}

#[test]
fn add_takes_options_anywhere_and_the_rest_as_title() {
    let args = parse(&["add", "--decision", "Use", "--tag", "#Arch", "markdown", "--link", "#3", "--json"]).unwrap();
    assert!(args.json);
    let EntryCommand::Add(add) = args.command else { panic!("{:?}", args.command) };
    assert_eq!(add.kind, Kind::Decision);
    assert_eq!(
        (add.title.as_str(), add.tags.as_slice(), add.links.as_slice()),
        ("Use markdown", &["arch".to_string()][..], &[3][..])
    );
    assert!(parse(&["add", "--start", "--note", "x"]).is_err(), "notes can't be started");
    assert!(parse(&["add", "--tag", "x"]).is_err(), "a title is needed");
}

#[test]
fn search_takes_its_filter_before_a_double_dash() {
    let now = parse_ts("2026-11-30 12:00").unwrap();
    let args = |words: &[&str]| search_args(words.iter().map(|w| (*w).to_string()).collect(), now);
    let words = ["login", "--status", "done", "--status", "parked", "--status", "done", "--tag", "#App", "500"];
    let (words, filter) = args(&[&words[..], &["--since", "2d"]].concat()).unwrap();
    assert_eq!(words, "login 500");
    assert_eq!(filter.statuses, [Status::Done, Status::Parked], "each once, in the order given");
    assert_eq!(filter.tag.as_deref(), Some("app"));
    assert_eq!(filter.since, parse_ts("2026-11-28 12:00"));
    let since = |value: &str| args(&["--since", value]).unwrap().1.since;
    assert_eq!(since("12h"), parse_ts("2026-11-30 00:00"));
    assert_eq!(since("1w"), parse_ts("2026-11-23 12:00"));
    assert_eq!(since("2026-11-01"), parse_ts("2026-11-01 00:00"), "a date from its start");
    assert_eq!(since("2026-11-01 14:30"), parse_ts("2026-11-01 14:30"));
    let (words, filter) = args(&["--", "--status", "done"]).unwrap();
    assert_eq!((words.as_str(), filter.is_empty()), ("--status done", true));
    let bad: [&[&str]; 8] = [
        &["--status", "finished"],
        &["--status"],
        &["--since", "soon"],
        &["--since", "3m"],
        &["--since", "d"],
        &["--since"],
        &["--tag", "a,b"],
        &["--verbose"],
    ];
    for words in bad {
        assert!(args(words).is_err(), "{words:?}");
    }
    assert!(parse(&["search", "--status", "doing"]).is_ok(), "a filter alone searches");
    assert!(parse(&["search"]).is_err(), "everything would match");
}

#[test]
fn ids_text_and_stdin() {
    assert_eq!(parse(&["done", "#4"]).unwrap().command, EntryCommand::SetStatus(4, Status::Done, false));
    for words in [["done", "--no-evidence", "#4"], ["done", "4", "--no-evidence"]] {
        assert_eq!(parse(&words).unwrap().command, EntryCommand::SetStatus(4, Status::Done, true));
    }
    assert!(parse(&["start", "4", "--no-evidence"]).is_err(), "only done takes it");
    assert_eq!(
        parse(&["comment", "4", "found", "it"]).unwrap().command,
        EntryCommand::Comment(4, Text::Given("found it".into()), None)
    );
    assert_eq!(parse(&["describe", "4", "-"]).unwrap().command, EntryCommand::Describe(4, Text::Stdin));
    assert_eq!(
        parse(&["link", "4", "5,", "#6", "api#2"]).unwrap().command,
        EntryCommand::Link(4, vec![5, 6], vec![RepoLink { repo: "api".into(), id: 2 }])
    );
    assert!(parse(&["show", "four"]).is_err());
    assert!(parse(&["show", "4", "5"]).is_err());
    assert!(parse(&["comment", "4"]).is_err());
    assert!(parse(&["search", " "]).is_err(), "everything would match");
    assert_eq!(
        parse(&["search", "--", "--", "x"]).unwrap().command,
        EntryCommand::Search("-- x".into(), SearchFilter::default()),
        "the first"
    );
    // A word that isn't a link is said, not left out.
    let error = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert!(error(&["link", "2", "abc", "3"]).contains("`abc` isn't an entry id"));
    let link = |name: &str| parse(&[name, "4", "5,", "#6", "api#2"]).unwrap().command;
    let (by, repo_by) = (vec![5, 6], vec![RepoLink { repo: "api".into(), id: 2 }]);
    assert_eq!(link("block"), EntryCommand::Block(4, by.clone(), repo_by.clone()));
    assert_eq!(link("unblock"), EntryCommand::Unblock(4, by, repo_by));
    assert!(error(&["block", "2"]).contains("block needs the ids of the tasks that block it"));
    assert!(error(&["unblock", "2"]).contains("unblock needs the ids"));
    assert_eq!(parse(&["block", "4", "5"]).unwrap().command, EntryCommand::Block(4, vec![5], vec![]), "ids only");
    let api = vec![RepoLink { repo: "api".into(), id: 2 }];
    assert_eq!(parse(&["unblock", "4", "api#2"]).unwrap().command, EntryCommand::Unblock(4, vec![], api));
    assert!(error(&["block", "2", "abc"]).contains("`abc` isn't an entry id"));
    assert!(error(&["add", "--link", "foo", "title"]).contains("`foo` isn't an entry id"));
}

#[test]
fn a_missing_text_or_title_is_named_once_for_its_command() {
    let error = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert_eq!(error(&["reject", "6"]), "reject needs why: TEXT, or - to read it from stdin");
    assert_eq!(error(&["ask", "6"]), "ask needs the question: TEXT, or - to read it from stdin");
    assert_eq!(error(&["propose", "1"]), "propose needs the decision's title");
    assert_eq!(error(&["add", "--tag", "x"]), "add needs a title");
    assert!(EntryArgs::parse("nope", std::iter::empty()).unwrap().is_none());
}

#[test]
fn project_shows_or_replaces_a_part() {
    assert_eq!(parse(&["project"]).unwrap().command, EntryCommand::Project(None));
    assert_eq!(
        parse(&["project", "describe", "An", "online", "shop."]).unwrap().command,
        EntryCommand::Project(Some(ProjectChange::Text(
            ProjectPart::Description,
            Text::Given("An online shop.".into())
        )))
    );
    assert_eq!(
        parse(&["project", "notes", "-"]).unwrap().command,
        EntryCommand::Project(Some(ProjectChange::Text(ProjectPart::Notes, Text::Stdin)))
    );
    assert!(parse(&["project", "describe"]).is_err(), "text is needed");
    let change = |args: &[&str]| parse(args).unwrap().command;
    assert_eq!(
        change(&["project", "rename", "Web", "shop"]),
        EntryCommand::Project(Some(ProjectChange::Rename("Web shop".into(), false)))
    );
    assert_eq!(change(&["project", "repo", "api"]), EntryCommand::Project(Some(ProjectChange::Repo("api".into()))));
    assert_eq!(change(&["project", "move", "blog"]), EntryCommand::Project(Some(ProjectChange::Move("blog".into()))));
    assert_eq!(change(&["project", "remove", "--purge"]), EntryCommand::Project(Some(ProjectChange::Remove(true))));
    assert!(parse(&["project", "rename"]).is_err(), "a name is needed");
    assert!(parse(&["project", "remove", "now"]).is_err());
    assert!(parse(&["project", "frobnicate"]).is_err());
}

#[test]
fn project_writes_the_shared_card_and_the_repository_notes() {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dir = code.path().join("api/.brain");
    std::fs::create_dir_all(&dir).unwrap();
    crate::projects::register(central.path(), "shop", &dir).unwrap();
    crate::projects::write_repo_card(
        &dir,
        &crate::projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() },
    )
    .unwrap();
    let open = || Brain::open_in(crate::store::Store::at(&dir).unwrap(), central.path()).unwrap();
    let mut brain = open();
    run_project(&mut brain, Some(ProjectChange::Text(ProjectPart::Description, Text::Given("An online shop.".into()))))
        .unwrap();
    run_project(&mut brain, Some(ProjectChange::Text(ProjectPart::Notes, Text::Given("The API.".into())))).unwrap();
    let project = open().project.unwrap();
    assert_eq!((project.description.as_str(), project.notes.as_str()), ("An online shop.", "The API."));
    let mut outside = Brain::open(crate::store::Store::at(central.path()).unwrap()).unwrap();
    assert!(run_project(&mut outside, None).is_err(), "the central brain isn't a project");
}

#[test]
fn project_lists_the_repositorys_role_only_where_there_are_several() {
    let mut project = ProjectInfo {
        name: "notes".into(),
        description: "A notes CLI.".into(),
        repo: "notes".into(),
        notes: String::new(),
        siblings: Vec::new(),
    };
    assert_eq!(project_text(&project), "## Project notes\n\nA notes CLI.\n", "one repository: no role to write");
    project.siblings.push(("web".into(), "/code/web/.brain".into()));
    assert!(project_text(&project).ends_with("## Repository notes\n\n(empty)\n"), "several: its role is missing");
}

#[test]
fn tag_takes_signed_tags_in_order() {
    let args = parse(&["tag", "#4", "+UI,#bug", "--json", "-wip", "+c++"]).unwrap();
    assert!(args.json);
    let (add, remove) = (|t: &str| TagChange::Add(t.into()), |t: &str| TagChange::Remove(t.into()));
    assert_eq!(args.command, EntryCommand::Tag(4, vec![add("ui"), add("bug"), remove("wip"), add("c++")]));
    let error = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert_eq!(error(&["tag", "4"]), "tag needs what to change: +TAG adds a tag, -TAG removes one");
    assert_eq!(error(&["tag", "4", "ui", "x"]), "`ui`: +TAG adds a tag, -TAG removes one");
    assert_eq!(error(&["tag", "4", "+#"]), "`+#` names no tag");
    assert_eq!(error(&["tag", "4", "--ui"]), "unknown tag option `--ui`: +TAG adds a tag, -TAG removes one");
    assert_eq!(error(&["tag", "4", "+ui", "--"]), "unexpected argument `--`", "tag takes no text");
    assert_eq!(error(&["tag", "+ui"]), "`+ui` isn't an entry id");
}

#[test]
fn tag_takes_two_tags_to_rename_one() {
    let command = |args: &[&str]| parse(args).unwrap().command;
    assert_eq!(command(&["tag", "#Ops", "infra"]), EntryCommand::RenameTag("ops".into(), "infra".into(), true));
    assert_eq!(command(&["tag", "ops", "infra"]), EntryCommand::RenameTag("ops".into(), "infra".into(), false));
    assert_eq!(command(&["tag", "4", "ui"]), EntryCommand::RenameTag("4".into(), "ui".into(), false), "a number too");
}

#[test]
fn tag_takes_two_tags_to_rename_one_and_says_whats_wrong() {
    let error = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert_eq!(error(&["tag", "ops", "ops"]), "#ops is already its name");
    assert_eq!(error(&["tag", "ops", "#OPS"]), "#ops is already its name");
    assert_eq!(error(&["tag", "ops", "a,b"]), "`a,b` names several tags: tag OLD NEW renames one");
    assert_eq!(error(&["tag", "#", "b"]), "`#` names no tag");
    assert_eq!(error(&["tag", "ops", "+infra"]), "`ops` isn't an entry id", "a change: the first word is an id");
    assert_eq!(error(&["tag", "ops", "-infra"]), "`ops` isn't an entry id");
}

#[test]
fn renaming_a_tag_renames_it_in_every_entry_and_keeps_its_color() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let mut brain = open();
    let tagged = |tags: &[&str]| NewEntry {
        title: "x".into(),
        tags: tags.iter().map(ToString::to_string).collect(),
        ..NewEntry::default()
    };
    let a = brain.add(tagged(&["ops", "ui"])).unwrap();
    let b = brain.add(tagged(&["infra", "ops"])).unwrap();
    let c = brain.add(tagged(&["ui"])).unwrap();
    let (color, infra) = (brain.tag_colors.get("ops"), brain.tag_colors.get("infra"));
    brain.author = Author::Agent;
    assert_eq!(brain.rename_tag("ops", "platform").unwrap(), [a, b]);
    let saved = open();
    assert_eq!(saved.entry(a).unwrap().tags, ["platform", "ui"], "in its place");
    assert_eq!(saved.entry(c).unwrap().tags, ["ui"]);
    assert_eq!(saved.tag_colors.get("platform"), color, "its color goes with it");
    let renamed = Changed::Tags { added: vec!["platform".into()], removed: vec!["ops".into()] };
    let logged = saved.entry(b).unwrap().activity.iter().map(|a| (a.by, a.change.clone())).collect::<Vec<_>>();
    assert_eq!(logged, [(Author::Agent, renamed)], "each entry says so");
    assert_eq!(saved.entry(c).unwrap().activity, []);

    assert_eq!(brain.rename_tag("platform", "infra").unwrap(), [a, b]);
    assert_eq!(open().entry(b).unwrap().tags, ["infra"], "merged into the one it had");
    assert_eq!(open().tag_colors.get("infra"), infra, "keeps its own color");
    let error = rename_tag(&mut brain, "ops", "x", false, false).unwrap_err().to_string();
    assert_eq!(error, "no entry is tagged #ops");
    // A tag named as an entry's id: renamed only when written as a tag, `#1`.
    brain.update(c, "x", vec![a.to_string()]).unwrap();
    let error = rename_tag(&mut brain, &a.to_string(), "x", false, false).unwrap_err().to_string();
    assert_eq!(error, format!("#{a} is an entry: to tag it, `kb tag {a} +x`; to rename tag #{a}, `kb tag '#{a}' x`"));
    assert_eq!(open().entry(c).unwrap().tags, [a.to_string()], "nothing renamed");
    rename_tag(&mut brain, &a.to_string(), "x", true, false).unwrap();
    assert_eq!(open().entry(c).unwrap().tags, ["x"]);
    let error = rename_tag(&mut brain, "99", "x", false, false).unwrap_err().to_string();
    assert_eq!(error, "no entry is tagged #99", "no entry #99 to mistake it for");
}

#[test]
fn rename_takes_the_words_as_the_title() {
    let rename = |args: &[&str]| parse(args).unwrap().command;
    assert_eq!(rename(&["rename", "#4", "Fix", "the", "login"]), EntryCommand::Rename(4, "Fix the login".into()));
    assert_eq!(
        rename(&["rename", "4", "--", "--verbose", "breaks"]),
        EntryCommand::Rename(4, "--verbose breaks".into())
    );
    assert_eq!(rename(&["rename", "4", "-", "x"]), EntryCommand::Rename(4, "- x".into()), "a dash is a word");
    assert!(parse(&["rename", "4", "x", "--json"]).unwrap().json);
    let error = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert_eq!(error(&["rename", "4"]), "rename needs the new title");
    assert_eq!(error(&["rename", "4", " "]), "rename needs the new title");
    assert_eq!(error(&["rename", "4", "--start", "x"]), "unknown rename option `--start`");
    assert_eq!(error(&["rename", "x", "y"]), "`x` isn't an entry id");
}

#[test]
fn rename_saves_only_a_change_and_renames_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let mut brain = open();
    let new =
        NewEntry { kind: Kind::Decision, title: "Use SQL".into(), tags: vec!["db".into()], ..NewEntry::default() };
    let id = brain.add(new).unwrap();
    assert!(retitle(&mut brain, id, "Use markdown\nfiles ").unwrap(), "a decision's title too");
    let saved = open();
    let entry = saved.entry(id).unwrap();
    assert_eq!((entry.title.as_str(), entry.tags.as_slice()), ("Use markdown files", &["db".to_string()][..]));
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(names.iter().any(|n| n.to_string_lossy().ends_with("-use-markdown-files.md")), "{names:?}");
    assert!(!names.iter().any(|n| n.to_string_lossy().contains("use-sql")), "{names:?}");
    assert!(!retitle(&mut brain, id, " Use markdown files").unwrap(), "the same once on one line");
    assert!(retitle(&mut brain, 9, "x").unwrap_err().to_string().contains("no entry #9"));
}

#[test]
fn tag_saves_only_a_change_and_colors_a_new_tag() {
    let dir = tempfile::tempdir().unwrap();
    let open = || Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let mut brain = open();
    let new = NewEntry {
        kind: Kind::Note,
        title: "Login flow".into(),
        tags: vec!["a".into(), "b".into()],
        ..NewEntry::default()
    };
    let id = brain.add(new).unwrap();
    let (add, remove) = (|t: &str| TagChange::Add(t.into()), |t: &str| TagChange::Remove(t.into()));
    assert!(retag(&mut brain, id, &[add("c"), remove("a"), add("b")]).unwrap(), "a note's tags too");
    let saved = open();
    assert_eq!(saved.entry(id).unwrap().tags, ["b", "c"], "added at the end, once");
    assert!(saved.tag_colors.get("c").is_some(), "as the app's form saves them");
    assert!(!retag(&mut brain, id, &[add("b"), remove("a")]).unwrap(), "nothing to change");
    assert!(!retag(&mut brain, id, &[add("a"), remove("a")]).unwrap(), "in order: added, then removed");
    assert!(retag(&mut brain, 9, &[add("a")]).unwrap_err().to_string().contains("no entry #9"));
}

#[test]
fn questions_proposals_and_verdicts() {
    assert_eq!(parse(&["ask", "4", "-"]).unwrap().command, EntryCommand::Ask(4, Text::Stdin));
    let EntryCommand::Propose(4, decision) = parse(&["propose", "4", "--body", "-", "Use", "Redis"]).unwrap().command
    else {
        panic!("a proposal for #4")
    };
    assert_eq!((decision.title.as_str(), decision.body), ("Use Redis", Some(Text::Stdin)));
    assert!(parse(&["propose", "4", "--note", "x"]).is_err(), "it's a decision");
    assert!(parse(&["propose", "4", "--start", "x"]).unwrap_err().to_string().contains("leave out --note"));
    assert_eq!(parse(&["accept", "9"]).unwrap().command, EntryCommand::Resolve(9, DecisionState::Accepted, None));
    assert_eq!(
        parse(&["reject", "9", "too", "costly"]).unwrap().command,
        EntryCommand::Resolve(9, DecisionState::Rejected, Some(Text::Given("too costly".into())))
    );
    assert!(parse(&["reject", "9"]).is_err(), "rejecting needs why");
}

#[test]
fn wait_ends_on_a_persons_answer_or_verdict() {
    let eight = Some(Duration::from_mins(8));
    assert_eq!(parse(&["wait", "#6"]).unwrap().command, EntryCommand::Wait(6, eight));
    let two = Some(Duration::from_secs(120));
    assert_eq!(parse(&["wait", "6", "--timeout", "2"]).unwrap().command, EntryCommand::Wait(6, two));
    assert_eq!(parse(&["wait", "6", "--timeout", "0"]).unwrap().command, EntryCommand::Wait(6, None), "no limit");
    assert!(parse(&["wait", "6", "now"]).is_err());
    assert!(parse(&["wait", "6", "--timeout"]).is_err());
    let dir = tempfile::tempdir().unwrap();
    let open = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let mut brain = Brain { author: crate::model::Author::Agent, ..open };
    let new = |title: &str| NewEntry { title: title.into(), ..NewEntry::default() };
    let task = brain.add(new("Rate-limit login")).unwrap();
    let settled_on = |brain: &Brain, id| settled(brain.entry(id).unwrap(), None);
    let head = format!("#{task} Rate-limit login");
    assert_eq!(settled_on(&brain, task).unwrap(), format!("{head}: not waiting for an answer (todo)"));
    wait(&brain, task, None).expect("nothing to wait for: it returns at once");
    let note = brain.add(NewEntry { kind: Kind::Note, ..new("Webhooks repeat") }).unwrap();
    assert_eq!(
        settled_on(&brain, note).unwrap(),
        format!("#{note} Webhooks repeat: a note, not waiting for an answer")
    );
    // At once, not when the time is up.
    let missing = wait(&brain, 99, Some(Duration::from_secs(5))).unwrap_err();
    assert_eq!(missing.downcast::<ApiError>().unwrap(), ApiError::NotFound(99));

    brain.ask(task, "Per IP or per account?").unwrap();
    assert_eq!(settled_on(&brain, task), None);
    // On a thread, so a limit that never passes fails here instead of hanging the run.
    let (sent, got) = std::sync::mpsc::channel();
    let store = dir.path().to_path_buf();
    std::thread::spawn(move || {
        let brain = Brain::open(crate::store::Store::at(&store).unwrap()).unwrap();
        sent.send(wait(&brain, task, Some(Duration::ZERO)).unwrap_err().to_string()).unwrap();
    });
    let timed_out = got.recv_timeout(Duration::from_secs(10)).expect("stopped at the time limit");
    assert!(timed_out.starts_with(&format!("no answer on #{task} yet")), "{timed_out}");
    brain.add_comment(task, "Checking the logs meanwhile.").unwrap();
    assert_eq!(settled_on(&brain, task), None, "an agent's comment isn't an answer");
    brain.author = crate::model::Author::Human;
    brain.add_comment(task, "Per account").unwrap();
    assert_eq!(settled_on(&brain, task).unwrap(), format!("{head}: answered\n\nPer account"));
    // Answered and moved on before `wait` looked again: the answer to the question it found is still said.
    let asked_at = brain.entry(task).unwrap().comments.iter().rev().find(|c| c.question).unwrap().created;
    brain.set_status(task, Status::Todo).unwrap();
    assert_eq!(
        settled(brain.entry(task).unwrap(), Some(asked_at)).unwrap(),
        format!("{head}: answered, now todo\n\nPer account")
    );
    brain.set_status(task, Status::Parked).unwrap();

    brain.author = crate::model::Author::Agent;
    let decision = brain.propose(task, new("Use Redis")).unwrap();
    assert_eq!(settled_on(&brain, decision), None, "proposed");
    assert_eq!(settled_on(&brain, task), None, "the task asks about it");
    brain.author = crate::model::Author::Human;
    brain.resolve(decision, DecisionState::Rejected, "too heavy").unwrap();
    assert_eq!(
        settled_on(&brain, decision).unwrap(),
        format!("#{decision} Use Redis: rejected\n\nRejected: too heavy")
    );
    assert!(
        settled_on(&brain, task).unwrap().ends_with(&format!("Rejected decision #{decision}, Use Redis: too heavy"))
    );
}

#[test]
fn a_wait_longer_than_any_is_refused_rather_than_cut_short() {
    let error = minutes("999999999999999999").unwrap_err().to_string();
    assert!(error.contains("longer than any wait"), "{error}");
    assert_eq!(minutes("2").unwrap(), Some(Duration::from_secs(120)));
}

#[test]
fn waiting_on_an_entry_deleted_meanwhile_says_its_gone_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let task = brain.add(NewEntry { title: "Rate-limit login".into(), ..NewEntry::default() }).unwrap();
    brain.ask(task, "Per IP or per account?").unwrap();
    let file = brain.entry(task).unwrap().path.clone().unwrap();
    let deleter = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        std::fs::remove_file(file).unwrap();
    });
    let started = std::time::Instant::now();
    let error = wait(&brain, task, Some(Duration::from_secs(60))).unwrap_err();
    deleter.join().unwrap();
    assert_eq!(error.downcast::<ApiError>().unwrap(), ApiError::NotFound(task));
    assert!(started.elapsed() < Duration::from_secs(10), "not after the time limit");
}

#[test]
fn waiting_on_an_entry_missing_from_one_look_carries_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let task = brain.add(NewEntry { title: "Rate-limit login".into(), ..NewEntry::default() }).unwrap();
    brain.ask(task, "Per IP or per account?").unwrap();
    let asked = || Ok(brain.store.load_entries().unwrap().0);
    // Gone from one look, as a file renamed for a new title is gone between listing and reading it.
    let mut watch = Watch::default();
    assert!(watch.look(task, asked()).is_none());
    assert!(watch.look(task, Ok(Vec::new())).is_none(), "looked at again");
    assert!(watch.look(task, asked()).is_none());
    assert!(watch.look(task, Ok(Vec::new())).is_none(), "a miss after it was back is a first miss again");
    let mut gone = Watch::default();
    assert!(gone.look(task, asked()).is_none());
    assert!(gone.look(task, Ok(Vec::new())).is_none());
    let error = gone.look(task, Ok(Vec::new())).unwrap().unwrap_err();
    assert_eq!(error.downcast::<ApiError>().unwrap(), ApiError::NotFound(task), "not there twice in a row");

    brain.author = crate::model::Author::Human;
    brain.add_comment(task, "Per account").unwrap();
    let answered = watch.look(task, Ok(brain.store.load_entries().unwrap().0)).unwrap().unwrap();
    assert_eq!(answered, format!("#{task} Rate-limit login: answered\n\nPer account"));
}

#[test]
fn a_wait_reads_its_entrys_file_alone_unless_renamed_by_hand() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    for title in ["one", "two", "three"] {
        brain.add(NewEntry { title: title.into(), ..NewEntry::default() }).unwrap();
    }
    let ids = |tasks: Vec<crate::model::Task>| tasks.iter().map(|task| task.id).collect::<Vec<_>>();
    assert_eq!(ids(read_for(&brain.store, 2).unwrap()), [2]);
    std::fs::rename(dir.path().join("0002-two.md"), dir.path().join("two.md")).unwrap();
    let mut all = ids(read_for(&brain.store, 2).unwrap());
    all.sort_unstable();
    assert_eq!(all, [1, 2, 3], "every entry, to find it");
}

#[test]
fn a_task_moved_on_unanswered_says_so_rather_than_quote_an_older_comment_or_its_question() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let task = brain.add(NewEntry { title: "Rate-limit login".into(), ..NewEntry::default() }).unwrap();
    brain.add_comment(task, "Login is slow on mobile.").unwrap();
    // Times are whole seconds: the person's comment is from before the question, not the same second.
    std::thread::sleep(Duration::from_millis(1100));
    brain.author = crate::model::Author::Agent;
    brain.ask(task, "Per IP or per account?").unwrap();
    let asked_at = brain.entry(task).unwrap().comments.iter().rev().find(|c| c.question).unwrap().created;
    brain.set_status(task, Status::Todo).unwrap();
    assert_eq!(
        settled(brain.entry(task).unwrap(), Some(asked_at)).unwrap(),
        format!("#{task} Rate-limit login: not waiting for an answer (todo)")
    );
}

#[test]
fn a_wait_fails_at_once_on_a_folder_it_cant_read_but_looks_again_after_its_first_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("brain");
    let mut brain = Brain::open(crate::store::Store::at(&path).unwrap()).unwrap();
    let task = brain.add(NewEntry { title: "Rate-limit login".into(), ..NewEntry::default() }).unwrap();
    brain.author = crate::model::Author::Agent;
    brain.ask(task, "Per IP or per account?").unwrap();

    // The folder caught mid-change after the first look: looked at again, until the answer is there.
    let away = dir.path().join("away");
    let (from, to) = (path.clone(), away.clone());
    // On Windows a folder `wait` is reading that moment can't be renamed: tried again.
    let rename = |from: &std::path::Path, to: &std::path::Path| {
        let mut tries = 0;
        while let Err(e) = std::fs::rename(from, to) {
            tries += 1;
            assert!(tries < 500, "{e}");
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    let mover = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        rename(&from, &to);
        std::thread::sleep(Duration::from_millis(2500));
        rename(&to, &from);
        let mut brain = Brain::open(crate::store::Store::at(&from).unwrap()).unwrap();
        brain.add_comment(task, "Per account").unwrap();
    });
    wait(&brain, task, Some(Duration::from_secs(60))).expect("the answer, once the folder is back");
    mover.join().unwrap();

    std::fs::rename(&path, &away).unwrap();
    let started = std::time::Instant::now();
    let error = wait(&brain, task, Some(Duration::from_secs(60))).unwrap_err().to_string();
    assert!(!error.starts_with("no answer"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(10), "not after the time limit");
}

#[test]
fn the_agents_command_table_is_the_usage() {
    // On Windows, git may check the docs out with CRLF line endings.
    let docs = include_str!("../../../docs/cli.md").replace("\r\n", "\n");
    let table = docs.split("\n## Commands for agents and scripts\n").nth(1).expect("the section");
    let table = table.trim_start().split("\n\n").next();
    let rows: Vec<&str> = table
        .expect("its table")
        .lines()
        .skip(2)
        .map(|row| row.strip_prefix("| `").and_then(|row| row.split_once("` |")).expect("a row naming a command").0)
        .collect();
    // A command starts at the margin (the first one's, after the string's escaped line break, without it); its
    // synopsis ends where its description starts, on its line or the next.
    let synopses: Vec<String> = USAGE
        .lines()
        .map(|line| line.strip_prefix("  ").unwrap_or(line))
        .filter(|line| !line.starts_with(' '))
        .map(|line| line.split("   ").next().unwrap_or(line).replace('|', "\\|"))
        .collect();
    for synopsis in &synopses {
        assert!(rows.contains(&synopsis.as_str()), "docs/cli.md's command table has a row for `{synopsis}`");
    }
    // `list` is the main usage's; the table shows it for what an agent lists. Any other row is one that drifted.
    for row in rows.iter().filter(|&&row| row != "list notes decisions") {
        assert!(synopses.iter().any(|s| s == row), "`{row}`, in docs/cli.md's command table, isn't in the usage");
    }
}

#[test]
fn await_takes_an_id_and_a_url_or_clear() {
    let url = "https://github.com/o/r/pull/12";
    let args = parse(&["await", "#4", url, "--json"]).unwrap();
    assert!(args.json);
    assert_eq!(args.command, EntryCommand::Await(4, Some(url.to_string())));
    assert_eq!(parse(&["await", "4", "--clear"]).unwrap().command, EntryCommand::Await(4, None));
    for bad in [
        &["await"][..],
        &["await", "4"],
        &["await", "x", url],
        &["await", "4", url, "--clear"],
        &["await", "4", "a", "b"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
    assert_eq!(parse(&["await", "4", url]).unwrap().alone(), Some(4), "it writes one entry's file only");
    assert_eq!(parse(&["await", "4", url, "--json"]).unwrap().alone(), None);
}

#[test]
fn await_records_the_page_and_says_when_nothing_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let id = brain.add(NewEntry { title: "Ship it".into(), ..NewEntry::default() }).unwrap();
    let url = "https://github.com/o/r/pull/12";
    let run = |args: &[&str]| {
        let brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
        parse(args).unwrap().run(brain)
    };
    run(&["await", &id.to_string(), url]).unwrap();
    let read =
        || Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap().entry(id).unwrap().waits_on.clone();
    assert_eq!(read().as_deref(), Some(url));
    assert!(run(&["await", &id.to_string(), "soon"]).is_err(), "not a URL");
    assert_eq!(read().as_deref(), Some(url), "left as it was");
    run(&["await", &id.to_string(), "--clear"]).unwrap();
    assert_eq!(read(), None);
}

#[test]
fn review_and_retire_take_an_id_and_retire_takes_why() {
    assert_eq!(parse(&["review", "#4"]).unwrap().command, EntryCommand::Review(4));
    assert!(parse(&["review"]).is_err(), "an id is needed");
    assert!(parse(&["review", "4", "x"]).is_err(), "nothing else");
    assert_eq!(parse(&["retire", "4"]).unwrap().command, EntryCommand::Retire(4, None));
    assert_eq!(
        parse(&["retire", "4", "no", "longer", "true"]).unwrap().command,
        EntryCommand::Retire(4, Some(Text::Given("no longer true".into())))
    );
    assert_eq!(parse(&["retire", "4", "-"]).unwrap().command, EntryCommand::Retire(4, Some(Text::Stdin)));
    let mut args = parse(&["retire", "4", "--json"]).unwrap();
    assert!(args.json && args.alone().is_none(), "JSON names the entries linked to it");
    args.json = false;
    assert_eq!(args.alone(), Some(4), "it changes that entry alone");
    assert_eq!(parse(&["review", "5"]).unwrap().alone(), Some(5));
}

#[test]
fn add_replaces_a_note_by_id_and_only_for_a_note() {
    let EntryCommand::Add(add) = parse(&["add", "--note", "--replaces", "#3", "New", "one"]).unwrap().command else {
        panic!("an add")
    };
    assert_eq!((add.replaces, add.title.as_str()), (Some(3), "New one"));
    let EntryCommand::Add(add) = parse(&["add", "--note", "x"]).unwrap().command else { panic!("an add") };
    assert_eq!(add.replaces, None);
    assert!(parse(&["add", "--replaces", "3", "x"]).is_err(), "a task doesn't replace a note");
    assert!(parse(&["add", "--decision", "--replaces", "3", "x"]).is_err());
    assert!(parse(&["add", "--note", "--replaces"]).is_err(), "it needs an id");
    assert!(parse(&["add", "--note", "--replaces", "x", "y"]).is_err(), "an id");
    assert!(parse(&["propose", "4", "--replaces", "3", "x"]).is_err(), "a proposal is a decision");
}

#[test]
fn archive_takes_ids_or_its_rule() {
    use jiff::SignedDuration;
    let said = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert!(said(&["archive", "--after"]).contains("--after needs an age"));
    assert!(said(&["archive", "--soon"]).contains("unknown archive option `--soon`"));
    let days = |n: i64| SignedDuration::from_hours(n * 24);
    assert_eq!(parse(&["archive", "3", "#4", "3"]).unwrap().command, EntryCommand::Archive(vec![3, 4]));
    assert_eq!(parse(&["unarchive", "5"]).unwrap().command, EntryCommand::Unarchive(vec![5]));
    assert_eq!(parse(&["archive"]).unwrap().command, EntryCommand::ArchiveRule(ArchiveRule::Show));
    assert_eq!(
        parse(&["archive", "--after", "30d"]).unwrap().command,
        EntryCommand::ArchiveRule(ArchiveRule::After(days(30)))
    );
    assert_eq!(
        parse(&["archive", "--after", "2w"]).unwrap().command,
        EntryCommand::ArchiveRule(ArchiveRule::After(days(14)))
    );
    assert_eq!(parse(&["archive", "--after", "off"]).unwrap().command, EntryCommand::ArchiveRule(ArchiveRule::Off));
    let bad: [&[&str]; 9] = [
        &["archive", "--after"],
        &["archive", "--after", "soon"],
        &["archive", "--after", "0d"],
        &["archive", "--after", "30d", "extra"],
        &["archive", "--soon"],
        &["archive", "x"],
        &["archive", "3", "--after", "30d"],
        &["unarchive"],
        &["unarchive", "--after", "off"],
    ];
    for args in bad {
        assert!(parse(args).is_err(), "{args:?}");
    }
}

#[test]
fn the_archive_rule_is_saved_and_said() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let saved = |dir: &std::path::Path| {
        crate::store::Store::at(dir).unwrap().load_settings().unwrap().archive_after.map(crate::model::fmt_setting_age)
    };
    run_archive_rule(&mut brain, ArchiveRule::Show, false).unwrap();
    assert_eq!(saved(dir.path()), None, "showing changes nothing");
    run_archive_rule(&mut brain, ArchiveRule::After(SignedDuration::from_hours(30 * 24)), true).unwrap();
    assert_eq!(saved(dir.path()).as_deref(), Some("30d"));
    assert_eq!(brain.archive_after, Some(SignedDuration::from_hours(30 * 24)));
    run_archive_rule(&mut brain, ArchiveRule::Off, false).unwrap();
    assert_eq!(saved(dir.path()), None);
    assert_eq!(brain.archive_after, None);
    assert!(!dir.path().join("settings").exists(), "nothing set, no file");
}

#[test]
fn docs_links_takes_on_off_or_nothing() {
    assert_eq!(parse(&["docs-links"]).unwrap().command, EntryCommand::DocsLinks(None));
    assert_eq!(parse(&["docs-links", "on"]).unwrap().command, EntryCommand::DocsLinks(Some(true)));
    assert_eq!(parse(&["docs-links", "off"]).unwrap().command, EntryCommand::DocsLinks(Some(false)));
    let said = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert!(said(&["docs-links", "maybe"]).contains("`maybe` isn't on or off"));
    assert!(said(&["docs-links", "on", "extra"]).contains("unexpected argument `extra`"));
    assert!(said(&["docs-links", "on", "off", "x"]).contains("unexpected argument `off`"));
}

#[test]
fn docs_links_is_saved_in_the_settings_and_said() {
    let dir = tempfile::tempdir().unwrap();
    let brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let saved = || crate::store::Store::at(dir.path()).unwrap().load_settings().unwrap().docs_links;
    run_docs_links(&brain, None, false).unwrap();
    assert!(!saved(), "showing changes nothing");
    assert!(!dir.path().join("settings").exists());
    run_docs_links(&brain, Some(true), false).unwrap();
    assert!(saved());
    assert_eq!(std::fs::read_to_string(dir.path().join("settings")).unwrap(), "docs-links: on\n");
    run_docs_links(&brain, None, true).unwrap();
    assert!(saved(), "showing it keeps it");
    run_docs_links(&brain, Some(false), true).unwrap();
    assert!(!saved());
    assert!(!dir.path().join("settings").exists(), "nothing set, no file");
}

#[test]
fn people_are_named_when_adding_assigning_searching_and_commenting() {
    let args = parse(&["add", "--assign", "Ana, @bo", "--assign", "ANA", "Fix", "--tag", "x", "login"]).unwrap();
    let EntryCommand::Add(add) = args.command else { panic!("{:?}", args.command) };
    assert_eq!(add.assigned, ["Ana", "bo", "ANA"], "made one in the entry");
    assert_eq!(add.into_new_entry().unwrap().assigned, ["Ana", "bo", "ANA"]);
    assert!(parse(&["add", "title", "--assign"]).is_err(), "a name is needed");

    let command = |args: &[&str]| parse(args).unwrap().command;
    let names = |words: &[&str]| words.iter().map(|w| (*w).to_string()).collect::<Vec<_>>();
    assert_eq!(command(&["assign", "#4", "Ana,", "@bo", "ana"]), EntryCommand::Assign(4, names(&["Ana", "bo"])));
    assert_eq!(command(&["unassign", "4", "bo"]), EntryCommand::Unassign(4, names(&["bo"])));
    let error = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert_eq!(error(&["assign", "4"]), "assign needs the names of the people");
    assert_eq!(error(&["unassign", "4", "@"]), "unassign needs the names of the people");
    assert_eq!(error(&["assign"]), "an entry id is needed");

    assert_eq!(
        command(&["comment", "4", "--as", "@Ana", "found", "it"]),
        EntryCommand::Comment(4, Text::Given("found it".into()), Some("Ana".into()))
    );
    assert_eq!(
        command(&["comment", "4", "--as", "ana", "-"]),
        EntryCommand::Comment(4, Text::Stdin, Some("ana".into()))
    );
    assert_eq!(
        command(&["comment", "4", "found", "--as", "it"]),
        EntryCommand::Comment(4, Text::Given("found --as it".into()), None),
        "--as only goes right after the id"
    );
    assert_eq!(error(&["comment", "4", "--as"]), "--as needs a name");
    assert!(error(&["comment", "4", "--as", "a b", "text"]).starts_with("--as takes one name"));
    assert_eq!(error(&["comment", "4", "--as", "ana"]), "comment needs its text: TEXT, or - to read it from stdin");

    let now = parse_ts("2026-11-30 12:00").unwrap();
    let args = |words: &[&str]| search_args(words.iter().map(|w| (*w).to_string()).collect(), now);
    let (words, filter) = args(&["--assigned", "@Ana", "login"]).unwrap();
    assert_eq!((words.as_str(), filter.assigned.as_deref()), ("login", Some("Ana")));
    assert!(!filter.is_empty() && args(&["--assigned"]).is_err() && args(&["--assigned", "a b"]).is_err());
    assert!(parse(&["search", "--assigned", "ana"]).is_ok(), "a filter alone searches");
}

#[test]
fn context_ends_with_the_old_instructions_line_only_where_there_is_one() {
    let (root, central) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    crate::cli::init::init_steps(root.path(), Some("shop"), None, central.path()).unwrap();
    let open = || Brain::open_in(crate::store::Store::at(root.path().join(".brain")).unwrap(), central.path()).unwrap();
    let current = context_text(&open());
    assert!(!current.contains("kb update"), "{current}");
    let file = root.path().join("CLAUDE.md");
    let text = std::fs::read_to_string(&file).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let old = text.replacen(&format!("v{version}"), "v0.8.0", 1);
    assert_ne!(old, text);
    std::fs::write(&file, old).unwrap();
    let said = context_text(&open());
    let line = format!("Your instructions in CLAUDE.md are from 0.8.0 (kb is {version}): run `kb update`.\n");
    assert!(said.ends_with(&line), "{said}");
    assert_eq!(said.matches("kb update").count(), 1);
}

/// Runs `args` as `author` on the brain in `dir`.
fn run_as(dir: &std::path::Path, author: Author, args: &[&str]) -> Result<()> {
    let brain = Brain::open(crate::store::Store::at(dir).unwrap()).unwrap();
    parse(args).unwrap().run(Brain { author, ..brain })
}

#[test]
fn an_agent_cant_finish_a_task_without_the_comment_with_done_checked_and_not_checked() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let id = brain.add(NewEntry { title: "Ship it".into(), start: true, ..NewEntry::default() }).unwrap();
    let status = || Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap().entry(id).unwrap().status;
    let (id_text, done) = (id.to_string(), ["done", &id.to_string()]);
    // No comment, then one that doesn't say it all: refused, with the command that fixes it.
    let refused = run_as(dir.path(), Author::Agent, &done).unwrap_err().to_string();
    assert!(refused.starts_with(&format!("#{id} can't be done yet: no comment since it was started has")), "{refused}");
    assert!(refused.contains("`Done:`, `Checked:` and `Not checked:`"), "{refused}");
    assert!(
        refused.contains(&format!("`kb comment {id} \"Done:")) && refused.contains(&format!("then `kb done {id}`"))
    );
    assert!(refused.contains(&format!("`kb ask {id} TEXT`")), "{refused}");
    run_as(dir.path(), Author::Agent, &["comment", &id_text, "Done: it. Checked: tests."]).unwrap();
    assert!(run_as(dir.path(), Author::Agent, &done).is_err());
    assert_eq!(status(), Status::Doing);
    // `--no-evidence` is the user's.
    let flag = run_as(dir.path(), Author::Agent, &["done", &id_text, "--no-evidence"]).unwrap_err().to_string();
    assert!(flag.starts_with("--no-evidence is for the user. Run `kb comment"), "{flag}");
    assert!(flag.contains(&format!("then `kb done {id}`")) && flag.contains(&format!("`kb ask {id} TEXT`")), "{flag}");
    assert_eq!(status(), Status::Doing);
    run_as(dir.path(), Author::Agent, &["comment", &id_text, "Done: it. Checked: tests. Not checked: the app."])
        .unwrap();
    run_as(dir.path(), Author::Agent, &done).unwrap();
    assert_eq!(status(), Status::Done);
}

#[test]
fn a_person_keeps_the_warning_and_the_flag_and_other_moves_are_free_for_agents() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let id = brain.add(NewEntry { title: "Ship it".into(), start: true, ..NewEntry::default() }).unwrap();
    let note = brain.add(NewEntry { title: "A note".into(), kind: Kind::Note, ..NewEntry::default() }).unwrap();
    let status = |id: u32| Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap().entry(id).unwrap().status;
    let id_text = id.to_string();
    // Parking and starting again need no evidence, for an agent either.
    run_as(dir.path(), Author::Agent, &["park", &id_text]).unwrap();
    run_as(dir.path(), Author::Agent, &["start", &id_text]).unwrap();
    // A person finishes with or without it (it only warns on stderr).
    run_as(dir.path(), Author::Human, &["done", &id_text, "--no-evidence"]).unwrap();
    assert_eq!(status(id), Status::Done);
    run_as(dir.path(), Author::Agent, &["done", &id_text]).unwrap();
    assert_eq!(status(id), Status::Done, "already done: nothing to ask for");
    run_as(dir.path(), Author::Human, &["start", &id_text]).unwrap();
    run_as(dir.path(), Author::Human, &["done", &id_text]).unwrap();
    // An entry that isn't a task is no business of the check.
    let said = run_as(dir.path(), Author::Agent, &["done", &note.to_string()]).err().map(|e| e.to_string());
    assert!(said.as_deref().is_none_or(|e| !e.contains("can't be done yet")), "{said:?}");
}

#[test]
fn attach_takes_a_file_url_or_dash_and_its_options_anywhere() {
    let attach = |args: &[&str]| match parse(args).unwrap().command {
        EntryCommand::Attach(a) => a,
        other => panic!("{other:?}"),
    };
    let plain = attach(&["attach", "#3", "shot.png"]);
    assert_eq!(
        (plain.id, plain.what.as_str(), plain.mode, plain.name, plain.comment),
        (3, "shot.png", Mode::Auto, None, false)
    );
    let all = attach(&["attach", "3", "--name", "a b.png", "-", "--import", "--comment"]);
    assert_eq!(
        (all.what.as_str(), all.mode, all.name.as_deref(), all.comment),
        ("-", Mode::Import, Some("a b.png"), true)
    );
    assert_eq!(attach(&["attach", "3", "--reference", "docs/x.pdf", "--reference"]).mode, Mode::Reference);
    assert_eq!(attach(&["attach", "3", "--", "--odd.png"]).what, "--odd.png");
    assert_eq!(attach(&["attach", "3", "https://example.com/x.png"]).what, "https://example.com/x.png");
    let said = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert!(said(&["attach", "3"]).contains("needs the file or URL"));
    assert!(said(&["attach"]).contains("an entry id is needed"));
    assert!(said(&["attach", "3", "a", "b"]).contains("one file or URL, not also `b`"));
    assert!(said(&["attach", "3", "a", "--", "b", "c"]).contains("not also `c`"));
    assert!(said(&["attach", "3", "a", "--import", "--reference"]).contains("give one"));
    assert!(said(&["attach", "3", "a", "--copy"]).contains("unknown attach option `--copy`"));
    assert!(said(&["attach", "3", "a", "--name"]).contains("--name needs"));
}

#[test]
fn import_limit_takes_a_size_default_or_nothing() {
    let rule = |args: &[&str]| match parse(args).unwrap().command {
        EntryCommand::ImportLimit(rule) => rule,
        other => panic!("{other:?}"),
    };
    assert_eq!(rule(&["import-limit"]), LimitRule::Show);
    assert_eq!(rule(&["import-limit", "default"]), LimitRule::Default);
    assert_eq!(rule(&["import-limit", "50MB"]), LimitRule::Size(50 * 1024 * 1024));
    assert_eq!(rule(&["import-limit", "2gb"]), LimitRule::Size(2 << 30));
    let said = |args: &[&str]| parse(args).unwrap_err().to_string();
    assert!(said(&["import-limit", "big"]).contains("`big` isn't a size"));
    assert!(said(&["import-limit", "0"]).contains("isn't a size"));
    assert!(said(&["import-limit", "1MB", "x"]).contains("unexpected argument `x`"));
}

#[test]
fn import_limit_is_saved_in_the_settings_and_said() {
    let dir = tempfile::tempdir().unwrap();
    let brain = Brain::open(crate::store::Store::at(dir.path()).unwrap()).unwrap();
    let saved = || crate::store::Store::at(dir.path()).unwrap().load_settings().unwrap().import_limit;
    run_import_limit(&brain, LimitRule::Show, false).unwrap();
    assert_eq!(saved(), None);
    assert!(!dir.path().join("settings").exists(), "showing changes nothing");
    run_import_limit(&brain, LimitRule::Size(10 << 20), true).unwrap();
    assert_eq!(saved(), Some(10 << 20));
    assert_eq!(std::fs::read_to_string(dir.path().join("settings")).unwrap(), "import-limit: 10MB\n");
    run_import_limit(&brain, LimitRule::Default, false).unwrap();
    assert_eq!(saved(), None);
    assert!(!dir.path().join("settings").exists(), "nothing set, no file");
}

#[test]
fn attach_links_a_file_and_says_where() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(crate::store::Store::at(dir.path().join(".brain")).unwrap()).unwrap();
    brain.add(NewEntry { title: "T".into(), ..Default::default() }).unwrap();
    let file = dir.path().join("in-project.txt");
    std::fs::write(&file, "x").unwrap();
    let args = |what: &str, comment| AttachArgs { id: 1, what: what.into(), mode: Mode::Auto, name: None, comment };
    run_attach(&mut brain, &args(file.to_str().unwrap(), false), false).unwrap();
    run_attach(&mut brain, &args("https://example.com/a.png", true), true).unwrap();
    let task = brain.entry(1).unwrap();
    assert_eq!(task.description, "[in-project.txt](in-project.txt)");
    assert_eq!(task.comments[0].body, "![](https://example.com/a.png)");
}

#[test]
fn each_status_word_moves_to_its_status() {
    for (word, status) in
        [("start", Status::Doing), ("park", Status::Parked), ("done", Status::Done), ("todo", Status::Todo)]
    {
        assert_eq!(parse(&[word, "4"]).unwrap().command, EntryCommand::SetStatus(4, status, false), "{word}");
    }
}
