//! Desktop shell for Aurea Studio.
//!
//! The UI owns no business rules: it renders the library from `aurea-store`
//! and delegates import, conversion and voice installation to `aurea-pipeline`.

mod app;
mod convert;
mod cover;
mod dialogs;
mod downloads;
mod editor;
mod i18n;
mod model;
pub mod theme;

pub use app::run;
pub use convert::{start, ConvertHandle, ConvertOutcome, ConvertState};
pub use downloads::{
    start_catalog, start_export, start_piper_install, start_voice_download, TaskHandle,
    TaskOutcome, TaskState,
};
pub use model::UiModel;
