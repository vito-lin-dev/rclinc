//! What the pages show about QR codes. `model/scanning.rs` decides what happens with them.

use qrcodegen::{QrCode, QrCodeEcc};
use rclinc_core::Invitation;
use serde::Serialize;

use crate::{
    Action, Model,
    model::Stage,
    text::Text,
    view::{Block, Button, Line, Style},
};

/// The squares of a QR code, without the empty margin it needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Squares {
    /// How many there are in a row, and how many rows.
    pub size: usize,
    /// Row by row, `1` for a dark one and `0` for a light one.
    pub dark: String,
}

impl Squares {
    /// Draws a text, unless it is too long.
    pub fn of(text: &str) -> Option<Self> {
        // It is read from a screen, where nothing is dirty or torn.
        let code = QrCode::encode_text(text, QrCodeEcc::Low).ok()?;
        let sides = || 0..code.size();
        let all = sides().flat_map(|y| sides().map(move |x| (x, y)));
        let dark = all.map(|(x, y)| if code.get_module(x, y) { '1' } else { '0' });
        Some(Self {
            size: usize::try_from(code.size()).ok()?,
            dark: dark.collect(),
        })
    }
}

impl Model {
    /// What a phone can scan instead of typing the code.
    pub(crate) fn to_scan(&self, invitation: &Invitation, blocks: &mut Vec<Block>) {
        let Some(squares) = Squares::of(&invitation.to_string()) else {
            return;
        };
        let say = |text| Line::new(self.words().text(text));
        blocks.push(Block::Text {
            text: say(Text::AddScan),
        });
        blocks.push(Block::Scan {
            label: say(Text::ScanLabel),
            squares,
        });
    }

    /// Where a code can be entered, a phone can also scan it.
    pub(crate) fn scanning(&self, blocks: &mut Vec<Block>) {
        if !self.is_phone() {
            return;
        }
        let say = |text| Line::new(self.words().text(text));
        blocks.push(Block::Text {
            text: say(Text::ScanHow),
        });
        blocks.push(Block::Buttons {
            buttons: vec![Button {
                label: say(Text::ScanStart),
                name: None,
                action: Action::Scan,
                style: Style::Main,
                selected: false,
            }],
        });
    }

    /// The last question before this device joins another.
    pub(crate) fn accepting(&self, blocks: &mut Vec<Block>) {
        let say = |text| Line::new(self.words().text(text));
        blocks.push(Block::Title {
            text: say(Text::AcceptTitle),
        });
        blocks.push(Block::Text {
            text: say(Text::AcceptWhat),
        });
        if let Some(invitation) = &self.invitation {
            blocks.push(Block::Code {
                label: say(Text::CodeLabel),
                text: Line::new(&halves(&invitation.code().to_string())),
            });
        }
        blocks.push(Block::Text {
            text: say(Text::AcceptWarning),
        });
        if self
            .moving
            .as_ref()
            .is_some_and(|it| it.stage == Stage::Planned)
        {
            blocks.push(Block::Text {
                text: say(Text::AcceptLeaves),
            });
        }
        let button = |text, action, style| Button {
            label: say(text),
            name: None,
            action,
            style,
            selected: false,
        };
        blocks.push(Block::Buttons {
            buttons: vec![
                button(Text::Cancel, Action::Dismiss, Style::Normal),
                button(Text::JoinStart, Action::Accept, Style::Main),
            ],
        });
    }
}

/// Six digits in two halves, which are easier to read and type.
pub(crate) fn halves(digits: &str) -> String {
    let (first, second) = digits.split_at(digits.len() / 2);
    format!("{first} {second}")
}
