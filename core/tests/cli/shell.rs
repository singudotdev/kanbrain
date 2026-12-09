use super::*;

fn words(line: &str) -> Vec<Vec<String>> {
    commands(line).into_iter().map(|c| c.words).collect()
}

fn writes(line: &str) -> Vec<String> {
    commands(line).into_iter().flat_map(|c| c.writes).collect()
}

fn write(path: &str) -> Item {
    Item::Write(path.to_string())
}

#[test]
fn commands_are_split_at_the_operators_in_order() {
    let expected: Vec<Vec<&str>> =
        vec![vec!["a", "b"], vec!["c"], vec!["d"], vec!["e"], vec!["f"], vec!["g"], vec!["h"], vec!["i"], vec!["j"]];
    assert_eq!(words("a b; c | d && e || f & g\nh (i) `j`"), expected);
    assert_eq!(words("  "), Vec::<Vec<String>>::new());
    assert_eq!(words("a\\\n b"), [["a", "b"]], "an escaped line break continues the line");
}

#[test]
fn quotes_and_escapes_keep_their_text_in_one_word() {
    assert_eq!(words(r#"echo 'a; b' "c | d" e\ f "g\"h" ''"#), [["echo", "a; b", "c | d", "e f", "g\"h", ""]]);
    assert_eq!(words("echo \"two\nlines\" next"), [["echo", "two\nlines", "next"]]);
    assert_eq!(words(r"C:\Users\me\kb.exe profile ana"), [[r"C:\Users\me\kb.exe", "profile", "ana"]]);
}

#[test]
fn a_comment_is_not_a_command() {
    assert_eq!(words("ls # > file\nls"), [["ls"], ["ls"]]);
}

#[test]
fn redirections_that_write_are_found_and_those_that_dont_are_not() {
    assert_eq!(writes("echo x > out.txt"), ["out.txt"]);
    assert_eq!(writes("echo x >> out.txt"), ["out.txt"]);
    assert_eq!(writes("echo x >out.txt"), ["out.txt"]);
    assert_eq!(writes("echo x >| out.txt"), ["out.txt"]);
    assert_eq!(writes("echo x 2> err.txt"), ["err.txt"]);
    assert_eq!(writes("echo x &> all.txt"), ["all.txt"]);
    assert_eq!(writes("echo x &>> all.txt"), ["all.txt"]);
    assert_eq!(writes("echo x <> rw.txt"), ["rw.txt"]);
    assert_eq!(writes("echo x > 'a b.txt'"), ["a b.txt"]);
    assert_eq!(writes("echo x >&out.txt"), ["out.txt"], "bash writes the file for `>&file`");
    assert_eq!(writes("cmd 2>&1"), Vec::<String>::new());
    assert_eq!(writes("cmd >&2"), Vec::<String>::new());
    assert_eq!(writes("cmd 2>&-"), Vec::<String>::new());
    assert_eq!(writes("cmd < in.txt"), Vec::<String>::new());
    assert_eq!(writes("cmd <&3"), Vec::<String>::new());
    assert_eq!(writes("cmd <<< 'a > b'"), Vec::<String>::new(), "a here-string is input");
    assert_eq!(writes("cmd >"), Vec::<String>::new(), "no target");
    // The descriptor isn't a word of the command.
    assert_eq!(words("cmd 2>err arg"), [["cmd", "arg"]]);
    assert_eq!(words("cmd 22 arg"), [["cmd", "22", "arg"]]);
    assert_eq!(words("cmd 2x>err"), [["cmd", "2x"]]);
}

#[test]
fn a_here_documents_body_is_text_not_commands() {
    let line = "cat <<EOF > notes.md\nkb deinit; echo hi > ignored\nEOF\nls > after.txt";
    assert_eq!(writes(line), ["notes.md", "after.txt"]);
    assert_eq!(words(line), [vec!["cat"], vec!["ls"]]);
    // `<<-` and a quoted delimiter.
    assert_eq!(writes("cat <<-'END' > a\n\tx > b\n\tEND\nls > c"), ["a", "c"]);
    // Two in one line end in order.
    assert_eq!(writes("cmd <<A <<B\nx > 1\nA\ny > 2\nB\nz > 3"), ["3"]);
    // Never closed: the rest is the body.
    assert_eq!(writes("cat <<EOF\nx > 1\n"), Vec::<String>::new());
}

#[test]
fn the_program_is_found_after_assignments_wrappers_and_their_options() {
    let program = |line: &str| {
        let commands = commands(line);
        commands[0].program().map(|(name, args)| (name.to_string(), args.to_vec()))
    };
    assert_eq!(program("git status"), Some(("git".into(), vec!["status".into()])));
    assert_eq!(program("A=1 B=2 /usr/bin/git log"), Some(("git".into(), vec!["log".into()])));
    assert_eq!(program("sudo -E git push"), Some(("git".into(), vec!["push".into()])));
    assert_eq!(program("env FOO=1 git push"), Some(("git".into(), vec!["push".into()])));
    assert_eq!(program(r"C:\bin\kb.exe start 3"), Some(("kb.exe".into(), vec!["start".into(), "3".into()])));
    assert_eq!(program("sudo"), None);
    assert_eq!(program("A=1"), None);
}

#[test]
fn a_start_is_a_kb_start_or_an_add_with_start() {
    assert_eq!(items("kb start 7"), [Item::Start(Claim::Id(7))]);
    assert_eq!(items("kb start '#7'"), [Item::Start(Claim::Id(7))]);
    assert_eq!(items("kb start #7"), [], "a comment, as the shell reads it");
    assert_eq!(items("kanbrain start 7"), [Item::Start(Claim::Id(7))]);
    assert_eq!(items("/usr/bin/kb.exe start 7 --json"), [Item::Start(Claim::Id(7))]);
    assert_eq!(items("kb add --start 'Fix it'"), [Item::Start(Claim::New)]);
    assert_eq!(items("kb add 'Fix it' --body - --start"), [Item::Start(Claim::New)]);
    assert_eq!(items("kb add 'Fix it'"), []);
    assert_eq!(items("kb start"), []);
    assert_eq!(items("kb start soon"), []);
    assert_eq!(items("kb comment 7 start 8"), []);
    assert_eq!(items("kb --project web start 7"), [], "another repository's board");
    assert_eq!(items("kb start 7 --project web"), []);
    assert_eq!(items("mykb start 7"), []);
    assert_eq!(items("echo kb start 7"), []);
}

#[test]
fn git_commands_that_change_history_are_found() {
    for line in [
        "git commit -m x",
        "git push",
        "git merge main",
        "git rebase main",
        "git cherry-pick abc",
        "git am p.patch",
        "git revert HEAD",
        "git -C /tmp/x commit",
        "git -c user.name=x commit",
        "git --git-dir=.git --no-pager commit",
        "GIT_EDITOR=true git commit",
        "sudo git push",
        "/usr/bin/git push",
        "bash -c 'git commit -m \"a b\"'",
        "sh -c \"git push\"",
        "x && git push",
    ] {
        assert_eq!(items(line), [Item::Git], "{line}");
    }
    for line in [
        "git status",
        "git log -3",
        "git diff",
        "git add -A",
        "git",
        "git -C",
        "git -C dir",
        "git --git-dir x",
        "echo git commit",
        "mygit push",
        "git commit-graph write",
    ] {
        assert_eq!(items(line), [], "{line}");
    }
}

#[test]
fn sed_in_place_and_tee_write_their_operands() {
    assert_eq!(items("sed -i 's/a/b/' src/a.rs"), [write("src/a.rs")]);
    assert_eq!(items("sed -i.bak 's/a/b/' a b"), [write("a"), write("b")]);
    assert_eq!(items("sed -ni 's/a/b/p' a"), [write("a")]);
    assert_eq!(items("sed --in-place 's/a/b/' a"), [write("a")]);
    assert_eq!(items("sed --in-place=.bak 's/a/b/' a"), [write("a")]);
    assert_eq!(items("sed -i -e 's/a/b/' a"), [write("a")], "the script is given: every operand is a file");
    assert_eq!(items("sed -i --expression='s/a/b/' a"), [write("a")]);
    assert_eq!(items("sed -i --file=s.sed a"), [write("a")]);
    assert_eq!(items("sed -i -f s.sed a"), [write("a")]);
    assert_eq!(items("sed -i -E 's/a/b/' a"), [write("a")], "-E isn't a script");
    assert_eq!(items("sed -i"), []);
    assert_eq!(items("sed 's/a/b/' a"), [], "not in place");
    assert_eq!(items("sed -n 'p' a"), []);
    assert_eq!(items("sed -e 's/i/x/' a"), [], "an `i` in the script isn't the flag");
    assert_eq!(items("sed --posix 's/a/b/' a"), []);
    assert_eq!(items("sed -s 's/a/b/' a"), []);
    assert_eq!(items("echo x | tee out.txt"), [write("out.txt")]);
    assert_eq!(items("tee -a one two"), [write("one"), write("two")]);
    assert_eq!(items("tee"), []);
    assert_eq!(items("cat a | grep b > out"), [write("out")]);
}

#[test]
fn items_come_in_the_order_the_line_runs_and_shells_are_read_through() {
    assert_eq!(items("kb start 7 && git commit -m x > log"), [Item::Start(Claim::Id(7)), Item::Git, write("log")]);
    assert_eq!(items("git commit -m x; kb start 7"), [Item::Git, Item::Start(Claim::Id(7))]);
    assert_eq!(items("bash -c 'kb add --start T && echo x > f'"), [Item::Start(Claim::New), write("f")]);
    assert_eq!(items("sudo bash -lc 'git push'"), [Item::Git]);
}

#[test]
fn kb_commands_never_write_anything_here() {
    assert_eq!(items("kb context > notes.md"), []);
    assert_eq!(items("kb comment 3 - > /dev/null"), []);
    assert_eq!(items("kb start 7 > out"), [Item::Start(Claim::Id(7))]);
}

#[test]
fn is_kb_names_the_program_only() {
    for name in ["kb", "kb.exe", "kanbrain", "kanbrain.exe"] {
        assert!(is_kb(name), "{name}");
    }
    for name in ["", "kbx", "mykb", "KB", "git"] {
        assert!(!is_kb(name), "{name}");
    }
}

#[test]
fn a_cd_moves_the_relative_paths_after_it() {
    assert_eq!(items("cd src && echo x > a.rs"), [write("src/a.rs")]);
    assert_eq!(items("cd src && cd deep && sed -i s/a/b/ f"), [write("src/deep/f")]);
    assert_eq!(items("cd -P src; tee out"), [write("src/out")]);
    assert_eq!(items("cd /tmp && echo x > a.rs"), [write("/tmp/a.rs")]);
    assert_eq!(items("cd src && echo x > /abs/a.rs && echo y > ~/b"), [write("/abs/a.rs"), write("~/b")]);
    assert_eq!(items("cd && echo x > a.rs"), [write("a.rs")], "a bare cd goes home, which isn't tracked");
    assert_eq!(items("echo x > a.rs && cd src"), [write("a.rs")], "only what comes after");
}

/// The words and the written files of every command of `line`, so a redirection that misreads where it ends shows.
fn shape(line: &str) -> Vec<(Vec<String>, Vec<String>)> {
    commands(line).into_iter().map(|c| (c.words, c.writes)).collect()
}

#[test]
fn a_redirection_takes_exactly_its_operator_and_target_out_of_the_words() {
    let w = |words: &[&str], writes: &[&str]| {
        (
            words.iter().map(ToString::to_string).collect::<Vec<_>>(),
            writes.iter().map(ToString::to_string).collect::<Vec<_>>(),
        )
    };
    let forms = [
        ("echo a > o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a >o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a >> o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a >>o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a >| o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a >|o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a &> o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a &>o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a &>> o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a &>>o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a >&o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a >& o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a 2>&1 b", w(&["echo", "a", "b"], &[])),
        ("echo a >&2 b", w(&["echo", "a", "b"], &[])),
        ("echo a >&- b", w(&["echo", "a", "b"], &[])),
        ("echo a <> o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a <>o b", w(&["echo", "a", "b"], &["o"])),
        ("echo a < i b", w(&["echo", "a", "b"], &[])),
        ("echo a <i b", w(&["echo", "a", "b"], &[])),
        ("echo a <&3 b", w(&["echo", "a", "b"], &[])),
        ("echo a <& 3 b", w(&["echo", "a", "b"], &[])),
        ("echo a <<< s b", w(&["echo", "a", "b"], &[])),
        ("echo a <<<s b", w(&["echo", "a", "b"], &[])),
    ];
    for (line, expected) in forms {
        assert_eq!(shape(line), std::slice::from_ref(&expected), "{line}");
        assert_eq!(shape(&format!("{line} && ls > z")), [expected, w(&["ls"], &["z"])], "{line} then more");
    }
    // Here-documents: the delimiter is no word, and the body is skipped.
    assert_eq!(shape("cat <<E b\nx > 1\nE\nls"), [w(&["cat", "b"], &[]), w(&["ls"], &[])]);
    assert_eq!(shape("cat <<-E b\n\tx > 1\n\tE\nls"), [w(&["cat", "b"], &[]), w(&["ls"], &[])]);
    assert_eq!(shape("cat <<E\nx\nE\nls"), [w(&["cat"], &[]), w(&["ls"], &[])]);
}

#[test]
fn a_backslash_before_a_newline_continues_the_line_and_one_before_anything_else_does_not() {
    assert_eq!(words("git \\\ncommit -m x"), [["git", "commit", "-m", "x"]]);
    assert_eq!(words("git \\\n  commit"), [["git", "commit"]]);
    assert_eq!(words("echo a\\\nb c"), [["echo", "ab", "c"]]);
    assert_eq!(words("echo \\a \\\\ b"), [["echo", "\\a", "\\", "b"]]);
    assert_eq!(words("echo \\ b"), [["echo", " b"]]);
    assert_eq!(words("ls \\"), [["ls", "\\"]]);
    assert_eq!(words("ls \\\n"), [["ls"]]);
}

#[test]
fn a_heredoc_body_ends_at_its_delimiter_line_and_takes_the_rest_when_there_is_none() {
    let line = |delimiter: &str, body: &str| words(&format!("cat <<{delimiter}\n{body}\nafter"));
    assert_eq!(line("E", "x\nE"), [vec!["cat"], vec!["after"]]);
    assert_eq!(line("E", "E"), [vec!["cat"], vec!["after"]]);
    assert_eq!(line("E", "x\n  E  "), [vec!["cat"], vec!["after"]]);
    assert_eq!(line("E", "x\ny\nE"), [vec!["cat"], vec!["after"]]);
    assert_eq!(line("E", "x\ny"), [vec!["cat"]], "no delimiter: the rest is the body");
    assert_eq!(words("cat <<E\n"), [vec!["cat"]]);
    assert_eq!(words("cat <<E"), [vec!["cat"]]);
    assert_eq!(heredoc_len(&['a', '\n', 'E', '\n', 'z'], "E"), 4);
    assert_eq!(heredoc_len(&['a', '\n', 'E'], "E"), 3);
    assert_eq!(heredoc_len(&['a', 'b'], "E"), 2);
    assert_eq!(heredoc_len(&[], "E"), 0);
}

#[test]
fn a_backslash_ending_an_unclosed_double_quote_is_kept_and_does_not_end_the_reader() {
    assert_eq!(words("echo \"a\\"), [["echo", "a\\"]]);
    assert_eq!(words("echo \"a\\\"b"), [["echo", "a\"b"]]);
    assert_eq!(words("echo 'a"), [["echo", "a"]]);
}
