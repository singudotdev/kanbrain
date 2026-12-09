use super::*;
use crate::model::{StatusChange, Task};
use jiff::Timestamp;

/// A task in Doing, started at `at` (seconds since 1970) by `by`.
fn doing_task(id: u32, at: i64, by: Author) -> Task {
    let mut task = Task::new(id, format!("Task {id}"), Timestamp::from_second(at - 10).unwrap());
    task.status = Status::Doing;
    task.history.push(StatusChange {
        at: Timestamp::from_second(at).unwrap(),
        from: Status::Todo,
        to: Status::Doing,
        by,
    });
    task
}

fn ids(found: Vec<&Task>) -> Vec<u32> {
    found.into_iter().map(|t| t.id).collect()
}

#[test]
fn without_a_session_or_a_state_folder_any_task_in_doing_counts() {
    let state = tempfile::tempdir().unwrap();
    let dir = state.path().join("proj/.brain");
    let mut parked = doing_task(3, 100, Author::Agent);
    parked.status = Status::Parked;
    let tasks = [doing_task(1, 100, Author::Human), doing_task(2, 100, Author::Agent), parked];
    assert_eq!(ids(doing(None, Some("s"), &dir, &tasks)), [1, 2]);
    assert_eq!(ids(doing(Some(state.path()), None, &dir, &tasks)), [1, 2]);
    assert!(has_doing(None, None, &dir, &tasks));
    assert!(!has_doing(None, None, &dir, &tasks[2..]), "a parked task isn't in Doing");
    assert!(!has_doing(None, None, &dir, &[]));
}

#[test]
fn a_session_owns_the_tasks_it_started_by_id_and_nothing_else() {
    let state = tempfile::tempdir().unwrap();
    let dir = state.path().join("proj/.brain");
    fs::create_dir_all(&dir).unwrap();
    let tasks =
        [doing_task(1, 100, Author::Human), doing_task(2, 100, Author::Agent), doing_task(3, 100, Author::Agent)];
    assert!(!has_doing(Some(state.path()), Some("a"), &dir, &tasks), "none claimed yet");
    record(state.path(), "a", &dir, Claim::Id(2), 1000);
    record(state.path(), "b", &dir, Claim::Id(3), 1000);
    assert_eq!(ids(doing(Some(state.path()), Some("a"), &dir, &tasks)), [2]);
    assert_eq!(ids(doing(Some(state.path()), Some("b"), &dir, &tasks)), [3]);
    assert!(!has_doing(Some(state.path()), Some("c"), &dir, &tasks));
    // A user's own task can be taken by `kb start ID`.
    record(state.path(), "a", &dir, Claim::Id(1), 1000);
    assert_eq!(ids(doing(Some(state.path()), Some("a"), &dir, &tasks)), [1, 2]);
    // A claim on a task that isn't in Doing (done, parked) counts for nothing.
    record(state.path(), "c", &dir, Claim::Id(9), 1000);
    assert!(!has_doing(Some(state.path()), Some("c"), &dir, &tasks));
    // Another brain's claims are not this one's.
    let other = state.path().join("other/.brain");
    fs::create_dir_all(&other).unwrap();
    assert!(!has_doing(Some(state.path()), Some("a"), &other, &tasks));
}

#[test]
fn an_add_with_start_claims_the_agent_started_tasks_from_that_second_on() {
    let state = tempfile::tempdir().unwrap();
    let dir = state.path().join("proj/.brain");
    fs::create_dir_all(&dir).unwrap();
    record(state.path(), "a", &dir, Claim::New, 500);
    let tasks = [
        doing_task(1, 499, Author::Agent),
        doing_task(2, 500, Author::Agent),
        doing_task(3, 900, Author::Agent),
        doing_task(4, 900, Author::Human),
    ];
    assert_eq!(ids(doing(Some(state.path()), Some("a"), &dir, &tasks)), [2, 3], "not before, nor a person's");
}

