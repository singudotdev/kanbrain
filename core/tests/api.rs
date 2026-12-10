use super::*;
use crate::api::text::line;
use crate::model::{Asked, Author, Changed, DecisionState};
use crate::store::Store;
use jiff::SignedDuration;

/// A brain over a fresh folder; the folder lives as long as the returned guard.
fn brain() -> (Brain, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let brain = Brain::open(Store::at(dir.path()).unwrap()).unwrap();
    (brain, dir)
}

fn new(kind: Kind, title: &str) -> NewEntry {
    NewEntry { kind, title: title.into(), ..NewEntry::default() }
}

#[test]
fn agents_add_link_comment_and_finish_tasks() {
    let (mut brain, _dir) = brain();
    let task = brain.add(new(Kind::Task, "Fix login 500")).unwrap();
    let note =
        brain.add(NewEntry { links: vec![task], description: Some("nginx timeout".into()), ..new(Kind::Note, "SSO") });
    let note = note.unwrap();
    brain.add_comment(task, "root cause found").unwrap();
    brain.set_status(task, Status::Done).unwrap();

    let reloaded = Brain::open(Store::at(brain.store.dir()).unwrap()).unwrap();
    let task = reloaded.entry(task).unwrap();
    assert_eq!((task.status, task.comments.len()), (Status::Done, 1));
    assert_eq!(reloaded.backlinks(task.id).iter().map(|t| t.id).collect::<Vec<_>>(), [note]);
}

/// The API error `r` failed with.
fn error<T: std::fmt::Debug>(r: anyhow::Result<T>) -> ApiError {
    r.unwrap_err().downcast::<ApiError>().unwrap()
}

#[test]
fn errors_say_what_is_wrong() {
    let (mut brain, _dir) = brain();
    let note = brain.add(new(Kind::Note, "a note")).unwrap();
    assert_eq!(error(brain.set_status(note, Status::Doing)), ApiError::NotATask(note, Kind::Note));
    assert_eq!(error(brain.add_comment(99, "x")), ApiError::NotFound(99));
    assert_eq!(error(brain.add_comment(note, "  ")), ApiError::Empty("comment"));
    assert_eq!(error(brain.link(note, &[note], &[])), ApiError::SelfLink(note));
    assert_eq!(error(brain.add(new(Kind::Task, " "))), ApiError::Empty("title"));
}

#[test]
fn search_reads_descriptions_and_comments() {
    let (mut brain, _dir) = brain();
    let note = brain.add(NewEntry { description: Some("Tokens expire after 5 min".into()), ..new(Kind::Note, "SSO") });
    let note = note.unwrap();
    let task = brain.add(NewEntry { tags: vec!["prod".into()], ..new(Kind::Task, "Fix login") }).unwrap();
    brain.add_comment(task, "token refresh was the culprit").unwrap();
    let ids = |query: &str| brain.search(query).iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids("token"), [note, task], "found in a description before in a comment");
    assert_eq!(ids("#pro"), [task]);
    assert_eq!(ids("expire 5"), [note]);
}

#[test]
fn search_finds_an_entry_by_its_id_first_whatever_its_kind_and_status() {
    let (mut brain, _dir) = brain();
    let task = brain.add(new(Kind::Task, "one")).unwrap();
    let note = brain.add(new(Kind::Note, "two")).unwrap();
    let decision = brain.add(new(Kind::Decision, "three")).unwrap();
    let done = brain.add(new(Kind::Task, "Ship 2 things")).unwrap();
    brain.set_status(done, Status::Done).unwrap();
    let ids = |query: &str| brain.search(query).iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids("2"), [note, done], "the id first, then the title that says it");
    assert_eq!(ids("#2"), [note]);
    assert_eq!(ids(&format!("#{decision}")), [decision]);
    assert_eq!(ids(&done.to_string()), [done]);
    assert_eq!(ids(&format!("{task} one")), [task]);
    assert_eq!(ids("99"), Vec::<u32>::new());
    let kept = SearchFilter { statuses: vec![Status::Done], ..SearchFilter::default() };
    assert_eq!(brain.search_with("#4", &kept).len(), 1, "filters still apply");
    assert!(brain.search_with("#1", &kept).is_empty());
}

#[test]
fn search_ranks_where_its_words_are_then_open_tasks_then_newest() {
    let (mut brain, _dir) = brain();
    let in_comment = brain.add(new(Kind::Task, "Rate limit")).unwrap();
    brain.add_comment(in_comment, "the cache misses").unwrap();
    let older = brain.add(new(Kind::Task, "Cache warmup")).unwrap();
    let done = brain.add(new(Kind::Task, "Cache eviction")).unwrap();
    brain.set_status(done, Status::Done).unwrap();
    let in_tag = brain.add(NewEntry { tags: vec!["cache".into()], ..new(Kind::Task, "Speed up") }).unwrap();
    let in_description = brain.add(NewEntry { description: Some("cache keys".into()), ..new(Kind::Note, "Keys") });
    let in_description = in_description.unwrap();
    let ids = |brain: &Brain, query: &str| brain.search(query).iter().map(|t| t.id).collect::<Vec<_>>();
    let found = ids(&brain, "cache");
    assert_eq!(found, [older, done, in_tag, in_description, in_comment], "a done task after an older open one");
    // Each word's weight adds up: two in tags (3 + 3) before one in the title and one in a comment (4 + 1).
    let title_and_comment = brain.add(new(Kind::Task, "Misses")).unwrap();
    brain.add_comment(title_and_comment, "in the hot path").unwrap();
    let two_tags = brain.add(NewEntry { tags: vec!["misses".into(), "hot-path".into()], ..new(Kind::Task, "x") });
    assert_eq!(ids(&brain, "misses hot"), [two_tags.unwrap(), title_and_comment]);
}

#[test]
fn search_filters_by_status_tag_and_last_change() {
    let (mut brain, _dir) = brain();
    let todo = brain.add(NewEntry { tags: vec!["app".into()], ..new(Kind::Task, "Login form") }).unwrap();
    let done = brain.add(NewEntry { tags: vec!["application".into()], ..new(Kind::Task, "Login API") }).unwrap();
    brain.set_status(done, Status::Done).unwrap();
    let note = brain.add(NewEntry { tags: vec!["app".into()], ..new(Kind::Note, "Login cookies") }).unwrap();
    let ids =
        |query: &str, filter: SearchFilter| brain.search_with(query, &filter).iter().map(|t| t.id).collect::<Vec<_>>();
    let statuses = |statuses: &[Status]| SearchFilter { statuses: statuses.to_vec(), ..SearchFilter::default() };
    assert_eq!(ids("login", statuses(&[Status::Done])), [done]);
    assert_eq!(ids("login", statuses(&[Status::Todo, Status::Done])), [todo, done], "notes have no status");
    let tag = SearchFilter { tag: Some("app".into()), ..SearchFilter::default() };
    assert_eq!(ids("login", tag.clone()), [note, todo], "the tag itself, not one starting with it");
    assert_eq!(ids("", tag), [note, todo], "no words: every entry the filter keeps");
    let since = |at| SearchFilter { since: Some(at), ..SearchFilter::default() };
    let last = brain.entry(note).unwrap().last_change();
    assert!(ids("", since(last)).contains(&note), "changed at the moment given");
    assert_eq!(ids("", since(last + SignedDuration::from_secs(1))), [] as [u32; 0]);
    assert!(SearchFilter::default().is_empty() && !since(last).is_empty());
}

#[test]
fn context_lists_active_tasks_decisions_and_notes() {
    let (mut brain, _dir) = brain();
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Fix login") }).unwrap();
    brain.add(new(Kind::Decision, "Use markdown files")).unwrap();
    let done = brain.add(new(Kind::Task, "Old thing")).unwrap();
    brain.set_status(done, Status::Done).unwrap();
    let context = brain.context_markdown();
    assert!(context.contains(&format!("## Tasks: doing\n\n- #{task} Fix login")));
    assert!(context.contains("## Decisions") && context.contains("Use markdown files"));
    assert!(context.contains(&format!("## Tasks: done lately\n\n- #{done} Old thing")));
}

#[test]
fn context_shows_where_work_stopped_and_stays_short() {
    let (mut brain, _dir) = brain();
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Fix login") }).unwrap();
    brain.add_comment(task, &format!("{}\nsecond line", "x".repeat(200))).unwrap();
    for i in 0..30 {
        brain.add(new(Kind::Note, &format!("note {i}"))).unwrap();
    }
    for i in 0..8 {
        let id = brain.add(new(Kind::Task, &format!("finished {i}"))).unwrap();
        brain.set_status(id, Status::Done).unwrap();
    }
    let context = brain.context_markdown();
    // `0m`, or `<1m` once a second has passed since.
    let excerpt = format!(" ago): {}…\n", "x".repeat(120));
    assert!(context.contains("  last comment (") && context.contains(&excerpt), "{context}");
    assert!(context.contains("- … 10 more: `kb search` finds them"), "notes are capped");
    let done: Vec<_> = context.lines().filter(|l| l.contains("finished")).collect();
    assert_eq!(done.len(), 3, "only the latest done");
    assert!(!context.contains("Commands:"), "the CLI adds its usage itself");
}

