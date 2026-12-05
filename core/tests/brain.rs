//! Behaviour tests: change a brain over a temporary data folder and check what lands on disk.

use super::*;
use crate::api::ApiError;
use crate::model::{Changed, RepoLink, Session, now};
use jiff::SignedDuration;
use tempfile::TempDir;

/// A brain over a fresh folder holding `tasks`; the folder lives as long as the fixture.
struct Fixture {
    brain: Brain,
    dir: TempDir,
}

impl Fixture {
    fn new(tasks: Vec<Task>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path()).unwrap();
        for mut task in tasks {
            store.save(&mut task).unwrap();
        }
        let brain = Brain::open(Store::at(dir.path()).unwrap()).unwrap();
        Self { brain, dir }
    }

    fn with_titles(titles: &[&str]) -> Self {
        let tasks = titles.iter().zip(1..).map(|(title, id)| Task::new(id, (*title).to_string(), now())).collect();
        Self::new(tasks)
    }

    /// What's on disk, independent of the brain's in-memory state.
    fn reloaded(&self) -> Vec<Task> {
        let (mut tasks, warnings) = Store::at(self.dir.path()).unwrap().load_entries().unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        tasks.sort_by_key(|t| t.id);
        tasks
    }
}

fn error(result: Result<impl std::fmt::Debug>) -> ApiError {
    result.unwrap_err().downcast().unwrap()
}

#[test]
fn status_changes_are_recorded_once() {
    let mut f = Fixture::with_titles(&["feature"]);
    assert!(f.brain.set_status(1, Status::Doing).unwrap());
    assert!(f.brain.set_status(1, Status::Done).unwrap());
    assert!(!f.brain.set_status(1, Status::Done).unwrap(), "no change, nothing recorded");
    let on_disk = &f.reloaded()[0];
    assert_eq!(on_disk.status, Status::Done);
    let steps: Vec<(Status, Status)> = on_disk.history.iter().map(|c| (c.from, c.to)).collect();
    assert_eq!(steps, [(Status::Todo, Status::Doing), (Status::Doing, Status::Done)]);
}

#[test]
fn only_tasks_have_a_status() {
    let mut f = Fixture::with_titles(&[]);
    let note = f.brain.add(NewEntry { kind: Kind::Note, title: "how deploys work".into(), ..NewEntry::default() });
    let note = note.unwrap();
    assert_eq!(error(f.brain.set_status(note, Status::Doing)), ApiError::NotATask(note, Kind::Note));
    assert_eq!(error(f.brain.set_status(99, Status::Doing)), ApiError::NotFound(99));
}

#[test]
fn columns_show_the_latest_move_first() {
    let mut f = Fixture::with_titles(&["feature", "bug", "docs"]);
    f.brain.set_status(1, Status::Parked).unwrap();
    f.brain.set_status(3, Status::Parked).unwrap();
    let ids = |status| f.brain.column(status).iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids(Status::Parked), [3, 1]);
    assert_eq!(ids(Status::Todo), [2]);
    assert_eq!(ids(Status::Done), [0; 0]);
}

#[test]
fn any_number_of_tasks_run_at_once_whoever_starts_them() {
    let mut f = Fixture::with_titles(&["mine", "also mine", "api", "web"]);
    f.brain.set_status(1, Status::Doing).unwrap();
    assert!(f.brain.set_status(2, Status::Doing).unwrap(), "a person starts a second");
    let new = NewEntry { title: "and a third".into(), start: true, ..NewEntry::default() };
    let third = f.brain.create(new).unwrap();
    f.brain.author = Author::Agent;
    for id in [3, 4] {
        f.brain.set_status(id, Status::Doing).unwrap();
    }
    assert_eq!(f.brain.running().count(), 5, "each with its own clock");
    f.brain.author = Author::Human;
    f.brain.set_status(4, Status::Parked).unwrap();
    f.brain.set_status(4, Status::Doing).unwrap();
    let reopened = Brain::open(Store::at(f.dir.path()).unwrap()).unwrap();
    assert_eq!(reopened.running().count(), 5, "loading parks none, and each has one session open");
    assert!(reopened.task(third).unwrap().is_running());
    assert!(reopened.running().all(|t| t.sessions.last().is_some_and(|s| s.end.is_none())));
}

#[test]
fn parking_for_the_day_stops_peoples_clocks_and_leaves_agents_running() {
    let mut f = Fixture::with_titles(&["feature", "bug"]);
    f.brain.set_status(1, Status::Doing).unwrap();
    f.brain.author = Author::Agent;
    f.brain.set_status(2, Status::Doing).unwrap();
    f.brain.park_people_running().unwrap();
    let tasks = f.reloaded();
    assert_eq!((tasks[0].status, tasks[0].is_running()), (Status::Parked, false));
    assert_eq!((tasks[1].status, tasks[1].is_running()), (Status::Doing, true), "the agent may still be at work");
}

#[test]
fn loading_leaves_every_task_doing() {
    let t0 = now() - SignedDuration::from_hours(2);
    let doing = |id: u32, minutes: i64| {
        let mut task = Task::new(id, format!("task {id}"), t0);
        task.set_status(Status::Doing, t0 + SignedDuration::from_mins(minutes), Author::Human);
        task
    };
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path()).unwrap();
    for mut task in [doing(1, 30), doing(2, 10)] {
        store.save(&mut task).unwrap();
    }
    let brain = Brain::open(store).unwrap();
    let status = |id| brain.task(id).unwrap().status;
    assert_eq!((status(1), status(2)), (Status::Doing, Status::Doing));
}

#[test]
fn an_entry_sharing_its_id_with_another_gets_a_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path()).unwrap();
    let mut original = Task::new(5, "p14".into(), now());
    store.save(&mut original).unwrap();
    // A sync tool's conflict copy of it, with the same title, edited on the other machine.
    let copy = dir.path().join("0005-p14 (conflicted copy).md");
    let mut edited = original.clone();
    edited.description = "edited elsewhere".into();
    std::fs::write(&copy, edited.to_markdown()).unwrap();

    let mut brain = Brain::open(Store::at(dir.path()).unwrap()).unwrap();
    let kept = brain.task(5).unwrap();
    assert_eq!((kept.description.as_str(), kept.path.clone()), ("", original.path.clone()), "under its own name");
    let renumbered = brain.tasks.iter().find(|t| t.description == "edited elsewhere").unwrap().id;
    assert_eq!(renumbered, 6);
    assert!(!copy.exists() && dir.path().join("0006-p14.md").exists());
    brain.set_status(5, Status::Done).unwrap();
    assert_eq!(brain.task(renumbered).unwrap().status, Status::Todo, "a command reaches only its own");
    assert_eq!(brain.add(NewEntry { title: "next".into(), ..NewEntry::default() }).unwrap(), 7);
}

#[test]
fn a_new_entry_never_takes_the_id_of_a_file_that_didnt_parse() {
    let dir = tempfile::tempdir().unwrap();
    let mut brain = Brain::open(Store::at(dir.path()).unwrap()).unwrap();
    brain.add(NewEntry { title: "one".into(), ..NewEntry::default() }).unwrap();
    std::fs::write(dir.path().join("0002-two.md"), "not an entry").unwrap();
    let mut brain = Brain::open(Store::at(dir.path()).unwrap()).unwrap();
    let id = brain.add(NewEntry { title: "two".into(), ..NewEntry::default() }).unwrap();
    assert_eq!(id, 3, "#2 is the broken file's");
    assert_eq!(std::fs::read_to_string(dir.path().join("0002-two.md")).unwrap(), "not an entry");
}

#[test]
fn comments_are_added_edited_and_deleted() {
    let mut f = Fixture::with_titles(&["feature"]);
    f.brain.add_comment(1, "first").unwrap();
    f.brain.add_comment(1, "second").unwrap();
    f.brain.update_comment(1, 0, "first, edited").unwrap();
    f.brain.delete_comment(1, 1).unwrap();
    let comments = &f.reloaded()[0].comments;
    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].body, "first, edited");
    assert!(comments[0].edited.is_some());
    assert_eq!(error(f.brain.add_comment(1, "  ")), ApiError::Empty("comment"));
    assert_eq!(error(f.brain.delete_comment(1, 5)), ApiError::NoComment(1, 5));
}

#[test]
fn links_toggle_from_either_side() {
    let mut f = Fixture::with_titles(&["feature", "bug"]);
    assert!(f.brain.toggle_link(1, 2).unwrap());
    assert_eq!(f.brain.related(2).iter().map(|t| t.id).collect::<Vec<_>>(), [1]);
    assert!(!f.brain.toggle_link(2, 1).unwrap(), "unlinked from the other side");
    assert!(f.reloaded().iter().all(|t| t.links.is_empty()));
    assert_eq!(error(f.brain.toggle_link(1, 1)), ApiError::SelfLink(1));
}

