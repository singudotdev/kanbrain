use super::*;
use jiff::SignedDuration;

#[test]
fn status_changes_are_recorded_once() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let mut task = Task::new(1, "x".into(), t0);
    assert_eq!(task.status_since(), t0);
    assert!(task.set_status(Status::Doing, t0 + SignedDuration::from_hours(1), Author::Human));
    assert!(!task.set_status(Status::Doing, t0 + SignedDuration::from_hours(2), Author::Human), "already doing");
    assert!(task.set_status(Status::Done, t0 + SignedDuration::from_hours(3), Author::Human));
    assert_eq!(
        task.history,
        [
            StatusChange {
                at: t0 + SignedDuration::from_hours(1),
                from: Status::Todo,
                to: Status::Doing,
                by: Author::Human
            },
            StatusChange {
                at: t0 + SignedDuration::from_hours(3),
                from: Status::Doing,
                to: Status::Done,
                by: Author::Human
            },
        ]
    );
    assert_eq!(task.status_since(), t0 + SignedDuration::from_hours(3));
}

#[test]
fn leaving_doing_closes_the_session() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let mut task = Task::new(1, "x".into(), t0);
    task.set_status(Status::Doing, t0, Author::Human);
    task.start_session(t0);
    assert_eq!(task.running_for(t0 + SignedDuration::from_mins(5)), Some(SignedDuration::from_mins(5)));
    task.set_status(Status::Parked, t0 + SignedDuration::from_mins(30), Author::Human);
    assert_eq!(task.sessions[0].end, Some(t0 + SignedDuration::from_mins(30)));
    assert_eq!(task.total(t0 + SignedDuration::from_hours(2)), SignedDuration::from_mins(30));
}

#[test]
fn time_between_clips_sessions_to_the_range() {
    let session = Session { start: parse_ts("2026-09-23 23:00").unwrap(), end: parse_ts("2026-09-24 01:30") };
    let (from, to) = (parse_ts("2026-09-24 00:00").unwrap(), parse_ts("2026-09-25 00:00").unwrap());
    assert_eq!(session.overlap(from, to, now()), SignedDuration::from_mins(90));
}

#[test]
fn search_by_id() {
    let mut task = Task::new(42, "Fix Login page".into(), now());
    task.tags = vec!["v2".into()];
    assert!(task.matches("42") && task.matches("#42") && task.matches("042"), "its id, with or without the #");
    assert!(!task.matches("4") && !task.matches("#4") && !task.matches("420"), "whole, not a prefix");
    assert!(task.matches("#42 login") && !task.matches("#42 nothing"), "with other terms, all must match");
    let mut other = Task::new(7, "Release 42".into(), now());
    assert!(other.matches("42"), "text still matches as before");
    other.title = "x".into();
    assert!(!other.matches("42"));
    assert!(Task::new(5, "x".into(), now()).term_weight("#5") > Task::new(1, "5".into(), now()).term_weight("5"));
}

#[test]
fn search() {
    let mut task = Task::new(1, "Fix Login page".into(), now());
    task.tags = vec!["prod".into(), "support".into()];
    assert!(task.matches(""));
    assert!(task.matches("login"));
    assert!(task.matches("LOGIN #pro"));
    assert!(task.matches("supp"));
    assert!(!task.matches("#login"));
    assert!(!task.matches("login #backend"));
    assert!(task.matches("##PROD,"), "a tag written as tags are typed, as search reads it");
    task.description = "Flaky on mobile".into();
    assert!(!task.matches("mobile"), "the board filter doesn't look in the description; kb search does");
}

#[test]
fn a_term_weighs_by_the_best_place_it_is_in() {
    let mut task = Task::new(1, "Fix login".into(), now());
    task.tags = vec!["prod".into()];
    task.description = "Login on mobile".into();
    task.comments.push(Comment::new(now(), "flaky on mobile".into(), Author::Agent));
    let terms = ["login", "prod", "mobile", "flaky", "nothing", "#pr", "#login", "#"];
    let weights: Vec<u32> = terms.iter().map(|term| task.term_weight(term)).collect();
    assert_eq!(weights, [4, 3, 2, 1, 0, 3, 0, 3], "title, tag, description, comment; the best place it's in");
    assert!(task.has_term("flaky", true) && !task.has_term("flaky", false), "comments only for kb search");
    assert!(!task.has_term("mobile", false) && task.has_term("prod", false));
}