#[test]
fn context_says_what_an_accepted_decision_decided() {
    let (mut brain, _dir) = brain();
    let chosen = brain.add(new(Kind::Decision, "Activity log: v0.6.0 or v0.5.3")).unwrap();
    brain.resolve(chosen, DecisionState::Rejected, "too big").unwrap();
    brain.resolve(chosen, DecisionState::Accepted, "Option 1, in v0.6.0.\nSecond line").unwrap();
    let bare = brain.add(new(Kind::Decision, "Bare")).unwrap();
    brain.resolve(bare, DecisionState::Rejected, "no").unwrap();
    brain.resolve(bare, DecisionState::Accepted, "").unwrap();
    let rejected = brain.add(new(Kind::Decision, "Refused")).unwrap();
    brain.resolve(rejected, DecisionState::Rejected, "Not doing this").unwrap();
    let long = brain.add(new(Kind::Decision, "Long")).unwrap();
    brain.resolve(long, DecisionState::Rejected, "x").unwrap();
    brain.resolve(long, DecisionState::Accepted, &"y".repeat(200)).unwrap();

    let plain = brain.add(new(Kind::Decision, "Plain")).unwrap();
    brain.resolve(plain, DecisionState::Rejected, "x").unwrap();
    brain.resolve(plain, DecisionState::Accepted, "Option 2").unwrap();
    // Accepted, then rejected: it isn't in force, so what it once decided doesn't count.
    let reversed = brain.add(new(Kind::Decision, "Reversed")).unwrap();
    brain.resolve(reversed, DecisionState::Rejected, "x").unwrap();
    brain.resolve(reversed, DecisionState::Accepted, "Once chosen").unwrap();
    brain.resolve(reversed, DecisionState::Rejected, "Changed our minds").unwrap();
    // Accepted with a reason, rejected, accepted again with none: the old reason isn't what it decided now.
    let flipped = brain.add(new(Kind::Decision, "Flipped")).unwrap();
    brain.resolve(flipped, DecisionState::Rejected, "x").unwrap();
    brain.resolve(flipped, DecisionState::Accepted, "Stale option").unwrap();
    brain.resolve(flipped, DecisionState::Rejected, "y").unwrap();
    brain.resolve(flipped, DecisionState::Accepted, "").unwrap();
    // Only a decision has one.
    let task = brain.add(new(Kind::Task, "A task")).unwrap();
    brain.add_comment(task, "Accepted: the plan").unwrap();

    let context = brain.context_markdown();
    assert!(context.contains("  decided: Option 2\n"), "a single line ends without a cut mark: {context}");
    assert!(!context.contains("Once chosen") && !context.contains("the plan"), "{context}");
    assert!(!context.contains("Stale option"), "the latest acceptance had no reason: {context}");
    // The latest acceptance, its first line, and not the "Accepted: " the comment starts with.
    assert!(context.contains("Activity log: v0.6.0 or v0.5.3\n  decided: Option 1, in v0.6.0.…\n"), "{context}");
    assert!(!context.contains("too big") && !context.contains("Second line"), "{context}");
    // Nothing to say when it was accepted without a reason, nor when it isn't in force.
    assert!(context.contains(&format!("- #{bare} Bare\n")), "no reason, no line: {context}");
    assert!(context.contains("Refused · rejected\n") && !context.contains("Not doing this"), "{context}");
    assert!(context.contains(&format!("  decided: {}…\n", "y".repeat(120))), "cut like a last comment: {context}");
}

#[test]
fn context_lists_the_latest_eight_decisions_and_every_proposed_one() {
    let (mut brain, _dir) = brain();
    let task = brain.add(new(Kind::Task, "Fix login")).unwrap();
    brain.propose(task, new(Kind::Decision, "Old proposal")).unwrap();
    for i in 0..9 {
        brain.add(new(Kind::Decision, &format!("decision {i}"))).unwrap();
    }
    let refused = brain.add(new(Kind::Decision, "Refused one")).unwrap();
    brain.resolve(refused, DecisionState::Rejected, "no").unwrap();
    let context = brain.context_markdown();
    let listed: Vec<_> = context
        .lines()
        .filter(|l| l.starts_with("- #") && (l.contains("decision ") || l.contains("Old proposal")))
        .collect();
    assert_eq!(listed.len(), 8, "seven of the latest, and the proposal beyond them: {context}");
    assert!(context.contains("Old proposal · proposed\n"), "{context}");
    assert!(context.contains("Refused one · rejected\n"), "a rejected decision says so: {context}");
    assert!(!context.contains("decision 0") && !context.contains("decision 1\n"), "{context}");
    assert!(context.contains("- … 2 more: `kb list decisions` lists them all\n"), "{context}");

    let (mut few, _dir) = brain_with_eight_decisions();
    assert!(!few.context_markdown().contains("more: `kb list"), "exactly eight: nothing more");
    few.add(new(Kind::Decision, "the ninth")).unwrap();
    assert!(few.context_markdown().contains("- … 1 more: `kb list decisions`"));
}

fn brain_with_eight_decisions() -> (Brain, tempfile::TempDir) {
    let (mut brain, dir) = brain();
    for i in 0..8 {
        brain.add(new(Kind::Decision, &format!("decision {i}"))).unwrap();
    }
    (brain, dir)
}

#[test]
fn context_names_the_people_already_on_the_board() {
    let (mut brain, _dir) = brain();
    let task = brain.add(NewEntry { assigned: vec!["Zoe".into(), "ana".into()], ..new(Kind::Task, "Fix") }).unwrap();
    assert!(brain.context_markdown().contains("People on this board: ana, Zoe (use these spellings"));
    let other = brain.add(NewEntry { assigned: vec!["ANA".into()], ..new(Kind::Note, "A note") }).unwrap();
    brain.add_comment_as(other, "said", "bob").unwrap();
    brain.add_comment(task, "an agent's, speaking for nobody").unwrap();
    let context = brain.context_markdown();
    assert!(
        context
            .contains("People on this board: ana, bob, Zoe (use these spellings with kb assign / comment --as).\n\n"),
        "once each, whatever the case, the first spelling: {context}"
    );
    let (empty, _dir) = self::brain();
    assert!(!empty.context_markdown().contains("People on this board"));
}

#[test]
fn context_lists_what_is_in_force_for_the_tasks_in_progress() {
    let (mut brain, _dir) = brain();
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Fix login") }).unwrap();
    let parked = brain.add(new(Kind::Task, "Other")).unwrap();
    let in_force = brain.add(NewEntry { links: vec![task, parked], ..new(Kind::Decision, "Sessions in cookies") });
    let in_force = in_force.unwrap();
    let note = brain.add(NewEntry { links: vec![task], ..new(Kind::Note, "nginx timeout is 30s") }).unwrap();
    let refused = brain.add(NewEntry { links: vec![task], ..new(Kind::Decision, "JWT") }).unwrap();
    brain.resolve(refused, DecisionState::Rejected, "no").unwrap();
    let other = brain.add(NewEntry { links: vec![task], ..new(Kind::Task, "A linked task") }).unwrap();

    let context = brain.context_markdown();
    let line = format!("  related: #{note} nginx timeout is 30s · #{in_force} Sessions in cookies\n");
    assert!(context.contains(&format!("- #{task} Fix login · running")), "{context}");
    assert!(context.contains(&line), "notes then decisions in force: {context}");
    assert_eq!(context.matches("  related:").count(), 1, "only under the task in progress: {context}");
    assert!(
        !context
            .lines()
            .any(|l| l.starts_with("  related:") && (l.contains("JWT") || l.contains(&format!("#{other} "))))
    );

    brain.add(NewEntry { links: vec![task], ..new(Kind::Note, "the third") }).unwrap();
    let context = brain.context_markdown();
    assert!(context.contains("the third") && !context.contains("more"), "exactly three: nothing more: {context}");
    for i in 0..3 {
        brain.add(NewEntry { links: vec![task], ..new(Kind::Note, &format!("extra {i}")) }).unwrap();
    }
    let context = brain.context_markdown();
    let related = context.lines().find(|l| l.starts_with("  related:")).unwrap();
    assert_eq!(related.matches(" · ").count(), 3, "three and how many more: {related}");
    assert!(related.ends_with(" · +3 more"), "{related}");
}

