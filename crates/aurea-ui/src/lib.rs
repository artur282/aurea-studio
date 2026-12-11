//! Desktop shell for Aurea Studio.
//!
//! The UI owns no business rules: it renders the library from `aurea-store`
//! and delegates import, conversion and voice installation to `aurea-pipeline`.

mod app;
mod convert;
mod model;

pub use app::run;
pub use convert::{start, ConvertHandle, ConvertOutcome, ConvertState};
pub use model::UiModel;