#[test]
fn the_last_change_is_the_latest_comment_move_or_edit() {
    let t0 = parse_ts("2026-11-30 09:00").unwrap();
    let at = |minutes| t0 + SignedDuration::from_mins(minutes);
    let mut task = Task::new(1, "Fix login".into(), t0);
    assert_eq!(task.last_change(), t0, "created");
    task.comments.push(Comment::new(at(5), "found it".into(), Author::Agent));
    assert_eq!(task.last_change(), at(5), "commented");
    task.set_status(Status::Doing, at(10), Author::Agent);
    assert_eq!(task.last_change(), at(10), "moved");
    task.comments[0].edited = Some(at(15));
    assert_eq!(task.last_change(), at(15), "a comment edited");
    task.set_title("Fix the login".into(), at(20), Author::Agent);
    assert_eq!(task.last_change(), at(20), "renamed");
}

#[test]
fn a_question_waits_for_a_person_until_the_task_is_picked_up() {
    let t0 = now();
    let at = |minutes| t0 + SignedDuration::from_mins(minutes);
    let mut task = Task::new(1, "Pick a cache".into(), t0);
    task.set_status(Status::Doing, at(1), Author::Agent);
    task.comments.push(Comment { question: true, ..Comment::new(at(2), "Redis?".into(), Author::Agent) });
    task.set_status(Status::Parked, at(2), Author::Agent);
    assert!(matches!(task.asked(), Some(Asked::Waiting(q)) if q.body == "Redis?"));

    task.comments.push(Comment::new(at(3), "still thinking".into(), Author::Agent));
    assert!(matches!(task.asked(), Some(Asked::Waiting(_))), "an agent's comment isn't an answer");
    task.comments.push(Comment::new(at(4), "Redis".into(), Author::Human));
    assert!(matches!(task.asked(), Some(Asked::Answered(a)) if a.body == "Redis"));

    task.set_status(Status::Doing, at(5), Author::Agent);
    assert_eq!(task.asked(), None, "only parked tasks wait");
    task.set_status(Status::Parked, at(6), Author::Agent);
    assert_eq!(task.asked(), None, "picked up: parked again for another reason");
}

#[test]
fn a_count_takes_the_singular_for_one_only() {
    assert_eq!(counted(1, "session", "sessions"), "1 session");
    assert_eq!(counted(0, "session", "sessions"), "0 sessions");
    assert_eq!(counted(2, "entry", "entries"), "2 entries");
}

#[test]
fn edits_are_logged_with_who_made_them_and_only_when_they_change_something() {
    let t0 = parse_ts("2026-10-16 10:00").unwrap();
    let mut task = Task::new(1, "Old".into(), t0);
    task.tags = vec!["bug".into(), "api".into()];
    assert!(!task.set_title("Old".into(), t0, Author::Agent));
    assert!(!task.set_tags(vec!["bug".into(), "api".into()], t0, Author::Agent));
    assert!(!task.set_description(String::new(), t0, Author::Agent));
    assert!(task.activity.is_empty(), "nothing changed");

    let t1 = t0 + SignedDuration::from_mins(1);
    assert!(task.set_title("New".into(), t1, Author::Agent));
    assert!(task.set_tags(vec!["api".into(), "ux".into()], t1, Author::Human));
    assert!(task.set_description("text".into(), t1, Author::Agent));
    task.relate(t1, Author::Agent, &["5".into()], &[]);
    assert_eq!((task.title.as_str(), task.description.as_str()), ("New", "text"));
    assert_eq!(task.tags, ["api", "ux"]);
    let words = |w: &[&str]| w.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(
        task.activity,
        [
            Activity::new(t1, Author::Agent, Changed::Title { from: "Old".into(), to: "New".into() }),
            Activity::new(t1, Author::Human, Changed::Tags { added: words(&["ux"]), removed: words(&["bug"]) }),
            Activity::new(t1, Author::Agent, Changed::Description),
            Activity::new(t1, Author::Agent, Changed::Related { added: words(&["5"]), removed: vec![] }),
        ]
    );
}

