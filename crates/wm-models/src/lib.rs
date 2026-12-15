//! Models (M3): the pinned catalog, the memory estimate and recommendation, the one network gate,
//! and the downloader. No engine here: loading and running models is `wm-engine-*`.

mod catalog;
mod download;
pub mod net;
pub mod update;

pub use catalog::{
    budget_estimate_bytes, catalog, find, fit_for, list_entries, list_for, CatalogEntry,
    CONTEXT_STEPS,
};
pub use download::{download, Dest, DownloadOutcome, Progress, Source};
