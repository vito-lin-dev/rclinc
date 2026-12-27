//! Text from elsewhere, made fit to be shown. Texts and names may contain sequences that a
//! terminal would obey instead of showing them, or that change the order of a line.

use std::borrow::Cow;

use unicode_width::UnicodeWidthChar;

/// Shown at the end of what has been cut off.
const CUT: char = '…';

/// Whether a terminal would do something with `c` instead of showing it.
fn is_active(c: char) -> bool {
    // The second part changes the order in which the rest of the line is shown.
    c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// A symbol for a character that must not reach the terminal.
fn symbol(c: char) -> char {
    match u32::from(c) {
        // Unicode has a picture for each of them.
        code @ 0..0x20 => char::from_u32(0x2400 + code).unwrap_or(char::REPLACEMENT_CHARACTER),
        0x7f => '␡',
        _ => char::REPLACEMENT_CHARACTER,
    }
}

/// Replaces everything a terminal might obey, except line breaks and tabs, by symbols.
pub fn harmless(text: &str) -> Cow<'_, str> {
    let is_bad = |c| is_active(c) && c != '\n' && c != '\t';
    if !text.contains(is_bad) {
        return Cow::Borrowed(text);
    }
    let shown = text.chars().map(|c| if is_bad(c) { symbol(c) } else { c });
    Cow::Owned(shown.collect())
}

/// The beginning of `text` on a single line that is at most `columns` wide. Returns its
/// width as well.
pub fn fit(text: &str, columns: usize) -> (String, usize) {
    let mut line = String::new();
    let mut width = 0;
    // The length of `line` and its width when there was still space for the sign.
    let mut cut = (0, 0);
    for c in text.chars() {
        let c = match c {
            '\t' => ' ',
            c if is_active(c) => symbol(c),
            c => c,
        };
        let next = width + c.width().unwrap_or(0);
        if next > columns {
            line.truncate(cut.0);
            width = cut.1;
            if width < columns {
                line.push(CUT);
                width += 1;
            }
            break;
        }
        line.push(c);
        width = next;
        if width < columns {
            cut = (line.len(), width);
        }
    }
    (line, width)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Things that move the cursor, set the title, ask the terminal to answer, change
    /// colours, or show the text in another order.
    const ATTACKS: [&str; 6] = [
        "\x1b[2J\x1b[H",
        "\x1b]0;title\x07",
        "\u{9b}6n",
        "a\rb\x08",
        "\x7f\0",
        "exe\u{202e}txt.\u{2066}",
    ];

    #[test]
    fn invariant_s19_terminal_output_has_no_control_characters() {
        for attack in ATTACKS {
            let text = format!("first\n\t{attack}last");
            let shown = harmless(&text);
            assert!(shown.starts_with("first\n\t") && shown.ends_with("last"));
            assert_eq!(shown.chars().count(), text.chars().count(), "{shown:?}");
            let line = fit(&text, 80).0;
            for c in shown.chars().skip(7).chain(line.chars()) {
                assert!(!is_active(c), "{shown:?} {line:?}");
            }
        }
        assert_eq!(harmless("\x1b[31m\r\x7f\u{9b}"), "␛[31m␍␡\u{fffd}");
    }

    #[test]
    fn ordinary_text_is_not_touched() {
        let text = "Grüße, 你好\tעברית 👩‍💻\n";
        assert!(matches!(harmless(text), Cow::Borrowed(same) if same == text));
    }

    #[test]
    fn lines_are_cut_between_characters() {
        for (text, columns, expected) in [
            ("short", 5, "short"),
            ("longer", 5, "long…"),
            ("你好嗎", 6, "你好嗎"),
            // Every character needs two columns.
            ("你好嗎", 5, "你好…"),
            ("你好嗎", 4, "你…"),
            ("你好嗎", 1, "…"),
            ("你好嗎", 0, ""),
            // The accent is a character of its own, without a width.
            ("e\u{301}e\u{301}e\u{301}", 2, "e\u{301}…"),
            ("a\tb\nc", 9, "a b␊c"),
            ("", 3, ""),
        ] {
            let (line, width) = fit(text, columns);
            assert_eq!(line, expected, "{text:?} in {columns}");
            assert!(width <= columns);
            let measured: usize = line.chars().map(|c| c.width().unwrap()).sum();
            assert_eq!(measured, width, "{line:?}");
        }
    }
}
