//! Native file and folder dialogs for the desktop shell.

use std::path::PathBuf;

/// Opens the native file picker filtered to EPUB and PDF books.
pub fn pick_book() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Add a book")
        .add_filter("Books (EPUB, PDF)", &["epub", "pdf"])
        .pick_file()
}

/// Opens the native folder picker.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}