#[test]
fn each_brain_runs_its_own_task() {
    // The other brain is the central one; this one is a registered project.
    let central = Fixture::with_titles(&["elsewhere"]);
    let mut central_brain = Brain::open(Store::at(central.dir.path()).unwrap()).unwrap();
    central_brain.set_status(1, Status::Doing).unwrap();
    let mut f = Fixture::with_titles(&["here"]);
    crate::projects::register(central.dir.path(), "here", f.dir.path()).unwrap();
    f.brain.central = Some(central.dir.path().to_path_buf());
    f.brain.set_status(1, Status::Doing).unwrap();
    assert!(central.reloaded()[0].is_running(), "starting here leaves the central brain's task running");
}

#[test]
fn deleting_an_entry_removes_the_links_to_it() {
    let mut f = Fixture::with_titles(&["feature", "fix", "note"]);
    f.brain.link(1, &[3], &[]).unwrap();
    f.brain.link(2, &[3, 1], &[]).unwrap();
    f.brain.delete(3).unwrap();
    let links: Vec<_> = f.reloaded().iter().map(|t| (t.id, t.links.clone())).collect();
    assert_eq!(links, [(1, vec![]), (2, vec![1])]);
}

#[test]
fn ids_of_deleted_entries_are_never_given_again() {
    let mut f = Fixture::with_titles(&["feature", "fix", "note"]);
    let add = |brain: &mut Brain| brain.add(NewEntry { title: "new".into(), ..NewEntry::default() }).unwrap();
    f.brain.delete(3).unwrap();
    assert_eq!(add(&mut f.brain), 4, "not the deleted 3");
    std::fs::remove_file(f.brain.task(4).unwrap().path.clone().unwrap()).unwrap();
    let mut reopened = Brain::open(Store::at(f.dir.path()).unwrap()).unwrap();
    assert_eq!(add(&mut reopened), 5, "nor 4, deleted by hand");
}

#[test]
fn moving_an_entry_renumbers_it_drops_its_links_and_keeps_the_rest() {
    let mut from = Fixture::with_titles(&["feature", "fix"]);
    let mut to = Fixture::with_titles(&["there", "running there"]);
    from.brain.link(2, &[1], &[]).unwrap();
    from.brain.add_comment(1, "halfway").unwrap();
    from.brain.set_status(1, Status::Doing).unwrap();
    to.brain.set_status(2, Status::Doing).unwrap();

    assert_eq!(from.brain.move_to(1, &mut to.brain).unwrap(), 3, "the next free id there");
    let moved = &to.reloaded()[2];
    assert_eq!((moved.title.as_str(), moved.status, moved.comments.len()), ("feature", Status::Doing, 1));
    assert!(moved.is_running() && moved.links.is_empty(), "keeps its clock, not its links");
    let left: Vec<_> = from.reloaded().iter().map(|t| (t.id, t.links.clone())).collect();
    assert_eq!(left, [(2, vec![])], "gone from here, and nothing links to it");
    assert!(matches!(error(from.brain.move_to(1, &mut to.brain)), ApiError::NotFound(1)));
}

#[test]
fn loading_drops_links_to_entries_deleted_by_hand() {
    let mut feature = Task::new(1, "feature".into(), now());
    feature.links = vec![2, 7];
    let f = Fixture::new(vec![feature, Task::new(2, "fix".into(), now())]);
    assert_eq!(f.brain.task(1).unwrap().links, [2]);
    assert_eq!(f.reloaded()[0].links, [2], "and the file is fixed");
}

#[test]
fn titles_typed_with_line_breaks_are_kept_on_one_line() {
    let mut f = Fixture::with_titles(&[]);
    let id = f.brain.add(NewEntry { title: "Plan\n## Steps\r\n".into(), ..NewEntry::default() }).unwrap();
    assert_eq!(f.brain.task(id).unwrap().title, "Plan ## Steps");
    // A lone carriage return breaks a line too, for markdown (and a terminal it's printed to).
    f.brain.update(id, "Plan\rold\r\rMac", Vec::new()).unwrap();
    assert_eq!(f.brain.task(id).unwrap().title, "Plan old Mac");
    f.brain.update(id, "Plan\n\nmore", Vec::new()).unwrap();
    let decision = f.brain.propose(id, NewEntry { title: "Use\nSQLite".into(), ..NewEntry::default() }).unwrap();
    let titles: Vec<_> = f.reloaded().into_iter().map(|t| t.title).collect();
    assert_eq!(titles, ["Plan more", "Use SQLite"], "and read back so: {decision}");
}

#[test]
fn loading_keeps_links_to_entries_whose_files_dont_parse() {
    let mut feature = Task::new(1, "feature".into(), now());
    feature.links = vec![3];
    let dir = tempfile::tempdir().unwrap();
    Store::at(dir.path()).unwrap().save(&mut feature).unwrap();
    std::fs::write(dir.path().join("0003-broken.md"), "# broken\n\nno id line\n").unwrap();
    let brain = Brain::open(Store::at(dir.path()).unwrap()).unwrap();
    assert_eq!(brain.task(1).unwrap().links, [3], "#3 is there, unreadable for now, not deleted");
}

#[test]
fn reading_only_leaves_the_files_as_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let mut feature = Task::new(1, "feature".into(), now());
    feature.links = vec![7];
    feature.tags = vec!["new".into()];
    Store::at(dir.path()).unwrap().save(&mut feature).unwrap();
    let files = || {
        let mut files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| (p.clone(), std::fs::read_to_string(p).unwrap()))
            .collect();
        files.sort();
        files
    };
    let before = files();
    let brain = Brain::read_only(Store::at(dir.path()).unwrap()).unwrap();
    assert_eq!(brain.task(1).unwrap().links, [7], "as written, not repaired");
    assert_eq!(files(), before, "no last-id, tags.md or fixed link written");
}

#[test]
fn updating_renames_the_file_and_deleting_removes_it() {
    let mut f = Fixture::with_titles(&["feature"]);
    f.brain.update(1, " Export CSV ", vec!["backend".into()]).unwrap();
    assert!(f.dir.path().join("0001-export-csv.md").is_file());
    assert_eq!(f.reloaded()[0].tags, ["backend"]);
    assert_eq!(error(f.brain.update(1, " ", Vec::new())), ApiError::Empty("title"));
    f.brain.delete(1).unwrap();
    assert!(f.reloaded().is_empty());
}

#[test]
fn report_sums_sessions_per_task_and_tag() {
    use crate::period::{Period, Unit};
    let t0 = crate::model::parse_ts("2026-09-24 09:00").unwrap();
    let session = |start: i64, minutes: i64| Session {
        start: t0 + SignedDuration::from_mins(start),
        end: Some(t0 + SignedDuration::from_mins(start + minutes)),
    };
    let mut feature = Task::new(1, "feature".into(), t0);
    feature.tags = vec!["backend".into()];
    feature.sessions = vec![session(0, 60), session(90, 30)];
    let mut fix = Task::new(2, "fix".into(), t0);
    fix.tags = vec!["backend".into(), "prod".into()];
    fix.sessions = vec![session(60, 30)];
    let f = Fixture::new(vec![feature, fix]);

    let mut view = ReportView::new(Period::containing(Unit::Day, crate::model::local(t0).datetime()));
    let report = f.brain.report(&view);
    assert_eq!(report.total, SignedDuration::from_mins(120));
    let rows: Vec<_> = report.rows.iter().map(|r| (r.label.as_str(), r.total.as_mins())).collect();
    assert_eq!(rows, [("#1 feature", 90), ("#2 fix", 30)]);
    assert_eq!(report.timeline.len(), 3);

    view.group = Group::Tag;
    let rows: Vec<_> = f.brain.report(&view).rows.iter().map(|r| (r.label.clone(), r.total.as_mins())).collect();
    assert_eq!(rows, [("#backend".to_string(), 120), ("#prod".to_string(), 30)]);

    view.query = "fix".into();
    assert_eq!(f.brain.report(&view).total, SignedDuration::from_mins(30), "a search keeps only the tasks matching it");
}

