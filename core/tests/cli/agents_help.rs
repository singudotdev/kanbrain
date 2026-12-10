use super::*;

#[test]
fn without_a_topic_it_lists_them_all_with_what_each_is_for() {
    let listed = help(None).unwrap();
    assert!(listed.starts_with("kb help agents TOPIC, one of:\n"), "{listed}");
    for topic in &TOPICS {
        let line = listed.lines().find(|l| l.trim_start().starts_with(topic.name)).expect("a line each");
        assert!(line.ends_with(topic.about), "{line}");
    }
    assert_eq!(listed.lines().count(), TOPICS.len() + 1);
}

#[test]
fn the_topics_are_the_ones_the_section_and_context_name() {
    let names = names();
    assert_eq!(
        names,
        [
            "workflow",
            "subagents",
            "notes",
            "decisions",
            "tags",
            "documentation",
            "project",
            "waiting",
            "dependencies",
            "archive",
            "attachments",
            "people"
        ]
    );
    // Each is listed in the section, which says where the rest is, and none twice.
    let section = crate::cli::init::section_text(crate::cli::hook::Agent::Claude, false);
    for name in &names {
        assert!(section.contains(name), "the section lists {name}");
    }
}

#[test]
fn a_topic_prints_its_text_and_a_line_break() {
    for topic in &TOPICS {
        assert_eq!(help(Some(topic.name)).unwrap(), format!("{}\n", topic.text));
    }
}

#[test]
fn an_unknown_topic_is_an_error_that_lists_the_topics() {
    let error = help(Some("cooking")).unwrap_err().to_string();
    assert!(error.starts_with("unknown topic `cooking`\n\n"), "{error}");
    assert!(error.ends_with(&topics()), "{error}");
}

#[test]
fn every_topic_has_a_name_text_and_purpose_on_one_line() {
    for topic in &TOPICS {
        assert!(!topic.name.is_empty() && !topic.name.contains(' '), "{}", topic.name);
        assert!(!topic.about.is_empty() && !topic.about.contains('\n'), "{}", topic.name);
        assert!(topic.text.len() > 100, "{} has its rules", topic.name);
        assert!(topic.name.len() <= 13, "{} fits the listing's column", topic.name);
    }
}

#[test]
fn the_rules_moved_out_of_the_section_are_in_their_topics() {
    for (name, needles) in [
        (
            "subagents",
            &["`add --start`", "lookups and research get no task", "what they change counts under your task"][..],
        ),
        ("notes", &["`add --note --link ID --body - TITLE`", "`review ID`", "`retire ID WHY`"]),
        ("decisions", &["`add --decision --link ID --body - TITLE`", "`propose ID --body - TITLE`", "--since 30d"]),
        ("tags", &["`--tag TAG`", "`tag ID +TAG|-TAG`", "`tag OLD NEW`", "only when asked"]),
        ("documentation", &["markdown link", "`kb docs-links on`"]),
        ("project", &["`project describe -`", "`project notes -`", "--project NAME"]),
        ("waiting", &["`kb wait ID`", "`await ID URL`"]),
        ("dependencies", &["`block ID BY…`", "`unblock ID BY…`"]),
        ("archive", &["`list --archived`", "`archive --after AGE|off`"]),
        (
            "people",
            &[
                "`assign ID NAME…`",
                "`comment ID --as NAME TEXT`",
                "`kb user add NAME`",
                "`--project NAME`",
                "Never run `kb user delete NAME`",
                "`kb profile NAME`",
            ],
        ),
    ] {
        for needle in needles {
            assert!(text_of(name).contains(needle), "{name} has {needle}");
        }
    }
}

#[test]
fn the_waiting_topic_is_generic_and_decisions_say_proposed_is_not_in_force() {
    let waiting = text_of("waiting");
    assert!(waiting.contains("something outside the board") && !waiting.contains("#ci"), "{waiting}");
    for text in [&waiting, &text_of("subagents")] {
        assert!(!text.contains("pull request") && !text.contains("CI "), "{text}");
    }
    assert!(text_of("decisions").contains("A proposed decision isn't in force until then."));
}
