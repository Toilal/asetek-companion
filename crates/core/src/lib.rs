//! Game detection and automation rules. Knows nothing about USB.

pub mod config;
pub mod custom;
pub mod games;
pub mod installed;
pub mod presets;
mod switcher;

pub use switcher::{Switcher, Target};
