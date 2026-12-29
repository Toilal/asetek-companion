//! Game detection and automation rules. Knows nothing about USB.

pub mod config;
pub mod games;
pub mod presets;
mod switcher;

pub use switcher::{Switcher, Target};
