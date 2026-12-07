//! Deterministic color palette harmonization.
//!
//! Give it a palette, lock the colors you want to keep, and it returns, for
//! each harmony type, the smallest change to the other colors that makes the
//! palette fit. See [`harmonize`].

pub mod color;
pub mod harmony;
pub mod palette_file;

pub use harmony::{harmonize, HarmonizeError, Proposal, Sector, Settings, Swatch, Template};
