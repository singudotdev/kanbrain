use super::*;
use crate::projects;
use jiff::SignedDuration;

fn respond(event: HookEvent, input: &str, central: &Path, here: &Path) -> Option<String> {
    respond_to(Agent::Claude, event, input, central, here)
}

/// What the hook says for `input`, run in a folder outside any project.
fn hook(event: HookEvent, input: &str, central: &Path) -> Option<String> {
    let outside = tempfile::tempdir().unwrap();
    respond(event, input, central, outside.path())
}

/// A central brain and a repository folder registered as project `shop`, with its card as `init` makes
/// it; the folders live as long as the returned ones.
fn project() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dir = code.path().join("api/.brain");
    std::fs::create_dir_all(&dir).unwrap();
    projects::register(central.path(), "shop", &dir).unwrap();
    projects::write_repo_card(&dir, &projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() })
        .unwrap();
    projects::ensure_description(central.path(), "shop").unwrap();
    let root = code.path().join("api");
    (central, code, root)
}

/// The hook's input as Claude Code sends it, from `cwd`.
fn input(cwd: &Path, stop_hook_active: bool) -> String {
    json!({ "hook_event_name": "Stop", "cwd": cwd, "stop_hook_active": stop_hook_active }).to_string()
}

#[test]
fn an_undescribed_project_is_asked_for_with_every_prompt_and_reminded_once_a_turn() {
    let (central, _code, root) = project();
    let prompt = hook(HookEvent::Prompt, &input(&root, false), central.path()).expect("it asks");
    assert!(
        prompt.contains("Before anything else in this turn") && prompt.contains("`kb project describe -`"),
        "{prompt}"
    );
    assert!(!prompt.contains("role"), "one repository has no role to describe: {prompt}");

    let stop: Value =
        serde_json::from_str(&hook(HookEvent::Stop, &input(&root, false), central.path()).unwrap()).unwrap();
    let reminder = stop["hookSpecificOutput"]["additionalContext"].as_str().expect("the turn goes on with it");
    assert_eq!(stop["hookSpecificOutput"]["hookEventName"], "Stop");
    assert!(reminder.contains("Before ending this turn") && reminder.contains("`kb project describe -`"), "{reminder}");
    assert_eq!(hook(HookEvent::Stop, &input(&root, true), central.path()), None, "but only once: no loop");
}

#[test]
fn a_described_project_costs_nothing_and_outside_one_too() {
    let (central, _code, root) = project();
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    assert_eq!(hook(HookEvent::Stop, &input(&root, false), central.path()), None);
    // Each prompt says where the board stands, and nothing of the description.
    let prompt = hook(HookEvent::Prompt, &input(&root, false), central.path()).unwrap();
    assert!(prompt.starts_with("kanbrain: no task in Doing") && !prompt.contains("described"), "{prompt}");
    let elsewhere = tempfile::tempdir().unwrap();
    assert_eq!(hook(HookEvent::Stop, &input(elsewhere.path(), false), central.path()), None, "not a project");
    let bad = respond(HookEvent::Stop, "not json", central.path(), elsewhere.path());
    assert_eq!(bad, None, "bad input falls back to the folder it runs in, and never breaks a session");
}

#[test]
fn with_several_repositories_this_ones_role_counts_too() {
    let (central, code, root) = project();
    let web = code.path().join("web/.brain");
    std::fs::create_dir_all(&web).unwrap();
    projects::register(central.path(), "shop", &web).unwrap();
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    let prompt = hook(HookEvent::Prompt, &input(&root, false), central.path()).expect("the role is missing");
    assert!(prompt.contains("`kb project notes -`") && !prompt.contains("describe -"), "{prompt}");
    projects::write_repo_card(
        &root.join(".brain"),
        &projects::RepoCard { project: "shop".into(), repo: None, notes: "The API.".into() },
    )
    .unwrap();
    let prompt = hook(HookEvent::Prompt, &input(&root, false), central.path()).unwrap();
    assert!(prompt.starts_with("kanbrain: no task in Doing") && !prompt.contains("role"), "{prompt}");
}

#[test]
fn a_task_an_agent_started_and_never_commented_on_is_reminded_once() {
    let (central, _code, root) = project();
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    let new = |title: &str| crate::brain::NewEntry { title: title.into(), start: true, ..Default::default() };
    let users = brain.add(new("The user's")).unwrap();
    assert_eq!(hook(HookEvent::Stop, &input(&root, false), central.path()), None, "not the agent's to report");

    brain.author = Author::Agent;
    let task = brain.add(new("Cache sessions")).unwrap();
    assert_ne!(users, task);
    let other = brain.add(new("Expire sessions")).unwrap();
    let stop = hook(HookEvent::Stop, &input(&root, false), central.path()).expect("a reminder");
    let out: Value = serde_json::from_str(&stop).unwrap();
    assert_eq!(out["decision"], "block", "a task left uncommented holds the turn: {out}");
    let stop = out["reason"].as_str().unwrap().to_string();
    assert!(stop.contains(&format!("`kb comment {task} \"")), "the exact command: {stop}");
    assert!(stop.contains(&format!("`kb comment {other} \"")), "each one a subagent runs: {stop}");
    // Another session's, as far as this one knows: never told to finish what it didn't start.
    assert!(stop.contains("If you started it") && stop.contains("if you didn't start it, leave it alone"), "{stop}");
    assert!(!stop.contains("since you started it"), "{stop}");
    // The user's comment says nothing of where the agent stands: still reminded.
    brain.author = Author::Human;
    brain.add_comment(task, "use Redis for it").unwrap();
    brain.author = Author::Agent;
    let stop = hook(HookEvent::Stop, &input(&root, false), central.path()).expect("a reminder");
    assert!(stop.contains(&format!("`kb comment {task} ")), "{stop}");
    brain.add_comment(other, "expiry set to a day").unwrap();
    assert_eq!(hook(HookEvent::Stop, &input(&root, true), central.path()), None, "once a turn");
    brain.add_comment(task, "sessions cached; next: expiry").unwrap();
    assert_eq!(hook(HookEvent::Stop, &input(&root, false), central.path()), None);
}

/// A task an agent started at `start`, with `comments` (who, how many seconds after the start) in that order.
fn running(comments: &[(Author, i64)]) -> Task {
    let start = crate::model::now();
    let mut task = Task::new(1, "Cache sessions".into(), start - SignedDuration::from_hours(1));
    task.set_status(Status::Doing, start, Author::Agent);
    task.start_session(start);
    for &(author, after) in comments {
        let created = start + SignedDuration::from_secs(after);
        task.comments.push(crate::model::Comment::new(created, "…".into(), author));
    }
    task
}

