use super::*;

#[test]
fn archive_after_round_trips_and_unknown_lines_survive() {
    let text = "archive-after: 30d\nnewer: thing\n";
    let settings = Settings::parse(text);
    assert_eq!(settings.archive_after, Some(SignedDuration::from_hours(30 * 24)));
    assert_eq!(settings.to_text(), text);
    assert_eq!(Settings::parse(&settings.to_text()), settings);
}

#[test]
fn nothing_set_is_an_empty_file() {
    assert_eq!(Settings::default().to_text(), "");
    assert_eq!(Settings::parse("\n  \n"), Settings::default());
}

#[test]
fn an_unreadable_value_is_kept_not_used() {
    for bad in ["archive-after: soon", "archive-after: 0d", "archive-after: 3m", "archive-after:"] {
        let settings = Settings::parse(bad);
        assert_eq!(settings.archive_after, None, "{bad}");
        assert_eq!(settings.to_text(), format!("{bad}\n"), "{bad}");
    }
}

#[test]
fn ages_are_written_in_their_largest_whole_unit() {
    let written = |value: &str| Settings::parse(&format!("archive-after: {value}")).to_text();
    assert_eq!(written("30d"), "archive-after: 30d\n");
    assert_eq!(written("14d"), "archive-after: 2w\n");
    assert_eq!(written("36h"), "archive-after: 36h\n");
    assert_eq!(written("24h"), "archive-after: 1d\n");
    assert_eq!(written(" 2w "), "archive-after: 2w\n");
}

#[test]
fn key_spacing_is_free() {
    assert_eq!(Settings::parse("archive-after : 5d").archive_after, Some(SignedDuration::from_hours(120)));
}

#[test]
fn docs_links_is_on_or_off_and_anything_else_is_kept() {
    assert!(!Settings::default().docs_links, "off unless set");
    assert!(Settings::parse("docs-links: on").docs_links);
    assert!(Settings::parse(" docs-links : on ").docs_links);
    assert!(!Settings::parse("docs-links: off").docs_links);
    for bad in ["docs-links: yes", "docs-links:", "docs-links", "docs-links on", "docs-links: On"] {
        let settings = Settings::parse(bad);
        assert!(!settings.docs_links, "{bad}");
        assert_eq!(settings.to_text(), format!("{bad}\n"), "{bad}");
    }
}

#[test]
fn docs_links_is_written_beside_the_other_settings() {
    let settings = Settings::parse("archive-after: 30d\ndocs-links: on\nnewer: thing\n");
    assert!(settings.docs_links);
    assert_eq!(settings.archive_after, Some(SignedDuration::from_hours(30 * 24)));
    assert_eq!(settings.to_text(), "archive-after: 30d\ndocs-links: on\nnewer: thing\n");
    assert_eq!(Settings::parse("docs-links: on").to_text(), "docs-links: on\n");
    assert_eq!(Settings::parse("docs-links: off").to_text(), "", "off is the default: nothing to keep");
    assert_eq!(Settings::parse("other: docs-links: on").to_text(), "other: docs-links: on\n");
}

#[test]
fn import_limit_round_trips_in_its_largest_whole_unit_and_a_bad_value_is_kept() {
    let written = |value: &str| Settings::parse(&format!("import-limit: {value}")).to_text();
    assert_eq!(written("50MB"), "import-limit: 50MB\n");
    assert_eq!(written("1024kb"), "import-limit: 1MB\n");
    assert_eq!(written("2 GB"), "import-limit: 2GB\n");
    assert_eq!(written("2kb"), "import-limit: 2KB\n");
    assert_eq!(written("1536"), "import-limit: 1536B\n");
    assert_eq!(written("1500"), "import-limit: 1500B\n");
    assert_eq!(Settings::parse("import-limit: 50MB").import_limit, Some(50 * 1024 * 1024));
    for bad in ["import-limit: big", "import-limit: 0MB", "import-limit: 5TB", "import-limit:"] {
        let settings = Settings::parse(bad);
        assert_eq!(settings.import_limit, None, "{bad}");
        assert_eq!(settings.to_text(), format!("{bad}\n"), "{bad}");
    }
}
