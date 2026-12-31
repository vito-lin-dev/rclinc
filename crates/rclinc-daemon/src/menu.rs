//! The menu of `rclinc pick`: what it shows and how it reacts to keys. Nothing here
//! touches the terminal, see `pick.rs`.

use rclinc_core::ClipText;
use zeroize::Zeroizing;

use rclinc_core::display::fit;

use crate::control::{HistoryReport, ImageReport};

/// Lines around the entries: one for the search above, one for the help below.
const FRAME: usize = 2;

/// The widest a device name may be shown.
const NAME_COLUMNS: usize = 20;

/// No text is shown if this much does not remain for it next to name and length.
const TEXT_COLUMNS: usize = 10;

/// A key the menu knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    Character(char),
    Backspace,
    Up,
    Down,
    Enter,
    Cancel,
}

/// What happens after a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Show the menu again.
    Continue,
    /// The entry whose hash begins like this.
    Chosen(String),
    Cancelled,
}

struct Entry {
    /// An image is only described.
    text: ClipText,
    /// For the search.
    lowercase: Zeroizing<String>,
    origin: String,
    length: usize,
    hash: String,
}

/// A line to show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) text: String,
    pub(crate) selected: bool,
}

pub(crate) struct Menu {
    entries: Vec<Entry>,
    search: Zeroizing<String>,
    /// Counts only the entries that match.
    selected: usize,
}

