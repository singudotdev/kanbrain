use super::*;

#[test]
fn tags() {
    assert_eq!(parse_tags("#Prod, support  prod,,#meeting"), ["prod", "support", "meeting"]);
    assert_eq!(parse_tags(" , "), Vec::<String>::new());
}

#[test]
fn slugs() {
    assert_eq!(slugify("Fix: prod  login!!"), "fix-prod-login");
    assert_eq!(slugify("¿?"), "task");
    assert_eq!(slugify(&"a".repeat(100)).len(), MAX_SLUG_LEN);
}

#[test]
fn headings_are_demoted() {
    assert_eq!(sanitize_description("## a\n### b"), ("### a\n### b".into(), true));
    assert_eq!(sanitize_comment("## a\n### b\n#### c"), ("#### a\n#### b\n#### c".into(), true));
    assert_eq!(sanitize_comment("plain"), ("plain".into(), false));
}

#[test]
fn a_wait_is_named_after_its_page() {
    for (url, label) in [
        ("https://github.com/o/r/pull/12", "PR #12"),
        ("https://github.com/o/r/pull/12/?diff=split#files", "PR #12"),
        ("https://git.example.com/o/r/pulls/7", "PR #7"),
        ("https://bitbucket.org/o/r/pull-requests/3", "PR #3"),
        ("https://gitlab.com/o/r/-/merge_requests/5", "MR !5"),
        ("https://github.com/o/r/issues/9", "issue #9"),
        ("https://github.com/o/r/pull/new", "https://github.com/o/r/pull/new"),
        ("https://github.com/o/r/pull/", "https://github.com/o/r/pull/"),
        ("https://github.com/o/r/tree/12", "https://github.com/o/r/tree/12"),
        ("https://ci.example.com/run/12", "https://ci.example.com/run/12"),
        ("12", "12"),
    ] {
        assert_eq!(wait_label(url), label, "{url}");
    }
    assert_eq!(wait_link("https://github.com/o/r/pull/12"), "[PR #12](https://github.com/o/r/pull/12)");
}

#[test]
fn a_wait_needs_a_plain_http_url() {
    for url in ["https://github.com/o/r/pull/12", "http://forge.local/pr/1"] {
        assert!(check_wait_url(url).is_ok(), "{url}");
    }
    let bad = [
        "",
        "https://",
        "http://",
        "ftp://x/y",
        "github.com/o/r/pull/1",
        "https://a b",
        "https://a/(b)",
        "https://a/b)",
    ];
    for url in bad {
        assert!(check_wait_url(url).is_err(), "{url}");
    }
}

#[test]
fn names_keep_their_case_and_leave_out_a_repeat_in_any_case() {
    assert_eq!(parse_names("Ana, @bo  ana,,(carl) @@d"), ["Ana", "bo", "carl", "@d"]);
    assert_eq!(parse_names(" , @ "), Vec::<String>::new());
    assert_eq!(one_name("@Ana"), Some("Ana".into()));
    assert_eq!(one_name("ana bo"), None, "several");
    assert_eq!(one_name("a(b"), None, "a parenthesis splits it");
    assert_eq!(one_name(" "), None, "none");
    assert!(same_name("Ana", "aNA") && !same_name("Ana", "Anb"));
}
