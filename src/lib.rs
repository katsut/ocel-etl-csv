//! CSV → OCEL 2.0 extraction.
//!
//! Every tool exports tables; this connector turns an "one row = one event"
//! CSV into an object-centric event log through a declarative column
//! mapping (data, not code) — the universal escape hatch when no dedicated
//! connector exists.

pub mod import;
pub mod mapping;

pub use import::{import, ImportError, ImportReport};
pub use mapping::{Mapping, ObjectColumn, TimeSpec, ValueOrColumn};