#[test]
fn the_calendar_lists_each_days_interactions() {
    use crate::model::{Comment, StatusChange};
    use crate::period::{Period, Unit};
    let t0 = crate::model::parse_ts("2026-09-24 09:00").unwrap();
    let at = |minutes: i64| t0 + SignedDuration::from_mins(minutes);
    let mut feature = Task::new(1, "feature".into(), t0);
    feature.tags = vec!["backend".into()];
    feature.status = Status::Parked;
    feature.history = vec![
        StatusChange { at: at(10), from: Status::Todo, to: Status::Doing, by: Author::Human },
        StatusChange { at: at(70), from: Status::Doing, to: Status::Parked, by: Author::Human },
    ];
    feature.sessions = vec![Session { start: at(10), end: Some(at(70)) }];
    feature.comments = vec![Comment::new(at(30), "\nhalf way\nmore".into(), Author::Human)];
    // A note from the next day, and a session that runs past midnight.
    let mut note = Task::new(2, "gotcha".into(), at(24 * 60));
    note.kind = Kind::Note;
    let mut late = Task::new(3, "late".into(), at(-60));
    late.status = Status::Done;
    late.sessions = vec![Session { start: at(14 * 60), end: Some(at(16 * 60)) }];
    let f = Fixture::new(vec![feature, note, late]);

    let mut view = CalendarView::new(Period::containing(Unit::Week, crate::model::local(t0).datetime()));
    let calendar = f.brain.calendar(&view);
    assert_eq!(calendar.days.len(), 7);
    let thursday = &calendar.days[3];
    let what: Vec<_> = thursday.events.iter().map(|e| (e.id, e.what.clone(), e.worked, e.comments)).collect();
    // One line per entry and day: #3 was only created that day (and worked late), #1's last move wins
    // over its creation, the move into doing, its session and its comment.
    assert_eq!(
        what,
        [
            (3, What::Created, SignedDuration::from_mins(60), 0),
            (1, What::Moved { from: Status::Doing, to: Status::Parked }, SignedDuration::from_mins(60), 1),
        ]
    );
    assert_eq!(thursday.tracked, SignedDuration::from_mins(60 + 60), "the late session counts until midnight");
    let friday = &calendar.days[4];
    assert_eq!(friday.events.iter().map(|e| e.id).collect::<Vec<_>>(), [3, 2], "midnight, then the note");
    assert_eq!(calendar.tracked, SignedDuration::from_mins(180));
    assert_eq!(calendar.ids(), [3, 1, 2]);

    view.show = Show::Comments;
    assert_eq!(f.brain.calendar(&view).events(), 1);
    view.show = Show::All;
    view.tag = Some("backend".into());
    let calendar = f.brain.calendar(&view);
    assert_eq!((calendar.ids(), calendar.tracked), (vec![1], SignedDuration::from_mins(60)));
}

#[test]
fn a_calendar_day_ends_before_the_next_midnight() {
    use crate::period::{Period, Unit};
    let noon = crate::model::parse_ts("2026-09-24 12:00").unwrap();
    let day = Period::containing(Unit::Day, crate::model::local(noon).datetime());
    let next = day.bounds().1;
    let late = Task::new(1, "late".into(), next - SignedDuration::from_secs(1));
    let tomorrow = Task::new(2, "tomorrow".into(), next);
    let f = Fixture::new(vec![late, tomorrow]);
    assert_eq!(f.brain.calendar(&CalendarView::new(day)).ids(), [1], "the next day's midnight is the next day's");
}

#[test]
fn a_calendar_day_of_several_sessions_spans_from_the_first() {
    use crate::period::{Period, Unit};
    let t0 = crate::model::parse_ts("2026-09-24 09:00").unwrap();
    let session = |start: i64, end: i64| Session {
        start: t0 + SignedDuration::from_mins(start),
        end: Some(t0 + SignedDuration::from_mins(end)),
    };
    let mut task = Task::new(1, "twice".into(), t0 - SignedDuration::from_hours(24));
    task.sessions = vec![session(0, 10), session(60, 61)];
    let f = Fixture::new(vec![task]);
    let mut view = CalendarView::new(Period::containing(Unit::Day, crate::model::local(t0).datetime()));
    view.show = Show::Time;
    let calendar = f.brain.calendar(&view);
    let event = &calendar.days[0].events[0];
    let end = match event.what {
        What::Worked { end } => end,
        _ => None,
    };
    assert_eq!(
        (event.at, end, event.worked),
        (t0, Some(t0 + SignedDuration::from_mins(61)), SignedDuration::from_mins(11))
    );
}

#[test]
fn the_timeline_shows_untracked_gaps_of_five_minutes_or_more() {
    use crate::period::{Period, Unit};
    let t0 = crate::model::parse_ts("2026-09-24 09:00").unwrap();
    let session = |start: i64, end: i64| Session {
        start: t0 + SignedDuration::from_mins(start),
        end: Some(t0 + SignedDuration::from_mins(end)),
    };
    let mut long = Task::new(1, "long".into(), t0);
    // 09:00-10:00, then 10:04-10:10 (a 4-minute pause: not shown) and 10:30-10:40 (20 minutes: shown).
    long.sessions = vec![session(0, 60), session(64, 70), session(90, 100)];
    let mut inside = Task::new(2, "inside".into(), t0);
    // 09:10-09:20 runs within the first: no gap before it, and 10:04 still counts from 10:00.
    inside.sessions = vec![session(10, 20)];
    let report = Fixture::new(vec![long, inside])
        .brain
        .report(&ReportView::new(Period::containing(Unit::Day, crate::model::local(t0).datetime())));
    let gaps: Vec<_> = report
        .timeline_with_gaps(t0 + SignedDuration::from_mins(120))
        .iter()
        .map(|(gap, slot)| (slot.id, gap.map(|g| g.as_mins())))
        .collect();
    assert_eq!(gaps, [(1, None), (2, None), (1, None), (1, Some(20))]);
}

#[test]
fn reports_and_calendars_of_several_brains_merge_counting_overlaps_once() {
    use crate::period::{Period, Unit};
    let t0 = crate::model::parse_ts("2026-09-24 09:00").unwrap();
    let worked = |id: u32, title: &str, start: i64| {
        let mut task = Task::new(id, title.into(), t0);
        task.tags = vec!["backend".into()];
        task.sessions = vec![Session {
            start: t0 + SignedDuration::from_mins(start),
            end: Some(t0 + SignedDuration::from_mins(start + 30)),
        }];
        task
    };
    // 09:00–09:30 and 09:15–09:45: 45 minutes of the day, though each task has 30.
    let (api, web) = (Fixture::new(vec![worked(1, "fix", 0)]), Fixture::new(vec![worked(1, "export", 15)]));
    let mut view = ReportView::new(Period::containing(Unit::Day, crate::model::local(t0).datetime()));
    let merged = Report::merge(
        vec![(Some("api".into()), api.brain.report(&view)), (Some("web".into()), web.brain.report(&view))],
        &view,
    );
    let rows: Vec<_> = merged.rows.iter().map(|r| (r.label.as_str(), r.total.as_mins())).collect();
    assert_eq!(rows, [("api #1 fix", 30), ("web #1 export", 30)], "each task keeps its own time");
    assert_eq!(merged.total, SignedDuration::from_mins(45), "the overlap counts once");
    assert_eq!(merged.timeline[1].label(), "web #1 export");
    view.group = Group::Tag;
    let merged = Report::merge(vec![(None, api.brain.report(&view)), (None, web.brain.report(&view))], &view);
    let rows: Vec<_> = merged.rows.iter().map(|r| (r.label.as_str(), r.total.as_mins())).collect();
    assert_eq!(rows, [("#backend", 45)], "one #backend row, by the clock too");

    let view = CalendarView::new(Period::containing(Unit::Day, crate::model::local(t0).datetime()));
    let calendar = Calendar::merge(vec![api.brain.calendar(&view), web.brain.calendar(&view)]);
    assert_eq!(calendar.entries(), [(0, 1), (1, 1)]);
    assert_eq!(calendar.tracked, SignedDuration::from_mins(45));
}

#[test]
fn a_months_calendar_is_whole_weeks() {
    use crate::period::{Period, Unit};
    let september = Period::containing(
        Unit::Month,
        crate::model::local(crate::model::parse_ts("2026-09-24 09:00").unwrap()).datetime(),
    );
    let calendar = Fixture::with_titles(&[]).brain.calendar(&CalendarView::new(september));
    let first = &calendar.days[0];
    assert_eq!((first.date.to_string(), first.in_period), ("2026-08-31".to_string(), false));
    let last = calendar.days.last().unwrap();
    assert_eq!((last.date.to_string(), calendar.days.len()), ("2026-10-04".to_string(), 35));
    assert_eq!(calendar.days.iter().filter(|d| d.in_period).count(), 30);
}