#[test]
fn context_shows_a_last_comment_only_under_tasks_in_progress_or_parked() {
    let (mut brain, _dir) = brain();
    let todo = brain.add(new(Kind::Task, "Not started")).unwrap();
    brain.add_comment(todo, "a todo's comment").unwrap();
    let doing = brain.add(NewEntry { start: true, ..new(Kind::Task, "Started") }).unwrap();
    brain.add_comment(doing, "a doing's comment").unwrap();
    for i in 0..3 {
        let id = brain.add(new(Kind::Task, &format!("finished {i}"))).unwrap();
        brain.add_comment(id, "a done's comment").unwrap();
        brain.set_status(id, Status::Done).unwrap();
    }
    let context = brain.context_markdown();
    assert!(context.contains("a doing's comment"), "{context}");
    assert!(!context.contains("a todo's comment") && !context.contains("a done's comment"), "{context}");
    assert!(!context.contains("more:"), "three done tasks are exactly what it lists: {context}");
}

#[test]
fn context_starts_with_what_the_project_is_about() {
    use crate::projects;
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web) = (code.path().join("api/.brain"), code.path().join("web/.brain"));
    for dir in [&api, &web] {
        std::fs::create_dir_all(dir).unwrap();
        projects::register(central.path(), "shop", dir).unwrap();
        projects::write_repo_card(
            dir,
            &projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() },
        )
        .unwrap();
    }
    projects::write_description(central.path(), "shop", "An online shop.").unwrap();
    projects::write_repo_card(
        &web,
        &projects::RepoCard { project: "shop".into(), repo: None, notes: "The React front end.".into() },
    )
    .unwrap();
    let brain = Brain::open_in(Store::at(&web).unwrap(), central.path()).unwrap();
    let context = brain.context_markdown();
    let expected = format!(
        "## Project shop\n\nAn online shop.\n\nThis is its `web` repository.\n\nThe React front end.\n\n\
         Its other repositories. Work one of them needs, or a problem found in it, is a task there, not a note \
         here: `kb --project shop/NAME add TITLE`, then `kb link ID NAME#ID` relates it to the task here. \
         `kb --project shop/NAME search WORDS` finds its decisions and notes.\n\n\
         - api: {}\n",
        code.path().join("api").display()
    );
    assert!(context.contains(&expected), "{context}");

    let mut brain = brain;
    brain.set_project_description("").unwrap();
    brain.set_repo_notes("").unwrap();
    let context = brain.context_markdown();
    assert!(context.contains("Not described yet. Before other work, describe the application"), "{context}");
    assert!(context.contains("`kb project describe -`"), "{context}");
    assert!(context.contains("More: `kb help agents project`."), "{context}");
    assert!(
        context.contains(
            "Its role isn't described yet. Before other work, describe it from the README and manifests: \
             `kb project notes -`"
        ),
        "{context}"
    );
}

#[test]
fn entries_link_to_other_repositories_of_the_project_and_show_both_ways() {
    use crate::projects;
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web) = (code.path().join("api/.brain"), code.path().join("web/.brain"));
    for dir in [&api, &web] {
        std::fs::create_dir_all(dir).unwrap();
        projects::register(central.path(), "shop", dir).unwrap();
        projects::write_repo_card(
            dir,
            &projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() },
        )
        .unwrap();
    }
    let open = |dir: &std::path::Path| Brain::open_in(Store::at(dir).unwrap(), central.path()).unwrap();
    let total = open(&api).add(new(Kind::Task, "expose the cart total")).unwrap();
    let mut web_brain = open(&web);
    let cart = web_brain.add(new(Kind::Task, "show the cart total")).unwrap();
    let to_api = |id| vec![RepoLink { repo: "api".into(), id }];
    web_brain.link(cart, &[], &to_api(total)).unwrap();
    assert!(web_brain.entry_text(cart).unwrap().contains("\n- api#1 expose the cart total (todo)\n"));
    // Each logs what its own `- links:` line gained and lost: the other repository's isn't written for it.
    let logged = |brain: &Brain, id| -> Vec<Changed> {
        let task = Brain::open_in(Store::at(brain.store.dir()).unwrap(), central.path()).unwrap();
        task.entry(id).unwrap().activity.iter().map(|a| a.change.clone()).collect()
    };
    let related = |added: &[&str], removed: &[&str]| Changed::Related {
        added: added.iter().map(ToString::to_string).collect(),
        removed: removed.iter().map(ToString::to_string).collect(),
    };
    assert_eq!(logged(&web_brain, cart), [related(&["api#1"], &[])]);
    assert!(open(&api).entry_text(total).unwrap().contains("\n- web#1 show the cart total (todo)\n"), "both ways");

    let error = |result: anyhow::Result<()>| result.unwrap_err().downcast::<ApiError>().unwrap();
    assert_eq!(error(web_brain.link(cart, &[], &to_api(9))), ApiError::NotFoundIn(to_api(9).remove(0)));
    let blog = vec![RepoLink { repo: "blog".into(), id: 1 }];
    assert_eq!(error(web_brain.link(cart, &[], &blog)), ApiError::NoRepo("blog".into()), "not this project's");
    let note = NewEntry { repo_links: to_api(total), ..new(Kind::Note, "totals are in cents") };
    let note = web_brain.add(note).unwrap();
    assert_eq!(web_brain.entry(note).unwrap().repo_links, to_api(total), "add --link takes them too");

    let mut api_brain = open(&api);
    assert!(!api_brain.toggle_repo_link(total, &mut web_brain, cart).unwrap(), "toggling from api unlinks");
    assert!(web_brain.entry(cart).unwrap().repo_links.is_empty(), "from the side that stored it");
    assert!(api_brain.toggle_repo_link(total, &mut web_brain, cart).unwrap(), "and again links, stored in api");
    assert_eq!(api_brain.entry(total).unwrap().repo_links, [RepoLink { repo: "web".into(), id: cart }]);
    assert_eq!(logged(&api_brain, total), [related(&["web#1"], &[])], "only the link it keeps");

    // Deleted by hand in api, it's unlinked once web loads; with api's folder gone for now, links stay.
    web_brain.link(cart, &[], &to_api(total)).unwrap();
    let path = |brain: &Brain, id| brain.entry(id).unwrap().path.clone().unwrap();
    std::fs::remove_file(path(&api_brain, total)).unwrap();
    assert!(open(&web).entry(cart).unwrap().repo_links.is_empty(), "the deleted entry's link is gone");
    assert_eq!(open(&web).entry(note).unwrap().repo_links, [], "the note's too");
    let other = open(&api).add(new(Kind::Task, "another")).unwrap();
    web_brain = open(&web);
    web_brain.link(cart, &[], &to_api(other)).unwrap();
    // An older brain with no `last-id`: below its highest file's id (#2's), a missing entry (#1) was deleted.
    std::fs::remove_file(api.join("last-id")).unwrap();
    let mut gone = web_brain.entry(note).unwrap().clone();
    gone.repo_links = to_api(total);
    Store::at(&web).unwrap().save(&mut gone).unwrap();
    assert_eq!(open(&web).entry(note).unwrap().repo_links, [], "dropped without a last-id too");
    web_brain = open(&web);
    // Neither an entry whose file doesn't parse nor one newer than api's last id, as on a branch from before it,
    // was deleted: links to them stay.
    let mut ahead = web_brain.entry(note).unwrap().clone();
    ahead.repo_links = to_api(99);
    Store::at(&web).unwrap().save(&mut ahead).unwrap();
    std::fs::write(path(&open(&api), other), "not an entry\n").unwrap();
    assert_eq!(open(&web).entry(cart).unwrap().repo_links, to_api(other), "its file is still there");
    assert_eq!(open(&web).entry(note).unwrap().repo_links, to_api(99), "not yet there");
    std::fs::rename(&api, code.path().join("api-away")).unwrap();
    assert_eq!(open(&web).entry(cart).unwrap().repo_links, to_api(other), "kept while api can't be read");
}

