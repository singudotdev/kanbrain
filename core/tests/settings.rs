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