#[test]
fn a_new_decision_starts_from_the_adr_sections() {
    let mut f = Fixture::with_titles(&[]);
    let id = f.brain.add(NewEntry { kind: Kind::Decision, title: "Use markdown".into(), ..NewEntry::default() });
    let decision = f.brain.task(id.unwrap()).unwrap();
    assert!(decision.description.starts_with("### Context"));
}

#[test]
fn the_largest_id_there_is_is_never_followed_by_a_reused_one() {
    let mut f = Fixture::new(vec![Task::new(u32::MAX, "hand-edited".into(), now())]);
    let error = f.brain.add(NewEntry { title: "next".into(), ..NewEntry::default() }).unwrap_err().to_string();
    assert!(error.contains("no ids left"), "{error}");
    assert_eq!(f.reloaded().len(), 1, "nothing written over");
}

/// What `task`'s activity says, without the times.
fn changes(task: &Task) -> Vec<(Author, Changed)> {
    task.activity.iter().map(|a| (a.by, a.change.clone())).collect()
}

/// The words of a list, as `Changed`'s lists keep them.
fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(ToString::to_string).collect()
}

#[test]
fn edits_are_logged_with_who_made_them() {
    let mut f = Fixture::with_titles(&["fix login"]);
    f.brain.author = Author::Agent;
    f.brain.update(1, "Fix login", vec!["ux".into()]).unwrap();
    f.brain.update(1, "Fix login", vec!["ux".into()]).unwrap();
    f.brain.set_description(1, "steps").unwrap();
    f.brain.set_description(1, "steps").unwrap();
    f.brain.add_comment(1, "a comment isn't a change to log").unwrap();
    f.brain.set_status(1, Status::Doing).unwrap();
    let expected = [
        (Author::Agent, Changed::Title { from: "fix login".into(), to: "Fix login".into() }),
        (Author::Agent, Changed::Tags { added: words(&["ux"]), removed: vec![] }),
        (Author::Agent, Changed::Description),
    ];
    assert_eq!(changes(&f.reloaded()[0]), expected, "once each, on disk");
}

#[test]
fn relating_two_entries_is_logged_in_both_whichever_keeps_the_link() {
    let mut f = Fixture::with_titles(&["a", "b", "c"]);
    f.brain.toggle_link(1, 2).unwrap();
    let related = |added: &[&str], removed: &[&str]| Changed::Related { added: words(added), removed: words(removed) };
    let on_disk = f.reloaded();
    assert_eq!(changes(&on_disk[0]), [(Author::Human, related(&["2"], &[]))]);
    assert_eq!(changes(&on_disk[1]), [(Author::Human, related(&["1"], &[]))], "the side without the link too");
    assert_eq!(changes(&on_disk[2]), []);
    assert_eq!((&on_disk[0].links, &on_disk[1].links), (&vec![2], &vec![]), "the link is kept by the one given first");

    f.brain.author = Author::Agent;
    f.brain.link(3, &[1, 2], &[]).unwrap();
    f.brain.link(3, &[1], &[]).unwrap();
    let on_disk = f.reloaded();
    assert_eq!(changes(&on_disk[2]), [(Author::Agent, related(&["1", "2"], &[]))], "what it wasn't related to, once");
    assert_eq!(changes(&on_disk[0])[1..], [(Author::Agent, related(&["3"], &[]))]);
    assert_eq!(changes(&on_disk[1])[1..], [(Author::Agent, related(&["3"], &[]))]);
}

#[test]
fn linking_logs_only_what_it_wasnt_related_to() {
    // Related on disk, not through the brain: a repeat in the same second would merge into the first and not show.
    let mut a = Task::new(1, "a".into(), now());
    a.links = vec![3];
    let mut f = Fixture::new(vec![a, Task::new(2, "b".into(), now()), Task::new(3, "c".into(), now())]);
    f.brain.link(3, &[1, 2, 2], &[]).unwrap();
    let on_disk = f.reloaded();
    let added = |word: &str| vec![(Author::Human, Changed::Related { added: words(&[word]), removed: vec![] })];
    assert_eq!(changes(&on_disk[0]), [], "already related");
    assert_eq!((changes(&on_disk[1]), changes(&on_disk[2])), (added("3"), added("2")));
}

#[test]
fn unrelating_two_entries_is_logged_in_both() {
    // Related on disk, not through the brain: one author's link and unlink in one second would be nothing.
    let mut a = Task::new(1, "a".into(), now());
    a.links = vec![2];
    let mut f = Fixture::new(vec![a, Task::new(2, "b".into(), now())]);
    f.brain.author = Author::Agent;
    assert!(!f.brain.toggle_link(2, 1).unwrap(), "from the side without the link");
    let unrelated = |word: &str| [(Author::Agent, Changed::Related { added: vec![], removed: words(&[word]) })];
    let on_disk = f.reloaded();
    assert_eq!(on_disk[0].links, Vec::<u32>::new());
    assert_eq!((changes(&on_disk[0]), changes(&on_disk[1])), (unrelated("2").to_vec(), unrelated("1").to_vec()));
}

#[test]
fn deleting_an_entry_logs_nothing_in_those_related_to_it() {
    let mut f = Fixture::with_titles(&["a", "b"]);
    f.brain.toggle_link(1, 2).unwrap();
    f.brain.delete(2).unwrap();
    assert_eq!(f.reloaded()[0].activity.len(), 1, "only the link: its going is the entry's, not a change to this one");
}

/// Another program's brain over the fixture's folder, as an agent's `kb` opens it.
fn other(f: &Fixture) -> Brain {
    Brain::open(Store::at(f.dir.path()).unwrap()).unwrap()
}

/// Where the brain read the entry with this id from.
fn path(brain: &Brain, id: u32) -> PathBuf {
    brain.task(id).unwrap().path.clone().unwrap()
}

#[test]
fn reloading_files_reads_those_changed_added_or_deleted_and_no_other() {
    let mut f = Fixture::with_titles(&["one", "two", "three", "four"]);
    let mut kb = other(&f);
    kb.add_comment(1, "seen").unwrap();
    // A new title, a new file name: the old one is gone.
    kb.update(2, "two renamed", Vec::new()).unwrap();
    let five = kb.add(NewEntry { title: "five".into(), ..NewEntry::default() }).unwrap();
    kb.delete(3).unwrap();
    kb.add_comment(4, "not listed").unwrap();
    let files = [path(&kb, 1), path(&f.brain, 2), path(&kb, 2), path(&kb, five), path(&f.brain, 3)];
    f.brain.reload_files(&files).unwrap();
    let mut ids: Vec<u32> = f.brain.tasks.iter().map(|t| t.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, 2, 4, five], "the deleted entry gone, the added one there, the renamed one once");
    assert_eq!(f.brain.task(1).unwrap().comments.len(), 1, "a changed file is read again");
    assert_eq!(f.brain.task(2).unwrap().title, "two renamed");
    assert_eq!(f.brain.task(4).unwrap().comments, [], "a file left out stays as read");
}

#[test]
fn reloading_a_file_given_twice_or_spelled_otherwise_reads_it_once() {
    let mut f = Fixture::with_titles(&["one", "two"]);
    let mut kb = other(&f);
    kb.add_comment(1, "seen").unwrap();
    let file = path(&f.brain, 1);
    let spelled = f.dir.path().join(".").join(file.file_name().unwrap());
    f.brain.reload_files(&[file.clone(), spelled, file]).unwrap();
    let mut ids: Vec<u32> = f.brain.tasks.iter().map(|t| t.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, 2], "not two of #1, nor one renumbered");
    assert_eq!(f.brain.task(1).unwrap().comments.len(), 1);
}

#[test]
fn reloading_a_file_deleted_by_hand_drops_the_links_to_it() {
    let mut f = Fixture::with_titles(&["one", "two"]);
    f.brain.toggle_link(1, 2).unwrap();
    let gone = path(&f.brain, 2);
    std::fs::remove_file(&gone).unwrap();
    f.brain.reload_files(&[gone]).unwrap();
    assert!(f.brain.task(1).unwrap().links.is_empty(), "in memory");
    assert!(f.reloaded()[0].links.is_empty(), "and on disk");
}