#[test]
fn a_change_takes_in_the_next_of_its_kind_by_its_author_in_its_second() {
    let t0 = parse_ts("2026-10-16 10:00").unwrap();
    let words = |w: &[&str]| w.iter().map(ToString::to_string).collect::<Vec<_>>();
    let related = |added: &[&str], removed: &[&str]| Changed::Related { added: words(added), removed: words(removed) };
    let mut task = Task::new(1, "A".into(), t0);
    // The app saves a form's related entries one at a time.
    task.relate(t0, Author::Human, &words(&["5"]), &[]);
    task.relate(t0, Author::Human, &words(&["6"]), &words(&["9"]));
    assert_eq!(task.activity, [Activity::new(t0, Author::Human, related(&["5", "6"], &["9"]))]);
    task.relate(t0, Author::Human, &words(&["9"]), &words(&["5", "6"]));
    assert_eq!(task.activity, [], "undone in the same second");

    task.set_title("B".into(), t0, Author::Human);
    task.set_title("C".into(), t0, Author::Human);
    task.set_title("A".into(), t0, Author::Human);
    assert_eq!(task.activity, [], "a title back to what it was");

    task.set_title("B".into(), t0, Author::Human);
    task.set_tags(words(&["ux"]), t0, Author::Human);
    task.set_title("C".into(), t0, Author::Human);
    let titled = |from: &str, to: &str| Changed::Title { from: from.into(), to: to.into() };
    let tagged = Changed::Tags { added: words(&["ux"]), removed: vec![] };
    let expected =
        [titled("A", "B"), tagged.clone(), titled("B", "C")].map(|change| Activity::new(t0, Author::Human, change));
    assert_eq!(task.activity, expected, "only the latest change: a later one of its kind after another stays apart");

    task.set_description("x".into(), t0, Author::Human);
    task.set_description("y".into(), t0, Author::Agent);
    task.set_description("z".into(), t0 + SignedDuration::from_secs(1), Author::Agent);
    assert_eq!(task.activity.len(), 6, "another author, or another second, is another change: {:?}", task.activity);
}

#[test]
fn a_change_logged_with_an_earlier_time_goes_in_its_place() {
    // Another computer's clock, behind this one's.
    let t0 = parse_ts("2026-10-16 10:00").unwrap();
    let mut task = Task::new(1, "A".into(), t0);
    task.set_description("x".into(), t0 + SignedDuration::from_mins(5), Author::Human);
    task.set_title("B".into(), t0, Author::Agent);
    let times: Vec<_> = task.activity.iter().map(|a| a.at).collect();
    assert_eq!(times, [t0, t0 + SignedDuration::from_mins(5)]);
}

