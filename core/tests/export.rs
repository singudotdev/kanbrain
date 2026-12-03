use super::*;
use crate::brain::ReportRow;
use crate::period::Period;
use jiff::civil::DateTime;

fn view(unit: Unit, group: Group, tag: Option<&str>) -> ReportView {
    let at = DateTime::strptime("%Y-%m-%d %H:%M", "2026-09-24 10:00").unwrap();
    ReportView { group, tag: tag.map(String::from), ..ReportView::new(Period::containing(unit, at)) }
}

#[test]
fn file_names() {
    assert_eq!(file_name(&view(Unit::Week, Group::Task, None)), "report-2026-W39.md");
    assert_eq!(file_name(&view(Unit::Day, Group::Tag, None)), "report-2026-09-24-by-tag.md");
    assert_eq!(file_name(&view(Unit::Month, Group::Task, Some("prod"))), "report-2026-09-prod.md");
}

#[test]
fn table_escapes_pipes_and_adds_a_tags_column() {
    let report = Report {
        total: SignedDuration::from_hours(1),
        rows: vec![ReportRow {
            label: "#1 a | b".into(),
            tags: vec!["prod".into()],
            total: SignedDuration::from_hours(1),
            cells: Vec::new(),
        }],
        columns: Vec::new(),
        column_totals: Vec::new(),
        timeline: Vec::new(),
    };
    let now = crate::model::now();
    let markdown = to_markdown(&report, &view(Unit::Day, Group::Task, None), now);
    assert!(markdown.contains("| task | tags | total |"));
    assert!(markdown.contains("| #1 a \\| b | prod | 1h 00m |"));
}

#[test]
fn a_days_timeline_lists_each_session_in_local_time_with_the_gaps_between() {
    use crate::brain::Slot;
    let at = |s: &str| crate::model::local_moment(DateTime::strptime("%Y-%m-%d %H:%M", s).unwrap()).unwrap();
    let slot = |start: &str, end: Option<&str>| Slot {
        start: at(start),
        end: end.map(at),
        id: 1,
        title: "a | b".into(),
        tags: vec!["prod".into(), "api".into()],
        project: None,
    };
    let report = Report {
        total: SignedDuration::from_mins(90),
        rows: vec![ReportRow {
            label: "#1 a | b".into(),
            tags: vec!["prod".into()],
            total: SignedDuration::from_mins(90),
            cells: Vec::new(),
        }],
        columns: Vec::new(),
        column_totals: Vec::new(),
        timeline: vec![slot("2026-09-24 09:00", Some("2026-09-24 10:00")), slot("2026-09-24 10:30", None)],
    };
    let markdown = to_markdown(&report, &view(Unit::Day, Group::Task, None), at("2026-09-24 11:00"));
    let timeline = markdown.split("\n## Timeline\n").nth(1).expect("a day's report has a timeline");
    let rows: Vec<_> = timeline.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(
        rows,
        [
            "| start | end | duration | task | tags |",
            "| --- | --- | ---: | --- | --- |",
            "| 09:00 | 10:00 | 1h 00m | #1 a \\| b | prod, api |",
            "|  |  | 30m | _untracked_ |  |",
            "| 10:30 | running | 30m | #1 a \\| b | prod, api |",
        ]
    );
}

#[test]
fn a_note_says_why_rows_may_add_up_to_more_than_the_total() {
    let row = |label: &str, minutes: i64| ReportRow {
        label: label.into(),
        tags: Vec::new(),
        total: SignedDuration::from_mins(minutes),
        cells: Vec::new(),
    };
    let report = |total: i64, rows: Vec<ReportRow>| Report {
        total: SignedDuration::from_mins(total),
        rows,
        columns: Vec::new(),
        column_totals: Vec::new(),
        timeline: Vec::new(),
    };
    let now = crate::model::now();
    // Two tasks in doing at once: 60 and 90 minutes over 100 by the clock.
    let overlapping = report(100, vec![row("#1 a", 60), row("#2 b", 90)]);
    let markdown = to_markdown(&overlapping, &view(Unit::Week, Group::Task, None), now);
    assert!(markdown.contains("\n_Tasks that ran at the same time each count their own time, so task rows can add up to more than the total, which counts that time once._\n"), "{markdown}");
    let one_after_the_other = report(150, vec![row("#1 a", 60), row("#2 b", 90)]);
    let markdown = to_markdown(&one_after_the_other, &view(Unit::Week, Group::Task, None), now);
    assert!(!markdown.contains("at the same time"), "{markdown}");
    assert_eq!(one_after_the_other.rows_note(Group::Task), None);
    assert_eq!(report(60, vec![row("#1 a", 60)]).rows_note(Group::Tag), None, "one tag row says nothing");
    let by_tag = report(100, vec![row("#a", 60), row("#b", 90)]);
    let markdown = to_markdown(&by_tag, &view(Unit::Week, Group::Tag, None), now);
    assert!(markdown.contains("\n_Tasks with several tags count under each, so tag rows can add up"), "{markdown}");
    assert!(by_tag.rows_note(Group::Task).is_some(), "its rows add up to more as well");
}