#[test]
fn what_counts_as_since_the_agent_started_goes_by_the_second_it_did() {
    // Times are to the second: a comment the same second as the start comes after it.
    assert!(!uncommented(&running(&[(Author::Agent, 0)])), "commented as it started");
    assert!(uncommented(&running(&[(Author::Agent, -300)])), "only from a run before");
    assert!(uncommented(&running(&[(Author::Agent, -300), (Author::Human, 5)])), "the user's isn't the agent's");
    assert!(unanswered(&running(&[(Author::Human, 0)])));
    assert!(!unanswered(&running(&[(Author::Human, -300)])), "read when it started");
    // By their order, not their times: the agent answered the user's comment the same second.
    assert!(!unanswered(&running(&[(Author::Human, 5), (Author::Agent, 5)])));
    assert!(unanswered(&running(&[(Author::Agent, 5), (Author::Human, 5)])));
    assert!(unanswered(&running(&[(Author::Agent, 5), (Author::Human, 5), (Author::Human, 9)])));
}

/// What `kb hook tool` says before an agent's tool call from `cwd`.
fn tool(cwd: &Path, central: &Path) -> Option<String> {
    let input = json!({ "hook_event_name": "PreToolUse", "cwd": cwd, "tool_name": "Bash" }).to_string();
    hook(HookEvent::Tool, &input, central)
}