#[test]
fn a_change_says_what_it_did() {
    let words = |w: &[&str]| w.iter().map(ToString::to_string).collect::<Vec<_>>();
    let said = [
        (Changed::Title { from: "A".into(), to: "B".into() }, r#"changed the title from "A" to "B""#),
        (Changed::Description, "changed the description"),
        (Changed::Tags { added: words(&["ux"]), removed: vec![] }, "added the tag #ux"),
        (
            Changed::Tags { added: words(&["ux", "a"]), removed: words(&["bug"]) },
            "added the tags #ux, #a and removed the tag #bug",
        ),
        (Changed::Tags { added: vec![], removed: words(&["a", "b"]) }, "removed the tags #a, #b"),
        (
            Changed::Related { added: words(&["5", "shop-api#3"]), removed: words(&["9"]) },
            "related it to #5, shop-api#3 and unrelated it from #9",
        ),
        (Changed::Related { added: vec![], removed: words(&["9"]) }, "unrelated it from #9"),
        (
            Changed::Assigned { added: words(&["Ana", "bo"]), removed: words(&["al"]) },
            "assigned it to @Ana, @bo and unassigned it from @al",
        ),
        (Changed::Assigned { added: vec![], removed: words(&["al"]) }, "unassigned it from @al"),
    ];
    for (change, text) in said {
        assert_eq!(change.said(), text);
    }
}

#[test]
fn the_thread_has_comments_and_changes_by_time_a_change_first_in_its_second() {
    let t0 = parse_ts("2026-10-16 10:00").unwrap();
    let mut task = Task::new(1, "A".into(), t0);
    let at = |minutes| t0 + SignedDuration::from_mins(minutes);
    task.comments =
        vec![Comment::new(at(1), "one".into(), Author::Human), Comment::new(at(3), "two".into(), Author::Agent)];
    task.set_title("B".into(), at(0), Author::Human);
    task.set_description("x".into(), at(3), Author::Human);
    task.set_tags(vec!["ux".into()], at(5), Author::Agent);
    let thread: Vec<String> = task
        .thread()
        .into_iter()
        .map(|item| match item {
            ThreadItem::Comment(index, comment) => format!("{index}:{}", comment.body),
            ThreadItem::Change(change) => change.change.said(),
        })
        .collect();
    assert_eq!(
        thread,
        [r#"changed the title from "A" to "B""#, "0:one", "changed the description", "1:two", "added the tag #ux"]
    );
}

#[test]
fn a_tag_or_relation_given_twice_in_one_change_is_said_once() {
    let t0 = parse_ts("2026-10-16 10:00").unwrap();
    let words = |w: &[&str]| w.iter().map(ToString::to_string).collect::<Vec<_>>();
    let mut task = Task::new(1, "A".into(), t0);
    task.relate(t0, Author::Human, &words(&["5"]), &words(&["9"]));
    task.relate(t0, Author::Human, &words(&["5"]), &words(&["9"]));
    let once = Changed::Related { added: words(&["5"]), removed: words(&["9"]) };
    assert_eq!(task.activity, [Activity::new(t0, Author::Human, once)]);
}

/// A note created on `created`, local time, and reviewed on `reviewed`.
fn note(created: &str, reviewed: Option<jiff::civil::Date>) -> Task {
    let mut note = Task::new(1, "n".into(), parse_ts(&format!("{created} 12:00")).unwrap());
    note.kind = Kind::Note;
    note.reviewed = reviewed;
    note
}

#[test]
fn a_note_goes_stale_on_the_91st_day_after_it_was_created_or_reviewed() {
    use jiff::civil::date;
    let note = note("2026-09-24", None);
    assert_eq!(STALE_AFTER_DAYS, 90);
    assert_eq!(note.fresh_since(), date(2026, 9, 24));
    assert_eq!(note.stale_since(date(2026, 9, 24)), None, "the day it was made");
    assert_eq!(note.stale_since(date(2026, 12, 23)), None, "90 days on: still in the last 90 days");
    assert_eq!(note.stale_since(date(2026, 12, 24)), Some(date(2026, 9, 24)), "91 days on");
    assert_eq!(note.stale_since(date(2026, 9, 1)), None, "a clock behind isn't a stale note");
}

#[test]
fn a_review_counts_from_its_day_unless_it_is_older_than_the_note() {
    use jiff::civil::date;
    let reviewed = note("2026-09-24", Some(date(2026, 10, 10)));
    assert_eq!(reviewed.fresh_since(), date(2026, 10, 10));
    assert_eq!(reviewed.stale_since(date(2027, 1, 8)), None, "90 days after the review");
    assert_eq!(reviewed.stale_since(date(2027, 1, 9)), Some(date(2026, 10, 10)), "91 days after it");
    // A review dated before the note, from a hand edit, doesn't make it older.
    let odd = note("2026-09-24", Some(date(2026, 1, 1)));
    assert_eq!(odd.fresh_since(), date(2026, 9, 24));
}

#[test]
fn only_a_note_in_force_goes_stale_and_only_a_note_is_retired() {
    use jiff::civil::date;
    let (long_after, retired) = (date(2027, 6, 1), Some(date(2026, 10, 1)));
    let mut entry = note("2026-09-24", None);
    assert!(entry.stale_since(long_after).is_some() && !entry.is_retired());
    entry.retired = retired;
    assert!(entry.is_retired());
    assert_eq!(entry.stale_since(long_after), None, "a retired note isn't stale, it's retired");
    for kind in [Kind::Task, Kind::Decision] {
        let mut other = note("2026-09-24", None);
        other.kind = kind;
        assert_eq!(other.stale_since(long_after), None, "{kind:?}");
        other.retired = retired;
        assert!(!other.is_retired(), "{kind:?}");
    }
}

#[test]
fn only_done_tasks_are_archived() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let day = SignedDuration::from_hours(24);
    let mut task = Task::new(1, "x".into(), t0);
    let later = t0 + day * 40;
    assert!(!task.is_archived(Some(day), later), "a todo task is never archived, however old");
    task.archived = Some(t0);
    assert!(!task.is_archived(None, later), "nor by hand while it isn't done");
    task.archived = None;
    task.set_status(Status::Done, t0, Author::Human);
    assert!(!task.is_archived(None, later), "no setting, not by hand: not archived");
    let mut note = Task::new(2, "n".into(), t0);
    note.kind = Kind::Note;
    note.archived = Some(t0);
    assert!(!note.is_archived(Some(day), later), "notes aren't tasks");
    task.archived = Some(t0);
    assert!(task.is_archived(None, t0), "by hand: at once, with no setting");
}

#[test]
fn archived_by_age_means_older_than_the_setting() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let after = SignedDuration::from_hours(30 * 24);
    let mut task = Task::new(1, "x".into(), t0);
    task.set_status(Status::Done, t0, Author::Human);
    assert!(!task.is_archived(Some(after), t0 + after), "exactly as old as the setting isn't older");
    assert!(task.is_archived(Some(after), t0 + after + SignedDuration::from_secs(1)));
    // Its last change counts, not when it was finished: a comment brings it back.
    task.comments.push(Comment::new(t0 + after, "one more thing".into(), Author::Human));
    assert!(!task.is_archived(Some(after), t0 + after + SignedDuration::from_secs(1)));
    assert!(task.is_archived(Some(after), t0 + after * 2 + SignedDuration::from_secs(1)));
}

