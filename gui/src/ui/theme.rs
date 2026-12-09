//! Colors, sizes and text styles.
//!
//! [`Line`] is a row of [`Span`]s, for text mixing styles (a history entry, a field with its cursor),
//! and becomes one [`StyledText`] (wrapping as a whole) when drawn.

use gpui::{FontStyle, FontWeight, HighlightStyle, SharedString, StrikethroughStyle, StyledText, px, rgb};
use kanbrain_core::model::{Author, Kind, Status, Task};

/// Window background.
pub const BG: u32 = 0x1b_1c21;
/// Panels, toolbars and cards.
pub const SURFACE: u32 = 0x23_252c;
/// Dialogs.
pub const POPUP: u32 = 0x28_2a32;
/// Text fields and the text editor.
pub const INPUT: u32 = 0x18_191e;
/// A hovered row or button.
pub const HOVER: u32 = 0x2e_313b;
/// Normal text.
pub const TEXT: u32 = 0xe3_e5ea;
/// Secondary text.
pub const DIM: u32 = 0x8b_919e;
/// Primary buttons, focused fields, selected items.
pub const ACCENT: u32 = 0x5b_8def;
/// A hovered primary button.
pub const ACCENT_HOVER: u32 = 0x74_a0f5;
/// Text on accent-colored backgrounds.
pub const ON_ACCENT: u32 = 0xff_ffff;
/// Doing.
pub const GREEN: u32 = 0x98_c379;
/// Parked and status bar messages.
pub const YELLOW: u32 = 0xe5_c07b;
/// Deleting.
pub const RED: u32 = 0xe0_6c75;
/// Notes.
pub const CYAN: u32 = 0x56_b6c2;
/// Decisions.
pub const PURPLE: u32 = 0xc6_78dd;
/// People: the `@name` chip, and a running task an agent works on that is assigned to a person.
pub const PERSON: u32 = PURPLE;
/// A hovered delete button.
pub const RED_HOVER: u32 = 0xe8_8890;
/// Borders and dividers.
pub const BORDER: u32 = 0x35_3945;
/// Background of the selected row.
pub const SELECTED: u32 = 0x2a_3650;
/// Background of selected text in a field or the text editor.
pub const SELECTION: u32 = 0x34_4f80;

/// Font of the whole window.
pub const UI_FONT: &str = ".SystemUIFont";
/// Font of the text editor, where descriptions and comments are written in markdown.
pub const EDITOR_FONT: &str = "Lilex";

/// How a piece of text looks. `None` colors inherit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    /// Text color.
    pub fg: Option<u32>,
    /// Background color.
    pub bg: Option<u32>,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Struck through.
    pub strike: bool,
}

impl Style {
    /// No styling.
    pub const fn new() -> Self {
        Self { fg: None, bg: None, bold: false, italic: false, strike: false }
    }

    /// With text color `fg`.
    pub const fn fg(self, fg: u32) -> Self {
        Self { fg: Some(fg), ..self }
    }

    /// With background `bg`.
    pub const fn bg(self, bg: u32) -> Self {
        Self { bg: Some(bg), ..self }
    }

    /// Bold.
    pub const fn bold(self) -> Self {
        Self { bold: true, ..self }
    }

    /// Italic.
    pub const fn italic(self) -> Self {
        Self { italic: true, ..self }
    }

    /// Struck through.
    pub const fn strike(self) -> Self {
        Self { strike: true, ..self }
    }

    /// The style as a GPUI highlight.
    fn highlight(self) -> HighlightStyle {
        HighlightStyle {
            color: self.fg.map(|c| rgb(c).into()),
            background_color: self.bg.map(|c| rgb(c).into()),
            font_weight: self.bold.then_some(FontWeight::BOLD),
            font_style: self.italic.then_some(FontStyle::Italic),
            strikethrough: self.strike.then(|| StrikethroughStyle { thickness: px(1.), color: None }),
            ..HighlightStyle::default()
        }
    }
}

/// Secondary text.
pub const DIM_STYLE: Style = Style::new().fg(DIM);

/// A status's color: doing green, todo plain, parked yellow, done dim.
pub fn status_color(status: Status) -> u32 {
    match status {
        Status::Doing => GREEN,
        Status::Todo => TEXT,
        Status::Parked => YELLOW,
        Status::Done => DIM,
    }
}