#[test]
fn show_is_compact_text() {
    let (mut brain, _dir) = brain();
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Fix login") }).unwrap();
    for _ in 0..4 {
        brain.set_status(task, Status::Parked).unwrap();
        brain.set_status(task, Status::Doing).unwrap();
    }
    brain.add(NewEntry { links: vec![task], ..new(Kind::Decision, "Rotate tokens") }).unwrap();
    let text = brain.entry_text(task).unwrap();
    assert!(text.starts_with(&format!("# #{task} Fix login (doing)\n")), "{text}");
    let tracked =
        ["0m", "<1m"].iter().flat_map(|t| ["0m", "<1m"].map(|r| format!("tracked {t} in 5 sessions, running for {r}")));
    assert!(tracked.into_iter().any(|line| text.contains(&line)), "{text}");
    assert!(text.contains("## History (latest 5 of 9)"), "{text}");
    assert!(text.contains("## Related\n\n- #2 Rotate tokens (decision)"), "{text}");
    assert!(!text.contains("## Description") && !text.contains("## Comments"), "empty sections are left out");
    assert!(!text.contains("## Changes"), "a new entry's links aren't a change: {text}");
    assert!(!text.contains("+0") && !text.contains(":00+"), "no offsets or seconds: {text}");
}

#[test]
fn show_lists_changes_among_the_comments_by_time() {
    let (mut brain, _dir) = brain();
    let id = brain.add(new(Kind::Task, "Fix login")).unwrap();
    let t0 = crate::model::parse_ts("2026-10-16 10:00").unwrap();
    let at = |minutes| t0 + SignedDuration::from_mins(minutes);
    let task = &mut brain.tasks[0];
    task.set_title("Fix the login".into(), at(1), Author::Agent);
    task.set_tags(vec!["ux".into()], at(1), Author::Human);
    task.comments.push(crate::model::Comment::new(at(2), "why".into(), Author::Human));
    task.relate(at(3), Author::Agent, &["shop-api#3".into()], &[]);
    task.set_assigned(&["Ana".into()], at(4), Author::Human);
    let text = brain.entry_text(id).unwrap();
    let thread = "\n## Comments and changes\n\n\
                  - 2026-10-16 10:01 changed the title from \"Fix login\" to \"Fix the login\" (agent)\n\
                  - 2026-10-16 10:01 added the tag #ux\n\n\
                  ### 2026-10-16 10:02\n\nwhy\n\n\
                  - 2026-10-16 10:03 related it to shop-api#3 (agent)\n\
                  - 2026-10-16 10:04 assigned it to @Ana\n";
    assert!(text.contains(thread), "{text}");
    brain.tasks[0].comments.clear();
    assert!(brain.entry_text(id).unwrap().contains("\n## Changes\n\n- 2026-10-16 10:01 changed the title"));

    let json = serde_json::to_value(json::Entry::new(&brain, brain.entry(id).unwrap())).unwrap();
    let fmt_ts = crate::model::fmt_ts;
    let expected = serde_json::json!([
        {"at": fmt_ts(at(1)), "author": "agent", "changed": "title", "from": "Fix login", "to": "Fix the login"},
        {"at": fmt_ts(at(1)), "changed": "tags", "added": ["ux"]},
        {"at": fmt_ts(at(3)), "author": "agent", "changed": "related", "added": ["shop-api#3"]},
        {"at": fmt_ts(at(4)), "changed": "assigned", "added": ["Ana"]},
    ]);
    assert_eq!(json["activity"], expected);
    // `show` lists only the latest changes, as History's (the JSON, every one): an entry's every tag and link toggled
    // would cost an agent each time.
    for minute in 10..20 {
        brain.tasks[0].set_description(minute.to_string(), at(minute), Author::Human);
    }
    let text = brain.entry_text(id).unwrap();
    assert!(text.contains("\n## Changes (latest 10 of 14 changes)\n\n- 2026-10-16 10:10 changed the description\n"));
    assert!(
        !text.contains("changed the title") && !text.contains("added the tag") && !text.contains("related it"),
        "{text}"
    );
}

#[test]
fn json_has_backlinks_and_no_status_for_notes() {
    let (mut brain, _dir) = brain();
    let task = brain.add(new(Kind::Task, "Fix login")).unwrap();
    let note = brain.add(NewEntry { links: vec![task], ..new(Kind::Note, "SSO") }).unwrap();
    let task_json = serde_json::to_value(json::Entry::new(&brain, brain.entry(task).unwrap())).unwrap();
    assert_eq!(task_json["linked_from"], serde_json::json!([note]));
    assert_eq!(task_json["status"], "todo");
    let note_json = serde_json::to_value(json::Entry::new(&brain, brain.entry(note).unwrap())).unwrap();
    assert!(note_json.get("status").is_none());
    for empty in ["linked_from", "comments", "activity", "description", "running"] {
        assert!(note_json.get(empty).is_none(), "{empty} is left out when empty");
    }
}

#[test]
fn agents_ask_propose_and_people_answer() {
    let (mut brain, _dir) = brain();
    brain.author = Author::Agent;
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Cache sessions") }).unwrap();
    let other = brain.add(new(Kind::Task, "Other")).unwrap();
    brain.ask(other, "Which region?").unwrap();
    let decision = brain.propose(task, NewEntry { description: Some("Redis".into()), ..new(Kind::Task, "Use Redis") });
    let decision = decision.unwrap();
    assert_eq!(brain.entry(decision).unwrap().decision, DecisionState::Proposed);
    assert_eq!(brain.entry(decision).unwrap().links, [task]);
    assert_eq!(brain.entry(task).unwrap().status, Status::Parked);
    assert_eq!(line(brain.entry(task).unwrap()), format!("#{task} Cache sessions (parked, waiting for an answer)"));
    assert_eq!(line(brain.entry(decision).unwrap()), format!("#{decision} Use Redis (decision, proposed)"));

    brain.author = Author::Human;
    let error = |r: Result<bool>| r.unwrap_err().downcast::<ApiError>().unwrap();
    assert_eq!(error(brain.resolve(decision, DecisionState::Rejected, " ")), ApiError::Empty("reason"));
    assert_eq!(error(brain.resolve(task, DecisionState::Accepted, "")), ApiError::NotADecision(task, Kind::Task));
    assert!(brain.resolve(decision, DecisionState::Accepted, "").unwrap());
    assert!(!brain.resolve(decision, DecisionState::Accepted, "").unwrap(), "already accepted");
    let answer = &brain.entry(task).unwrap().comments.last().unwrap().body;
    assert_eq!(answer, &format!("Accepted decision #{decision}, Use Redis."));
    assert!(matches!(brain.entry(task).unwrap().asked(), Some(Asked::Answered(_))));
    assert!(matches!(brain.entry(other).unwrap().asked(), Some(Asked::Waiting(_))), "an unrelated task still waits");

    let context = brain.context_markdown();
    let answered = context.find("## Answered: pick these up first").expect(&context);
    assert!(
        answered < context.find("## Tasks: waiting for the user or something outside the board").unwrap(),
        "{context}"
    );
    assert!(context.contains(&format!("- #{other} Other · waiting for an answer\n  question (")), "{context}");
    assert!(context.contains("  answer ("), "{context}");
}

#[test]
fn an_agent_giving_the_users_verdict_answers_the_task_that_asked() {
    let (mut brain, _dir) = brain();
    brain.author = Author::Agent;
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Pick a database") }).unwrap();
    let decision = brain.propose(task, new(Kind::Decision, "Use SQLite")).unwrap();
    // Another task linking the decision, but waiting on a question of its own.
    let other = brain.add(NewEntry { links: vec![decision], ..new(Kind::Task, "Pick a region") }).unwrap();
    brain.ask(other, "Which region?").unwrap();
    // As `kb accept` run by an agent when the user said so in the chat.
    assert!(brain.resolve(decision, DecisionState::Accepted, "user said ok").unwrap());
    assert!(matches!(brain.entry(task).unwrap().asked(), Some(Asked::Answered(_))), "not waiting forever");
    assert!(matches!(brain.entry(other).unwrap().asked(), Some(Asked::Waiting(_))), "its own question still waits");
    // A question that names another repository's entry of that number isn't about this decision.
    let cache = brain.add(new(Kind::Decision, "Use Redis")).unwrap();
    let elsewhere = brain.add(NewEntry { links: vec![cache], ..new(Kind::Task, "Check the web") }).unwrap();
    brain.ask(elsewhere, &format!("Is web#{cache} merged?")).unwrap();
    assert!(brain.resolve(cache, DecisionState::Rejected, "not now").unwrap());
    assert!(matches!(brain.entry(elsewhere).unwrap().asked(), Some(Asked::Waiting(_))), "web#N isn't #N");
    let reread = Store::at(brain.store.dir()).unwrap().load_entries().unwrap().0;
    let task = reread.iter().find(|t| t.id == task).unwrap();
    assert!(matches!(task.asked(), Some(Asked::Answered(_))), "and so from the file");
}

#[test]
fn a_question_a_person_asks_waits_for_an_answer_like_an_agents() {
    let (mut brain, _dir) = brain();
    let task = brain.add(new(Kind::Task, "Pick a region")).unwrap();
    brain.ask(task, "Which region, team?").unwrap();
    assert!(matches!(brain.entry(task).unwrap().asked(), Some(Asked::Waiting(_))), "not its own answer");
    brain.add_comment(task, "eu-west").unwrap();
    assert!(matches!(brain.entry(task).unwrap().asked(), Some(Asked::Answered(_))));
}