#[test]
fn moving_a_task_clears_its_archiving() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let mut task = Task::new(1, "x".into(), t0);
    task.set_status(Status::Done, t0, Author::Human);
    task.archived = Some(t0);
    assert!(!task.set_status(Status::Done, t0, Author::Human));
    assert!(task.archived.is_some(), "nothing changed, so it stays archived");
    task.set_status(Status::Todo, t0 + SignedDuration::from_hours(1), Author::Human);
    assert_eq!(task.archived, None);
    task.set_status(Status::Done, t0 + SignedDuration::from_hours(2), Author::Human);
    assert!(!task.is_archived(None, t0 + SignedDuration::from_hours(3)), "done again, not archived again");
}

#[test]
fn an_at_term_matches_the_start_of_a_name_assigned_whatever_the_case() {
    let mut task = Task::new(1, "Fix @ana's login".into(), now());
    assert!(!task.matches("@ana") && !task.is_assigned_to("ana"), "a title with it isn't an assignment");
    task.assigned = vec!["Ana".into(), "bo-1".into()];
    for term in ["@ana", "@ANA", "@a", "@bo-1", "@", "login @bo"] {
        assert!(task.matches(term), "{term}");
    }
    for term in ["@carl", "@anab", "@ana @carl", "@a.na"] {
        assert!(!task.matches(term), "{term}");
    }
    assert!(task.is_assigned_to("aNA") && task.is_assigned_to("BO-1") && !task.is_assigned_to("an"));
    assert_eq!(task.term_weight("@bo"), IN_TAG);
    assert_eq!(task.term_weight("@x"), 0);
    assert!(!Task::new(2, "Plain".into(), now()).matches("@"), "nobody is assigned");
}

