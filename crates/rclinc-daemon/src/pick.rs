//! Shows the menu of `rclinc pick` in the terminal. What it shows is up to `menu.rs`.

use std::{
    io::{self, Write},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Attribute, Print, SetAttribute},
    terminal::{
        self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode,
    },
};

use crate::menu::{Key, Line, Menu, Outcome};

/// How soon the menu notices that it should end.
const GLANCE: Duration = Duration::from_millis(100);

/// The other screen of the terminal. What it shows is gone afterwards and does not get
/// into the lines that can be scrolled back to.
struct Screen;

impl Screen {
    fn open() -> io::Result<Self> {
        enable_raw_mode()?;
        // From here on, dropping it restores the terminal.
        let screen = Self;
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(screen)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let clear = Clear(ClearType::All);
        let _ = execute!(io::stdout(), clear, LeaveAlternateScreen, Show);
        let _ = disable_raw_mode();
    }
}

/// Lets the user choose. Returns the hash, or nothing if the user cancels or `ended` is
/// set.
pub(crate) fn pick(mut menu: Menu, ended: &AtomicBool) -> io::Result<Option<String>> {
    let _screen = Screen::open()?;
    let mut stale = true;
    while !ended.load(Ordering::Relaxed) {
        if stale {
            let (columns, rows) = terminal::size()?;
            draw(
                &mut io::stdout().lock(),
                &menu.lines(columns.into(), rows.into()),
            )?;
        }
        stale = event::poll(GLANCE)?;
        if !stale {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        match translate(key).map(|key| menu.press(key)) {
            Some(Outcome::Chosen(hash)) => return Ok(Some(hash)),
            Some(Outcome::Cancelled) => return Ok(None),
            Some(Outcome::Continue) | None => {}
        }
    }
    Ok(None)
}

fn draw(out: &mut impl Write, lines: &[Line]) -> io::Result<()> {
    queue!(out, Clear(ClearType::All))?;
    for (row, line) in (0..).zip(lines) {
        queue!(out, MoveTo(0, row))?;
        if line.selected {
            queue!(out, SetAttribute(Attribute::Reverse))?;
        }
        queue!(out, Print(&line.text), SetAttribute(Attribute::Reset))?;
    }
    out.flush()
}

fn translate(key: KeyEvent) -> Option<Key> {
    // Windows also reports when a key is released.
    if key.kind == KeyEventKind::Release {
        return None;
    }
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    Some(match key.code {
        KeyCode::Char('c') if control && !alt => Key::Cancel,
        // Windows reports the key AltGr as both.
        KeyCode::Char(c) if control == alt => Key::Character(c),
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Cancel,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_translated() {
        let (none, control) = (KeyModifiers::NONE, KeyModifiers::CONTROL);
        let alt_gr = control | KeyModifiers::ALT;
        for (code, modifiers, expected) in [
            (KeyCode::Char('c'), none, Some(Key::Character('c'))),
            (
                KeyCode::Char('C'),
                KeyModifiers::SHIFT,
                Some(Key::Character('C')),
            ),
            (KeyCode::Char('c'), control, Some(Key::Cancel)),
            (KeyCode::Char('@'), alt_gr, Some(Key::Character('@'))),
            (KeyCode::Char('x'), control, None),
            (KeyCode::Esc, none, Some(Key::Cancel)),
            (KeyCode::Enter, none, Some(Key::Enter)),
            (KeyCode::F(1), none, None),
        ] {
            let mut key = KeyEvent::new(code, modifiers);
            assert_eq!(translate(key), expected, "{key:?}");
            key.kind = KeyEventKind::Release;
            assert_eq!(translate(key), None);
        }
    }

    #[test]
    fn only_the_selected_line_is_highlighted() {
        let line = |text: &str, selected| Line {
            text: text.to_owned(),
            selected,
        };
        let mut out = Vec::new();
        draw(&mut out, &[line("one", false), line("two", true)]).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert_eq!(out.matches("\x1b[7m").count(), 1, "{out:?}");
        assert!(out.contains("\x1b[7mtwo\x1b[0m"), "{out:?}");
    }
}
