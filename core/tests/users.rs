use super::*;
use crate::model::{Task, now};
use std::fs;

/// A central brain with project `shop` of two repositories, `api` and `web`, each with two tasks and cards as `init`
/// makes them; the folders live as long as the returned ones.
fn shop() -> (tempfile::TempDir, tempfile::TempDir, [PathBuf; 2]) {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dirs = ["api", "web"].map(|repo| {
        let dir = code.path().join(repo).join(".brain");
        let store = Store::at(&dir).unwrap();
        for id in 1..=2 {
            store.save(&mut Task::new(id, format!("{repo} {id}"), now())).unwrap();
        }
        projects::register(central.path(), "shop", &dir).unwrap();
        let card = projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() };
        projects::write_repo_card(&dir, &card).unwrap();
        dir
    });
    (central, code, dirs)
}

fn open(dir: &Path) -> Brain {
    Brain::open(Store::at(dir).unwrap()).unwrap()
}

/// The brain in `dir` knowing the central brain, as `kb` opens it: whoever acts or is assigned becomes a user.
fn open_in(central: &Path, dir: &Path) -> Brain {
    Brain::open_in(Store::at(dir).unwrap(), central).unwrap()
}

#[test]
fn the_list_is_a_file_beside_the_projects_card_and_not_in_it() {
    let (central, _code, _dirs) = shop();
    let c = central.path();
    assert_eq!(list(c, "shop"), Vec::<String>::new());
    assert!(!exists(c, "shop"));
    projects::write_description(c, "shop", "An online shop.").unwrap();
    assert!(add(c, "shop", "Ana").unwrap());
    assert!(exists(c, "shop"));
    let file = c.join("projects/shop.users");
    assert_eq!(fs::read_to_string(&file).unwrap(), "# Users of shop\n\n- Ana\n");
    assert_eq!(projects::read_description(c, "shop"), "An online shop.", "the card is as it was");
    assert_eq!(fs::read_to_string(c.join("projects/shop.md")).unwrap(), "# shop\n\nAn online shop.\n");
    // A project whose name isn't its slug keeps its list as its card is named.
    projects::write_description(c, "Acme Corp", "x").unwrap();
    add(c, "Acme Corp", "bo").unwrap();
    let name = fs::read_dir(c.join("projects")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
    let users: Vec<String> = name
        .filter(|n| n.starts_with("acme-corp-") && Path::new(n).extension().is_some_and(|e| e == "users"))
        .collect();
    assert_eq!(users.len(), 1, "{users:?}");
    assert_eq!(list(c, "Acme Corp"), ["bo"]);
    assert_eq!(list(c, "shop"), ["Ana"], "each project its own");
}

#[test]
fn a_name_is_added_once_whatever_its_case_and_as_first_typed() {
    let (central, _code, _dirs) = shop();
    let c = central.path();
    assert!(add(c, "shop", "Ana").unwrap());
    assert!(!add(c, "shop", "ana").unwrap(), "already a user");
    assert!(!add(c, "shop", "@ANA").unwrap(), "a leading @ isn't part of a name");
    assert!(add(c, "shop", "bo").unwrap());
    assert_eq!(list(c, "shop"), ["Ana", "bo"]);
    assert!(has(c, "shop", "BO") && has(c, "shop", "ana") && !has(c, "shop", "cy"));
    for bad in ["", "ana bo", "a(b"] {
        let e = add(c, "shop", bad).unwrap_err().downcast::<ApiError>().unwrap();
        assert_eq!(e, ApiError::BadName(bad.into()));
    }
    assert_eq!(list(c, "shop"), ["Ana", "bo"], "nothing written for them");
}

#[test]
fn creating_a_user_refuses_one_that_exists_in_any_case() {
    let (central, _code, _dirs) = shop();
    let c = central.path();
    create(c, "shop", "Ana").unwrap();
    for taken in ["Ana", "ana", "ANA"] {
        let e = create(c, "shop", taken).unwrap_err().downcast::<ApiError>().unwrap();
        assert_eq!(e, ApiError::PersonExists(taken.into()));
    }
    assert!(
        create(c, "shop", "a b").unwrap_err().downcast::<ApiError>().is_ok_and(|e| matches!(e, ApiError::BadName(_)))
    );
    assert_eq!(list(c, "shop"), ["Ana"]);
}

#[test]
fn a_hand_written_list_is_read_once_each_and_ignoring_what_isnt_a_name_line() {
    let (central, _code, _dirs) = shop();
    let c = central.path();
    fs::create_dir_all(c.join("projects")).unwrap();
    fs::write(c.join("projects/shop.users"), "# Users of shop\n\nnotes\n- Ana\n-bo\n-  \n- ANA\n-   Cy  \n- \n")
        .unwrap();
    assert_eq!(list(c, "shop"), ["Ana", "Cy"]);
}

#[test]
fn deleting_a_user_takes_only_its_entry_and_the_name_can_be_made_again() {
    let (central, _code, dirs) = shop();
    let c = central.path();
    let mut api = open_in(c, &dirs[0]);
    api.assign(1, &["Ana".to_string()]).unwrap();
    api.add_comment_as(1, "hello", "Ana").unwrap();
    add(c, "shop", "Bo").unwrap();
    assert_eq!(list(c, "shop"), ["Ana", "Bo"]);
    let before = fs::read_to_string(api.task(1).unwrap().path.clone().unwrap()).unwrap();
    delete(c, "shop", "ana").unwrap();
    assert_eq!(list(c, "shop"), ["Bo"]);
    assert!(exists(c, "shop"));
    let after = fs::read_to_string(api.task(1).unwrap().path.clone().unwrap()).unwrap();
    assert_eq!(before, after, "the task, its comment and its activity are as they were");
    let task = open(&dirs[0]).task(1).unwrap().clone();
    assert_eq!((task.assigned, task.comments[0].by.clone()), (vec!["Ana".to_string()], Some("Ana".to_string())));
    // Nothing says who it is: it can be created again, by anyone.
    create(c, "shop", "Ana").unwrap();
    assert_eq!(list(c, "shop"), ["Bo", "Ana"]);
    let e = delete(c, "shop", "zed").unwrap_err().downcast::<ApiError>().unwrap();
    assert_eq!(e, ApiError::NoUser("zed".into()));
    assert_eq!(e.to_string(), "`zed` isn't one of this board's users (`kb user` lists them)");
    delete(c, "shop", "Ana").unwrap();
    delete(c, "shop", "Bo").unwrap();
    assert!(exists(c, "shop"), "an empty list is still made");
    assert_eq!(list(c, "shop"), Vec::<String>::new());
}

#[test]
fn a_list_is_seeded_once() {
    let (central, _code, _dirs) = shop();
    let c = central.path();
    let names = ["Ana", "ana", "Bo"].map(String::from);
    assert!(seed(c, "shop", &names).unwrap());
    assert_eq!(list(c, "shop"), ["Ana", "Bo"], "once each");
    delete(c, "shop", "Ana").unwrap();
    assert!(!seed(c, "shop", &names).unwrap(), "the list exists: a deleted user stays deleted");
    assert_eq!(list(c, "shop"), ["Bo"]);
    assert!(seed(c, "blog", &[]).unwrap(), "an empty one marks it made");
    assert!(exists(c, "blog"));
    assert!(!seed(c, "blog", &names).unwrap());
}

#[test]
fn a_rename_needs_a_user_and_a_new_name() {
    let (central, _code, _dirs) = shop();
    let c = central.path();
    seed(c, "shop", &["Ana", "Bo"].map(String::from)).unwrap();
    assert_eq!(check_rename(c, "shop", "ana", "Cy").unwrap(), "Cy");
    assert_eq!(check_rename(c, "shop", "ana", "ANA").unwrap(), "ANA", "its own name in another case");
    let err = |old: &str, new: &str| check_rename(c, "shop", old, new).unwrap_err().downcast::<ApiError>().unwrap();
    assert_eq!(err("ana", "BO"), ApiError::PersonExists("BO".into()));
    assert_eq!(err("zed", "Cy"), ApiError::NoUser("zed".into()));
    assert_eq!(err("ana", "c y"), ApiError::BadName("c y".into()));
    assert_eq!(err("ana", ""), ApiError::BadName(String::new()));
}

#[test]
fn replace_changes_the_entry_in_the_list_alone() {
    let (central, _code, _dirs) = shop();
    let c = central.path();
    seed(c, "shop", &["Ana", "Bo"].map(String::from)).unwrap();
    assert!(replace(c, "shop", "ANA", "Cy").unwrap());
    assert_eq!(list(c, "shop"), ["Cy", "Bo"], "in place");
    assert!(!replace(c, "shop", "zed", "Dee").unwrap(), "not a user: nothing");
    assert!(!replace(c, "shop", "cy", "Cy").unwrap(), "already spelled so");
    assert!(replace(c, "shop", "cy", "CY").unwrap(), "its case changes");
    assert_eq!(list(c, "shop"), ["CY", "Bo"]);
    let e = replace(c, "shop", "cy", "bo").unwrap_err().downcast::<ApiError>().unwrap();
    assert_eq!(e, ApiError::PersonExists("bo".into()));
    let e = replace(c, "shop", "cy", "a b").unwrap_err().downcast::<ApiError>().unwrap();
    assert_eq!(e, ApiError::BadName("a b".into()));
    assert_eq!(list(c, "shop"), ["CY", "Bo"]);
}

#[test]
fn renaming_a_user_rewrites_every_repository_of_the_project_and_no_other() {
    let (central, code, dirs) = shop();
    let c = central.path();
    let other = code.path().join("blog/.brain");
    Store::at(&other).unwrap().save(&mut Task::new(1, "post".into(), now())).unwrap();
    projects::register(c, "blog", &other).unwrap();
    projects::write_repo_card(&other, &projects::RepoCard { project: "blog".into(), repo: None, notes: String::new() })
        .unwrap();
    let mut blog = open(&other);
    blog.assign(1, &["Ana".to_string()]).unwrap();
    let (mut api, mut web) = (open_in(c, &dirs[0]), open_in(c, &dirs[1]));
    api.assign(1, &["ana".to_string(), "Bo".to_string()]).unwrap();
    api.add_comment_as(1, "mine", "ANA").unwrap();
    web.add_comment_as(2, "also", "Ana").unwrap();
    web.assign(1, &["Bo".to_string()]).unwrap();
    assert_eq!(list(c, "shop"), ["ana", "Bo"], "made users by acting");
    let edited = web.task(2).unwrap().comments[0].edited;
    assert_eq!(rename(c, "shop", "ANA", "Dee").unwrap(), 2, "api's first entry and web's second");
    let (api, web, blog) = (open(&dirs[0]), open(&dirs[1]), open(&other));
    assert_eq!(api.task(1).unwrap().assigned, ["Dee", "Bo"]);
    assert_eq!(api.task(1).unwrap().comments[0].by.as_deref(), Some("Dee"));
    assert_eq!(web.task(2).unwrap().comments[0].by.as_deref(), Some("Dee"));
    assert_eq!(web.task(2).unwrap().comments[0].edited, edited, "not marked as edited");
    assert_eq!(blog.task(1).unwrap().assigned, ["Ana"], "another project's Ana is another person");
    assert_eq!(list(c, "shop"), ["Dee", "Bo"]);
}

#[test]
fn a_rename_that_cannot_be_made_changes_nothing() {
    let (central, _code, dirs) = shop();
    let c = central.path();
    seed(c, "shop", &["Ana", "Bo"].map(String::from)).unwrap();
    let mut api = open_in(c, &dirs[0]);
    api.assign(1, &["Ana".to_string()]).unwrap();
    assert!(rename(c, "shop", "ana", "bo").is_err(), "Bo is a user");
    assert!(rename(c, "shop", "zed", "Cy").is_err(), "zed isn't");
    assert_eq!(open(&dirs[0]).task(1).unwrap().assigned, ["Ana"]);
    assert_eq!(list(c, "shop"), ["Ana", "Bo"]);
    // A name only old entries carry, of a user deleted, is free to take.
    api.assign(2, &["Zed".to_string()]).unwrap();
    delete(c, "shop", "Zed").unwrap();
    assert_eq!(rename(c, "shop", "Ana", "zed").unwrap(), 1);
    assert_eq!(list(c, "shop"), ["zed", "Bo"]);
}

#[test]
fn a_rename_runs_again_after_one_that_stopped_halfway() {
    let (central, _code, dirs) = shop();
    let c = central.path();
    seed(c, "shop", &["Ana".to_string()]).unwrap();
    // The references changed, the list didn't: as a stop between them leaves it.
    open(&dirs[0]).assign(1, &["Ana".to_string()]).unwrap();
    open(&dirs[0]).rename_person("Ana", "Cy").unwrap();
    assert_eq!(rename(c, "shop", "Ana", "Cy").unwrap(), 0);
    assert_eq!(list(c, "shop"), ["Cy"]);
}

#[test]
fn a_repository_whose_folder_is_gone_is_left_out_and_the_central_brain_has_its_own_list() {
    let (central, code, dirs) = shop();
    let c = central.path();
    seed(c, "shop", &["Ana".to_string()]).unwrap();
    open(&dirs[0]).assign(1, &["Ana".to_string()]).unwrap();
    fs::remove_dir_all(code.path().join("web")).unwrap();
    assert_eq!(rename(c, "shop", "Ana", "Cy").unwrap(), 1);
    // The central brain: the project named `central`.
    Store::at(c).unwrap().save(&mut Task::new(1, "passport".into(), now())).unwrap();
    open(c).assign(1, &["Bo".to_string()]).unwrap();
    assert_eq!(names_in_use(c, CENTRAL), ["Bo"]);
    seed(c, CENTRAL, &["Bo".to_string()]).unwrap();
    assert!(c.join("projects/central.users").is_file());
    assert_eq!(rename(c, CENTRAL, "Bo", "Bea").unwrap(), 1);
    assert_eq!(open(c).task(1).unwrap().assigned, ["Bea"]);
    assert_eq!(list(c, CENTRAL), ["Bea"]);
    assert_eq!(list(c, "shop"), ["Cy"], "not the project's");
}

#[test]
fn the_names_in_use_are_those_of_every_repository_once_each() {
    let (central, _code, dirs) = shop();
    let c = central.path();
    let (mut api, mut web) = (open_in(c, &dirs[0]), open_in(c, &dirs[1]));
    api.assign(1, &["Ana".to_string()]).unwrap();
    web.add_comment_as(1, "x", "ana").unwrap();
    web.add_comment_as(1, "y", "Bo").unwrap();
    // `assign` and `--as` made them users already, as the entries use them.
    assert_eq!(list(c, "shop"), ["Ana", "Bo"]);
    let mut used = names_in_use(c, "shop");
    used.sort();
    assert_eq!(used, ["Ana", "Bo"]);
    assert_eq!(names_in_use(c, "nowhere"), Vec::<String>::new());
    fs::remove_dir_all(&dirs[1]).unwrap();
    assert_eq!(names_in_use(c, "shop"), ["Ana"], "a repository that isn't there adds none");
}

#[test]
fn the_same_name_in_two_projects_is_added_deleted_and_renamed_in_each_alone() {
    let (central, code, dirs) = shop();
    let c = central.path();
    let other = code.path().join("blog/.brain");
    Store::at(&other).unwrap().save(&mut Task::new(1, "post".into(), now())).unwrap();
    projects::register(c, "blog", &other).unwrap();
    projects::write_repo_card(&other, &projects::RepoCard { project: "blog".into(), repo: None, notes: String::new() })
        .unwrap();
    assert!(add(c, "shop", "Ana").unwrap());
    assert!(add(c, "blog", "ana").unwrap(), "a name another project has is no obstacle");
    open_in(c, &dirs[0]).assign(1, &["Ana".to_string()]).unwrap();
    open_in(c, &other).assign(1, &["ana".to_string()]).unwrap();
    delete(c, "blog", "ANA").unwrap();
    assert_eq!(list(c, "blog"), Vec::<String>::new());
    assert_eq!(list(c, "shop"), ["Ana"], "the other list keeps it");
    assert!(add(c, "blog", "Ana").unwrap(), "added again, in blog alone");
    assert_eq!(rename(c, "blog", "Ana", "Bo").unwrap(), 1);
    assert_eq!(list(c, "shop"), ["Ana"]);
    assert_eq!(list(c, "blog"), ["Bo"]);
    assert_eq!(open(&dirs[0]).task(1).unwrap().assigned, ["Ana"], "shop's entries are as they were");
    assert_eq!(open(&other).task(1).unwrap().assigned, ["Bo"]);
}
