//! Line breaks of Windows, which are `\r\n` instead of `\n`.
//!
//! Only the backend for Windows uses this. It is a module of its own so that the tests run
//! on every system.

use rclinc_core::ClipText;

/// The text that is meant by what a program has put on the clipboard.
fn from_windows(text: &str) -> String {
    text.replace("\r\n", "\n")
}

/// What to put on the clipboard for a text. It may have line breaks of Windows already.
fn to_windows(text: &str) -> String {
    let mut result = String::with_capacity(text.len() + text.matches('\n').count());
    for line in text.split_inclusive('\n') {
        match line.strip_suffix('\n') {
            Some(rest) if !rest.ends_with('\r') => {
                result.push_str(rest);
                result.push_str("\r\n");
            }
            _ => result.push_str(line),
        }
    }
    result
}

/// What we have written to the clipboard.
///
/// A text from another device may contain any line breaks. Read back, it would no longer be
/// the same text, and be sent to everybody as if the user had copied it here.
pub(crate) struct OwnWrite {
    text: ClipText,
    on_clipboard: ClipText,
}

impl OwnWrite {
    pub(crate) fn new(text: &ClipText) -> Self {
        Self {
            text: text.clone(),
            on_clipboard: ClipText::new(to_windows(text.as_str())),
        }
    }

    /// The text as it was given to us.
    pub(crate) fn text(&self) -> &ClipText {
        &self.text
    }

    /// The text as it is on the clipboard.
    pub(crate) fn on_clipboard(&self) -> &str {
        self.on_clipboard.as_str()
    }

    /// Whether `read` is what we have written.
    pub(crate) fn is(&self, read: &str) -> bool {
        // Windows ends a text at the first zero.
        self.on_clipboard().split('\0').next() == Some(read)
    }
}

/// The text that is meant by `read`, given our last write.
pub(crate) fn meaning(read: ClipText, own: Option<&OwnWrite>) -> ClipText {
    match own {
        Some(own) if own.is(read.as_str()) => own.text().clone(),
        _ => ClipText::new(from_windows(read.as_str())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_are_those_of_the_system_on_both_sides() {
        for (elsewhere, on_windows) in [
            ("", ""),
            ("one line", "one line"),
            ("a\nb\n", "a\r\nb\r\n"),
            ("\n\n第二行\n", "\r\n\r\n第二行\r\n"),
        ] {
            assert_eq!(to_windows(elsewhere), on_windows);
            assert_eq!(from_windows(on_windows), elsewhere);
        }
    }

    #[test]
    fn mixed_line_breaks_are_not_doubled() {
        assert_eq!(to_windows("a\nb\r\nc\n\r\nd"), "a\r\nb\r\nc\r\n\r\nd");
        assert_eq!(to_windows("a\r\n"), "a\r\n");
        // Programs that do not care leave both kinds.
        assert_eq!(from_windows("a\nb\r\nc"), "a\nb\nc");
    }

    #[test]
    fn a_lone_carriage_return_stays() {
        for text in ["\r", "10%\r20%\rdone", "a\r\rb"] {
            assert_eq!(to_windows(text), text);
            assert_eq!(from_windows(text), text);
        }
        assert_eq!(to_windows("a\r\r\nb"), "a\r\r\nb");
    }

    #[test]
    fn a_remote_text_read_back_is_the_same_text() {
        let remote = [
            "a\r\nb",
            "a\nb",
            "a\r\nb\nc\rd",
            "a\r\r\nb",
            "end\r\0rest\n",
        ];
        for remote in remote.map(ClipText::new) {
            let own = OwnWrite::new(&remote);
            // Windows ends every text at the first zero.
            let read = own.on_clipboard().split('\0').next().unwrap();
            assert_eq!(meaning(ClipText::new(read), Some(&own)), remote);
        }
        // Anything else is new, also if only the line breaks differ.
        let own = OwnWrite::new(&ClipText::new("a\r\nb\nc"));
        let read = |text| meaning(ClipText::new(text), Some(&own));
        assert_eq!(read("a\nb\nc").as_str(), "a\nb\nc");
        assert_eq!(read("a\r\nb").as_str(), "a\nb");
        assert_eq!(meaning(ClipText::new("a\r\nb"), None).as_str(), "a\nb");
    }
}