#[test]
fn reloading_a_file_that_no_longer_reads_skips_it_until_it_does() {
    let mut f = Fixture::with_titles(&["one", "two"]);
    let file = path(&f.brain, 1);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, "not an entry").unwrap();
    f.brain.reload_files(std::slice::from_ref(&file)).unwrap();
    assert!(f.brain.task(1).is_none(), "skipped");
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(matches!(&f.brain.warnings[..], [w] if w.starts_with(&format!("{name}: "))), "{:?}", f.brain.warnings);
    std::fs::write(&file, text).unwrap();
    f.brain.reload_files(&[file]).unwrap();
    assert!(f.brain.task(1).is_some() && f.brain.warnings.is_empty(), "read again: {:?}", f.brain.warnings);
}

#[test]
fn reloading_a_copy_of_an_entry_gives_the_copy_a_new_id() {
    let mut f = Fixture::with_titles(&["one", "two"]);
    let copy = f.dir.path().join("0001-one (conflicted copy).md");
    std::fs::copy(path(&f.brain, 1), &copy).unwrap();
    f.brain.reload_files(&[copy]).unwrap();
    let mut ids: Vec<u32> = f.brain.tasks.iter().map(|t| t.id).collect();
    ids.sort_unstable();
    assert_eq!(ids, [1, 2, 3], "as a full load does");
}

#[test]
fn reloading_the_tag_colors_file_reads_the_colors_again() {
    let mut f = Fixture::new(vec![{
        let mut task = Task::new(1, "one".into(), now());
        task.tags = vec!["ui".into()];
        task
    }]);
    let mut kb = other(&f);
    let tags = kb.store.dir().join(store::TAGS_FILE);
    let before = std::fs::read_to_string(&tags).unwrap();
    kb.tag_colors = crate::tags::TagColors::default();
    kb.tag_colors.assign(["ux".to_string()].iter());
    kb.store.save_tag_colors(&kb.tag_colors).unwrap();
    assert_ne!(std::fs::read_to_string(&tags).unwrap(), before);
    f.brain.reload_files(&[tags]).unwrap();
    assert!(f.brain.tag_colors.chip("ux").is_some(), "the colors as the file has them now");
}

#[test]
fn a_command_on_one_entry_reads_only_its_file_when_it_alone_is_named_for_it() {
    let tasks = [5, 50, 15].map(|id| Task::new(id, format!("task {id}"), now())).into();
    let fixture = Fixture::new(tasks);
    let central = tempfile::tempdir().unwrap();
    let open = |id| Brain::open_for(Store::at(fixture.dir.path()).unwrap(), central.path(), Some(id)).unwrap();
    let (brain, skipped) = open(5);
    let ids: Vec<u32> = brain.tasks.iter().map(|t| t.id).collect();
    assert_eq!((ids, skipped), (vec![5], vec![]), "#50's and #15's files aren't #5's");
    // Without an entry alone, every one.
    let (brain, _) = Brain::open_for(Store::at(fixture.dir.path()).unwrap(), central.path(), None).unwrap();
    assert_eq!(brain.tasks.len(), 3);
    // Nothing named for it, as a file renamed by hand: every entry is read to find it.
    let named = fixture.dir.path().join("0015-task-15.md");
    std::fs::rename(&named, fixture.dir.path().join("fifteen.md")).unwrap();
    assert_eq!(open(15).0.tasks.len(), 3, "renamed");
    // A file named for it holding another id, edited by hand: every entry too.
    std::fs::write(&named, Task::new(51, "task 51".into(), now()).to_markdown()).unwrap();
    assert_eq!(open(15).0.tasks.len(), 4, "named for it, another's");
}

#[test]
fn a_command_on_one_entry_reads_every_one_when_its_file_isnt_alone_or_doesnt_read() {
    let fixture = Fixture::with_titles(&["one", "two"]);
    let central = tempfile::tempdir().unwrap();
    let open = |id| Brain::open_for(Store::at(fixture.dir.path()).unwrap(), central.path(), Some(id)).unwrap();
    // A sync conflict's copy beside it: the whole read gives the copy an id of its own, as every command's did.
    let copy = fixture.dir.path().join("0001-one (conflicted copy).md");
    std::fs::copy(fixture.dir.path().join("0001-one.md"), &copy).unwrap();
    let (brain, _) = open(1);
    assert_eq!(brain.tasks.iter().map(|t| t.id).max(), Some(3), "renumbered");
    assert!(!copy.exists());
    // A broken file named for it: read whole, the command says it was skipped.
    std::fs::write(fixture.dir.path().join("0002-two (broken).md"), "# two\n\nno id\n").unwrap();
    let (brain, skipped) = open(2);
    assert_eq!((brain.tasks.len(), skipped.len()), (3, 1));
}

#[test]
fn a_brain_a_newer_kanbrain_wrote_is_refused_before_one_entry_is_read() {
    let fixture = Fixture::with_titles(&["one"]);
    let central = tempfile::tempdir().unwrap();
    let newer = crate::migrate::FORMAT + 1;
    std::fs::write(fixture.dir.path().join(crate::migrate::FORMAT_FILE), format!("{newer}\n")).unwrap();
    let opened = Brain::open_for(Store::at(fixture.dir.path()).unwrap(), central.path(), Some(1));
    assert!(opened.unwrap_err().is::<crate::migrate::TooNew>());
}

#[test]
fn deleting_a_task_frees_the_tasks_it_blocked_and_moving_one_drops_its_blockers() {
    let mut f = Fixture::with_titles(&["schema", "api", "ui"]);
    f.brain.block(2, &[1], &[]).unwrap();
    f.brain.block(3, &[1, 2], &[]).unwrap();
    f.brain.delete(1).unwrap();
    let blockers: Vec<_> = f.reloaded().iter().map(|t| (t.id, t.blocked_by.clone())).collect();
    assert_eq!(blockers, [(2, vec![]), (3, vec![2])]);

    let mut to = Fixture::with_titles(&["there"]);
    f.brain.move_to(3, &mut to.brain).unwrap();
    let moved = &to.reloaded()[1];
    assert!(moved.blocked_by.is_empty() && moved.unknown.blocked_by.is_empty(), "named #2 here, nowhere there");
}

#[test]
fn moving_a_task_leaves_its_links_and_blockers_in_other_repositories_behind() {
    let mut task = Task::new(1, "feature".into(), now());
    task.repo_links = vec![RepoLink { repo: "api".into(), id: 4 }];
    task.repo_blocked_by = vec![RepoLink { repo: "api".into(), id: 4 }];
    let mut from = Fixture::new(vec![task]);
    let mut to = Fixture::with_titles(&["there"]);
    from.brain.move_to(1, &mut to.brain).unwrap();
    let moved = to.brain.task(2).unwrap();
    assert!(moved.repo_links.is_empty() && moved.repo_blocked_by.is_empty(), "{moved:?}");
}

#[test]
fn loading_drops_blockers_deleted_by_hand() {
    let mut feature = Task::new(1, "feature".into(), now());
    feature.blocked_by = vec![2, 7];
    let f = Fixture::new(vec![feature, Task::new(2, "fix".into(), now())]);
    assert_eq!(f.brain.task(1).unwrap().blocked_by, [2]);
    assert_eq!(f.reloaded()[0].blocked_by, [2], "and the file is fixed");
}

/// A note, and a task and a decision beside it.
fn note_fixture() -> Fixture {
    let mut note = Task::new(1, "Redis is on 6379".into(), now());
    note.kind = Kind::Note;
    let mut decision = Task::new(3, "Use Redis".into(), now());
    decision.kind = Kind::Decision;
    Fixture::new(vec![note, Task::new(2, "A task".into(), now()), decision])
}

#[test]
fn a_note_is_reviewed_today_once() {
    let mut fixture = note_fixture();
    assert!(fixture.brain.review(1).unwrap());
    let today = crate::model::today();
    assert_eq!(fixture.reloaded()[0].reviewed, Some(today));
    assert!(!fixture.brain.review(1).unwrap(), "nothing changed the second time");
    // A review of another day is moved to today.
    fixture.brain.tasks.iter_mut().find(|t| t.id == 1).unwrap().reviewed = today.yesterday().ok();
    assert!(fixture.brain.review(1).unwrap());
    assert_eq!(fixture.brain.entry(1).unwrap().reviewed, Some(today));
    for id in [2, 3] {
        assert!(matches!(error(fixture.brain.review(id)), ApiError::NotANote(i, _) if i == id));
        assert!(matches!(error(fixture.brain.retire(id, None)), ApiError::NotANote(i, _) if i == id));
    }
    assert!(matches!(error(fixture.brain.review(9)), ApiError::NotFound(9)));
    assert_eq!(fixture.reloaded()[1].reviewed, None, "the task is as it was");
}

