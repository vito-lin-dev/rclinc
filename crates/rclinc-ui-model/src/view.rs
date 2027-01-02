//! What the window and the icon look like. The page draws this and decides nothing.

use rclinc_core::{
    ImageData,
    display::{fit, harmless},
};
use serde::Serialize;

use crate::{effect::Action, qr::Squares};

/// The title of the window, the same in every language.
pub const WINDOW_TITLE: &str = "rclinc";

/// Text that is fit to be shown. There is no other way to get text into a [`View`], so
/// nothing from other devices reaches the screen untreated (S19).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(transparent)]
pub struct Line(String);

impl Line {
    /// A single line. Line breaks become symbols.
    pub fn new(text: &str) -> Self {
        Self::cut(text, usize::MAX)
    }

    /// A single line that is at most `columns` wide.
    pub fn cut(text: &str, columns: usize) -> Self {
        Self(fit(text, columns).0)
    }

    /// Several lines, for reports.
    pub fn several(text: &str) -> Self {
        Self(harmless(text).into_owned())
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Everything in the window.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct View {
    /// The language of the text, for the page and assistive technology.
    pub language: &'static str,
    /// Stays the same as long as the user is on the same page.
    pub page: String,
    /// The parts of the main window, one of them selected. Empty while there is nothing to
    /// choose from.
    pub tabs: Vec<Button>,
    /// From top to bottom.
    pub blocks: Vec<Block>,
}

impl View {
    /// The thumbnail with this name, if it is on the page.
    pub fn picture(&self, id: &str) -> Option<&ImageData> {
        let lists = self.blocks.iter().filter_map(|block| match block {
            Block::List { items, .. } => Some(items),
            _ => None,
        });
        let mut pictures = lists.flatten().filter_map(|item| item.picture.as_ref());
        let picture = pictures.find(|picture| picture.id == id);
        picture.map(|picture| &picture.data)
    }
}

/// One thing in the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Block {
    /// The title of the page.
    Title {
        /// The text.
        text: Line,
    },
    /// The title of a part.
    Heading {
        /// The text.
        text: Line,
    },
    /// A paragraph.
    Text {
        /// The text.
        text: Line,
    },
    /// Something less important.
    Hint {
        /// The text.
        text: Line,
    },
    /// Tells that something has worked.
    Message {
        /// The text.
        text: Line,
    },
    /// Something is going on.
    Working {
        /// The text.
        text: Line,
    },
    /// How things are, in one sentence.
    State {
        /// Decides about the colour.
        mood: Mood,
        /// The sentence.
        text: Line,
        /// More about it.
        hint: Option<Line>,
    },
    /// Something the user should know, although nothing is wrong.
    Notice {
        /// What it is about.
        title: Line,
        /// More about it.
        lines: Vec<Line>,
        /// What can be done.
        buttons: Vec<Button>,
    },
    /// Something is wrong.
    Problem {
        /// What happened.
        what: Line,
        /// Why.
        why: Line,
        /// What to do.
        fix: Line,
        /// Buttons that do it.
        buttons: Vec<Button>,
        /// For those who know more.
        details: Option<Details>,
    },
    /// A row of buttons.
    Buttons {
        /// The buttons.
        buttons: Vec<Button>,
    },
    /// Something to type.
    Field {
        /// Names it in the answer of the page.
        id: &'static str,
        /// What to type.
        label: Line,
        /// What is there at first.
        value: Line,
        /// Whether to offer a keyboard for digits.
        digits: bool,
        /// Sent with the return key.
        submit: Option<Action>,
        /// Sent with every change.
        change: Option<Action>,
    },
    /// Something to turn on or off.
    Switch {
        /// What it is.
        label: Line,
        /// What it does.
        hint: Option<Line>,
        /// Whether it is on.
        on: bool,
        /// Whether it cannot be changed at the moment. The hint says why.
        fixed: bool,
        /// Changes it.
        action: Action,
    },
    /// One of several.
    Choice {
        /// What it is about.
        label: Line,
        /// What there is, one of them selected.
        options: Vec<Button>,
    },
    /// Several things of the same kind.
    List {
        /// For assistive technology.
        label: Line,
        /// The things.
        items: Vec<Item>,
    },
    /// A code in large digits.
    Code {
        /// For assistive technology.
        label: Line,
        /// The digits.
        text: Line,
    },
    /// A QR code.
    Scan {
        /// For assistive technology.
        label: Line,
        /// What it looks like.
        squares: Squares,
    },
    /// Something long to select and copy.
    Report {
        /// For assistive technology.
        label: Line,
        /// The text.
        text: Line,
    },
    /// Something that is only shown on request.
    Details {
        /// The rest.
        details: Details,
    },
}

/// Something to press.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Button {
    /// What is on it.
    pub label: Line,
    /// Its name for assistive technology, if the label alone does not say enough.
    pub name: Option<Line>,
    /// What the page sends back.
    pub action: Action,
    /// How it looks.
    pub style: Style,
    /// Whether it is the selected one of several.
    pub selected: bool,
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    /// Like the others.
    Normal,
    /// What most people want.
    Main,
    /// Something that cannot be undone.
    Danger,
}

/// One of several things in a list.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Item {
    /// Decides about a sign in front of it.
    pub mood: Option<Mood>,
    /// What it looks like.
    pub picture: Option<Picture>,
    /// The most important line.
    pub title: Line,
    /// More about it.
    pub lines: Vec<Line>,
    /// Makes the whole thing a button.
    pub open: Option<Button>,
    /// Other buttons.
    pub buttons: Vec<Button>,
    /// What is only shown on request.
    pub details: Option<Details>,
}

/// A small picture of an image. The page gets its name and asks for the rest when it draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Picture {
    /// The beginning of the hash of the image.
    pub id: String,
    /// The thumbnail that the background service has made, a PNG file. It never makes one that is
    /// larger, and nobody else has the image itself (S29).
    #[serde(skip)]
    pub data: ImageData,
}

/// Hidden until somebody asks for it. Only here may words of the program appear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Details {
    /// What to press to see it.
    pub label: Line,
    /// The text.
    pub lines: Vec<Line>,
}

/// How things are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    /// As they should be.
    Good,
    /// Nothing special, such as a device that is turned off.
    Quiet,
    /// Something is going on.
    Busy,
    /// Paused.
    Paused,
    /// Something is wrong.
    Bad,
}

/// The icon in the menu bar or taskbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tray {
    /// What it looks like.
    pub icon: Icon,
    /// Its menu, from top to bottom.
    pub items: Vec<TrayItem>,
    /// What a phone shows instead, as long as it stays connected.
    pub notice: Option<Notice>,
    /// Whether a phone gets images at once where the traffic may cost money.
    pub fetch_on_metered: bool,
}

/// A notification of a phone. It never says what was copied (S34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The first line.
    pub title: String,
    /// The rest.
    pub body: String,
    /// On its button.
    pub button: String,
}

/// What the icon looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// All is well.
    Normal,
    /// Nothing is shared at the moment.
    Paused,
    /// The user should have a look.
    Problem,
}

/// A line of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayItem {
    /// What it says.
    pub label: Line,
    /// What it does. Nothing if it only tells something or makes no sense at the moment.
    pub action: Option<Action>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invariant_s19_lines_have_no_control_characters() {
        let text = "a\u{202e}\x1b[2J\r\nb";
        assert_eq!(Line::new(text).as_str(), "a\u{fffd}␛[2J␍␊b");
        assert_eq!(Line::several(text).as_str(), "a\u{fffd}␛[2J␍\nb");
        assert_eq!(Line::cut("你好嗎", 5).as_str(), "你好…");
    }
}
