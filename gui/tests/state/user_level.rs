use super::*;
use kanbrain_core::cli::user_level::Homes;

/// The agents' folders in a scratch `home`, and the app's state folder `state` the app remembers a no in.
struct Agents {
    home: TempDir,
    state: TempDir,
}

impl Agents {
    /// Folders for `board`, with a state folder, as the app has; Codex's exists too.
    fn at(board: &mut Board) -> Self {
        let (home, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::create_dir_all(home.path().join("codex")).unwrap();
        crate::remembered::remember_in(state.path());
        board.user_level_homes =
            Some(Homes { claude: home.path().join("claude"), codex: Some(home.path().join("codex")) });
        Self { home, state }
    }

    fn claude_md(&self) -> PathBuf {
        self.home.path().join("claude/CLAUDE.md")
    }

    fn written(&self) -> bool {
        self.claude_md().exists()
            || self.home.path().join("claude/settings.json").exists()
            || self.home.path().join("codex/AGENTS.md").exists()
            || self.home.path().join("codex/hooks.json").exists()
    }

    fn declined(&self) -> bool {
        self.state.path().join("user-level-declined").is_file()
    }
}

fn commands(board: &Board) -> Vec<&'static str> {
    board.commands(&Picker::default()).iter().map(|c| c.does).collect()
}

fn has(rows: &[&str], start: &str) -> bool {
    rows.iter().any(|row| row.starts_with(start))
}

fn open_dialog(board: &mut Board, code: &TempDir, name: &str) -> PathBuf {
    let dir = code.path().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    board.name_project(dir.clone(), None);
    dir
}

fn ctrl(board: &mut Board, c: char) {
    board.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    board.input_done();
}

fn box_of(board: &Board) -> Option<bool> {
    let Mode::AddProject(add) = &board.mode else { panic!("the dialog is open") };
    add.user_level
}