#[test]
fn a_note_is_retired_on_its_first_day_and_says_what_replaced_it() {
    let mut fixture = note_fixture();
    assert!(fixture.brain.retire(1, None).unwrap());
    let today = crate::model::today();
    let note = &fixture.reloaded()[0];
    assert_eq!((note.retired, note.replaced_by), (Some(today), None));
    assert!(!fixture.brain.retire(1, None).unwrap(), "already retired: nothing changed");
    fixture.brain.tasks.iter_mut().find(|t| t.id == 1).unwrap().retired = today.yesterday().ok();
    assert!(fixture.brain.retire(1, Some(4)).unwrap(), "now it's replaced by one");
    let note = &fixture.reloaded()[0];
    assert_eq!((note.retired, note.replaced_by), (today.yesterday().ok(), Some(4)), "its first day kept");
    assert!(!fixture.brain.retire(1, Some(4)).unwrap());
}

#[test]
fn a_replacement_retires_the_note_and_links_both() {
    let mut fixture = note_fixture();
    let new = NewEntry { kind: Kind::Note, title: "Redis is on 6380".into(), ..NewEntry::default() };
    let id = fixture.brain.replace(1, new).unwrap();
    assert_eq!(id, 4);
    let tasks = fixture.reloaded();
    let (old, new) = (&tasks[0], &tasks[3]);
    assert_eq!((old.retired, old.replaced_by), (Some(crate::model::today()), Some(4)));
    assert_eq!(old.comments.len(), 1);
    assert_eq!(old.comments[0].body, "Replaced by #4.");
    assert_eq!((new.retired, new.replaced_by), (None, None));
    assert!(fixture.brain.are_related(1, 4));
    // Linked once even when asked to link it too.
    let again = NewEntry { kind: Kind::Note, title: "Redis again".into(), links: vec![1], ..NewEntry::default() };
    let id = fixture.brain.replace(1, again).unwrap();
    assert_eq!(fixture.brain.entry(id).unwrap().links, [1]);
}

#[test]
fn a_replacement_is_a_note_for_a_note_and_nothing_is_written_otherwise() {
    let mut fixture = note_fixture();
    let new = |kind| NewEntry { kind, title: "x".into(), ..NewEntry::default() };
    assert!(matches!(error(fixture.brain.replace(2, new(Kind::Note))), ApiError::NotANote(2, _)));
    assert!(matches!(error(fixture.brain.replace(9, new(Kind::Note))), ApiError::NotFound(9)));
    let refused = fixture.brain.replace(1, new(Kind::Decision)).unwrap_err().to_string();
    assert_eq!(refused, "a note's replacement is a note");
    assert_eq!(fixture.reloaded().len(), 3, "no entry was added");
    assert_eq!(fixture.reloaded()[0].retired, None);
}

#[test]
fn a_note_moved_to_another_brain_loses_the_id_of_its_replacement() {
    let mut from = note_fixture();
    let mut to = Fixture::with_titles(&[]);
    from.brain.retire(1, Some(2)).unwrap();
    let id = from.brain.move_to(1, &mut to.brain).unwrap();
    let moved = to.brain.entry(id).unwrap();
    assert_eq!((moved.replaced_by, moved.retired), (None, Some(crate::model::today())));
}

/// A brain with tasks 1 and 2 done, 3 still todo and a note, 4.
fn with_done_tasks() -> Fixture {
    let mut f = Fixture::with_titles(&["one", "two", "three"]);
    f.brain.set_status(1, Status::Done).unwrap();
    f.brain.set_status(2, Status::Done).unwrap();
    f.brain.add(NewEntry { kind: Kind::Note, title: "a note".into(), ..NewEntry::default() }).unwrap();
    f
}

#[test]
fn archiving_by_hand_writes_the_field_and_keeps_the_file() {
    let mut f = with_done_tasks();
    let file = f.brain.task(1).unwrap().path.clone();
    assert_eq!(f.brain.archive(&[1, 1]).unwrap(), 1, "a task once");
    assert_eq!(f.brain.archive(&[1]).unwrap(), 0, "already archived, nothing written");
    let disk = f.reloaded();
    assert!(disk[0].archived.is_some() && disk[1].archived.is_none());
    assert_eq!(disk[0].path, file, "the file stays where it is");
    assert!(f.brain.is_archived(f.brain.task(1).unwrap()));
    assert!(!f.brain.is_archived(f.brain.task(2).unwrap()));
    assert_eq!(f.brain.unarchive(&[1, 1]).unwrap(), 1, "a task once");
    assert_eq!(f.brain.unarchive(&[1]).unwrap(), 0, "nothing to take back");
    assert!(f.reloaded()[0].archived.is_none());
}

#[test]
fn archiving_is_all_or_nothing() {
    let mut f = with_done_tasks();
    assert_eq!(error(f.brain.archive(&[1, 3])), ApiError::NotDone(3));
    assert_eq!(error(f.brain.archive(&[1, 9])), ApiError::NotFound(9));
    assert_eq!(error(f.brain.archive(&[1, 4])), ApiError::NotATask(4, Kind::Note));
    assert!(f.reloaded()[0].archived.is_none(), "the done one wasn't archived either");
    f.brain.archive(&[1]).unwrap();
    assert_eq!(error(f.brain.unarchive(&[1, 9])), ApiError::NotFound(9));
    assert!(f.reloaded()[0].archived.is_some(), "nor taken back");
    assert_eq!(error(f.brain.unarchive(&[1, 4])), ApiError::NotATask(4, Kind::Note));
    assert_eq!(f.brain.unarchive(&[2, 3]).unwrap(), 0, "never archived: nothing to do, not an error");
}

#[test]
fn reopening_a_task_takes_it_out_of_the_archive() {
    let mut f = with_done_tasks();
    f.brain.archive(&[1]).unwrap();
    f.brain.set_status(1, Status::Todo).unwrap();
    assert!(f.reloaded()[0].archived.is_none());
    f.brain.set_status(1, Status::Done).unwrap();
    assert!(!f.brain.is_archived(f.brain.task(1).unwrap()));
}

#[test]
fn the_automatic_setting_is_per_brain_and_rewrites_nothing() {
    let mut f = with_done_tasks();
    let long_ago = now() - SignedDuration::from_hours(40 * 24);
    // Task 1 was finished a long time ago; 2 just now.
    let (one, two, three) = (f.brain.find(1).unwrap(), f.brain.find(2).unwrap(), f.brain.find(3).unwrap());
    f.brain.tasks[one].history.last_mut().unwrap().at = long_ago;
    f.brain.tasks[one].created = long_ago;
    let before = std::fs::read_to_string(f.brain.tasks[one].path.as_ref().unwrap()).unwrap();
    assert!(!f.brain.is_archived(&f.brain.tasks[one]), "off by default");
    let day30 = SignedDuration::from_hours(30 * 24);
    f.brain.set_archive_after(Some(day30)).unwrap();
    assert!(f.brain.is_archived(&f.brain.tasks[one]));
    assert!(!f.brain.is_archived(&f.brain.tasks[two]), "finished lately");
    assert!(!f.brain.is_archived(&f.brain.tasks[three]), "not done");
    assert_eq!(std::fs::read_to_string(f.dir.path().join("settings")).unwrap(), "archive-after: 30d\n");
    assert_eq!(std::fs::read_to_string(f.brain.tasks[one].path.as_ref().unwrap()).unwrap(), before);
    // Another program reading the folder gets the setting.
    let again = Brain::read_only(Store::at(f.dir.path()).unwrap()).unwrap();
    assert_eq!(again.archive_after, Some(day30));
    assert_eq!(Brain::open(Store::at(f.dir.path()).unwrap()).unwrap().archive_after, Some(day30));
    let mut reloaded = Brain::open(Store::at(f.dir.path()).unwrap()).unwrap();
    reloaded.archive_after = None;
    reloaded.reload().unwrap();
    assert_eq!(reloaded.archive_after, Some(day30), "a reload reads it again");
    // Taken back by hand only when there's something written to take back.
    assert_eq!(error(f.brain.unarchive(&[1])), ApiError::ArchivedByAge(1));
    f.brain.set_archive_after(None).unwrap();
    assert!(!f.brain.is_archived(&f.brain.tasks[one]));
    assert!(!f.dir.path().join("settings").exists());
    assert_eq!(f.brain.archive_after, None);
}

#[test]
fn saving_a_setting_keeps_the_ones_this_version_does_not_read() {
    let mut f = with_done_tasks();
    std::fs::write(f.dir.path().join("settings"), "newer: thing\n").unwrap();
    f.brain.set_archive_after(Some(SignedDuration::from_hours(24))).unwrap();
    assert_eq!(std::fs::read_to_string(f.dir.path().join("settings")).unwrap(), "archive-after: 1d\nnewer: thing\n");
    f.brain.set_archive_after(None).unwrap();
    assert_eq!(std::fs::read_to_string(f.dir.path().join("settings")).unwrap(), "newer: thing\n");
}