#[test]
fn search_says_how_many_more_matched_than_it_lists() {
    use crate::api::text::SEARCH_LIMIT;
    let (mut brain, _dir) = brain();
    for n in 0..SEARCH_LIMIT {
        brain.add(new(Kind::Task, &format!("Login step {n}"))).unwrap();
    }
    let all = brain.search_text("login");
    assert_eq!(all.lines().count(), SEARCH_LIMIT, "exactly the limit, nothing more to say: {all}");
    brain.add(new(Kind::Task, "Login again")).unwrap();
    brain.add(new(Kind::Task, "Login once more")).unwrap();
    let capped = brain.search_text("login");
    assert_eq!(capped.lines().count(), SEARCH_LIMIT + 1, "{capped}");
    assert!(capped.ends_with("- … 2 more: add words or a filter to narrow it down\n"), "{capped}");
}

#[test]
fn a_task_is_blocked_while_any_blocker_isnt_done_and_context_says_so() {
    let (mut brain, _dir) = brain();
    let (a, b, c) = (1, 2, 3);
    for title in ["schema", "api", "ui"] {
        brain.add(new(Kind::Task, title)).unwrap();
    }
    let note = brain.add(new(Kind::Note, "a note")).unwrap();
    assert!(brain.block(c, &[a, b], &[]).unwrap(), "added");
    assert!(!brain.block(c, &[b, a], &[]).unwrap(), "nothing new");
    assert_eq!(brain.entry(c).unwrap().blocked_by, [a, b]);
    assert!(brain.entry(a).unwrap().blocked_by.is_empty(), "only the blocked task says so");
    assert_eq!(brain.blocks(a).iter().map(|t| t.id).collect::<Vec<_>>(), [c]);
    assert_eq!(error(brain.block(c, &[c], &[])), ApiError::SelfBlock(c));
    assert_eq!(error(brain.block(c, &[note], &[])), ApiError::NotBlockable(note, Kind::Note));
    assert_eq!(error(brain.block(note, &[a], &[])), ApiError::NotBlockable(note, Kind::Note));
    assert_eq!(error(brain.block(c, &[99], &[])), ApiError::NotFound(99));
    assert_eq!(error(brain.block(99, &[a], &[])), ApiError::NotFound(99));
    assert_eq!(error(brain.unblock(note, &[a], &[])), ApiError::NotBlockable(note, Kind::Note));
    assert_eq!(error(brain.unblock(99, &[a], &[])), ApiError::NotFound(99));

    let context = brain.context_markdown();
    let blocked = "## Tasks: blocked, not ready\n\n- #3 ui\n  blocked by: #1 schema (todo) · #2 api (todo)\n";
    assert!(context.contains(blocked), "{context}");
    assert!(context.contains("## Tasks: todo\n\n- #2 api\n- #1 schema\n"), "not offered as ready: {context}");

    brain.set_status(a, Status::Done).unwrap();
    let context = brain.context_markdown();
    assert!(context.contains("- #3 ui\n  blocked by: #2 api (todo)\n"), "only what still blocks: {context}");
    assert_eq!(brain.open_blockers(brain.entry(c).unwrap()).len(), 1);
    assert_eq!(brain.blockers(brain.entry(c).unwrap()).len(), 2, "show lists the done one too");
    brain.set_status(b, Status::Done).unwrap();
    let context = brain.context_markdown();
    assert!(!context.contains("blocked") && context.contains("## Tasks: todo\n\n- #3 ui\n"), "{context}");

    // A task already in doing is listed where it is, with what blocks it; done, it isn't blocked any more.
    brain.set_status(a, Status::Todo).unwrap();
    brain.set_status(c, Status::Doing).unwrap();
    assert!(brain.context_markdown().contains("## Tasks: doing\n\n- #3 ui · running"), "kept in its column");
    assert!(brain.context_markdown().contains("\n  blocked by: #1 schema (todo)\n"));
    brain.set_status(c, Status::Done).unwrap();
    assert!(brain.open_blockers(brain.entry(c).unwrap()).is_empty(), "nothing to wait for once done");
    assert!(!brain.context_markdown().contains("blocked by"));

    assert!(brain.unblock(c, &[a], &[]).unwrap());
    assert!(!brain.unblock(c, &[a], &[]).unwrap(), "already free");
    assert_eq!(brain.entry(c).unwrap().blocked_by, [b]);
    let reloaded = Brain::open(Store::at(brain.store.dir()).unwrap()).unwrap();
    assert_eq!(reloaded.entry(c).unwrap().blocked_by, [b], "written to the file");
}

#[test]
fn show_and_json_say_what_blocks_a_task_and_what_it_blocks() {
    let (mut brain, _dir) = brain();
    let first = brain.add(new(Kind::Task, "schema")).unwrap();
    let second = brain.add(new(Kind::Task, "api")).unwrap();
    brain.block(second, &[first], &[]).unwrap();
    let blocked = brain.entry_text(second).unwrap();
    assert!(blocked.contains("\n## Blocked by\n\n- #1 schema (todo)\n"), "{blocked}");
    assert!(!blocked.contains("## Blocks"), "{blocked}");
    let blocking = brain.entry_text(first).unwrap();
    assert!(blocking.contains("\n## Blocks\n\n- #2 api (todo)\n"), "{blocking}");
    assert!(!blocking.contains("## Blocked by"), "{blocking}");

    let json = |brain: &Brain, id| serde_json::to_value(json::Entry::new(brain, brain.entry(id).unwrap())).unwrap();
    let (blocked, blocking) = (json(&brain, second), json(&brain, first));
    assert_eq!((&blocked["blocked_by"], &blocked["blocked"]), (&serde_json::json!([first]), &true.into()));
    assert_eq!(blocking["blocks"], serde_json::json!([second]));
    for empty in ["blocked_by", "repo_blocked_by", "blocked"] {
        assert!(blocking.get(empty).is_none(), "{empty} is left out when empty");
    }
    assert!(blocked.get("blocks").is_none() && blocked.get("repo_blocked_by").is_none());
    brain.set_status(first, Status::Done).unwrap();
    let freed = json(&brain, second);
    assert!(freed.get("blocked").is_none(), "no longer blocked");
    assert_eq!(freed["blocked_by"], serde_json::json!([first]), "though it still names it");
}

#[test]
fn blockers_from_several_other_repositories_are_each_read_from_their_own() {
    use crate::projects;
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let dirs: Vec<_> = ["api", "web", "docs"].iter().map(|name| code.path().join(name).join(".brain")).collect();
    for dir in &dirs {
        std::fs::create_dir_all(dir).unwrap();
        projects::register(central.path(), "shop", dir).unwrap();
        projects::write_repo_card(
            dir,
            &projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() },
        )
        .unwrap();
    }
    let open = |dir: &std::path::Path| Brain::open_in(Store::at(dir).unwrap(), central.path()).unwrap();
    let api = open(&dirs[0]).add(new(Kind::Task, "expose the total")).unwrap();
    let docs = open(&dirs[2]).add(new(Kind::Task, "document the total")).unwrap();
    let mut web = open(&dirs[1]);
    let cart = web.add(new(Kind::Task, "show the total")).unwrap();
    let by = [RepoLink { repo: "api".into(), id: api }, RepoLink { repo: "docs".into(), id: docs }];
    assert!(web.block(cart, &[], &by).unwrap());
    let blockers = web.blockers(web.entry(cart).unwrap());
    let titles: Vec<_> = blockers.iter().map(|b| b.title.clone()).collect();
    assert_eq!(titles, [Some("expose the total".to_string()), Some("document the total".to_string())]);
}

