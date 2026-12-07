use super::*;
use crate::model::{Task, now};
use crate::store::Store;
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;

/// A console that is, or isn't, a terminal, and answers what it was given; it keeps what it was asked.
struct Fake {
    terminal: bool,
    answers: VecDeque<String>,
    asked: Vec<String>,
}

impl Fake {
    fn terminal(answers: &[&str]) -> Self {
        Self { terminal: true, answers: answers.iter().map(ToString::to_string).collect(), asked: Vec::new() }
    }

    fn pipe() -> Self {
        Self { terminal: false, ..Self::terminal(&[]) }
    }
}

impl Console for Fake {
    fn is_terminal(&self) -> bool {
        self.terminal
    }

    fn ask(&mut self, prompt: &str) -> Result<String> {
        self.asked.push(prompt.to_string());
        self.answers.pop_front().context("nobody answers")
    }
}

/// A central brain with project `shop`, one repository with a task assigned to Ana, who speaks in its comment.
fn shop() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dir = code.path().join("api/.brain");
    Store::at(&dir).unwrap().save(&mut Task::new(1, "login".into(), now())).unwrap();
    projects::register(central.path(), "shop", &dir).unwrap();
    projects::write_repo_card(&dir, &projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() })
        .unwrap();
    let mut brain = crate::brain::Brain::open_in(Store::at(&dir).unwrap(), central.path()).unwrap();
    brain.assign(1, &["Ana".into()]).unwrap();
    brain.add_comment_as(1, "hello", "Ana").unwrap();
    (central, code, dir)
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(String::from).collect()
}

fn parse(line: &str) -> Result<UserCommand> {
    UserCommand::parse(words(line))
}

#[test]
fn the_words_after_user_parse_to_its_commands() {
    assert_eq!(parse("").unwrap(), UserCommand::List);
    assert_eq!(parse("add ana").unwrap(), UserCommand::Add("ana".into()));
    assert_eq!(parse("rename ana bo").unwrap(), UserCommand::Rename("ana".into(), "bo".into()));
    assert_eq!(parse("delete ana").unwrap(), UserCommand::Delete("ana".into()));
    let said = |line: &str| format!("{:#}", parse(line).unwrap_err());
    assert_eq!(said("add"), "user add needs a name");
    assert_eq!(said("rename ana"), "user rename needs the user's name and the new one");
    assert_eq!(said("rename"), "user rename needs the user's name and the new one");
    assert_eq!(said("delete"), "user delete needs a name");
    assert_eq!(said("add ana bo"), "unexpected argument `bo`");
    assert_eq!(said("rename ana bo cy"), "unexpected argument `cy`");
    assert_eq!(said("delete ana bo"), "unexpected argument `bo`");
    assert_eq!(said("remove ana"), "unknown user command `remove`: add, rename or delete, or none to list them");
    assert!(!UserCommand::List.writes() && UserCommand::Add("a".into()).writes());
    assert!(UserCommand::Rename("a".into(), "b".into()).writes() && UserCommand::Delete("a".into()).writes());
}

#[test]
fn listing_and_adding_are_open_to_a_shell_with_no_terminal() {
    let (central, _code, _dir) = shop();
    let c = central.path();
    let mut pipe = Fake::pipe();
    let mut run = |command: &str| run(&parse(command).unwrap(), c, "shop", None, &mut pipe);
    assert!(run("").unwrap().starts_with("Ana"), "the user `assign` made");
    assert_eq!(run("add bo").unwrap(), "bo is now a user");
    assert_eq!(run("add BO").unwrap(), "bo already is a user".replace("bo", "BO"));
    assert_eq!(run("add @cy").unwrap(), "cy is now a user");
    assert_eq!(run("").unwrap(), "Ana\nbo\ncy");
    assert_eq!(
        format!("{:#}", run("add a(b").unwrap_err()),
        "`a(b` isn't one name: a name has no spaces, commas or parentheses"
    );
    assert_eq!(pipe.asked, Vec::<String>::new(), "nobody is asked");
    let (empty, _code, _dir) = (tempfile::tempdir().unwrap(), (), ());
    let said = run_in(&UserCommand::List, empty.path());
    assert_eq!(said, "no users yet: `kb user add NAME`, or the first `--as` or `assign`, makes one");
}

fn run_in(command: &UserCommand, central: &Path) -> String {
    run(command, central, "shop", None, &mut Fake::pipe()).unwrap()
}

