//! Native file and folder dialogs for the desktop shell.

use std::path::PathBuf;

/// Opens the native file picker filtered to EPUB and PDF books.
pub fn pick_book(title: &str, filter: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter, &["epub", "pdf"])
        .pick_file()
}

/// Opens the native folder picker.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}

/// Opens the native file picker filtered to audio files.
pub fn pick_audio(title: &str, filter: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter, &["ogg", "opus", "mp3", "wav", "flac", "m4a"])
        .pick_file()
}