#[test]
fn tasks_are_blocked_by_tasks_of_other_repositories_of_the_project() {
    use crate::projects;
    let (central, code) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (api, web) = (code.path().join("api/.brain"), code.path().join("web/.brain"));
    for dir in [&api, &web] {
        std::fs::create_dir_all(dir).unwrap();
        projects::register(central.path(), "shop", dir).unwrap();
        projects::write_repo_card(
            dir,
            &projects::RepoCard { project: "shop".into(), repo: None, notes: String::new() },
        )
        .unwrap();
    }
    let open = |dir: &std::path::Path| Brain::open_in(Store::at(dir).unwrap(), central.path()).unwrap();
    let total = open(&api).add(new(Kind::Task, "expose the cart total")).unwrap();
    let mut web_brain = open(&web);
    let cart = web_brain.add(new(Kind::Task, "show the cart total")).unwrap();
    let to_api = |id| vec![RepoLink { repo: "api".into(), id }];
    assert!(web_brain.block(cart, &[], &to_api(total)).unwrap());
    assert!(!web_brain.block(cart, &[], &to_api(total)).unwrap(), "once");
    let error = |result: anyhow::Result<bool>| result.unwrap_err().downcast::<ApiError>().unwrap();
    assert_eq!(error(web_brain.block(cart, &[], &to_api(9))), ApiError::NotFoundIn(to_api(9).remove(0)));
    let blog = vec![RepoLink { repo: "blog".into(), id: 1 }];
    assert_eq!(error(web_brain.block(cart, &[], &blog)), ApiError::NoRepo("blog".into()));
    assert_eq!(web_brain.entry(cart).unwrap().repo_blocked_by, to_api(total));

    let context = web_brain.context_markdown();
    let blocked =
        "## Tasks: blocked, not ready\n\n- #1 show the cart total\n  blocked by: api#1 expose the cart total (todo)\n";
    assert!(context.contains(blocked), "{context}");
    let text = web_brain.entry_text(cart).unwrap();
    assert!(text.contains("\n## Blocked by\n\n- api#1 expose the cart total (todo)\n"), "{text}");
    let api_text = open(&api).entry_text(total).unwrap();
    assert!(api_text.contains("\n## Blocks\n\n- web#1 show the cart total (todo)\n"), "{api_text}");
    let blocks = open(&api).repo_blocks(total);
    assert_eq!(blocks.iter().map(|(repo, t)| (repo.as_str(), t.id)).collect::<Vec<_>>(), [("web", cart)]);
    let json = serde_json::to_value(json::Entry::new(&web_brain, web_brain.entry(cart).unwrap())).unwrap();
    assert_eq!((&json["repo_blocked_by"], &json["blocked"]), (&serde_json::json!(["api#1"]), &true.into()));

    // Done there, it blocks no more; unreadable, it still blocks; deleted there, it's dropped on the next load.
    open(&api).set_status(total, Status::Done).unwrap();
    assert!(!web_brain.context_markdown().contains("blocked by"), "done in api");
    assert!(web_brain.entry_text(cart).unwrap().contains("- api#1 expose the cart total (done)\n"));
    open(&api).set_status(total, Status::Todo).unwrap();
    std::fs::rename(&api, code.path().join("api-away")).unwrap();
    let away = web_brain.context_markdown();
    assert!(away.contains("  blocked by: api#1 (can't be read)\n"), "{away}");
    std::fs::rename(code.path().join("api-away"), &api).unwrap();
    let path = open(&api).entry(total).unwrap().path.clone().unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(open(&web).entry(cart).unwrap().repo_blocked_by.is_empty(), "the deleted blocker is dropped");
    assert!(!web_brain.unblock(cart, &[], &to_api(9)).unwrap(), "not blocked by it");
}

#[test]
fn a_task_waiting_on_a_pull_request_is_named_in_context_show_and_json() {
    let (mut brain, _dir) = brain();
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Ship it") }).unwrap();
    let other = brain.add(new(Kind::Task, "Other")).unwrap();
    let url = "https://github.com/o/r/pull/12";
    assert!(
        !brain.context_markdown().contains("waiting on") && !brain.entry_text(task).unwrap().contains("waiting on")
    );
    assert!(brain.set_waits_on(task, Some(url)).unwrap());
    assert!(!brain.set_waits_on(task, Some(url)).unwrap(), "already so");
    let link = format!("[PR #12]({url})");
    let context = brain.context_markdown();
    let reminder = format!(
        "  waiting on {link}: check it with whatever you have; once it's over, \
         `kb done {task}`\n"
    );
    assert!(context.contains(&reminder), "{context}");
    assert_eq!(context.matches("waiting on").count(), 1, "only the task that waits: {context}");
    assert!(brain.entry_text(task).unwrap().contains(&format!("\nwaiting on {link}\n")));
    assert!(!brain.entry_text(other).unwrap().contains("waiting on"));
    let json = |brain: &Brain, id| serde_json::to_value(json::Entry::new(brain, brain.entry(id).unwrap())).unwrap();
    assert_eq!(json(&brain, task)["waits_on"], url);
    assert!(json(&brain, other).get("waits_on").is_none());
    let reloaded = Brain::open(Store::at(brain.store.dir()).unwrap()).unwrap();
    assert_eq!(reloaded.entry(task).unwrap().waits_on.as_deref(), Some(url), "it's saved");

    brain.set_status(task, Status::Done).unwrap();
    assert!(!brain.context_markdown().contains("waiting on"), "done, it waits for nothing");
    assert!(json(&brain, task).get("waits_on").is_none());
    brain.set_status(task, Status::Doing).unwrap();
    assert!(brain.set_waits_on(task, None).unwrap());
    assert!(!brain.set_waits_on(task, None).unwrap(), "already so");
    assert!(!brain.context_markdown().contains("waiting on"));
    let reloaded = Brain::open(Store::at(brain.store.dir()).unwrap()).unwrap();
    assert_eq!(reloaded.entry(task).unwrap().waits_on, None, "and cleared on disk");
}

#[test]
fn only_a_task_can_wait_and_only_on_a_url() {
    let (mut brain, _dir) = brain();
    let task = brain.add(new(Kind::Task, "Ship it")).unwrap();
    let note = brain.add(new(Kind::Note, "Fact")).unwrap();
    assert!(brain.set_waits_on(note, Some("https://x.io/pull/1")).is_err());
    assert!(brain.set_waits_on(task, Some("PR 12")).is_err());
    assert!(brain.set_waits_on(99, None).is_err());
    assert_eq!(brain.entry(task).unwrap().waits_on, None);
}

/// A note made `days` ago.
fn old_note(brain: &mut Brain, title: &str, days: i64) -> u32 {
    let id = brain.add(new(Kind::Note, title)).unwrap();
    let task = brain.tasks.iter_mut().find(|t| t.id == id).unwrap();
    // At noon, whole days back on the calendar, whatever the clock changes in between.
    let day = crate::model::today().checked_sub(jiff::Span::new().days(days)).unwrap();
    task.created = crate::model::local_moment(day.at(12, 0, 0, 0)).unwrap();
    id
}

#[test]
fn context_leaves_retired_notes_out_and_marks_the_ones_not_reviewed_for_90_days() {
    let (mut brain, _dir) = brain();
    let today = crate::model::today();
    // Made at the same moment as now, so the days are whole: 90 days is the last one a note holds.
    let fresh = old_note(&mut brain, "Fresh", 90);
    let stale = old_note(&mut brain, "Stale", 91);
    let reviewed = old_note(&mut brain, "Reviewed", 200);
    brain.tasks.iter_mut().find(|t| t.id == reviewed).unwrap().reviewed =
        today.checked_sub(jiff::Span::new().days(3)).ok();
    let retired = old_note(&mut brain, "Retired", 0);
    brain.retire(retired, None).unwrap();
    let context = brain.context_markdown();
    let notes = context.split("## Notes\n\n").nth(1).unwrap();
    let since = brain.entry(stale).unwrap().fresh_since();
    assert!(notes.contains(&format!("- #{stale} Stale · not reviewed since {since}\n")), "{notes}");
    assert!(notes.contains(&format!("- #{fresh} Fresh\n")), "{notes}");
    assert!(notes.contains(&format!("- #{reviewed} Reviewed\n")), "{notes}");
    assert!(!notes.contains("Retired"), "{notes}");
    assert_eq!(notes.matches("not reviewed").count(), 1, "{notes}");
}

#[test]
fn context_points_to_a_help_topic_only_where_it_applies() {
    let (mut brain, _dir) = brain();
    let pointer = |brain: &Brain| brain.context_markdown().lines().find(|l| l.starts_with("More: ")).map(String::from);
    assert_eq!(pointer(&brain), None, "an empty brain has nothing to point to");

    old_note(&mut brain, "Fresh", 10);
    brain.add(new(Kind::Task, "Plain task")).unwrap();
    assert_eq!(pointer(&brain), None, "a fresh note and a task nobody asked about");

    old_note(&mut brain, "Stale", 120);
    let said = pointer(&brain).unwrap();
    assert!(said.starts_with("More: `kb help agents TOPIC`: notes (") && said.ends_with(")."), "{said}");
    assert!(!said.contains("waiting"), "{said}");

    let asked = brain.add(new(Kind::Task, "Pick a region")).unwrap();
    brain.ask(asked, "Which region?").unwrap();
    let said = pointer(&brain).unwrap();
    assert!(said.contains("notes (") && said.contains("; waiting ("), "{said}");

    let stale = brain.tasks.iter().find(|t| t.title == "Stale").unwrap().id;
    brain.retire(stale, None).unwrap();
    let said = pointer(&brain).unwrap();
    assert!(!said.contains("notes") && said.contains("waiting ("), "retired notes aren't to review: {said}");
}