#[test]
fn the_add_project_box_is_offered_only_while_not_set_up_nor_declined() {
    let (central, code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    // Without the agents' folders (no home), or a state folder to remember a no in: not offered.
    open_dialog(&mut board, &code, "none");
    assert_eq!(box_of(&board), None);
    let agents = Agents::at(&mut board);
    open_dialog(&mut board, &code, "one");
    assert_eq!(box_of(&board), Some(false), "unchecked to begin with");
    // Declined before: not offered.
    kanbrain_core::cli::user_level::decline(agents.state.path()).unwrap();
    open_dialog(&mut board, &code, "two");
    assert_eq!(box_of(&board), None);
    // Set up: not offered either.
    std::fs::remove_file(agents.state.path().join("user-level-declined")).unwrap();
    board.set_up_user_level();
    open_dialog(&mut board, &code, "three");
    assert_eq!(box_of(&board), None);
    // No state folder: not offered.
    kanbrain_core::cli::user_level::deinit(board.user_level_homes.as_ref().unwrap()).unwrap();
    crate::remembered::forget_folder();
    open_dialog(&mut board, &code, "four");
    assert_eq!(box_of(&board), None);
}

#[test]
fn ctrl_u_checks_the_box_and_typing_u_names_the_project() {
    let (central, code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    let _agents = Agents::at(&mut board);
    open_dialog(&mut board, &code, "notes");
    ctrl(&mut board, 'u');
    assert_eq!(box_of(&board), Some(true));
    ctrl(&mut board, 'u');
    assert_eq!(box_of(&board), Some(false));
    press(&mut board, KeyCode::Char('u'));
    let Mode::AddProject(add) = &board.mode else { panic!("still open") };
    assert_eq!(add.picker.search.text(), "u", "a plain u is typed");
    assert_eq!(add.user_level, Some(false));
    // Where it isn't offered, ctrl+u is nothing and the dialog carries on.
    board.user_level_homes = None;
    open_dialog(&mut board, &code, "plain");
    ctrl(&mut board, 'u');
    assert_eq!(box_of(&board), None);
}

#[test]
fn adding_a_project_with_the_box_checked_sets_up_the_agents_and_unchecked_writes_nothing() {
    let (central, code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    let agents = Agents::at(&mut board);
    let first = open_dialog(&mut board, &code, "first");
    press(&mut board, KeyCode::Enter);
    assert!(first.join(".brain").is_dir());
    assert!(!agents.written(), "unchecked: nothing at user level");
    assert!(!agents.declined(), "and unchecked isn't a no");
    assert!(!board.message().unwrap().contains("user level") && !board.message().unwrap().contains("all your agents"));

    let second = open_dialog(&mut board, &code, "second");
    ctrl(&mut board, 'u');
    press(&mut board, KeyCode::Enter);
    assert!(second.join(".brain").is_dir(), "the project is added");
    assert!(std::fs::read_to_string(agents.claude_md()).unwrap().contains("kanbrain-user:start"));
    assert!(
        agents.home.path().join("codex/AGENTS.md").is_file() && agents.home.path().join("codex/hooks.json").is_file()
    );
    let said = board.message().unwrap();
    assert!(
        said.starts_with("added project second;") && said.contains("kanbrain is set up for all your agents"),
        "{said}"
    );
    assert_eq!(board.user_level_installed(), Some(true));
}

#[test]
fn a_click_on_the_box_checks_it() {
    let (central, code) = projects();
    let mut board = Board::open(central.path(), None).unwrap();
    let _agents = Agents::at(&mut board);
    open_dialog(&mut board, &code, "notes");
    board.key_add_project_user_level();
    assert_eq!(box_of(&board), Some(true));
    board.key_add_project_user_level();
    assert_eq!(box_of(&board), Some(false));
}

#[test]
fn the_palette_sets_up_and_removes_the_user_level_by_state() {
    let mut f = Fixture::new(&["a"]);
    // No agents' folders: neither.
    let rows = commands(&f.board);
    assert!(!has(&rows, "Set up agents at user level") && !has(&rows, "Remove user-level setup"), "{rows:?}");
    let agents = Agents::at(&mut f.board);
    let rows = commands(&f.board);
    assert!(has(&rows, "Set up agents at user level") && !has(&rows, "Remove user-level setup"), "{rows:?}");
    // Declined, it's still there to choose: the palette is the person asking.
    kanbrain_core::cli::user_level::decline(agents.state.path()).unwrap();
    assert!(has(&commands(&f.board), "Set up agents at user level"));
    let index = f.board.commands(&Picker::default()).iter().position(|c| c.does.starts_with("Set up agents")).unwrap();
    f.board.open_palette();
    f.board.choose_command(index);
    assert!(matches!(f.board.mode, Mode::Normal));
    assert!(std::fs::read_to_string(agents.claude_md()).unwrap().contains("kanbrain-user:start"));
    assert!(
        f.board.message().unwrap().starts_with("kanbrain is set up for all your agents"),
        "{:?}",
        f.board.message()
    );
    let rows = commands(&f.board);
    assert!(!has(&rows, "Set up agents at user level") && has(&rows, "Remove user-level setup"), "{rows:?}");
    // Remove.
    let index =
        f.board.commands(&Picker::default()).iter().position(|c| c.does.starts_with("Remove user-level")).unwrap();
    f.board.open_palette();
    f.board.choose_command(index);
    assert!(!agents.written(), "everything it wrote is out");
    assert!(f.board.message().unwrap().contains("removed"), "{:?}", f.board.message());
    assert!(agents.declined(), "taken out by hand: no more offers");
    assert!(has(&commands(&f.board), "Set up agents at user level"));
}

#[test]
fn update_asks_once_about_the_user_level_and_a_no_is_remembered() {
    let mut f = Fixture::new(&["a"]);
    let agents = Agents::at(&mut f.board);
    f.board.available = Some("9.0.0".into());
    f.shift(KeyCode::Char('U'));
    assert!(matches!(f.board.mode, Mode::Confirm(Confirm::UserLevel)), "asked first");
    f.press(KeyCode::Char('x'));
    assert!(matches!(f.board.mode, Mode::Confirm(Confirm::UserLevel)), "another key keeps the question");
    assert!(!agents.declined());
    f.press(KeyCode::Esc);
    assert!(matches!(f.board.mode, Mode::Confirm(Confirm::Update)), "then the update's own");
    assert!(agents.declined() && !agents.written(), "a no: remembered, nothing written");
    f.press(KeyCode::Esc);
    assert!(matches!(f.board.mode, Mode::Normal) && f.board.request.is_none(), "the update's cancel still cancels");
    // Never again.
    f.shift(KeyCode::Char('U'));
    assert!(matches!(f.board.mode, Mode::Confirm(Confirm::Update)));
    f.press(KeyCode::Char('y'));
    assert_eq!(f.board.request.take(), Some(Request::Update));
}

#[test]
fn n_is_a_no_too_and_y_or_enter_set_it_up_before_the_update() {
    for yes in [KeyCode::Char('y'), KeyCode::Enter] {
        let mut f = Fixture::new(&["a"]);
        let agents = Agents::at(&mut f.board);
        f.board.available = Some("9.0.0".into());
        f.shift(KeyCode::Char('U'));
        f.press(yes);
        assert!(matches!(f.board.mode, Mode::Confirm(Confirm::Update)), "{yes:?}");
        assert!(std::fs::read_to_string(agents.claude_md()).unwrap().contains("kanbrain-user:start"));
        assert!(!agents.declined(), "a yes isn't remembered as a no");
        f.press(KeyCode::Char('y'));
        assert_eq!(f.board.request.take(), Some(Request::Update));
    }
    let mut f = Fixture::new(&["a"]);
    let agents = Agents::at(&mut f.board);
    f.board.available = Some("9.0.0".into());
    f.shift(KeyCode::Char('U'));
    f.press(KeyCode::Char('n'));
    assert!(matches!(f.board.mode, Mode::Confirm(Confirm::Update)) && agents.declined() && !agents.written());
}

#[test]
fn update_doesnt_ask_when_set_up_declined_unknown_or_an_agent_works() {
    let mut f = Fixture::new(&["a"]);
    f.board.available = Some("9.0.0".into());
    // No agents' folders.
    f.shift(KeyCode::Char('U'));
    assert!(matches!(f.board.mode, Mode::Confirm(Confirm::Update)), "no folders, no question");
    f.press(KeyCode::Esc);
    let agents = Agents::at(&mut f.board);
    // Set up.
    f.board.set_up_user_level();
    f.shift(KeyCode::Char('U'));
    assert!(matches!(f.board.mode, Mode::Confirm(Confirm::Update)), "set up");
    f.press(KeyCode::Esc);
    // An agent at work: refused before any question.
    f.board.remove_user_level();
    std::fs::remove_file(agents.state.path().join("user-level-declined")).unwrap();
    f.board.brain_mut(0).author = Author::Agent;
    f.board.brain_mut(0).set_status(1, Status::Doing).unwrap();
    f.shift(KeyCode::Char('U'));
    assert!(matches!(f.board.mode, Mode::Normal), "not asked");
    assert!(f.board.message().unwrap().contains("can't update to 9.0.0 yet"));
    assert!(!agents.written() && !agents.declined());
}