impl Menu {
    /// A menu of the entries that come with their text, and of the images.
    pub(crate) fn new(history: Vec<HistoryReport>) -> Self {
        let entries = history.into_iter().filter_map(|report| {
            let described = |image: ImageReport| {
                ClipText::new(format!("[image {}x{}]", image.width, image.height))
            };
            let text = report.text.or_else(|| report.image.map(described))?;
            Some(Entry {
                lowercase: Zeroizing::new(text.as_str().to_lowercase()),
                text,
                origin: report.origin,
                length: report.length,
                hash: report.hash,
            })
        });
        Self {
            entries: entries.collect(),
            search: Zeroizing::default(),
            selected: 0,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn matches(&self) -> Vec<&Entry> {
        let search = Zeroizing::new(self.search.to_lowercase());
        let entries = self.entries.iter();
        entries
            .filter(|entry| entry.lowercase.contains(search.as_str()))
            .collect()
    }

    pub(crate) fn press(&mut self, key: Key) -> Outcome {
        match key {
            Key::Character(c) => {
                self.search.push(c);
                self.selected = 0;
            }
            Key::Backspace => {
                self.search.pop();
                self.selected = 0;
            }
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down => {
                let last = self.matches().len().saturating_sub(1);
                self.selected = (self.selected + 1).min(last);
            }
            Key::Enter => {
                if let Some(entry) = self.matches().get(self.selected) {
                    return Outcome::Chosen(entry.hash.clone());
                }
            }
            Key::Cancel => return Outcome::Cancelled,
        }
        Outcome::Continue
    }

    /// The lines to show, none of them wider than `columns` and no more than `rows`.
    pub(crate) fn lines(&self, columns: usize, rows: usize) -> Vec<Line> {
        let plain = |text: &str| Line {
            text: fit(text, columns).0,
            selected: false,
        };
        let mut lines = vec![plain(&format!("Search: {}", *self.search))];
        let matches = self.matches();
        // Keep the selected entry in sight.
        let space = rows.saturating_sub(FRAME).max(1);
        let first = (self.selected + 1).saturating_sub(space);
        let visible = matches.iter().enumerate().skip(first).take(space);
        lines.extend(visible.map(|(index, entry)| Line {
            text: entry.line(index == self.selected, columns),
            selected: index == self.selected,
        }));
        if matches.is_empty() {
            lines.push(plain("  Nothing matches."));
        }
        lines.push(plain("Up/Down: move   Enter: copy   Esc: cancel"));
        lines.truncate(rows);
        lines
    }
}

impl Entry {
    /// The beginning of the text, the device it is from, and its length.
    fn line(&self, selected: bool, columns: usize) -> String {
        let mark = if selected { "> " } else { "  " };
        let origin = fit(&self.origin, NAME_COLUMNS).0;
        let details = fit(&format!("  {origin}  {} bytes", self.length), columns);
        let space = columns.saturating_sub(details.1 + mark.len());
        // An empty first line would say nothing about the text.
        let lines = &mut self.text.as_str().lines().map(str::trim_start);
        let line = lines.find(|line| !line.is_empty()).unwrap_or_default();
        if space < TEXT_COLUMNS {
            return fit(&format!("{mark}{}", fit(line, columns).0), columns).0;
        }
        let (text, width) = fit(line, space);
        let gap = " ".repeat(space - width);
        format!("{mark}{text}{gap}{}", details.0)
    }
}

#[cfg(test)]
mod tests {
    use rclinc_core::{DeviceId, LamportTs};
    use unicode_width::UnicodeWidthStr;

    use super::*;
    use crate::control::ImageState;

    fn menu(texts: &[&str]) -> Menu {
        let history = texts.iter().enumerate().map(|(index, text)| HistoryReport {
            ts: LamportTs {
                counter: 1,
                device: DeviceId::from_bytes([1; 32]),
            },
            origin: "laptop".to_owned(),
            length: text.len(),
            hash: format!("hash{index}"),
            text: Some(ClipText::new((*text).to_owned())),
            image: None,
        });
        Menu::new(history.collect())
    }

    fn type_in(menu: &mut Menu, text: &str) {
        for c in text.chars() {
            assert_eq!(menu.press(Key::Character(c)), Outcome::Continue);
        }
    }

    fn chosen(menu: &mut Menu) -> String {
        match menu.press(Key::Enter) {
            Outcome::Chosen(hash) => hash,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_selection_stops_at_both_ends() {
        let mut menu = menu(&["one", "two", "three"]);
        assert_eq!(chosen(&mut menu), "hash0");
        menu.press(Key::Up);
        assert_eq!(chosen(&mut menu), "hash0");
        menu.press(Key::Down);
        assert_eq!(chosen(&mut menu), "hash1");
        for _ in 0..5 {
            menu.press(Key::Down);
        }
        assert_eq!(chosen(&mut menu), "hash2");
        menu.press(Key::Up);
        assert_eq!(chosen(&mut menu), "hash1");
    }

    #[test]
    fn typing_narrows_the_list_regardless_of_case() {
        let mut menu = menu(&["Apple", "Grüße\nand APPLES", "你好"]);
        menu.press(Key::Down);
        type_in(&mut menu, "aPPle");
        assert_eq!(menu.matches().len(), 2);
        assert_eq!(chosen(&mut menu), "hash0", "starts at the top again");
        type_in(&mut menu, "s");
        assert_eq!(chosen(&mut menu), "hash1", "also finds later lines");
        for _ in 0..9 {
            menu.press(Key::Backspace);
        }
        assert_eq!(menu.matches().len(), 3);
        type_in(&mut menu, "GRÜ");
        assert_eq!(chosen(&mut menu), "hash1");
        menu.press(Key::Backspace);
        menu.press(Key::Backspace);
        menu.press(Key::Backspace);
        type_in(&mut menu, "好");
        assert_eq!(chosen(&mut menu), "hash2");
    }

    #[test]
    fn without_a_match_there_is_nothing_to_choose() {
        let mut menu = menu(&["one", "two"]);
        type_in(&mut menu, "three");
        for key in [Key::Enter, Key::Up, Key::Down, Key::Enter] {
            assert_eq!(menu.press(key), Outcome::Continue);
        }
        let lines = menu.lines(80, 24);
        assert!(lines.iter().any(|line| line.text.contains("Nothing match")));
        assert!(lines.iter().all(|line| !line.selected));
        assert_eq!(menu.press(Key::Cancel), Outcome::Cancelled);
    }

    #[test]
    fn a_line_shows_text_device_and_length() {
        let menu = menu(&["\n\n  first words\nmore", "你好"]);
        let lines = menu.lines(50, 24);
        let texts: Vec<_> = lines.iter().map(|line| line.text.as_str()).collect();
        let expected = [
            "Search: ",
            "> first words                     laptop  20 bytes",
            "  你好                             laptop  6 bytes",
            "Up/Down: move   Enter: copy   Esc: cancel",
        ];
        assert_eq!(texts, expected);
        assert_eq!(lines[1].text.width(), 50);
        assert!(lines[1].selected && !lines[2].selected);
    }

    #[test]
    fn images_are_described_and_can_be_found() {
        let mut history = Vec::new();
        for (number, state) in [ImageState::Here, ImageState::Unavailable]
            .iter()
            .enumerate()
        {
            history.push(HistoryReport {
                ts: LamportTs {
                    counter: 1,
                    device: DeviceId::from_bytes([1; 32]),
                },
                origin: "laptop".to_owned(),
                length: 5_000,
                hash: format!("hash{number}"),
                text: None,
                image: Some(ImageReport {
                    width: 640,
                    height: 480 + number as u32,
                    state: *state,
                }),
            });
        }
        let mut menu = Menu::new(history);
        let line = &menu.lines(50, 24)[1].text;
        assert_eq!(line, "> [image 640x480]               laptop  5000 bytes");
        type_in(&mut menu, "Image 640x481");
        assert_eq!(chosen(&mut menu), "hash1");
    }

    #[test]
    fn nothing_is_wider_or_higher_than_the_terminal() {
        let long = "長い".repeat(100_000);
        let mut menu = menu(&[&long, "e\u{301}".repeat(500).as_str(), "x", "", "👩‍💻👩‍💻"]);
        for selected in 0..5 {
            for columns in 0..60 {
                for rows in 0..9 {
                    let lines = menu.lines(columns, rows);
                    assert!(lines.len() <= rows);
                    for line in &lines {
                        let width: usize = line.text.chars().map(char_width).sum();
                        assert!(width <= columns, "{line:?} in {columns}");
                    }
                    let shown = lines.iter().filter(|line| line.selected).count();
                    assert_eq!(shown, usize::from(rows > 1), "{selected} in {rows}");
                }
            }
            menu.press(Key::Down);
        }
    }

    fn char_width(c: char) -> usize {
        unicode_width::UnicodeWidthChar::width(c).unwrap()
    }

    #[test]
    fn invariant_s19_the_menu_shows_no_control_characters() {
        let attack = "\x1b]0;x\x07\x1b[2J\u{9b}6n\r\x08\u{202e}";
        let mut menu = menu(&[attack, &format!("{attack}\nsecond")]);
        // Names cannot contain them; this must not depend on it.
        menu.entries[0].origin = attack.to_owned();
        type_in(&mut menu, "\x1b");
        for columns in [5, 30, 80] {
            for line in menu.lines(columns, 24) {
                let bad = |c: char| c.is_control() || c == '\u{202e}';
                assert!(!line.text.contains(bad), "{line:?}");
            }
        }
        assert_eq!(chosen(&mut menu), "hash0", "the text itself is not changed");
    }
}