#[test]
fn delete_rename_and_profile_refuse_without_a_terminal_and_change_nothing() {
    let (central, _code, dir) = shop();
    let c = central.path();
    let folder = tempfile::tempdir().unwrap();
    profile::write(folder.path(), &profile::Profile { name: "Ana".into() }).unwrap();
    let before = fs::read_to_string(
        crate::brain::Brain::open(Store::at(&dir).unwrap()).unwrap().task(1).unwrap().path.clone().unwrap(),
    )
    .unwrap();
    for command in ["delete Ana", "rename Ana Cy"] {
        let mut pipe = Fake::pipe();
        let e = run(&parse(command).unwrap(), c, "shop", Some(folder.path()), &mut pipe).unwrap_err();
        let said = format!("{e:#}");
        assert!(
            said.contains("is for a person to run, in a terminal")
                && said.contains("ask the user to run it themselves"),
            "{said}"
        );
        assert!(pipe.asked.is_empty(), "never asked: {command}");
    }
    let mut pipe = Fake::pipe();
    let said = format!("{:#}", set_profile(folder.path(), "bo", &mut pipe).unwrap_err());
    assert!(said.starts_with("`kb profile NAME` is for a person to run"), "{said}");
    assert_eq!(pipe.asked, Vec::<String>::new());
    assert_eq!(users::list(c, "shop"), ["Ana"]);
    assert_eq!(profile::read(folder.path()).unwrap().name, "Ana");
    let path = crate::brain::Brain::open(Store::at(&dir).unwrap()).unwrap().task(1).unwrap().path.clone().unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), before);
}

#[test]
fn the_name_must_be_typed_exactly_to_confirm() {
    let (central, _code, _dir) = shop();
    let c = central.path();
    for typed in ["", "ana", "Ana x", "n", "ANA"] {
        let mut person = Fake::terminal(&[typed]);
        let e = run(&UserCommand::Delete("Ana".into()), c, "shop", None, &mut person).unwrap_err();
        assert_eq!(format!("{e:#}"), "not confirmed: nothing changed", "{typed:?}");
        let e = run(&UserCommand::Rename("Ana".into(), "Cy".into()), c, "shop", None, &mut person);
        assert!(e.is_err(), "no answer left: it can't go on");
    }
    assert_eq!(users::list(c, "shop"), ["Ana"], "still a user");
    let mut person = Fake::terminal(&["  Ana  "]);
    run(&UserCommand::Delete("Ana".into()), c, "shop", None, &mut person).unwrap();
    assert_eq!(users::list(c, "shop"), Vec::<String>::new(), "the answer is trimmed");
}

#[test]
fn a_person_deletes_a_user_after_typing_the_name_and_only_the_entry_goes() {
    let (central, _code, dir) = shop();
    let c = central.path();
    let mut person = Fake::terminal(&["Ana"]);
    let said = run(&UserCommand::Delete("ana".into()), c, "shop", None, &mut person);
    assert_eq!(format!("{:#}", said.unwrap_err()), "not confirmed: nothing changed", "typed as the command has it");
    let mut person = Fake::terminal(&["ana"]);
    let said = run(&UserCommand::Delete("ana".into()), c, "shop", None, &mut person).unwrap();
    assert_eq!(said, "deleted the user ana: what names them is as it was");
    assert_eq!(person.asked.len(), 1);
    assert!(
        person.asked[0].contains("Delete the user ana?") && person.asked[0].ends_with("Type ana to confirm: "),
        "{:?}",
        person.asked
    );
    assert_eq!(users::list(c, "shop"), Vec::<String>::new());
    let task = crate::brain::Brain::open(Store::at(&dir).unwrap()).unwrap().task(1).unwrap().clone();
    assert_eq!(task.assigned, ["Ana"]);
    assert_eq!(task.comments[0].by.as_deref(), Some("Ana"));
    // Not a user (any more): refused before asking.
    let mut person = Fake::terminal(&["ana"]);
    let e = run(&UserCommand::Delete("ana".into()), c, "shop", None, &mut person).unwrap_err();
    assert_eq!(format!("{e:#}"), "`ana` isn't one of this board's users (`kb user` lists them)");
    assert_eq!(person.asked, Vec::<String>::new());
}

