//! Another program that copies, for the tests against the real clipboard. It lives
//! here because it depends on the platform. rclinc itself does not use it.

/// What a copying program tells about its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marking {
    /// Nothing special.
    None,
    /// The platform's way of saying that it is confidential.
    Sensitive,
    /// The program does not tell its formats. Only possible on X11.
    FormatsHidden,
}

/// The format in which a program copies an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    /// A PNG file.
    Png,
    /// What programs of the system prefer: TIFF on macOS and a bitmap on Windows. On Linux,
    /// that is a PNG file too.
    Native,
}

/// Puts a PNG file into the real clipboard the way another program would, together with a text if
/// there is one. **This replaces the user's clipboard.**
pub fn copy_image(
    png: &[u8],
    kind: ImageKind,
    marking: Marking,
    text: Option<&str>,
) -> Result<Copied, String> {
    #[cfg(target_os = "linux")]
    return crate::linux::testing::copy(text, Some(png), marking).map(|owner| {
        let _ = kind;
        Copied { _owner: owner }
    });
    #[cfg(target_os = "macos")]
    return crate::macos::copy_image_like_others(png, kind, marking, text).map(|()| Copied {});
    #[cfg(windows)]
    return crate::windows::copy_image_like_others(png, kind, marking, text).map(|()| Copied {});
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    return Err(format!(
        "no clipboard here for {} bytes, {kind:?}, {marking:?}, {text:?}",
        png.len()
    ));
}

/// The content of another program in the clipboard. On X11 it is gone once this is
/// dropped.
#[must_use]
pub struct Copied {
    #[cfg(target_os = "linux")]
    _owner: crate::linux::testing::Copied,
}

/// Puts a text into the real clipboard the way another program would, without
/// using the backend. **This replaces the user's clipboard.**
pub fn copy(text: &str, marking: Marking) -> Result<Copied, String> {
    #[cfg(target_os = "linux")]
    return crate::linux::testing::copy(Some(text), None, marking)
        .map(|owner| Copied { _owner: owner });
    #[cfg(target_os = "macos")]
    return crate::macos::copy_like_others(text, marking).map(|()| Copied {});
    #[cfg(windows)]
    return crate::windows::copy_like_others(text, marking).map(|()| Copied {});
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    return Err(format!(
        "no clipboard here for {} bytes, {marking:?}",
        text.len()
    ));
}

/// The text on the clipboard, as another program gets it.
#[cfg(windows)]
pub fn paste() -> Result<String, String> {
    crate::windows::paste_like_others()
}

/// Like [`copy`], but promises the text first and hands it over a moment later, as many
/// programs do on Windows. Fails if somebody keeps the clipboard open in between.
#[cfg(windows)]
pub fn copy_in_two_steps(text: &str) -> Result<(), String> {
    crate::windows::copy_in_two_steps(text)
}
