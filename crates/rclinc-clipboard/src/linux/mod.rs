//! Linux clipboards that are reachable without help from the desktop.

pub(crate) mod data_control;
pub(crate) mod testing;
pub(crate) mod x11;
mod x11_image;

/// MIME type with which password managers mark their content.
const SENSITIVE_MIME: &str = "x-kde-passwordManagerHint";

/// The only format of images that is read and written.
const PNG_MIME: &str = "image/png";

/// What a program has copied, going by the formats it offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content {
    /// A text, or something that is none of the others.
    Text,
    /// An image without a text.
    Image,
    /// Files.
    Nothing,
}

/// Only for those who take images. The others look for a text in any case.
fn judge(formats: &[impl AsRef<str>]) -> Content {
    let has = |wanted: &[&str]| {
        let mut formats = formats.iter();
        formats.any(|format| wanted.contains(&format.as_ref()))
    };
    // The file managers of GNOME, KDE and their relatives add these.
    let of_file_managers = [
        "x-special/gnome-copied-files",
        "x-special/mate-copied-files",
        "application/x-kde-cutselection",
    ];
    if has(&of_file_managers) {
        return Content::Nothing;
    }
    if has(&TEXT_MIMES) || !has(&[PNG_MIME]) {
        return Content::Text;
    }
    // There are other reasons for a list of addresses, but an image of a file is only its icon.
    if has(&["text/uri-list"]) {
        return Content::Nothing;
    }
    Content::Image
}

/// Text formats in order of preference.
const TEXT_MIMES: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
    "TEXT",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_goes_before_an_image_and_files_are_neither() {
        let judged = |formats: &[&str]| judge(formats);
        assert_eq!(
            judged(&["TARGETS", "image/png", "image/bmp"]),
            Content::Image
        );
        assert_eq!(judged(&["image/png", "text/html"]), Content::Image);
        for text in TEXT_MIMES {
            assert_eq!(judged(&["image/png", text]), Content::Text, "{text}");
        }
        assert_eq!(judged(&["image/jpeg"]), Content::Text, "there is none then");
        assert_eq!(judged(&["image/png", "text/uri-list"]), Content::Nothing);
        let copied = [
            "x-special/gnome-copied-files",
            "text/plain",
            "text/uri-list",
        ];
        assert_eq!(judged(&copied), Content::Nothing);
        assert_eq!(judged(&["text/uri-list", "text/plain"]), Content::Text);
    }
}