#[test]
fn people_are_set_and_logged_as_who_it_got_and_lost() {
    let t0 = parse_ts("2026-10-16 10:00").unwrap();
    let words = |w: &[&str]| w.iter().map(ToString::to_string).collect::<Vec<_>>();
    let mut task = Task::new(1, "A".into(), t0);
    assert!(!task.set_assigned(&[], t0, Author::Human), "nobody to nobody");
    assert!(task.set_assigned(&words(&["Ana", "ana", "bo"]), t0, Author::Human));
    assert_eq!(task.assigned, ["Ana", "bo"], "as typed, once");
    assert!(!task.set_assigned(&words(&["Ana", "bo"]), t0, Author::Human), "as it is");
    let t1 = t0 + SignedDuration::from_mins(1);
    assert!(task.set_assigned(&words(&["BO", "carl"]), t1, Author::Agent));
    assert_eq!(task.assigned, ["BO", "carl"]);
    assert!(task.set_assigned(&words(&["carl", "BO"]), t1, Author::Agent), "the order is a change, which logs nothing");
    let change = |added: &[&str], removed: &[&str]| Changed::Assigned { added: words(added), removed: words(removed) };
    assert_eq!(
        task.activity,
        [
            Activity::new(t0, Author::Human, change(&["Ana", "bo"], &[])),
            Activity::new(t1, Author::Agent, change(&["carl"], &["Ana"])),
        ],
        "a name in another case is neither added nor removed"
    );
    // The same author in the same second: a person assigned and taken off again is no change.
    task.set_assigned(&words(&["carl", "BO", "dan"]), t1, Author::Agent);
    task.set_assigned(&words(&["carl", "BO"]), t1, Author::Agent);
    assert_eq!(task.activity.len(), 2);
    assert_eq!(task.activity[1].change, change(&["carl"], &["Ana"]));
}

/// A comment written `at` a time, by an agent.
fn comment_at(at: Timestamp) -> Comment {
    Comment {
        created: at,
        edited: None,
        body: "x".into(),
        author: Author::Agent,
        by: None,
        question: false,
        answer: false,
        unknown: Vec::new(),
    }
}

#[test]
fn a_task_lacks_evidence_until_something_is_said_after_it_was_started() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let hour = SignedDuration::from_hours(1);
    let mut task = Task::new(1, "x".into(), t0);
    task.comments.push(comment_at(t0 - hour));
    assert!(task.lacks_evidence(), "a comment from before it existed said nothing since");
    task.comments.push(comment_at(t0));
    assert!(!task.lacks_evidence(), "never started: a comment since its creation counts, the second included");

    let mut task = Task::new(2, "x".into(), t0);
    task.comments.push(comment_at(t0 + hour));
    task.set_status(Status::Doing, t0 + hour * 2, Author::Agent);
    assert!(task.lacks_evidence(), "the comment came before the start");
    task.set_status(Status::Parked, t0 + hour * 3, Author::Agent);
    task.set_status(Status::Doing, t0 + hour * 4, Author::Agent);
    task.comments.push(comment_at(t0 + hour * 3));
    assert!(task.lacks_evidence(), "the last start counts, not the first");
    task.comments.push(comment_at(t0 + hour * 4));
    assert!(!task.lacks_evidence(), "a comment in the second of the start counts");
    task.comments.clear();
    task.set_status(Status::Done, t0 + hour * 5, Author::Agent);
    assert!(!task.lacks_evidence(), "a done task lacks nothing");
    let mut note = Task::new(3, "x".into(), t0);
    note.kind = Kind::Note;
    assert!(!note.lacks_evidence(), "only tasks");
}