#[test]
fn what_a_session_recorded_survives_odd_lines_and_names() {
    let state = tempfile::tempdir().unwrap();
    let dir = state.path().join("proj/.brain");
    fs::create_dir_all(&dir).unwrap();
    // Names that aren't safe in a file name share the safe form, and never leave the folder.
    record(state.path(), "../../x/y", &dir, Claim::Id(2), 1);
    assert!(state.path().join(FOLDER).join("______x_y").is_file());
    assert_eq!(file_name(&"a".repeat(300)).len(), 100);
    assert_eq!(file_name("ab-C_9 \u{e9}"), "ab-C_9__");
    // Lines that aren't claims are skipped.
    let file = state.path().join(FOLDER).join("s");
    let key = key(&dir);
    fs::write(&file, format!("junk\n{key}\tx\n{key}\tnew\tsoon\n\n{key}\t5\n{key}\tnew\t7\nelsewhere\t6\n")).unwrap();
    let tasks = [doing_task(5, 1, Author::Human), doing_task(6, 1, Author::Human), doing_task(8, 9, Author::Agent)];
    assert_eq!(ids(doing(Some(state.path()), Some("s"), &dir, &tasks)), [5, 8]);
}

#[test]
fn old_session_files_are_taken_out_when_a_new_claim_is_recorded() {
    let state = tempfile::tempdir().unwrap();
    let dir = state.path().join("proj/.brain");
    fs::create_dir_all(&dir).unwrap();
    record(state.path(), "old", &dir, Claim::Id(1), 1);
    record(state.path(), "recent", &dir, Claim::Id(1), 1);
    let old = state.path().join(FOLDER).join("old");
    let recent = state.path().join(FOLDER).join("recent");
    let age = |file: &Path, by: SystemTime| {
        fs::File::options().write(true).open(file).unwrap().set_modified(by).unwrap();
    };
    age(&old, SystemTime::now() - Duration::from_hours(31 * 24));
    age(&recent, SystemTime::now() - Duration::from_hours(29 * 24));
    record(state.path(), "new", &dir, Claim::Id(1), 1);
    assert_eq!(KEEP, Duration::from_hours(30 * 24), "thirty days");
    assert!(!old.exists(), "older than the limit");
    assert!(recent.is_file(), "just inside it");
    assert!(state.path().join(FOLDER).join("new").is_file());
}

#[test]
fn a_state_folder_that_cant_be_written_only_loses_the_claim() {
    let state = tempfile::tempdir().unwrap();
    let blocked = state.path().join("file");
    fs::write(&blocked, "x").unwrap();
    record(&blocked, "a", state.path(), Claim::Id(1), 1);
    assert!(first_for_prompt(Some(&blocked), "a", "p1"), "no folder to keep it in: always the first");
    assert!(first_for_prompt(None, "a", "p1"));
    assert!(first_for_prompt(None, "a", "p1"));
}

#[test]
fn a_prompt_is_the_first_once_and_the_earlier_ones_markers_go() {
    let state = tempfile::tempdir().unwrap();
    assert!(first_for_prompt(Some(state.path()), "s", "p1"));
    assert!(!first_for_prompt(Some(state.path()), "s", "p1"), "the second hook for the same prompt");
    assert!(first_for_prompt(Some(state.path()), "t", "p1"), "another session");
    assert!(first_for_prompt(Some(state.path()), "s", "p2"));
    let folder = state.path().join(FOLDER);
    assert!(!folder.join("s.p-p1").exists(), "the earlier prompt's marker is gone");
    assert!(folder.join("s.p-p2").is_file() && folder.join("t.p-p1").is_file());
    assert!(!first_for_prompt(Some(state.path()), "s", "p2"));
}

#[test]
fn the_tasks_come_by_id_whatever_order_the_files_were_read_in() {
    let state = tempfile::tempdir().unwrap();
    let dir = state.path().join("proj/.brain");
    fs::create_dir_all(&dir).unwrap();
    let tasks = [doing_task(3, 1, Author::Agent), doing_task(1, 1, Author::Agent), doing_task(2, 1, Author::Agent)];
    assert_eq!(ids(doing(None, None, &dir, &tasks)), [1, 2, 3]);
    for id in [3, 1, 2] {
        record(state.path(), "s", &dir, Claim::Id(id), 1);
    }
    assert_eq!(ids(doing(Some(state.path()), Some("s"), &dir, &tasks)), [1, 2, 3]);
}

#[test]
fn a_file_is_expired_only_after_the_keep_time() {
    let written = SystemTime::UNIX_EPOCH + Duration::from_secs(1000);
    assert!(!expired(written, written + KEEP), "exactly the limit");
    assert!(expired(written, written + KEEP + Duration::from_secs(1)));
    assert!(!expired(written, written), "just written");
    assert!(!expired(written + KEEP, written), "written in the future");
}
