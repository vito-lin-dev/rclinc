//! What the system does for the app.

/// Carried out in Kotlin on a phone, and by a stand-in during tests. Every function may be
/// called from any thread and may take a moment. What fails says why, in words for the
/// technical details.
pub trait System: Send + Sync + 'static {
    /// Puts a text into the clipboard.
    fn write_text(&self, text: &str) -> Result<(), String>;
    /// Shows a notification. Neither part contains anything that was copied (S34).
    fn notify(&self, title: &str, body: &str) -> Result<(), String>;
    /// Shows the download page in the browser. The address is fixed (S24).
    fn open_downloads(&self) -> Result<(), String>;
    /// Writes a line to the log of the system. Never anything that was copied (S34).
    fn log(&self, line: &str);
}