#[test]
fn moving_a_task_assigned_to_people_warns_naming_them() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let mut task = Task::new(7, "x".into(), t0);
    for status in [Status::Doing, Status::Parked, Status::Done] {
        assert_eq!(task.assignee_warning(status), None, "nobody to warn of");
    }
    task.assigned = vec!["ana".into(), "Bo".into()];
    let doing = task.assignee_warning(Status::Doing).unwrap();
    assert!(doing.starts_with("warning: #7 is assigned to @ana, @Bo: starting it"), "{doing}");
    assert!(task.assignee_warning(Status::Parked).unwrap().contains("parking it"));
    assert!(task.assignee_warning(Status::Done).unwrap().contains("finishing it"));
    assert_eq!(task.assignee_warning(Status::Todo), None, "not one of the three");
    task.set_status(Status::Doing, t0, Author::Agent);
    assert_eq!(task.assignee_warning(Status::Doing), None, "nothing moves");
    assert!(task.assignee_warning(Status::Done).is_some());
}

#[test]
fn a_task_in_doing_goes_quiet_after_four_hours_with_no_comment_or_move() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let hour = SignedDuration::from_hours(1);
    let mut task = Task::new(1, "x".into(), t0);
    assert_eq!(task.quiet_for(t0 + hour * 9), None, "not doing");
    task.set_status(Status::Doing, t0, Author::Agent);
    assert_eq!(task.quiet_for(t0 + hour * 4 - SignedDuration::from_secs(1)), None);
    assert_eq!(task.quiet_for(t0 + hour * 4), Some(hour * 4));
    assert_eq!(task.quiet_for(t0 + hour * 5), Some(hour * 5));
    task.comments.push(comment_at(t0 + hour * 3));
    assert_eq!(task.quiet_for(t0 + hour * 6), None, "a comment starts the count again");
    assert_eq!(task.quiet_for(t0 + hour * 7), Some(hour * 4));
    task.kind = Kind::Note;
    assert_eq!(task.quiet_for(t0 + hour * 7), None, "only tasks");
}

#[test]
fn a_task_lacks_its_done_comment_until_one_since_the_start_has_all_three_marks() {
    let t0 = parse_ts("2026-09-24 09:00").unwrap();
    let hour = SignedDuration::from_hours(1);
    let said = |at: Timestamp, body: &str| Comment { body: body.into(), ..comment_at(at) };
    let mut task = Task::new(1, "x".into(), t0);
    task.set_status(Status::Doing, t0 + hour, Author::Agent);
    assert!(task.lacks_done_comment(), "no comment at all");
    task.comments.push(said(t0 + hour, "Done: a. Checked: b."));
    assert!(task.lacks_done_comment(), "not checked is missing");
    task.comments.push(said(t0 + hour, "Done: a. Not checked: c."));
    assert!(task.lacks_done_comment(), "checked is missing");
    task.comments.push(said(t0 + hour, "Checked: b. Not checked: c."));
    assert!(task.lacks_done_comment(), "done is missing");
    task.comments.push(said(t0 + hour, "done: a. checked: b. not checked: c."));
    assert!(task.lacks_done_comment(), "the marks are written as they are, in capitals");
    task.comments.push(said(t0, "Done: a. Checked: b. Not checked: c."));
    assert!(task.lacks_done_comment(), "from before it was started");
    task.comments.push(said(t0 + hour, "Done: a.\nChecked: b.\nNot checked: c."));
    assert!(!task.lacks_done_comment(), "all three, in the second of the start");
    // The last start counts.
    task.set_status(Status::Parked, t0 + hour * 2, Author::Agent);
    task.set_status(Status::Doing, t0 + hour * 3, Author::Agent);
    assert!(task.lacks_done_comment());
    task.set_status(Status::Done, t0 + hour * 4, Author::Agent);
    assert!(!task.lacks_done_comment(), "a done task lacks nothing");
    let mut note = Task::new(3, "x".into(), t0);
    note.kind = Kind::Note;
    assert!(!note.lacks_done_comment(), "only tasks");
}