#[test]
fn context_lists_no_retired_note_under_a_task_in_progress() {
    let (mut brain, _dir) = brain();
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Fix login") }).unwrap();
    let kept = brain.add(NewEntry { links: vec![task], ..new(Kind::Note, "kept") }).unwrap();
    let gone = brain.add(NewEntry { links: vec![task], ..new(Kind::Note, "gone") }).unwrap();
    brain.retire(gone, None).unwrap();
    let context = brain.context_markdown();
    assert!(context.contains(&format!("  related: #{kept} kept\n")), "{context}");
    assert!(!context.contains("gone"), "{context}");
}

#[test]
fn show_and_search_say_what_review_and_retirement_made_of_a_note() {
    let (mut brain, _dir) = brain();
    let note = old_note(&mut brain, "Redis port", 100);
    let since = brain.entry(note).unwrap().fresh_since();
    let text = brain.entry_text(note).unwrap();
    assert!(text.contains(&format!(" · not reviewed since {since}\n")), "{text}");
    assert!(!text.contains("reviewed 20") && !text.contains("retired 20"), "{text}");
    brain.review(note).unwrap();
    let today = crate::model::today();
    let text = brain.entry_text(note).unwrap();
    assert!(text.contains(&format!(" · reviewed {today}\n")) && !text.contains("not reviewed"), "{text}");
    assert_eq!(line(brain.entry(note).unwrap()), format!("#{note} Redis port (note)"));
    brain.replace(note, new(Kind::Note, "Redis port 6380")).unwrap();
    let text = brain.entry_text(note).unwrap();
    assert!(text.contains(&format!(" · retired {today} · replaced by #2\n")), "{text}");
    assert_eq!(line(brain.entry(note).unwrap()), format!("#{note} Redis port (note, retired)"));
    assert!(brain.search_text("redis").contains(&format!("- #{note} Redis port (note, retired)\n")));
}

#[test]
fn json_carries_review_retirement_replacement_and_staleness() {
    let (mut brain, _dir) = brain();
    let note = old_note(&mut brain, "Redis port", 100);
    let json = |brain: &Brain, id| serde_json::to_value(json::Entry::new(brain, brain.entry(id).unwrap())).unwrap();
    let before = json(&brain, note);
    let since = brain.entry(note).unwrap().fresh_since().to_string();
    assert_eq!(before["stale_since"], since.as_str());
    for key in ["reviewed", "retired", "replaced_by"] {
        assert!(before.get(key).is_none(), "{key} is left out when empty");
    }
    brain.review(note).unwrap();
    let today = crate::model::today().to_string();
    let reviewed = json(&brain, note);
    assert_eq!(reviewed["reviewed"], today.as_str());
    assert!(reviewed.get("stale_since").is_none());
    let new = brain.replace(note, new(Kind::Note, "Redis port 6380")).unwrap();
    let retired = json(&brain, note);
    assert_eq!(
        (retired["retired"].as_str(), retired["replaced_by"].as_u64()),
        (Some(today.as_str()), Some(new.into()))
    );
    let summary = serde_json::to_value(json::Summary::new(brain.entry(note).unwrap(), false)).unwrap();
    assert_eq!(summary["retired"], today.as_str());
    let summary = serde_json::to_value(json::Summary::new(brain.entry(new).unwrap(), false)).unwrap();
    assert!(summary.get("retired").is_none());
}

#[test]
fn archived_tasks_are_out_of_the_context_but_found_and_marked() {
    let (mut brain, _dir) = brain();
    let old = brain.add(new(Kind::Task, "Shipped parser")).unwrap();
    let lately = brain.add(new(Kind::Task, "Shipped lexer")).unwrap();
    brain.set_status(old, Status::Done).unwrap();
    brain.set_status(lately, Status::Done).unwrap();
    brain.archive(&[old]).unwrap();
    let context = brain.context_markdown();
    assert!(context.contains("Shipped lexer") && !context.contains("Shipped parser"), "{context}");
    assert_eq!(line(brain.entry(old).unwrap()), format!("#{old} Shipped parser (done, archived)"));
    assert_eq!(line(brain.entry(lately).unwrap()), format!("#{lately} Shipped lexer (done)"));
    let found = brain.search_text("shipped");
    assert!(found.contains(&format!("- #{old} Shipped parser (done, archived)")), "{found}");
    assert!(found.contains(&format!("- #{lately} Shipped lexer (done)\n")), "{found}");
    let shown = brain.entry_text(old).unwrap();
    assert!(shown.starts_with(&format!("# #{old} Shipped parser (done, archived)")), "{shown}");
    assert!(brain.entry_text(lately).unwrap().starts_with(&format!("# #{lately} Shipped lexer (done)\n")));
    let json = serde_json::to_value(json::Entry::new(&brain, brain.entry(old).unwrap())).unwrap();
    assert_eq!(json["archived"], true);
    let json = serde_json::to_value(json::Entry::new(&brain, brain.entry(lately).unwrap())).unwrap();
    assert!(json.get("archived").is_none());
    let summary = |id, archived| serde_json::to_value(json::Summary::new(brain.entry(id).unwrap(), archived)).unwrap();
    assert_eq!(summary(old, true)["archived"], true);
    assert!(summary(old, false).get("archived").is_none());
}

#[test]
fn archived_by_age_is_marked_by_the_brain_not_the_plain_line() {
    let (mut brain, _dir) = brain();
    let id = brain.add(new(Kind::Task, "Old news")).unwrap();
    brain.set_status(id, Status::Done).unwrap();
    brain.tasks[0].history[0].at = now() - SignedDuration::from_hours(48);
    brain.tasks[0].created = brain.tasks[0].history[0].at;
    brain.set_archive_after(Some(SignedDuration::from_hours(24))).unwrap();
    assert_eq!(brain.line_of(brain.entry(id).unwrap()), format!("#{id} Old news (done, archived)"));
    assert_eq!(line(brain.entry(id).unwrap()), format!("#{id} Old news (done)"), "the plain line knows no setting");
    assert!(!brain.context_markdown().contains("Old news"));
    assert!(brain.search_text("old news").contains("(done, archived)"));
}

#[test]
fn people_show_in_lines_context_json_and_comments_and_filter_a_search() {
    let (mut brain, _dir) = brain();
    let fix = NewEntry { assigned: vec!["Ana".into(), "bo".into()], tags: vec!["ux".into()], ..new(Kind::Task, "Fix") };
    let fix = brain.add(fix).unwrap();
    let docs = brain.add(NewEntry { assigned: vec!["carl".into()], ..new(Kind::Task, "Docs") }).unwrap();
    let nobody = brain.add(new(Kind::Task, "Plain")).unwrap();
    brain.set_status(fix, Status::Doing).unwrap();
    brain.add_comment_as(fix, "on it", "Ana").unwrap();
    brain.add_comment(fix, "no one").unwrap();

    assert_eq!(line(brain.entry(fix).unwrap()), "#1 Fix (doing) #ux @Ana @bo");
    assert_eq!(line(brain.entry(nobody).unwrap()), "#3 Plain (todo)");
    let text = brain.entry_text(fix).unwrap();
    assert!(text.contains("\n### ") && text.contains(" · as Ana\n\non it"), "{text}");
    assert_eq!(text.matches(" · as ").count(), 1, "only the one that speaks for someone: {text}");
    let context = brain.context_markdown();
    assert!(context.contains("- #1 Fix #ux @Ana @bo · running"), "{context}");
    assert!(context.contains("- #2 Docs @carl\n"), "{context}");

    let json = serde_json::to_value(json::Entry::new(&brain, brain.entry(fix).unwrap())).unwrap();
    assert_eq!(json["assigned"], serde_json::json!(["Ana", "bo"]));
    assert_eq!(json["comments"][0]["as"], "Ana");
    assert!(json["comments"][1].get("as").is_none(), "left out for none");
    let plain = serde_json::to_value(json::Entry::new(&brain, brain.entry(nobody).unwrap())).unwrap();
    assert!(plain.get("assigned").is_none());
    let summary = serde_json::to_value(json::Summary::new(brain.entry(docs).unwrap(), false)).unwrap();
    assert_eq!(summary["assigned"], serde_json::json!(["carl"]));
    let summary = serde_json::to_value(json::Summary::new(brain.entry(nobody).unwrap(), false)).unwrap();
    assert!(summary.get("assigned").is_none());

    let ids = |assigned: &str, query: &str| {
        let filter = SearchFilter { assigned: Some(assigned.into()), ..SearchFilter::default() };
        brain.search_with(query, &filter).iter().map(|t| t.id).collect::<Vec<_>>()
    };
    assert_eq!(ids("ANA", ""), [fix]);
    assert_eq!(ids("bo", "fix"), [fix]);
    assert_eq!(ids("bo", "docs"), [0; 0], "both conditions");
    assert_eq!(ids("carl", ""), [docs]);
    assert_eq!(ids("dan", ""), [0; 0]);
    assert!(!SearchFilter { assigned: Some("ana".into()), ..SearchFilter::default() }.is_empty());
}