/// The color a running task is marked with (its card's border, its clock): cyan if you started it, so your own work
/// stands out among agents' running in parallel; green if an agent did and nobody is assigned to it; the people's color (purple, as their `@name` chips) if an
/// agent did but it is assigned to a person, who owns it (the agent is not carrying it alone).
pub fn running_color(task: &Task) -> u32 {
    match task.started_by() {
        Author::Human => CYAN,
        Author::Agent if task.assigned.is_empty() => GREEN,
        Author::Agent => PERSON,
    }
}

/// The color of a note or decision; tasks use their status's.
pub fn kind_color(kind: Kind) -> u32 {
    match kind {
        Kind::Task => TEXT,
        Kind::Note => CYAN,
        Kind::Decision => PURPLE,
    }
}

/// A kind as a word for people, plural for tabs: "Tasks", "Notes", "Decisions".
pub fn kind_label(kind: Kind, plural: bool) -> &'static str {
    match (kind, plural) {
        (Kind::Task, false) => "Task",
        (Kind::Task, true) => "Tasks",
        (Kind::Note, false) => "Note",
        (Kind::Note, true) => "Notes",
        (Kind::Decision, false) => "Decision",
        (Kind::Decision, true) => "Decisions",
    }
}

/// A status as a word for people: "To do", "Doing", "Parked", "Done".
pub fn status_label(status: Status) -> &'static str {
    match status {
        Status::Doing => "Doing",
        Status::Todo => "To do",
        Status::Parked => "Parked",
        Status::Done => "Done",
    }
}

/// Style for a task's status in text.
pub fn status(status: Status) -> Style {
    let style = Style::new().fg(status_color(status));
    if status == Status::Doing { style.bold() } else { style }
}

/// A piece of text in one style.
#[derive(Clone, Debug, Default)]
pub struct Span {
    /// The text.
    pub content: String,
    /// How it looks.
    pub style: Style,
}

impl Span {
    /// Text in `style`.
    pub fn styled(content: impl Into<String>, style: Style) -> Self {
        Self { content: content.into(), style }
    }

    /// Unstyled text.
    pub fn raw(content: impl Into<String>) -> Self {
        Self::styled(content, Style::new())
    }
}

/// A line of text made of spans; one text element when drawn, wrapping as a whole.
#[derive(Clone, Debug, Default)]
pub struct Line(pub Vec<Span>);

impl Line {
    /// A line of spans.
    pub fn from(spans: Vec<Span>) -> Self {
        Self(spans)
    }

    /// A line of one styled text.
    pub fn styled(content: impl Into<String>, style: Style) -> Self {
        Self(vec![Span::styled(content, style)])
    }

    /// A line of one unstyled text.
    pub fn raw(content: impl Into<String>) -> Self {
        Self(vec![Span::raw(content)])
    }

    /// Its text, without the styles.
    pub fn text(&self) -> String {
        self.0.iter().map(|span| span.content.as_str()).collect()
    }

    /// The text element. Empty lines keep their height.
    pub fn render(self) -> StyledText {
        let mut text = String::new();
        let mut highlights = Vec::new();
        for span in self.0 {
            let start = text.len();
            text.push_str(&span.content);
            if span.style != Style::new() && text.len() > start {
                highlights.push((start..text.len(), span.style.highlight()));
            }
        }
        if text.is_empty() {
            text.push(' ');
        }
        StyledText::new(SharedString::from(text)).with_highlights(highlights)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Timestamp;

    fn running(by: Author, assigned: &[&str]) -> Task {
        let now = Timestamp::now();
        let mut task = Task::new(1, "t".to_string(), now);
        task.set_status(Status::Doing, now, by);
        task.assigned = assigned.iter().map(ToString::to_string).collect();
        task
    }

    #[test]
    fn a_running_task_is_green_orange_or_cyan_by_who_started_it_and_whether_a_person_owns_it() {
        assert_eq!(running_color(&running(Author::Agent, &[])), GREEN, "an agent alone");
        assert_eq!(running_color(&running(Author::Agent, &["ana"])), PERSON, "an agent on a person's task");
        assert_eq!(running_color(&running(Author::Agent, &["ana", "bo"])), PERSON, "any number of people");
        assert_eq!(running_color(&running(Author::Human, &[])), CYAN, "yours");
        assert_eq!(running_color(&running(Author::Human, &["ana"])), CYAN, "yours, whoever it is assigned to");
    }

    #[test]
    fn the_agent_on_a_persons_task_color_differs_from_the_other_running_and_status_colors() {
        for other in [GREEN, CYAN, YELLOW, RED, ACCENT, TEXT, DIM] {
            assert_ne!(PERSON, other);
        }
        assert_eq!(PERSON, PURPLE, "one value: the chips' and the running task's");
    }
}