#[test]
fn people_are_assigned_and_taken_off_whatever_their_case() {
    let mut f = Fixture::with_titles(&["feature", "bug"]);
    let names = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
    assert!(f.brain.assign(1, &names(&["Ana", "bo,", "@ana"])).unwrap());
    assert_eq!(f.reloaded()[0].assigned, ["Ana", "bo"], "as typed, once, in order");
    assert!(!f.brain.assign(1, &names(&["ANA", "BO"])).unwrap(), "already there, nothing written");
    assert!(f.brain.assign(1, &names(&["carl"])).unwrap(), "after the others");
    assert_eq!(f.reloaded()[0].assigned, ["Ana", "bo", "carl"]);
    assert!(f.reloaded()[1].assigned.is_empty(), "only that entry");
    assert!(f.brain.unassign(1, &names(&["BO", "dan"])).unwrap());
    assert_eq!(f.reloaded()[0].assigned, ["Ana", "carl"]);
    assert!(!f.brain.unassign(1, &names(&["bo"])).unwrap());
    assert_eq!(error(f.brain.assign(9, &names(&["ana"]))), ApiError::NotFound(9));
    assert_eq!(error(f.brain.unassign(9, &names(&["ana"]))), ApiError::NotFound(9));
    let note = f.brain.add(NewEntry { kind: Kind::Note, title: "n".into(), ..NewEntry::default() }).unwrap();
    assert!(f.brain.assign(note, &names(&["ana"])).unwrap(), "any entry, as tags");
}

#[test]
fn assigning_is_logged_by_every_path_with_who_made_it() {
    let mut f = Fixture::with_titles(&["feature"]);
    let names = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<Vec<_>>();
    let assigned =
        |added: &[&str], removed: &[&str]| Changed::Assigned { added: words(added), removed: words(removed) };
    f.brain.assign(1, &names(&["Ana", "bo"])).unwrap();
    f.brain.assign(1, &names(&["ana"])).unwrap();
    f.brain.author = Author::Agent;
    f.brain.unassign(1, &names(&["BO", "dan"])).unwrap();
    f.brain.unassign(1, &names(&["bo"])).unwrap();
    assert!(f.brain.set_assigned(1, &names(&["carl", "Ana"])).unwrap());
    assert!(!f.brain.set_assigned(1, &names(&["carl", "Ana"])).unwrap(), "as it is: nothing written or logged");
    let on_disk = f.reloaded();
    assert_eq!(on_disk[0].assigned, ["carl", "Ana"], "as given, in order");
    let logged = changes(&on_disk[0]);
    assert_eq!(logged[0], (Author::Human, assigned(&["Ana", "bo"], &[])), "once, as the first");
    // The agent's, which a second boundary between them may split in two: together, who it took off and put on.
    let (mut added, mut removed) = (Vec::new(), Vec::new());
    for (by, change) in &logged[1..] {
        let Changed::Assigned { added: more, removed: fewer } = change else { panic!("{change:?}") };
        assert_eq!(*by, Author::Agent);
        added.extend(more.clone());
        removed.extend(fewer.clone());
    }
    assert_eq!((added, removed), (words(&["carl"]), words(&["bo"])), "dan was never on it, Ana stayed");
    assert_eq!(error(f.brain.set_assigned(9, &names(&["ana"]))), ApiError::NotFound(9));
}

#[test]
fn an_entry_is_created_assigned_and_keeps_its_people_when_moved() {
    let mut from = Fixture::with_titles(&[]);
    let mut to = Fixture::with_titles(&[]);
    let new = NewEntry {
        title: "feature".into(),
        assigned: vec!["Ana".into(), "ana".into(), "bo".into()],
        ..NewEntry::default()
    };
    let id = from.brain.add(new).unwrap();
    assert_eq!(from.reloaded()[0].assigned, ["Ana", "bo"]);
    from.brain.add_comment_as(id, "mine", "@Ana").unwrap();
    from.brain.move_to(id, &mut to.brain).unwrap();
    let moved = &to.reloaded()[0];
    assert_eq!(moved.assigned, ["Ana", "bo"]);
    assert_eq!(moved.comments[0].by.as_deref(), Some("Ana"));
}

#[test]
fn a_comment_speaks_for_one_name() {
    let mut f = Fixture::with_titles(&["feature"]);
    f.brain.add_comment_as(1, "plain", "ana").unwrap();
    f.brain.add_comment(1, "no one").unwrap();
    f.brain.author = Author::Agent;
    f.brain.add_comment_as(1, "by an agent", "Bo").unwrap();
    let comments = &f.reloaded()[0].comments;
    let by: Vec<_> = comments.iter().map(|c| (c.by.as_deref(), c.author)).collect();
    assert_eq!(by, [(Some("ana"), Author::Human), (None, Author::Human), (Some("Bo"), Author::Agent)]);
    for bad in ["", "ana bo", "a(b"] {
        assert_eq!(error(f.brain.add_comment_as(1, "x", bad)), ApiError::BadName(bad.into()));
    }
    assert_eq!(f.reloaded()[0].comments.len(), 3, "nothing written");
    assert_eq!(error(f.brain.add_comment_as(1, " ", "ana")), ApiError::Empty("comment"));
    assert_eq!(f.brain.all_names(), ["ana", "Bo"]);
    f.brain.assign(1, &["ANA".into(), "al".into()]).unwrap();
    assert_eq!(f.brain.all_names(), ["al", "ANA", "Bo"], "each once, sorted whatever the case");
}

/// A brain whose entries carry `Ana` (any case) as an assignee, a comment's author and in the activity, and `Bo` the
/// same: the people a rename must tell apart.
fn people_fixture() -> Fixture {
    let mut f = Fixture::with_titles(&["one", "two", "three"]);
    f.brain.assign(1, &words(&["Ana", "Bo"])).unwrap();
    f.brain.unassign(1, &words(&["Bo"])).unwrap();
    f.brain.add_comment_as(1, "hers", "ANA").unwrap();
    f.brain.add_comment_as(1, "his", "Bo").unwrap();
    f.brain.add_comment(1, "plain").unwrap();
    f.brain.add_comment_as(2, "again", "ana").unwrap();
    f.brain.assign(3, &words(&["Bo"])).unwrap();
    f
}

#[test]
fn renaming_a_person_rewrites_assignees_authors_and_activity_whatever_the_olds_case() {
    let mut f = people_fixture();
    // Ana taken off later (another second, so it isn't folded into the first), and Bo put on.
    let at = f.brain.tasks.iter().position(|t| t.id == 1).unwrap();
    let later = f.brain.tasks[at].created + SignedDuration::from_secs(60);
    f.brain.tasks[at].log(later, Author::Human, Changed::Assigned { added: words(&["Bo"]), removed: words(&["ANA"]) });
    f.brain.store.save(&mut f.brain.tasks[at]).unwrap();
    let before = f.reloaded();
    assert_eq!(f.brain.rename_person("aNa", "Anna").unwrap(), 2, "the entries that named her");
    let after = f.reloaded();
    assert_eq!(after[0].assigned, ["Anna"]);
    let authors: Vec<_> = after[0].comments.iter().map(|c| c.by.as_deref()).collect();
    assert_eq!(authors, [Some("Anna"), Some("Bo"), None], "only hers, as comments");
    assert_eq!(after[1].comments[0].by.as_deref(), Some("Anna"));
    let logged: Vec<_> = changes(&after[0]).into_iter().map(|(_, change)| change).collect();
    let assigned =
        |added: &[&str], removed: &[&str]| Changed::Assigned { added: words(added), removed: words(removed) };
    assert!(logged.contains(&assigned(&["Anna"], &[])), "{logged:?}");
    assert!(logged.contains(&assigned(&["Bo"], &["Anna"])), "taken off, others as they were: {logged:?}");
    // Everything else is as it was: the third entry untouched, no comment marked edited, nothing else changed.
    assert_eq!(format!("{:?}", after[2]), format!("{:?}", before[2]));
    for (b, a) in before[0].comments.iter().zip(&after[0].comments) {
        assert_eq!((b.body.as_str(), b.created, b.edited, b.author), (a.body.as_str(), a.created, a.edited, a.author));
        assert_eq!(a.edited, None);
    }
    assert_eq!((after[0].title.as_str(), after[0].created), (before[0].title.as_str(), before[0].created));
    assert_eq!(f.brain.all_names(), ["Anna", "Bo"]);
    assert_eq!(f.brain.tasks[at].assigned, ["Anna"], "the brain in memory too");
}