#[test]
fn a_person_renames_a_user_and_the_profile_follows_it() {
    let (central, _code, dir) = shop();
    let c = central.path();
    users::add(c, "shop", "Bo").unwrap();
    let folder = tempfile::tempdir().unwrap();
    profile::write(folder.path(), &profile::Profile { name: "ANA".into() }).unwrap();
    // Refused before asking: Bo is a user, and zed isn't.
    for (old, new) in [("Ana", "bo"), ("zed", "Cy"), ("Ana", "c y")] {
        let mut person = Fake::terminal(&[old]);
        let command = UserCommand::Rename(old.into(), new.into());
        assert!(run(&command, c, "shop", Some(folder.path()), &mut person).is_err(), "{old} {new}");
        assert!(person.asked.is_empty(), "{old} {new}");
    }
    let mut person = Fake::terminal(&["Ana"]);
    let said =
        run(&UserCommand::Rename("Ana".into(), "Cy".into()), c, "shop", Some(folder.path()), &mut person).unwrap();
    assert_eq!(said, "renamed Ana to Cy in 1 entry (the app's profile too, if it was Ana)");
    assert!(
        person.asked[0].contains("Rename the user Ana to Cy,") && person.asked[0].ends_with("Type Ana to confirm: "),
        "{:?}",
        person.asked
    );
    assert_eq!(users::list(c, "shop"), ["Cy", "Bo"]);
    let task = crate::brain::Brain::open(Store::at(&dir).unwrap()).unwrap().task(1).unwrap().clone();
    assert_eq!((task.assigned, task.comments[0].by.clone()), (vec!["Cy".to_string()], Some("Cy".to_string())));
    assert_eq!(profile::read(folder.path()).unwrap().name, "Cy", "the profile that was Ana's, in any case");
    // Another profile stays.
    profile::write(folder.path(), &profile::Profile { name: "Bo".into() }).unwrap();
    let mut person = Fake::terminal(&["Cy"]);
    let said =
        run(&UserCommand::Rename("Cy".into(), "Dee".into()), c, "shop", Some(folder.path()), &mut person).unwrap();
    assert!(said.starts_with("renamed Cy to Dee in 1 entry"), "{said}");
    assert_eq!(profile::read(folder.path()).unwrap().name, "Bo");
    // With no app folder, there is none to follow.
    let mut person = Fake::terminal(&["Dee"]);
    run(&UserCommand::Rename("Dee".into(), "Eve".into()), c, "shop", None, &mut person).unwrap();
    assert_eq!(users::list(c, "shop"), ["Eve", "Bo"]);
}

#[test]
fn a_rename_says_how_many_entries_it_changed() {
    assert_eq!(entries(0), "0 entries");
    assert_eq!(entries(1), "1 entry");
    assert_eq!(entries(2), "2 entries");
}

#[test]
fn a_person_sets_the_profile_after_typing_the_name() {
    let folder = tempfile::tempdir().unwrap();
    let mut wrong = Fake::terminal(&["bo"]);
    let e = set_profile(folder.path(), "Bo", &mut wrong).unwrap_err();
    assert_eq!(format!("{e:#}"), "not confirmed: nothing changed");
    assert_eq!(profile::read(folder.path()), None);
    let mut right = Fake::terminal(&["Bo"]);
    let said = set_profile(folder.path(), "Bo", &mut right).unwrap();
    assert!(said.contains("is now Bo"), "{said}");
    assert!(right.asked[0].ends_with("Type Bo to confirm: "), "{:?}", right.asked);
    assert_eq!(profile::read(folder.path()).unwrap().name, "Bo");
    let mut bad = Fake::terminal(&["ana bo"]);
    let e = set_profile(folder.path(), "ana bo", &mut bad).unwrap_err();
    assert!(format!("{e:#}").contains("isn't one name"), "typed right, but not a name");
}

#[test]
fn the_project_of_a_brain_is_its_registered_one_or_the_central_one() {
    let (central, _code, dir) = shop();
    assert_eq!(project_of(&dir, central.path()).unwrap(), "shop");
    assert_eq!(project_of(central.path(), central.path()).unwrap(), CENTRAL);
    let stray = tempfile::tempdir().unwrap();
    let e = format!("{:#}", project_of(stray.path(), central.path()).unwrap_err());
    assert!(e.contains("isn't a registered project's, nor the central brain"), "{e}");
}

#[test]
fn a_name_another_projects_list_has_can_be_added_and_deleted_in_this_one_alone() {
    let (central, _code, _dir) = shop();
    let c = central.path();
    assert_eq!(users::list(c, "shop"), ["Ana"]);
    let said = run(&UserCommand::Add("ana".into()), c, "blog", None, &mut Fake::pipe()).unwrap();
    assert_eq!(said, "ana is now a user");
    let mut person = Fake::terminal(&["ana"]);
    run(&UserCommand::Delete("ana".into()), c, "blog", None, &mut person).unwrap();
    assert_eq!(users::list(c, "blog"), Vec::<String>::new());
    assert_eq!(users::list(c, "shop"), ["Ana"], "shop's Ana is untouched");
}