#[test]
fn the_users_comment_on_an_agents_task_reaches_it_before_its_next_tool_call_until_it_answers() {
    let (central, _code, root) = project();
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    let new = |title: &str| crate::brain::NewEntry { title: title.into(), start: true, ..Default::default() };
    brain.author = Author::Agent;
    let task = brain.add(new("Cache sessions")).unwrap();
    brain.add_comment(task, "on it").unwrap();
    assert_eq!(tool(&root, central.path()), None, "nothing new: costs nothing");

    brain.author = Author::Human;
    brain.add_comment(task, "use Redis for it").unwrap();
    let said = tool(&root, central.path()).expect("told");
    let said: Value = serde_json::from_str(&said).unwrap();
    let output = &said["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], "PreToolUse");
    assert!(output.get("permissionDecision").is_none(), "it never blocks the tool: {said}");
    let context = output["additionalContext"].as_str().unwrap();
    assert!(context.contains(&format!("#{task} Cache sessions")), "{context}");
    assert!(context.contains(&format!("`kb show {task}`")) && context.contains(&format!("`kb comment {task}`")));
    assert!(!context.contains("  "), "one line, as the agent reads it: {context}");
    assert!(tool(&root, central.path()).is_some(), "again with every call, until it answers");

    // The agent's comment after it answers it.
    brain.author = Author::Agent;
    brain.add_comment(task, "switching to Redis").unwrap();
    assert_eq!(tool(&root, central.path()), None);

    // What the user wrote before the agent started it, it read when it did; a task the user runs isn't the agent's.
    brain.author = Author::Human;
    let before = brain.add(crate::brain::NewEntry { title: "Expire sessions".into(), ..Default::default() }).unwrap();
    brain.add_comment(before, "a day is enough").unwrap();
    // Written a while before, as it would be: times are to the second.
    let mut earlier = brain.task(before).unwrap().clone();
    earlier.comments[0].created -= SignedDuration::from_mins(5);
    brain.store.save(&mut earlier).unwrap();
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    brain.author = Author::Human;
    let users = brain.add(new("The user's")).unwrap();
    brain.add_comment(users, "note to self").unwrap();
    brain.author = Author::Agent;
    brain.set_status(before, Status::Doing).unwrap();
    assert_eq!(tool(&root, central.path()), None);
    // Nor once the agent stopped working on it.
    brain.author = Author::Human;
    brain.add_comment(before, "and log it").unwrap();
    assert!(tool(&root, central.path()).is_some());
    brain.author = Author::Agent;
    brain.set_status(before, Status::Parked).unwrap();
    assert_eq!(tool(&root, central.path()), None);
    // Outside a project, nothing.
    assert_eq!(hook(HookEvent::Tool, "{}", central.path()), None);
}

/// What `kb hook edit` says when an agent's Edit, run from `cwd`, is about to write `file`.
fn edit(cwd: &Path, file: &Path, central: &Path) -> Option<String> {
    let input = json!({
        "hook_event_name": "PreToolUse",
        "cwd": cwd,
        "tool_name": "Edit",
        "tool_input": { "file_path": file },
    });
    hook(HookEvent::Edit, &input.to_string(), central)
}

#[test]
fn an_agent_writing_a_brains_files_is_sent_to_kb() {
    let (central, _code, root) = project();
    add_task(&root, "Work", true);
    let refused = edit(&root, &root.join(".brain/0001-fix-login.md"), central.path()).expect("refused");
    let out: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(out["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
    let why = out["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap();
    assert!(why.contains("`kb --help`") && why.contains("tell the user"), "{why}");
    assert!(
        edit(&root, ".brain/0002-new.md".as_ref(), central.path()).is_some(),
        "a new one, from the session's folder"
    );
    for owned in
        ["projects/shop.md", "0001-plan.md", "tags.md", "projects.md", "last-id", "format", "settings", "reports/x.md"]
    {
        assert!(edit(&root, &central.path().join(owned), central.path()).is_some(), "the central brain's {owned}");
    }

    assert_eq!(edit(&root, &root.join("src/main.rs"), central.path()), None, "the code is the agent's to edit");
    assert_eq!(edit(&root, &root.join("CLAUDE.md"), central.path()), None, "and the section's file");
    assert_eq!(edit(&root, &root.join("docs/.brainstorm.md"), central.path()), None, "only a folder named .brain");
    // `..` is resolved as Claude Code resolves it, before anything is looked up.
    assert_eq!(edit(&root, &root.join(".brain/../src/main.rs"), central.path()), None, "out of .brain again");
    let back_in = central.path().join("nosuch/../0009-new.md");
    assert!(edit(&root, &back_in, central.path()).is_some(), "into the central brain through a folder not there");
    assert_eq!(hook(HookEvent::Edit, "not json", central.path()), None, "nothing to refuse without a path");
}

#[test]
fn the_central_brain_kept_in_a_notes_vault_leaves_the_vaults_own_files_to_the_agent() {
    let (central, _code, root) = project();
    add_task(&root, "Work", true);
    let vault = central.path();
    assert_eq!(edit(&root, &vault.join("daily/2026-10-15.md"), vault), None, "a note of the vault's");
    std::fs::write(vault.join("Inbox.md"), "# Inbox\n\n- buy milk\n").unwrap();
    assert_eq!(edit(&root, &vault.join("Inbox.md"), vault), None, "at its top too");
    assert_eq!(edit(&root, &vault.join("2026-10-15.md"), vault), None, "and a new one, dated");
    std::fs::write(vault.join("plan.md"), "# Plan\n\n- id: 3\n- type: task\n").unwrap();
    assert!(edit(&root, &vault.join("plan.md"), vault).is_some(), "but an entry renamed by hand is kanbrain's");
    std::fs::write(vault.join("hand.md"), "# Hand\n\n- id : 12\n").unwrap();
    let spaced = edit(&root, &vault.join("hand.md"), vault);
    assert!(spaced.is_some(), "as `Store::load_entries` reads one, spaced as it may be");
    std::fs::write(vault.join("users.md"), "# Users\n\n## Notes\n- id: user-123 migrated\n").unwrap();
    assert_eq!(edit(&root, &vault.join("users.md"), vault), None, "an `- id:` that isn't an entry's");
    std::fs::write(vault.join("latin1.md"), b"# Caf\xe9\n").unwrap();
    assert!(edit(&root, &vault.join("latin1.md"), vault).is_some(), "one it can't read, which `kb` says is broken");
    let code = vault.join("code/app");
    std::fs::create_dir_all(code.join(".brain")).unwrap();
    add_task(&code, "Work", true);
    assert_eq!(edit(&code, &code.join("src/main.rs"), vault), None, "a repository kept in it");
    assert!(edit(&code, &code.join(".brain/0001-plan.md"), vault).is_some(), "but not that repository's brain");
    assert_eq!(edit(&root, vault, vault), None, "nor the folder itself");
}

#[cfg(unix)]
#[test]
fn a_brain_reached_through_a_link_is_a_brain_still() {
    let (central, code, root) = project();
    let link = code.path().join("notes");
    std::os::unix::fs::symlink(root.join(".brain"), &link).unwrap();
    assert!(edit(&root, &link.join("0001-fix-login.md"), central.path()).is_some());
    let central_link = code.path().join("central");
    std::os::unix::fs::symlink(central.path(), &central_link).unwrap();
    assert!(edit(&root, &central_link.join("0001-plan.md"), central.path()).is_some());
    // And the central brain set through a link (`KANBRAIN_DIR`), written at its real path.
    let real = central.path().canonicalize().unwrap().join("0001-plan.md");
    assert!(edit(&root, &real, &central_link).is_some());
}

#[cfg(unix)]
#[test]
fn a_pipe_in_the_central_brain_is_not_read() {
    let (central, _code, root) = project();
    let pipe = central.path().join("pipe.md");
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    assert_eq!(edit(&root, &pipe, central.path()), None, "and the hook returns, though nothing writes to it");
}

/// What `kb hook EVENT --codex` says for `input`, run in a folder outside any project.
fn codex(event: HookEvent, input: &Value, central: &Path) -> Option<String> {
    let outside = tempfile::tempdir().unwrap();
    respond_to(Agent::Codex, event, &input.to_string(), central, outside.path())
}

#[test]
fn codex_is_reminded_at_the_end_of_its_turn_by_a_block_it_takes_once() {
    let (central, _code, root) = project();
    let stop = json!({ "hook_event_name": "Stop", "cwd": root, "stop_hook_active": false });
    let out: Value = serde_json::from_str(&codex(HookEvent::Stop, &stop, central.path()).unwrap()).unwrap();
    assert_eq!(out["decision"], "block", "Codex takes no context at Stop, only a block");
    let reason = out["reason"].as_str().unwrap();
    assert!(reason.contains("Before ending this turn") && reason.contains("`kb project describe -`"), "{reason}");
    assert!(out.get("hookSpecificOutput").is_none(), "{out}");
    let again = json!({ "hook_event_name": "Stop", "cwd": root, "stop_hook_active": true });
    assert_eq!(codex(HookEvent::Stop, &again, central.path()), None, "once: no loop");
    // The prompt's reminder is plain text, which Codex adds as context.
    let prompt = json!({ "hook_event_name": "UserPromptSubmit", "cwd": root, "prompt": "hi" });
    let said = codex(HookEvent::Prompt, &prompt, central.path()).unwrap();
    assert!(said.starts_with("kanbrain: this project isn't described"), "{said}");
}

#[test]
fn codex_patching_a_brains_file_is_sent_to_kb_and_other_files_are_its_own() {
    let (central, _code, root) = project();
    add_task(&root, "Work", true);
    let refused = |text: &str| {
        let input = json!({ "hook_event_name": "PreToolUse", "cwd": root, "tool_input": { "command": text } });
        codex(HookEvent::Edit, &input, central.path())
    };
    let out: Value =
        serde_json::from_str(&refused("*** Begin Patch\n*** Add File: .brain/0009-x.md\n+hi\n*** End Patch").unwrap())
            .unwrap();
    assert_eq!(out["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    assert_eq!(out["hookSpecificOutput"]["permissionDecision"], "deny");
    assert!(out["hookSpecificOutput"]["permissionDecisionReason"].as_str().unwrap().contains("`kb --help`"));
    // Any of the headers, and any file of the patch, not only the first.
    for text in [
        "*** Update File: .brain/0001-a.md\n@@\n-a\n+b",
        "*** Delete File: .brain/0001-a.md",
        "*** Update File: src/a.rs\n*** Move to: .brain/0001-a.md",
        "*** Update File: src/a.rs\n@@\n-a\n+b\n*** Add File: .brain/0002-b.md\n+x",
    ] {
        assert!(refused(text).is_some(), "{text}");
    }
    let outside = central.path().join("tags.md");
    assert!(refused(&format!("*** Add File: {}\n+x", outside.display())).is_some(), "an absolute path");
    assert_eq!(refused("*** Update File: src/main.rs\n@@\n-a\n+b"), None, "the code is the agent's");
    assert_eq!(refused("*** Update File: notes.md\n+*** Add File: .brain/x.md"), None, "only a header line");
    let none = json!({ "hook_event_name": "PreToolUse", "cwd": root, "tool_input": {} });
    assert_eq!(codex(HookEvent::Edit, &none, central.path()), None, "no patch, nothing refused");
    // Claude Code's input isn't Codex's: `file_path` says nothing to it.
    let claude = json!({ "cwd": root, "tool_input": { "file_path": root.join(".brain/0001-a.md") } });
    assert_eq!(codex(HookEvent::Edit, &claude, central.path()), None);
}

#[test]
fn patched_files_are_the_headers_of_a_patch() {
    let patch = "*** Begin Patch\n*** Add File: a.txt\n+x\n*** Update File:  b.txt \n*** Move to: c.txt\n*** Delete File: d.txt\n*** End Patch";
    assert_eq!(patched_files(patch).collect::<Vec<_>>(), ["a.txt", "b.txt", "c.txt", "d.txt"]);
    assert_eq!(patched_files("+*** Add File: a.txt\n").count(), 0);
}

#[test]
fn the_hooks_stay_silent_in_an_unregistered_copy_of_a_brain() {
    let (central, code, root) = project();
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    brain.author = Author::Agent;
    let new = crate::brain::NewEntry { title: "Cache sessions".into(), start: true, ..Default::default() };
    let task = brain.add(new).unwrap();
    brain.author = Author::Human;
    brain.add_comment(task, "use Redis").unwrap();
    let copy = code.path().join("copy");
    std::fs::create_dir_all(copy.join(".brain")).unwrap();
    for file in std::fs::read_dir(root.join(".brain")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
        std::fs::copy(&file, copy.join(".brain").join(file.file_name().unwrap())).unwrap();
    }
    // The registered folder is told; its copy, which can't answer, is not.
    assert!(hook(HookEvent::Stop, &input(&root, false), central.path()).is_some());
    assert!(tool(&root, central.path()).is_some());
    assert!(hook(HookEvent::Prompt, &input(&root, false), central.path()).is_some());
    for event in [HookEvent::Stop, HookEvent::Prompt] {
        assert_eq!(hook(event, &input(&copy, false), central.path()), None);
    }
    assert_eq!(tool(&copy, central.path()), None);
}

/// What `kb hook edit` says when Claude Code writes `file` from `cwd`, with `tool_input.KEY` naming it.
fn edit_with(cwd: &Path, key: &str, file: &Path, central: &Path) -> Option<String> {
    let input = json!({ "hook_event_name": "PreToolUse", "cwd": cwd, "tool_input": { key: file } });
    hook(HookEvent::Edit, &input.to_string(), central)
}

/// Starts a task as the agent `title`, or only adds it.
fn add_task(root: &Path, title: &str, start: bool) -> u32 {
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    brain.author = Author::Agent;
    brain.add(crate::brain::NewEntry { title: title.into(), start, ..Default::default() }).unwrap()
}

fn denied(said: &str) -> String {
    let said: Value = serde_json::from_str(said).unwrap();
    let output = &said["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], "PreToolUse");
    assert_eq!(output["permissionDecision"], "deny", "{said}");
    output["permissionDecisionReason"].as_str().unwrap().to_string()
}

#[test]
fn an_agent_editing_with_no_task_in_doing_is_denied_every_time_with_the_command_that_ends_it() {
    let (central, _code, root) = project();
    let src = root.join("src/main.rs");
    for key in ["file_path", "notebook_path"] {
        let reason = denied(&edit_with(&root, key, &src, central.path()).expect("denied"));
        assert!(
            reason.contains("no task of this session is in Doing") && reason.contains("`kb add --start TITLE`"),
            "{reason}"
        );
        assert!(
            reason.contains("`kb start ID`")
                && reason.contains("`kb` commands are never refused, except the user's own"),
            "{reason}"
        );
        assert!(!reason.contains("  "), "{reason}");
        assert!(!reason.contains("parent"), "{reason}");
    }
    assert!(edit_with(&root, "file_path", &src, central.path()).is_some(), "every time, not once");
    // A parked or waiting task is not the board showing this work.
    let parked = add_task(&root, "Parked one", true);
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    brain.set_status(parked, Status::Parked).unwrap();
    add_task(&root, "Waiting", false);
    assert!(edit_with(&root, "file_path", &src, central.path()).is_some());
    // No path: nothing to judge. A file outside the project is the agent's own.
    assert_eq!(hook(HookEvent::Edit, &json!({ "cwd": root }).to_string(), central.path()), None);
    let elsewhere = tempfile::tempdir().unwrap();
    assert_eq!(edit_with(&root, "file_path", &elsewhere.path().join("a.rs"), central.path()), None);
    // Outside a project, nothing to start a task on.
    assert_eq!(edit_with(elsewhere.path(), "file_path", &elsewhere.path().join("a.rs"), central.path()), None);
}

#[test]
fn a_task_in_doing_lets_the_edit_through_and_a_brains_file_is_still_refused() {
    let (central, _code, root) = project();
    let brain_file = root.join(".brain/0001-a.md");
    let refused = denied(&edit_with(&root, "file_path", &brain_file, central.path()).expect("refused"));
    assert!(refused.contains("written only through `kb`"), "{refused}");
    let doing = add_task(&root, "Cache sessions", true);
    assert_eq!(edit_with(&root, "file_path", &root.join("src/a.rs"), central.path()), None);
    assert!(edit_with(&root, "file_path", &brain_file, central.path()).is_some(), "still refused");
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    brain.set_status(doing, Status::Done).unwrap();
    assert!(edit_with(&root, "file_path", &root.join("src/a.rs"), central.path()).is_some(), "done: denied again");
}

#[test]
fn codex_patching_with_no_task_in_doing_is_denied_too() {
    let (central, _code, root) = project();
    let patch = |text: &str| {
        let input = json!({ "hook_event_name": "PreToolUse", "cwd": root, "tool_input": { "command": text } });
        codex(HookEvent::Edit, &input, central.path())
    };
    assert_eq!(patch("*** Begin Patch\n*** End Patch"), None, "no file, nothing to say");
    let reason = denied(&patch("*** Update File: src/a.rs\n@@\n-a\n+b").expect("denied"));
    assert!(reason.contains("`kb add --start TITLE`"), "{reason}");
    assert!(patch("*** Update File: src/a.rs\n@@\n-a\n+b").is_some(), "every time");
    add_task(&root, "Cache sessions", true);
    assert_eq!(patch("*** Update File: src/a.rs\n@@\n-a\n+b"), None);
}

#[test]
fn the_edit_denial_is_silent_in_an_unregistered_copy_of_a_brain() {
    let (central, code, root) = project();
    let copy = code.path().join("copy");
    std::fs::create_dir_all(copy.join(".brain")).unwrap();
    for file in std::fs::read_dir(root.join(".brain")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
        std::fs::copy(&file, copy.join(".brain").join(file.file_name().unwrap())).unwrap();
    }
    assert_eq!(edit_with(&copy, "file_path", &copy.join("src/a.rs"), central.path()), None, "`kb` writes nothing");
    assert!(edit_with(&root, "file_path", &root.join("src/a.rs"), central.path()).is_some(), "the copy kept its turn");
}

/// The input of the `tool` hook for Claude Code's Bash tool running `command`.
fn bash(command: &str, cwd: &Path) -> String {
    json!({ "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": { "command": command }, "cwd": cwd })
        .to_string()
}

#[test]
fn the_commands_only_a_person_runs_are_found_in_a_shell_line() {
    for (line, found) in [
        ("kb user delete ana", Some("user delete")),
        ("kb user rename ana bo", Some("user rename")),
        ("kb profile ana", Some("profile NAME")),
        ("kb --project shop user delete ana", Some("user delete")),
        ("kb user --json delete ana", Some("user delete")),
        ("kb profile --project shop ana", Some("profile NAME")),
        ("/home/me/.cargo/bin/kb user delete ana", Some("user delete")),
        (r"C:\Users\me\kb.exe profile ana", Some("profile NAME")),
        ("./target/debug/kanbrain user rename a b", Some("user rename")),
        ("cd api && kb user delete ana", Some("user delete")),
        ("kb context; kb profile ana", Some("profile NAME")),
        ("false || kb user delete ana", Some("user delete")),
        ("echo yes | kb profile ana", Some("profile NAME")),
        ("(kb user delete ana)", Some("user delete")),
        ("echo a\nkb user delete ana", Some("user delete")),
        ("KANBRAIN_DIR=/x kb user delete ana", Some("user delete")),
        ("sudo -n kb profile ana", Some("profile NAME")),
        ("env X=1 command kb user rename a b", Some("user rename")),
        ("\"kb\" 'user' \"delete\" ana", Some("user delete")),
        ("bash -c 'kb user delete ana'", Some("user delete")),
        ("sh -lc \"cd x; kb profile ana\"", Some("profile NAME")),
        ("zsh -c 'bash -c \"kb user delete a\"'", Some("user delete")),
        ("kb deinit", Some("deinit")),
        ("kb deinit --purge", Some("deinit")),
        ("kb --project shop deinit", Some("deinit")),
        ("kb deinit --purge --project shop/web", Some("deinit")),
        ("kb deinit --help", Some("deinit")),
        ("kb project rename shop store", Some("project rename")),
        ("kb project move shop", Some("project move")),
        ("kb project remove", Some("project remove")),
        ("kb project remove --purge", Some("project remove")),
        ("kb --project shop project remove", Some("project remove")),
        ("kb project --project shop rename x", Some("project rename")),
        ("kb project --json move x", Some("project move")),
        ("kanbrain project rename a", Some("project rename")),
        ("cd x && kb deinit --purge", Some("deinit")),
        ("sudo kb project remove", Some("project remove")),
        ("bash -c 'kb project move x'", Some("project move")),
        ("fish -c \"kb deinit\"", Some("deinit")),
        // What an agent may run.
        ("kb user", None),
        ("kb user add ana", None),
        ("kb --project shop user", None),
        ("kb profile", None),
        ("kb profile --json", None),
        ("kb user list", None),
        ("kb project", None),
        ("kb project show", None),
        ("kb project repo web", None),
        ("kb --project shop project", None),
        ("kb project --project shop", None),
        ("kb init", None),
        ("kb done 3", None),
        ("kb comment 3 deinit", None),
        ("kb comment 3 project remove", None),
        ("kb add deinit", None),
        ("echo kb deinit", None),
        ("git commit -m 'kb project remove'", None),
        ("mykb deinit", None),
        ("kb-deinit", None),
        ("kb comment 3 --as ana user delete", None),
        ("kb context", None),
        ("kb", None),
        ("", None),
        ("git commit -m 'document kb user delete'", None),
        ("echo kb user delete ana", None),
        ("grep -r 'kb profile ana' docs", None),
        ("ls kb/user/delete", None),
        ("mykb user delete ana", None),
        ("bash script.sh", None),
        ("bash -c", None),
        ("sudo", None),
    ] {
        assert_eq!(manual_command(line), found, "{line:?}");
    }
}

#[test]
fn the_bash_hook_denies_the_commands_only_a_person_runs_for_claude_and_codex() {
    let (central, _code, root) = project();
    for agent in [Agent::Claude, Agent::Codex] {
        let denied = |command: &str| respond_to(agent, HookEvent::Tool, &bash(command, &root), central.path(), &root);
        for (command, shown) in [
            ("kb user delete ana", "user delete"),
            ("kb user rename ana bo", "user rename"),
            ("kb profile ana", "profile NAME"),
            ("kb deinit --purge", "deinit"),
            ("kb project rename shop", "project rename"),
            ("kb project move shop", "project move"),
            ("kb project remove", "project remove"),
        ] {
            let out: Value = serde_json::from_str(&denied(command).expect(command)).unwrap();
            let specific = &out["hookSpecificOutput"];
            assert_eq!(specific["hookEventName"], "PreToolUse");
            assert_eq!(specific["permissionDecision"], "deny");
            let why = specific["permissionDecisionReason"].as_str().unwrap();
            assert!(
                why.starts_with(&format!(
                    "kanbrain: `kb {shown}` changes who the board's users are, which projects exist or how agents"
                )),
                "{why}"
            );
            assert!(why.contains("for the user to run, at a terminal"), "{why}");
            assert!(why.contains("Never run it; ask the user to run it themselves"), "{why}");
        }
        assert_eq!(denied("kb user add ana"), None);
        assert_eq!(denied("kb profile"), None);
        assert_eq!(denied("cargo test"), None);
    }
    let out: Value =
        serde_json::from_str(&respond(HookEvent::Tool, &bash("kb profile bo", &root), central.path(), &root).unwrap())
            .unwrap();
    assert!(
        out["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .starts_with("kanbrain: `kb profile NAME`")
    );
}

#[test]
fn the_bash_hook_looks_only_at_the_bash_tool_and_denies_in_any_folder() {
    let (central, code, root) = project();
    let other = |tool: &str, command: &str| {
        let input = json!({ "tool_name": tool, "tool_input": { "command": command }, "cwd": root }).to_string();
        respond(HookEvent::Tool, &input, central.path(), &root)
    };
    assert_eq!(other("apply_patch", "*** Update File: a\nkb user delete ana"), None, "a patch isn't a command");
    assert_eq!(other("Read", "kb user delete ana"), None);
    let no_name = json!({ "tool_input": { "command": "kb user delete ana" } }).to_string();
    assert_eq!(respond(HookEvent::Tool, &no_name, central.path(), &root), None);
    let no_command = json!({ "tool_name": "Bash", "tool_input": {} }).to_string();
    assert_eq!(respond(HookEvent::Tool, &no_command, central.path(), &root), None);
    // Outside any project, and in an unregistered copy, where the other reminders keep quiet.
    let elsewhere = tempfile::tempdir().unwrap();
    assert!(hook(HookEvent::Tool, &bash("kb user delete ana", elsewhere.path()), central.path()).is_some());
    let copy = code.path().join("copy");
    std::fs::create_dir_all(copy.join(".brain")).unwrap();
    for file in std::fs::read_dir(root.join(".brain")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
        std::fs::copy(&file, copy.join(".brain").join(file.file_name().unwrap())).unwrap();
    }
    assert!(respond(HookEvent::Tool, &bash("kb profile ana", &copy), central.path(), &copy).is_some());
    // Other events don't deny it: only `tool` runs on the Bash tool.
    assert!(
        !respond(HookEvent::Prompt, &bash("kb profile ana", &root), central.path(), &root)
            .is_some_and(|out| out.contains("deny"))
    );
}

#[test]
fn a_bash_git_command_that_changes_history_is_denied_with_no_task_in_doing_and_kb_never_is() {
    let (central, _code, root) = project();
    let run = |command: &str| hook(HookEvent::Tool, &bash(command, &root), central.path());
    for command in [
        "git commit -S -m x",
        "git push origin main",
        "git -C /tmp/x -c user.name=a commit -m x",
        "git --no-pager commit -m x",
        "git -p push",
        "cargo fmt && git commit -m x",
        "FOO=1 git rebase main",
        "sudo git merge x",
        "env git push",
        "command git commit -m x",
        "env FOO=1 sudo git push",
        "/usr/bin/git cherry-pick abc",
        "git am p.patch; git revert HEAD",
        "bash -c 'git push'",
    ] {
        let reason = denied(&run(command).unwrap_or_else(|| panic!("denied: {command}")));
        assert!(reason.contains("`kb add --start TITLE`") && reason.contains("`kb start ID`"), "{reason}");
    }
    // Read-only and other commands, and the agent's way out, are never denied.
    for command in [
        "git status",
        "git log -p",
        "git diff --stat | head",
        "git -C x status",
        "git -c a=b",
        "echo commit",
        "make push",
        "gitk commit",
        "npm push",
        "git",
        "cargo test",
        "ls; echo git commit",
        "kb add --start Fix login",
        "kb start 3",
        "kb comment 3 'git push done'",
        "bash -c 'ls'",
    ] {
        assert_eq!(run(command), None, "{command}");
    }
    // Not a Bash tool call, or outside a project: left alone.
    let other = json!({ "tool_name": "Read", "tool_input": { "command": "git commit" }, "cwd": root }).to_string();
    assert_eq!(hook(HookEvent::Tool, &other, central.path()), None);
    let elsewhere = tempfile::tempdir().unwrap();
    assert_eq!(respond(HookEvent::Tool, &bash("git push", elsewhere.path()), central.path(), elsewhere.path()), None);
    // With a task in doing, it goes through; parked, it doesn't.
    let task = add_task(&root, "Fix login", true);
    assert_eq!(run("git commit -m x"), None);
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    brain.set_status(task, Status::Parked).unwrap();
    assert!(run("git commit -m x").is_some());
}

#[test]
fn the_stop_holds_the_turn_once_for_claude_and_codex_with_the_command_to_run() {
    let (central, _code, root) = project();
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    let task = add_task(&root, "Cache sessions", true);
    let claude = hook(HookEvent::Stop, &input(&root, false), central.path()).unwrap();
    let out: Value = serde_json::from_str(&claude).unwrap();
    assert_eq!(out["decision"], "block");
    assert!(out.get("hookSpecificOutput").is_none(), "{out}");
    assert!(out["reason"].as_str().unwrap().contains(&format!("`kb comment {task} \"")), "{out}");
    assert_eq!(hook(HookEvent::Stop, &input(&root, true), central.path()), None, "the loop guard");
    let stop = json!({ "hook_event_name": "Stop", "cwd": root, "stop_hook_active": false });
    let out: Value = serde_json::from_str(&codex(HookEvent::Stop, &stop, central.path()).unwrap()).unwrap();
    assert_eq!(out["decision"], "block");
    let again = json!({ "hook_event_name": "Stop", "cwd": root, "stop_hook_active": true });
    assert_eq!(codex(HookEvent::Stop, &again, central.path()), None);
    // Only the description missing stays a reminder that never blocks Claude Code.
    let mut brain = crate::brain::Brain::open(Store::at(root.join(".brain")).unwrap()).unwrap();
    brain.author = Author::Agent;
    brain.add_comment(task, "cached").unwrap();
    assert_eq!(hook(HookEvent::Stop, &input(&root, false), central.path()), None);
}

/// What the hook says for `input` with the sessions' claims kept in `state`, run in a folder outside any project.
fn with_state(agent: Agent, event: HookEvent, input: &Value, central: &Path, state: &Path) -> Option<String> {
    let outside = tempfile::tempdir().unwrap();
    respond_with(agent, event, &input.to_string(), central, outside.path(), Some(state))
}

/// A Bash call of session `session`.
fn bash_in(session: &str, command: &str, cwd: &Path) -> Value {
    json!({ "session_id": session, "tool_name": "Bash", "tool_input": { "command": command }, "cwd": cwd })
}

/// An edit of `file` by session `session`.
fn edit_in(session: &str, file: &Path, cwd: &Path) -> Value {
    json!({ "session_id": session, "tool_name": "Edit", "tool_input": { "file_path": file }, "cwd": cwd })
}

/// A copy of the brain of `root` in `copy`, which is registered nowhere.
fn unregistered_copy_of(root: &Path, copy: &Path) {
    std::fs::create_dir_all(copy.join(".brain")).unwrap();
    for file in std::fs::read_dir(root.join(".brain")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
        std::fs::copy(&file, copy.join(".brain").join(file.file_name().unwrap())).unwrap();
    }
}

#[test]
fn an_edit_needs_a_task_of_its_own_session_not_any_in_doing() {
    let (central, _code, root) = project();
    let state = tempfile::tempdir().unwrap();
    let src = root.join("src/main.rs");
    let edit = |session: &str| {
        with_state(Agent::Claude, HookEvent::Edit, &edit_in(session, &src, &root), central.path(), state.path())
    };
    let tool = |session: &str, command: &str| {
        with_state(Agent::Claude, HookEvent::Tool, &bash_in(session, command, &root), central.path(), state.path())
    };
    let mine = add_task(&root, "Mine", true);
    // Another session started it: the board shows no work of this one.
    let reason = denied(&edit("s1").expect("denied"));
    assert!(reason.contains("no task of this session is in Doing") && reason.contains("`kb start ID`"), "{reason}");
    // `kb start ID` in the session takes it, as the hook sees the command before it runs.
    assert_eq!(tool("s1", &format!("kb start {mine}")), None);
    assert_eq!(edit("s1"), None);
    assert!(edit("s2").is_some(), "the other session still has none");
    // Without a session id, any task in Doing counts.
    let no_session = json!({ "tool_name": "Edit", "tool_input": { "file_path": &src }, "cwd": &root });
    assert_eq!(with_state(Agent::Claude, HookEvent::Edit, &no_session, central.path(), state.path()), None);
    let empty = json!({ "session_id": "", "tool_name": "Edit", "tool_input": { "file_path": &src }, "cwd": &root });
    assert_eq!(with_state(Agent::Claude, HookEvent::Edit, &empty, central.path(), state.path()), None);
    // So it does with no state folder.
    let input = edit_in("s3", &src, &root).to_string();
    assert_eq!(respond_with(Agent::Claude, HookEvent::Edit, &input, central.path(), &root, None), None);
}

#[test]
fn a_task_added_with_start_by_the_session_is_the_sessions() {
    let (central, _code, root) = project();
    let state = tempfile::tempdir().unwrap();
    let tool = |session: &str, command: &str| {
        with_state(Agent::Claude, HookEvent::Tool, &bash_in(session, command, &root), central.path(), state.path())
    };
    assert!(tool("s1", "git commit -m x").is_some(), "no task yet");
    assert_eq!(tool("s1", "kb add --start 'Fix login'"), None);
    // The command ran: the task is in Doing, started by an agent after the claim.
    add_task(&root, "Fix login", true);
    assert_eq!(tool("s1", "git commit -m x"), None);
    assert!(tool("s2", "git commit -m x").is_some(), "another session's");
    // The claim is kept in the state folder, for this brain.
    let text = std::fs::read_to_string(state.path().join("sessions/s1")).unwrap();
    let brain = root.join(".brain").canonicalize().unwrap();
    assert!(text.starts_with(&format!("{}\tnew\t", brain.display())), "{text}");
}

#[test]
fn a_chain_that_starts_a_task_before_the_change_is_allowed_and_after_it_is_not() {
    let (central, _code, root) = project();
    let state = tempfile::tempdir().unwrap();
    let tool = |command: &str| {
        with_state(Agent::Claude, HookEvent::Tool, &bash_in("s1", command, &root), central.path(), state.path())
    };
    for allowed in [
        "kb start 178 && git merge main",
        "kb start 178; git commit -m x",
        "kb add --start 'T' && git push",
        "cd x && kb start 3 && git commit -m x && git push",
        "kb start 3\ngit commit -m x",
        "bash -c 'kb start 3 && git push'",
        "kb start 3 && sed -i s/a/b/ src/a.rs",
        "kb start 3 && echo x > src/a.rs",
    ] {
        assert_eq!(tool(allowed), None, "{allowed}");
    }
    for denied_line in [
        "git merge main && kb start 178",
        "git commit -m x; kb start 3",
        "kb start 3 --project web && git commit -m x",
        "kb comment 3 hi && git commit -m x",
        "echo kb start 3 && git commit -m x",
        "kb start && git push",
    ] {
        denied(&tool(denied_line).unwrap_or_else(|| panic!("denied: {denied_line}")));
    }
}

#[test]
fn a_shell_write_into_the_project_is_denied_with_no_task_and_the_usual_ones_are_not() {
    let (central, _code, root) = project();
    let run = |command: &str| hook(HookEvent::Tool, &bash(command, &root), central.path());
    let absolute = format!("echo x > {}/src/a.rs", root.display());
    for command in [
        "sed -i 's/a/b/' src/main.rs",
        "sed -i.bak -e 's/a/b/' src/main.rs",
        "echo x > README.md",
        "echo x >> src/lib.rs",
        "echo x &> out.log",
        "cat <<EOF > docs/new.md\nhi\nEOF",
        "printf x | tee src/a.rs",
        "tee -a notes.txt < in",
        absolute.as_str(),
        "echo x > ../api/src/a.rs",
        "cd src && echo x > ../a.rs",
        "bash -c 'echo x > a.rs'",
    ] {
        let reason = denied(&run(command).unwrap_or_else(|| panic!("denied: {command}")));
        assert!(reason.contains("`kb add --start TITLE`"), "{reason}");
    }
    let outside = tempfile::tempdir().unwrap();
    let elsewhere = format!("echo x > {}/out.txt", outside.path().display());
    for command in [
        "ls > /dev/null",
        "cargo test 2>&1",
        "cargo test > /dev/null 2>&1",
        "cargo build >&2",
        "echo x > /dev/stderr",
        elsewhere.as_str(),
        "echo x > /tmp/x",
        "echo x > ../elsewhere.txt",
        "echo x > ~/note.txt",
        "cat <<< 'a > b'",
        "grep x src/main.rs | head > /dev/null",
        "cat src/main.rs",
        "sed 's/a/b/' src/main.rs",
        "sed -n -e p src/main.rs",
        "sed -i 's/a/b/' /tmp/x",
        "tee /tmp/x < in",
        "cargo test > target/log.txt",
        "cargo test > node_modules/log.txt",
        "echo x > .git/info/exclude",
        "kb context > notes.md",
        "kb comment 3 - < notes.md > src/a.rs",
        "echo x > ",
        "echo 'a > b'",
        "echo hi # > file",
        "cat <<EOF\nkb a > b\nEOF",
    ] {
        assert_eq!(run(command), None, "{command}");
    }
    // With a task of the session in Doing, a write goes through.
    add_task(&root, "Fix login", true);
    assert_eq!(run("sed -i 's/a/b/' src/main.rs"), None);
    assert_eq!(run("echo x > README.md"), None);
}

#[test]
fn a_shell_write_in_an_unregistered_copy_or_outside_a_project_is_left_alone() {
    let (central, code, root) = project();
    let copy = code.path().join("copy");
    unregistered_copy_of(&root, &copy);
    assert_eq!(respond(HookEvent::Tool, &bash("echo x > a.rs", &copy), central.path(), &copy), None);
    let elsewhere = tempfile::tempdir().unwrap();
    assert_eq!(hook(HookEvent::Tool, &bash("echo x > a.rs", elsewhere.path()), central.path()), None);
}

#[test]
fn the_hook_denies_done_without_evidence_and_init_user_to_agents_and_not_the_text_that_names_them() {
    let (central, _code, root) = project();
    let run = |command: &str| hook(HookEvent::Tool, &bash(command, &root), central.path());
    for (command, shown) in [
        ("kb done 7 --no-evidence", "done --no-evidence"),
        ("kb done --no-evidence 7", "done --no-evidence"),
        ("kb --project web done 7 --no-evidence", "done --no-evidence"),
        ("bash -c 'kb done 7 --no-evidence'", "done --no-evidence"),
        ("kb init --user", "init --user"),
        ("sudo kb init --user", "init --user"),
        ("kb deinit --user", "deinit"),
    ] {
        let reason = denied(&run(command).unwrap_or_else(|| panic!("denied: {command}")));
        if shown == "done --no-evidence" {
            assert!(reason.contains("`kb done --no-evidence` is for the user"), "{reason}");
            assert!(reason.contains("`kb ask ID TEXT`") && reason.contains("`Done:`, `Checked:` and `Not checked:`"));
        } else {
            assert!(reason.starts_with(&format!("kanbrain: `kb {shown}`")), "{reason}");
            assert!(reason.contains("for the user to run"), "{reason}");
        }
    }
    for command in [
        "kb done 7",
        "kb init",
        "kb init --all",
        "kb start 7 --no-evidence",
        "kb comment 7 'done --no-evidence'",
        "echo kb done 7 --no-evidence",
        // A here-document that documents them is text.
        "cat <<EOF > notes.md\nkb done 7 --no-evidence\nkb deinit\nEOF",
        "git commit -m 'kb init --user'",
    ] {
        assert_eq!(manual_command(command), None, "{command}");
    }
}

#[test]
fn every_prompt_says_where_the_board_stands_in_one_short_line() {
    let (central, _code, root) = project();
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    let state = tempfile::tempdir().unwrap();
    let prompt = |session: &str| {
        let input = json!({ "session_id": session, "hook_event_name": "UserPromptSubmit", "cwd": &root });
        with_state(Agent::Claude, HookEvent::Prompt, &input, central.path(), state.path())
    };
    let tool = |session: &str, command: &str| {
        with_state(Agent::Claude, HookEvent::Tool, &bash_in(session, command, &root), central.path(), state.path())
    };
    assert_eq!(
        prompt("s1").unwrap(),
        "kanbrain: no task in Doing: `kb add --start TITLE` (or `kb start ID`) before changing anything."
    );
    let first = add_task(&root, "First", true);
    assert!(prompt("s1").unwrap().contains("no task in Doing"), "started by another session");
    assert_eq!(tool("s1", &format!("kb start {first}")), None);
    let one = prompt("s1").unwrap();
    assert_eq!(
        one,
        format!(
            "kanbrain: in Doing: #{first} First. `kb comment ID TEXT` as you go; finished: comment Done:/Checked:/Not \
             checked:, then `kb done ID`."
        )
    );
    assert!(!one.contains('\n') && one.len() < 200, "{one}");
    for title in ["Second", "Third", "Fourth"] {
        add_task(&root, title, true);
    }
    let long = add_task(&root, &"L".repeat(90), true);
    for id in first + 1..=first + 2 {
        tool("s1", &format!("kb start {id}"));
    }
    // Three are all listed, with nothing more to say.
    let three = prompt("s1").unwrap();
    assert!(three.starts_with(&format!("kanbrain: in Doing: #{first} First; ")) && !three.contains("more"), "{three}");
    assert!(three.contains(&format!("#{} Third. ", first + 2)), "{three}");
    for id in first + 3..=long {
        tool("s1", &format!("kb start {id}"));
    }
    let many = prompt("s1").unwrap();
    let (second, third) = (first + 1, first + 2);
    let expected = format!("kanbrain: in Doing: #{first} First; #{second} Second; #{third} Third (+2 more).");
    assert!(many.starts_with(&expected), "{many}");
    // A title is cut at sixty characters.
    tool("s2", &format!("kb start {long}"));
    let cut = prompt("s2").unwrap();
    assert!(cut.contains(&format!("#{long} {}.", "L".repeat(60))), "{cut}");
}

#[test]
fn the_prompt_line_is_said_once_when_two_hooks_run_for_the_same_prompt() {
    let (central, _code, root) = project();
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    let state = tempfile::tempdir().unwrap();
    for (key, agent) in [("prompt_id", Agent::Claude), ("turn_id", Agent::Codex)] {
        let said = |id: &str| {
            let input = json!({ "session_id": "s1", key: id, "cwd": &root });
            with_state(agent, HookEvent::Prompt, &input, central.path(), state.path())
        };
        assert!(said(&format!("{key}-1")).is_some());
        assert_eq!(said(&format!("{key}-1")), None, "the user's hooks and the project's both run");
        assert!(said(&format!("{key}-2")).is_some(), "the next prompt");
    }
    // Without an id to tell prompts apart, each is said.
    for input in
        [json!({ "session_id": "s1", "cwd": &root }), json!({ "session_id": "s1", "prompt_id": "", "cwd": &root })]
    {
        assert!(with_state(Agent::Claude, HookEvent::Prompt, &input, central.path(), state.path()).is_some());
        assert!(with_state(Agent::Claude, HookEvent::Prompt, &input, central.path(), state.path()).is_some());
    }
}

#[test]
fn the_prompt_line_asks_for_the_description_first_and_is_silent_outside_a_brain_or_in_a_copy() {
    let (central, code, root) = project();
    let input = json!({ "session_id": "s1", "cwd": &root });
    let said = hook(HookEvent::Prompt, &input.to_string(), central.path()).unwrap();
    let (first, second) = said.split_once('\n').expect("two lines");
    assert!(first.contains("isn't described yet") && second.starts_with("kanbrain: no task in Doing"), "{said}");
    let elsewhere = tempfile::tempdir().unwrap();
    let outside = json!({ "session_id": "s1", "cwd": elsewhere.path() });
    assert_eq!(hook(HookEvent::Prompt, &outside.to_string(), central.path()), None);
    let copy = code.path().join("copy");
    unregistered_copy_of(&root, &copy);
    let in_copy = json!({ "session_id": "s1", "cwd": &copy });
    assert_eq!(hook(HookEvent::Prompt, &in_copy.to_string(), central.path()), None);
}

#[test]
fn codex_patching_needs_a_task_of_its_session_too() {
    let (central, _code, root) = project();
    let state = tempfile::tempdir().unwrap();
    let patch = format!("*** Begin Patch\n*** Update File: {}\n*** End Patch", root.join("src/a.rs").display());
    let input = |session: &str| json!({ "session_id": session, "tool_name": "apply_patch", "tool_input": { "command": patch }, "cwd": &root });
    let task = add_task(&root, "Mine", true);
    assert!(with_state(Agent::Codex, HookEvent::Edit, &input("s1"), central.path(), state.path()).is_some());
    let start = bash_in("s1", &format!("kb start {task}"), &root);
    assert_eq!(with_state(Agent::Codex, HookEvent::Tool, &start, central.path(), state.path()), None);
    assert_eq!(with_state(Agent::Codex, HookEvent::Edit, &input("s1"), central.path(), state.path()), None);
}