#[test]
fn context_marks_a_task_in_doing_with_no_comment_for_four_hours() {
    let (mut brain, _dir) = brain();
    let quiet = brain.add(NewEntry { start: true, ..new(Kind::Task, "Gone quiet") }).unwrap();
    let heard = brain.add(NewEntry { start: true, ..new(Kind::Task, "Heard from") }).unwrap();
    let parked = brain.add(new(Kind::Task, "Parked long ago")).unwrap();
    brain.set_status(parked, Status::Parked).unwrap();
    let ago = |hours| now() - SignedDuration::from_hours(hours);
    for task in &mut brain.tasks {
        match task.id {
            id if id == quiet => task.history[0].at = ago(5),
            id if id == heard => {
                task.history[0].at = ago(9);
                task.comments.push(crate::model::Comment {
                    created: ago(1),
                    edited: None,
                    body: "still at it".into(),
                    author: Author::Agent,
                    by: None,
                    question: false,
                    answer: false,
                    unknown: Vec::new(),
                });
            }
            _ => task.history[0].at = ago(30),
        }
    }
    let context = brain.context_markdown();
    let line_of = |title: &str| context.lines().find(|l| l.contains(title)).unwrap().to_string();
    assert!(line_of("Gone quiet").contains(" · no comment for 5h"), "{context}");
    assert!(!line_of("Heard from").contains("no comment"), "{context}");
    assert!(!line_of("Parked long ago").contains("no comment"), "{context}");
}

#[test]
fn context_names_the_boards_users_when_it_has_a_list() {
    let (mut brain, _dir) = brain();
    brain.add(NewEntry { assigned: vec!["Zoe".into()], ..new(Kind::Task, "Fix") }).unwrap();
    let users = vec!["ana".to_string(), "Bo".to_string()];
    let context = brain.context_markdown_with(Some(&users));
    assert!(context.contains("Users of this board: ana, Bo (use these spellings"), "{context}");
    assert!(!context.contains("Zoe") || !context.contains("People on this board"), "{context}");
    assert!(!brain.context_markdown_with(Some(&[])).contains("of this board"), "an empty list says nothing");
}

#[test]
fn context_puts_what_waits_on_someone_before_the_backlog_and_says_the_hooks_in_a_line() {
    let (mut brain, _dir) = brain();
    brain.author = Author::Agent;
    let todo = brain.add(new(Kind::Task, "Backlog item")).unwrap();
    let asked = brain.add(new(Kind::Task, "Pick a region")).unwrap();
    brain.ask(asked, "Which region?").unwrap();
    let parked = brain.add(NewEntry { start: true, ..new(Kind::Task, "Half done") }).unwrap();
    brain.set_status(parked, Status::Parked).unwrap();
    let pr = brain.add(NewEntry { start: true, ..new(Kind::Task, "Ship it") }).unwrap();
    brain.set_status(pr, Status::Parked).unwrap();
    brain.set_waits_on(pr, Some("https://github.com/o/r/pull/12")).unwrap();
    let doing = brain.add(NewEntry { start: true, ..new(Kind::Task, "Working now") }).unwrap();
    let done = brain.add(new(Kind::Task, "Finished")).unwrap();
    brain.set_status(done, Status::Done).unwrap();
    let context = brain.context_markdown();
    let at = |title: &str| context.find(title).unwrap_or_else(|| panic!("{title}: {context}"));
    let (doing_at, wait_at, parked_at, todo_at, done_at) = (
        at("## Tasks: doing"),
        at("## Tasks: waiting for the user or something outside the board"),
        at("## Tasks: parked"),
        at("## Tasks: todo"),
        at("## Tasks: done lately"),
    );
    assert!(doing_at < wait_at && wait_at < parked_at && parked_at < todo_at && todo_at < done_at, "{context}");
    assert!(
        context[wait_at..parked_at].contains("Pick a region") && context[wait_at..parked_at].contains("Ship it"),
        "{context}"
    );
    assert!(
        context[parked_at..todo_at].contains("Half done") && !context[parked_at..todo_at].contains("Pick a region"),
        "{context}"
    );
    assert!(context[doing_at..wait_at].contains(&format!("#{doing} Working now")), "{context}");
    assert!(context[todo_at..done_at].contains(&format!("#{todo} Backlog item")), "{context}");
    let first = context.lines().nth(2).unwrap();
    assert!(first.starts_with("Hooks refuse file edits, history-changing git commands and shell writes"), "{first}");
    assert!(
        first.contains("`kb add --start TITLE`")
            && first.contains("`kb` commands are never refused, except the user's own"),
        "{first}"
    );
}

#[test]
fn context_says_a_proposed_decision_is_not_in_force_only_where_one_is_listed() {
    let (mut brain, _dir) = brain();
    let hint = "- A proposed decision is not in force until the user accepts it.\n";
    brain.add(new(Kind::Decision, "Accepted one")).unwrap();
    assert!(!brain.context_markdown().contains("not in force"), "no proposal, no hint");
    let task = brain.add(new(Kind::Task, "Fix login")).unwrap();
    brain.propose(task, new(Kind::Decision, "Use Redis")).unwrap();
    let context = brain.context_markdown();
    assert!(context.contains(hint), "{context}");
    assert!(context.contains("Use Redis · proposed\n"), "{context}");
    assert!(context.find("Use Redis").unwrap() < context.find(hint).unwrap(), "after the list: {context}");
}

#[test]
fn context_has_no_special_notes_section_while_a_task_awaits() {
    let (mut brain, _dir) = brain();
    brain.add(NewEntry { tags: vec!["ci".into()], ..new(Kind::Note, "macOS fails at 15m2s") }).unwrap();
    brain.add(new(Kind::Note, "Other note")).unwrap();
    let task = brain.add(NewEntry { start: true, ..new(Kind::Task, "Ship it") }).unwrap();
    brain.set_waits_on(task, Some("https://github.com/o/r/pull/12")).unwrap();
    let context = brain.context_markdown();
    assert!(!context.contains("Notes: #ci"), "{context}");
    assert!(context.contains("## Notes\n\n- #2 Other note\n- #1 macOS fails"), "{context}");
    assert!(context.contains("More: `kb help agents TOPIC`: waiting (a task awaiting something outside the board)"));
}

#[test]
fn context_points_to_the_topic_of_what_it_shows() {
    let (mut brain, _dir) = brain();
    let pointer = |brain: &Brain| brain.context_markdown().lines().find(|l| l.starts_with("More: ")).map(String::from);
    let topics = |brain: &Brain| pointer(brain).unwrap_or_default();

    // A decision: the topic for choosing between approaches.
    brain.add(new(Kind::Decision, "Use Redis")).unwrap();
    assert_eq!(
        pointer(&brain).unwrap(),
        "More: `kb help agents TOPIC`: decisions (earlier ones; a choice that isn't yours to make)."
    );

    // Tags and people on open tasks.
    let tagged = brain.add(NewEntry { tags: vec!["auth".into()], ..new(Kind::Task, "Tagged") }).unwrap();
    assert!(topics(&brain).ends_with("; tags (reuse the board's)."), "{}", topics(&brain));
    let assigned = brain.add(NewEntry { assigned: vec!["ana".into()], ..new(Kind::Task, "Ana's") }).unwrap();
    assert!(topics(&brain).contains("; people (a task assigned to someone isn't yours); tags ("), "{}", topics(&brain));

    // A blocked task, while what blocks it isn't done.
    assert!(brain.block(assigned, &[tagged], &[]).unwrap());
    assert!(topics(&brain).contains("dependencies (a task blocked by others); decisions ("), "{}", topics(&brain));
    brain.set_status(tagged, Status::Done).unwrap();
    assert!(!topics(&brain).contains("dependencies"), "nothing blocks it now: {}", topics(&brain));
    assert!(!topics(&brain).contains("tags"), "the tagged task is done: {}", topics(&brain));
    brain.set_status(assigned, Status::Done).unwrap();
    assert!(!topics(&brain).contains("people"), "the assigned task is done: {}", topics(&brain));
}