#[test]
fn a_rename_leaves_a_backup_of_the_brain_first_and_nothing_when_nobody_is_named() {
    let mut f = people_fixture();
    let backups = crate::store::cache_dir_of(f.dir.path(), "backups").unwrap();
    assert_eq!(f.brain.rename_person("zed", "Zee").unwrap(), 0);
    assert!(!backups.exists(), "nothing to change, nothing backed up");
    f.brain.rename_person("ana", "Anna").unwrap();
    let kept: Vec<_> =
        std::fs::read_dir(&backups).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].ends_with("-rename-person"), "{kept:?}");
    let backed_up = std::fs::read_dir(backups.join(&kept[0])).unwrap().map(|e| e.unwrap().path());
    let texts: Vec<String> = backed_up.filter_map(|path| std::fs::read_to_string(path).ok()).collect();
    assert!(texts.iter().any(|text| text.contains("ANA")), "the entries as they were");
    assert!(texts.iter().all(|text| !text.contains("Anna")), "before the rename");
}

#[test]
fn a_rename_to_a_bad_name_is_refused_and_writes_nothing() {
    let mut f = people_fixture();
    let before = f.reloaded();
    for bad in ["", "ana bo", "a(b"] {
        assert_eq!(error(f.brain.rename_person("ana", bad)), ApiError::BadName(bad.into()));
    }
    assert_eq!(format!("{:?}", f.reloaded()), format!("{before:?}"), "nothing written");
    // The same person in another case only changes the spelling.
    assert_eq!(f.brain.rename_person("ana", "ANA").unwrap(), 2);
    assert_eq!(f.reloaded()[0].assigned, ["ANA"]);
    assert_eq!(f.brain.rename_person("ana", "ANA").unwrap(), 0, "already spelled so");
}

#[test]
fn a_rename_leaves_whether_the_new_name_is_free_to_the_caller() {
    // The users' list says who exists (`users::check_rename`); a name only entries carry, of a user deleted, is free.
    let mut f = people_fixture();
    assert!(f.brain.all_names().iter().any(|n| n.eq_ignore_ascii_case("bo")));
    assert_eq!(f.brain.rename_person("ana", "bo").unwrap(), 2);
    assert_eq!(f.reloaded()[0].assigned, ["bo"]);
}

#[test]
fn a_rename_runs_in_each_brain_of_a_project_alike() {
    let (mut a, mut b) = (people_fixture(), Fixture::with_titles(&["other"]));
    b.brain.add_comment_as(1, "from the second repository", "ana").unwrap();
    b.brain.assign(1, &words(&["ANA"])).unwrap();
    for brain in [&mut a.brain, &mut b.brain] {
        brain.rename_person("Ana", "Anna").unwrap();
    }
    let second = &b.reloaded()[0];
    assert_eq!(second.assigned, ["Anna"]);
    assert_eq!(second.comments[0].by.as_deref(), Some("Anna"));
    assert!(changes(second).iter().all(|(_, c)| !c.said().contains("ANA")), "{:?}", changes(second));
    assert_eq!(a.brain.all_names(), ["Anna", "Bo"]);
}

#[test]
fn an_entry_only_the_activity_names_is_rewritten_too() {
    let mut f = Fixture::with_titles(&["one", "two"]);
    // Ana was taken off the first entry and has no comment: only its activity says she was there.
    f.brain.assign(1, &words(&["Ana"])).unwrap();
    f.brain.unassign(1, &words(&["Ana"])).unwrap();
    let at = f.brain.tasks.iter().position(|t| t.id == 1).unwrap();
    let later = f.brain.tasks[at].created + SignedDuration::from_secs(60);
    f.brain.tasks[at].log(later, Author::Human, Changed::Assigned { added: words(&[]), removed: words(&["ANA"]) });
    f.brain.store.save(&mut f.brain.tasks[at]).unwrap();
    let task = &f.brain.tasks[at];
    assert!(task.assigned.is_empty() && task.comments.is_empty());
    assert!(task.names_person("ana", "Anna"), "the activity names her");
    assert!(!task.names_person("ana", "ANA"), "already spelled so");
    assert!(!task.names_person("bo", "Bob"), "someone else");
    assert_eq!(f.brain.rename_person("ana", "Anna").unwrap(), 1);
    let logged: Vec<_> = changes(&f.reloaded()[0]).into_iter().map(|(_, c)| c).collect();
    assert_eq!(logged, [Changed::Assigned { added: words(&[]), removed: words(&["Anna"]) }]);
}

/// A brain of project `shop` that knows its central brain, as `kb` opens it.
fn shop_brain() -> (Brain, TempDir, TempDir) {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dir = code.path().join("api/.brain");
    let store = Store::at(&dir).unwrap();
    for id in 1..=2 {
        store.save(&mut Task::new(id, format!("task {id}"), now())).unwrap();
    }
    crate::projects::register(central.path(), "shop", &dir).unwrap();
    let card = crate::projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() };
    crate::projects::write_repo_card(&dir, &card).unwrap();
    (Brain::open_in(Store::at(&dir).unwrap(), central.path()).unwrap(), central, code)
}

#[test]
fn whoever_comments_as_or_is_assigned_becomes_a_user_of_the_project() {
    let (mut brain, central, _code) = shop_brain();
    let users = || crate::users::list(central.path(), "shop");
    assert_eq!(users(), Vec::<String>::new());
    brain.add_comment_as(1, "relayed", "Ana").unwrap();
    assert_eq!(users(), ["Ana"], "--as");
    brain.add_comment_as(1, "again", "ANA").unwrap();
    brain.assign(2, &words(&["bo", "ana"])).unwrap();
    assert_eq!(users(), ["Ana", "bo"], "assign, once each");
    brain.set_assigned(2, &words(&["Cy"])).unwrap();
    assert_eq!(users(), ["Ana", "bo", "Cy"], "the app's form");
    let new = NewEntry { title: "from the form".into(), assigned: words(&["Dee"]), ..NewEntry::default() };
    brain.add(new).unwrap();
    assert_eq!(users(), ["Ana", "bo", "Cy", "Dee"], "add --assign");
    // Taking someone off, or a plain comment, makes nobody.
    brain.unassign(2, &words(&["Cy"])).unwrap();
    brain.add_comment(1, "plain").unwrap();
    assert_eq!(users().len(), 4);
}

#[test]
fn a_comment_or_assignment_that_fails_makes_no_user() {
    let (mut brain, central, _code) = shop_brain();
    assert!(brain.add_comment_as(9, "nowhere", "Ana").is_err(), "no such entry");
    assert!(brain.add_comment_as(1, "bad", "a b").is_err());
    assert!(brain.assign(9, &words(&["Ana"])).is_err());
    assert!(brain.set_assigned(9, &words(&["Ana"])).is_err());
    assert!(!crate::users::exists(central.path(), "shop"), "no list at all");
}

#[test]
fn a_deleted_user_is_made_again_by_acting() {
    let (mut brain, central, _code) = shop_brain();
    brain.assign(1, &words(&["Ana"])).unwrap();
    crate::users::delete(central.path(), "shop", "Ana").unwrap();
    brain.add_comment_as(1, "i'm back", "ana").unwrap();
    assert_eq!(crate::users::list(central.path(), "shop"), ["ana"]);
}

#[test]
fn a_brain_that_knows_no_project_makes_no_users() {
    let mut f = Fixture::with_titles(&["one"]);
    f.brain.assign(1, &words(&["Ana"])).unwrap();
    f.brain.add_comment_as(1, "x", "Bo").unwrap();
    // Opened in a central brain that doesn't know its folder either.
    let central = tempfile::tempdir().unwrap();
    let mut brain = Brain::open_in(Store::at(f.dir.path()).unwrap(), central.path()).unwrap();
    brain.assign(1, &words(&["Cy"])).unwrap();
    assert!(!central.path().join("projects").exists());
}

#[test]
fn the_central_brain_has_users_too() {
    let central = tempfile::tempdir().unwrap();
    Store::at(central.path()).unwrap().save(&mut Task::new(1, "passport".into(), now())).unwrap();
    let mut brain = Brain::open_in(Store::at(central.path()).unwrap(), central.path()).unwrap();
    brain.assign(1, &words(&["Ana"])).unwrap();
    assert_eq!(crate::users::list(central.path(), crate::projects::CENTRAL), ["Ana"]);
}
